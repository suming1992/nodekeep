//! Run from the repository root. Packaging always emits local-only metadata.
use nodekeep_tools::{build_info, dashboard, sha256, Expected};
use std::{env, fs, path::{Path, PathBuf}};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Assets = Vec<(String, Vec<u8>)>;
const APP: &str = "app-rust/b";
const NOTICE: &str = "THIRD_PARTY_NOTICES.md";
const ZIP: &str = "nodekeep-dist.zip";
const SHA: &str = "nodekeep-dist.zip.sha256";
const INFO: &str = "dist-build-info.txt";

macro_rules! ensure {
    ($ok:expr, $($arg:tt)*) => {
        if !$ok { return Err(format!($($arg)*).into()); }
    };
}
mod archive;
mod assets;
mod embedded;
mod styles;
mod fonts;
mod process;
mod wasm;
mod metadata;
#[cfg(test)]
mod tests;
// The push workflow runs the tools suite, not the dashboard examples.
#[cfg(test)]
#[path = "../../../../app-rust/b/offline/rules.rs"]
mod offline_rules;

#[derive(Debug)]
struct Measuring;
impl std::fmt::Display for Measuring {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("independent measurement in progress")
    }
}
impl std::error::Error for Measuring {}

struct Temp(PathBuf);
impl Temp {
    fn new() -> Result<Self> {
        use std::sync::atomic::{AtomicU64, Ordering};
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = std::path::absolute(env::temp_dir())?.join(format!("nk-{}-{id}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH)?.as_nanos()));
        fs::create_dir(&path)?;
        Ok(Self(path))
    }
}
impl Drop for Temp {
    fn drop(&mut self) {
        if let Err(e) = fs::remove_dir_all(&self.0) { eprintln!("temporary directory cleanup: {e}"); }
    }
}

fn paths(root: &Path) -> Result<Vec<PathBuf>> {
    fn walk(root: &Path, rel: &Path, out: &mut Vec<PathBuf>) -> Result<()> {
        for item in fs::read_dir(root.join(rel))? {
            let item = item?;
            let path = rel.join(item.file_name());
            let ty = item.file_type()?;
            if ty.is_dir() {
                walk(root, &path, out)?;
            } else {
                ensure!(ty.is_file(), "non-regular input: {path:?}");
                out.push(path);
            }
        }
        Ok(())
    }
    ensure!(fs::symlink_metadata(root)?.is_dir(), "not a directory: {root:?}");
    let mut out = vec![];
    walk(root, Path::new(""), &mut out)?;
    out.sort();
    Ok(out)
}

#[derive(Debug, PartialEq)]
struct Checkout { head: String, short: String, reference: String }
struct Config { repository: String, version: String, legal: Assets }

fn valid_version(version: &str) -> bool {
    if version == "0.0.0-local" { return true; }
    let number = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit())
        && (s == "0" || !s.starts_with('0'));
    let base = match version.split_once("-beta.") {
        Some((base, n)) if number(n) => base,
        _ => version,
    };
    base.split('.').count() == 3 && base.split('.').all(number)
}

impl Config {
    fn load() -> Result<Self> {
        let app = Path::new(APP);
        let repository = fs::read_to_string(app.join("repository"))?;
        let version = fs::read_to_string(app.join("version"))?;
        let (owner, repo) = repository.split_once('/').ok_or("bad repository")?;
        for (s, allowed) in [(owner, "-"), (repo, "_.-")] {
            ensure!(s.starts_with(|c: char| c.is_ascii_alphanumeric())
                && s.chars().all(|c| c.is_ascii_alphanumeric() || allowed.contains(c)), "bad repository");
        }
        ensure!(valid_version(&version), "invalid version");
        let template = fs::read_to_string(app.join("web").join(NOTICE))?;
        let text = assets::replace(&template, "@REPOSITORY@", 1, &repository)?;
        let text = assets::replace(&text, "@VERSION@", 1, &version)?;
        let mut legal = vec![("LICENSE".into(), fs::read("LICENSE")?),
            (NOTICE.into(), text.as_bytes().to_owned()),
            ("THIRD_PARTY_NOTICES.txt".into(), format!("\u{feff}{text}").into_bytes())];
        for file in ["licenses/MiSans-License.pdf", "licenses/sing-box-LICENSE.txt"] {
            legal.push((file.into(), fs::read(app.join(file))?));
        }
        Ok(Self { repository, version, legal })
    }
}

fn create_output(dir: &Path) -> Result<()> {
    fs::create_dir(dir).map_err(|e| format!(
        "cannot create output directory {} (choose a new directory): {e}", dir.display()).into())
}

fn package(cfg: &Config, source: &Checkout, dir: &Path, requested: &str) -> Result<()> {
    ensure!(requested == cfg.version, "version must match app-rust/b/version");
    create_output(dir)?;
    build(cfg, &dir.join("dist"))?;
    archive::write_zip(dir)?;
    let digest = sha256(&fs::read(dir.join(ZIP))?);
    fs::write(dir.join(SHA), format!("{digest}  {ZIP}\n"))?;
    finish(cfg, source, dir, Path::new("."))
}

fn finish(cfg: &Config, source: &Checkout, dir: &Path, root: &Path) -> Result<()> {
    ensure!(source == &process::checkout(root)?, "checkout changed during packaging");
    let info = metadata::local(cfg, source, dir)?;
    fs::write(dir.join(INFO), info)?;
    metadata::verify(cfg, source, dir)?;
    Ok(())
}

fn run() -> Result<()> {
    ensure!(Path::new(APP).is_dir(), "run nk-dashboard from the repository root (expected {APP} in {})",
        env::current_dir()?.display());
    let cfg = Config::load()?;
    let args: Vec<_> = env::args().skip(1).collect();
    match args.as_slice() {
        [cmd] if cmd == "notices" => {
            std::io::Write::write_all(&mut std::io::stdout(), &cfg.legal[1].1)?;
            return Ok(());
        }
        [cmd, dir] if cmd == "build" => return build(&cfg, Path::new(dir)),
        _ => {}
    }
    let source = process::checkout(Path::new("."))?;
    match args.as_slice() {
        [cmd, dir] if cmd == "package" => package(&cfg, &source, Path::new(dir), &cfg.version),
        [cmd, version, dir] if cmd == "package" => package(&cfg, &source, Path::new(dir), version),
        [cmd, dir] if cmd == "verify" => metadata::verify(&cfg, &source, Path::new(dir)),
        [cmd, dir] if cmd == "official" => metadata::official(&cfg, &source, Path::new(dir)),
        _ => Err("usage: nk-dashboard package [VERSION] NEW_DIR | build NEW_DIR | notices | verify DIR | official DIR".into()),
    }
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(if e.is::<Measuring>() { 75 } else { 1 });
    }
}

fn build(cfg: &Config, out: &Path) -> Result<()> {
    let fonts = fonts::read(env::var_os("NODEKEEP_FONT_ARCHIVE").as_deref().map(Path::new))?;
    create_output(out)?;
    let stage = Temp::new()?;
    process::build(&stage.0)?;
    assets::stage(cfg, &stage.0, out, fonts)
}

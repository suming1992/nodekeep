// Keep all subprocess invocation here for independent review.
use super::*;
use std::process::Command;

fn read(cmd: &mut Command) -> Result<String> {
    let output = cmd.output()?;
    ensure!(output.status.success(), "command failed: {cmd:?}");
    Ok(String::from_utf8(output.stdout)?.trim_end_matches('\n').to_owned())
}

fn run(cmd: &mut Command) -> Result<()> {
    check_lock()?;
    ensure!(cmd.status()?.success(), "command failed: {cmd:?}");
    Ok(())
}

pub fn checkout(root: &Path) -> Result<Checkout> {
    let git = |args: &[&str]| read(Command::new("git").current_dir(root).args(args));
    ensure!(git(&["status", "--porcelain=v1", "--untracked-files=all", "--ignore-submodules=none"])?.is_empty(),
        "packaging requires a clean checkout including untracked files");
    ensure!(git(&["ls-files", "--others", "--", "app-rust/b/web", "app-rust/b/licenses"])?.is_empty(),
        "ignored files in dashboard inputs");
    let head = git(&["rev-parse", "HEAD"])?;
    let short = git(&["rev-parse", "--short=7", "HEAD"])?;
    let reference = match git(&["symbolic-ref", "-q", "HEAD"]) {
        Ok(s) => s,
        Err(_) => {
            ensure!(fs::read_to_string(root.join(git(&["rev-parse", "--git-path", "HEAD"])?))?.trim() == head,
                "cannot determine checkout ref");
            env::var("GITHUB_REF").unwrap_or_else(|_| "HEAD".into())
        }
    };
    Ok(Checkout { head, short, reference })
}

fn check_lock() -> Result<()> {
    let lock = PathBuf::from(env::var_os("HOME").ok_or("missing HOME")?)
        .join("nodekeep-verify/86/MEASURING.lock");
    reject_lock(&lock)
}

fn reject_lock(lock: &Path) -> Result<()> {
    if lock.try_exists()? { return Err(Box::new(Measuring)); }
    Ok(())
}

pub fn build(stage: &Path) -> Result<()> {
    check_lock()?;
    let version = fs::read_to_string(Path::new(APP).join("version"))?;
    let local = Path::new(APP).join("target/tools/wasm-bindgen");
    let bindgen = env::var_os("WASM_BINDGEN").filter(|s| !s.is_empty()).map(PathBuf::from)
        .unwrap_or_else(|| if local.is_file() { local } else { "wasm-bindgen".into() });
    check_bindgen(&bindgen)?;
    compile(stage, &bindgen, &version)
}

fn check_bindgen(bindgen: &Path) -> Result<()> {
    ensure!(read(Command::new(bindgen).arg("--version"))? == "wasm-bindgen 0.2.130",
        "expected wasm-bindgen 0.2.130");
    Ok(())
}

fn compile(stage: &Path, bindgen: &Path, version: &str) -> Result<()> {
    let target = env::var_os("CARGO_TARGET_DIR").filter(|s| !s.is_empty()).map(PathBuf::from)
        .unwrap_or_else(|| Path::new(APP).join("target"));
    let target = std::path::absolute(target)?;
    run(Command::new("cargo").current_dir(APP).env("NODEKEEP_VERSION", &version)
        .args(["+1.101.0", "build", "--offline", "--locked", "--release", "--target",
            "wasm32-unknown-unknown", "--target-dir"]).arg(&target))?;
    run(Command::new(bindgen).args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(stage).arg(target.join("wasm32-unknown-unknown/release/dashboard.wasm")))?;
    fs::create_dir(stage.join("lazy"))?;
    run(Command::new("cargo").current_dir(APP).env("NODEKEEP_VERSION", &version)
        .args(["+1.101.0", "build", "--offline", "--locked", "--release", "--target",
            "wasm32-unknown-unknown", "--example", "globe", "--target-dir"]).arg(&target))?;
    run(Command::new(bindgen).args(["--target", "web", "--no-typescript", "--out-dir"])
        .arg(stage.join("lazy")).arg(target.join("wasm32-unknown-unknown/release/examples/globe.wasm")))?;
    fs::rename(stage.join("lazy/globe_bg.wasm"), stage.join("lazy/earth.wasm"))?;
    run(Command::new("cargo").current_dir(APP).env("NODEKEEP_VERSION", &version)
        .args(["+1.101.0", "build", "--offline", "--locked", "--release", "--target",
            "wasm32-unknown-unknown", "--example", "offline", "--target-dir"]).arg(&target))?;
    run(Command::new(bindgen).args(["--target", "no-modules", "--no-typescript", "--out-dir"])
        .arg(stage).arg(target.join("wasm32-unknown-unknown/release/examples/offline.wasm")))?;
    check_lock()
}

#[cfg(test)]
pub fn fixture(dir: &Path) -> Result<()> {
    read(Command::new("git").current_dir(dir).args(["init", "-q"]))?;
    fs::create_dir_all(dir.join("app-rust/b/web"))?;
    fs::write(dir.join(".git/info/exclude"), "*.hidden\n")?;
    fs::create_dir_all(dir.join("app-rust/b/licenses"))?;
    fs::write(dir.join("tracked"), "base")?;
    read(Command::new("git").current_dir(dir).args(["add", "tracked"]))?;
    read(Command::new("git").current_dir(dir).args(["-c", "user.name=suming1992",
        "-c", "user.email=128111152+suming1992@users.noreply.github.com", "commit", "-qm", "fixture"]))?;
    Ok(())
}

#[test]
fn measurement_and_external_errors() -> Result<()> {
    let dir = Temp::new()?;
    let lock = dir.0.join("lock");
    fs::write(&lock, "")?;
    assert!(reject_lock(&lock).unwrap_err().is::<Measuring>());
    assert!(check_bindgen(Path::new("git")).is_err());
    assert!(check_bindgen(&dir.0.join("missing")).is_err());
    assert!(run(Command::new("git").current_dir(&dir.0).arg("status").stderr(std::process::Stdio::null())).is_err());
    Ok(())
}

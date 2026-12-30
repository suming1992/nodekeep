use super::*;

const BETA: &str = "7dbb7342e5d3f64c87e0a95413a47b9bb665cfe4432c6479cb600b7a3290918b";
const FONTS: &[&str] = &["woff", "woff2", "ttf", "otf", "ttc"];
const CSS: &[&str] = &["MiSans-VF-CLK-r3pe.css", "SarasaUiSC-Regular-BpZRJMzz.css",
    "fira-sans-CYjKTHss.css"];

pub fn load(data: &[u8]) -> Result<Assets> {
    ensure!(sha256(data) == BETA, "unexpected beta.14 font archive");
    select(nodekeep_tools::ordered_files(data)?)
}

fn select(entries: Assets) -> Result<Assets> {
    let mut fonts = vec![];
    let mut rules = vec![];
    for (name, bytes) in entries {
        let Some(file) = name.strip_prefix("dist/assets/") else { continue };
        if file.contains('/') || file.starts_with("PingFangSC") { continue; }
        if file == "index-D0UDUJ36.css" {
            for chunk in std::str::from_utf8(&bytes)?.split("@font-face{").skip(1) {
                if chunk.starts_with("font-family:NotoEmoji;") || chunk.starts_with("font-family:Twemoji;") {
                    let (rule, _) = chunk.split_once('}').ok_or("unterminated flag rule")?;
                    let extra = if rule.starts_with("font-family:Twemoji;") { ",U+1F3F4,U+E0062-E007F" } else { "" };
                    rules.push(format!("@font-face{{{rule};font-display:swap;unicode-range:U+1F1E6-1F1FF{extra}}}"));
                }
            }
        } else if CSS.contains(&file) || FONTS.contains(&file.rsplit('.').next().unwrap()) {
            fonts.push((format!("fonts/{file}"), bytes));
        }
    }
    ensure!(rules.len() == 2 && fonts.len() == 204, "incomplete beta.14 fonts");
    fonts.push(("fonts/flags.css".into(), rules.join("\n").into_bytes()));
    Ok(fonts)
}

pub fn verify(out: &Path, prefix: &Path, fonts: &Assets) -> Result<()> {
    let mut found = 0;
    for path in paths(out)? {
        let name = path.file_name().unwrap().to_str().ok_or("invalid path")?.to_ascii_lowercase();
        ensure!(!name.contains("pingfang"), "forbidden font");
        if path.starts_with(prefix.join("fonts")) {
            let rel = path.strip_prefix(prefix)?;
            let bytes = fs::read(out.join(&path))?;
            ensure!(fonts.iter().any(|(k,v)| Path::new(k) == rel && v == &bytes), "unknown font");
            found += 1;
        } else {
            ensure!(!FONTS.contains(&name.rsplit('.').next().unwrap()), "font outside fonts/");
            if name.ends_with(".css") {
                let css = fs::read_to_string(out.join(&path))?.to_ascii_lowercase();
                for marker in ["pingfang", "@font-face", "data:font", "data:application/x-font", "data:application/font"] {
                    ensure!(!css.contains(marker), "unexpected stylesheet font");
                }
            }
        }
    }
    ensure!(found == fonts.len(), "missing font");
    Ok(())
}

pub fn read(path: Option<&Path>) -> Result<Assets> {
    let path = path.ok_or("set NODEKEEP_FONT_ARCHIVE to the beta.14 dist.zip path")?;
    let data = fs::read(path).map_err(|e| format!("cannot read NODEKEEP_FONT_ARCHIVE {}: {e}", path.display()))?;
    load(&data)
}

#[test]
fn reject_changed_font_bytes() -> Result<()> {
    let dir = Temp::new()?;
    let prefix = Path::new("assets");
    let fonts = vec![("fonts/a.woff".into(), vec![1])];
    fs::create_dir_all(dir.0.join("assets/fonts"))?;
    let file = dir.0.join("assets/fonts/a.woff");
    fs::write(&file, [1])?;
    verify(&dir.0, prefix, &fonts)?;
    fs::write(file, [2])?;
    assert_eq!(verify(&dir.0, prefix, &fonts).unwrap_err().to_string(), "unknown font");
    Ok(())
}

#[test]
fn reject_missing_font() -> Result<()> {
    let dir = Temp::new()?;
    let fonts = vec![("fonts/a.woff".into(), vec![1]), ("fonts/b.woff".into(), vec![2])];
    fs::create_dir_all(dir.0.join("assets/fonts"))?;
    fs::write(dir.0.join("assets/fonts/a.woff"), [1])?;
    assert_eq!(verify(&dir.0, Path::new("assets"), &fonts).unwrap_err().to_string(), "missing font");
    Ok(())
}

#[test]
fn reject_broken_font_inputs() -> Result<()> {
    assert!(read(None).is_err());
    assert!(load(b"wrong digest").unwrap_err().to_string().contains("unexpected beta"));
    assert!(select(vec![]).is_err());
    let dir = Temp::new()?;
    let empty = vec![];
    for (file, data) in [("PingFang.css", ""), ("rogue.ttf", ""), ("a.css", "@font-face{}"),
        ("b.css", "data:application/x-font"), ("c.css", "data:font")] {
        let path = dir.0.join(file);
        fs::write(&path, data)?;
        assert!(verify(&dir.0, Path::new("assets"), &empty).is_err());
        fs::remove_file(path)?;
    }
    Ok(())
}

#[test]
fn require_both_flag_rules_and_exact_count() {
    let mut data: Assets = (0..204).map(|i| (format!("dist/assets/{i}.woff"), vec![])).collect();
    assert!(select(data.clone()).is_err());
    data.push(("dist/assets/index-D0UDUJ36.css".into(),
        b"@font-face{font-family:NotoEmoji;a}@font-face{font-family:Twemoji;b}".to_vec()));
    data.push(("dist/assets/PingFangSC.ttf".into(), vec![]));
    assert_eq!(select(data.clone()).unwrap().len(), 205);
    data.remove(0);
    assert!(select(data).is_err());
}

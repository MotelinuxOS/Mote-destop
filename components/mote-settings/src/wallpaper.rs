//! Wallpaper configuration shared by `mote-settings` and `mote-config`.
//!
//! The file is `$XDG_CONFIG_HOME/mote/wallpaper` (`key=value`), and stays the
//! single source of truth. Rendering is done by `mote-wallpaper` + `swaybg`.
use std::{
    env, fs,
    io::{self, Read, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process,
};

pub const DEFAULT_IMAGE: &str = "/usr/share/mote/wallpapers/mote-grid.png";
pub const BUNDLED_DIR: &str = "/usr/share/mote/wallpapers";
pub const DEFAULT_MODE: &str = "fill";
pub const DEFAULT_COLOR: &str = "101015";
pub const MODES: [&str; 5] = ["fill", "fit", "stretch", "center", "tile"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Wallpaper {
    pub image: String,
    pub mode: String,
    pub color: String,
}

impl Default for Wallpaper {
    fn default() -> Self {
        Self {
            image: DEFAULT_IMAGE.into(),
            mode: DEFAULT_MODE.into(),
            color: DEFAULT_COLOR.into(),
        }
    }
}

fn config_home() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
}

pub fn config_path() -> Result<PathBuf, String> {
    config_home()
        .map(|p| p.join("mote/wallpaper"))
        .ok_or_else(|| "XDG_CONFIG_HOME/HOME is not set to an absolute path".into())
}

pub fn normalize_color(value: &str) -> Result<String, String> {
    let hex = value.strip_prefix('#').unwrap_or(value);
    if hex.len() == 6 && hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        Ok(hex.to_ascii_lowercase())
    } else {
        Err(format!(
            "wallpaper.color must be six hex digits (RRGGBB), got {value:?}"
        ))
    }
}

pub fn validate_mode(value: &str) -> Result<(), String> {
    if MODES.contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "wallpaper.mode must be one of {}, got {value:?}",
            MODES.join(", ")
        ))
    }
}

pub fn validate_image(value: &str) -> Result<(), String> {
    let path = Path::new(value);
    if !path.is_absolute() {
        return Err(format!(
            "wallpaper.image must be an absolute path, got {value:?}"
        ));
    }
    let metadata = fs::metadata(path)
        .map_err(|e| format!("wallpaper.image cannot access {}: {e}", path.display()))?;
    if !metadata.is_file() {
        return Err(format!(
            "wallpaper.image is not a regular file: {}",
            path.display()
        ));
    }
    let mut file = fs::File::open(path)
        .map_err(|e| format!("wallpaper.image cannot read {}: {e}", path.display()))?;
    let mut magic = [0u8; 8];
    let read = file
        .read(&mut magic)
        .map_err(|e| format!("wallpaper.image cannot read {}: {e}", path.display()))?;
    let png = read >= 8 && magic == [0x89, 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a];
    let jpeg = read >= 3 && magic[0] == 0xff && magic[1] == 0xd8 && magic[2] == 0xff;
    if png || jpeg {
        Ok(())
    } else {
        Err(format!(
            "wallpaper.image must be a PNG or JPEG image: {}",
            path.display()
        ))
    }
}

/// Validate and normalize a field (`image`, `mode`, `color`) for writing.
pub fn validate_field(field: &str, value: &str) -> Result<String, String> {
    match field {
        "image" => {
            validate_image(value)?;
            Ok(value.to_owned())
        }
        "mode" => {
            validate_mode(value)?;
            Ok(value.to_owned())
        }
        "color" => normalize_color(value),
        _ => Err(format!("unknown wallpaper field: {field}")),
    }
}

pub fn parse_text(text: &str, check_image: bool) -> Result<Wallpaper, String> {
    let mut wallpaper = Wallpaper::default();
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, value)) = trimmed.split_once('=') else {
            return Err(format!("line {}: expected key=value", index + 1));
        };
        let key = key.trim();
        let value = value.trim();
        match key {
            "image" => {
                if !Path::new(value).is_absolute() {
                    return Err(format!(
                        "line {}: wallpaper.image must be an absolute path, got {value:?}",
                        index + 1
                    ));
                }
                if check_image {
                    validate_image(value).map_err(|e| format!("line {}: {e}", index + 1))?;
                }
                wallpaper.image = value.to_owned();
            }
            "mode" => {
                validate_mode(value).map_err(|e| format!("line {}: {e}", index + 1))?;
                wallpaper.mode = value.to_owned();
            }
            "color" => {
                wallpaper.color =
                    normalize_color(value).map_err(|e| format!("line {}: {e}", index + 1))?;
            }
            _ => {}
        }
    }
    Ok(wallpaper)
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn load() -> Result<Wallpaper, String> {
    let path = config_path()?;
    match read_text(&path)? {
        Some(text) => parse_text(&text, false),
        None => Ok(Wallpaper::default()),
    }
}

/// Validate an existing config file, including that an explicitly configured
/// image exists and is a PNG/JPEG. A missing file means defaults and is valid.
pub fn validate_file() -> Result<(), String> {
    let path = config_path()?;
    let Some(text) = read_text(&path)? else {
        return Ok(());
    };
    parse_text(&text, true)?;
    Ok(())
}

fn line_key(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    trimmed.split_once('=').map(|(k, _)| k.trim())
}

fn edit_lines(lines: &mut Vec<String>, key: &str, value: Option<&str>) {
    lines.retain(|line| line_key(line) != Some(key));
    if let Some(value) = value {
        lines.push(format!("{key}={value}"));
    }
}

fn backup(path: &Path, previous: &str) -> Result<(), String> {
    let backup = path.with_extension("bak");
    fs::write(&backup, previous)
        .map_err(|e| format!("cannot write backup {}: {e}", backup.display()))
}

fn write_atomic(path: &Path, content: &str) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("invalid config path: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    let previous = read_text(path)?;
    if previous.as_deref() == Some(content) {
        return Ok(());
    }
    if let Some(previous) = &previous {
        backup(path, previous)?;
    }
    let name = path
        .file_name()
        .ok_or_else(|| format!("invalid config path: {}", path.display()))?
        .to_string_lossy();
    let temp = parent.join(format!(".{name}.tmp.{}", process::id()));
    let _ = fs::remove_file(&temp);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)
        .map_err(|e| format!("cannot open {}: {e}", temp.display()))?;
    let result = (|| -> io::Result<()> {
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(())
}

/// Edit short wallpaper fields (`image`, `mode`, `color`), preserving unknown
/// lines and comments. `None` removes the key. Returns the config path.
pub fn update_fields(changes: &[(&str, Option<&str>)], dry_run: bool) -> Result<PathBuf, String> {
    let path = config_path()?;
    update_fields_at(&path, changes, dry_run)?;
    Ok(path)
}

fn update_fields_at(
    path: &Path,
    changes: &[(&str, Option<&str>)],
    dry_run: bool,
) -> Result<(), String> {
    let text = read_text(path)?.unwrap_or_default();
    let mut lines: Vec<String> = text.lines().map(str::to_owned).collect();
    for (field, value) in changes {
        let normalized = match value {
            Some(value) => Some(validate_field(field, value)?),
            None => None,
        };
        edit_lines(&mut lines, field, normalized.as_deref());
    }
    let mut content = lines.join("\n");
    if !content.is_empty() {
        content.push('\n');
    }
    parse_text(&content, false)?;
    if !dry_run {
        write_atomic(path, &content)?;
    }
    Ok(())
}

/// List PNG/JPEG wallpapers in `dir` with `mote-grid.png` first, then by name.
pub fn images_in(dir: &Path) -> Vec<PathBuf> {
    let mut images: Vec<PathBuf> = fs::read_dir(dir)
        .ok()
        .into_iter()
        .flatten()
        .filter_map(|entry| entry.ok().map(|entry| entry.path()))
        .filter(|path| path.is_file())
        .filter(|path| {
            path.extension()
                .and_then(|ext| ext.to_str())
                .is_some_and(|ext| {
                    ext.eq_ignore_ascii_case("png")
                        || ext.eq_ignore_ascii_case("jpg")
                        || ext.eq_ignore_ascii_case("jpeg")
                })
        })
        .collect();
    images.sort_by(|a, b| {
        let key = |path: &Path| {
            (
                path.file_name().and_then(|n| n.to_str()) != Some("mote-grid.png"),
                path.file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase(),
            )
        };
        key(a).cmp(&key(b))
    });
    images
}

pub fn bundled_images() -> Vec<PathBuf> {
    images_in(Path::new(BUNDLED_DIR))
}

/// Save all three fields from the GUI; validates paths before writing.
pub fn save(wallpaper: &Wallpaper) -> Result<(), String> {
    update_fields(
        &[
            ("image", Some(wallpaper.image.as_str())),
            ("mode", Some(wallpaper.mode.as_str())),
            ("color", Some(wallpaper.color.as_str())),
        ],
        false,
    )?;
    Ok(())
}

pub fn color_rgb(value: &str) -> Result<u32, String> {
    let hex = normalize_color(value)?;
    u32::from_str_radix(&hex, 16).map_err(|e| format!("invalid color {value:?}: {e}"))
}

pub fn rgb_hex(rgb: u32) -> String {
    format!("{:06x}", rgb & 0x00ff_ffff)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mote-wallpaper-test-{name}-{}-{}",
            process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn parses_defaults_fields_and_unknown_lines() {
        let w = parse_text("# keep\nmode=fit\ncolor=#AABBCC\nfuture=value\n", false).unwrap();
        assert_eq!(w.mode, "fit");
        assert_eq!(w.color, "aabbcc");
        assert_eq!(w.image, DEFAULT_IMAGE);
        assert!(parse_text("mode=bogus\n", false).is_err());
        assert!(parse_text("color=12345\n", false).is_err());
        assert!(parse_text("image=relative.png\n", false).is_err());
    }

    #[test]
    fn validates_png_and_jpeg_magic() {
        let dir = temp_root("magic");
        let png = dir.join("a.png");
        fs::write(&png, b"\x89PNG\r\n\x1a\nrest").unwrap();
        assert!(validate_image(png.to_str().unwrap()).is_ok());
        let jpg = dir.join("b.jpg");
        fs::write(&jpg, b"\xff\xd8\xffrest").unwrap();
        assert!(validate_image(jpg.to_str().unwrap()).is_ok());
        let bad = dir.join("c.txt");
        fs::write(&bad, b"nope").unwrap();
        assert!(validate_image(bad.to_str().unwrap()).is_err());
        assert!(validate_image("relative.png").is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn update_preserves_unknown_lines_and_backup() {
        let root = temp_root("update");
        let path = root.join("mote/wallpaper");
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, "future=keep\nmode=fit\n").unwrap();
        update_fields_at(&path, &[("mode", Some("tile"))], false).unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("future=keep"));
        assert!(text.contains("mode=tile"));
        assert!(
            fs::read_to_string(path.with_extension("bak"))
                .unwrap()
                .contains("future=keep")
        );
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn lists_bundled_images_with_default_first() {
        let dir = temp_root("bundled");
        for name in [
            "zeta.png",
            "mote-grid.png",
            "alpha.jpg",
            "notes.txt",
            "beta.webp",
        ] {
            fs::write(dir.join(name), b"x").unwrap();
        }
        let names: Vec<String> = images_in(&dir)
            .into_iter()
            .filter_map(|p| p.file_name()?.to_str().map(str::to_owned))
            .collect();
        assert_eq!(names, ["mote-grid.png", "alpha.jpg", "zeta.png"]);
        let _ = fs::remove_dir_all(&dir);
    }
}

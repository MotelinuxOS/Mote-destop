//! Screensaver configuration shared by `mote-settings` and `mote-config`.
//!
//! The file is `$XDG_CONFIG_HOME/mote/screensaver` (`key=value`). It controls
//! only the visual idle screensaver and the idle-lock delay; authentication
//! remains `swaylock` and is never configured here.
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    process,
};

pub const DEFAULT_ENABLED: bool = true;
pub const DEFAULT_TIMEOUT: u32 = 300;
pub const DEFAULT_LOCK_TIMEOUT: u32 = 600;
pub const DEFAULT_TIMEOUT_TEXT: &str = "300";
pub const DEFAULT_LOCK_TIMEOUT_TEXT: &str = "600";
pub const MIN_TIMEOUT: u32 = 30;
pub const MAX_TIMEOUT: u32 = 86_400;
pub const MIN_LOCK_TIMEOUT: u32 = 60;
pub const MAX_LOCK_TIMEOUT: u32 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Screensaver {
    pub enabled: bool,
    pub timeout: u32,
    pub lock_timeout: u32,
}

impl Default for Screensaver {
    fn default() -> Self {
        Self {
            enabled: DEFAULT_ENABLED,
            timeout: DEFAULT_TIMEOUT,
            lock_timeout: DEFAULT_LOCK_TIMEOUT,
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
        .map(|p| p.join("mote/screensaver"))
        .ok_or_else(|| "XDG_CONFIG_HOME/HOME is not set to an absolute path".into())
}

pub fn enabled_key(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

fn validate_enabled(value: &str) -> Result<String, String> {
    match value {
        "on" | "off" => Ok(value.to_owned()),
        _ => Err(format!(
            "screensaver.enabled must be on or off, got {value:?}"
        )),
    }
}

fn parse_seconds(field: &str, value: &str, min: u32, max: u32) -> Result<u32, String> {
    let seconds: u32 = value.parse().map_err(|_| {
        format!("screensaver.{field} must be an integer number of seconds, got {value:?}")
    })?;
    if !(min..=max).contains(&seconds) {
        return Err(format!(
            "screensaver.{field} must be between {min} and {max} seconds, got {seconds}"
        ));
    }
    Ok(seconds)
}

pub fn validate_field(field: &str, value: &str) -> Result<String, String> {
    match field {
        "enabled" => validate_enabled(value),
        "timeout" => {
            parse_seconds("timeout", value, MIN_TIMEOUT, MAX_TIMEOUT).map(|v| v.to_string())
        }
        "lock_timeout" => parse_seconds("lock_timeout", value, MIN_LOCK_TIMEOUT, MAX_LOCK_TIMEOUT)
            .map(|v| v.to_string()),
        _ => Err(format!("unknown screensaver field: {field}")),
    }
}

pub fn parse_text(text: &str) -> Result<Screensaver, String> {
    let mut screensaver = Screensaver::default();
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
            "enabled" => {
                screensaver.enabled = validate_enabled(value)
                    .map_err(|e| format!("line {}: {e}", index + 1))?
                    == "on";
            }
            "timeout" => {
                screensaver.timeout = parse_seconds("timeout", value, MIN_TIMEOUT, MAX_TIMEOUT)
                    .map_err(|e| format!("line {}: {e}", index + 1))?;
            }
            "lock_timeout" => {
                screensaver.lock_timeout =
                    parse_seconds("lock_timeout", value, MIN_LOCK_TIMEOUT, MAX_LOCK_TIMEOUT)
                        .map_err(|e| format!("line {}: {e}", index + 1))?;
            }
            _ => {}
        }
    }
    if screensaver.lock_timeout <= screensaver.timeout {
        return Err(format!(
            "screensaver.lock_timeout ({}) must be greater than screensaver.timeout ({})",
            screensaver.lock_timeout, screensaver.timeout
        ));
    }
    Ok(screensaver)
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

pub fn load() -> Result<Screensaver, String> {
    let path = config_path()?;
    match read_text(&path)? {
        Some(text) => parse_text(&text),
        None => Ok(Screensaver::default()),
    }
}

pub fn validate_file() -> Result<(), String> {
    let path = config_path()?;
    if let Some(text) = read_text(&path)? {
        parse_text(&text)?;
    }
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

/// Edit screensaver fields (`enabled`, `timeout`, `lock_timeout`) while
/// preserving unknown lines and comments. `None` removes a key.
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
    parse_text(&content)?;
    if !dry_run {
        write_atomic(path, &content)?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_and_unknown_lines() {
        let defaults = parse_text("# comment\nfuture=keep\n").unwrap();
        assert_eq!(defaults, Screensaver::default());
        let parsed =
            parse_text("enabled=off\ntimeout=120\nlock_timeout=240\nfuture=keep\n").unwrap();
        assert_eq!(
            parsed,
            Screensaver {
                enabled: false,
                timeout: 120,
                lock_timeout: 240,
            }
        );
    }

    #[test]
    fn rejects_invalid_and_unsafe_values() {
        assert!(parse_text("enabled=maybe\n").is_err());
        assert!(parse_text("timeout=29\n").is_err());
        assert!(parse_text("timeout=abc\n").is_err());
        assert!(parse_text("lock_timeout=86401\n").is_err());
        assert!(parse_text("timeout=600\nlock_timeout=300\n").is_err());
        assert!(parse_text("timeout=600\nlock_timeout=600\n").is_err());
        assert!(parse_text("not-a-line\n").is_err());
    }

    #[test]
    fn update_preserves_unknown_lines_and_official_values() {
        let dir = std::env::temp_dir().join(format!(
            "mote-screensaver-test-{}-{}",
            process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("screensaver");
        fs::write(
            &path,
            "future=keep\nenabled=on\ntimeout=300\nlock_timeout=600\n",
        )
        .unwrap();
        update_fields_at(
            &path,
            &[("enabled", Some("off")), ("timeout", Some("90"))],
            false,
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("future=keep"));
        assert!(text.contains("enabled=off"));
        assert!(text.contains("timeout=90"));
        assert_eq!(parse_text(&text).unwrap().timeout, 90);
        assert!(update_fields_at(&path, &[("timeout", Some("900"))], false).is_err());
        let _ = fs::remove_dir_all(&dir);
    }
}

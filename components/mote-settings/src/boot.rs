//! Manage the Mote Plymouth boot splash switch in systemd-boot entries.
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process,
};

pub const DEFAULT_ENTRIES_DIR: &str = "/boot/loader/entries";
const SPLASH: &str = "splash";
const DISABLED: &str = "plymouth.enable=0";

pub fn entries(dir: &Path) -> Result<Vec<PathBuf>, String> {
    let read = fs::read_dir(dir)
        .map_err(|e| format!("no Mote boot entries found in {} ({e})", dir.display()))?;
    let mut result = Vec::new();
    for entry in read {
        let entry = entry.map_err(|e| format!("cannot read {}: {e}", dir.display()))?;
        let path = entry.path();
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if name.starts_with("mote-linux") && name.ends_with(".conf") && path.is_file() {
            result.push(path);
        }
    }
    result.sort();
    if result.is_empty() {
        return Err(format!("no Mote boot entries found in {}", dir.display()));
    }
    Ok(result)
}

fn options_line(text: &str) -> Option<&str> {
    text.lines()
        .find(|line| line.split_whitespace().next() == Some("options"))
}

pub fn state(dir: &Path) -> Result<bool, String> {
    let entries = entries(dir)?;
    let primary = entries
        .iter()
        .find(|p| p.file_name().and_then(|n| n.to_str()) == Some("mote-linux.conf"))
        .unwrap_or(&entries[0]);
    let text = fs::read_to_string(primary)
        .map_err(|e| format!("cannot read {}: {e}", primary.display()))?;
    let line = options_line(&text)
        .ok_or_else(|| format!("boot entry has no options line: {}", primary.display()))?;
    let tokens: Vec<&str> = line.split_whitespace().collect();
    Ok(tokens.contains(&SPLASH) && !tokens.contains(&DISABLED))
}

pub fn edit_entry_text(text: &str, enabled: bool) -> Result<String, String> {
    let mut lines = Vec::new();
    let mut found = false;
    for line in text.lines() {
        let mut words = line.split_whitespace();
        if words.next() == Some("options") {
            found = true;
            let mut tokens: Vec<&str> = words
                .filter(|token| *token != SPLASH && *token != DISABLED)
                .collect();
            tokens.push(if enabled { SPLASH } else { DISABLED });
            lines.push(format!("options {}", tokens.join(" ")));
        } else {
            lines.push(line.to_owned());
        }
    }
    if !found {
        return Err("boot entry has no options line".into());
    }
    Ok(format!("{}\n", lines.join("\n")))
}

fn write_entry(path: &Path, content: &str) -> Result<(), String> {
    let previous =
        fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    if previous == content {
        return Ok(());
    }
    let metadata =
        fs::metadata(path).map_err(|e| format!("cannot stat {}: {e}", path.display()))?;
    let mode = metadata.permissions().mode() & 0o777;
    let mut backup = path.as_os_str().to_owned();
    backup.push(".bak");
    fs::write(&backup, &previous).map_err(|e| {
        format!(
            "cannot write backup {}: {e}",
            PathBuf::from(&backup).display()
        )
    })?;
    let parent = path
        .parent()
        .ok_or_else(|| format!("invalid boot entry path: {}", path.display()))?;
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| format!("invalid boot entry path: {}", path.display()))?;
    let temp = parent.join(format!(".{name}.tmp.{}", process::id()));
    let _ = fs::remove_file(&temp);
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(&temp)
        .map_err(|e| format!("cannot open {}: {e}", temp.display()))?;
    let result = (|| -> io::Result<()> {
        file.write_all(content.as_bytes())?;
        file.sync_all()?;
        file.set_permissions(fs::Permissions::from_mode(mode))?;
        fs::rename(&temp, path)
    })();
    if let Err(e) = result {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot write {}: {e}", path.display()));
    }
    Ok(())
}

/// Returns the entries that would change or were changed.
pub fn apply(dir: &Path, enabled: bool, dry_run: bool) -> Result<Vec<PathBuf>, String> {
    let entries = entries(dir)?;
    let mut changes = Vec::new();
    for path in entries {
        let text = fs::read_to_string(&path)
            .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
        let updated =
            edit_entry_text(&text, enabled).map_err(|e| format!("{}: {e}", path.display()))?;
        if updated != text {
            changes.push(path);
        }
    }
    if !dry_run {
        for path in &changes {
            let text = fs::read_to_string(path)
                .map_err(|e| format!("cannot read {}: {e}", path.display()))?;
            let updated =
                edit_entry_text(&text, enabled).map_err(|e| format!("{}: {e}", path.display()))?;
            write_entry(path, &updated)?;
        }
    }
    Ok(changes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mote-boot-test-{name}-{}-{}",
            process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    const MAIN: &str = "title   Mote Linux\nlinux   /vmlinuz-linux\ninitrd  /initramfs-linux.img\noptions root=UUID=abc rw quiet splash\n";
    const FALLBACK: &str = "title   Mote Linux (fallback)\noptions root=UUID=abc rw quiet splash\n";
    const OTHER: &str = "title Other OS\noptions root=UUID=def rw quiet splash\n";

    #[test]
    fn toggles_mote_entries_only() {
        let dir = temp_dir("toggle");
        fs::write(dir.join("mote-linux.conf"), MAIN).unwrap();
        fs::write(dir.join("mote-linux-fallback.conf"), FALLBACK).unwrap();
        fs::write(dir.join("other.conf"), OTHER).unwrap();
        fs::write(dir.join("mote-rescue.conf"), "options console\n").unwrap();

        assert!(state(&dir).unwrap());
        let changed = apply(&dir, false, false).unwrap();
        assert_eq!(changed.len(), 2);
        let main = fs::read_to_string(dir.join("mote-linux.conf")).unwrap();
        assert!(main.contains("plymouth.enable=0"));
        assert!(!main.contains("splash"));
        assert!(main.contains("quiet"));
        assert_eq!(
            fs::read_to_string(dir.join("other.conf")).unwrap(),
            OTHER,
            "non-Mote entries must not be touched"
        );
        assert!(!state(&dir).unwrap());
        assert!(
            fs::read_to_string(dir.join("mote-linux.conf.bak"))
                .unwrap()
                .contains("splash")
        );

        let changed = apply(&dir, true, false).unwrap();
        assert_eq!(changed.len(), 2);
        let main = fs::read_to_string(dir.join("mote-linux.conf")).unwrap();
        assert!(main.contains("splash"));
        assert!(!main.contains("plymouth.enable=0"));
        assert!(state(&dir).unwrap());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn idempotent_and_dry_run() {
        let dir = temp_dir("idempotent");
        fs::write(dir.join("mote-linux.conf"), MAIN).unwrap();
        assert!(apply(&dir, true, false).unwrap().is_empty());
        let changed = apply(&dir, false, true).unwrap();
        assert_eq!(changed.len(), 1);
        assert_eq!(
            fs::read_to_string(dir.join("mote-linux.conf")).unwrap(),
            MAIN
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_options_or_entries_are_errors() {
        let dir = temp_dir("invalid");
        assert!(state(&dir).is_err());
        fs::write(
            dir.join("mote-linux.conf"),
            "title Mote\nlinux /vmlinuz-linux\n",
        )
        .unwrap();
        assert!(state(&dir).is_err());
        assert!(apply(&dir, false, false).is_err());
        let _ = fs::remove_dir_all(&dir);
        assert!(edit_entry_text("title only\n", false).is_err());
    }
}

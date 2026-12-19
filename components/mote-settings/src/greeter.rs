//! Login greeter configuration shared by `mote-config` and `mote-system-config`.
//!
//! The file is `/etc/greetd/config.toml`. User-facing CLI reads it without
//! privileges and delegates writes to the privileged helper, mirroring
//! `boot.splash`. All writes preserve unrelated config lines, keep a `.bak`
//! backup and replace only the `[default_session]` command string.
use std::{
    fs,
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process,
};

pub const DEFAULT_CONFIG: &str = "/etc/greetd/config.toml";
pub const THEMES: [&str; 2] = ["mote", "classic"];
pub const ON_OFF: [&str; 2] = ["on", "off"];
pub const MOTE_THEME: &str = "border=lightblue;text=white;time=gray;title=lightcyan;greet=lightcyan;prompt=lightcyan;input=white;action=gray;button=lightblue;container=black";
pub const MOTE_TITLE: &str = "Mote Linux";
pub const MOTE_GREETING: &str = "MOTE GRID  //  SIGN IN";
pub const CLASSIC_GREETING: &str = "Mote Linux";
pub const TIME_FORMAT: &str = "%Y-%m-%d %H:%M";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LoginState {
    pub theme: String,
    pub remember: bool,
    pub asterisks: bool,
}

impl Default for LoginState {
    fn default() -> Self {
        Self {
            theme: "mote".into(),
            remember: true,
            asterisks: true,
        }
    }
}

impl LoginState {
    pub fn value(&self, key: &str) -> Option<String> {
        match key {
            "login.theme" => Some(self.theme.clone()),
            "login.remember" => Some(enabled_key(self.remember).into()),
            "login.asterisks" => Some(enabled_key(self.asterisks).into()),
            _ => None,
        }
    }
}

pub fn enabled_key(enabled: bool) -> &'static str {
    if enabled { "on" } else { "off" }
}

pub fn parse_on_off(key: &str, value: &str) -> Result<bool, String> {
    match value {
        "on" => Ok(true),
        "off" => Ok(false),
        other => Err(format!("invalid value for {key}: {other:?} (allowed: on, off)")),
    }
}

fn default_config_text() -> String {
    let command = format!(
        "tuigreet --time --time-format '{}' --title --custom-title '{}' --greeting '{}' --greet-align center --width 64 --window-padding 2 --container-padding 2 --prompt-padding 1 --remember --asterisks --theme '{}' --cmd /usr/bin/mote-session",
        TIME_FORMAT, MOTE_TITLE, MOTE_GREETING, MOTE_THEME
    );
    format!(
        "[terminal]\nvt = 1\n\n[default_session]\ncommand = \"{}\"\nuser = \"greeter\"\n",
        toml_escape(&command)
    )
}

fn toml_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if c.is_control() => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

fn parse_basic_string(raw: &str) -> Result<String, String> {
    let Some(inner) = raw.strip_prefix('"').and_then(|s| s.strip_suffix('"')) else {
        return Err("expected a double-quoted TOML string".into());
    };
    let mut out = String::with_capacity(inner.len());
    let mut chars = inner.chars();
    while let Some(ch) = chars.next() {
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next() {
            Some('"') => out.push('"'),
            Some('\\') => out.push('\\'),
            Some('n') => out.push('\n'),
            Some('r') => out.push('\r'),
            Some('t') => out.push('\t'),
            Some(other) => {
                return Err(format!("unsupported escape sequence \\{other} in command"));
            }
            None => return Err("dangling escape in command".into()),
        }
    }
    Ok(out)
}

fn command_from_config(text: &str) -> Result<String, String> {
    let mut section = "";
    let mut found: Option<String> = None;
    for (index, line) in text.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed;
            continue;
        }
        if section != "[default_session]" {
            continue;
        }
        let Some(rest) = trimmed.strip_prefix("command") else {
            continue;
        };
        let rest = rest.trim_start();
        let Some(rhs) = rest.strip_prefix('=') else {
            continue;
        };
        if found.is_some() {
            return Err("multiple [default_session] command entries".into());
        }
        found = Some(
            parse_basic_string(rhs.trim())
                .map_err(|e| format!("line {}: {e}", index + 1))?,
        );
    }
    found.ok_or_else(|| "missing [default_session] command in greeter config".into())
}

fn replace_command_line(text: &str, command: &str) -> Result<String, String> {
    let mut section = "";
    let mut replaced = false;
    let mut lines = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with('[') && trimmed.ends_with(']') {
            section = trimmed;
        }
        if section == "[default_session]" && !replaced {
            if let Some(rest) = trimmed.strip_prefix("command") {
                let rest = rest.trim_start();
                if rest.starts_with('=') {
                    let indent = &line[..line.len() - line.trim_start().len()];
                    lines.push(format!(
                        "{indent}command = \"{}\"",
                        toml_escape(command)
                    ));
                    replaced = true;
                    continue;
                }
            }
        }
        lines.push(line.to_owned());
    }
    if !replaced {
        return Err("missing [default_session] command in greeter config".into());
    }
    let mut out = lines.join("\n");
    if text.ends_with('\n') {
        out.push('\n');
    }
    Ok(out)
}

fn split_words(command: &str) -> Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut current = String::new();
    let mut in_word = false;
    let mut quote: Option<char> = None;
    let mut chars = command.chars();
    while let Some(ch) = chars.next() {
        match quote {
            Some('\'') => {
                if ch == '\'' {
                    quote = None;
                } else {
                    current.push(ch);
                }
                in_word = true;
            }
            Some('"') => {
                if ch == '"' {
                    quote = None;
                } else if ch == '\\' {
                    let Some(next) = chars.next() else {
                        return Err("dangling escape in greeter command".into());
                    };
                    current.push(next);
                } else {
                    current.push(ch);
                }
                in_word = true;
            }
            Some(_) => unreachable!(),
            None => match ch {
                '\'' | '"' => {
                    quote = Some(ch);
                    in_word = true;
                }
                '\\' => {
                    let Some(next) = chars.next() else {
                        return Err("dangling escape in greeter command".into());
                    };
                    current.push(next);
                    in_word = true;
                }
                c if c.is_whitespace() => {
                    if in_word {
                        words.push(std::mem::take(&mut current));
                        in_word = false;
                    }
                }
                c => {
                    current.push(c);
                    in_word = true;
                }
            },
        }
    }
    if quote.is_some() {
        return Err("unterminated quote in greeter command".into());
    }
    if in_word {
        words.push(current);
    }
    Ok(words)
}

fn shell_quote(word: &str) -> String {
    if !word.is_empty()
        && word
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_@%+=:,./-".contains(c))
    {
        word.to_owned()
    } else {
        format!("'{}'", word.replace('\'', "'\\''"))
    }
}

fn is_tuigreet(word: &str) -> bool {
    word == "tuigreet" || word.ends_with("/tuigreet")
}

fn is_visual_value_flag(word: &str) -> bool {
    matches!(
        word,
        "--theme"
            | "--custom-title"
            | "--greeting"
            | "--greet-align"
            | "--width"
            | "--window-padding"
            | "--container-padding"
            | "--prompt-padding"
    )
}

fn strip_visual(tokens: Vec<String>) -> Vec<String> {
    let mut out = Vec::with_capacity(tokens.len());
    let mut index = 0;
    while index < tokens.len() {
        let word = &tokens[index];
        if word == "--title" {
            index += 1;
            continue;
        }
        if is_visual_value_flag(word) {
            let has_value = tokens
                .get(index + 1)
                .is_some_and(|value| !value.starts_with("--"));
            index += if has_value { 2 } else { 1 };
            continue;
        }
        out.push(word.clone());
        index += 1;
    }
    out
}

fn insert_before_cmd(tokens: &mut Vec<String>, extra: Vec<String>) {
    if extra.is_empty() {
        return;
    }
    if let Some(position) = tokens.iter().position(|word| word == "--cmd") {
        tokens.splice(position..position, extra);
    } else {
        tokens.extend(extra);
    }
}

fn parse_tokens_state(tokens: &[String]) -> LoginState {
    let mut theme = "classic".to_string();
    for pair in tokens.windows(2) {
        if pair[0] == "--theme" {
            theme = if pair[1] == MOTE_THEME {
                "mote".into()
            } else {
                "custom".into()
            };
        }
    }
    LoginState {
        theme,
        remember: tokens.iter().any(|word| word == "--remember"),
        asterisks: tokens.iter().any(|word| word == "--asterisks"),
    }
}

fn state_from_text(text: &str) -> Result<(LoginState, Vec<String>), String> {
    let command = command_from_config(text)?;
    let tokens = split_words(&command)?;
    let Some(first) = tokens.first() else {
        return Err("empty [default_session] command in greeter config".into());
    };
    if !is_tuigreet(first) {
        return Err(format!(
            "greeter command must start with tuigreet, got {first:?}"
        ));
    }
    let state = parse_tokens_state(&tokens);
    Ok((state, tokens))
}

pub fn state_at(path: &Path) -> Result<LoginState, String> {
    match fs::read_to_string(path) {
        Ok(text) => state_from_text(&text).map(|(state, _)| state),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(LoginState::default()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

pub fn validate_at(path: &Path) -> Result<(), String> {
    match fs::read_to_string(path) {
        Ok(text) => state_from_text(&text).map(|_| ()),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(error) => Err(format!("cannot read {}: {error}", path.display())),
    }
}

fn backup_path(path: &Path) -> PathBuf {
    let mut backup = path.as_os_str().to_os_string();
    backup.push(".bak");
    PathBuf::from(backup)
}

fn write_config(path: &Path, content: &str, previous: Option<&str>) -> Result<(), String> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(format!("refusing to replace symlink {}", path.display()));
    }
    let mode = match fs::metadata(path) {
        Ok(meta) => meta.permissions().mode() & 0o777,
        Err(error) if error.kind() == io::ErrorKind::NotFound => 0o644,
        Err(error) => return Err(format!("cannot inspect {}: {error}", path.display())),
    };
    let parent = path
        .parent()
        .ok_or_else(|| format!("invalid greeter config path: {}", path.display()))?;
    fs::create_dir_all(parent).map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
    if let Some(previous) = previous {
        let backup = backup_path(path);
        if let Ok(meta) = fs::symlink_metadata(&backup)
            && meta.file_type().is_symlink()
        {
            return Err(format!("refusing to overwrite symlink {}", backup.display()));
        }
        fs::write(&backup, previous)
            .map_err(|e| format!("cannot write backup {}: {e}", backup.display()))?;
        fs::set_permissions(&backup, fs::Permissions::from_mode(mode))
            .map_err(|e| format!("cannot set backup permissions {}: {e}", backup.display()))?;
    }
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("invalid greeter config path: {}", path.display()))?;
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
        fs::set_permissions(&temp, fs::Permissions::from_mode(mode))?;
        fs::rename(&temp, path)
    })();
    if let Err(error) = result {
        let _ = fs::remove_file(&temp);
        return Err(format!("cannot write {}: {error}", path.display()));
    }
    Ok(())
}

/// Apply login greeter changes to `path`. Keys use the `login.*` form; `None`
/// resets a key to its default. Returns changed paths (empty when nothing
/// changed) and does not write in dry-run mode.
pub fn apply_at(
    path: &Path,
    changes: &[(String, Option<String>)],
    dry_run: bool,
) -> Result<Vec<PathBuf>, String> {
    if let Ok(meta) = fs::symlink_metadata(path)
        && meta.file_type().is_symlink()
    {
        return Err(format!("refusing to replace symlink {}", path.display()));
    }
    let original = match fs::read_to_string(path) {
        Ok(text) => Some(text),
        Err(error) if error.kind() == io::ErrorKind::NotFound => None,
        Err(error) => return Err(format!("cannot read {}: {error}", path.display())),
    };
    let base_text = original.clone().unwrap_or_else(default_config_text);
    let (current, mut tokens) = state_from_text(&base_text)?;

    let mut theme_change: Option<String> = None;
    let mut remember_change: Option<bool> = None;
    let mut asterisks_change: Option<bool> = None;
    for (key, value) in changes {
        match key.as_str() {
            "login.theme" => {
                let theme = value.clone().unwrap_or_else(|| "mote".into());
                if !THEMES.contains(&theme.as_str()) {
                    return Err(format!(
                        "invalid value for login.theme: {theme:?} (allowed: mote, classic)"
                    ));
                }
                theme_change = Some(theme);
            }
            "login.remember" => {
                let value = value.as_deref().unwrap_or("on");
                remember_change = Some(parse_on_off("login.remember", value)?);
            }
            "login.asterisks" => {
                let value = value.as_deref().unwrap_or("on");
                asterisks_change = Some(parse_on_off("login.asterisks", value)?);
            }
            other => return Err(format!("unknown login key: {other}")),
        }
    }

    if let Some(theme) = &theme_change {
        tokens = strip_visual(tokens);
        tokens.retain(|word| word != "--remember" && word != "--asterisks");
        let remember = remember_change.unwrap_or(current.remember);
        let asterisks = asterisks_change.unwrap_or(current.asterisks);
        let mut managed = Vec::new();
        if theme == "mote" {
            managed.extend([
                "--title".to_string(),
                "--custom-title".to_string(),
                MOTE_TITLE.to_string(),
                "--greeting".to_string(),
                MOTE_GREETING.to_string(),
                "--greet-align".to_string(),
                "center".to_string(),
                "--width".to_string(),
                "64".to_string(),
                "--window-padding".to_string(),
                "2".to_string(),
                "--container-padding".to_string(),
                "2".to_string(),
                "--prompt-padding".to_string(),
                "1".to_string(),
            ]);
        } else {
            managed.extend([
                "--greeting".to_string(),
                CLASSIC_GREETING.to_string(),
            ]);
        }
        if remember {
            managed.push("--remember".to_string());
        }
        if asterisks {
            managed.push("--asterisks".to_string());
        }
        if theme == "mote" {
            managed.extend(["--theme".to_string(), MOTE_THEME.to_string()]);
        }
        insert_before_cmd(&mut tokens, managed);
    } else {
        if let Some(remember) = remember_change {
            tokens.retain(|word| word != "--remember");
            if remember {
                insert_before_cmd(&mut tokens, vec!["--remember".into()]);
            }
        }
        if let Some(asterisks) = asterisks_change {
            tokens.retain(|word| word != "--asterisks");
            if asterisks {
                insert_before_cmd(&mut tokens, vec!["--asterisks".into()]);
            }
        }
    }

    let command = tokens
        .iter()
        .map(|word| shell_quote(word))
        .collect::<Vec<_>>()
        .join(" ");
    let new_text = replace_command_line(&base_text, &command)?;
    if original.as_deref() == Some(new_text.as_str()) {
        return Ok(Vec::new());
    }
    if !dry_run {
        write_config(path, &new_text, original.as_deref())?;
    }
    Ok(vec![path.to_path_buf()])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_path(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mote-greeter-test-{name}-{}-{}",
            process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(&dir).unwrap();
        dir.join("config.toml")
    }

    #[test]
    fn missing_config_defaults_and_theme_round_trip() {
        let path = temp_path("round-trip");
        let state = state_at(&path).unwrap();
        assert_eq!(state, LoginState::default());
        assert_eq!(state.value("login.theme").as_deref(), Some("mote"));
        assert_eq!(state.value("login.remember").as_deref(), Some("on"));
        assert_eq!(state.value("login.asterisks").as_deref(), Some("on"));

        let dry = apply_at(
            &path,
            &[("login.theme".into(), Some("classic".into()))],
            true,
        )
        .unwrap();
        assert_eq!(dry, vec![path.clone()]);
        assert!(!path.exists());

        apply_at(
            &path,
            &[("login.theme".into(), Some("classic".into()))],
            false,
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("--greeting 'Mote Linux'"));
        assert!(!text.contains("--theme"));
        assert!(text.contains("--remember --asterisks --cmd /usr/bin/mote-session"));
        assert_eq!(state_at(&path).unwrap().theme, "classic");

        apply_at(&path, &[("login.theme".into(), Some("mote".into()))], false).unwrap();
        assert_eq!(fs::read_to_string(&path).unwrap(), default_config_text());
        assert!(fs::read_to_string(backup_path(&path))
            .unwrap()
            .contains("--greeting 'Mote Linux'"));
        assert_eq!(state_at(&path).unwrap().theme, "mote");
    }

    #[test]
    fn toggles_preserve_unrelated_flags_comments_and_custom_theme() {
        let path = temp_path("preserve");
        let initial = "[terminal]\nvt = 1\n# keep me\n\n[default_session]\ncommand = \"tuigreet --theme 'border=red' --user-menu --remember --cmd /usr/bin/mote-session\"\nuser = \"greeter\"\n";
        fs::write(&path, initial).unwrap();
        assert_eq!(state_at(&path).unwrap().theme, "custom");

        apply_at(
            &path,
            &[
                ("login.remember".into(), Some("off".into())),
                ("login.asterisks".into(), Some("on".into())),
            ],
            false,
        )
        .unwrap();
        let text = fs::read_to_string(&path).unwrap();
        assert!(text.contains("# keep me"));
        assert!(text.contains("--theme border=red"));
        assert!(text.contains("--user-menu"));
        assert!(!text.contains("--remember"));
        assert!(text.contains("--asterisks"));
        let state = state_at(&path).unwrap();
        assert_eq!(state.theme, "custom");
        assert!(!state.remember);
        assert!(state.asterisks);

        apply_at(
            &path,
            &[
                ("login.remember".into(), None),
                ("login.asterisks".into(), None),
            ],
            false,
        )
        .unwrap();
        let state = state_at(&path).unwrap();
        assert!(state.remember);
        assert!(state.asterisks);
        assert!(fs::read_to_string(&path).unwrap().contains("--theme border=red"));
    }

    #[test]
    fn dry_run_and_invalid_configs_are_safe() {
        let path = temp_path("invalid");
        let custom = "[terminal]\nvt = 1\n\n[default_session]\ncommand = \"agreety --cmd /bin/sh\"\nuser = \"greeter\"\n";
        fs::write(&path, custom).unwrap();
        assert!(state_at(&path).is_err());
        assert!(validate_at(&path).is_err());
        assert!(apply_at(&path, &[("login.theme".into(), Some("mote".into()))], false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), custom);

        fs::write(&path, "[terminal]\nvt = 1\n").unwrap();
        assert!(state_at(&path).is_err());
        fs::write(&path, default_config_text()).unwrap();
        let untouched = apply_at(
            &path,
            &[("login.theme".into(), Some("mote".into()))],
            false,
        )
        .unwrap();
        assert!(untouched.is_empty());
        assert!(!backup_path(&path).exists());
    }

    #[test]
    fn preserves_permissions_and_rejects_symlink() {
        use std::os::unix::fs::symlink;

        let path = temp_path("permissions");
        fs::write(&path, default_config_text()).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o600)).unwrap();
        apply_at(
            &path,
            &[("login.remember".into(), Some("off".into()))],
            false,
        )
        .unwrap();
        assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o600);
        assert_eq!(
            fs::metadata(backup_path(&path))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o600
        );

        let link = temp_path("symlink");
        fs::remove_file(&link).ok();
        symlink(&path, &link).unwrap();
        let before = fs::read_to_string(&path).unwrap();
        assert!(apply_at(&link, &[("login.theme".into(), Some("mote".into()))], false).is_err());
        assert_eq!(fs::read_to_string(&path).unwrap(), before);
    }

    #[test]
    fn tokenizer_and_quoting_handle_spaces_and_semicolons() {
        let words = split_words(
            "tuigreet --time-format '%Y-%m-%d %H:%M' --theme 'a=1;b=2' --cmd /usr/bin/mote-session",
        )
        .unwrap();
        assert_eq!(words[2], "%Y-%m-%d %H:%M");
        assert_eq!(words[4], "a=1;b=2");
        assert_eq!(shell_quote("%Y-%m-%d %H:%M"), "'%Y-%m-%d %H:%M'");
        assert_eq!(shell_quote("a=1;b=2"), "'a=1;b=2'");
        assert_eq!(shell_quote("/usr/bin/mote-session"), "/usr/bin/mote-session");
        assert!(split_words("tuigreet --greeting 'unterminated").is_err());
    }
}

use mote_settings::boot::{self, DEFAULT_ENTRIES_DIR};
use mote_settings::{greeter, screensaver, wallpaper};
use mote_style::{Accent, Style};
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    process,
};

const KEYS: [&str; 15] = [
    "appearance.mode",
    "appearance.accent",
    "appearance.motion",
    "launcher.program",
    "bar.provider",
    "boot.splash",
    "login.theme",
    "login.remember",
    "login.asterisks",
    "wallpaper.image",
    "wallpaper.mode",
    "wallpaper.color",
    "screensaver.enabled",
    "screensaver.timeout",
    "screensaver.lock_timeout",
];

unsafe extern "C" {
    fn geteuid() -> u32;
}

fn is_root() -> bool {
    unsafe { geteuid() == 0 }
}

fn boot_dir() -> &'static Path {
    Path::new(DEFAULT_ENTRIES_DIR)
}

fn boot_splash() -> Result<String, String> {
    boot::state(boot_dir()).map(|enabled| if enabled { "on" } else { "off" }.to_owned())
}

fn greeter_path() -> PathBuf {
    PathBuf::from(greeter::DEFAULT_CONFIG)
}

fn login_state() -> Result<greeter::LoginState, String> {
    greeter::state_at(Path::new(greeter::DEFAULT_CONFIG))
}

fn privileged(key: &str) -> bool {
    key == "boot.splash" || key.starts_with("login.")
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

fn appearance_path() -> Result<PathBuf, String> {
    config_home()
        .map(|p| p.join("mote/appearance"))
        .ok_or_else(|| "XDG_CONFIG_HOME/HOME is not set to an absolute path".into())
}

fn launcher_path() -> Result<PathBuf, String> {
    config_home()
        .map(|p| p.join("mote/launcher"))
        .ok_or_else(|| "XDG_CONFIG_HOME/HOME is not set to an absolute path".into())
}

fn bar_path() -> Result<PathBuf, String> {
    config_home()
        .map(|p| p.join("mote/bar"))
        .ok_or_else(|| "XDG_CONFIG_HOME/HOME is not set to an absolute path".into())
}

fn available(name: &str) -> bool {
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| {
        p.is_absolute()
            && p.join(name)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}

fn accented_keys() -> Vec<&'static str> {
    Accent::ALL.iter().map(|a| a.key()).collect()
}

fn mode() -> &'static str {
    if Style::default().dark {
        "dark"
    } else {
        "light"
    }
}

fn wallpaper_path() -> Result<PathBuf, String> {
    wallpaper::config_path()
}

fn default_value(key: &str) -> Result<&'static str, String> {
    match key {
        "appearance.mode" => Ok(mode()),
        "appearance.accent" => Ok(Style::default().accent.key()),
        "appearance.motion" => Ok(if Style::default().reduced_motion {
            "reduced"
        } else {
            "normal"
        }),
        "launcher.program" => Ok("auto"),
        "bar.provider" => Ok("mote-shell"),
        "boot.splash" => Ok("on"),
        "login.theme" => Ok("mote"),
        "login.remember" | "login.asterisks" => Ok("on"),
        "wallpaper.image" => Ok(wallpaper::DEFAULT_IMAGE),
        "wallpaper.mode" => Ok(wallpaper::DEFAULT_MODE),
        "wallpaper.color" => Ok(wallpaper::DEFAULT_COLOR),
        "screensaver.enabled" => Ok(screensaver::enabled_key(screensaver::DEFAULT_ENABLED)),
        "screensaver.timeout" => Ok(screensaver::DEFAULT_TIMEOUT_TEXT),
        "screensaver.lock_timeout" => Ok(screensaver::DEFAULT_LOCK_TIMEOUT_TEXT),
        _ => Err(format!("unknown key: {key}")),
    }
}

fn allowed(key: &str) -> Result<Vec<&'static str>, String> {
    match key {
        "appearance.mode" => Ok(vec!["light", "dark"]),
        "appearance.accent" => Ok(accented_keys()),
        "appearance.motion" => Ok(vec!["normal", "reduced"]),
        "launcher.program" => Ok(vec!["auto", "fuzzel", "mote-launcher"]),
        "bar.provider" => Ok(vec!["ironbar", "mote-shell"]),
        "boot.splash" => Ok(vec!["on", "off"]),
        "login.theme" => Ok(greeter::THEMES.to_vec()),
        "login.remember" | "login.asterisks" => Ok(greeter::ON_OFF.to_vec()),
        "wallpaper.image" => Ok(vec![]),
        "wallpaper.mode" => Ok(wallpaper::MODES.to_vec()),
        "wallpaper.color" => Ok(vec![]),
        "screensaver.enabled" => Ok(vec!["on", "off"]),
        "screensaver.timeout" | "screensaver.lock_timeout" => Ok(vec![]),
        _ => Err(format!("unknown key: {key}")),
    }
}

fn description(key: &str) -> &'static str {
    match key {
        "appearance.mode" => "界面明暗模式（浅色/深色）",
        "appearance.accent" => "界面强调色",
        "appearance.motion" => "是否减少动画",
        "launcher.program" => "面板/快捷键使用的应用启动器",
        "bar.provider" => "顶栏 provider（默认 mote-shell；缺失/崩溃自动回退 ironbar）",
        "boot.splash" => "开机 Plymouth 启动画面/动画（需系统授权，重启生效）",
        "login.theme" => "登录界面样式：mote（Mote Grid 主题）或 classic（经典 tuigreet；需系统授权，下次注销/重启生效）",
        "login.remember" => "登录界面记住上次用户名（需系统授权，下次注销/重启生效）",
        "login.asterisks" => "登录密码输入显示星号反馈（需系统授权，下次注销/重启生效）",
        "wallpaper.image" => "桌面壁纸图片绝对路径（PNG/JPEG）；修改后运行 mote-wallpaper apply",
        "wallpaper.mode" => "壁纸缩放方式",
        "wallpaper.color" => "壁纸底色（六位十六进制 RRGGBB）",
        "screensaver.enabled" => "是否显示 Mote Grid 空闲屏保动画（不关闭 swaylock 锁屏）",
        "screensaver.timeout" => "空闲多少秒后显示屏保（30–86400；须小于 lock_timeout）",
        "screensaver.lock_timeout" => "空闲多少秒后交给 swaylock 锁屏（60–86400；须大于 timeout）",
        _ => "",
    }
}

fn reload_hint(key: &str) -> &'static str {
    match key {
        "appearance.mode" | "appearance.accent" | "appearance.motion" => "relogin",
        "launcher.program" => "next-launch",
        "bar.provider" => "relogin",
        "boot.splash" => "reboot",
        "login.theme" | "login.remember" | "login.asterisks" => "relogin",
        "wallpaper.image" | "wallpaper.mode" | "wallpaper.color" => "wallpaper",
        "screensaver.enabled" | "screensaver.timeout" | "screensaver.lock_timeout" => "relogin",
        _ => "none",
    }
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    match fs::read_to_string(path) {
        Ok(text) => Ok(Some(text)),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("cannot read {}: {e}", path.display())),
    }
}

fn line_key(line: &str) -> Option<&str> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.starts_with('#') {
        return None;
    }
    trimmed.split_once('=').map(|(k, _)| k.trim())
}

fn validate_appearance_text(text: &str) -> Result<(), String> {
    let accents = accented_keys();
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
            "mode" if value == "light" || value == "dark" => {}
            "mode" => {
                return Err(format!(
                    "line {}: appearance.mode must be light or dark, got {value:?}",
                    index + 1
                ));
            }
            "accent" if accents.contains(&value) => {}
            "accent" => {
                return Err(format!(
                    "line {}: appearance.accent must be one of {}, got {value:?}",
                    index + 1,
                    accents.join(", ")
                ));
            }
            "motion" if value == "normal" || value == "reduced" => {}
            "motion" => {
                return Err(format!(
                    "line {}: appearance.motion must be normal or reduced, got {value:?}",
                    index + 1
                ));
            }
            _ => {}
        }
    }
    Ok(())
}

fn launcher_program() -> Result<String, String> {
    let path = launcher_path()?;
    let Some(text) = read_text(&path)? else {
        return Ok("auto".into());
    };
    let value = text.trim();
    if value.is_empty() {
        return Ok("auto".into());
    }
    match value {
        "auto" | "fuzzel" | "mote-launcher" => Ok(value.into()),
        other => Err(format!(
            "launcher.program must be auto, fuzzel or mote-launcher, got {other:?}"
        )),
    }
}

fn bar_provider() -> Result<String, String> {
    let path = bar_path()?;
    let Some(text) = read_text(&path)? else {
        return Ok("mote-shell".into());
    };
    let mut value = None;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some((key, raw)) = trimmed.split_once('=')
            && key.trim() == "provider"
        {
            value = Some(raw.trim().to_string());
        }
    }
    match value.as_deref() {
        None | Some("") | Some("mote-shell") => Ok("mote-shell".into()),
        Some("ironbar") => Ok("ironbar".into()),
        Some(other) => Err(format!(
            "bar.provider must be mote-shell or ironbar, got {other:?}"
        )),
    }
}

fn current_value(key: &str) -> Result<String, String> {
    match key {
        "appearance.mode" => Ok(if Style::load().dark { "dark" } else { "light" }.into()),
        "appearance.accent" => Ok(Style::load().accent.key().into()),
        "appearance.motion" => Ok(if Style::load().reduced_motion {
            "reduced"
        } else {
            "normal"
        }
        .into()),
        "launcher.program" => launcher_program(),
        "bar.provider" => bar_provider(),
        "boot.splash" => boot_splash(),
        "login.theme" | "login.remember" | "login.asterisks" => {
            login_state()?.value(key).ok_or_else(|| format!("unknown key: {key}"))
        }
        "wallpaper.image" => Ok(wallpaper::load()?.image),
        "wallpaper.mode" => Ok(wallpaper::load()?.mode),
        "wallpaper.color" => Ok(wallpaper::load()?.color),
        "screensaver.enabled" => Ok(screensaver::enabled_key(screensaver::load()?.enabled).into()),
        "screensaver.timeout" => Ok(screensaver::load()?.timeout.to_string()),
        "screensaver.lock_timeout" => Ok(screensaver::load()?.lock_timeout.to_string()),
        _ => Err(format!("unknown key: {key}")),
    }
}

fn file_for(key: &str) -> Result<PathBuf, String> {
    match key {
        "appearance.mode" | "appearance.accent" | "appearance.motion" => appearance_path(),
        "launcher.program" => launcher_path(),
        "bar.provider" => bar_path(),
        "boot.splash" => Ok(PathBuf::from(DEFAULT_ENTRIES_DIR)),
        "login.theme" | "login.remember" | "login.asterisks" => Ok(greeter_path()),
        "wallpaper.image" | "wallpaper.mode" | "wallpaper.color" => wallpaper_path(),
        "screensaver.enabled" | "screensaver.timeout" | "screensaver.lock_timeout" => {
            screensaver::config_path()
        }
        _ => Err(format!("unknown key: {key}")),
    }
}

fn normalize_value(key: &str, value: &str) -> Result<String, String> {
    if let Some(field) = key.strip_prefix("wallpaper.") {
        return wallpaper::validate_field(field, value);
    }
    if let Some(field) = key.strip_prefix("screensaver.") {
        return screensaver::validate_field(field, value);
    }
    let allowed = allowed(key)?;
    if !allowed.contains(&value) {
        return Err(format!(
            "invalid value for {key}: {value:?} (allowed: {})",
            allowed.join(", ")
        ));
    }
    if key == "launcher.program" && value != "auto" && !available(value) {
        return Err(format!("launcher {value:?} is not executable in PATH"));
    }
    if key == "bar.provider" && value == "mote-shell" && !available(value) {
        return Err(format!("bar provider {value:?} is not executable in PATH"));
    }
    Ok(value.to_owned())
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

fn edit_lines(lines: &mut Vec<String>, key: &str, value: Option<&str>) {
    lines.retain(|line| line_key(line) != Some(key));
    if let Some(value) = value {
        lines.push(format!("{key}={value}"));
    }
}

fn normalized_lines(text: &str) -> Vec<String> {
    text.lines().map(str::to_owned).collect()
}

fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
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
    out.push('"');
    out
}

fn json_bool(value: bool) -> &'static str {
    if value { "true" } else { "false" }
}

fn parse_assignments(args: &[String]) -> Result<Vec<(String, String)>, String> {
    let mut pairs = Vec::new();
    for arg in args {
        let Some((key, value)) = arg.split_once('=') else {
            return Err(format!("expected key=value, got {arg:?}"));
        };
        if key.is_empty() || value.is_empty() {
            return Err(format!("expected key=value, got {arg:?}"));
        }
        if !KEYS.contains(&key) {
            return Err(format!("unknown key: {key}"));
        }
        let value = normalize_value(key, value)?;
        pairs.push((key.to_string(), value));
    }
    if pairs.is_empty() {
        return Err("set requires at least one key=value".into());
    }
    Ok(pairs)
}

fn apply_changes(
    changes: &[(String, Option<String>)],
    dry_run: bool,
) -> Result<(Vec<String>, String, String, String), String> {
    let mut appearance_lines: Option<Vec<String>> = None;
    let mut launcher_value: Option<Option<String>> = None;
    let mut bar_lines: Option<Vec<String>> = None;
    let mut boot_value: Option<Option<String>> = None;
    let mut login_changes: Vec<(String, Option<String>)> = Vec::new();
    let mut wallpaper_changes: Vec<(String, Option<String>)> = Vec::new();
    let mut screensaver_changes: Vec<(String, Option<String>)> = Vec::new();
    let mut reload = std::collections::BTreeSet::new();
    let mut changed = Vec::new();

    for (key, value) in changes {
        if key == "boot.splash" {
            boot_value = Some(value.clone());
            continue;
        }
        let old = current_value(key)?;
        let new_value = value.clone().unwrap_or_else(|| {
            default_value(key)
                .map(str::to_owned)
                .unwrap_or_else(|_| String::new())
        });
        if old == new_value {
            continue;
        }
        changed.push(key.clone());
        reload.insert(reload_hint(key));
        if let Some(short) = key.strip_prefix("wallpaper.") {
            wallpaper_changes.push((short.to_string(), value.clone()));
        } else if let Some(short) = key.strip_prefix("screensaver.") {
            screensaver_changes.push((short.to_string(), value.clone()));
        } else if key.starts_with("login.") {
            login_changes.push((key.clone(), value.clone()));
        } else if key.starts_with("appearance.") {
            let lines = match &mut appearance_lines {
                Some(lines) => lines,
                None => {
                    let path = appearance_path()?;
                    let text = read_text(&path)?.unwrap_or_default();
                    appearance_lines = Some(normalized_lines(&text));
                    appearance_lines.as_mut().unwrap()
                }
            };
            let short = key.strip_prefix("appearance.").unwrap();
            edit_lines(lines, short, value.as_deref());
        } else if key == "launcher.program" {
            launcher_value = Some(value.clone());
        } else if key == "bar.provider" {
            let lines = match &mut bar_lines {
                Some(lines) => lines,
                None => {
                    let path = bar_path()?;
                    let text = read_text(&path)?.unwrap_or_default();
                    bar_lines = Some(normalized_lines(&text));
                    bar_lines.as_mut().unwrap()
                }
            };
            edit_lines(lines, "provider", value.as_deref());
        }
    }

    let mut touched = Vec::new();
    if let Some(lines) = appearance_lines {
        let mut content = lines.join("\n");
        if !content.is_empty() {
            content.push('\n');
        }
        validate_appearance_text(&content)?;
        let path = appearance_path()?;
        touched.push(path.display().to_string());
        if !dry_run {
            write_atomic(&path, &content)?;
        }
    }
    if let Some(value) = launcher_value {
        let path = launcher_path()?;
        touched.push(path.display().to_string());
        if !dry_run {
            match value {
                Some(v) => write_atomic(&path, &format!("{v}\n"))?,
                None => {
                    if path.exists() {
                        fs::remove_file(&path)
                            .map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
                    }
                }
            }
        }
    }
    if let Some(lines) = bar_lines {
        let mut content = lines.join("\n");
        if !content.trim().is_empty() {
            content.push('\n');
        }
        let path = bar_path()?;
        touched.push(path.display().to_string());
        if !dry_run {
            if content.trim().is_empty() {
                if path.exists() {
                    fs::remove_file(&path)
                        .map_err(|e| format!("cannot remove {}: {e}", path.display()))?;
                }
            } else {
                write_atomic(&path, &content)?;
            }
        }
    }
    if !wallpaper_changes.is_empty() {
        let changes: Vec<(&str, Option<&str>)> = wallpaper_changes
            .iter()
            .map(|(field, value)| (field.as_str(), value.as_deref()))
            .collect();
        let path = wallpaper::update_fields(&changes, dry_run)?;
        touched.push(path.display().to_string());
    }
    if !screensaver_changes.is_empty() {
        let changes: Vec<(&str, Option<&str>)> = screensaver_changes
            .iter()
            .map(|(field, value)| (field.as_str(), value.as_deref()))
            .collect();
        let path = screensaver::update_fields(&changes, dry_run)?;
        touched.push(path.display().to_string());
    }
    let mut privileged_changed = false;
    let mut system_assignments: Vec<String> = Vec::new();
    if let Some(value) = boot_value {
        let old = current_value("boot.splash")?;
        let new_value = value.clone().unwrap_or_else(|| "on".into());
        if old != new_value {
            changed.push("boot.splash".into());
            reload.insert(reload_hint("boot.splash"));
            privileged_changed = true;
            let enabled = new_value == "on";
            let changed_paths = boot::apply(boot_dir(), enabled, true)?;
            if changed_paths.is_empty() {
                changed.pop();
            } else {
                for path in &changed_paths {
                    touched.push(path.display().to_string());
                }
                if !dry_run {
                    if is_root() {
                        boot::apply(boot_dir(), enabled, false)?;
                    } else {
                        system_assignments.push(format!("boot.splash={new_value}"));
                    }
                }
            }
        }
    }
    if !login_changes.is_empty() {
        let path = greeter_path();
        let changed_paths = greeter::apply_at(&path, &login_changes, true)?;
        if !changed_paths.is_empty() {
            privileged_changed = true;
            for path in &changed_paths {
                touched.push(path.display().to_string());
            }
            if !dry_run {
                if is_root() {
                    greeter::apply_at(&path, &login_changes, false)?;
                } else {
                    for (key, value) in &login_changes {
                        let desired = value.clone().unwrap_or_else(|| {
                            default_value(key)
                                .map(str::to_owned)
                                .unwrap_or_default()
                        });
                        system_assignments.push(format!("{key}={desired}"));
                    }
                }
            }
        }
    }
    if !system_assignments.is_empty() {
        let status = process::Command::new("pkexec")
            .arg("/usr/bin/mote-system-config")
            .arg("set")
            .args(&system_assignments)
            .status()
            .map_err(|e| {
                format!(
                    "system change requires authorization: cannot run pkexec ({e}); run 'sudo mote-system-config set {}'",
                    system_assignments.join(" ")
                )
            })?;
        if !status.success() {
            return Err("system authorization was denied or failed".into());
        }
    }
    let reload = if reload.is_empty() {
        "none".to_string()
    } else {
        reload.into_iter().collect::<Vec<_>>().join(",")
    };
    let scope = if privileged_changed { "system" } else { "user" };
    Ok((changed, reload, touched.join(","), scope.to_string()))
}

fn schema_json() -> String {
    let mut items = Vec::new();
    for key in KEYS {
        let allowed = allowed(key).unwrap_or_default();
        let allowed_json = allowed
            .iter()
            .map(|v| json_escape(v))
            .collect::<Vec<_>>()
            .join(",");
        let current = current_value(key).unwrap_or_else(|_| "unavailable".into());
        let default = default_value(key).unwrap_or_default();
        let file = file_for(key)
            .map(|p| p.display().to_string())
            .unwrap_or_default();
        let kind = match key {
            "wallpaper.image" => "path",
            "wallpaper.color" => "color",
            "screensaver.timeout" | "screensaver.lock_timeout" => "integer",
            _ => "enum",
        };
        items.push(format!(
            "{{\"key\":{},\"type\":{},\"values\":[{}],\"default\":{},\"current\":{},\"file\":{},\"reload\":{},\"privileged\":{},\"scope\":{},\"description\":{}}}",
            json_escape(key),
            json_escape(kind),
            allowed_json,
            json_escape(default),
            json_escape(&current),
            json_escape(&file),
            json_escape(reload_hint(key)),
            json_bool(privileged(key)),
            json_escape(if privileged(key) { "system" } else { "user" }),
            json_escape(description(key))
        ));
    }
    format!("[{}]", items.join(","))
}

fn cmd_schema(json: bool) -> Result<(), String> {
    if json {
        println!("{}", schema_json());
        return Ok(());
    }
    for key in KEYS {
        let allowed = match key {
            "wallpaper.image" => "绝对路径 PNG/JPEG".to_string(),
            "wallpaper.color" => "RRGGBB".to_string(),
            "screensaver.enabled" => "on|off".to_string(),
            "screensaver.timeout" => format!(
                "{}–{} 秒",
                screensaver::MIN_TIMEOUT,
                screensaver::MAX_TIMEOUT
            ),
            "screensaver.lock_timeout" => format!(
                "{}–{} 秒",
                screensaver::MIN_LOCK_TIMEOUT,
                screensaver::MAX_LOCK_TIMEOUT
            ),
            _ => allowed(key).unwrap_or_default().join("|"),
        };
        let current = current_value(key).unwrap_or_else(|_| "unavailable".into());
        println!(
            "{key}={current}  (allowed: {allowed}; default: {}; reload: {}; scope: {})  {}",
            default_value(key)?,
            reload_hint(key),
            if privileged(key) { "system" } else { "user" },
            description(key)
        );
    }
    Ok(())
}

fn cmd_list(json: bool) -> Result<(), String> {
    if json {
        let mut items = Vec::new();
        for key in KEYS {
            let current = current_value(key).unwrap_or_else(|_| "unavailable".into());
            let file = file_for(key)?.display().to_string();
            items.push(format!(
                "{{\"key\":{},\"value\":{},\"file\":{},\"reload\":{},\"scope\":{}}}",
                json_escape(key),
                json_escape(&current),
                json_escape(&file),
                json_escape(reload_hint(key)),
                json_escape(if privileged(key) { "system" } else { "user" })
            ));
        }
        println!("[{}]", items.join(","));
        return Ok(());
    }
    for key in KEYS {
        let current = current_value(key).unwrap_or_else(|_| "unavailable".into());
        println!("{key}={current}");
    }
    Ok(())
}

fn cmd_get(key: &str, json: bool) -> Result<(), String> {
    if !KEYS.contains(&key) {
        return Err(format!("unknown key: {key}"));
    }
    let value = current_value(key)?;
    if json {
        println!(
            "{{\"key\":{},\"value\":{},\"file\":{},\"reload\":{}}}",
            json_escape(key),
            json_escape(&value),
            json_escape(&file_for(key)?.display().to_string()),
            json_escape(reload_hint(key))
        );
    } else {
        println!("{value}");
    }
    Ok(())
}

fn cmd_set(args: &[String], dry_run: bool, json: bool) -> Result<(), String> {
    let pairs = parse_assignments(args)?;
    let changes: Vec<(String, Option<String>)> = pairs
        .into_iter()
        .map(|(key, value)| (key, Some(value)))
        .collect();
    let (changed, reload, files, scope) = apply_changes(&changes, dry_run)?;
    if json {
        let changed_json = changed
            .iter()
            .map(|k| json_escape(k))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"dry_run\":{},\"changed\":[{}],\"files\":{},\"reload\":{},\"scope\":{}}}",
            json_bool(dry_run),
            changed_json,
            json_escape(&files),
            json_escape(&reload),
            json_escape(&scope)
        );
    } else {
        for key in &changed {
            println!("{} {key}", if dry_run { "would set" } else { "set" });
        }
        if changed.is_empty() {
            println!("no changes");
        }
        if !dry_run && !changed.is_empty() {
            println!("reload: {reload}");
        }
    }
    Ok(())
}

fn cmd_unset(keys: &[String], dry_run: bool, json: bool) -> Result<(), String> {
    if keys.is_empty() {
        return Err("unset requires at least one key".into());
    }
    let mut changes = Vec::new();
    for key in keys {
        if !KEYS.contains(&key.as_str()) {
            return Err(format!("unknown key: {key}"));
        }
        changes.push((key.clone(), None));
    }
    let (changed, reload, files, scope) = apply_changes(&changes, dry_run)?;
    if json {
        let changed_json = changed
            .iter()
            .map(|k| json_escape(k))
            .collect::<Vec<_>>()
            .join(",");
        println!(
            "{{\"dry_run\":{},\"changed\":[{}],\"files\":{},\"reload\":{},\"scope\":{}}}",
            json_bool(dry_run),
            changed_json,
            json_escape(&files),
            json_escape(&reload),
            json_escape(&scope)
        );
    } else {
        for key in &changed {
            println!("{} {key}", if dry_run { "would unset" } else { "unset" });
        }
        if changed.is_empty() {
            println!("no changes");
        }
        if !dry_run && !changed.is_empty() {
            println!("reload: {reload}");
        }
    }
    Ok(())
}

fn cmd_validate() -> Result<(), String> {
    let appearance = appearance_path()?;
    if let Some(text) = read_text(&appearance)? {
        validate_appearance_text(&text)?;
    }
    let launcher = launcher_program()?;
    if launcher == "auto" {
        let path = launcher_path()?;
        if let Some(text) = read_text(&path)? {
            let value = text.trim();
            if !value.is_empty() && value != "auto" {
                return Err(format!("invalid launcher.program in {}", path.display()));
            }
        }
    }
    let _ = bar_provider()?;
    greeter::validate_at(Path::new(greeter::DEFAULT_CONFIG))?;
    wallpaper::validate_file()?;
    screensaver::validate_file()?;
    println!("OK");
    Ok(())
}

fn cmd_diff() -> Result<(), String> {
    let style = Style::load();
    let default = Style::default();
    let mut differences = 0usize;
    let checks = [
        (
            "appearance.mode",
            if default.dark { "dark" } else { "light" },
            if style.dark { "dark" } else { "light" },
        ),
        (
            "appearance.accent",
            default.accent.key(),
            style.accent.key(),
        ),
        (
            "appearance.motion",
            if default.reduced_motion {
                "reduced"
            } else {
                "normal"
            },
            if style.reduced_motion {
                "reduced"
            } else {
                "normal"
            },
        ),
    ];
    for (key, default, current) in checks {
        if default != current {
            println!("{key}: {default} (default) -> {current} (current)");
            differences += 1;
        }
    }
    let launcher = launcher_program()?;
    if launcher != "auto" {
        println!("launcher.program: auto (default) -> {launcher} (current)");
        differences += 1;
    }
    let bar = bar_provider()?;
    if bar != "mote-shell" {
        println!("bar.provider: mote-shell (default) -> {bar} (current)");
        differences += 1;
    }
    if let Ok(splash) = boot_splash()
        && splash != "on"
    {
        println!("boot.splash: on (default) -> {splash} (current)");
        differences += 1;
    }
    if let Ok(login) = login_state() {
        let default = greeter::LoginState::default();
        if login.theme != default.theme {
            println!(
                "login.theme: {} (default) -> {} (current)",
                default.theme, login.theme
            );
            differences += 1;
        }
        let default_remember = greeter::enabled_key(default.remember);
        let current_remember = greeter::enabled_key(login.remember);
        if default_remember != current_remember {
            println!(
                "login.remember: {default_remember} (default) -> {current_remember} (current)"
            );
            differences += 1;
        }
        let default_asterisks = greeter::enabled_key(default.asterisks);
        let current_asterisks = greeter::enabled_key(login.asterisks);
        if default_asterisks != current_asterisks {
            println!(
                "login.asterisks: {default_asterisks} (default) -> {current_asterisks} (current)"
            );
            differences += 1;
        }
    }
    let wallpaper = wallpaper::load()?;
    let default_wallpaper = wallpaper::Wallpaper::default();
    for (key, default, current) in [
        (
            "wallpaper.image",
            &default_wallpaper.image,
            &wallpaper.image,
        ),
        ("wallpaper.mode", &default_wallpaper.mode, &wallpaper.mode),
        (
            "wallpaper.color",
            &default_wallpaper.color,
            &wallpaper.color,
        ),
    ] {
        if default != current {
            println!("{key}: {default} (default) -> {current} (current)");
            differences += 1;
        }
    }
    let saver = screensaver::load()?;
    let default_saver = screensaver::Screensaver::default();
    for (key, default, current) in [
        (
            "screensaver.enabled",
            screensaver::enabled_key(default_saver.enabled).to_string(),
            screensaver::enabled_key(saver.enabled).to_string(),
        ),
        (
            "screensaver.timeout",
            default_saver.timeout.to_string(),
            saver.timeout.to_string(),
        ),
        (
            "screensaver.lock_timeout",
            default_saver.lock_timeout.to_string(),
            saver.lock_timeout.to_string(),
        ),
    ] {
        if default != current {
            println!("{key}: {default} (default) -> {current} (current)");
            differences += 1;
        }
    }
    if differences == 0 {
        println!("no differences from defaults");
    }
    Ok(())
}

fn cmd_info(json: bool) -> Result<(), String> {
    let style = Style::load();
    let launcher = launcher_program()?;
    let appearance_file = appearance_path()?.display().to_string();
    let launcher_file = launcher_path()?.display().to_string();
    let bar_file = bar_path()?.display().to_string();
    let bar = bar_provider()?;
    let wallpaper_file = wallpaper_path()?.display().to_string();
    let wall = wallpaper::load().unwrap_or_default();
    let screensaver_file = screensaver::config_path()?.display().to_string();
    let saver = screensaver::load().unwrap_or_default();
    let saver_enabled = screensaver::enabled_key(saver.enabled);
    let saver_timeout = saver.timeout.to_string();
    let saver_lock_timeout = saver.lock_timeout.to_string();
    let session = env::var("XDG_SESSION_TYPE").unwrap_or_default();
    let desktop = env::var("XDG_CURRENT_DESKTOP").unwrap_or_default();
    let fuzzel = available("fuzzel");
    let mote_launcher = available("mote-launcher");
    let ironbar = available("ironbar");
    let mote_shell = available("mote-shell");
    let splash = boot_splash().ok();
    let splash_json = splash
        .as_deref()
        .map(json_escape)
        .unwrap_or_else(|| "null".into());
    let login = login_state().unwrap_or_default();
    let login_file = greeter::DEFAULT_CONFIG.to_string();
    let login_theme = login.theme.clone();
    let login_remember = greeter::enabled_key(login.remember);
    let login_asterisks = greeter::enabled_key(login.asterisks);
    if json {
        println!(
            concat!(
                "{{",
                "\"version\":{},",
                "\"session_type\":{},",
                "\"current_desktop\":{},",
                "\"appearance_file\":{},",
                "\"launcher_file\":{},",
                "\"bar_file\":{},",
                "\"wallpaper_file\":{},",
                "\"screensaver_file\":{},",
                "\"login_file\":{},",
                "\"launchers\":{{\"fuzzel\":{},\"mote-launcher\":{}}},",
                "\"bar\":{{\"provider\":{},\"available\":{{\"ironbar\":{},\"mote-shell\":{}}}}},",
                "\"appearance\":{{\"mode\":{},\"accent\":{},\"motion\":{}}},",
                "\"launcher\":{{\"program\":{}}},",
                "\"login\":{{\"theme\":{},\"remember\":{},\"asterisks\":{}}},",
                "\"wallpaper\":{{\"image\":{},\"mode\":{},\"color\":{}}},",
                "\"screensaver\":{{\"enabled\":{},\"timeout\":{},\"lock_timeout\":{}}},",
                "\"boot_splash\":{}",
                "}}"
            ),
            json_escape(env!("CARGO_PKG_VERSION")),
            json_escape(&session),
            json_escape(&desktop),
            json_escape(&appearance_file),
            json_escape(&launcher_file),
            json_escape(&bar_file),
            json_escape(&wallpaper_file),
            json_escape(&screensaver_file),
            json_escape(&login_file),
            json_bool(fuzzel),
            json_bool(mote_launcher),
            json_escape(&bar),
            json_bool(ironbar),
            json_bool(mote_shell),
            json_escape(if style.dark { "dark" } else { "light" }),
            json_escape(style.accent.key()),
            json_escape(if style.reduced_motion {
                "reduced"
            } else {
                "normal"
            }),
            json_escape(&launcher),
            json_escape(&login_theme),
            json_escape(login_remember),
            json_escape(login_asterisks),
            json_escape(&wall.image),
            json_escape(&wall.mode),
            json_escape(&wall.color),
            json_escape(saver_enabled),
            json_escape(&saver_timeout),
            json_escape(&saver_lock_timeout),
            splash_json
        );
    } else {
        println!("version: {}", env!("CARGO_PKG_VERSION"));
        println!("session: {session}");
        println!("desktop: {desktop}");
        println!("appearance_file: {appearance_file}");
        println!("launcher_file: {launcher_file}");
        println!("bar_file: {bar_file}");
        println!("wallpaper_file: {wallpaper_file}");
        println!("screensaver_file: {screensaver_file}");
        println!("login_file: {login_file}");
        println!(
            "appearance: mode={} accent={} motion={}",
            if style.dark { "dark" } else { "light" },
            style.accent.key(),
            if style.reduced_motion {
                "reduced"
            } else {
                "normal"
            }
        );
        println!("launcher: program={launcher}");
        println!("available_launchers: fuzzel={fuzzel} mote-launcher={mote_launcher}");
        println!("bar: provider={bar} ironbar={ironbar} mote-shell={mote_shell}");
        println!(
            "login: theme={login_theme} remember={login_remember} asterisks={login_asterisks}"
        );
        println!(
            "wallpaper: image={} mode={} color={}",
            wall.image, wall.mode, wall.color
        );
        println!(
            "screensaver: enabled={} timeout={} lock_timeout={}",
            saver_enabled, saver_timeout, saver_lock_timeout
        );
        println!(
            "boot_splash: {}",
            splash.as_deref().unwrap_or("unavailable")
        );
    }
    Ok(())
}

fn top_level_string(text: &str, key: &str) -> Option<String> {
    let needle = format!("\n  \"{key}\": \"");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn top_level_scalar(text: &str, key: &str) -> Option<String> {
    let needle = format!("\n  \"{key}\": ");
    let start = text.find(&needle)? + needle.len();
    let rest = &text[start..];
    let end = rest.find(|c: char| c == ',' || c == '\n')?;
    Some(rest[..end].trim().trim_matches('"').to_string())
}

fn receipt_path() -> std::path::PathBuf {
    env::var_os("MOTE_BUILD_RECEIPT")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/usr/share/mote/build-receipt.json"))
}

fn receipt_keyring() -> std::path::PathBuf {
    env::var_os("MOTE_BUILD_KEYRING")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("/usr/share/pacman/keyrings/mote-receipt.gpg"))
}

fn verify_receipt_signature(path: &std::path::Path) -> (bool, String) {
    let mut sig = path.as_os_str().to_os_string();
    sig.push(".sig");
    let sig = std::path::PathBuf::from(sig);
    let keyring = receipt_keyring();
    if !sig.is_file() {
        return (false, format!("missing signature: {}", sig.display()));
    }
    if !keyring.is_file() {
        return (false, format!("missing keyring: {}", keyring.display()));
    }
    match process::Command::new("gpgv")
        .arg("--keyring")
        .arg(&keyring)
        .arg(&sig)
        .arg(path)
        .output()
    {
        Ok(output) if output.status.success() => (true, "ok".into()),
        Ok(output) => (
            false,
            format!(
                "signature verification failed: {}",
                String::from_utf8_lossy(&output.stderr).trim()
            ),
        ),
        Err(err) => (false, format!("cannot run gpgv: {err}")),
    }
}

fn cmd_build_receipt(json: bool) -> Result<(), String> {
    let path = receipt_path();
    let text = fs::read_to_string(&path)
        .map_err(|e| format!("无法读取构建回执 {}：{e}", path.display()))?;
    let (verified, note) = verify_receipt_signature(&path);
    let kind = top_level_string(&text, "kind").unwrap_or_default();
    let version = top_level_string(&text, "version").unwrap_or_default();
    let desktop = top_level_string(&text, "desktop_commit").unwrap_or_default();
    let catalog = top_level_string(&text, "catalog_commit").unwrap_or_default();
    let epoch = top_level_scalar(&text, "source_date_epoch");
    if json {
        let epoch_json = epoch
            .as_deref()
            .and_then(|v| v.parse::<u64>().ok())
            .map(|v| v.to_string())
            .unwrap_or_else(|| "null".into());
        println!(
            "{{\"path\":{},\"signature_verified\":{},\"verify_note\":{},\"kind\":{},\"version\":{},\"source_date_epoch\":{},\"desktop_commit\":{},\"catalog_commit\":{}}}",
            json_escape(&path.display().to_string()),
            json_bool(verified),
            json_escape(&note),
            json_escape(&kind),
            json_escape(&version),
            epoch_json,
            json_escape(&desktop),
            json_escape(&catalog)
        );
    } else {
        println!("path: {}", path.display());
        println!("signature_verified: {verified}");
        println!("verify_note: {note}");
        println!("kind: {kind}");
        println!("version: {version}");
        println!("source_date_epoch: {}", epoch.as_deref().unwrap_or("-"));
        println!("desktop_commit: {desktop}");
        println!("catalog_commit: {catalog}");
    }
    Ok(())
}

fn usage() {
    println!(
        "mote-config — Mote desktop configuration CLI

Usage:
  mote-config info [--json]
  mote-config build-receipt [--json]
  mote-config schema [--json]
  mote-config list [--json]
  mote-config get <key> [--json]
  mote-config set <key>=<value>... [--dry-run] [--json]
  mote-config unset <key>... [--dry-run] [--json]
  mote-config validate
  mote-config diff

Keys: appearance.mode, appearance.accent, appearance.motion, launcher.program, bar.provider, boot.splash, login.theme, login.remember, login.asterisks, wallpaper.image, wallpaper.mode, wallpaper.color, screensaver.enabled, screensaver.timeout, screensaver.lock_timeout
Config files: $XDG_CONFIG_HOME/mote/appearance, $XDG_CONFIG_HOME/mote/launcher, $XDG_CONFIG_HOME/mote/bar, $XDG_CONFIG_HOME/mote/wallpaper, $XDG_CONFIG_HOME/mote/screensaver
System keys boot.splash and login.* use pkexec /usr/bin/mote-system-config (root authorization)
Boot splash edits /boot/loader/entries/mote-linux*.conf (reboot required)
Login keys edit /etc/greetd/config.toml (applies after logout/reboot; preserves backups)
Wallpaper changes return reload: wallpaper; run 'mote-wallpaper apply' to switch the current session
Bar provider changes return reload: relogin; run 'mote-session-control apply' to restart the current bar
Screensaver changes return reload: relogin; they drive swayidle at the next login
"
    );
}

fn run() -> Result<(), String> {
    let mut args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        usage();
        return Err("missing command".into());
    }
    let command = args.remove(0);
    if command == "--help" || command == "-h" || command == "help" {
        usage();
        return Ok(());
    }
    let mut json = false;
    let mut dry_run = false;
    let mut positionals = Vec::new();
    for arg in args {
        match arg.as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            _ => positionals.push(arg),
        }
    }
    match command.as_str() {
        "info" => cmd_info(json),
        "build-receipt" => cmd_build_receipt(json),
        "schema" => cmd_schema(json),
        "list" => cmd_list(json),
        "get" => {
            if positionals.len() != 1 {
                return Err("get requires exactly one key".into());
            }
            cmd_get(&positionals[0], json)
        }
        "set" => cmd_set(&positionals, dry_run, json),
        "unset" => cmd_unset(&positionals, dry_run, json),
        "validate" => cmd_validate(),
        "diff" => cmd_diff(),
        other => Err(format!("unknown command: {other}")),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("mote-config: {error}");
        process::exit(2);
    }
}

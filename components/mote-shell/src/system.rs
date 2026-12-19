//! Invoked only on open, explicit refresh or a user action. No shell or elevation.
use std::{
    env, fs,
    path::Path,
    process::{Command, Stdio},
    time::Duration,
};
use zbus::blocking::{Connection, Proxy, connection::Builder};

#[derive(Clone, Debug, Default)]
pub struct State {
    pub audio: Option<(u16, bool)>,
    pub light: Option<u16>,
    pub wifi: Option<bool>,
    pub bluetooth: Option<bool>,
    pub profile: Option<String>,
}

#[derive(Debug, Clone, Copy)]
pub enum Action {
    Refresh,
    Volume(u16),
    Mute(bool),
    Light(u16),
    Wifi(bool),
    Bluetooth(bool),
    Profile(&'static str),
}

impl State {
    pub fn demo() -> Self {
        Self {
            audio: Some((45, false)),
            light: Some(75),
            wifi: Some(true),
            bluetooth: Some(false),
            profile: Some("balanced".into()),
        }
    }
    pub fn preview(&mut self, action: Action) {
        match action {
            Action::Refresh => {}
            Action::Volume(n) => {
                if let Some(a) = &mut self.audio {
                    a.0 = n;
                }
            }
            Action::Mute(m) => {
                if let Some(a) = &mut self.audio {
                    a.1 = m;
                }
            }
            Action::Light(n) => self.light = Some(n),
            Action::Wifi(x) => self.wifi = Some(x),
            Action::Bluetooth(x) => self.bluetooth = Some(x),
            Action::Profile(p) => self.profile = Some(p.into()),
        }
    }
}

fn tool_available(tool: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    if tool.contains('/') {
        return Path::new(tool)
            .metadata()
            .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
            .unwrap_or(false);
    }
    env::var_os("PATH")
        .map(|paths| {
            env::split_paths(&paths).any(|dir| {
                dir.join(tool)
                    .metadata()
                    .map(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
                    .unwrap_or(false)
            })
        })
        .unwrap_or(false)
}

pub(super) fn run(tool: &str, args: &[&str]) -> Option<String> {
    if !tool_available(tool) {
        return None;
    }
    let limit = if args.contains(&"connect") || args.contains(&"disconnect") || args.contains(&"up")
    {
        "11"
    } else {
        "3"
    };
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1", limit, tool])
        .args(args)
        .env("LC_ALL", "C")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}
const SINK: &str = "@DEFAULT_AUDIO_SINK@";
fn audio(s: &str) -> Option<(u16, bool)> {
    let n = s
        .strip_prefix("Volume: ")?
        .split_whitespace()
        .next()?
        .parse::<f32>()
        .ok()?;
    (n.is_finite() && n >= 0.).then(|| ((n * 100.).round() as u16, s.contains("[MUTED]")))
}
fn light(s: &str) -> Option<u16> {
    let n = s.split(',').nth(3)?.trim_end_matches('%').parse().ok()?;
    (n <= 100).then_some(n)
}
fn light_from_sysfs(root: &Path) -> Option<u16> {
    let mut entries: Vec<_> = fs::read_dir(root).ok()?.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    entries.into_iter().find_map(|entry| {
        let dir = entry.path();
        let current = fs::read_to_string(dir.join("brightness")).ok()?;
        let max = fs::read_to_string(dir.join("max_brightness")).ok()?;
        let current = current.trim().parse::<u64>().ok()?;
        let max = max.trim().parse::<u64>().ok()?;
        if max == 0 {
            return None;
        }
        Some(((current.saturating_mul(100).saturating_add(max / 2)) / max).min(100) as u16)
    })
}
fn battery_from_sysfs(root: &Path) -> Option<(u8, bool)> {
    let mut entries: Vec<_> = fs::read_dir(root).ok()?.filter_map(Result::ok).collect();
    entries.sort_by_key(|entry| entry.file_name());
    entries.into_iter().find_map(|entry| {
        let dir = entry.path();
        let kind = fs::read_to_string(dir.join("type")).ok()?;
        if kind.trim() != "Battery" {
            return None;
        }
        let capacity = fs::read_to_string(dir.join("capacity"))
            .ok()?
            .trim()
            .parse::<u8>()
            .ok()?;
        if capacity > 100 {
            return None;
        }
        let charging = fs::read_to_string(dir.join("status"))
            .map(|s| matches!(s.trim(), "Charging" | "Full"))
            .unwrap_or(false);
        Some((capacity, charging))
    })
}
pub fn battery() -> Option<(u8, bool)> {
    battery_from_sysfs(Path::new("/sys/class/power_supply"))
}

fn system_bus() -> Option<Connection> {
    Builder::system()
        .ok()?
        .method_timeout(Duration::from_secs(2))
        .build()
        .ok()
}

fn dbus_bool(destination: &str, path: &str, interface: &str, property: &str) -> Option<bool> {
    let conn = system_bus()?;
    let proxy = Proxy::new(&conn, destination, path, interface).ok()?;
    proxy.get_property::<bool>(property).ok()
}

fn dbus_string(destination: &str, path: &str, interface: &str, property: &str) -> Option<String> {
    let conn = system_bus()?;
    let proxy = Proxy::new(&conn, destination, path, interface).ok()?;
    proxy.get_property::<String>(property).ok()
}

fn bluetooth(s: &str) -> Option<bool> {
    s.lines().find_map(|line| match line.trim() {
        "Powered: yes" => Some(true),
        "Powered: no" => Some(false),
        _ => None,
    })
}

fn profile(s: &str) -> Option<String> {
    matches!(s, "power-saver" | "balanced" | "performance").then(|| s.to_owned())
}

fn read() -> State {
    State {
        audio: run("wpctl", &["get-volume", SINK])
            .as_deref()
            .and_then(audio),
        light: light_from_sysfs(Path::new("/sys/class/backlight")).or_else(|| {
            run("brightnessctl", &["-c", "backlight", "-m", "info"])
                .as_deref()
                .and_then(light)
        }),
        wifi: run("nmcli", &["radio", "wifi"]).and_then(|s| match s.as_str() {
            "enabled" => Some(true),
            "disabled" => Some(false),
            _ => None,
        }),
        bluetooth: dbus_bool(
            "org.bluez",
            "/org/bluez/hci0",
            "org.bluez.Adapter1",
            "Powered",
        )
        .or_else(|| {
            run("bluetoothctl", &["show"])
                .as_deref()
                .and_then(bluetooth)
        }),
        profile: dbus_string(
            "net.hadess.PowerProfiles",
            "/net/hadess/PowerProfiles",
            "net.hadess.PowerProfiles",
            "ActiveProfile",
        )
        .and_then(|s| profile(&s))
        .or_else(|| {
            run("powerprofilesctl", &["get"])
                .as_deref()
                .and_then(profile)
        }),
    }
}
fn switch(b: bool) -> &'static str {
    if b { "on" } else { "off" }
}
pub fn perform(action: Action) -> (State, bool) {
    let result = match action {
        Action::Refresh => return (read(), true),
        Action::Volume(v) => run("wpctl", &["set-volume", SINK, &format!("{}%", v.min(100))]),
        Action::Mute(m) => run("wpctl", &["set-mute", SINK, if m { "1" } else { "0" }]),
        Action::Light(v) => run(
            "brightnessctl",
            &["-c", "backlight", "set", &format!("{}%", v.clamp(5, 100))],
        ),
        Action::Wifi(x) => run("nmcli", &["radio", "wifi", switch(x)]),
        Action::Bluetooth(x) => run("bluetoothctl", &["power", switch(x)]),
        Action::Profile(p) => run("powerprofilesctl", &["set", p]),
    };
    let state = read();
    let ok = result.is_some()
        && match action {
            Action::Wifi(x) => state.wifi == Some(x),
            Action::Bluetooth(x) => state.bluetooth == Some(x),
            Action::Mute(x) => state.audio.is_some_and(|a| a.1 == x),
            Action::Profile(p) => state.profile.as_deref() == Some(p),
            Action::Volume(n) => state.audio.is_some_and(|a| a.0.abs_diff(n) <= 1),
            Action::Light(n) => state.light.is_some_and(|v| v.abs_diff(n) <= 3),
            Action::Refresh => true,
        };
    (state, ok)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn output_formats() {
        assert_eq!(audio("Volume: 0.42 [MUTED]"), Some((42, true)));
        assert_eq!(audio("Volume: 1.20"), Some((120, false)));
        assert_eq!(audio("Volume: NaN"), None);
        assert_eq!(light("intel_backlight,backlight,501,50%,1002"), Some(50));
        assert_eq!(light("unavailable"), None);
        assert_eq!(bluetooth("Powered: yes\n"), Some(true));
        assert_eq!(bluetooth("Powered: no\n"), Some(false));
        assert_eq!(bluetooth("Powered: unknown\n"), None);
        assert_eq!(profile("balanced").as_deref(), Some("balanced"));
        assert_eq!(profile("custom"), None);
    }
    #[test]
    fn sysfs_brightness_reads_without_tools() {
        let root = std::env::temp_dir().join(format!("mote-shell-light-{}", std::process::id()));
        let dir = root.join("intel_backlight");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("brightness"), "75\n").unwrap();
        fs::write(dir.join("max_brightness"), "100\n").unwrap();
        assert_eq!(light_from_sysfs(&root), Some(75));
        fs::write(dir.join("brightness"), "1\n").unwrap();
        fs::write(dir.join("max_brightness"), "3\n").unwrap();
        assert_eq!(light_from_sysfs(&root), Some(33));
        fs::write(dir.join("max_brightness"), "0\n").unwrap();
        assert_eq!(light_from_sysfs(&root), None);
        assert_eq!(light_from_sysfs(&root.join("missing")), None);
        fs::remove_dir_all(&root).unwrap();
    }
    #[test]
    fn sysfs_battery_prefers_first_battery_and_reports_charging() {
        let root = std::env::temp_dir().join(format!("mote-shell-bat-{}", std::process::id()));
        let mains = root.join("AC");
        let bat = root.join("BAT0");
        fs::create_dir_all(&mains).unwrap();
        fs::create_dir_all(&bat).unwrap();
        fs::write(mains.join("type"), "Mains\n").unwrap();
        fs::write(bat.join("type"), "Battery\n").unwrap();
        fs::write(bat.join("capacity"), "42\n").unwrap();
        fs::write(bat.join("status"), "Discharging\n").unwrap();
        assert_eq!(battery_from_sysfs(&root), Some((42, false)));
        fs::write(bat.join("status"), "Charging\n").unwrap();
        assert_eq!(battery_from_sysfs(&root), Some((42, true)));
        fs::write(bat.join("capacity"), "101\n").unwrap();
        assert_eq!(battery_from_sysfs(&root), None);
        assert_eq!(battery_from_sysfs(&root.join("missing")), None);
        fs::remove_dir_all(&root).unwrap();
    }
}

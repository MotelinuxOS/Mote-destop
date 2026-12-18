//! Invoked only on open, explicit refresh or a user action. No shell or elevation.
use std::process::{Command, Stdio};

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

pub(super) fn run(tool: &str, args: &[&str]) -> Option<String> {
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
fn read() -> State {
    State {
        audio: run("wpctl", &["get-volume", SINK])
            .as_deref()
            .and_then(audio),
        light: run("brightnessctl", &["-c", "backlight", "-m", "info"])
            .as_deref()
            .and_then(light),
        wifi: run("nmcli", &["radio", "wifi"]).and_then(|s| match s.as_str() {
            "enabled" => Some(true),
            "disabled" => Some(false),
            _ => None,
        }),
        bluetooth: run("bluetoothctl", &["show"]).and_then(|s| {
            s.lines().find_map(|line| match line.trim() {
                "Powered: yes" => Some(true),
                "Powered: no" => Some(false),
                _ => None,
            })
        }),
        profile: run("powerprofilesctl", &["get"])
            .filter(|s| matches!(s.as_str(), "power-saver" | "balanced" | "performance")),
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
    }
}

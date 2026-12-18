//! One-shot reads on page entry/refresh. Do not read machine IDs, network names or command arguments.
use std::{
    env, fs,
    path::PathBuf,
    process::{Command, Stdio},
};

pub type Rows = Vec<(String, String)>;
fn text(path: &str) -> String {
    fs::read_to_string(path)
        .unwrap_or_default()
        .trim()
        .to_owned()
}
fn value<'a>(src: &'a str, key: &str) -> Option<&'a str> {
    src.lines().find_map(|s| s.strip_prefix(key)).map(str::trim)
}
fn memory(src: &str) -> Option<(u64, u64)> {
    let kb = |name| {
        value(src, name)?
            .split_whitespace()
            .next()?
            .parse::<u64>()
            .ok()
    };
    let total = kb("MemTotal:")?;
    let free = kb("MemAvailable:")?;
    (total > 0 && total >= free).then(|| (total - free, total))
}
pub fn performance(preview: bool) -> (Rows, Option<f64>) {
    let (mem, load, policy, cores) = if preview {
        (
            "MemTotal: 16777216 kB\nMemAvailable: 12582912 kB".into(),
            "0.31 0.26 0.18".into(),
            "schedutil".into(),
            "8".into(),
        )
    } else {
        (
            text("/proc/meminfo"),
            text("/proc/loadavg"),
            text("/sys/devices/system/cpu/cpu0/cpufreq/scaling_governor"),
            std::thread::available_parallelism()
                .map(|n| n.to_string())
                .unwrap_or_default(),
        )
    };
    let usage = memory(&mem);
    let summary = usage
        .map(|(used, total)| {
            format!(
                "{:.1} / {:.1} GiB",
                used as f64 / 1048576.,
                total as f64 / 1048576.
            )
        })
        .unwrap_or_default();
    (
        vec![
            ("已用内存".into(), summary),
            ("可用逻辑处理器".into(), cores),
            (
                "负载 · 1 / 5 / 15 分钟".into(),
                load.split_whitespace()
                    .take(3)
                    .collect::<Vec<_>>()
                    .join("   "),
            ),
            ("CPU 0 调频策略".into(), policy),
        ],
        usage.map(|(u, t)| u as f64 / t as f64),
    )
}
fn json_string_field(src: &str, key: &str) -> Option<String> {
    let needle = format!("\n  \"{key}\": \"");
    let start = src.find(&needle)? + needle.len();
    let rest = &src[start..];
    let end = rest.find('"')?;
    Some(rest[..end].to_string())
}

fn short_commit(value: &str) -> String {
    value.chars().take(12).collect()
}

pub fn about(preview: bool) -> Rows {
    let (os, kernel, session, arch) = if preview {
        (
            "Mote Linux".into(),
            "示例 · Arch Linux".into(),
            "Wayland".into(),
            "x86_64".into(),
        )
    } else {
        let mut raw = text("/etc/os-release");
        if raw.is_empty() {
            raw = text("/usr/lib/os-release")
        }
        (
            value(&raw, "PRETTY_NAME=")
                .unwrap_or_default()
                .trim_matches(['"', '\''])
                .to_owned(),
            text("/proc/sys/kernel/osrelease"),
            env::var("XDG_SESSION_TYPE").unwrap_or_default(),
            env::consts::ARCH.into(),
        )
    };
    let mut rows = vec![
        ("发行版".into(), os),
        ("内核".into(), kernel),
        ("架构".into(), arch),
        ("会话".into(), session),
        ("Mote Settings".into(), env!("CARGO_PKG_VERSION").into()),
    ];
    if !preview {
        let receipt = text("/usr/share/mote/build-receipt.json");
        if let Some(version) = json_string_field(&receipt, "version") {
            rows.push(("构建版本".into(), version));
            let desktop = json_string_field(&receipt, "desktop_commit").unwrap_or_default();
            let catalog = json_string_field(&receipt, "catalog_commit").unwrap_or_default();
            if !desktop.is_empty() || !catalog.is_empty() {
                rows.push((
                    "构建来源".into(),
                    format!(
                        "desktop {} · catalog {}",
                        short_commit(&desktop),
                        short_commit(&catalog)
                    ),
                ));
            }
        }
    }
    rows
}
fn shortcuts(xml: &str) -> Result<Rows, roxmltree::Error> {
    let doc = roxmltree::Document::parse(xml)?;
    let mut rows = vec![];
    for binding in doc.descendants().filter(|n| n.has_tag_name("keybind")) {
        let Some(key) = binding.attribute("key") else {
            continue;
        };
        let keys = key
            .split('-')
            .map(|k| match k {
                "W" => "Super",
                "A" => "Alt",
                "C" => "Ctrl",
                "S" => "Shift",
                "Return" => "Enter",
                "space" => "Space",
                k => k,
            })
            .collect::<Vec<_>>()
            .join(" + ");
        for action in binding.children().filter(|n| n.has_tag_name("action")) {
            let command = action
                .attribute("command")
                .or_else(|| {
                    action
                        .children()
                        .find(|n| n.has_tag_name("command"))
                        .and_then(|n| n.text())
                })
                .unwrap_or("")
                .trim();
            let label = match action.attribute("name").unwrap_or("") {
                "Execute" => match command {
                    "foot" | "xdg-terminal-exec" => "打开终端",
                    "fuzzel" | "mote-launcher" | "mote-open-launcher" => "应用启动器",
                    "mote-screenshot region" => "区域截图",
                    "mote-screenshot full" => "全屏截图",
                    _ => "自定义命令",
                },
                "Close" => "关闭窗口",
                a => a,
            };
            rows.push((label.into(), keys.clone()));
        }
    }
    Ok(rows)
}
pub fn bindings(preview: bool) -> Result<Rows, &'static str> {
    let xml = if preview {
        r#"<keyboard><keybind key="W-Return"><action name="Execute" command="xdg-terminal-exec"/></keybind>
        <keybind key="W-space"><action name="Execute" command="mote-open-launcher"/></keybind>
        <keybind key="W-q"><action name="Close"/></keybind>
        <keybind key="Print"><action name="Execute" command="mote-screenshot region"/></keybind>
        <keybind key="W-Print"><action name="Execute" command="mote-screenshot full"/></keybind></keyboard>"#.into()
    } else {
        let home = env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .or_else(|| {
                env::var_os("HOME")
                    .map(PathBuf::from)
                    .filter(|p| p.is_absolute())
                    .map(|p| p.join(".config"))
            });
        let dirs = env::var_os("XDG_CONFIG_DIRS")
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/etc/xdg".into());
        let path = home
            .into_iter()
            .chain(env::split_paths(&dirs))
            .filter(|p| p.is_absolute())
            .map(|dir| dir.join("labwc/rc.xml"))
            .find(|p| p.is_file())
            .ok_or("未找到 Labwc 配置")?;
        fs::read_to_string(path).map_err(|_| "无法读取 Labwc 配置")?
    };
    shortcuts(&xml).map_err(|_| "无法解析 Labwc 配置")
}
const MODES: [(&str, &str); 3] = [
    ("power-saver", "节能"),
    ("balanced", "平衡"),
    ("performance", "性能"),
];
fn profiles(raw: &str) -> Vec<(String, String)> {
    MODES
        .iter()
        .filter(|(id, _)| {
            raw.lines().any(|line| {
                line.trim().trim_start_matches('*').trim().strip_suffix(':') == Some(*id)
            })
        })
        .map(|(id, label)| (id.to_string(), label.to_string()))
        .collect()
}
fn power(args: &[&str]) -> Option<String> {
    let out = Command::new("/usr/bin/timeout")
        .args(["-k", "1", "4", "/usr/bin/powerprofilesctl"])
        .args(args)
        .env("LC_ALL", "C")
        .env("NO_COLOR", "1")
        .stdin(Stdio::null())
        .output()
        .ok()?;
    out.status
        .success()
        .then(|| String::from_utf8_lossy(&out.stdout).trim().into())
}
pub fn read_power(preview: bool) -> Option<crate::Choice> {
    let (raw, active) = if preview {
        (
            "power-saver:\n* balanced:\nperformance:".into(),
            "balanced".into(),
        )
    } else {
        (power(&["list"])?, power(&["get"])?)
    };
    let options = profiles(&raw);
    if !options.iter().any(|(id, _)| *id == active) {
        return None;
    }
    Some(crate::Choice::new(options, active, false))
}
pub fn apply_power(id: &str) -> bool {
    MODES.iter().any(|(valid, _)| id == *valid)
        && power(&["set", id]).is_some()
        && power(&["get"]).as_deref() == Some(id)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_profiles() {
        let modes = profiles("  performance:\n    Driver: foo\n* balanced:\n random:");
        assert_eq!(modes.len(), 2);
        assert!(!apply_power("not-a-profile"));
    }
    #[test]
    fn does_not_expose_command_arguments() {
        let rows=shortcuts(r#"<keyboard><keybind key="C-l"><action name="Execute" command="example private-data"/></keybind></keyboard>"#).unwrap();
        assert_eq!(
            rows,
            vec![("自定义命令".to_string(), "Ctrl + l".to_string())]
        );
        assert!(shortcuts("<malformed").is_err());
    }
    #[test]
    fn meminfo() {
        assert_eq!(
            memory("MemAvailable: 123 kB\nMemTotal: 250 kB"),
            Some((127, 250))
        );
        assert_eq!(memory("MemAvailable: 999 kB\nMemTotal: 10 kB"), None);
        assert_eq!(memory(""), None);
    }
}

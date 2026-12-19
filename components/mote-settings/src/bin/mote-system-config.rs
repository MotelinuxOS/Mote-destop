//! Privileged helper for system-level Mote settings.
//! Invoked via pkexec from mote-config; only supports explicit whitelisted keys.
use std::{
    env::args,
    fs,
    path::{Path, PathBuf},
    process,
};

use mote_settings::{
    boot::{self, DEFAULT_ENTRIES_DIR},
    greeter,
    mirror::{self, SelectReport},
    repo::{self, RepairOptions, RepoReport, RepairReport},
};

unsafe extern "C" {
    fn geteuid() -> u32;
}

fn euid() -> u32 {
    unsafe { geteuid() }
}

fn usage() {
    println!(
        "mote-system-config — privileged Mote system settings helper

Usage (usually via pkexec from mote-config):
  mote-system-config get boot.splash
  mote-system-config set boot.splash=on|off [--dry-run]
  mote-system-config get login.theme|login.remember|login.asterisks
  mote-system-config set login.theme=mote|classic [login.remember=on|off] [login.asterisks=on|off] [--dry-run]

  mote-system-config repo status [--json] [--root DIR]
  mote-system-config repo repair [--dry-run] [--repo-url URL] [--siglevel required|trustall] [--json] [--root DIR]
  mote-system-config mirror select [--dry-run] [--json] [--root DIR]

Requires root for changes. Boot splash only edits /boot/loader/entries/mote-linux*.conf.
Login keys only update the [default_session] command in /etc/greetd/config.toml (with .bak backup).
Repo repair only manages the marked [mote] block in <root>/etc/pacman.conf (plus .mote-backup).
Mirror select ranks Arch mirrorlist candidates by reachability/latency and updates /etc/pacman.d/mirrorlist.
If reflector auto-config is enabled, actual mirror select stops/removes it so Mote owns mirrorlist.
--root DIR is for Live/rescue repair of a mounted installed root; refused via pkexec.
"
    );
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

fn json_list(items: &[String]) -> String {
    format!(
        "[{}]",
        items
            .iter()
            .map(|item| json_escape(item))
            .collect::<Vec<_>>()
            .join(",")
    )
}

fn json_opt(value: Option<&str>) -> String {
    value.map(json_escape).unwrap_or_else(|| "null".into())
}

fn print_status(report: &RepoReport, json: bool) {
    if json {
        println!(
            "{{\"state\":{},\"usable\":{},\"secure\":{},\"managed_block\":{},\"server\":{},\"siglevel\":{},\"source_conf_present\":{},\"issues\":{},\"warnings\":{}}}",
            json_escape(report.state.as_str()),
            report.usable,
            report.secure,
            report.managed_block,
            json_opt(report.server.as_deref()),
            json_opt(report.siglevel.as_deref()),
            report.source_conf_present,
            json_list(&report.issues),
            json_list(&report.warnings)
        );
        return;
    }
    println!("state: {}", report.state.as_str());
    println!("usable: {}", report.usable);
    println!("secure: {}", report.secure);
    println!("managed-block: {}", report.managed_block);
    println!("server: {}", report.server.as_deref().unwrap_or("none"));
    println!("siglevel: {}", report.siglevel.as_deref().unwrap_or("none"));
    for issue in &report.issues {
        println!("issue: {issue}");
    }
    for warning in &report.warnings {
        println!("warning: {warning}");
    }
}

fn print_repair(report: &RepairReport, json: bool) {
    if json {
        println!(
            "{{\"changed\":{},\"dry_run\":{},\"migrated_inline\":{},\"server\":{},\"siglevel\":{},\"state_after\":{},\"wrote\":{},\"warnings\":{}}}",
            report.changed,
            report.dry_run,
            report.migrated_inline,
            json_escape(&report.server),
            json_escape(&report.siglevel),
            json_escape(report.state_after.as_str()),
            json_list(&report.wrote),
            json_list(&report.warnings)
        );
        return;
    }
    let prefix = if report.dry_run {
        "would change"
    } else if report.changed {
        "changed"
    } else {
        "unchanged"
    };
    println!(
        "{prefix}: server={} siglevel={}",
        report.server, report.siglevel
    );
    if report.migrated_inline {
        println!("migrated inline [mote] to managed include");
    }
    for path in &report.wrote {
        println!("wrote: {path}");
    }
    for warning in &report.warnings {
        println!("warning: {warning}");
    }
}

fn print_mirror(report: &SelectReport, json: bool) {
    if json {
        println!(
            "{{\"changed\":{},\"dry_run\":{},\"source\":{},\"total\":{},\"reachable\":{},\"chosen\":{},\"servers\":{},\"wrote\":{},\"warnings\":{}}}",
            report.changed,
            report.dry_run,
            json_escape(&report.source),
            report.total,
            report.reachable,
            json_opt(report.chosen.as_deref()),
            json_list(&report.servers),
            json_list(&report.wrote),
            json_list(&report.warnings)
        );
        return;
    }
    let prefix = if report.dry_run {
        "would change"
    } else if report.changed {
        "changed"
    } else {
        "unchanged"
    };
    println!(
        "{prefix}: source={} reachable={}/{} chosen={}",
        report.source,
        report.reachable,
        report.total,
        report.chosen.as_deref().unwrap_or("none")
    );
    for path in &report.wrote {
        println!("wrote: {path}");
    }
    for warning in &report.warnings {
        println!("warning: {warning}");
    }
}

fn stop_reflector_services(root: &Path) {
    if root == Path::new("/") && Path::new("/run/systemd/system").is_dir() {
        for unit in ["reflector.timer", "reflector.service"] {
            let _ = process::Command::new("/usr/bin/systemctl")
                .args(["stop", unit])
                .stdout(process::Stdio::null())
                .stderr(process::Stdio::null())
                .status();
        }
    }
}

fn root_dir(root: Option<&str>) -> Result<PathBuf, String> {
    let Some(root) = root else {
        return Ok(PathBuf::from("/"));
    };
    if std::env::var_os("PKEXEC_UID").is_some() {
        return Err("--root is not allowed through pkexec; run as root in Live/rescue".into());
    }
    if euid() != 0 {
        return Err("--root requires root (use Live/rescue shell)".into());
    }
    let path = Path::new(root);
    let meta = fs::metadata(path)
        .map_err(|err| format!("无法访问 --root {}：{err}", path.display()))?;
    if !meta.is_dir() {
        return Err(format!("--root 必须是目录：{}", path.display()));
    }
    fs::canonicalize(path)
        .map_err(|err| format!("无法解析 --root {}：{err}", path.display()))
}

fn repo_paths(root: Option<&str>) -> Result<(PathBuf, PathBuf), String> {
    let base = root_dir(root)?;
    Ok((
        base.join("etc/pacman.conf"),
        base.join("usr/share/mote/repo.conf"),
    ))
}

fn run() -> Result<(), String> {
    let mut json = false;
    let mut dry_run = false;
    let mut quiet = false;
    let mut repo_url = None;
    let mut siglevel = None;
    let mut root = None;
    let mut positionals = Vec::new();
    let raw: Vec<String> = args().skip(1).collect();
    let mut index = 0usize;
    while index < raw.len() {
        match raw[index].as_str() {
            "--json" => json = true,
            "--dry-run" => dry_run = true,
            "--quiet" => quiet = true,
            "--repo-url" | "--siglevel" | "--root" => {
                let flag = raw[index].as_str();
                index += 1;
                let value = raw
                    .get(index)
                    .ok_or_else(|| format!("{flag} 需要一个值"))?
                    .clone();
                match flag {
                    "--repo-url" => repo_url = Some(value),
                    "--siglevel" => siglevel = Some(value),
                    "--root" => root = Some(value),
                    _ => unreachable!(),
                }
            }
            "-h" | "--help" => {
                usage();
                return Ok(());
            }
            other if other.starts_with("--") => {
                return Err(format!("unknown option: {other}"));
            }
            other => positionals.push(other.to_string()),
        }
        index += 1;
    }
    if positionals.is_empty() {
        usage();
        return Err("missing command".into());
    }
    if positionals[0] == "repo" {
        if positionals.len() != 2 {
            return Err("repo requires exactly one of: status, repair".into());
        }
        let paths = match repo_paths(root.as_deref()) {
            Ok(paths) => paths,
            Err(err) => return Err(err),
        };
        match positionals[1].as_str() {
            "status" => {
                if repo_url.is_some() || siglevel.is_some() {
                    return Err("--repo-url/--siglevel only apply to 'repo repair'".into());
                }
                let report = repo::inspect_at(&paths.0, &paths.1);
                if !quiet {
                    print_status(&report, json);
                }
                if !report.usable && !quiet && !json {
                    println!("hint: run 'sudo mote-system-config repo repair' to restore [mote]");
                }
                Ok(())
            }
            "repair" => {
                if !dry_run && euid() != 0 {
                    return Err("repo repair must run as root (use pkexec/sudo)".into());
                }
                let options = RepairOptions {
                    repo_url,
                    siglevel,
                    dry_run,
                };
                let report = repo::repair_at(&paths.0, &paths.1, &options)?;
                if !quiet {
                    print_repair(&report, json);
                }
                Ok(())
            }
            other => Err(format!("unknown repo subcommand: {other}")),
        }
    } else if positionals[0] == "mirror" {
        if positionals.len() != 2 {
            return Err("mirror requires exactly one subcommand: select".into());
        }
        if repo_url.is_some() || siglevel.is_some() {
            return Err("--repo-url/--siglevel only apply to 'repo repair'".into());
        }
        match positionals[1].as_str() {
            "select" => {
                if !dry_run && euid() != 0 {
                    return Err("mirror select must run as root (use pkexec/sudo)".into());
                }
                let root_path = root_dir(root.as_deref())?;
                let mut report = mirror::select_at(&root_path, dry_run)?;
                if !dry_run
                    && report.reachable > 0
                    && !mirror::reflector_enabled_links(&root_path).is_empty()
                {
                    let removed = mirror::disable_reflector_at(&root_path, false)?;
                    stop_reflector_services(&root_path);
                    report.warnings.retain(|w| !w.contains("reflector"));
                    report.warnings.push(format!(
                        "已停止并禁用 reflector 自动配置（{} 项），mirrorlist 由 Mote 选择器接管",
                        removed.len()
                    ));
                }
                if !quiet {
                    print_mirror(&report, json);
                }
                Ok(())
            }
            other => Err(format!("unknown mirror subcommand: {other}")),
        }
    } else {
        if repo_url.is_some() || siglevel.is_some() || root.is_some() {
            return Err("--repo-url/--siglevel/--root only apply to 'repo' or 'mirror' commands".into());
        }
        let dir = Path::new(DEFAULT_ENTRIES_DIR);
        match positionals[0].as_str() {
            "get" => {
                if positionals.len() != 2 {
                    return Err("get requires exactly one key".into());
                }
                let key = positionals[1].as_str();
                if key == "boot.splash" {
                    let enabled = boot::state(dir)?;
                    let value = if enabled { "on" } else { "off" };
                    if json {
                        println!("{{\"key\":\"boot.splash\",\"value\":\"{value}\",\"reload\":\"reboot\"}}");
                    } else {
                        println!("{value}");
                    }
                    return Ok(());
                }
                if !key.starts_with("login.") {
                    return Err("only boot.splash and login.* are supported".into());
                }
                let state = greeter::state_at(Path::new(greeter::DEFAULT_CONFIG))?;
                let value = state
                    .value(key)
                    .ok_or_else(|| format!("unsupported key: {key}"))?;
                if json {
                    println!(
                        "{{\"key\":{},\"value\":{},\"file\":{},\"reload\":\"relogin\"}}",
                        json_escape(key),
                        json_escape(&value),
                        json_escape(greeter::DEFAULT_CONFIG)
                    );
                } else {
                    println!("{value}");
                }
                Ok(())
            }
            "set" => {
                if euid() != 0 {
                    return Err("must run as root (use pkexec via mote-config)".into());
                }
                if positionals.len() < 2 {
                    return Err("set requires at least one key=value".into());
                }
                let mut boot_change: Option<bool> = None;
                let mut login_changes: Vec<(String, Option<String>)> = Vec::new();
                for assignment in &positionals[1..] {
                    let Some((key, value)) = assignment.split_once('=') else {
                        return Err(format!("expected key=value, got {assignment:?}"));
                    };
                    match key {
                        "boot.splash" => {
                            boot_change = Some(match value {
                                "on" => true,
                                "off" => false,
                                _ => return Err("boot.splash must be on or off".into()),
                            });
                        }
                        "login.theme" => {
                            if !greeter::THEMES.iter().any(|theme| *theme == value) {
                                return Err(
                                    "login.theme must be mote or classic".into()
                                );
                            }
                            login_changes.push((key.to_string(), Some(value.to_string())));
                        }
                        "login.remember" | "login.asterisks" => {
                            greeter::parse_on_off(key, value)?;
                            login_changes.push((key.to_string(), Some(value.to_string())));
                        }
                        other => return Err(format!("unsupported key: {other}")),
                    }
                }
                if let Some(enabled) = boot_change {
                    let changed = boot::apply(dir, enabled, dry_run)?;
                    for path in &changed {
                        println!(
                            "{} {}",
                            if dry_run { "would update" } else { "updated" },
                            path.display()
                        );
                    }
                    if changed.is_empty() {
                        println!("no changes");
                    }
                }
                if !login_changes.is_empty() {
                    let changed = greeter::apply_at(
                        Path::new(greeter::DEFAULT_CONFIG),
                        &login_changes,
                        dry_run,
                    )?;
                    for path in &changed {
                        println!(
                            "{} {}",
                            if dry_run { "would update" } else { "updated" },
                            path.display()
                        );
                    }
                    if changed.is_empty() {
                        println!("no changes");
                    }
                }
                Ok(())
            }
            other => Err(format!("unknown command: {other}")),
        }
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("mote-system-config: {error}");
        process::exit(2);
    }
}

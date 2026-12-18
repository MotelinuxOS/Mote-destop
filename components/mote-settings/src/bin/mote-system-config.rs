//! Privileged helper for system-level Mote settings.
//! Invoked via pkexec from mote-config; only supports explicit whitelisted keys.
use std::{env::args, path::Path, process};

use mote_settings::boot::{self, DEFAULT_ENTRIES_DIR};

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

Requires root. Only boot.splash in /boot/loader/entries/mote-linux*.conf is supported.
"
    );
}

fn run() -> Result<(), String> {
    let mut json = false;
    let mut dry_run = false;
    let mut positionals = Vec::new();
    for arg in args().skip(1) {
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
    if positionals.is_empty() {
        usage();
        return Err("missing command".into());
    }
    let dir = Path::new(DEFAULT_ENTRIES_DIR);
    match positionals[0].as_str() {
        "get" => {
            if positionals.len() != 2 || positionals[1] != "boot.splash" {
                return Err("only 'get boot.splash' is supported".into());
            }
            let enabled = boot::state(dir)?;
            let value = if enabled { "on" } else { "off" };
            if json {
                println!("{{\"key\":\"boot.splash\",\"value\":\"{value}\",\"reload\":\"reboot\"}}");
            } else {
                println!("{value}");
            }
            Ok(())
        }
        "set" => {
            if euid() != 0 {
                return Err("must run as root (use pkexec via mote-config)".into());
            }
            if positionals.len() != 2 {
                return Err("set requires exactly boot.splash=on|off".into());
            }
            let Some((key, value)) = positionals[1].split_once('=') else {
                return Err("expected boot.splash=on|off".into());
            };
            if key != "boot.splash" {
                return Err("only boot.splash is supported".into());
            }
            let enabled = match value {
                "on" => true,
                "off" => false,
                _ => return Err("boot.splash must be on or off".into()),
            };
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
            Ok(())
        }
        other => Err(format!("unknown command: {other}")),
    }
}

fn main() {
    if let Err(error) = run() {
        eprintln!("mote-system-config: {error}");
        process::exit(2);
    }
}

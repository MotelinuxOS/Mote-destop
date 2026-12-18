use crate::{Choice, LAUNCHER};
use gio::prelude::*;
use std::{
    env, fs,
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::PathBuf,
};

fn preference() -> Option<PathBuf> {
    env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .map(|p| p.join("mote/launcher"))
}
fn available(name: &str) -> bool {
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| {
        p.is_absolute()
            && p.join(name)
                .metadata()
                .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}
const PROGRAMS: [(&str, &str); 3] = [
    ("auto", "自动选择"),
    ("mote-launcher", "Mote Launcher"),
    ("fuzzel", "Fuzzel"),
];
fn launcher() -> Choice {
    let override_name = env::var_os("MOTE_LAUNCHER").filter(|v| !v.is_empty());
    let locked = override_name.is_some();
    let saved = override_name
        .map(|s| s.to_string_lossy().into_owned())
        .or_else(|| {
            preference()
                .and_then(|path| fs::read_to_string(path).ok())
                .map(|s| s.trim().to_owned())
        })
        .unwrap_or_else(|| "auto".into());
    let options = PROGRAMS
        .into_iter()
        .filter(|(name, _)| *name == "auto" || available(name))
        .map(|(name, label)| (name.into(), label.into()))
        .collect();
    Choice::new(options, saved, locked)
}
fn current(mime: &str) -> String {
    gio::AppInfo::default_for_type(mime, false)
        .and_then(|a| a.id())
        .map(|id| id.to_string())
        .unwrap_or_default()
}
pub fn read(mime: &str) -> Choice {
    if mime == LAUNCHER {
        return launcher();
    }
    let mut options: Vec<_> = gio::AppInfo::all_for_type(mime)
        .into_iter()
        .filter(|app| app.should_show())
        .filter_map(|app| Some((app.id()?.to_string(), app.display_name().to_string())))
        .collect();
    options.sort_by(|a, b| a.1.cmp(&b.1));
    Choice::new(options, current(mime), false)
}
fn save_launcher(name: &str) -> io::Result<()> {
    let path = preference().ok_or(io::ErrorKind::NotFound)?;
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .mode(0o600)
        .open(&temp)?;
    let r = writeln!(file, "{name}")
        .and_then(|_| file.sync_all())
        .and_then(|_| fs::rename(&temp, path));
    if r.is_err() {
        let _ = fs::remove_file(temp);
    }
    r
}
pub fn apply(mime: &str, id: &str) -> bool {
    if mime == LAUNCHER {
        return PROGRAMS.iter().any(|(program, _)| *program == id)
            && (id == "auto" || available(id))
            && save_launcher(id).is_ok()
            && launcher().saved == id;
    }
    gio::AppInfo::all_for_type(mime)
        .into_iter()
        .find(|app| app.should_show() && app.id().as_deref() == Some(id))
        .is_some_and(|app| app.set_as_default_for_type(mime).is_ok() && current(mime) == id)
}

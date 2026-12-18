use std::{
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Output},
};

struct Environment {
    root: PathBuf,
    config: PathBuf,
    home: PathBuf,
    bin: PathBuf,
}

impl Environment {
    fn new(name: &str) -> Self {
        let root = env::temp_dir().join(format!(
            "mote-config-test-{name}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        let config = root.join("config");
        let home = root.join("home");
        let bin = root.join("bin");
        fs::create_dir_all(&config).unwrap();
        fs::create_dir_all(&home).unwrap();
        fs::create_dir_all(&bin).unwrap();
        Self {
            root,
            config,
            home,
            bin,
        }
    }

    fn add_executable(&self, name: &str) {
        let path = self.bin.join(name);
        fs::write(&path, "#!/bin/sh\nexit 0\n").unwrap();
        let mut permissions = fs::metadata(&path).unwrap().permissions();
        permissions.set_mode(0o755);
        fs::set_permissions(&path, permissions).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_mote-config"))
            .args(args)
            .env("XDG_CONFIG_HOME", &self.config)
            .env("HOME", &self.home)
            .env("PATH", format!("{}:/usr/bin:/bin", self.bin.display()))
            .output()
            .unwrap()
    }

    fn stdout(&self, args: &[&str]) -> String {
        let output = self.run(args);
        assert!(
            output.status.success(),
            "command {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).unwrap()
    }

    fn appearance_file(&self) -> PathBuf {
        self.config.join("mote/appearance")
    }

    fn launcher_file(&self) -> PathBuf {
        self.config.join("mote/launcher")
    }

}

impl Drop for Environment {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

#[test]
fn defaults_schema_and_info() {
    let env = Environment::new("defaults");
    let list = env.stdout(&["list"]);
    assert!(list.contains("appearance.mode=light"));
    assert!(list.contains("appearance.accent=iris"));
    assert!(list.contains("appearance.motion=normal"));
    assert!(list.contains("launcher.program=auto"));

    let schema = env.stdout(&["schema"]);
    assert!(schema.contains("appearance.mode"));
    assert!(schema.contains("light|dark"));
    assert!(schema.contains("iris|ocean|mono|amber|rose|mint"));
    assert!(schema.contains("boot.splash"));
    assert!(schema.contains("on|off"));
    assert!(schema.contains("scope: system"));

    let info = env.stdout(&["info", "--json"]);
    assert!(info.contains("\"version\""));
    assert!(info.contains("\"appearance\""));
    assert!(info.contains("\"mode\":\"light\""));
    assert!(info.contains("\"fuzzel\":false"));
    assert!(info.contains("\"boot_splash\""));
    assert!(!env.appearance_file().exists());
    assert!(!env.launcher_file().exists());
}

#[test]
fn set_dry_run_then_apply_and_unset() {
    let env = Environment::new("set");
    let dry = env.stdout(&[
        "set",
        "appearance.mode=dark",
        "appearance.accent=ocean",
        "--dry-run",
    ]);
    assert!(dry.contains("would set appearance.mode"));
    assert!(dry.contains("would set appearance.accent"));
    assert!(!env.appearance_file().exists());

    let output = env.stdout(&["set", "appearance.mode=dark", "appearance.accent=ocean"]);
    assert!(output.contains("set appearance.mode"));
    assert!(output.contains("reload: relogin"));
    let text = read(&env.appearance_file());
    assert!(text.contains("mode=dark"));
    assert!(text.contains("accent=ocean"));
    assert_eq!(env.stdout(&["get", "appearance.mode"]).trim(), "dark");
    assert_eq!(env.stdout(&["get", "appearance.accent"]).trim(), "ocean");

    // A second write keeps a backup of the previous content and preserves unknown lines.
    fs::write(
        env.appearance_file(),
        "mode=dark\naccent=ocean\nfuture_key=keep\n",
    )
    .unwrap();
    env.stdout(&["set", "appearance.motion=reduced"]);
    let text = read(&env.appearance_file());
    assert!(
        text.contains("future_key=keep"),
        "unknown lines must be preserved"
    );
    assert!(text.contains("motion=reduced"));
    assert!(read(&env.appearance_file().with_extension("bak")).contains("future_key=keep"));

    env.stdout(&["unset", "appearance.accent"]);
    let text = read(&env.appearance_file());
    assert!(!text.contains("accent="));
    assert_eq!(env.stdout(&["get", "appearance.accent"]).trim(), "iris");
    assert!(env.stdout(&["validate"]).trim() == "OK");
}

#[test]
fn invalid_values_fail_without_writing() {
    let env = Environment::new("invalid");
    let output = env.run(&["set", "appearance.mode=purple"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid value"));
    assert!(!env.appearance_file().exists());

    let output = env.run(&["set", "no.such.key=1"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("unknown key"));

    fs::create_dir_all(env.config.join("mote")).unwrap();
    fs::write(env.appearance_file(), "mode=dark\naccent=not-a-color\n").unwrap();
    let output = env.run(&["validate"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("accent"));
}

#[test]
fn launcher_requires_executable_when_selected() {
    let env = Environment::new("launcher");
    let output = env.run(&["set", "launcher.program=fuzzel"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not executable"));
    assert!(!env.launcher_file().exists());

    env.add_executable("fuzzel");
    let output = env.stdout(&["set", "launcher.program=fuzzel"]);
    assert!(output.contains("set launcher.program"));
    assert_eq!(read(&env.launcher_file()).trim(), "fuzzel");
    assert_eq!(env.stdout(&["get", "launcher.program"]).trim(), "fuzzel");

    env.stdout(&["set", "launcher.program=auto"]);
    assert_eq!(env.stdout(&["get", "launcher.program"]).trim(), "auto");

    let info = env.stdout(&["info", "--json"]);
    assert!(info.contains("\"fuzzel\":true"));
}

#[test]
fn diff_reports_changes() {
    let env = Environment::new("diff");
    assert!(
        env.stdout(&["diff"])
            .contains("no differences from defaults")
    );
    env.stdout(&["set", "appearance.accent=rose"]);
    let diff = env.stdout(&["diff"]);
    assert!(diff.contains("appearance.accent"));
    assert!(diff.contains("iris (default) -> rose (current)"));
}


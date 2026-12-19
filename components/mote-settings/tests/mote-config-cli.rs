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

    fn bar_file(&self) -> PathBuf {
        self.config.join("mote/bar")
    }

    fn wallpaper_file(&self) -> PathBuf {
        self.config.join("mote/wallpaper")
    }

    fn screensaver_file(&self) -> PathBuf {
        self.config.join("mote/screensaver")
    }

    fn wallpaper_png(&self) -> PathBuf {
        let path = self.root.join("wall.png");
        fs::write(&path, b"\x89PNG\r\n\x1a\nrest").unwrap();
        path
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
    assert!(list.contains("bar.provider=mote-shell"));
    assert!(list.contains("wallpaper.image=/usr/share/mote/wallpapers/mote-grid.png"));
    assert!(list.contains("wallpaper.mode=fill"));
    assert!(list.contains("wallpaper.color=101015"));
    assert!(list.contains("screensaver.enabled=on"));
    assert!(list.contains("screensaver.timeout=300"));
    assert!(list.contains("screensaver.lock_timeout=600"));

    let schema = env.stdout(&["schema"]);
    assert!(schema.contains("appearance.mode"));
    assert!(schema.contains("light|dark"));
    assert!(schema.contains("iris|ocean|mono|amber|rose|mint"));
    assert!(schema.contains("boot.splash"));
    assert!(schema.contains("login.theme"));
    assert!(schema.contains("mote|classic"));
    assert!(schema.contains("login.remember"));
    assert!(schema.contains("login.asterisks"));
    assert!(schema.contains("on|off"));
    assert!(schema.contains("scope: system"));
    assert!(schema.contains("wallpaper.image"));
    assert!(schema.contains("fill|fit|stretch|center|tile"));
    assert!(schema.contains("RRGGBB"));
    assert!(schema.contains("reload: wallpaper"));
    assert!(schema.contains("bar.provider"));
    assert!(schema.contains("ironbar|mote-shell"));
    assert!(schema.contains("screensaver.enabled"));
    assert!(schema.contains("screensaver.timeout"));
    assert!(schema.contains("screensaver.lock_timeout"));
    assert!(schema.contains("reload: relogin"));
    let schema_json = env.stdout(&["schema", "--json"]);
    assert!(schema_json.contains("\"key\":\"screensaver.timeout\",\"type\":\"integer\""));

    let info = env.stdout(&["info", "--json"]);
    assert!(info.contains("\"version\""));
    assert!(info.contains("\"appearance\""));
    assert!(info.contains("\"mode\":\"light\""));
    assert!(info.contains("\"fuzzel\":false"));
    assert!(info.contains("\"bar\":{\"provider\":\"mote-shell\""));
    assert!(info.contains("\"boot_splash\""));
    assert!(info.contains("\"login_file\":\"/etc/greetd/config.toml\""));
    assert!(info.contains("\"login\":{\"theme\":"));
    assert!(info.contains("\"wallpaper\":{\"image\""));
    assert!(info.contains(
        "\"screensaver\":{\"enabled\":\"on\",\"timeout\":\"300\",\"lock_timeout\":\"600\"}"
    ));
    assert!(!env.appearance_file().exists());
    assert!(!env.launcher_file().exists());
    assert!(!env.bar_file().exists());
    assert!(!env.wallpaper_file().exists());
    assert!(!env.screensaver_file().exists());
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
fn bar_provider_switches_with_fallback() {
    let env = Environment::new("bar-provider");
    assert_eq!(env.stdout(&["get", "bar.provider"]).trim(), "mote-shell");
    let output = env.run(&["set", "bar.provider=mote-shell"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("not executable"));
    assert!(!env.bar_file().exists());

    env.add_executable("mote-shell");
    env.stdout(&["set", "bar.provider=ironbar"]);
    assert_eq!(read(&env.bar_file()).trim(), "provider=ironbar");
    assert_eq!(env.stdout(&["get", "bar.provider"]).trim(), "ironbar");
    let diff = env.stdout(&["diff"]);
    assert!(diff.contains("bar.provider: mote-shell (default) -> ironbar (current)"));
    let info = env.stdout(&["info", "--json"]);
    assert!(info.contains("\"provider\":\"ironbar\""));
    assert!(info.contains("\"mote-shell\":true"));

    fs::write(env.bar_file(), "future=keep\nprovider=ironbar\n").unwrap();
    let output = env.stdout(&["set", "bar.provider=mote-shell"]);
    assert!(output.contains("set bar.provider"));
    let text = read(&env.bar_file());
    assert!(text.contains("future=keep"));
    assert!(text.contains("provider=mote-shell"));
    assert!(read(&env.bar_file().with_extension("bak")).contains("provider=ironbar"));
    env.stdout(&["set", "bar.provider=ironbar"]);
    env.stdout(&["unset", "bar.provider"]);
    assert_eq!(env.stdout(&["get", "bar.provider"]).trim(), "mote-shell");
    let text = read(&env.bar_file());
    assert!(!text.contains("provider="));
    assert!(text.contains("future=keep"));

    let output = env.run(&["set", "bar.provider=waybar"]);
    assert!(!output.status.success());
    fs::write(env.bar_file(), "provider=bogus\n").unwrap();
    let output = env.run(&["validate"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("bar.provider"));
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

#[test]
fn wallpaper_sets_safely_and_validates_inputs() {
    let env = Environment::new("wallpaper");
    let png = env.wallpaper_png();
    let png_str = png.to_str().unwrap();
    let dry = env.stdout(&[
        "set",
        &format!("wallpaper.image={png_str}"),
        "wallpaper.mode=fit",
        "wallpaper.color=#AABBCC",
        "--dry-run",
    ]);
    assert!(dry.contains("would set wallpaper.image"));
    assert!(dry.contains("would set wallpaper.mode"));
    assert!(dry.contains("would set wallpaper.color"));
    assert!(!env.wallpaper_file().exists());

    let output = env.stdout(&[
        "set",
        &format!("wallpaper.image={png_str}"),
        "wallpaper.mode=fit",
        "wallpaper.color=#AABBCC",
    ]);
    assert!(output.contains("set wallpaper.image"));
    assert!(output.contains("reload: wallpaper"));
    let text = read(&env.wallpaper_file());
    assert!(text.contains(&format!("image={png_str}")));
    assert!(text.contains("mode=fit"));
    assert!(text.contains("color=aabbcc"));
    assert_eq!(env.stdout(&["get", "wallpaper.image"]).trim(), png_str);
    assert_eq!(env.stdout(&["get", "wallpaper.mode"]).trim(), "fit");
    assert_eq!(env.stdout(&["get", "wallpaper.color"]).trim(), "aabbcc");
    assert_eq!(
        fs::metadata(env.wallpaper_file())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    fs::write(
        env.wallpaper_file(),
        format!("future=keep\nimage={png_str}\nmode=fit\ncolor=aabbcc\n"),
    )
    .unwrap();
    env.stdout(&["set", "wallpaper.mode=tile"]);
    let text = read(&env.wallpaper_file());
    assert!(text.contains("future=keep"));
    assert!(text.contains("mode=tile"));
    assert!(read(&env.wallpaper_file().with_extension("bak")).contains("future=keep"));
    let diff = env.stdout(&["diff"]);
    assert!(diff.contains("wallpaper.mode"));
    assert!(diff.contains("fill (default) -> tile (current)"));

    env.stdout(&["unset", "wallpaper.color"]);
    assert_eq!(env.stdout(&["get", "wallpaper.color"]).trim(), "101015");
    env.stdout(&["unset", "wallpaper.image"]);
    assert_eq!(
        env.stdout(&["get", "wallpaper.image"]).trim(),
        "/usr/share/mote/wallpapers/mote-grid.png"
    );
    assert_eq!(env.stdout(&["validate"]).trim(), "OK");

    let missing = env.root.join("missing.png");
    for args in [
        vec![
            "set".to_string(),
            format!("wallpaper.image={}", missing.display()),
        ],
        vec![
            "set".to_string(),
            format!("wallpaper.image={}", env.wallpaper_file().display()),
        ],
        vec!["set".to_string(), "wallpaper.mode=bogus".to_string()],
        vec!["set".to_string(), "wallpaper.color=12345".to_string()],
    ] {
        let refs: Vec<&str> = args.iter().map(String::as_str).collect();
        let output = env.run(&refs);
        assert!(!output.status.success(), "{args:?} unexpectedly succeeded");
    }

    fs::write(
        env.wallpaper_file(),
        format!("image={png_str}\nmode=bogus\n"),
    )
    .unwrap();
    let output = env.run(&["validate"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("wallpaper.mode"));
}

#[test]
fn screensaver_sets_safely_and_validates_inputs() {
    let env = Environment::new("screensaver");
    let dry = env.stdout(&[
        "set",
        "screensaver.enabled=off",
        "screensaver.timeout=120",
        "screensaver.lock_timeout=240",
        "--dry-run",
    ]);
    assert!(dry.contains("would set screensaver.enabled"));
    assert!(dry.contains("would set screensaver.timeout"));
    assert!(dry.contains("would set screensaver.lock_timeout"));
    assert!(!env.screensaver_file().exists());

    let output = env.stdout(&[
        "set",
        "screensaver.enabled=off",
        "screensaver.timeout=120",
        "screensaver.lock_timeout=240",
    ]);
    assert!(output.contains("set screensaver.enabled"));
    assert!(output.contains("reload: relogin"));
    let text = read(&env.screensaver_file());
    assert!(text.contains("enabled=off"));
    assert!(text.contains("timeout=120"));
    assert!(text.contains("lock_timeout=240"));
    assert_eq!(env.stdout(&["get", "screensaver.enabled"]).trim(), "off");
    assert_eq!(env.stdout(&["get", "screensaver.timeout"]).trim(), "120");
    assert_eq!(
        env.stdout(&["get", "screensaver.lock_timeout"]).trim(),
        "240"
    );
    assert_eq!(
        fs::metadata(env.screensaver_file())
            .unwrap()
            .permissions()
            .mode()
            & 0o777,
        0o600
    );

    fs::write(
        env.screensaver_file(),
        "future=keep\nenabled=off\ntimeout=120\nlock_timeout=240\n",
    )
    .unwrap();
    env.stdout(&["set", "screensaver.enabled=on"]);
    let text = read(&env.screensaver_file());
    assert!(text.contains("future=keep"));
    assert!(text.contains("enabled=on"));
    assert!(read(&env.screensaver_file().with_extension("bak")).contains("future=keep"));
    let diff = env.stdout(&["diff"]);
    assert!(diff.contains("screensaver.timeout"));
    assert!(diff.contains("300 (default) -> 120 (current)"));

    env.stdout(&[
        "set",
        "screensaver.timeout=1200",
        "screensaver.lock_timeout=2400",
    ]);
    assert_eq!(env.stdout(&["get", "screensaver.timeout"]).trim(), "1200");
    assert_eq!(
        env.stdout(&["get", "screensaver.lock_timeout"]).trim(),
        "2400"
    );
    for args in [
        vec!["set", "screensaver.enabled=maybe"],
        vec!["set", "screensaver.timeout=29"],
        vec!["set", "screensaver.lock_timeout=59"],
        vec!["set", "screensaver.timeout=2400"],
        vec!["set", "screensaver.lock_timeout=100"],
    ] {
        let output = env.run(&args);
        assert!(!output.status.success(), "{args:?} unexpectedly succeeded");
    }

    env.stdout(&[
        "unset",
        "screensaver.enabled",
        "screensaver.timeout",
        "screensaver.lock_timeout",
    ]);
    assert_eq!(env.stdout(&["get", "screensaver.enabled"]).trim(), "on");
    assert_eq!(env.stdout(&["get", "screensaver.timeout"]).trim(), "300");
    assert_eq!(
        env.stdout(&["get", "screensaver.lock_timeout"]).trim(),
        "600"
    );
    assert_eq!(env.stdout(&["validate"]).trim(), "OK");

    fs::write(
        env.screensaver_file(),
        "enabled=on\ntimeout=600\nlock_timeout=300\n",
    )
    .unwrap();
    let output = env.run(&["validate"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("screensaver.lock_timeout"));
}

#[test]
fn login_schema_validation_and_dry_run() {
    let env = Environment::new("login");
    let schema_json = env.stdout(&["schema", "--json"]);
    assert!(schema_json.contains("\"key\":\"login.theme\""));
    assert!(schema_json.contains("\"key\":\"login.remember\""));
    assert!(schema_json.contains("\"key\":\"login.asterisks\""));
    assert!(schema_json.contains("\"privileged\":true"));
    assert!(schema_json.contains("\"scope\":\"system\""));
    assert!(schema_json.contains("\"file\":\"/etc/greetd/config.toml\""));

    let theme = env.stdout(&["get", "login.theme"]);
    assert!(!theme.trim().is_empty());
    let output = env.run(&["set", "login.theme=neon"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("invalid value"));
    let output = env.run(&["set", "login.remember=maybe"]);
    assert!(!output.status.success());
    let output = env.run(&["get", "login.nope"]);
    assert!(!output.status.success());

    if !Path::new("/etc/greetd/config.toml").exists() {
        let dry = env.stdout(&["set", "login.theme=classic", "--dry-run", "--json"]);
        assert!(dry.contains("\"dry_run\":true"));
        assert!(dry.contains("\"changed\":[\"login.theme\"]"));
        assert!(dry.contains("/etc/greetd/config.toml"));
        assert!(dry.contains("\"scope\":\"system\""));
        assert!(!Path::new("/etc/greetd/config.toml").exists());
    }
}

#[test]
fn build_receipt_reports_fields_and_verification_state() {
    let env = Environment::new("receipt");
    let receipt = env.root.join("build-receipt.json");
    fs::write(
        &receipt,
        "{\n  \"catalog_commit\": \"2222\",\n  \"desktop_commit\": \"1111\",\n  \"format_version\": 1,\n  \"kind\": \"mote-build-receipt\",\n  \"source_date_epoch\": 1797600000,\n  \"version\": \"2026.12.18\"\n}\n",
    )
    .unwrap();
    let run = |path: &Path, keyring: &Path| {
        Command::new(env!("CARGO_BIN_EXE_mote-config"))
            .args(["build-receipt", "--json"])
            .env("XDG_CONFIG_HOME", &env.config)
            .env("HOME", &env.home)
            .env("PATH", format!("{}:/usr/bin:/bin", env.bin.display()))
            .env("MOTE_BUILD_RECEIPT", path)
            .env("MOTE_BUILD_KEYRING", keyring)
            .output()
            .unwrap()
    };

    let missing_keyring = env.root.join("offline-keyring.gpg");
    let output = run(&receipt, &missing_keyring);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"kind\":\"mote-build-receipt\""));
    assert!(text.contains("\"version\":\"2026.12.18\""));
    assert!(text.contains("\"source_date_epoch\":1797600000"));
    assert!(text.contains("\"desktop_commit\":\"1111\""));
    assert!(text.contains("\"signature_verified\":false"));

    fs::write(env.root.join("build-receipt.json.sig"), b"sig").unwrap();
    fs::write(&missing_keyring, b"keyring").unwrap();
    env.add_executable("gpgv");
    let output = run(&receipt, &missing_keyring);
    assert!(output.status.success());
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(text.contains("\"signature_verified\":true"));
}

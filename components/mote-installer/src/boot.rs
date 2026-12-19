pub const SYSTEM_SERVICES: [&str; 4] = [
    "greetd.service",
    "systemd-networkd.service",
    "systemd-resolved.service",
    "systemd-timesyncd.service",
];

pub fn loader_conf() -> String {
    "timeout 3\ndefault mote-linux.conf\neditor no\n".into()
}

pub fn entry_linux(root_uuid: &str, fallback: bool) -> Result<String, String> {
    if !valid_uuid(root_uuid) {
        return Err("根分区 UUID 不合法".into());
    }
    let initrd = if fallback {
        "/initramfs-linux-fallback.img"
    } else {
        "/initramfs-linux.img"
    };
    let title = if fallback {
        "Mote Linux (fallback)"
    } else {
        "Mote Linux"
    };
    Ok(format!(
        "title   {title}\nlinux   /vmlinuz-linux\ninitrd  {initrd}\noptions root=UUID={root_uuid} rw quiet splash\n"
    ))
}

fn valid_uuid(value: &str) -> bool {
    value.len() >= 8
        && value.len() <= 64
        && value.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        && value.bytes().any(|b| b.is_ascii_hexdigit())
}

pub fn greetd_config() -> String {
    "[terminal]\nvt = 1\n\n[default_session]\ncommand = \"tuigreet --time --time-format '%Y-%m-%d %H:%M' --title --custom-title 'Mote Linux' --greeting 'MOTE GRID  //  SIGN IN' --greet-align center --width 64 --window-padding 2 --container-padding 2 --prompt-padding 1 --remember --asterisks --theme 'border=lightblue;text=white;time=gray;title=lightcyan;greet=lightcyan;prompt=lightcyan;input=white;action=gray;button=lightblue;container=black' --cmd /usr/bin/mote-session\"\nuser = \"greeter\"\n".into()
}

pub fn locale_gen() -> String {
    "en_US.UTF-8 UTF-8\nzh_CN.UTF-8 UTF-8\n".into()
}

pub fn locale_conf(locale: &str) -> String {
    format!("LANG={locale}\n")
}

pub fn vconsole_conf(keymap: &str) -> String {
    format!("KEYMAP={keymap}\n")
}

pub fn hosts(hostname: &str) -> String {
    format!("127.0.0.1 localhost\n::1 localhost\n127.0.1.1 {hostname}.localdomain {hostname}\n")
}

pub fn sudoers_wheel() -> String {
    "%wheel ALL=(ALL:ALL) ALL\n".into()
}

pub fn pacman_conf_official() -> String {
    "[options]\nHoldPkg     = pacman glibc\nArchitecture = auto\nParallelDownloads = 5\nSigLevel    = Required DatabaseOptional\nLocalFileSigLevel = Optional\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n".into()
}

pub const MOTE_BLOCK_BEGIN: &str = "# >>> Mote repository (managed by mote-system-config)";
pub const MOTE_BLOCK_END: &str = "# <<< Mote repository";

pub fn pacman_conf(repo_block: Option<&str>) -> String {
    let mut conf = pacman_conf_official();
    if let Some(block) = repo_block {
        let block = block.trim();
        if !block.is_empty() {
            conf.push('\n');
            conf.push_str(MOTE_BLOCK_BEGIN);
            conf.push('\n');
            conf.push_str(block);
            conf.push('\n');
            conf.push_str(MOTE_BLOCK_END);
            conf.push('\n');
        }
    }
    conf
}

pub fn mkinitcpio_with_microcode(conf: &str) -> Result<String, String> {
    let mut found = false;
    let mut out = String::new();
    for line in conf.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("HOOKS=") {
            found = true;
            let inside = trimmed
                .split_once('(')
                .and_then(|(_, rest)| rest.split_once(')').map(|(inner, _)| inner))
                .ok_or_else(|| "mkinitcpio.conf 的 HOOKS 行格式无法识别".to_string())?;
            let mut hooks: Vec<&str> = inside.split_whitespace().collect();
            if !hooks.contains(&"microcode") {
                if let Some(pos) = hooks.iter().position(|h| *h == "autodetect") {
                    hooks.insert(pos + 1, "microcode");
                } else if let Some(pos) = hooks.iter().position(|h| *h == "udev") {
                    hooks.insert(pos + 1, "microcode");
                } else if let Some(pos) = hooks.iter().position(|h| *h == "systemd") {
                    hooks.insert(pos + 1, "microcode");
                } else {
                    hooks.insert(0, "microcode");
                }
            }
            if !hooks.contains(&"plymouth") {
                if let Some(pos) = hooks.iter().position(|h| *h == "microcode") {
                    hooks.insert(pos + 1, "plymouth");
                } else if let Some(pos) = hooks.iter().position(|h| *h == "autodetect") {
                    hooks.insert(pos + 1, "plymouth");
                } else if let Some(pos) = hooks.iter().position(|h| *h == "systemd") {
                    hooks.insert(pos + 1, "plymouth");
                } else if let Some(pos) = hooks.iter().position(|h| *h == "udev") {
                    hooks.insert(pos + 1, "plymouth");
                } else {
                    hooks.insert(0, "plymouth");
                }
            }
            out.push_str(&format!("HOOKS=({})\n", hooks.join(" ")));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !found {
        return Err("mkinitcpio.conf 缺少 HOOKS 配置".into());
    }
    Ok(out)
}

pub fn mkinitcpio_fallback_preset(preset: &str) -> Result<String, String> {
    let keep_fallback_image = preset
        .lines()
        .any(|line| line.trim().starts_with("fallback_image="));
    let keep_fallback_options = preset
        .lines()
        .any(|line| line.trim().starts_with("fallback_options="));
    let mut presets_found = false;
    let mut fallback_image_found = false;
    let mut fallback_options_found = false;
    let mut out = String::new();
    for line in preset.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("PRESETS=") {
            presets_found = true;
            let inside = trimmed
                .split_once('(')
                .and_then(|(_, rest)| rest.split_once(')').map(|(inner, _)| inner))
                .ok_or_else(|| "linux.preset 的 PRESETS 行格式无法识别".to_string())?;
            let mut names: Vec<&str> = inside
                .split_whitespace()
                .filter_map(|token| token.strip_prefix('\'').and_then(|t| t.strip_suffix('\'')))
                .collect();
            for required in ["default", "fallback"] {
                if !names.contains(&required) {
                    names.push(required);
                }
            }
            let rendered = names
                .iter()
                .map(|name| format!("'{name}'"))
                .collect::<Vec<_>>()
                .join(" ");
            out.push_str(&format!("PRESETS=({rendered})\n"));
        } else if trimmed.starts_with("fallback_image=") {
            fallback_image_found = true;
            out.push_str(line);
            out.push('\n');
        } else if trimmed.starts_with("#fallback_image=") {
            fallback_image_found = true;
            if keep_fallback_image {
                out.push_str(line);
                out.push('\n');
            } else {
                out.push_str("fallback_image=\"/boot/initramfs-linux-fallback.img\"\n");
            }
        } else if trimmed.starts_with("fallback_options=") {
            fallback_options_found = true;
            out.push_str(line);
            out.push('\n');
        } else if trimmed.starts_with("#fallback_options=") {
            fallback_options_found = true;
            if keep_fallback_options {
                out.push_str(line);
                out.push('\n');
            } else {
                out.push_str("fallback_options=\"-S autodetect,plymouth\"\n");
            }
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !presets_found {
        return Err("linux.preset 缺少 PRESETS 配置".into());
    }
    if !fallback_image_found {
        out.push_str("fallback_image=\"/boot/initramfs-linux-fallback.img\"\n");
    }
    if !fallback_options_found {
        out.push_str("fallback_options=\"-S autodetect,plymouth\"\n");
    }
    Ok(out)
}

/// Produce a temporary preset that contains only one of the configured
/// preset names while preserving every option (kernel, config, image paths,
/// default/fallback options) from the original preset.
pub fn preset_for_single(preset: &str, keep: &str) -> Result<String, String> {
    if !matches!(keep, "default" | "fallback") {
        return Err("不支持的 mkinitcpio preset 名称".into());
    }
    let mut found = false;
    let mut out = String::new();
    for line in preset.lines() {
        let trimmed = line.trim();
        if trimmed.starts_with("PRESETS=") && !trimmed.starts_with('#') {
            found = true;
            out.push_str(&format!("PRESETS=('{keep}')\n"));
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    if !found {
        return Err("linux.preset 缺少 PRESETS 配置".into());
    }
    Ok(out)
}

/// Two mkinitcpio processes are only allowed when both CPU parallelism and
/// available memory can absorb the peak. A 2 GiB VM reports MemTotal < 2 GiB,
/// so it always stays on the serial `mkinitcpio -P` path until a 2 GiB peak
/// memory measurement explicitly enables parallel generation.
pub const PARALLEL_INITRAMFS_MIN_CORES: usize = 2;
pub const PARALLEL_INITRAMFS_MIN_AVAILABLE_BYTES: u64 = 2 * 1024 * 1024 * 1024 + 512 * 1024 * 1024;

pub fn parallel_initramfs_allowed(cores: usize, mem_available_bytes: u64) -> bool {
    cores >= PARALLEL_INITRAMFS_MIN_CORES
        && mem_available_bytes >= PARALLEL_INITRAMFS_MIN_AVAILABLE_BYTES
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fallback_preset_enables_default_fallback_image_and_options() {
        let preset = "# mkinitcpio preset\nALL_kver=\"/boot/vmlinuz-linux\"\n\nPRESETS=('default')\n#PRESETS=('default' 'fallback')\ndefault_image=\"/boot/initramfs-linux.img\"\n#fallback_image=\"/boot/initramfs-linux-fallback.img\"\n#fallback_options=\"-S autodetect\"\n";
        let out = mkinitcpio_fallback_preset(preset).unwrap();
        assert!(out.contains("PRESETS=('default' 'fallback')\n"));
        assert!(out.contains("fallback_image=\"/boot/initramfs-linux-fallback.img\"\n"));
        assert!(out.contains("fallback_options=\"-S autodetect,plymouth\"\n"));
        assert!(!out.contains("#fallback_image="));
        assert!(!out.contains("#fallback_options="));
        assert_eq!(mkinitcpio_fallback_preset(&out).unwrap(), out);
        assert!(mkinitcpio_fallback_preset("ALL_kver=\"/boot/vmlinuz-linux\"\n").is_err());
    }

    #[test]
    fn fallback_preset_adds_missing_settings() {
        let out = mkinitcpio_fallback_preset("PRESETS=('default' 'fallback')\n").unwrap();
        assert!(out.contains("fallback_image=\"/boot/initramfs-linux-fallback.img\"\n"));
        assert!(out.contains("fallback_options=\"-S autodetect,plymouth\"\n"));
    }

    #[test]
    fn fallback_preset_preserves_explicit_user_settings() {
        let preset = "PRESETS=('default' 'fallback')\nfallback_image=\"/boot/custom-fallback.img\"\nfallback_options=\"-S autodetect -T custom\"\n";
        let out = mkinitcpio_fallback_preset(preset).unwrap();
        assert_eq!(out, preset);

        let mixed = "PRESETS=('default')\n#fallback_image=\"/boot/initramfs-linux-fallback.img\"\nfallback_options=\"-S custom\"\n";
        let out = mkinitcpio_fallback_preset(mixed).unwrap();
        assert!(out.contains("PRESETS=('default' 'fallback')\n"));
        assert!(out.contains("fallback_image=\"/boot/initramfs-linux-fallback.img\"\n"));
        assert!(out.contains("fallback_options=\"-S custom\"\n"));
    }

    #[test]
    fn boot_entries_reference_root_uuid_and_initramfs() {
        let main = entry_linux("1234abcd-0000-0000-0000-0123456789ab", false).unwrap();
        assert!(main.contains("linux   /vmlinuz-linux"));
        assert!(main.contains("initrd  /initramfs-linux.img"));
        assert!(
            main.contains("options root=UUID=1234abcd-0000-0000-0000-0123456789ab rw quiet splash")
        );
        let fallback = entry_linux("1234abcd-0000-0000-0000-0123456789ab", true).unwrap();
        assert!(fallback.contains("/initramfs-linux-fallback.img"));
        assert!(fallback.contains("(fallback)"));
        assert!(entry_linux("; rm -rf", false).is_err());
        assert!(entry_linux("", false).is_err());
    }

    #[test]
    fn loader_disables_editor_and_has_timeout() {
        let c = loader_conf();
        assert!(c.contains("default mote-linux.conf"));
        assert!(c.contains("editor no"));
        assert!(c.contains("timeout 3"));
    }

    #[test]
    fn microcode_and_plymouth_hooks_are_inserted_after_autodetect() {
        let conf = "MODULES=(ext4)\nHOOKS=(base udev autodetect modconf block filesystems fsck)\n";
        let out = mkinitcpio_with_microcode(conf).unwrap();
        assert!(out.contains(
            "HOOKS=(base udev autodetect microcode plymouth modconf block filesystems fsck)"
        ));
        let already = "HOOKS=(base udev autodetect microcode plymouth block)\n";
        assert_eq!(mkinitcpio_with_microcode(already).unwrap(), already);
        assert!(mkinitcpio_with_microcode("MODULES=()\n").is_err());
    }

    #[test]
    fn graphical_login_uses_greetd_tuigreet_with_mote_session() {
        let c = greetd_config();
        assert!(c.contains("[default_session]"));
        assert!(
            c.contains(
                "command = \"tuigreet --time --time-format '%Y-%m-%d %H:%M' --title --custom-title 'Mote Linux' --greeting 'MOTE GRID  //  SIGN IN' --greet-align center --width 64 --window-padding 2 --container-padding 2 --prompt-padding 1 --remember --asterisks --theme 'border=lightblue;text=white;time=gray;title=lightcyan;greet=lightcyan;prompt=lightcyan;input=white;action=gray;button=lightblue;container=black' --cmd /usr/bin/mote-session\""
            )
        );
        assert!(c.contains("user = \"greeter\""));
    }

    #[test]
    fn system_files_are_deterministic() {
        assert_eq!(
            hosts("mote"),
            "127.0.0.1 localhost\n::1 localhost\n127.0.1.1 mote.localdomain mote\n"
        );
        assert_eq!(locale_conf("zh_CN.UTF-8"), "LANG=zh_CN.UTF-8\n");
        assert_eq!(vconsole_conf("us"), "KEYMAP=us\n");
        assert_eq!(sudoers_wheel(), "%wheel ALL=(ALL:ALL) ALL\n");
        let pacman = pacman_conf_official();
        assert!(pacman.contains("[core]"));
        assert!(pacman.contains("[extra]"));
        assert!(!pacman.contains("[mote]"));
        assert!(!pacman.contains("file://"));
    }

    #[test]
    fn pacman_conf_appends_mote_repo_only_when_configured() {
        assert!(!pacman_conf(None).contains("[mote]"));
        let c = pacman_conf(Some(
            "[mote]\nSigLevel = Required DatabaseOptional\nServer = https://example.invalid/x86_64\n",
        ));
        assert_eq!(c.matches("[mote]").count(), 1);
        assert_eq!(c.matches(MOTE_BLOCK_BEGIN).count(), 1);
        assert_eq!(c.matches(MOTE_BLOCK_END).count(), 1);
        assert!(c.contains("Server = https://example.invalid/x86_64"));
        assert!(!c.contains("file://"));
    }

    #[test]
    fn split_preset_keeps_options_and_selects_one_image() {
        let preset = "ALL_config=\"/etc/mkinitcpio.conf\"\nALL_kver=\"/boot/vmlinuz-linux\"\nPRESETS=('default' 'fallback')\ndefault_image=\"/boot/initramfs-linux.img\"\nfallback_image=\"/boot/initramfs-linux-fallback.img\"\nfallback_options=\"-S custom\"\n";
        let default = preset_for_single(preset, "default").unwrap();
        assert!(default.contains("PRESETS=('default')\n"));
        assert!(default.contains("default_image=\"/boot/initramfs-linux.img\"\n"));
        assert!(default.contains("fallback_options=\"-S custom\"\n"));
        assert!(default.contains("ALL_kver=\"/boot/vmlinuz-linux\"\n"));
        let fallback = preset_for_single(preset, "fallback").unwrap();
        assert!(fallback.contains("PRESETS=('fallback')\n"));
        assert!(fallback.contains("fallback_image=\"/boot/initramfs-linux-fallback.img\"\n"));
        assert!(fallback.contains("ALL_config=\"/etc/mkinitcpio.conf\"\n"));
        assert!(preset_for_single("ALL_kver=\"/boot/vmlinuz-linux\"\n", "default").is_err());
        assert!(preset_for_single(preset, "other").is_err());
    }

    #[test]
    fn initramfs_parallel_requires_cores_and_memory_headroom() {
        assert!(!parallel_initramfs_allowed(1, u64::MAX));
        assert!(!parallel_initramfs_allowed(4, 1999 * 1024 * 1024));
        assert!(!parallel_initramfs_allowed(4, 2 * 1024 * 1024 * 1024));
        assert!(parallel_initramfs_allowed(2, PARALLEL_INITRAMFS_MIN_AVAILABLE_BYTES));
        let gib4 = 4u64 * 1024 * 1024 * 1024 - 1024 * 1024 * 1024;
        assert!(parallel_initramfs_allowed(4, gib4));
    }
}

use crate::boot;
use crate::net;
use crate::plan::{self, ExecEvent, InstallPlan};
use crate::probe::{self, Disk, ProbeResult};
use crate::source::{self, OfflineManifest};
use serde_json::json;
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, BufRead, BufReader, Read, Write};
use std::os::unix::fs::{MetadataExt, OpenOptionsExt, PermissionsExt};
use std::os::unix::io::AsRawFd;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::Duration;

pub const PLAN_MAX_BYTES: u64 = 64 * 1024;
pub const LOCK_PATH: &str = "/run/mote-installer.lock";
const SAFE_PATH: &str = "/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin";
const RECOVERY: &str = "分区或写入已开始：磁盘可能已被部分修改，不会自动重试分区。可重启后重试，或使用引导菜单的救援入口修复。";

pub struct Secret(Vec<u8>);

impl Secret {
    pub fn from_line(line: &str) -> Result<Self, String> {
        let value = line.trim_end_matches(['\r', '\n']);
        if !plan::valid_password(value) {
            return Err("密码不合法：需要 1–256 个字符且不能包含控制字符".into());
        }
        Ok(Self(value.as_bytes().to_vec()))
    }
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }
    fn clear(&mut self) {
        self.0.fill(0);
        self.0.clear();
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        self.clear();
    }
}

pub fn read_secret_from<R: BufRead>(reader: &mut R) -> Result<Secret, String> {
    let mut line = Vec::new();
    let mut byte = [0u8; 1];
    loop {
        match reader.read(&mut byte) {
            Ok(0) => break,
            Ok(_) => {
                if line.len() >= 1024 {
                    return Err("密码通道数据过长".into());
                }
                line.push(byte[0]);
                if byte[0] == b'\n' {
                    break;
                }
            }
            Err(err) => return Err(format!("读取密码通道失败：{err}")),
        }
    }
    if line.is_empty() {
        return Err("未收到受保护通道的密码".into());
    }
    let result = (|| {
        let text =
            std::str::from_utf8(&line).map_err(|_| "密码通道内容不是有效 UTF-8".to_string())?;
        Secret::from_line(text)
    })();
    line.fill(0);
    result
}

pub fn save_plan(path: &Path, plan: &InstallPlan) -> Result<(), String> {
    plan.validate()?;
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true).mode(0o600);
    let mut file = opts
        .open(path)
        .map_err(|err| format!("无法创建安装方案文件：{err}"))?;
    let data = serde_json::to_vec_pretty(plan).map_err(|e| format!("无法编码安装方案：{e}"))?;
    file.write_all(&data)
        .and_then(|_| file.write_all(b"\n"))
        .and_then(|_| file.sync_all())
        .map_err(|err| format!("无法写入安装方案文件：{err}"))?;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|err| format!("无法设置安装方案文件权限：{err}"))?;
    Ok(())
}

pub fn read_plan_secure(path: &Path) -> Result<InstallPlan, String> {
    let mut opts = OpenOptions::new();
    opts.read(true).custom_flags(libc::O_NOFOLLOW);
    let mut file = opts.open(path).map_err(|err| {
        if err.raw_os_error() == Some(libc::ELOOP) {
            "安装方案文件不能是符号链接".to_string()
        } else {
            format!("无法读取安装方案文件：{err}")
        }
    })?;
    let meta = file
        .metadata()
        .map_err(|err| format!("无法检查安装方案文件：{err}"))?;
    if !meta.is_file() {
        return Err("安装方案路径不是普通文件".into());
    }
    if meta.len() > PLAN_MAX_BYTES {
        return Err("安装方案文件过大".into());
    }
    if meta.mode() & 0o077 != 0 {
        return Err("安装方案文件权限过宽（需要仅所有者可读写）".into());
    }
    if let Ok(text) = std::env::var("PKEXEC_UID")
        && let Ok(uid) = text.parse::<u32>()
        && meta.uid() != uid
        && meta.uid() != 0
    {
        return Err("安装方案文件所有者与调用者不一致".into());
    }
    let mut data = String::new();
    file.read_to_string(&mut data)
        .map_err(|err| format!("无法读取安装方案：{err}"))?;
    let plan: InstallPlan =
        serde_json::from_str(&data).map_err(|_| "安装方案格式无效".to_string())?;
    plan.validate()?;
    Ok(plan)
}

pub fn verify_against_probe(plan: &InstallPlan, probe: &ProbeResult) -> Result<Disk, String> {
    plan.validate()?;
    if let Some(err) = &probe.error {
        return Err(format!("无法确认目标磁盘状态：{err}"));
    }
    if probe.arch != "x86_64" {
        return Err(format!("仅支持 x86_64，当前为 {}", probe.arch));
    }
    if !probe.uefi {
        return Err("未以 UEFI 模式启动；首版仅支持 UEFI".into());
    }
    let Some(disk) = probe
        .disks
        .iter()
        .find(|d| d.identity.path == plan.disk.path)
    else {
        return Err("目标磁盘不存在或已被移除，请重新选择磁盘".into());
    };
    if !disk.eligible {
        return Err(format!("目标磁盘已不可用：{}", disk.reasons.join("、")));
    }
    if disk.identity != plan.disk {
        if disk.identity.size_bytes != plan.disk.size_bytes {
            return Err("目标磁盘容量与方案不一致，请重新核对".into());
        }
        if disk.identity.dev != plan.disk.dev
            || disk.identity.model != plan.disk.model
            || disk.identity.serial != plan.disk.serial
            || disk.identity.wwn != plan.disk.wwn
        {
            return Err("目标设备标识已变化（可能已热插拔），请重新核对".into());
        }
        return Err("目标磁盘与安装方案不一致，请重新核对".into());
    }
    Ok(disk.clone())
}

fn verify_offline_source_at(root: &Path, plan: &InstallPlan) -> Result<OfflineManifest, String> {
    let binding = plan
        .source
        .as_ref()
        .ok_or_else(|| "离线安装方案缺少来源绑定".to_string())?;
    let source_dir = at_root(root, source::LIVE_SOURCE_DIR);
    let keyring = at_root(root, source::LIVE_TRUSTED_KEYRING);
    source::verify_source_with(&source_dir, binding, |manifest, signature| {
        source::verify_signature_gpgv(&keyring, manifest, signature)
    })
}

fn verify_offline_manifest_at(root: &Path, plan: &InstallPlan) -> Result<OfflineManifest, String> {
    let binding = plan
        .source
        .as_ref()
        .ok_or_else(|| "离线安装方案缺少来源绑定".to_string())?;
    let source_dir = at_root(root, source::LIVE_SOURCE_DIR);
    let keyring = at_root(root, source::LIVE_TRUSTED_KEYRING);
    source::verify_source_manifest_with(&source_dir, binding, |manifest, signature| {
        source::verify_signature_gpgv(&keyring, manifest, signature)
    })
}

fn verify_offline_selection(plan: &InstallPlan, manifest: &OfflineManifest) -> Result<(), String> {
    let catalog = mote_catalog::Catalog::bundled()?;
    for spec in catalog.plan_many(&plan.software)? {
        let name = spec.rsplit_once('/').map(|(_, name)| name).unwrap_or(&spec);
        if !manifest.contains_package(name) {
            return Err(format!(
                "所选软件包 {name} 不在离线镜像中；请取消该项或改用在线高级模式"
            ));
        }
    }
    Ok(())
}

pub fn check_plan_at(plan_path: &Path, root: &Path) -> Result<Disk, String> {
    let plan = read_plan_secure(plan_path)?;
    let probe = probe::probe_with(
        root,
        std::env::consts::ARCH,
        root.join("sys/firmware/efi").is_dir(),
    );
    let disk = verify_against_probe(&plan, &probe)?;
    if plan.backend == plan::Backend::Offline {
        let manifest = verify_offline_source_at(root, &plan)?;
        source::verify_capacity(&manifest, disk.identity.size_bytes)?;
        verify_offline_selection(&plan, &manifest)?;
    }
    Ok(disk)
}

pub fn sgdisk_args(plan: &InstallPlan) -> Vec<String> {
    vec![
        "--clear".into(),
        format!("--new=1:0:+{}M", plan.esp_mib),
        "--typecode=1:ef00".into(),
        "--change-name=1:MOTE_ESP".into(),
        "--new=2:0:0".into(),
        "--typecode=2:8300".into(),
        "--change-name=2:MOTE_ROOT".into(),
        plan.disk.path.clone(),
    ]
}

pub fn package_list(plan: &InstallPlan, ucode: &str, vulkan: &str) -> Result<Vec<String>, String> {
    let mut pkgs: Vec<String> = [
        "base",
        "linux",
        "linux-firmware",
        "pacman-mirrorlist",
        ucode,
        "mkinitcpio",
        "e2fsprogs",
        "dosfstools",
        "sudo",
        "mesa",
        "vulkan-icd-loader",
        vulkan,
        "mote-branding",
        "mote-plymouth",
        "fastfetch",
        "mote-desktop",
    ]
    .into_iter()
    .map(String::from)
    .collect();
    let catalog = mote_catalog::Catalog::bundled()?;
    for spec in catalog.plan_many(&plan.software)? {
        let pkg_name = spec.rsplit_once('/').map(|(_, name)| name).unwrap_or(&spec);
        if !pkgs.iter().any(|p| p == &spec || p == pkg_name) {
            pkgs.push(spec);
        }
    }
    Ok(pkgs)
}

pub fn detect_microcode(root: &Path) -> Result<&'static str, String> {
    let text = fs::read_to_string(at_root(root, "/proc/cpuinfo"))
        .map_err(|_| "无法读取 /proc/cpuinfo 识别 CPU".to_string())?;
    let mut vendor = None;
    for line in text.lines() {
        if let Some((key, value)) = line.split_once(':')
            && key.trim() == "vendor_id"
        {
            vendor = Some(value.trim().to_string());
            break;
        }
    }
    match vendor.as_deref() {
        Some("GenuineIntel") => Ok("intel-ucode"),
        Some("AuthenticAMD") => Ok("amd-ucode"),
        _ => Err("无法识别 CPU 厂商，暂不支持自动选择微码".into()),
    }
}

pub fn detect_vulkan(root: &Path) -> &'static str {
    let mut intel = false;
    let mut amd = false;
    if let Ok(entries) = fs::read_dir(at_root(root, "/sys/bus/pci/devices")) {
        for entry in entries.flatten() {
            let path = entry.path();
            let class = fs::read_to_string(path.join("class"))
                .ok()
                .and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
                .unwrap_or(0);
            if class >> 16 != 0x03 {
                continue;
            }
            let vendor = fs::read_to_string(path.join("vendor"))
                .ok()
                .and_then(|s| u32::from_str_radix(s.trim().trim_start_matches("0x"), 16).ok())
                .unwrap_or(0);
            match vendor {
                0x8086 => intel = true,
                0x1002 => amd = true,
                _ => {}
            }
        }
    }
    if intel {
        "vulkan-intel"
    } else if amd {
        "vulkan-radeon"
    } else {
        "vulkan-swrast"
    }
}

fn required_tools() -> [&'static str; 15] {
    [
        "sgdisk",
        "mkfs.fat",
        "mkfs.ext4",
        "pacstrap",
        "genfstab",
        "arch-chroot",
        "bootctl",
        "blkid",
        "partprobe",
        "udevadm",
        "mount",
        "umount",
        "sync",
        "unsquashfs",
        "gpgv",
    ]
}

fn tool_exists(name: &str) -> bool {
    let is_exec = |path: &Path| {
        fs::metadata(path)
            .map(|m| m.is_file() && m.mode() & 0o111 != 0)
            .unwrap_or(false)
    };
    if name.contains('/') {
        return is_exec(Path::new(name));
    }
    std::env::var_os("PATH")
        .map(|paths| std::env::split_paths(&paths).any(|dir| is_exec(&dir.join(name))))
        .unwrap_or(false)
}

fn check_tools() -> Result<(), String> {
    let missing: Vec<&str> = required_tools()
        .into_iter()
        .filter(|tool| !tool_exists(tool))
        .collect();
    if missing.is_empty() {
        Ok(())
    } else {
        Err(format!("缺少安装工具：{}", missing.join("、")))
    }
}

fn emit(event: &ExecEvent) {
    let mut out = io::stdout().lock();
    let _ = out.write_all(event.to_line().as_bytes());
    let _ = out.flush();
}

fn fail(stage: &str, message: String, writable: bool) -> i32 {
    emit(&ExecEvent::Failed {
        stage: stage.into(),
        message,
        writable,
        recovery: if writable {
            RECOVERY.into()
        } else {
            String::new()
        },
    });
    1
}

fn acquire_lock() -> Result<File, String> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .open(LOCK_PATH)
        .map_err(|err| format!("无法创建安装锁：{err}"))?;
    let res = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if res != 0 {
        return Err("已有安装进程在运行".into());
    }
    Ok(file)
}

fn at_root(root: &Path, abs: &str) -> PathBuf {
    root.join(abs.trim_start_matches('/'))
}

fn seed_user_dirs(mount_root: &Path, plan: &InstallPlan) -> Result<(), String> {
    let home = format!("/home/{}", plan.user);
    let mut args: Vec<String> = vec![
        "runuser".into(),
        "-u".into(),
        plan.user.clone(),
        "--".into(),
        "env".into(),
        format!("HOME={home}"),
        format!("LANG={}", plan.locale),
        format!("LC_ALL={}", plan.locale),
        format!("XDG_CONFIG_HOME={home}/.config"),
    ];
    if at_root(mount_root, "/usr/bin/mote-userdirs").is_file() {
        args.extend(["mote-userdirs".into(), "init".into(), "--quiet".into()]);
    } else {
        // MOTE-COMPAT(old-offline-image): drop after the next ISO/root image includes mote-userdirs.
        args.extend(["xdg-user-dirs-update".into(), "--force".into()]);
    }
    run_chroot(mount_root, &args).map_err(|e| format!("初始化用户目录失败：{e}"))?;
    Ok(())
}

fn read_root_text(root: &Path, abs: &str) -> Option<String> {
    fs::read_to_string(at_root(root, abs)).ok()
}

fn write_target(root: &Path, abs: &str, content: &str, mode: u32) -> Result<(), String> {
    let path = at_root(root, abs);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("无法创建目录 {abs}：{err}"))?;
    }
    let mut opts = OpenOptions::new();
    opts.write(true).create(true).truncate(true).mode(mode);
    let mut file = opts
        .open(&path)
        .map_err(|err| format!("无法写入 {abs}：{err}"))?;
    file.write_all(content.as_bytes())
        .map_err(|err| format!("无法写入 {abs}：{err}"))?;
    fs::set_permissions(&path, fs::Permissions::from_mode(mode))
        .map_err(|err| format!("无法设置 {abs} 权限：{err}"))?;
    Ok(())
}

fn sync_mounted_root(path: &Path) -> Result<(), String> {
    #[cfg(target_os = "linux")]
    {
        let dir = File::open(path).map_err(|err| format!("无法打开目标挂载点进行同步：{err}"))?;
        if unsafe { libc::syncfs(dir.as_raw_fd()) } != 0 {
            return Err(format!(
                "同步目标文件系统失败：{}",
                io::Error::last_os_error()
            ));
        }
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = path;
    }
    Ok(())
}

fn prune_staged_initramfs(dir: &Path) -> Result<(), String> {
    let entries = fs::read_dir(dir).map_err(|err| format!("无法读取 /boot 暂存目录：{err}"))?;
    for entry in entries {
        let entry = entry.map_err(|err| format!("无法读取 /boot 暂存目录项：{err}"))?;
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if name.starts_with("initramfs-") && name.ends_with(".img") {
            let path = entry.path();
            let meta = fs::symlink_metadata(&path)
                .map_err(|err| format!("无法检查 {}：{err}", path.display()))?;
            if meta.is_file() || meta.file_type().is_symlink() {
                fs::remove_file(&path)
                    .map_err(|err| format!("无法清理旧 initramfs {}：{err}", path.display()))?;
            }
        }
    }
    Ok(())
}

fn symlink_target(root: &Path, abs: &str, target: &str) -> Result<(), String> {
    let path = at_root(root, abs);
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|err| format!("无法创建目录 {abs}：{err}"))?;
    }
    match fs::symlink_metadata(&path) {
        Ok(meta) if meta.is_dir() => return Err(format!("{abs} 已是目录，无法替换为链接")),
        Ok(_) => fs::remove_file(&path).map_err(|err| format!("无法替换 {abs}：{err}"))?,
        Err(_) => {}
    }
    std::os::unix::fs::symlink(target, &path).map_err(|err| format!("无法创建链接 {abs}：{err}"))
}

fn validate_os_release_existing(path: &Path) -> Result<(), String> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            let target = fs::read_link(path)
                .map_err(|err| format!("无法读取 /etc/os-release 链接：{err}"))?;
            if target == Path::new("../usr/lib/os-release")
                || target == Path::new("/usr/lib/os-release")
            {
                Ok(())
            } else {
                Err("/etc/os-release 存在非默认本地链接，停止替换".into())
            }
        }
        Ok(meta) if meta.is_file() => Err("/etc/os-release 存在本地文件，停止覆盖".into()),
        Ok(_) => Err("/etc/os-release 已存在且不是普通文件或符号链接，停止替换".into()),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(err) => Err(format!("无法检查 /etc/os-release：{err}")),
    }
}

fn link_mote_os_release(mount_root: &Path) -> Result<(), String> {
    let source = at_root(mount_root, "/usr/share/mote/os-release");
    let meta =
        fs::metadata(&source).map_err(|_| "目标系统缺少 /usr/share/mote/os-release".to_string())?;
    if !meta.is_file() {
        return Err("目标系统 /usr/share/mote/os-release 不是普通文件".into());
    }
    let content = fs::read_to_string(&source)
        .map_err(|err| format!("无法读取 /usr/share/mote/os-release：{err}"))?;
    if !content.lines().any(|line| line.trim() == "ID=mote") {
        return Err("目标系统 /usr/share/mote/os-release 缺少 ID=mote".into());
    }
    let lib = run_chroot_output(
        mount_root,
        &["pacman".into(), "-Qo".into(), "/usr/lib/os-release".into()],
    )?;
    if lib.status.code() != Some(0) {
        return Err("/usr/lib/os-release 不属于任何软件包，停止替换 os-release".into());
    }
    let etc = run_chroot_output(
        mount_root,
        &["pacman".into(), "-Qo".into(), "/etc/os-release".into()],
    )?;
    match etc.status.code() {
        Some(0) => return Err("/etc/os-release 已由软件包拥有，停止替换".into()),
        Some(1) => {}
        _ => return Err("无法核对 /etc/os-release 归属，停止替换".into()),
    }
    let path = at_root(mount_root, "/etc/os-release");
    validate_os_release_existing(&path)?;
    symlink_target(
        mount_root,
        "/etc/os-release",
        "../usr/share/mote/os-release",
    )
}

fn validate_mote_repo_conf(text: &str) -> Result<String, String> {
    let mut in_mote = false;
    let mut sig = false;
    let mut server = None;
    let mut out = String::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if trimmed == "[mote]" {
            if in_mote {
                return Err("Mote 仓库配置包含重复的 [mote] 段".into());
            }
            in_mote = true;
            out.push_str("[mote]\n");
            continue;
        }
        if !in_mote {
            return Err("Mote 仓库配置只能包含 [mote] 段".into());
        }
        if let Some(value) = trimmed.strip_prefix("SigLevel = ") {
            if sig {
                return Err("Mote 仓库配置包含重复的 SigLevel".into());
            }
            if value != "Required DatabaseOptional" && value != "Optional TrustAll" {
                return Err(format!("不支持的 Mote 仓库 SigLevel：{value}"));
            }
            sig = true;
            out.push_str(&format!("SigLevel = {value}\n"));
            continue;
        }
        if let Some(value) = trimmed.strip_prefix("Server = ") {
            if server.is_some() {
                return Err("Mote 仓库配置包含重复的 Server".into());
            }
            if value.is_empty()
                || value.chars().any(char::is_whitespace)
                || !(value.starts_with("https://") || value.starts_with("http://"))
            {
                return Err("Mote 仓库 Server 必须是 http(s) URL，禁止 file://".into());
            }
            server = Some(value.to_string());
            out.push_str(&format!("Server = {value}\n"));
            continue;
        }
        return Err(format!("不支持的 Mote 仓库配置项：{trimmed}"));
    }
    if !in_mote || !sig || server.is_none() {
        return Err("Mote 仓库配置缺少 [mote]、SigLevel 或 Server".into());
    }
    Ok(out)
}

fn read_mote_repo_conf(mount_root: &Path) -> Result<Option<String>, String> {
    let path = at_root(mount_root, "/usr/share/mote/repo.conf");
    match fs::read_to_string(&path) {
        Ok(text) => Ok(Some(validate_mote_repo_conf(&text)?)),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(err) => Err(format!("无法读取 /usr/share/mote/repo.conf：{err}")),
    }
}

fn run_tool(program: &str, args: &[String]) -> Result<String, String> {
    let output = Command::new(program)
        .args(args)
        .env("PATH", SAFE_PATH)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("无法运行 {program}：{err}"))?;
    if output.status.success() {
        return Ok(String::from_utf8_lossy(&output.stdout).into_owned());
    }
    let stderr = String::from_utf8_lossy(&output.stderr);
    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut tail = format!("{stderr}{stdout}");
    if tail.len() > 1200 {
        let mut short: String = tail.chars().rev().take(1200).collect();
        short = short.chars().rev().collect();
        tail = short;
    }
    Err(format!(
        "{program} 失败（{}）：{}",
        output
            .status
            .code()
            .map(|c| format!("退出码 {c}"))
            .unwrap_or_else(|| "被信号终止".into()),
        tail.trim()
    ))
}

fn run_args(program: &str, args: &[String]) -> Result<String, String> {
    run_tool(program, args)
}

fn run_chroot(root: &Path, args: &[String]) -> Result<String, String> {
    let mut full = vec![root.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    run_tool("arch-chroot", &full)
}

fn run_chroot_output(root: &Path, args: &[String]) -> Result<std::process::Output, String> {
    let mut full = vec![root.to_string_lossy().into_owned()];
    full.extend(args.iter().cloned());
    Command::new("arch-chroot")
        .args(full)
        .env("PATH", SAFE_PATH)
        .env("LC_ALL", "C")
        .stdin(Stdio::null())
        .output()
        .map_err(|err| format!("无法运行 arch-chroot：{err}"))
}

fn enable_target_services(root: &Path, services: &[&str]) -> Result<String, String> {
    let mut args = vec![
        format!("--root={}", root.to_string_lossy()),
        "enable".to_string(),
    ];
    args.extend(services.iter().map(|service| (*service).to_string()));
    run_args("systemctl", &args)
}

fn parse_first_key_fingerprint(text: &str) -> Result<String, String> {
    for line in text.lines() {
        let fields: Vec<&str> = line.split(':').collect();
        if fields.first() == Some(&"fpr") {
            if let Some(fp) = fields.get(9) {
                if fp.len() >= 16 && fp.chars().all(|c| c.is_ascii_hexdigit()) {
                    return Ok((*fp).to_string());
                }
            }
        }
    }
    Err("Mote 仓库公钥缺少有效指纹".into())
}

fn choose_mirrorlist_text(
    target_has_servers: bool,
    live: Option<&str>,
    selection: Option<&net::MirrorSelection>,
) -> Result<Option<String>, String> {
    if let (Some(live), Some(selection)) = (live, selection) {
        if selection.reachable > 0 {
            return Ok(Some(selection.text.clone()));
        }
        if !target_has_servers {
            return Ok(Some(live.to_string()));
        }
        return Ok(None);
    }
    if target_has_servers {
        Ok(None)
    } else {
        Err("目标系统缺少 Arch 镜像列表".into())
    }
}

fn initialize_target_keyring(root: &Path, trust_mote_repo: bool) -> Result<(), String> {
    run_chroot(root, &["pacman-key".into(), "--init".into()])?;
    run_chroot(
        root,
        &["pacman-key".into(), "--populate".into(), "archlinux".into()],
    )?;
    if !trust_mote_repo {
        return Ok(());
    }
    run_chroot(
        root,
        &[
            "pacman-key".into(),
            "--add".into(),
            "/usr/share/mote/mote-keyring.asc".into(),
        ],
    )?;
    let output = run_chroot_output(
        root,
        &[
            "gpg".into(),
            "--batch".into(),
            "--homedir".into(),
            "/etc/pacman.d/gnupg".into(),
            "--with-colons".into(),
            "--import-options".into(),
            "show-only".into(),
            "--import".into(),
            "/usr/share/mote/mote-keyring.asc".into(),
        ],
    )?;
    if !output.status.success() {
        return Err(format!(
            "无法读取 Mote 仓库公钥指纹：{}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }
    let fingerprint = parse_first_key_fingerprint(&String::from_utf8_lossy(&output.stdout))?;
    run_chroot(
        root,
        &["pacman-key".into(), "--lsign-key".into(), fingerprint],
    )?;
    Ok(())
}

fn set_password(root: &Path, user: &str, secret: &Secret) -> Result<(), String> {
    let mut child = Command::new("arch-chroot")
        .arg(root)
        .arg("chpasswd")
        .env("PATH", SAFE_PATH)
        .env("LC_ALL", "C")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法设置用户密码".to_string())?;
    let mut stdin = child
        .stdin
        .take()
        .ok_or_else(|| "无法设置用户密码".to_string())?;
    let mut line = Vec::new();
    line.extend_from_slice(user.as_bytes());
    line.push(b':');
    line.extend_from_slice(secret.as_bytes());
    line.push(b'\n');
    let write_result = stdin.write_all(&line).and_then(|_| stdin.flush());
    line.fill(0);
    drop(stdin);
    let status = child.wait().map_err(|_| "无法设置用户密码".to_string())?;
    match (write_result, status.success()) {
        (Ok(()), true) => Ok(()),
        _ => Err("设置用户密码失败".into()),
    }
}

struct MountGuard {
    root: PathBuf,
    armed: bool,
}

impl MountGuard {
    fn new(root: &Path) -> Self {
        Self {
            root: root.to_path_buf(),
            armed: false,
        }
    }
    fn arm(&mut self) {
        self.armed = true;
    }
    fn disarm(&mut self) {
        self.armed = false;
    }
}

impl Drop for MountGuard {
    fn drop(&mut self) {
        if self.armed {
            let _ = Command::new("umount")
                .arg("-R")
                .arg(&self.root)
                .env("PATH", SAFE_PATH)
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status();
        }
    }
}

enum Payload {
    Online { packages: Vec<String> },
    Offline { manifest: OfflineManifest },
}

struct Prepared {
    disk: Disk,
    payload: Payload,
}

fn preflight(plan: &InstallPlan, root: &Path, mount_root: &Path) -> Result<Prepared, String> {
    let probe = probe::probe_with(
        root,
        std::env::consts::ARCH,
        root.join("sys/firmware/efi").is_dir(),
    );
    let disk = verify_against_probe(plan, &probe)?;
    let mountpoint = mount_root.to_string_lossy().into_owned();
    if let Some(info) = read_root_text(root, "/proc/self/mountinfo") {
        for line in info.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() > 4 && fields[4] == mountpoint {
                return Err(format!("挂载点 {mountpoint} 正被占用"));
            }
        }
    }
    check_tools()?;
    let payload = match plan.backend {
        plan::Backend::Offline => {
            let manifest = verify_offline_manifest_at(root, plan)?;
            source::verify_capacity(&manifest, disk.identity.size_bytes)?;
            verify_offline_selection(plan, &manifest)?;
            Payload::Offline { manifest }
        }
        plan::Backend::Online => {
            let ucode = detect_microcode(root)?;
            let vulkan = detect_vulkan(root);
            let packages = package_list(plan, ucode, vulkan)?;
            let mirror = net::check_mirrors();
            if !mirror.ok {
                return Err(mirror.message);
            }
            run_args("pacman", &["-Sy".into(), "--noconfirm".into()])
                .map_err(|err| format!("同步软件源失败：{err}"))?;
            let mut print_args = vec!["-Sp".into(), "--noconfirm".into()];
            print_args.extend(packages.iter().cloned());
            run_args("pacman", &print_args)
                .map_err(|err| format!("安装方案中的软件包无法解析：{err}"))?;
            Payload::Online { packages }
        }
    };
    Ok(Prepared { disk, payload })
}

fn progress(stage: &str, message: &str, fraction: f64) {
    emit(&ExecEvent::Progress {
        stage: stage.into(),
        message: message.into(),
        fraction,
        writable: true,
    });
}

struct WriteFailure {
    stage: &'static str,
    message: String,
    writable: bool,
}

fn wf(stage: &'static str, message: impl Into<String>) -> WriteFailure {
    WriteFailure {
        stage,
        message: message.into(),
        writable: true,
    }
}

fn wf_pre(stage: &'static str, message: impl Into<String>) -> WriteFailure {
    WriteFailure {
        stage,
        message: message.into(),
        writable: false,
    }
}

fn fresh_machine_id() -> Result<String, String> {
    let mut bytes = [0u8; 16];
    File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|err| format!("无法生成机器标识：{err}"))?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn reverify_before_write(
    plan: &InstallPlan,
    root: &Path,
    mount_root: &Path,
) -> Result<Disk, WriteFailure> {
    let probe = probe::probe_with(
        root,
        std::env::consts::ARCH,
        root.join("sys/firmware/efi").is_dir(),
    );
    let disk = verify_against_probe(plan, &probe).map_err(|e| wf_pre("reverify", e))?;
    let mountpoint = mount_root.to_string_lossy().into_owned();
    if let Some(info) = read_root_text(root, "/proc/self/mountinfo") {
        for line in info.lines() {
            let fields: Vec<&str> = line.split_whitespace().collect();
            if fields.len() > 4 && fields[4] == mountpoint {
                return Err(wf_pre("reverify", format!("挂载点 {mountpoint} 正被占用")));
            }
        }
    }
    if plan.backend == plan::Backend::Offline {
        let manifest = verify_offline_source_at(root, plan).map_err(|e| wf_pre("source", e))?;
        source::verify_capacity(&manifest, disk.identity.size_bytes)
            .map_err(|e| wf_pre("source", e))?;
        verify_offline_selection(plan, &manifest).map_err(|e| wf_pre("source", e))?;
    }
    Ok(disk)
}

fn available_memory_bytes() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    text.lines().find_map(|line| {
        let rest = line.strip_prefix("MemAvailable:")?;
        let kb = rest.split_whitespace().next()?.parse::<u64>().ok()?;
        kb.checked_mul(1024)
    })
}

fn generate_initramfs(mount_root: &Path, preset: &str) -> Result<(), WriteFailure> {
    let cores = std::thread::available_parallelism()
        .map(|value| value.get())
        .unwrap_or(1);
    let available_memory = available_memory_bytes().unwrap_or(0);
    if !boot::parallel_initramfs_allowed(cores, available_memory) {
        run_chroot(mount_root, &["mkinitcpio".into(), "-P".into()])
            .map_err(|e| wf("initramfs", e))?;
        return Ok(());
    }
    let default_preset =
        boot::preset_for_single(preset, "default").map_err(|e| wf("initramfs", e))?;
    let fallback_preset =
        boot::preset_for_single(preset, "fallback").map_err(|e| wf("initramfs", e))?;
    let default_path = "/etc/mkinitcpio.d/mote-installer-default.preset";
    let fallback_path = "/etc/mkinitcpio.d/mote-installer-fallback.preset";
    write_target(mount_root, default_path, &default_preset, 0o644)
        .map_err(|e| wf("initramfs", e))?;
    write_target(mount_root, fallback_path, &fallback_preset, 0o644)
        .map_err(|e| wf("initramfs", e))?;
    let script = "mkinitcpio -p mote-installer-default & p1=$!; \
mkinitcpio -p mote-installer-fallback & p2=$!; \
rc=0; wait $p1 || rc=1; wait $p2 || rc=1; \
rm -f /etc/mkinitcpio.d/mote-installer-default.preset /etc/mkinitcpio.d/mote-installer-fallback.preset; \
exit $rc";
    let result = run_chroot(
        mount_root,
        &["sh".into(), "-c".into(), script.to_string()],
    );
    let _ = fs::remove_file(at_root(mount_root, default_path));
    let _ = fs::remove_file(at_root(mount_root, fallback_path));
    result.map_err(|e| wf("initramfs", e))?;
    Ok(())
}

fn wait_partitions(root: &Path, disk_path: &str) -> Result<(String, String), String> {
    for attempt in 0..25 {
        let probe = probe::probe_with(root, "x86_64", true);
        if let Some(disk) = probe.disks.iter().find(|d| d.identity.path == disk_path) {
            let esp = disk.partitions.iter().find(|p| p.number == 1);
            let rootp = disk.partitions.iter().find(|p| p.number == 2);
            if let (Some(esp), Some(rootp)) = (esp, rootp) {
                return Ok((esp.path.clone(), rootp.path.clone()));
            }
        }
        if attempt < 24 {
            std::thread::sleep(Duration::from_millis(250));
        }
    }
    Err("分区创建后未发现目标分区设备".into())
}

fn install_payload(
    plan: &InstallPlan,
    prepared: &Prepared,
    secret: &Secret,
    root: &Path,
    mount_root: &Path,
) -> Result<(), WriteFailure> {
    progress(
        "verify",
        "正在写入前复核离线镜像摘要与目标设备（尚未修改磁盘）…",
        0.02,
    );
    let _rechecked = reverify_before_write(plan, root, mount_root)?;
    let disk = &plan.disk.path;
    progress("partition", "正在写入 GPT 分区表与 ESP/根分区…", 0.04);
    let args = sgdisk_args(plan);
    run_args("sgdisk", &args).map_err(|e| wf("partition", e))?;
    let _ = run_args("partprobe", std::slice::from_ref(disk));
    run_args("udevadm", &["settle".into()]).map_err(|e| wf("partition", e))?;
    let (esp, root_part) = wait_partitions(root, disk).map_err(|e| wf("partition", e))?;

    progress("format", "正在格式化 EFI 系统分区与 ext4 根分区…", 0.10);
    run_args(
        "mkfs.fat",
        &[
            "-F".into(),
            "32".into(),
            "-n".into(),
            "MOTE_ESP".into(),
            esp.clone(),
        ],
    )
    .map_err(|e| wf("format", e))?;
    run_args(
        "mkfs.ext4",
        &[
            "-F".into(),
            "-L".into(),
            "MOTE_ROOT".into(),
            root_part.clone(),
        ],
    )
    .map_err(|e| wf("format", e))?;

    progress("mount", "正在挂载目标系统…", 0.16);
    let mut guard = MountGuard::new(mount_root);
    fs::create_dir_all(mount_root).map_err(|e| wf("mount", format!("无法创建挂载点：{e}")))?;
    guard.arm();
    let mount_str = mount_root.to_string_lossy().into_owned();
    run_args(
        "mount",
        &[
            "-t".into(),
            "ext4".into(),
            "-o".into(),
            "noatime".into(),
            root_part.clone(),
            mount_str.clone(),
        ],
    )
    .map_err(|e| wf("mount", e))?;
    let boot_dir = mount_root.join("boot");
    let mount_esp = |boot_dir: &Path, esp: &str| -> Result<(), WriteFailure> {
        fs::create_dir_all(boot_dir).map_err(|e| wf("mount", format!("无法创建 /boot：{e}")))?;
        run_args(
            "mount",
            &[
                "-t".into(),
                "vfat".into(),
                "-o".into(),
                "noatime".into(),
                esp.to_string(),
                boot_dir.to_string_lossy().into_owned(),
            ],
        )
        .map_err(|e| wf("mount", e))?;
        Ok(())
    };
    match &prepared.payload {
        Payload::Online { packages } => {
            mount_esp(&boot_dir, &esp)?;
            progress(
                "pacstrap",
                "正在下载并安装 Arch 与 Mote 软件包，可能需要几分钟…",
                0.22,
            );
            let mut pac_args = vec!["-K".into(), mount_str.clone()];
            pac_args.extend(packages.iter().cloned());
            run_args("pacstrap", &pac_args).map_err(|e| wf("pacstrap", e))?;
        }
        Payload::Offline { manifest } => {
            progress("deploy", "正在从已验证的离线镜像部署系统文件…", 0.22);
            let image = at_root(root, source::LIVE_SOURCE_DIR).join(&manifest.image);
            let image_arg = image.to_string_lossy().into_owned();
            let extract_stage = mount_root.join(".mote-root-stage");
            if extract_stage.exists() {
                fs::remove_dir_all(&extract_stage)
                    .map_err(|e| wf("deploy", format!("无法清理旧展开暂存目录：{e}")))?;
            }
            let extract_arg = extract_stage.to_string_lossy().into_owned();
            run_args(
                "unsquashfs",
                &[
                    "-f".into(),
                    "-no-progress".into(),
                    "-quiet".into(),
                    "-d".into(),
                    extract_arg.clone(),
                    image_arg,
                ],
            )
            .map_err(|e| wf("deploy", e))?;
            let entries = fs::read_dir(&extract_stage)
                .map_err(|e| wf("deploy", format!("无法读取展开暂存目录：{e}")))?;
            for entry in entries {
                let entry =
                    entry.map_err(|e| wf("deploy", format!("无法读取展开暂存目录项：{e}")))?;
                let name = entry.file_name();
                if name == "lost+found" {
                    continue;
                }
                let dest = mount_root.join(&name);
                if fs::symlink_metadata(&dest).is_ok() {
                    return Err(wf(
                        "deploy",
                        format!("目标根已存在同名路径，拒绝覆盖：{}", name.to_string_lossy()),
                    ));
                }
                fs::rename(entry.path(), &dest).map_err(|e| {
                    wf(
                        "deploy",
                        format!("无法移动镜像文件到目标根 {}：{e}", name.to_string_lossy()),
                    )
                })?;
            }
            fs::remove_dir(&extract_stage)
                .map_err(|e| wf("deploy", format!("无法删除展开暂存目录：{e}")))?;
            let live_source = at_root(root, source::LIVE_SOURCE_DIR);
            for (name, dest_abs) in [
                ("build-receipt.json", "/usr/share/mote/build-receipt.json"),
                (
                    "build-receipt.json.sig",
                    "/usr/share/mote/build-receipt.json.sig",
                ),
            ] {
                let from = live_source.join(name);
                if !from.is_file() {
                    return Err(wf("deploy", format!("离线来源缺少 {name}")));
                }
                let to = at_root(mount_root, dest_abs);
                if let Some(parent) = to.parent() {
                    fs::create_dir_all(parent)
                        .map_err(|e| wf("deploy", format!("无法创建回执目录：{e}")))?;
                }
                fs::copy(&from, &to).map_err(|e| wf("deploy", format!("无法复制 {name}：{e}")))?;
                fs::set_permissions(&to, fs::Permissions::from_mode(0o644))
                    .map_err(|e| wf("deploy", format!("无法设置 {name} 权限：{e}")))?;
            }
            let staged_boot = mount_root.join(".mote-boot-stage");
            let image_boot = mount_root.join("boot");
            if !image_boot.is_dir() {
                return Err(wf("deploy", "离线镜像缺少 /boot 目录"));
            }
            fs::rename(&image_boot, &staged_boot)
                .map_err(|e| wf("deploy", format!("无法暂存镜像 /boot：{e}")))?;
            prune_staged_initramfs(&staged_boot).map_err(|e| wf("deploy", e))?;
            mount_esp(&boot_dir, &esp)?;
            let from = format!("{}/.", staged_boot.to_string_lossy());
            let to = boot_dir.to_string_lossy().into_owned();
            run_args("cp", &["-a".into(), from, to]).map_err(|e| wf("deploy", e))?;
            fs::remove_dir_all(&staged_boot)
                .map_err(|e| wf("deploy", format!("无法清理 /boot 暂存目录：{e}")))?;
            if !boot_dir.join("vmlinuz-linux").is_file() {
                return Err(wf("deploy", "离线镜像缺少 /boot/vmlinuz-linux"));
            }
        }
    }

    progress("fstab", "正在生成 /etc/fstab…", 0.56);
    let fstab =
        run_args("genfstab", &["-U".into(), mount_str.clone()]).map_err(|e| wf("fstab", e))?;
    let has_root = fstab
        .lines()
        .any(|l| l.split_whitespace().nth(1) == Some("/"));
    let has_boot = fstab
        .lines()
        .any(|l| l.split_whitespace().nth(1) == Some("/boot"));
    if !has_root || !has_boot {
        return Err(wf("fstab", "生成的 fstab 缺少根分区或 /boot 挂载项"));
    }
    write_target(mount_root, "/etc/fstab", &fstab, 0o644).map_err(|e| wf("fstab", e))?;

    progress("configure", "正在写入系统配置与图形登录配置…", 0.62);
    write_target(mount_root, "/etc/locale.gen", &boot::locale_gen(), 0o644)
        .map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/locale.conf",
        &boot::locale_conf(&plan.locale),
        0o644,
    )
    .map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/vconsole.conf",
        &boot::vconsole_conf(&plan.keymap),
        0o644,
    )
    .map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/hostname",
        &format!("{}\n", plan.hostname),
        0o644,
    )
    .map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/hosts",
        &boot::hosts(&plan.hostname),
        0o644,
    )
    .map_err(|e| wf("configure", e))?;
    let machine_id = fresh_machine_id().map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/machine-id",
        &format!("{machine_id}\n"),
        0o444,
    )
    .map_err(|e| wf("configure", e))?;
    let _ = fs::remove_file(at_root(mount_root, "/var/lib/systemd/random-seed"));
    if at_root(mount_root, "/var/lib/dbus").is_dir() {
        symlink_target(mount_root, "/var/lib/dbus/machine-id", "/etc/machine-id")
            .map_err(|e| wf("configure", e))?;
    }
    symlink_target(
        mount_root,
        "/etc/localtime",
        &format!("/usr/share/zoneinfo/{}", plan.timezone),
    )
    .map_err(|e| wf("configure", e))?;
    let repo_conf = read_mote_repo_conf(mount_root).map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/pacman.conf",
        &boot::pacman_conf(repo_conf.as_deref()),
        0o644,
    )
    .map_err(|e| wf("configure", e))?;
    if repo_conf.is_some() {
        let key_path = at_root(root, "/usr/share/mote/mote-keyring.asc");
        let key = fs::read_to_string(&key_path).map_err(|err| {
            wf(
                "configure",
                format!("缺少 Mote 仓库公钥 /usr/share/mote/mote-keyring.asc：{err}"),
            )
        })?;
        if !key.contains("BEGIN PGP PUBLIC KEY BLOCK") {
            return Err(wf("configure", "Mote 仓库公钥不是 ASCII-armored PGP 公钥"));
        }
        write_target(mount_root, "/usr/share/mote/mote-keyring.asc", &key, 0o644)
            .map_err(|e| wf("configure", e))?;
    }
    let live_mirror = read_root_text(root, "/etc/pacman.d/mirrorlist");
    let mirror_target = at_root(mount_root, "/etc/pacman.d/mirrorlist");
    let mirror_ok = fs::read_to_string(&mirror_target)
        .map(|t| t.lines().any(|l| l.trim_start().starts_with("Server")))
        .unwrap_or(false);
    let selection = live_mirror.as_deref().map(net::select_mirrorlist);
    let mirror_text = choose_mirrorlist_text(mirror_ok, live_mirror.as_deref(), selection.as_ref())
        .map_err(|e| wf("configure", e))?;
    if let Some(text) = mirror_text {
        write_target(mount_root, "/etc/pacman.d/mirrorlist", &text, 0o644)
            .map_err(|e| wf("configure", e))?;
    }
    if let Some(candidates) = live_mirror {
        let candidate_path = at_root(
            mount_root,
            "/usr/share/mote/config/mirror-candidates/arch.mirrorlist",
        );
        if !candidate_path.exists() {
            write_target(
                mount_root,
                "/usr/share/mote/config/mirror-candidates/arch.mirrorlist",
                &candidates,
                0o644,
            )
            .map_err(|e| wf("configure", e))?;
        }
    }
    link_mote_os_release(mount_root).map_err(|e| wf("configure", e))?;
    symlink_target(
        mount_root,
        "/etc/resolv.conf",
        "../run/systemd/resolve/stub-resolv.conf",
    )
    .map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/greetd/config.toml",
        &boot::greetd_config(),
        0o644,
    )
    .map_err(|e| wf("configure", e))?;
    write_target(
        mount_root,
        "/etc/sudoers.d/10-wheel",
        &boot::sudoers_wheel(),
        0o440,
    )
    .map_err(|e| wf("configure", e))?;
    initialize_target_keyring(mount_root, repo_conf.is_some()).map_err(|e| wf("configure", e))?;

    progress("account", "正在创建本地账户与管理员权限…", 0.68);
    run_chroot(
        mount_root,
        &[
            "useradd".into(),
            "-m".into(),
            "-G".into(),
            "wheel".into(),
            "-s".into(),
            "/bin/bash".into(),
            plan.user.clone(),
        ],
    )
    .map_err(|e| wf("account", e))?;
    run_chroot(mount_root, &["passwd".into(), "-l".into(), "root".into()])
        .map_err(|e| wf("account", e))?;
    run_chroot(
        mount_root,
        &[
            "visudo".into(),
            "-cf".into(),
            "/etc/sudoers.d/10-wheel".into(),
        ],
    )
    .map_err(|e| wf("account", e))?;
    set_password(mount_root, &plan.user, secret).map_err(|e| wf("account", e))?;

    progress("locale", "正在生成中文与英文区域设置…", 0.72);
    run_chroot(mount_root, &["locale-gen".into()]).map_err(|e| wf("locale", e))?;
    seed_user_dirs(mount_root, plan).map_err(|e| wf("locale", e))?;
    let _ = run_chroot(mount_root, &["systemd-sysusers".into()]);

    progress(
        "initramfs",
        "正在更新 mkinitcpio 并生成 initramfs（包含微码）…",
        0.79,
    );
    let mkconf = read_root_text(mount_root, "/etc/mkinitcpio.conf")
        .ok_or_else(|| wf("initramfs", "目标系统缺少 /etc/mkinitcpio.conf"))?;
    let updated = boot::mkinitcpio_with_microcode(&mkconf).map_err(|e| wf("initramfs", e))?;
    write_target(mount_root, "/etc/mkinitcpio.conf", &updated, 0o644)
        .map_err(|e| wf("initramfs", e))?;
    let preset_path = "/etc/mkinitcpio.d/linux.preset";
    let preset = read_root_text(mount_root, preset_path)
        .ok_or_else(|| wf("initramfs", "目标系统缺少 /etc/mkinitcpio.d/linux.preset"))?;
    let updated_preset =
        boot::mkinitcpio_fallback_preset(&preset).map_err(|e| wf("initramfs", e))?;
    if updated_preset != preset {
        write_target(mount_root, preset_path, &updated_preset, 0o644)
            .map_err(|e| wf("initramfs", e))?;
    }
    run_chroot(
        mount_root,
        &[
            "sh".into(),
            "-c".into(),
            "PLYMOUTH_PLUGIN_PATH=/usr/lib/plymouth/ plymouth-set-default-theme mote".into(),
        ],
    )
    .map_err(|e| wf("initramfs", e))?;
    generate_initramfs(mount_root, &updated_preset)?;
    for image in [
        "/boot/initramfs-linux.img",
        "/boot/initramfs-linux-fallback.img",
    ] {
        if !at_root(mount_root, image).is_file() {
            return Err(wf("initramfs", format!("mkinitcpio 未生成 {image}")));
        }
    }

    progress("bootloader", "正在安装 systemd-boot 并配置图形登录…", 0.87);
    let root_uuid = run_args(
        "blkid",
        &[
            "-s".into(),
            "UUID".into(),
            "-o".into(),
            "value".into(),
            root_part.clone(),
        ],
    )
    .map_err(|e| wf("bootloader", e))?
    .trim()
    .to_string();
    let boot_path = format!("{mount_str}/boot");
    run_args(
        "bootctl",
        &[format!("--esp-path={boot_path}"), "install".into()],
    )
    .map_err(|e| wf("bootloader", e))?;
    if !at_root(mount_root, "/boot/EFI/BOOT/BOOTX64.EFI").is_file() {
        return Err(wf("bootloader", "systemd-boot 未写入 ESP"));
    }
    write_target(
        mount_root,
        "/boot/loader/loader.conf",
        &boot::loader_conf(),
        0o644,
    )
    .map_err(|e| wf("bootloader", e))?;
    let entry = boot::entry_linux(&root_uuid, false).map_err(|e| wf("bootloader", e))?;
    write_target(
        mount_root,
        "/boot/loader/entries/mote-linux.conf",
        &entry,
        0o644,
    )
    .map_err(|e| wf("bootloader", e))?;
    let fallback = boot::entry_linux(&root_uuid, true).map_err(|e| wf("bootloader", e))?;
    write_target(
        mount_root,
        "/boot/loader/entries/mote-linux-fallback.conf",
        &fallback,
        0o644,
    )
    .map_err(|e| wf("bootloader", e))?;
    enable_target_services(mount_root, &boot::SYSTEM_SERVICES).map_err(|e| wf("bootloader", e))?;
    symlink_target(
        mount_root,
        "/etc/systemd/system/display-manager.service",
        "/usr/lib/systemd/system/greetd.service",
    )
    .map_err(|e| wf("bootloader", e))?;
    symlink_target(
        mount_root,
        "/etc/systemd/system/default.target",
        "/usr/lib/systemd/system/graphical.target",
    )
    .map_err(|e| wf("bootloader", e))?;

    progress("cleanup", "正在同步数据并卸载目标系统…", 0.96);
    sync_mounted_root(mount_root).map_err(|e| wf("cleanup", e))?;
    run_args("umount", &["-R".into(), mount_str.clone()]).map_err(|e| wf("cleanup", e))?;
    guard.disarm();
    Ok(())
}

pub fn run_install(plan_path: &Path) -> i32 {
    if unsafe { libc::geteuid() } != 0 {
        return fail("privilege", "需要以管理员权限运行安装执行器".into(), false);
    }
    let lock = match acquire_lock() {
        Ok(lock) => lock,
        Err(err) => return fail("lock", err, false),
    };
    let stdin = io::stdin();
    let mut reader = BufReader::new(stdin.lock());
    let mut secret = match read_secret_from(&mut reader) {
        Ok(secret) => secret,
        Err(err) => return fail("secret", err, false),
    };
    let plan = match read_plan_secure(plan_path) {
        Ok(plan) => plan,
        Err(err) => return fail("plan", err, false),
    };
    let root = Path::new("/");
    let mount_root = Path::new("/mnt");
    let prepared = match preflight(&plan, root, mount_root) {
        Ok(prepared) => prepared,
        Err(err) => return fail("preflight", err, false),
    };
    emit(&ExecEvent::Verified {
        disk: prepared.disk.identity.path.clone(),
        model: prepared.disk.identity.model.clone(),
        size_bytes: prepared.disk.identity.size_bytes,
    });
    let mut control = String::new();
    match reader.read_line(&mut control) {
        Ok(0) | Err(_) => {
            emit(&ExecEvent::Cancelled);
            return 0;
        }
        Ok(_) => {}
    }
    if control.trim() != "GO" {
        emit(&ExecEvent::Cancelled);
        return 0;
    }
    let result = install_payload(&plan, &prepared, &secret, root, mount_root);
    secret.clear();
    drop(lock);
    match result {
        Ok(()) => {
            emit(&ExecEvent::Done);
            0
        }
        Err(err) => fail(err.stage, err.message, err.writable),
    }
}

pub fn check_plan_cli(path: &Path) -> i32 {
    match check_plan_at(path, Path::new("/")) {
        Ok(disk) => {
            println!(
                "{}",
                json!({
                    "ok": true,
                    "disk": disk.identity.path,
                    "model": disk.identity.model,
                    "size_bytes": disk.identity.size_bytes,
                })
            );
            0
        }
        Err(reason) => {
            println!("{}", json!({ "ok": false, "reason": reason }));
            1
        }
    }
}

pub fn run_cli(args: &[OsString]) -> i32 {
    match args.get(1).and_then(|a| a.to_str()) {
        Some("--plan") => {
            let Some(path) = args.get(2) else {
                eprintln!("mote-installer-exec: --plan 需要方案文件路径");
                return 2;
            };
            run_install(Path::new(path))
        }
        Some("--check-plan") => {
            let Some(path) = args.get(2) else {
                eprintln!("mote-installer-exec: --check-plan 需要方案文件路径");
                return 2;
            };
            if args.len() > 3 {
                eprintln!("mote-installer-exec: 多余参数");
                return 2;
            }
            check_plan_cli(Path::new(path))
        }
        Some("--help" | "-h") => {
            println!(
                "Usage: mote-installer-exec --plan PLAN\n       mote-installer-exec --check-plan PLAN"
            );
            0
        }
        _ => {
            eprintln!("mote-installer-exec: 未知参数（仅支持 --plan、--check-plan、--help）");
            2
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{BOOT_MODE, BOOTLOADER, ESP_MIB, ROOT_FS, ZONES};
    use crate::probe::preview_probe;

    fn update_plan() -> InstallPlan {
        InstallPlan {
            version: plan::PLAN_VERSION,
            backend: plan::Backend::Online,
            session_id: "0123456789abcdef".into(),
            source: None,
            disk: preview_probe().disks[0].identity.clone(),
            timezone: ZONES[0].0.into(),
            locale: plan::LOCALES[0].0.into(),
            keymap: "us".into(),
            hostname: "mote".into(),
            user: "mote".into(),
            software: vec!["foot".into(), "thunar".into()],
            esp_mib: ESP_MIB,
            root_fs: ROOT_FS.into(),
            bootloader: BOOTLOADER.into(),
            boot_mode: BOOT_MODE.into(),
        }
    }

    #[test]
    fn verifies_matching_disk_and_rejects_changes() {
        let plan = update_plan();
        let probe = preview_probe();
        assert!(verify_against_probe(&plan, &probe).is_ok());

        let mut changed = probe.clone();
        changed.disks[0].identity.size_bytes -= 1024;
        let err = verify_against_probe(&plan, &changed).unwrap_err();
        assert!(err.contains("容量"));

        let mut replaced = probe.clone();
        replaced.disks[0].identity.serial = Some("OTHER".into());
        let err = verify_against_probe(&plan, &replaced).unwrap_err();
        assert!(err.contains("标识"));

        let mut removed = probe.clone();
        removed.disks.remove(0);
        let err = verify_against_probe(&plan, &removed).unwrap_err();
        assert!(err.contains("不存在"));

        let mut mounted = probe.clone();
        mounted.disks[0].mountpoints = vec!["/mnt".into()];
        mounted.disks[0].eligible = false;
        mounted.disks[0].reasons = vec!["已挂载".into()];
        let err = verify_against_probe(&plan, &mounted).unwrap_err();
        assert!(err.contains("已挂载"));
    }

    #[test]
    fn rejects_non_uefi_or_wrong_arch() {
        let plan = update_plan();
        let mut probe = preview_probe();
        probe.uefi = false;
        assert!(verify_against_probe(&plan, &probe).is_err());
        let mut probe = preview_probe();
        probe.arch = "aarch64".into();
        assert!(verify_against_probe(&plan, &probe).is_err());
    }

    #[test]
    fn sgdisk_args_are_gpt_with_esp_and_root() {
        let args = sgdisk_args(&update_plan());
        assert_eq!(
            args,
            vec![
                "--clear",
                "--new=1:0:+512M",
                "--typecode=1:ef00",
                "--change-name=1:MOTE_ESP",
                "--new=2:0:0",
                "--typecode=2:8300",
                "--change-name=2:MOTE_ROOT",
                "/dev/vda",
            ]
        );
    }

    #[test]
    fn package_list_includes_arch_and_mote_and_selected_apps() {
        let mut plan = update_plan();
        plan.software = vec!["kitty".into(), "thunar".into()];
        let pkgs = package_list(&plan, "intel-ucode", "vulkan-intel").unwrap();
        for required in [
            "base",
            "linux",
            "linux-firmware",
            "intel-ucode",
            "mkinitcpio",
            "e2fsprogs",
            "dosfstools",
            "sudo",
            "mote-desktop",
            "mote-branding",
            "mote-plymouth",
            "extra/thunar",
            "extra/kitty",
            "vulkan-intel",
        ] {
            assert!(pkgs.iter().any(|p| p == required), "missing {required}");
        }
        let mut seen = std::collections::BTreeSet::new();
        assert!(pkgs.iter().all(|p| seen.insert(p.clone())), "duplicates");
        assert!(!pkgs.iter().any(|p| p == "mote-installer"));
        let mut bad = plan.clone();
        bad.software = vec!["vykar".into()];
        assert!(package_list(&bad, "intel-ucode", "vulkan-intel").is_err());
    }

    #[test]
    fn offline_selection_requires_packages_in_manifest() {
        use crate::source::{FORMAT_VERSION, ManifestPackage, OfflineManifest};
        let manifest = OfflineManifest {
            format_version: FORMAT_VERSION,
            version: "2026.12.18-preview.1".into(),
            arch: "x86_64".into(),
            image: "root.squashfs".into(),
            image_sha256: "a".repeat(64),
            image_size: 1,
            expanded_size: 1,
            file_count: 1,
            kernel: "7.3.9-arch1-1".into(),
            packages: vec![
                ManifestPackage {
                    name: "foot".into(),
                    version: "1.0-1".into(),
                },
                ManifestPackage {
                    name: "thunar".into(),
                    version: "1.0-1".into(),
                },
            ],
            local_packages: Vec::new(),
        };
        let mut plan = update_plan();
        plan.backend = plan::Backend::Offline;
        plan.software = vec!["foot".into(), "thunar".into()];
        assert!(verify_offline_selection(&plan, &manifest).is_ok());
        plan.software = vec!["kitty".into()];
        let err = verify_offline_selection(&plan, &manifest).unwrap_err();
        assert!(err.contains("kitty"));
        plan.software = vec!["vykar".into()];
        assert!(verify_offline_selection(&plan, &manifest).is_err());
        let mut with_local = manifest.clone();
        with_local.local_packages.push(ManifestPackage {
            name: "kitty".into(),
            version: "1.0-1".into(),
        });
        plan.software = vec!["kitty".into()];
        assert!(verify_offline_selection(&plan, &with_local).is_ok());
    }

    #[test]
    fn fresh_machine_id_is_32_hex_chars() {
        let id = fresh_machine_id().unwrap();
        assert_eq!(id.len(), 32);
        assert!(
            id.bytes()
                .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
        );
        assert_ne!(id, fresh_machine_id().unwrap());
    }

    #[test]
    fn detects_cpu_vendor_and_vulkan_from_sysfs() {
        let root = std::env::temp_dir().join(format!("mote-exec-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("proc")).unwrap();
        fs::write(root.join("proc/cpuinfo"), "vendor_id\t: AuthenticAMD\n").unwrap();
        assert_eq!(detect_microcode(&root).unwrap(), "amd-ucode");
        assert_eq!(detect_vulkan(&root), "vulkan-swrast");
        fs::create_dir_all(root.join("sys/bus/pci/devices/0000:00:02.0")).unwrap();
        fs::write(
            root.join("sys/bus/pci/devices/0000:00:02.0/class"),
            "0x030000\n",
        )
        .unwrap();
        fs::write(
            root.join("sys/bus/pci/devices/0000:00:02.0/vendor"),
            "0x8086\n",
        )
        .unwrap();
        assert_eq!(detect_vulkan(&root), "vulkan-intel");
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn prunes_only_staged_initramfs_images() {
        let dir = std::env::temp_dir().join(format!(
            "mote-boot-stage-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir_all(dir.join("loader")).unwrap();
        fs::write(dir.join("initramfs-linux.img"), b"old").unwrap();
        fs::write(dir.join("initramfs-linux-fallback.img"), b"old").unwrap();
        fs::write(dir.join("vmlinuz-linux"), b"kernel").unwrap();
        fs::write(dir.join("loader/loader.conf"), b"cfg").unwrap();
        prune_staged_initramfs(&dir).unwrap();
        assert!(!dir.join("initramfs-linux.img").exists());
        assert!(!dir.join("initramfs-linux-fallback.img").exists());
        assert!(dir.join("vmlinuz-linux").is_file());
        assert!(dir.join("loader/loader.conf").is_file());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn secure_plan_file_roundtrip_and_mode_check() {
        let dir = std::env::temp_dir().join(format!("mote-plan-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("plan.json");
        let plan = update_plan();
        save_plan(&path, &plan).unwrap();
        assert_eq!(read_plan_secure(&path).unwrap(), plan);
        fs::set_permissions(&path, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(read_plan_secure(&path).is_err());
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn password_line_is_parsed_and_cleared() {
        let mut input = BufReader::new(&b"secret pass\nGO\n"[..]);
        let secret = read_secret_from(&mut input).unwrap();
        assert_eq!(secret.as_bytes(), b"secret pass");
        let mut line = String::new();
        input.read_line(&mut line).unwrap();
        assert_eq!(line.trim(), "GO");
        assert!(read_secret_from(&mut BufReader::new(&b"\n"[..])).is_err());
    }

    #[test]
    fn os_release_link_only_replaces_absent_or_default_link() {
        let root = std::env::temp_dir().join(format!("mote-os-release-{}", std::process::id()));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(root.join("etc")).unwrap();
        let etc = root.join("etc/os-release");
        assert!(validate_os_release_existing(&etc).is_ok());
        std::os::unix::fs::symlink("../usr/lib/os-release", &etc).unwrap();
        assert!(validate_os_release_existing(&etc).is_ok());
        fs::remove_file(&etc).unwrap();
        std::os::unix::fs::symlink("/usr/lib/os-release", &etc).unwrap();
        assert!(validate_os_release_existing(&etc).is_ok());
        fs::remove_file(&etc).unwrap();
        fs::write(&etc, "custom\n").unwrap();
        assert!(validate_os_release_existing(&etc).is_err());
        fs::remove_file(&etc).unwrap();
        std::os::unix::fs::symlink("../custom/os-release", &etc).unwrap();
        assert!(validate_os_release_existing(&etc).is_err());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn mirrorlist_choice_ranks_when_reachable_even_with_existing_target_mirrorlist() {
        let live = "Server = https://old.example/$repo/os/$arch\n";
        let online =
            net::select_mirrorlist_with(live, |_| Ok(std::time::Duration::from_millis(10)));
        let chosen = choose_mirrorlist_text(true, Some(live), Some(&online))
            .unwrap()
            .unwrap();
        assert!(chosen.contains("Mote selected Arch mirrors"));
        assert!(chosen.contains("https://old.example/$repo/os/$arch"));

        let offline = net::select_mirrorlist_with(live, |_| {
            Err(net::MirrorError {
                network: true,
                message: "offline".into(),
            })
        });
        assert_eq!(
            choose_mirrorlist_text(true, Some(live), Some(&offline)).unwrap(),
            None
        );
        assert_eq!(
            choose_mirrorlist_text(false, Some(live), Some(&offline))
                .unwrap()
                .as_deref(),
            Some(live)
        );
        assert!(choose_mirrorlist_text(false, None, None).is_err());
    }

    #[test]
    fn parses_primary_fingerprint_from_gpg_colons() {
        let out = "tru::1:1:1:1:1::\npub:-:1:1:1:1:1:1::1:1:1:1:1:1:1:1:1:1:1\nfpr:::::::::7505481A5957053E141D3C5863500825038B9270:\n";
        assert_eq!(
            parse_first_key_fingerprint(out).unwrap(),
            "7505481A5957053E141D3C5863500825038B9270"
        );
        assert!(parse_first_key_fingerprint("pub:-:1").is_err());
        assert!(parse_first_key_fingerprint("fpr:::::::::not-a-fingerprint:\n").is_err());
    }

    #[test]
    fn mote_repo_conf_only_accepts_http_or_https_mote_section() {
        let ok = validate_mote_repo_conf(
            "[mote]\nSigLevel = Required DatabaseOptional\nServer = https://example.invalid/x86_64\n",
        )
        .unwrap();
        assert!(ok.contains("[mote]"));
        assert!(
            validate_mote_repo_conf(
                "[mote]\nSigLevel = Optional TrustAll\nServer = http://192.0.2.10:8000/x86_64\n"
            )
            .is_ok()
        );
        for bad in [
            "[mote]\nSigLevel = Required DatabaseOptional\nServer = file:///srv/repo\n",
            "[mote]\nSigLevel = Required DatabaseOptional\n",
            "[other]\nSigLevel = Required DatabaseOptional\nServer = https://example.invalid\n",
            "[mote]\nSigLevel = Never\nServer = https://example.invalid\n",
            "[mote]\nSigLevel = Required DatabaseOptional\nServer = https://example.invalid\nServer = https://two.invalid\n",
        ] {
            assert!(validate_mote_repo_conf(bad).is_err(), "{bad}");
        }
    }
}

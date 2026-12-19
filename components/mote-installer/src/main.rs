use cpui::{App, IconName as Icon, Options, Ui, Waker};
use mote_catalog::{App as CatalogApp, Catalog};
use mote_installer::exec;
use mote_installer::net::{self, MirrorCheck};
use mote_installer::plan::{self, ExecEvent, InstallPlan};
use mote_installer::probe::{self, Disk, DiskIdentity, ProbeResult};
use mote_installer::storage::{self, StorageBudget, StorageGeometry};
use mote_installer::source::{self, OfflineManifest, SourceBinding};
use std::collections::BTreeSet;
use std::fs;
use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::fs::DirBuilderExt;
use std::path::{Path, PathBuf};
use std::process::{ChildStdin, Command, Stdio};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

const WIDTH: u32 = 840;
const HEIGHT: u32 = 540;
const STEPS: [&str; 7] = [
    "地区与输入",
    "安装来源",
    "软件选择",
    "目标磁盘",
    "本地账户",
    "核对方案",
    "安装",
];
const STEP_ICONS: [Icon; 7] = [
    Icon::MapPin,
    Icon::Globe,
    Icon::Package,
    Icon::HardDrive,
    Icon::User,
    Icon::Checklist,
    Icon::Download,
];
const STEP_HINTS: [&str; 7] = [
    "选择界面语言、时区和键盘布局。",
    "默认从 Live 介质内的只读离线镜像部署；也可显式切换到在线高级模式检查 Arch 软件源。",
    "从 Mote Catalog 选择要预装的软件；安装后仍可用原生 pacman 管理。",
    "只读探测真实磁盘；仅空白整盘可选，写入前会再次核对。",
    "创建本地账户并设置登录密码。",
    "核对全部选项；开始安装前仍会要求确认写入。",
    "特权执行器会在管理员授权下完成部署并显示阶段进度。",
];
const INSTALL_STAGES: [(&str, &str, f64); 13] = [
    ("verify", "写入前复核来源镜像与目标设备", 0.02),
    ("partition", "写入 GPT 分区表与 ESP / 根分区", 0.04),
    ("format", "格式化 ESP 与 ext4 根分区", 0.10),
    ("mount", "挂载目标系统", 0.16),
    ("deploy", "展开已验证的离线系统镜像", 0.22),
    ("pacstrap", "下载并安装 Arch 与 Mote 软件包", 0.22),
    ("fstab", "生成 /etc/fstab", 0.56),
    ("configure", "写入系统配置与图形登录配置", 0.62),
    ("account", "创建本地账户与管理员权限", 0.68),
    ("locale", "生成区域设置", 0.72),
    ("initramfs", "更新 mkinitcpio 与 initramfs", 0.79),
    ("bootloader", "安装 systemd-boot 并启用图形登录", 0.87),
    ("cleanup", "同步并卸载目标系统", 0.96),
];

#[derive(Debug)]
enum MirrorState {
    Idle,
    Checking,
    Done(MirrorCheck),
}

#[derive(Debug)]
enum DiskState {
    Loading,
    Loaded(ProbeResult),
}

#[derive(Clone, Debug)]
enum OfflineState {
    Idle,
    Checking,
    Ready {
        binding: SourceBinding,
        manifest: OfflineManifest,
    },
    Failed(String),
}

fn preview_source() -> (SourceBinding, OfflineManifest) {
    let binding = SourceBinding {
        manifest_sha256: "0".repeat(64),
        format_version: source::FORMAT_VERSION,
        version: "2026.12.18-preview.1".into(),
        arch: "x86_64".into(),
        image: "root.squashfs".into(),
        image_sha256: "0".repeat(64),
        image_size: 1_800_000_000,
        expanded_size: 4 * 1024 * 1024 * 1024,
    };
    let manifest = OfflineManifest {
        format_version: source::FORMAT_VERSION,
        version: binding.version.clone(),
        arch: "x86_64".into(),
        image: binding.image.clone(),
        image_sha256: binding.image_sha256.clone(),
        image_size: binding.image_size,
        expanded_size: binding.expanded_size,
        file_count: 1000,
        kernel: "preview".into(),
        packages: ["foot", "thunar", "kitty", "restic", "mote-desktop"]
            .into_iter()
            .map(|name| source::ManifestPackage {
                name: name.into(),
                version: "preview".into(),
            })
            .collect(),
        local_packages: Vec::new(),
    };
    (binding, manifest)
}

#[derive(Clone, Debug)]
enum InstallState {
    Idle,
    Starting,
    Ready {
        disk: String,
        model: String,
        size_bytes: u64,
    },
    Writing {
        stage: String,
        message: String,
        fraction: f64,
    },
    Done,
    Cancelled,
    Failed {
        stage: String,
        message: String,
        writable: bool,
        recovery: String,
    },
}

enum WorkerMsg {
    Event(ExecEvent),
    Exited { code: Option<i32>, stderr: String },
}

struct Wizard {
    logo: cpui::Bitmap,
    preview: bool,
    step: usize,
    session_id: String,
    zone: &'static str,
    locale: &'static str,
    keymap: &'static str,
    catalog: Catalog,
    software: BTreeSet<String>,
    software_query: String,
    hostname: String,
    account: String,
    password: String,
    password2: String,
    backend: plan::Backend,
    offline: OfflineState,
    source_rx: Option<Receiver<Result<(SourceBinding, OfflineManifest), String>>>,
    mirror: MirrorState,
    mirror_rx: Option<Receiver<MirrorCheck>>,
    disks: DiskState,
    probe_rx: Option<Receiver<ProbeResult>>,
    selected: Option<DiskIdentity>,
    disk_message: String,
    confirmed: bool,
    install: InstallState,
    exec_rx: Option<Receiver<WorkerMsg>>,
    exec_stdin: Option<Arc<Mutex<Option<ChildStdin>>>>,
    plan_dir: Option<PathBuf>,
    start_error: String,
    reboot_message: String,
}

impl Wizard {
    fn new(preview: bool) -> Self {
        let catalog = Catalog::bundled().unwrap_or_else(|_| Catalog::empty());
        let software = catalog.recommended_ids().into_iter().collect();
        Self {
            logo: cpui::Bitmap::from_png(include_bytes!("../assets/mote.png")).unwrap(),
            preview,
            step: 0,
            session_id: plan::new_session_id(),
            zone: plan::ZONES[0].0,
            locale: plan::LOCALES[0].0,
            keymap: plan::KEYMAPS[0].0,
            catalog,
            software,
            software_query: String::new(),
            hostname: "mote".into(),
            account: "mote".into(),
            password: String::new(),
            password2: String::new(),
            backend: plan::Backend::Offline,
            offline: if preview {
                let (binding, manifest) = preview_source();
                OfflineState::Ready { binding, manifest }
            } else {
                OfflineState::Idle
            },
            source_rx: None,
            mirror: if preview {
                MirrorState::Done(net::preview_check())
            } else {
                MirrorState::Idle
            },
            mirror_rx: None,
            disks: if preview {
                DiskState::Loaded(probe::preview_probe())
            } else {
                DiskState::Loading
            },
            probe_rx: None,
            selected: None,
            disk_message: String::new(),
            confirmed: false,
            install: InstallState::Idle,
            exec_rx: None,
            exec_stdin: None,
            plan_dir: None,
            start_error: String::new(),
            reboot_message: String::new(),
        }
    }

    fn selected_valid(&self) -> bool {
        let Some(selected) = &self.selected else {
            return false;
        };
        match &self.disks {
            DiskState::Loaded(result) => {
                result.error.is_none()
                    && result.uefi
                    && result.arch == "x86_64"
                    && result
                        .disks
                        .iter()
                        .any(|d| d.eligible && &d.identity == selected)
            }
            _ => false,
        }
    }

    fn account_ready(&self) -> bool {
        plan::valid_user(&self.account)
            && plan::valid_hostname(&self.hostname)
            && (self.preview
                || (plan::valid_password(&self.password) && self.password == self.password2))
    }

    fn source_ready(&self) -> bool {
        match self.backend {
            plan::Backend::Offline => matches!(self.offline, OfflineState::Ready { .. }),
            plan::Backend::Online => {
                matches!(&self.mirror, MirrorState::Done(check) if check.ok)
            }
        }
    }

    fn missing_software(&self) -> Vec<String> {
        if self.backend != plan::Backend::Offline {
            return Vec::new();
        }
        let OfflineState::Ready { manifest, .. } = &self.offline else {
            return Vec::new();
        };
        let mut missing = Vec::new();
        for id in &self.software {
            if let Some(app) = self.catalog.find(id)
                && let Some(pkg) = app.packages.iter().find(|p| !manifest.contains_package(p))
            {
                missing.push(format!("{}（{}）", app.name, pkg));
            }
        }
        missing
    }

    fn ready(&self) -> bool {
        if self.step >= 1 && !self.source_ready() {
            return false;
        }
        if self.step >= 2 && !self.missing_software().is_empty() {
            return false;
        }
        match self.step {
            0 => true,
            1 => true,
            2 => true,
            3 => self.selected_valid(),
            4 => self.account_ready(),
            5 => {
                self.confirmed
                    && self.selected_valid()
                    && self.plan().and_then(|p| p.validate().ok()).is_some()
            }
            _ => false,
        }
    }

    fn blocker(&self) -> Option<String> {
        if self.step >= 1 && !self.source_ready() {
            return Some(match self.backend {
                plan::Backend::Offline => match &self.offline {
                    OfflineState::Idle | OfflineState::Checking => {
                        "正在校验离线镜像清单、签名与镜像摘要…".into()
                    }
                    OfflineState::Failed(err) => format!("离线镜像不可用：{err}"),
                    OfflineState::Ready { .. } => String::new(),
                },
                plan::Backend::Online => match &self.mirror {
                    MirrorState::Idle | MirrorState::Checking => "正在等待网络与镜像检查…".into(),
                    MirrorState::Done(_) => "请连接网络并重新检查 Arch 镜像".into(),
                },
            });
        }
        if self.step >= 2 && !self.missing_software().is_empty() {
            return Some(format!(
                "离线镜像未包含所选软件：{}；请取消该项或改用在线高级模式",
                self.missing_software().join("、")
            ));
        }
        match self.step {
            1 => None,
            3 => {
                if matches!(self.disks, DiskState::Loading) || self.probe_rx.is_some() {
                    Some("正在读取磁盘列表…".into())
                } else if self.selected.is_none() {
                    Some("请选择一个空白可安装磁盘".into())
                } else if !self.selected_valid() {
                    Some("当前目标磁盘不可用或状态已变化".into())
                } else {
                    None
                }
            }
            4 => {
                if !plan::valid_user(&self.account) {
                    Some("请填写合法用户名".into())
                } else if !plan::valid_hostname(&self.hostname) {
                    Some("请填写合法计算机名".into())
                } else if !self.preview && !plan::valid_password(&self.password) {
                    Some("请设置 1–256 位且不含控制字符的密码".into())
                } else if !self.preview && self.password != self.password2 {
                    Some("两次输入的密码不一致".into())
                } else {
                    None
                }
            }
            5 => {
                if matches!(self.disks, DiskState::Loading) || self.probe_rx.is_some() {
                    Some("正在重新核对目标磁盘与方案…".into())
                } else if !self.selected_valid() {
                    Some("目标磁盘已变化，请返回磁盘步骤重新选择".into())
                } else if !self.confirmed {
                    Some("请勾选确认已核对安装方案".into())
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    fn plan(&self) -> Option<InstallPlan> {
        let (backend, source) = match self.backend {
            plan::Backend::Offline => {
                let OfflineState::Ready { binding, .. } = &self.offline else {
                    return None;
                };
                (plan::Backend::Offline, Some(binding.clone()))
            }
            plan::Backend::Online => (plan::Backend::Online, None),
        };
        Some(InstallPlan {
            version: plan::PLAN_VERSION,
            backend,
            session_id: self.session_id.clone(),
            source,
            disk: self.selected.clone()?,
            timezone: self.zone.into(),
            locale: self.locale.into(),
            keymap: self.keymap.into(),
            hostname: self.hostname.clone(),
            user: self.account.clone(),
            software: self.software.iter().cloned().collect(),
            esp_mib: plan::ESP_MIB,
            root_fs: plan::ROOT_FS.into(),
            bootloader: plan::BOOTLOADER.into(),
            boot_mode: plan::BOOT_MODE.into(),
        })
    }

    fn start_offline_check(&mut self, ui: &mut Ui<'_>) {
        if self.preview {
            let (binding, manifest) = preview_source();
            self.offline = OfflineState::Ready { binding, manifest };
            return;
        }
        if self.source_rx.is_some() {
            return;
        }
        self.offline = OfflineState::Checking;
        let (tx, rx) = mpsc::channel();
        self.source_rx = Some(rx);
        let wake = ui.waker();
        thread::spawn(move || {
            let source_dir = Path::new(source::LIVE_SOURCE_DIR);
            let keyring = Path::new(source::LIVE_TRUSTED_KEYRING);
            let result = source::inspect_source_with(source_dir, |manifest, signature| {
                source::verify_signature_gpgv(keyring, manifest, signature)
            });
            let _ = tx.send(result);
            wake.wake();
        });
        ui.request_repaint();
    }

    fn use_online(&mut self, ui: &mut Ui<'_>) {
        self.backend = plan::Backend::Online;
        self.confirmed = false;
        if matches!(self.mirror, MirrorState::Idle) {
            self.start_mirror(ui);
        }
    }

    fn use_offline(&mut self, ui: &mut Ui<'_>) {
        self.backend = plan::Backend::Offline;
        self.confirmed = false;
        if matches!(self.offline, OfflineState::Idle) {
            self.start_offline_check(ui);
        }
    }

    fn start_mirror(&mut self, ui: &mut Ui<'_>) {
        if self.preview {
            self.mirror = MirrorState::Done(net::preview_check());
            return;
        }
        if self.mirror_rx.is_some() {
            return;
        }
        self.mirror = MirrorState::Checking;
        let (tx, rx) = mpsc::channel();
        self.mirror_rx = Some(rx);
        let wake = ui.waker();
        thread::spawn(move || {
            let _ = tx.send(net::check_mirrors());
            wake.wake();
        });
        ui.request_repaint();
    }

    fn start_probe(&mut self, ui: &mut Ui<'_>) {
        if self.preview {
            self.apply_probe(probe::preview_probe());
            return;
        }
        if self.probe_rx.is_some() {
            return;
        }
        self.disks = DiskState::Loading;
        let (tx, rx) = mpsc::channel();
        self.probe_rx = Some(rx);
        let wake = ui.waker();
        thread::spawn(move || {
            let _ = tx.send(probe::probe_real());
            wake.wake();
        });
        ui.request_repaint();
    }

    fn apply_probe(&mut self, result: ProbeResult) {
        let changed = self.selected.as_ref().is_some_and(|selected| {
            result.error.is_some()
                || !result
                    .disks
                    .iter()
                    .any(|d| d.eligible && &d.identity == selected)
        });
        if changed {
            self.selected = None;
            self.confirmed = false;
            self.disk_message = "目标磁盘状态已变化，已清除选择，请重新选择并核对磁盘。".into();
        } else {
            self.disk_message.clear();
        }
        self.disks = DiskState::Loaded(result);
    }

    fn enter_step(&mut self, step: usize, ui: &mut Ui<'_>) {
        self.step = step;
        self.start_error.clear();
        match step {
            1 => match self.backend {
                plan::Backend::Offline if matches!(self.offline, OfflineState::Idle) => {
                    self.start_offline_check(ui);
                }
                plan::Backend::Online if matches!(self.mirror, MirrorState::Idle) => {
                    self.start_mirror(ui);
                }
                _ => {}
            },
            3 => self.start_probe(ui),
            5 => {
                self.confirmed = false;
                self.disk_message.clear();
                self.start_probe(ui);
            }
            _ => {}
        }
    }

    fn poll(&mut self) {
        let mut mirror_msg: Option<Result<MirrorCheck, ()>> = None;
        if let Some(rx) = &self.mirror_rx {
            mirror_msg = match rx.try_recv() {
                Ok(report) => Some(Ok(report)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(())),
            };
        }
        match mirror_msg {
            Some(Ok(report)) => {
                self.mirror = MirrorState::Done(report);
                self.mirror_rx = None;
            }
            Some(Err(())) => {
                self.mirror = MirrorState::Done(MirrorCheck {
                    ok: false,
                    network: false,
                    checked: 0,
                    total: 0,
                    mirror: None,
                    message: "镜像检查中断，请重试".into(),
                });
                self.mirror_rx = None;
            }
            None => {}
        }
        let mut source_msg: Option<Result<(SourceBinding, OfflineManifest), String>> = None;
        if let Some(rx) = &self.source_rx {
            source_msg = match rx.try_recv() {
                Ok(result) => Some(result),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err("离线镜像校验线程意外停止".into())),
            };
        }
        if let Some(result) = source_msg {
            self.source_rx = None;
            self.offline = match result {
                Ok((binding, manifest)) => OfflineState::Ready { binding, manifest },
                Err(err) => OfflineState::Failed(err),
            };
        }
        let mut probe_msg: Option<Result<ProbeResult, ()>> = None;
        if let Some(rx) = &self.probe_rx {
            probe_msg = match rx.try_recv() {
                Ok(result) => Some(Ok(result)),
                Err(TryRecvError::Empty) => None,
                Err(TryRecvError::Disconnected) => Some(Err(())),
            };
        }
        match probe_msg {
            Some(Ok(result)) => {
                self.probe_rx = None;
                self.apply_probe(result);
            }
            Some(Err(())) => {
                self.probe_rx = None;
                self.apply_probe(ProbeResult {
                    disks: Vec::new(),
                    arch: std::env::consts::ARCH.into(),
                    uefi: false,
                    live_medium: None,
                    error: Some("磁盘探测线程意外停止".into()),
                });
            }
            None => {}
        }
        let mut messages = Vec::new();
        let mut disconnected = false;
        if let Some(rx) = &self.exec_rx {
            loop {
                match rx.try_recv() {
                    Ok(msg) => messages.push(msg),
                    Err(TryRecvError::Empty) => break,
                    Err(TryRecvError::Disconnected) => {
                        disconnected = true;
                        break;
                    }
                }
            }
        }
        if disconnected {
            self.exec_rx = None;
        }
        for msg in messages {
            self.handle_worker(msg);
        }
    }

    fn handle_worker(&mut self, msg: WorkerMsg) {
        match msg {
            WorkerMsg::Event(event) => self.apply_exec_event(event),
            WorkerMsg::Exited { code, stderr } => {
                if matches!(
                    self.install,
                    InstallState::Done
                        | InstallState::Cancelled
                        | InstallState::Failed { .. }
                        | InstallState::Idle
                ) {
                    return;
                }
                let writable = matches!(self.install, InstallState::Writing { .. });
                if code == Some(0) && !writable {
                    self.install = InstallState::Cancelled;
                    return;
                }
                let detail = if matches!(code, Some(126 | 127)) {
                    "授权失败：无法以管理员权限启动安装执行器".to_string()
                } else if stderr.trim().is_empty() {
                    format!(
                        "安装执行器意外退出（{}）",
                        code.map(|c| format!("退出码 {c}"))
                            .unwrap_or_else(|| "被信号终止".into())
                    )
                } else {
                    let mut tail: String = stderr.trim().chars().rev().take(300).collect();
                    tail = tail.chars().rev().collect();
                    format!(
                        "安装执行器意外退出（{}）：{}",
                        code.map(|c| format!("退出码 {c}"))
                            .unwrap_or_else(|| "被信号终止".into()),
                        tail
                    )
                };
                self.install = InstallState::Failed {
                    stage: "executor".into(),
                    message: detail,
                    writable,
                    recovery: if writable {
                        "分区或写入已开始：磁盘可能已被部分修改，不会自动重试分区。可重启后重试，或使用引导菜单的救援入口修复。".into()
                    } else {
                        String::new()
                    },
                };
                self.cleanup_plan_dir();
            }
        }
    }

    fn apply_exec_event(&mut self, event: ExecEvent) {
        match event {
            ExecEvent::Verified {
                disk,
                model,
                size_bytes,
            } => {
                self.install = InstallState::Ready {
                    disk,
                    model,
                    size_bytes,
                };
            }
            ExecEvent::Progress {
                stage,
                message,
                fraction,
                ..
            } => {
                self.install = InstallState::Writing {
                    stage,
                    message,
                    fraction,
                };
            }
            ExecEvent::Done => {
                self.install = InstallState::Done;
                self.cleanup_plan_dir();
                self.password.clear();
                self.password2.clear();
            }
            ExecEvent::Cancelled => {
                self.install = InstallState::Cancelled;
                self.cleanup_plan_dir();
            }
            ExecEvent::Failed {
                stage,
                message,
                writable,
                recovery,
            } => {
                if !writable {
                    self.confirmed = false;
                }
                self.install = InstallState::Failed {
                    stage,
                    message,
                    writable,
                    recovery,
                };
                self.cleanup_plan_dir();
            }
        }
    }

    fn cleanup_plan_dir(&mut self) {
        if let Some(dir) = self.plan_dir.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }

    fn exec_send(&mut self, command: &str) {
        if let Some(arc) = self.exec_stdin.take()
            && let Ok(mut guard) = arc.lock()
            && let Some(mut pipe) = guard.take()
        {
            let _ = pipe.write_all(command.as_bytes());
            let _ = pipe.write_all(b"\n");
            let _ = pipe.flush();
        }
    }

    fn cancel_install(&mut self, ui: &mut Ui<'_>) {
        self.exec_send("CANCEL");
        self.exec_rx = None;
        self.cleanup_plan_dir();
        self.install = InstallState::Idle;
        self.confirmed = false;
        self.start_error.clear();
        self.enter_step(5, ui);
    }

    fn start_install(&mut self, ui: &mut Ui<'_>) {
        self.start_error.clear();
        self.reboot_message.clear();
        self.session_id = plan::new_session_id();
        if self.preview {
            self.password.clear();
            self.password2.clear();
            self.install = InstallState::Done;
            self.step = 6;
            return;
        }
        let Some(plan) = self.plan() else {
            self.start_error = "尚未完成安装方案，请返回核对。".into();
            return;
        };
        if let Err(err) = plan.validate() {
            self.start_error = err;
            return;
        }
        let dir = match make_secure_temp_dir() {
            Ok(dir) => dir,
            Err(err) => {
                self.start_error = err;
                return;
            }
        };
        let plan_path = dir.join("plan.json");
        if let Err(err) = exec::save_plan(&plan_path, &plan) {
            let _ = fs::remove_dir_all(&dir);
            self.start_error = err;
            return;
        }
        let password = std::mem::take(&mut self.password);
        self.password2.clear();
        let wake = ui.waker();
        match spawn_install(&plan_path, password, wake) {
            Ok((stdin, rx)) => {
                self.plan_dir = Some(dir);
                self.exec_stdin = Some(stdin);
                self.exec_rx = Some(rx);
                self.install = InstallState::Starting;
                self.step = 6;
            }
            Err(err) => {
                let _ = fs::remove_dir_all(&dir);
                self.start_error = err;
            }
        }
    }

    fn body(&mut self, ui: &mut Ui<'_>) {
        match self.step {
            0 => self.body_location(ui),
            1 => self.body_network(ui),
            2 => self.body_software(ui),
            3 => self.body_disk(ui),
            4 => self.body_account(ui),
            5 => self.body_review(ui),
            _ => self.body_install(ui),
        }
    }

    fn body_location(&mut self, ui: &mut Ui<'_>) {
        ui.text("欢迎使用 Mote Linux").font_medium();
        ui.text("选择语言、时区和键盘布局；之后仍可在桌面设置中修改。")
            .muted();
        ui.text("语言");
        ui.select(&mut self.locale, &plan::LOCALES)
            .w(235)
            .aria_label("语言");
        ui.text("时区");
        ui.select(&mut self.zone, &plan::ZONES)
            .w(235)
            .aria_label("时区");
        ui.text("键盘");
        ui.select(&mut self.keymap, &plan::KEYMAPS)
            .w(235)
            .aria_label("键盘");
        if !self.preview {
            ui.text("关闭安装程序窗口可先试用桌面；之后可从启动器重新打开安装程序。")
                .muted();
        }
        ui.column().w_fill().p(12).bordered().gap(6).children(|ui| {
            ui.text("安装前说明").font_medium();
            for line in [
                "目标为 UEFI x86_64 系统：GPT 分区、512 MiB ESP、ext4 根分区与 systemd-boot。",
                "默认从 Live 离线镜像部署；也可显式切换在线高级模式；安装后仍可用原生 pacman 自由管理。",
                "默认不选盘，只允许空白整盘；写入开始前可取消，写入后不会自动重试分区。",
            ] {
                ui.text(line).muted().text_sm();
            }
        });
    }

    fn body_network(&mut self, ui: &mut Ui<'_>) {
        match self.backend {
            plan::Backend::Offline => self.body_source_offline(ui),
            plan::Backend::Online => self.body_source_online(ui),
        }
    }

    fn body_source_offline(&mut self, ui: &mut Ui<'_>) {
        ui.text("本地离线镜像（默认）").font_medium();
        ui.text("从 Live 介质内的只读系统镜像离线部署，不需要网络；写入前会再次校验清单、签名、镜像摘要与磁盘。")
            .muted();
        let checking = matches!(self.offline, OfflineState::Checking);
        match self.offline.clone() {
            OfflineState::Idle | OfflineState::Checking => {
                ui.row().items_center().gap(8).children(|ui| {
                    ui.spinner();
                    ui.text("正在校验离线镜像清单、签名与镜像摘要…");
                });
            }
            OfflineState::Failed(err) => {
                ui.alert(&err).danger().title("离线镜像不可用");
                ui.text("请更换或重新校验安装介质，或显式改用在线高级模式。")
                    .muted();
            }
            OfflineState::Ready { binding, .. } => {
                ui.alert("离线镜像清单、签名、版本、架构与镜像摘要已通过校验。")
                    .success()
                    .title("离线镜像可用");
                let mut rows: Vec<(&str, String)> = Vec::new();
                rows.push(("版本", binding.version.clone()));
                rows.push(("架构", binding.arch.clone()));
                rows.push(("镜像文件", binding.image.clone()));
                rows.push((
                    "压缩 / 展开",
                    format!(
                        "{} / {}",
                        probe::human_bytes(binding.image_size),
                        probe::human_bytes(binding.expanded_size)
                    ),
                ));
                rows.push(("清单摘要", format!("{}…", &binding.manifest_sha256[..12])));
                for (key, value) in rows {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.text(key).muted();
                        ui.spacer();
                        ui.text(value).font_medium();
                    });
                }
            }
        }
        ui.row().gap(10).children(|ui| {
            if ui
                .button("重新校验")
                .outline()
                .disabled(checking || self.preview)
                .clicked()
            {
                self.source_rx = None;
                self.start_offline_check(ui);
            }
            if ui
                .button("改用在线高级模式")
                .outline()
                .disabled(checking)
                .clicked()
            {
                self.use_online(ui);
            }
        });
        if self.preview {
            ui.text("预览模式：使用示例离线来源，不读取真实镜像也不访问网络。")
                .muted();
        }
    }

    fn body_source_online(&mut self, ui: &mut Ui<'_>) {
        ui.text("在线模式（高级）：连接 Arch 官方软件源下载基础软件包。")
            .font_medium();
        ui.text("只检查镜像是否可访问，不会更改网络设置；离线镜像（默认）不依赖网络。")
            .muted();
        let checking = matches!(self.mirror, MirrorState::Checking);
        let report = match &self.mirror {
            MirrorState::Done(report) => Some(report.clone()),
            _ => None,
        };
        if checking {
            ui.row().items_center().gap(8).children(|ui| {
                ui.spinner();
                ui.text("正在连接网络并检查 Arch 镜像…");
            });
        }
        if let Some(report) = report {
            if report.ok {
                ui.alert(&report.message)
                    .success()
                    .title("网络与软件源正常");
                ui.text(format!(
                    "已检查 {} / {} 个镜像。安装开始前会再次确认软件源。",
                    report.checked, report.total
                ))
                .muted();
            } else {
                ui.alert(&report.message).danger().title("无法安装");
                ui.text("请接入网络后重试；首期支持有线网络自动获取地址。")
                    .muted();
            }
        }
        ui.row().gap(10).children(|ui| {
            if ui
                .button("重新检查")
                .outline()
                .disabled(checking || self.preview)
                .clicked()
            {
                self.mirror_rx = None;
                self.start_mirror(ui);
            }
            if ui
                .button("改用离线镜像（默认）")
                .outline()
                .disabled(checking)
                .clicked()
            {
                self.use_offline(ui);
            }
        });
        if self.preview {
            ui.text("预览模式：使用示例检查结果，不发起网络请求。")
                .muted();
        }
    }

    fn body_software(&mut self, ui: &mut Ui<'_>) {
        ui.text("从 Mote Catalog 选择要预装的软件；其余 Mote 桌面组件使用默认集合。")
            .muted();
        ui.text("安装后仍可用原生 Arch 软件源与 pacman 自由管理。")
            .muted()
            .text_sm();
        ui.text_input(&mut self.software_query)
            .aria_label("搜索软件")
            .placeholder("搜索名称、用途或分类")
            .clearable();
        ui.row().w_fill().items_center().children(|ui| {
            ui.text(format!("已选择 {} 项", self.software.len()))
                .text_sm()
                .muted();
            ui.spacer();
            if ui.button("恢复推荐").outline().small().clicked() {
                self.software = self.catalog.recommended_ids().into_iter().collect();
            }
        });
        let query = self.software_query.clone();
        let selected = self.software.clone();
        let mut apps: Vec<CatalogApp> = self.catalog.search(&query).cloned().collect();
        apps.sort_by_key(|app| (app.pending, !app.recommended));
        if apps.is_empty() {
            ui.text("没有匹配的软件。").muted();
        }
        let mut toggles: Vec<(String, bool)> = Vec::new();
        let manifest_packages = match (&self.backend, &self.offline) {
            (plan::Backend::Offline, OfflineState::Ready { manifest, .. }) => Some(manifest),
            _ => None,
        };
        for app in apps {
            let mut checked = selected.contains(&app.id);
            let missing: Vec<String> = manifest_packages
                .map(|manifest| {
                    app.packages
                        .iter()
                        .filter(|p| !manifest.contains_package(p))
                        .cloned()
                        .collect()
                })
                .unwrap_or_default();
            let offline_missing = !missing.is_empty();
            ui.card().w_fill().p(12).gap(4).children(|ui| {
                let disable_toggle = app.pending || (offline_missing && !checked);
                ui.row().w_fill().items_center().gap(8).children(|ui| {
                    if ui
                        .checkbox(&mut checked, &app.name)
                        .disabled(disable_toggle)
                        .changed()
                    {
                        toggles.push((app.id.clone(), checked));
                    }
                    ui.spacer();
                    if app.recommended {
                        tag(ui, "推荐", true);
                    }
                    tag(ui, &app.provides, false);
                    ui.text(&app.source).muted().text_sm();
                    if app.pending {
                        tag(ui, "待验证", false);
                    }
                    if offline_missing {
                        tag(ui, "需在线", false);
                    }
                });
                ui.text(&app.description).muted().text_sm();
                ui.text(format!("软件包：{}", app.packages.join("、")))
                    .muted()
                    .text_sm();
                if offline_missing {
                    ui.text(format!(
                        "当前离线镜像未内置 {}；需切换在线高级模式后再选择。",
                        missing.join("、")
                    ))
                    .muted()
                    .text_sm();
                }
            });
        }
        for (id, on) in toggles {
            if on {
                self.software.insert(id);
            } else {
                self.software.remove(&id);
            }
        }
        ui.text("待验证条目需先完成上游核实、打包、签名与审核，暂不可选。")
            .muted()
            .text_sm();
    }

    fn body_disk(&mut self, ui: &mut Ui<'_>) {
        ui.text("仅安装到空白整盘；默认不选盘。已有分区、文件系统、挂载或安装介质会被排除。")
            .muted();
        let loading = matches!(self.disks, DiskState::Loading);
        if ui
            .button("刷新磁盘")
            .outline()
            .small()
            .disabled(loading || self.probe_rx.is_some())
            .clicked()
        {
            self.disk_message.clear();
            self.start_probe(ui);
        }
        if !self.disk_message.is_empty() {
            ui.alert(&self.disk_message).danger();
        }
        match &self.disks {
            DiskState::Loading => {
                ui.row().items_center().gap(8).children(|ui| {
                    ui.spinner();
                    ui.text("正在只读读取磁盘、分区、挂载与文件系统签名…");
                });
            }
            DiskState::Loaded(result) => {
                if let Some(err) = &result.error {
                    ui.alert(err).danger().title("无法读取磁盘状态");
                    return;
                }
                if !result.uefi {
                    ui.alert("未以 UEFI 模式启动；首版仅支持 UEFI x86_64。")
                        .danger();
                }
                if result.arch != "x86_64" {
                    ui.alert(format!("当前架构为 {}，首版仅支持 x86_64。", result.arch))
                        .danger();
                }
                if let Some(live) = &result.live_medium {
                    ui.text(format!("已识别安装介质：{live}（已排除）")).muted();
                }
                if let Some(notice) = multi_disk_notice(result) {
                    ui.alert(&notice).warning().title("多磁盘保护");
                }
                let platform_ok = result.uefi && result.arch == "x86_64";
                let disks = result.disks.clone();
                if disks.is_empty() {
                    ui.text("未发现可用的本地磁盘。").muted();
                }
                let mut chosen: Option<DiskIdentity> = None;
                for disk in disks {
                    render_disk_row(ui, &disk, self.selected.as_ref(), platform_ok, &mut chosen);
                }
                if let Some(identity) = chosen
                    && self.selected.as_ref() != Some(&identity)
                {
                    self.selected = Some(identity);
                    self.confirmed = false;
                }
            }
        }
        if self.preview {
            ui.text("预览模式：以下为示例磁盘，不访问真实设备。")
                .muted();
        }
        let selected_disk = if let Some(selected) = self.selected.clone()
            && self.selected_valid()
        {
            match &self.disks {
                DiskState::Loaded(result) => result
                    .disks
                    .iter()
                    .find(|disk| disk.identity == selected)
                    .cloned(),
                _ => None,
            }
        } else {
            None
        };
        if let Some(disk) = selected_disk {
            ui.text("目标磁盘布局预览（GPT，写入将清空整盘）")
                .font_medium();
            let expanded = match &self.offline {
                OfflineState::Ready { manifest, .. } => manifest.expanded_size,
                _ => 1,
            };
            storage_preview(ui, &disk, expanded);
        }
    }

    fn body_account(&mut self, ui: &mut Ui<'_>) {
        ui.text("用户名");
        ui.text_input(&mut self.account).aria_label("用户名");
        ui.text("以小写字母开头，最多 32 位，可用数字和下划线，不能使用 root。")
            .muted();
        if !plan::valid_user(&self.account) {
            ui.text("用户名不合法，请更换用户名（不能使用 root）。");
        }
        ui.text("计算机名");
        ui.text_input(&mut self.hostname).aria_label("计算机名");
        ui.text("使用小写字母、数字和连字符。").muted();
        if !plan::valid_hostname(&self.hostname) {
            ui.text("计算机名不合法。");
        }
        ui.text("密码");
        if self.preview {
            ui.text_input(&mut self.password)
                .password()
                .aria_label("密码")
                .disabled(true);
            ui.text_input(&mut self.password2)
                .password()
                .aria_label("确认密码")
                .disabled(true);
            ui.text("预览不会创建账户，也不会收集密码。").muted();
        } else {
            ui.text_input(&mut self.password)
                .password()
                .aria_label("密码");
            ui.text("确认密码");
            ui.text_input(&mut self.password2)
                .password()
                .aria_label("确认密码");
            if !self.password.is_empty() && !plan::valid_password(&self.password) {
                ui.text("密码需要 1–256 位，且不能包含控制字符。");
            }
            if !self.password2.is_empty() && self.password != self.password2 {
                ui.text("两次输入的密码不一致。");
            }
            ui.text("密码只通过受保护的临时通道发送给特权执行器，不写入方案、参数、环境或日志。")
                .muted();
        }
    }

    fn body_review(&mut self, ui: &mut Ui<'_>) {
        if !self.start_error.is_empty() {
            ui.alert(&self.start_error).danger().title("无法开始安装");
        }
        if !self.disk_message.is_empty() {
            ui.alert(&self.disk_message).danger();
        }
        let selected = self.selected.clone();
        let mut rows: Vec<(&str, String, Option<usize>)> = Vec::new();
        let zone_label = plan::ZONES
            .iter()
            .find(|(id, _)| *id == self.zone)
            .map(|(_, name)| format!("{} ({})", name, self.zone))
            .unwrap_or_else(|| self.zone.into());
        let locale_label = plan::LOCALES
            .iter()
            .find(|(id, _)| *id == self.locale)
            .map(|(_, name)| format!("{} ({})", name, self.locale))
            .unwrap_or_else(|| self.locale.into());
        rows.push(("语言", locale_label, Some(0)));
        rows.push(("时区", zone_label, Some(0)));
        rows.push(("键盘", self.keymap.into(), Some(0)));
        let source_label = match self.backend {
            plan::Backend::Offline => match &self.offline {
                OfflineState::Ready { binding, .. } => format!("离线镜像 · {}", binding.version),
                _ => "离线镜像（未就绪）".into(),
            },
            plan::Backend::Online => "在线（高级）· Arch 官方源".into(),
        };
        rows.push(("安装来源", source_label, Some(1)));
        let software = if self.software.is_empty() {
            "仅桌面默认".to_string()
        } else {
            self.software
                .iter()
                .map(|id| {
                    self.catalog
                        .find(id)
                        .map(|a| a.name.clone())
                        .unwrap_or_else(|| id.clone())
                })
                .collect::<Vec<_>>()
                .join("、")
        };
        rows.push(("软件", software, Some(2)));
        rows.push((
            "目标",
            selected
                .as_ref()
                .map(|d| {
                    format!(
                        "{}  ·  {}  ·  {}",
                        d.model,
                        probe::human_bytes(d.size_bytes),
                        d.path
                    )
                })
                .unwrap_or_else(|| "尚未选择有效磁盘".into()),
            Some(3),
        ));
        rows.push((
            "引导与文件系统",
            "UEFI  /  systemd-boot  /  ext4  /  ESP 512 MiB".into(),
            None,
        ));
        rows.push(("用户", self.account.clone(), Some(4)));
        rows.push(("计算机名", self.hostname.clone(), Some(4)));
        let mut jump = None;
        for (key, value, target) in rows {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                ui.text(key).muted();
                ui.spacer();
                ui.text(value).font_medium();
                if let Some(step) = target
                    && ui
                        .button("修改")
                        .ghost()
                        .small()
                        .aria_label(format!("修改 {key}"))
                        .clicked()
                {
                    jump = Some(step);
                }
            });
        }
        if let Some(step) = jump {
            self.confirmed = false;
            self.enter_step(step, ui);
            return;
        }
        let selected_disk = if let Some(selected) = self.selected.clone()
            && self.selected_valid()
        {
            match &self.disks {
                DiskState::Loaded(result) => result
                    .disks
                    .iter()
                    .find(|disk| disk.identity == selected)
                    .cloned(),
                _ => None,
            }
        } else {
            None
        };
        if let Some(disk) = selected_disk {
            ui.text("磁盘布局预览（写入将清空整盘）").font_medium();
            let expanded = match &self.offline {
                OfflineState::Ready { manifest, .. } => manifest.expanded_size,
                _ => 1,
            };
            storage_preview(ui, &disk, expanded);
        }
        if matches!(self.disks, DiskState::Loading) || self.probe_rx.is_some() {
            ui.row().items_center().gap(8).children(|ui| {
                ui.spinner();
                ui.text("正在重新核对目标磁盘的设备标识、容量与挂载状态…");
            });
        } else {
            ui.text("开始安装前，特权执行器会再次核对磁盘标识、容量、挂载状态与安装来源；任何变化都会撤销确认。")
                .muted();
        }
        let can_confirm = self.selected_valid();
        ui.checkbox(&mut self.confirmed, "我已核对目标磁盘和安装方案")
            .disabled(!can_confirm);
        ui.text("确认后仍会先核对，再要求确认写入；写入开始后不能安全取消。")
            .muted();
    }

    fn body_install(&mut self, ui: &mut Ui<'_>) {
        let state = self.install.clone();
        match state {
            InstallState::Idle | InstallState::Starting => {
                ui.row().items_center().gap(8).children(|ui| {
                    ui.spinner();
                    ui.text("正在启动特权安装执行器并核对目标磁盘与安装来源…");
                });
                ui.text("尚未写入磁盘；可随时取消。").muted();
                if ui.button("取消安装").outline().clicked() {
                    self.cancel_install(ui);
                }
            }
            InstallState::Ready {
                disk,
                model,
                size_bytes,
            } => {
                ui.alert("目标磁盘、安装来源与安装方案已重新核对通过。")
                    .success()
                    .title("可以写入");
                ui.text(format!(
                    "将清空并安装到 {}  ·  {}  ·  {}",
                    model,
                    probe::human_bytes(size_bytes),
                    disk
                ))
                .font_medium();
                ui.text("点击开始写入后会创建 GPT 分区并格式化该磁盘。写入开始后不能安全取消，失败也不会自动重试分区。")
                    .muted();
                ui.row().gap(10).children(|ui| {
                    if ui.button("开始写入磁盘").primary().clicked() {
                        self.exec_send("GO");
                        self.install = InstallState::Writing {
                            stage: "starting".into(),
                            message: "正在开始写入磁盘…".into(),
                            fraction: 0.02,
                        };
                    }
                    if ui.button("取消").outline().clicked() {
                        self.cancel_install(ui);
                    }
                });
            }
            InstallState::Writing {
                stage,
                message,
                fraction,
            } => {
                ui.text(format!("步骤：{stage}")).text_sm().muted();
                ui.progress(fraction.clamp(0.0, 1.0));
                ui.text(message).font_medium();
                ui.alert(if stage == "verify" {
                    "正在写入前复核，尚未修改磁盘。"
                } else {
                    "写入已开始：磁盘正在被分区或写入，此时不能安全取消；失败不会自动重试分区。"
                })
                .warning();
                ui.column().w_fill().gap(4).children(|ui| {
                    let t = ui.theme();
                    for (id, label, at) in INSTALL_STAGES {
                        if id == "deploy" && self.backend != plan::Backend::Offline {
                            continue;
                        }
                        if id == "pacstrap" && self.backend == plan::Backend::Offline {
                            continue;
                        }
                        let active = stage == id;
                        let done = fraction > at && !active;
                        ui.row().items_center().gap(6).children(|ui| {
                            let icon = if active {
                                Icon::Play
                            } else if done {
                                Icon::Check
                            } else {
                                Icon::Circle
                            };
                            if active {
                                ui.icon(icon).size(14).text_color(t.accent);
                                ui.text(label).text_sm().font_medium();
                            } else if done {
                                ui.icon(icon).size(14);
                                ui.text(label).text_sm();
                            } else {
                                ui.icon(icon).size(14).text_color(t.muted_foreground);
                                ui.text(label).text_sm().muted();
                            }
                        });
                    }
                });
            }
            InstallState::Done => {
                if self.preview {
                    ui.alert("预览完成：没有写入磁盘，也没有创建账户。")
                        .success()
                        .title("预演完成");
                    ui.text("可关闭窗口返回桌面。").muted();
                    if ui.button("重新预演").primary().clicked() {
                        *self = Self::new(true);
                    }
                } else {
                    ui.alert("Mote Linux 已安装完成。")
                        .success()
                        .title("安装完成");
                    ui.text("请拔出安装介质，然后重启计算机。首次启动将进入图形登录界面，登录后进入 Mote 桌面。")
                        .muted();
                    if !self.reboot_message.is_empty() {
                        ui.alert(&self.reboot_message).warning();
                    }
                    ui.row().gap(10).children(|ui| {
                        if ui.button("重启计算机").primary().clicked() {
                            match Command::new("systemctl").arg("reboot").spawn() {
                                Ok(_) => {}
                                Err(_) => {
                                    self.reboot_message =
                                        "无法自动重启，请手动重启计算机并拔出安装介质。".into();
                                }
                            }
                        }
                        if ui.button("关闭窗口").outline().clicked() {
                            ui.quit();
                        }
                    });
                }
            }
            InstallState::Cancelled => {
                ui.text("安装已取消，未写入磁盘。").font_medium();
                if ui.button("返回核对").outline().clicked() {
                    self.install = InstallState::Idle;
                    self.cancel_install(ui);
                }
            }
            InstallState::Failed {
                stage,
                message,
                writable,
                recovery,
            } => {
                ui.alert(&message).danger().title("安装失败");
                ui.text(format!("阶段：{stage}")).text_sm().muted();
                if writable && !recovery.is_empty() {
                    ui.alert(&recovery).warning().title("恢复边界");
                } else if !writable {
                    ui.text("磁盘尚未写入；可返回核对并重试。").muted();
                }
                ui.row().gap(10).children(|ui| {
                    if ui.button("返回核对").outline().clicked() {
                        self.exec_rx = None;
                        self.exec_stdin = None;
                        self.cleanup_plan_dir();
                        self.install = InstallState::Idle;
                        self.confirmed = false;
                        self.enter_step(5, ui);
                    }
                    if ui.button("关闭窗口").ghost().clicked() {
                        ui.quit();
                    }
                });
            }
        }
    }
}

fn tag(ui: &mut Ui<'_>, text: &str, accent: bool) {
    let color = if accent {
        ui.theme().accent
    } else {
        ui.theme().muted_foreground
    };
    ui.row().px(6).py(2).bordered().children(|ui| {
        ui.text(text).text_sm().text_color(color);
    });
}

fn storage_preview(ui: &mut Ui<'_>, disk: &Disk, expanded_bytes: u64) {
    let t = ui.theme();
    let geometry = StorageGeometry {
        logical_sector_size: disk.logical_sector_size,
        physical_sector_size: disk.physical_sector_size,
        total_bytes: disk.identity.size_bytes,
    };
    let budget = StorageBudget::from_expanded(expanded_bytes.max(1), 1, 0);
    let plan = match storage::build_plan(geometry, budget) {
        Ok(plan) => plan,
        Err(err) => {
            ui.text(format!("无法生成存储布局预览：{err}")).muted();
            return;
        }
    };
    let total = disk.identity.size_bytes.max(1);
    let percent = (plan.esp.size_bytes as f64 / total as f64 * 100.0).max(0.1);
    let sector_label = if disk.logical_sector_size == 4096 {
        "4Kn"
    } else if disk.physical_sector_size == 4096 {
        "512e"
    } else {
        "512n"
    };
    ui.column().w_fill().gap(6).children(|ui| {
        ui.row().w_fill().h(18).bordered().children(|ui| {
            ui.column().w(64).h_fill().bg(t.accent);
            ui.column().w_fill().h_fill().bg_muted();
        });
        ui.row().w_fill().children(|ui| {
            ui.text(format!(
                "ESP · FAT32 · {:.1} MiB（约 {percent:.1}%，LBA {}–{}）",
                plan.esp.size_bytes as f64 / 1048576.0,
                plan.esp.start_lba,
                plan.esp.end_lba
            ))
            .muted()
            .text_sm();
            ui.spacer();
            ui.text(format!(
                "根分区 · ext4 · {}（LBA {}–{}）",
                probe::human_bytes(plan.root.size_bytes),
                plan.root.start_lba,
                plan.root.end_lba
            ))
            .muted()
            .text_sm();
        });
        ui.text(format!(
            "GPT · {sector_label} · 1 MiB 对齐（{} 扇区）",
            plan.alignment_sectors
        ))
        .muted()
        .text_sm();
    });
}

fn multi_disk_notice(result: &ProbeResult) -> Option<String> {
    let eligible = result.disks.iter().filter(|d| d.eligible).count();
    let non_blank = result
        .disks
        .iter()
        .filter(|d| !d.eligible && !d.reasons.iter().any(|r| r == "安装介质"))
        .count();
    if eligible > 1 || (eligible == 1 && non_blank > 0) {
        return Some(format!(
            "检测到 {eligible} 块空白候选盘和 {non_blank} 块已有系统/数据或不可用磁盘。本版本每次只写入所选的一块空白整盘，其他磁盘保持只读不变；不支持一次格式化多块盘、全部抹除，或与现有发行版并存。"
        ));
    }
    if eligible == 0 && non_blank > 0 {
        return Some(format!(
            "检测到 {non_blank} 块已有系统/数据或不可用磁盘，它们都不会被修改；请接入一块空白整盘，或先备份后自行处理。"
        ));
    }
    None
}

fn render_disk_row(
    ui: &mut Ui<'_>,
    disk: &Disk,
    selected: Option<&DiskIdentity>,
    platform_ok: bool,
    chosen: &mut Option<DiskIdentity>,
) {
    ui.card().w_fill().p(14).gap(6).children(|ui| {
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.column().w_fill().gap(2).children(|ui| {
                ui.text(format!(
                    "{}  ·  {}",
                    disk.identity.model,
                    probe::human_bytes(disk.identity.size_bytes)
                ))
                .font_medium();
                let transport = if disk.transport.is_empty() {
                    "本地磁盘"
                } else {
                    disk.transport.as_str()
                };
                ui.text(format!("{}  ·  {}", disk.identity.path, transport))
                    .muted()
                    .text_sm();
            });
            if disk.eligible {
                if selected == Some(&disk.identity) {
                    tag(ui, "已选择", true);
                }
                if ui
                    .button("选择")
                    .outline()
                    .small()
                    .disabled(!platform_ok)
                    .aria_label(format!("选择 {}", disk.identity.path))
                    .clicked()
                {
                    *chosen = Some(disk.identity.clone());
                }
            } else {
                ui.text(disk.status_text()).muted();
            }
        });
        if disk.eligible {
            ui.text("空白磁盘 · 将创建 GPT、512 MiB ESP 与 ext4 根分区")
                .muted()
                .text_sm();
        } else if !disk.reasons.is_empty() {
            ui.text(format!("不可选原因：{}", disk.reasons.join("、")))
                .text_sm();
        }
    });
}

fn executor_path() -> PathBuf {
    if let Some(path) = std::env::var_os("MOTE_INSTALLER_EXEC") {
        return PathBuf::from(path);
    }
    if let Ok(exe) = std::env::current_exe()
        && let Some(dir) = exe.parent()
    {
        let sibling = dir.join("mote-installer-exec");
        if sibling.is_file() {
            return sibling;
        }
    }
    for path in [
        "/usr/bin/mote-installer-exec",
        "/usr/local/bin/mote-installer-exec",
    ] {
        if Path::new(path).is_file() {
            return PathBuf::from(path);
        }
    }
    PathBuf::from("/usr/bin/mote-installer-exec")
}

fn make_secure_temp_dir() -> Result<PathBuf, String> {
    let base = std::env::var_os("XDG_RUNTIME_DIR")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .unwrap_or_else(std::env::temp_dir);
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    for attempt in 0..8 {
        let dir = base.join(format!(
            "mote-installer-{}-{stamp}-{attempt}",
            std::process::id()
        ));
        match fs::DirBuilder::new().mode(0o700).create(&dir) {
            Ok(()) => return Ok(dir),
            Err(err) if err.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(err) => return Err(format!("无法创建受保护临时目录：{err}")),
        }
    }
    Err("无法创建受保护临时目录".into())
}

fn spawn_install(
    plan_path: &Path,
    password: String,
    wake: Waker,
) -> Result<(Arc<Mutex<Option<ChildStdin>>>, Receiver<WorkerMsg>), String> {
    let executor = executor_path();
    let mut command = if unsafe { libc::geteuid() } == 0 {
        Command::new(&executor)
    } else {
        let mut cmd = Command::new("pkexec");
        cmd.arg("--disable-internal-agent").arg(&executor);
        cmd
    };
    command.arg("--plan").arg(plan_path);
    command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut bytes = password.into_bytes();
    let zero_bytes = |bytes: &mut Vec<u8>| {
        for b in bytes.iter_mut() {
            *b = 0;
        }
    };
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(err) => {
            zero_bytes(&mut bytes);
            return Err(format!(
                "无法启动特权安装执行器（授权失败或 pkexec 不可用）：{err}"
            ));
        }
    };
    let mut stdin = match child.stdin.take() {
        Some(stdin) => stdin,
        None => {
            zero_bytes(&mut bytes);
            let _ = child.kill();
            let _ = child.wait();
            return Err("无法打开执行器输入通道".into());
        }
    };
    let write_result = stdin
        .write_all(&bytes)
        .and_then(|_| stdin.write_all(b"\n"))
        .and_then(|_| stdin.flush());
    zero_bytes(&mut bytes);
    if let Err(err) = write_result {
        let _ = child.kill();
        let _ = child.wait();
        return Err(format!("无法通过受保护通道发送凭据：{err}"));
    }
    let stdin = Arc::new(Mutex::new(Some(stdin)));
    let Some(stdout) = child.stdout.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("无法打开执行器输出通道".into());
    };
    let Some(stderr) = child.stderr.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return Err("无法打开执行器诊断通道".into());
    };
    let (tx, rx) = mpsc::channel();
    let stdout_tx = tx.clone();
    let stdout_wake = wake.clone();
    thread::spawn(move || {
        let reader = BufReader::new(stdout);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            if let Ok(event) = serde_json::from_str::<ExecEvent>(trimmed) {
                if stdout_tx.send(WorkerMsg::Event(event)).is_err() {
                    break;
                }
                stdout_wake.wake();
            }
        }
    });
    let err_thread = thread::spawn(move || {
        let mut reader = BufReader::new(stderr);
        let mut text = String::new();
        let _ = reader.read_to_string(&mut text);
        text
    });
    thread::spawn(move || {
        let code = child.wait().ok().and_then(|s| s.code());
        let stderr = err_thread.join().unwrap_or_default();
        let _ = tx.send(WorkerMsg::Exited { code, stderr });
        wake.wake();
    });
    Ok((stdin, rx))
}

impl Drop for Wizard {
    fn drop(&mut self) {
        if let Some(dir) = self.plan_dir.take() {
            let _ = fs::remove_dir_all(dir);
        }
    }
}

impl App for Wizard {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.poll();
        ui.row().fill().children(|ui| {
            ui.column()
                .w(208)
                .h_fill()
                .p(16)
                .gap(10)
                .bg_surface()
                .children(|ui| {
                    ui.row().items_center().gap(8).children(|ui| {
                        ui.image(&self.logo).size(36, 36);
                        ui.heading("Mote Linux");
                    });
                    let t = ui.theme();
                    for (n, (title, icon)) in STEPS.iter().zip(STEP_ICONS).enumerate() {
                        let label = format!("{:02}  {title}", n + 1);
                        if n == self.step {
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(8)
                                .px(10)
                                .py(8)
                                .bg(t.accent)
                                .children(|ui| {
                                    ui.icon(icon).size(16).text_color(t.accent_foreground);
                                    ui.text(label).font_medium().text_color(t.accent_foreground);
                                });
                        } else {
                            let done = n < self.step;
                            ui.row()
                                .w_fill()
                                .items_center()
                                .gap(8)
                                .px(10)
                                .py(8)
                                .children(|ui| {
                                    if done {
                                        ui.icon(Icon::Check)
                                            .size(16)
                                            .text_color(t.muted_foreground);
                                    } else {
                                        ui.icon(icon).size(16).text_color(t.muted_foreground);
                                    }
                                    ui.text(label).muted();
                                });
                        }
                    }
                });
            ui.column().w_fill().h_fill().p(26).gap(14).children(|ui| {
                let subtitle = if self.preview {
                    "安装预览    /    仅使用示例数据，不会修改系统"
                } else {
                    "安装程序    /    只读探测；写入由特权执行器确认后执行"
                };
                ui.row().w_fill().items_center().children(|ui| {
                    ui.text(subtitle).muted().text_sm();
                    ui.spacer();
                    ui.text(format!("步骤 {} / {}", self.step + 1, STEPS.len()))
                        .muted()
                        .text_sm();
                });
                ui.progress((self.step + 1) as f64 / STEPS.len() as f64);
                ui.heading(STEPS[self.step]);
                ui.text(STEP_HINTS[self.step]).muted().text_sm();
                ui.scroll().w_fill().h_fill().children(|ui| {
                    ui.card()
                        .w_fill()
                        .p(20)
                        .gap(14)
                        .children(|ui| self.body(ui));
                });
                ui.row().w_fill().items_center().gap(12).children(|ui| {
                    if self.step > 0 && self.step < 6 && ui.button("上一步").outline().clicked()
                    {
                        if self.step == 5 {
                            self.confirmed = false;
                        }
                        self.step -= 1;
                        self.start_error.clear();
                    }
                    ui.spacer();
                    if self.step < 6
                        && let Some(reason) = self.blocker()
                    {
                        ui.text(reason).text_sm().muted();
                    }
                    if self.step == 6 {
                    } else if self.step == 5 {
                        if ui
                            .button("开始安装")
                            .primary()
                            .disabled(!self.ready())
                            .clicked()
                            && self.ready()
                        {
                            self.start_install(ui);
                        }
                    } else if ui
                        .button("下一步")
                        .primary()
                        .disabled(!self.ready())
                        .clicked()
                        && self.ready()
                    {
                        let next = self.step + 1;
                        self.enter_step(next, ui);
                    }
                });
            });
        });
    }
}

fn run_cli_action(action: &str) {
    match action {
        "--probe" => {
            let result = probe::probe_real();
            let ok = result.error.is_none();
            println!(
                "{}",
                serde_json::to_string_pretty(&result).unwrap_or_else(|_| "{}".into())
            );
            if !ok {
                std::process::exit(1);
            }
        }
        "--net-check" => {
            let result = net::check_mirrors();
            let ok = result.ok;
            println!(
                "{}",
                serde_json::to_string_pretty(&result).unwrap_or_else(|_| "{}".into())
            );
            if !ok {
                std::process::exit(1);
            }
        }
        "--help" => {
            println!(
                "Usage: mote-installer [--preview] [--probe] [--net-check]\n  --preview     使用示例数据，不访问真实磁盘或网络\n  --probe       只读探测磁盘并输出 JSON\n  --net-check   检查网络与 Arch 镜像并输出 JSON"
            );
        }
        _ => {}
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut preview = cfg!(not(target_os = "linux"));
    let mut action: Option<&'static str> = None;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--preview" => preview = true,
            "--probe" => action = Some("--probe"),
            "--net-check" => action = Some("--net-check"),
            "--help" | "-h" => action = Some("--help"),
            other => return Err(format!("不支持的参数：{other}（使用 --help 查看用法）").into()),
        }
    }
    if let Some(action) = action {
        run_cli_action(action);
        return Ok(());
    }
    cpui::run(
        Options::new(if preview {
            "Mote 安装预览"
        } else {
            "Mote 安装程序"
        })
        .theme(mote_style::Style::default().theme())
        .app_id("org.motelinux.Installer")
        .size(WIDTH, HEIGHT)
        .min_size(720, 480),
        Wizard::new(preview),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};

    fn preview() -> Harness<Wizard> {
        let mut fonts = cpui_test::fonts();
        #[cfg(target_os = "macos")]
        fonts.ui.push(cpui::FontSpec::Path(
            "/System/Library/Fonts/Hiragino Sans GB.ttc".into(),
        ));
        #[cfg(not(target_os = "macos"))]
        fonts
            .ui
            .push(cpui::FontSpec::Name("Noto Sans CJK SC".into()));
        Harness::with(
            Setup::new()
                .size(WIDTH, HEIGHT)
                .fonts(fonts)
                .theme(mote_style::Style::default().theme()),
            Wizard::new(true),
        )
    }

    #[test]
    fn multi_disk_notice_explains_single_target_boundary() {
        let mut probe = probe::preview_probe();
        assert!(multi_disk_notice(&probe).is_some());
        let mut second_blank = probe.disks[0].clone();
        second_blank.identity.path = "/dev/vdc".into();
        second_blank.identity.dev = "254:32".into();
        second_blank.identity.serial = Some("MOTE-VDC-003".into());
        probe.disks.push(second_blank);
        let notice = multi_disk_notice(&probe).unwrap();
        assert!(notice.contains("2 块空白候选盘"));
        assert!(notice.contains("不支持一次格式化多块盘"));
        let mut only_blank = probe::preview_probe();
        only_blank.disks.retain(|d| d.eligible);
        assert!(multi_disk_notice(&only_blank).is_none());
    }

    #[test]
    fn gates() {
        let mut w = Wizard::new(true);
        w.step = 3;
        assert!(!w.ready());
        w.selected = Some(probe::preview_probe().disks[0].identity.clone());
        assert!(w.ready());
        w.selected = Some(probe::preview_probe().disks[1].identity.clone());
        assert!(!w.ready());
        w.step = 4;
        w.account = "root".into();
        assert!(!w.ready());
        w.account = "mote".into();
        w.hostname = "-bad".into();
        assert!(!w.ready());
        w.hostname = "mote".into();
        assert!(w.ready());
        w.step = 5;
        w.selected = Some(probe::preview_probe().disks[0].identity.clone());
        assert!(!w.ready());
        w.confirmed = true;
        assert!(w.ready());
        w.offline = OfflineState::Failed("corrupt".into());
        assert!(!w.ready());
    }

    #[test]
    fn real_account_requires_matching_password() {
        let mut w = Wizard::new(false);
        let (binding, manifest) = preview_source();
        w.offline = OfflineState::Ready { binding, manifest };
        w.step = 4;
        w.account = "mote".into();
        w.hostname = "mote".into();
        assert!(!w.ready());
        w.password = "correct horse".into();
        w.password2 = "correct horse".into();
        assert!(w.ready());
        w.password2 = "different".into();
        assert!(!w.ready());
    }

    #[test]
    fn probe_change_clears_selection_and_confirmation() {
        let mut w = Wizard::new(true);
        w.step = 5;
        w.selected = Some(probe::preview_probe().disks[0].identity.clone());
        w.confirmed = true;
        let mut changed = probe::preview_probe();
        changed.disks.remove(0);
        w.apply_probe(changed);
        assert!(w.selected.is_none());
        assert!(!w.confirmed);
        assert!(!w.disk_message.is_empty());
        assert!(!w.ready());
    }

    #[test]
    fn offline_failure_can_explicitly_switch_online() {
        let mut h = preview();
        h.app.step = 1;
        h.app.offline = OfflineState::Failed("清单摘要不匹配".into());
        h.settle();
        assert!(
            h.app
                .blocker()
                .as_deref()
                .is_some_and(|r| r.contains("离线镜像不可用"))
        );
        assert!(!h.app.ready());
        h.click(Role::Button, "改用在线高级模式");
        h.settle();
        assert_eq!(h.app.backend, plan::Backend::Online);
        assert!(h.app.ready());
    }

    #[test]
    fn exec_events_drive_install_states() {
        let mut w = Wizard::new(true);
        w.step = 6;
        w.install = InstallState::Starting;
        w.apply_exec_event(ExecEvent::Verified {
            disk: "/dev/vda".into(),
            model: "SSD".into(),
            size_bytes: 1,
        });
        assert!(matches!(w.install, InstallState::Ready { .. }));
        w.apply_exec_event(ExecEvent::Progress {
            stage: "partition".into(),
            message: "分区".into(),
            fraction: 0.1,
            writable: true,
        });
        assert!(matches!(w.install, InstallState::Writing { .. }));
        w.apply_exec_event(ExecEvent::Failed {
            stage: "format".into(),
            message: "failed".into(),
            writable: true,
            recovery: "recovery".into(),
        });
        assert!(matches!(
            w.install,
            InstallState::Failed { writable: true, .. }
        ));
        w.apply_exec_event(ExecEvent::Done);
        assert!(matches!(w.install, InstallState::Done));
    }

    #[test]
    fn blocker_and_review_modify() {
        let mut h = preview();
        h.click(Role::Button, "下一步");
        h.click(Role::Button, "下一步");
        h.click(Role::Button, "下一步");
        assert!(h.app.blocker().is_some());
        h.click(Role::Button, "选择 /dev/vda");
        h.settle();
        assert!(h.app.blocker().is_none());
        h.click(Role::Button, "下一步");
        h.click(Role::Button, "下一步");
        h.settle();
        assert!(
            h.app
                .blocker()
                .as_deref()
                .is_some_and(|r| r.contains("确认"))
        );
        h.scroll_at((420.0, 300.0), 0.0, 320.0);
        h.settle();
        h.click(Role::CheckBox, "我已核对目标磁盘和安装方案");
        h.settle();
        assert!(h.app.blocker().is_none());
        h.scroll_at((420.0, 300.0), 0.0, -420.0);
        h.settle();
        h.click(Role::Button, "修改 软件");
        assert_eq!(h.app.step, 2);
        assert!(!h.app.confirmed);
    }

    #[test]
    fn walkthrough() {
        let mut h = preview();
        assert!(h.app.software.contains("foot"));
        assert!(h.app.software.contains("thunar"));
        h.click(Role::Button, "下一步");
        h.click(Role::Button, "下一步");
        h.click(Role::TextInput, "搜索软件");
        h.type_text("kitty");
        h.settle();
        h.click(Role::CheckBox, "Kitty");
        assert!(h.app.software.contains("kitty"));
        h.click(Role::Button, "下一步");
        assert!(!h.app.ready());
        h.click(Role::Button, "选择 /dev/vda");
        h.settle();
        assert!(h.app.ready());
        h.click(Role::Button, "下一步");
        h.click(Role::Button, "下一步");
        assert_eq!(h.app.step, 5);
        h.settle();
        assert!(!h.app.ready());
        h.scroll_at((420.0, 300.0), 0.0, 320.0);
        h.settle();
        h.click(Role::CheckBox, "我已核对目标磁盘和安装方案");
        h.settle();
        assert!(h.app.ready());
        h.click(Role::Button, "上一步");
        assert!(!h.app.confirmed);
        h.click(Role::Button, "下一步");
        h.settle();
        h.scroll_at((420.0, 300.0), 0.0, 320.0);
        h.settle();
        h.click(Role::CheckBox, "我已核对目标磁盘和安装方案");
        h.settle();
        h.click(Role::Button, "开始安装");
        assert_eq!(h.app.step, 6);
        assert!(matches!(h.app.install, InstallState::Done));
        h.click(Role::Button, "重新预演");
        assert!(h.app.selected.is_none());
        assert_eq!(h.app.step, 0);
    }

    #[test]
    #[ignore = "manual preview export"]
    fn render() {
        let mut h = preview();
        for (step, name) in [
            (0, "welcome"),
            (1, "network"),
            (2, "software"),
            (3, "disk"),
            (5, "review"),
        ] {
            h.app.step = step;
            if step > 3 {
                h.app.selected = Some(probe::preview_probe().disks[0].identity.clone());
                h.app.confirmed = true;
            }
            h.settle();
            h.assert_snapshot(name);
        }
        h.app.step = 6;
        h.app.install = InstallState::Writing {
            stage: "bootloader".into(),
            message: "正在安装 systemd-boot 并配置图形登录…".into(),
            fraction: 0.87,
        };
        h.settle();
        h.assert_snapshot("progress");
    }
}

use crate::probe::{DiskIdentity, MIN_DISK_BYTES};
use crate::source::SourceBinding;
use mote_catalog::Catalog;
use serde::{Deserialize, Serialize};

pub const PLAN_VERSION: u32 = 3;
pub const ESP_MIB: u32 = 512;
pub const ROOT_FS: &str = "ext4";
pub const BOOTLOADER: &str = "systemd-boot";
pub const BOOT_MODE: &str = "uefi";

pub const ZONES: [(&str, &str); 3] = [
    ("Asia/Shanghai", "上海"),
    ("Asia/Tokyo", "东京"),
    ("UTC", "UTC"),
];
pub const LOCALES: [(&str, &str); 2] = [("zh_CN.UTF-8", "简体中文"), ("en_US.UTF-8", "English")];
pub const KEYMAPS: [(&str, &str); 2] = [("us", "美式键盘（US）"), ("de", "德语（DE）")];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Backend {
    Offline,
    Online,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallPlan {
    pub version: u32,
    pub backend: Backend,
    pub session_id: String,
    #[serde(default)]
    pub source: Option<SourceBinding>,
    pub disk: DiskIdentity,
    pub timezone: String,
    pub locale: String,
    pub keymap: String,
    pub hostname: String,
    pub user: String,
    #[serde(default)]
    pub software: Vec<String>,
    pub esp_mib: u32,
    pub root_fs: String,
    pub bootloader: String,
    pub boot_mode: String,
}

impl InstallPlan {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != PLAN_VERSION {
            return Err("安装方案版本不受支持".into());
        }
        if !valid_session_id(&self.session_id) {
            return Err("安装会话标识不合法".into());
        }
        match self.backend {
            Backend::Offline => {
                let source = self
                    .source
                    .as_ref()
                    .ok_or_else(|| "离线安装方案缺少来源绑定".to_string())?;
                source.validate()?;
            }
            Backend::Online => {
                if self.source.is_some() {
                    return Err("在线安装方案不能携带离线来源绑定".into());
                }
            }
        }
        if !ZONES.iter().any(|(id, _)| *id == self.timezone) {
            return Err("时区不在允许列表中".into());
        }
        if !LOCALES.iter().any(|(id, _)| *id == self.locale) {
            return Err("语言不在允许列表中".into());
        }
        if !KEYMAPS.iter().any(|(id, _)| *id == self.keymap) {
            return Err("键盘布局不在允许列表中".into());
        }
        if !valid_hostname(&self.hostname) {
            return Err("主机名不合法".into());
        }
        if !valid_user(&self.user) {
            return Err("用户名不合法".into());
        }
        Catalog::bundled()?.validate_selection(&self.software)?;
        if self.esp_mib != ESP_MIB
            || self.root_fs != ROOT_FS
            || self.bootloader != BOOTLOADER
            || self.boot_mode != BOOT_MODE
        {
            return Err("磁盘方案与引导配置不受支持".into());
        }
        validate_disk_identity(&self.disk)?;
        Ok(())
    }
}

fn validate_disk_identity(disk: &DiskIdentity) -> Result<(), String> {
    if !valid_device_path(&disk.path) {
        return Err("目标磁盘路径不合法".into());
    }
    let mut dev = disk.dev.split(':');
    let major = dev.next();
    let minor = dev.next();
    let valid_num = |s: Option<&str>| {
        s.is_some_and(|v| !v.is_empty() && v.len() <= 10 && v.bytes().all(|b| b.is_ascii_digit()))
    };
    if !valid_num(major) || !valid_num(minor) || dev.next().is_some() {
        return Err("目标磁盘设备号不合法".into());
    }
    if disk.size_bytes < MIN_DISK_BYTES {
        return Err("目标磁盘容量不足（至少 16 GiB）".into());
    }
    if disk.model.is_empty() || disk.model.len() > 256 || disk.model.chars().any(|c| c.is_control())
    {
        return Err("目标磁盘型号信息不合法".into());
    }
    for value in [disk.serial.as_deref(), disk.wwn.as_deref()]
        .into_iter()
        .flatten()
    {
        if value.is_empty() || value.len() > 256 || value.chars().any(|c| c.is_control()) {
            return Err("目标磁盘标识不合法".into());
        }
    }
    Ok(())
}

pub fn valid_device_path(path: &str) -> bool {
    path.strip_prefix("/dev/").is_some_and(|rest| {
        !rest.is_empty()
            && rest.len() <= 128
            && rest
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'.' || b == b'_' || b == b'-')
            && rest != "."
            && rest != ".."
    })
}

pub fn valid_user(value: &str) -> bool {
    value.len() <= 32
        && value.starts_with(|c: char| c.is_ascii_lowercase())
        && value
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_')
        && value != "root"
}

pub fn valid_hostname(value: &str) -> bool {
    let bytes = value.as_bytes();
    (1..=63).contains(&bytes.len())
        && bytes[0].is_ascii_lowercase()
        && bytes[bytes.len() - 1].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || *b == b'-')
}

pub fn valid_session_id(value: &str) -> bool {
    (16..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn new_session_id() -> String {
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    format!("{:016x}{:08x}", nanos, std::process::id())
}

pub fn valid_password(value: &str) -> bool {
    let len = value.len();
    (1..=256).contains(&len)
        && value
            .chars()
            .all(|c| c == ' ' || c == '\t' || !c.is_control())
        && !value.contains('\n')
        && !value.contains('\r')
        && !value.contains('\0')
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum ExecEvent {
    Verified {
        disk: String,
        model: String,
        size_bytes: u64,
    },
    Progress {
        stage: String,
        message: String,
        fraction: f64,
        writable: bool,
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

impl ExecEvent {
    pub fn to_line(&self) -> String {
        format!(
            "{}\n",
            serde_json::to_string(self).unwrap_or_else(|_| {
                r#"{"event":"failed","stage":"internal","message":"事件编码失败","writable":false,"recovery":""}"#
                    .into()
            })
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn update_plan() -> InstallPlan {
        InstallPlan {
            version: PLAN_VERSION,
            backend: Backend::Online,
            session_id: "0123456789abcdef".into(),
            source: None,
            disk: DiskIdentity {
                path: "/dev/vda".into(),
                dev: "254:0".into(),
                size_bytes: 128 * 1024 * 1024 * 1024,
                model: "Fixture Disk".into(),
                serial: Some("SERIAL".into()),
                wwn: None,
            },
            timezone: "Asia/Shanghai".into(),
            locale: "zh_CN.UTF-8".into(),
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
    fn plan_roundtrip_and_validation() {
        let plan = update_plan();
        assert!(plan.validate().is_ok());
        let mut offline = plan.clone();
        offline.backend = Backend::Offline;
        offline.source = Some(crate::source::test_support::binding_for_tests());
        assert!(offline.validate().is_ok());
        let text = serde_json::to_string(&plan).unwrap();
        let back: InstallPlan = serde_json::from_str(&text).unwrap();
        assert_eq!(plan, back);
    }

    #[test]
    fn rejects_unsafe_plan_fields() {
        for mutate in [
            |p: &mut InstallPlan| p.user = "root".into(),
            |p: &mut InstallPlan| p.user = "123".into(),
            |p: &mut InstallPlan| p.hostname = "-bad".into(),
            |p: &mut InstallPlan| p.hostname = "bad host".into(),
            |p: &mut InstallPlan| p.software = vec!["vykar".into()],
            |p: &mut InstallPlan| p.software = vec!["unknown".into()],
            |p: &mut InstallPlan| p.software = vec!["foot".into(), "foot".into()],
            |p: &mut InstallPlan| p.software = vec!["../etc".into()],
            |p: &mut InstallPlan| p.timezone = "../../etc".into(),
            |p: &mut InstallPlan| p.disk.path = "/dev/../sda".into(),
            |p: &mut InstallPlan| p.disk.dev = "254:0:x".into(),
            |p: &mut InstallPlan| p.esp_mib = 9999,
            |p: &mut InstallPlan| p.root_fs = "xfs".into(),
            |p: &mut InstallPlan| p.bootloader = "grub".into(),
            |p: &mut InstallPlan| p.boot_mode = "bios".into(),
        ] {
            let mut plan = update_plan();
            mutate(&mut plan);
            assert!(plan.validate().is_err(), "{plan:?}");
        }
        let mut online_with_source = update_plan();
        online_with_source.source = Some(crate::source::test_support::binding_for_tests());
        assert!(online_with_source.validate().is_err());
        let mut offline_without_source = update_plan();
        offline_without_source.backend = Backend::Offline;
        assert!(offline_without_source.validate().is_err());
    }

    #[test]
    fn plan_json_rejects_unknown_fields_and_old_schema() {
        let plan = update_plan();
        let mut value = serde_json::to_value(&plan).unwrap();
        value["extra"] = serde_json::json!("field");
        assert!(serde_json::from_value::<InstallPlan>(value).is_err());

        let mut old = serde_json::to_value(&plan).unwrap();
        old["version"] = serde_json::json!(2);
        old.as_object_mut().unwrap().remove("backend");
        old.as_object_mut().unwrap().remove("session_id");
        assert!(serde_json::from_value::<InstallPlan>(old).is_err());
        let mut old_parsed = plan.clone();
        old_parsed.version = 2;
        assert!(old_parsed.validate().is_err());
    }

    #[test]
    fn password_validation_rejects_controls() {
        assert!(valid_password("correct horse"));
        assert!(valid_password("密码123"));
        assert!(!valid_password(""));
        assert!(!valid_password("line\nbreak"));
        assert!(!valid_password(&"x".repeat(257)));
    }

    #[test]
    fn exec_events_use_tagged_json() {
        let line = ExecEvent::Verified {
            disk: "/dev/vda".into(),
            model: "SSD".into(),
            size_bytes: 1,
        }
        .to_line();
        assert!(line.starts_with(r#"{"event":"verified""#));
        let parsed: ExecEvent = serde_json::from_str(line.trim()).unwrap();
        assert!(matches!(parsed, ExecEvent::Verified { ref disk, .. } if disk == "/dev/vda"));
    }
}

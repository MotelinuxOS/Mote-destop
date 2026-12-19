use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap};
use std::fs;
use std::path::{Path, PathBuf};

pub const MIN_DISK_BYTES: u64 = 16 * 1024 * 1024 * 1024;
const SKIP_PREFIX: [&str; 6] = ["loop", "ram", "zram", "dm-", "md", "sr"];
const SKIP_SUFFIX: [&str; 3] = ["boot0", "boot1", "rpmb"];

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiskIdentity {
    pub path: String,
    pub dev: String,
    pub size_bytes: u64,
    pub model: String,
    pub serial: Option<String>,
    pub wwn: Option<String>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Partition {
    pub name: String,
    pub path: String,
    pub number: u32,
    pub dev: String,
    pub size_bytes: u64,
    pub filesystem: Option<String>,
    pub mountpoints: Vec<String>,
    pub swap: bool,
    pub boot_medium: bool,
    #[serde(default)]
    pub start_lba: Option<u64>,
    #[serde(default)]
    pub end_lba: Option<u64>,
    #[serde(default)]
    pub type_code: Option<String>,
    #[serde(default)]
    pub partuuid: Option<String>,
}

fn default_sector_size() -> u32 {
    512
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Disk {
    pub identity: DiskIdentity,
    pub name: String,
    pub transport: String,
    pub removable: bool,
    pub read_only: bool,
    pub partitions: Vec<Partition>,
    pub mountpoints: Vec<String>,
    pub swap: bool,
    pub filesystem: Option<String>,
    pub partition_table: Option<String>,
    #[serde(default = "default_sector_size")]
    pub logical_sector_size: u32,
    #[serde(default = "default_sector_size")]
    pub physical_sector_size: u32,
    pub boot_medium: bool,
    pub unverified: bool,
    pub eligible: bool,
    pub reasons: Vec<String>,
}

impl Disk {
    pub fn status_text(&self) -> String {
        if self.eligible {
            "空白".into()
        } else {
            format!("{}，不可选", self.reasons.join("、"))
        }
    }
    pub fn identity(&self) -> DiskIdentity {
        self.identity.clone()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct ProbeResult {
    pub disks: Vec<Disk>,
    pub arch: String,
    pub uefi: bool,
    pub live_medium: Option<String>,
    pub error: Option<String>,
}

pub fn probe_real() -> ProbeResult {
    let root = Path::new("/");
    let uefi = at(root, "sys/firmware/efi").is_dir();
    probe_with(root, std::env::consts::ARCH, uefi)
}

pub fn probe_with(root: &Path, arch: &str, uefi: bool) -> ProbeResult {
    let mut result = ProbeResult {
        disks: Vec::new(),
        arch: arch.into(),
        uefi,
        live_medium: None,
        error: None,
    };
    let block_dir = at(root, "sys/block");
    let entries = match fs::read_dir(&block_dir) {
        Ok(entries) => entries,
        Err(err) => {
            result.error = Some(format!("无法读取 /sys/block：{err}"));
            return result;
        }
    };
    let mounts = read_text(root, "proc/self/mountinfo")
        .map(|t| parse_mountinfo(&t))
        .unwrap_or_default();
    let swaps = read_text(root, "proc/swaps")
        .map(|t| parse_swaps(&t))
        .unwrap_or_default();
    let cmdline = read_text(root, "proc/cmdline")
        .map(|t| parse_cmdline(&t))
        .unwrap_or_default();
    let mount_by_dev = mount_map(&mounts);
    let boot_sources: Vec<&str> = mounts
        .iter()
        .filter(|m| m.mountpoint.starts_with("/run/archiso/"))
        .map(|m| m.source.as_str())
        .collect();

    let mut names: Vec<String> = entries
        .filter_map(|e| e.ok())
        .filter_map(|e| e.file_name().into_string().ok())
        .filter(|name| !skip_block(name))
        .collect();
    names.sort();

    for name in names {
        let dir = block_dir.join(&name);
        if !fs::metadata(&dir).is_ok_and(|m| m.is_dir()) {
            continue;
        }
        let dev = read_trim(root, &format!("sys/block/{name}/dev")).unwrap_or_else(|| "?".into());
        let size_bytes = read_trim(root, &format!("sys/block/{name}/size"))
            .and_then(|s| s.parse::<u64>().ok())
            .map(|s| s.saturating_mul(512))
            .unwrap_or(0);
        let udev = read_udev(root, &dev);
        let mut unverified = udev.is_none() || dev == "?" || size_bytes == 0;

        let model = {
            let raw = read_trim(root, &format!("sys/block/{name}/device/model"))
                .or_else(|| udev.as_ref().and_then(|u| u.get("ID_MODEL").cloned()))
                .unwrap_or_default();
            let clean = clean_text(&raw);
            if clean.is_empty() {
                "磁盘".into()
            } else {
                clean
            }
        };
        let serial = read_trim(root, &format!("sys/block/{name}/device/serial"))
            .or_else(|| read_trim(root, &format!("sys/block/{name}/serial")))
            .or_else(|| udev.as_ref().and_then(|u| u.get("ID_SERIAL").cloned()))
            .or_else(|| {
                udev.as_ref()
                    .and_then(|u| u.get("ID_SERIAL_SHORT").cloned())
            })
            .map(|s| clean_text(&s))
            .filter(|s| !s.is_empty());
        let wwn = read_trim(root, &format!("sys/block/{name}/device/wwid"))
            .or_else(|| udev.as_ref().and_then(|u| u.get("ID_WWN").cloned()))
            .map(|s| clean_text(&s))
            .filter(|s| !s.is_empty());
        let transport = read_trim(root, &format!("sys/block/{name}/device/transport"))
            .or_else(|| udev.as_ref().and_then(|u| u.get("ID_BUS").cloned()))
            .map(|s| clean_text(&s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| {
                if name.starts_with("vd") {
                    "virtio".into()
                } else if name.starts_with("nvme") {
                    "nvme".into()
                } else {
                    String::new()
                }
            });
        let logical_sector_size = read_trim(root, &format!("sys/block/{name}/queue/logical_block_size"))
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(512);
        let physical_sector_size = read_trim(root, &format!("sys/block/{name}/queue/physical_block_size"))
            .and_then(|v| v.parse::<u32>().ok())
            .unwrap_or(logical_sector_size);
        if !matches!(logical_sector_size, 512 | 4096)
            || !matches!(physical_sector_size, 512 | 4096)
            || physical_sector_size < logical_sector_size
        {
            unverified = true;
        }
        let removable =
            read_trim(root, &format!("sys/block/{name}/removable")).is_some_and(|v| v == "1");
        let read_only = read_trim(root, &format!("sys/block/{name}/ro")).is_some_and(|v| v == "1")
            || read_trim(root, &format!("sys/block/{name}/device/ro")).is_some_and(|v| v == "1")
            || read_trim(root, &format!("sys/block/{name}/queue/ro")).is_some_and(|v| v == "1")
            || udev
                .as_ref()
                .and_then(|u| u.get("ID_READ_ONLY"))
                .is_some_and(|v| v == "1");

        let disk_udev_ident = Identifiers::from_udev(&name, &dev, udev.as_ref());
        let disk_matches_boot = matches_boot(
            &disk_udev_ident,
            &boot_sources,
            cmdline.uuid.as_deref(),
            cmdline.label.as_deref(),
        );

        let mut partitions = Vec::new();
        let mut disk_mounts = mount_by_dev.get(&dev).cloned().unwrap_or_default();
        let mut disk_swap = swap_matches(&swaps, &format!("/dev/{name}"), &disk_udev_ident);
        let mut disk_boot = disk_matches_boot;

        let mut part_names: Vec<String> = fs::read_dir(&dir)
            .ok()
            .into_iter()
            .flatten()
            .filter_map(|e| e.ok())
            .filter_map(|e| e.file_name().into_string().ok())
            .filter(|child| dir.join(child).join("partition").is_file())
            .collect();
        part_names.sort();
        for pname in part_names {
            let pdir = dir.join(&pname);
            let pdev = read_trim(root, &format!("sys/block/{name}/{pname}/dev"))
                .unwrap_or_else(|| "?".into());
            let psize = read_trim(root, &format!("sys/block/{name}/{pname}/size"))
                .and_then(|s| s.parse::<u64>().ok())
                .map(|s| s.saturating_mul(512))
                .unwrap_or(0);
            let number = read_trim(root, &format!("sys/block/{name}/{pname}/partition"))
                .and_then(|s| s.parse::<u32>().ok())
                .unwrap_or(0);
            let pudev = read_udev(root, &pdev);
            if pudev.is_none() || pdev == "?" {
                unverified = true;
            }
            let fs_type = pudev
                .as_ref()
                .and_then(|u| u.get("ID_FS_TYPE").cloned())
                .or_else(|| pudev.as_ref().and_then(|u| u.get("ID_FS_USAGE").cloned()))
                .map(|s| clean_text(&s))
                .filter(|s| !s.is_empty());
            let pmounts = mount_by_dev.get(&pdev).cloned().unwrap_or_default();
            let pident = Identifiers::from_udev(&pname, &pdev, pudev.as_ref());
            let pboot = matches_boot(
                &pident,
                &boot_sources,
                cmdline.uuid.as_deref(),
                cmdline.label.as_deref(),
            );
            let pswap = swap_matches(&swaps, &format!("/dev/{pname}"), &pident);
            disk_boot |= pboot;
            disk_swap |= pswap;
            disk_mounts.extend(pmounts.iter().cloned());
            let _ = pdir;
            let logical = u64::from(logical_sector_size.max(512));
            let entry_512 = |key: &str| {
                pudev
                    .as_ref()
                    .and_then(|u| u.get(key))
                    .and_then(|v| v.parse::<u64>().ok())
            };
            let start_bytes = entry_512("ID_PART_ENTRY_OFFSET")
                .map(|sectors| sectors.saturating_mul(512));
            let size_bytes = entry_512("ID_PART_ENTRY_SIZE")
                .map(|sectors| sectors.saturating_mul(512))
                .unwrap_or(psize);
            let start_lba = start_bytes
                .filter(|_| start_bytes.is_some_and(|b| b % logical == 0))
                .map(|b| b / logical);
            let end_lba = start_lba.and_then(|start| {
                let sectors = size_bytes / logical;
                (size_bytes % logical == 0 && sectors > 0)
                    .then(|| start.saturating_add(sectors - 1))
            });
            let type_code = pudev
                .as_ref()
                .and_then(|u| u.get("ID_PART_ENTRY_TYPE").cloned())
                .map(|s| clean_text(&s))
                .filter(|s| !s.is_empty());
            let partuuid = pudev
                .as_ref()
                .and_then(|u| u.get("ID_PART_ENTRY_UUID").cloned())
                .map(|s| clean_text(&s))
                .filter(|s| !s.is_empty());
            partitions.push(Partition {
                name: pname.clone(),
                path: format!("/dev/{pname}"),
                number,
                dev: pdev,
                size_bytes: psize,
                filesystem: fs_type,
                mountpoints: pmounts,
                swap: pswap,
                boot_medium: pboot,
                start_lba,
                end_lba,
                type_code,
                partuuid,
            });
        }
        disk_mounts.sort();
        disk_mounts.dedup();

        let filesystem = udev
            .as_ref()
            .and_then(|u| u.get("ID_FS_TYPE").cloned())
            .or_else(|| udev.as_ref().and_then(|u| u.get("ID_FS_USAGE").cloned()))
            .map(|s| clean_text(&s))
            .filter(|s| !s.is_empty());
        let partition_table = udev
            .as_ref()
            .and_then(|u| u.get("ID_PART_TABLE_TYPE").cloned())
            .map(|s| clean_text(&s))
            .filter(|s| !s.is_empty());

        let mut disk = Disk {
            identity: DiskIdentity {
                path: format!("/dev/{name}"),
                dev,
                size_bytes,
                model,
                serial,
                wwn,
            },
            name,
            transport,
            removable,
            read_only,
            partitions,
            mountpoints: disk_mounts,
            swap: disk_swap,
            filesystem,
            partition_table,
            logical_sector_size,
            physical_sector_size,
            boot_medium: disk_boot,
            unverified,
            eligible: false,
            reasons: Vec::new(),
        };
        assess(&mut disk);
        if disk.boot_medium && result.live_medium.is_none() {
            result.live_medium = Some(disk.identity.path.clone());
        }
        result.disks.push(disk);
    }
    result
}

fn assess(disk: &mut Disk) {
    let mut reasons = Vec::new();
    if disk.boot_medium {
        reasons.push("安装介质".into());
    }
    if !disk.mountpoints.is_empty() {
        reasons.push("已挂载".into());
    }
    if disk.swap {
        reasons.push("正在用作交换空间".into());
    }
    if !disk.partitions.is_empty() {
        reasons.push("已有分区".into());
    }
    let signature = disk.filesystem.is_some()
        || disk.partition_table.is_some()
        || disk.partitions.iter().any(|p| p.filesystem.is_some());
    if signature {
        reasons.push("已有文件系统或分区签名".into());
    }
    if disk.read_only {
        reasons.push("只读设备".into());
    }
    if disk.unverified {
        reasons.push("状态不明".into());
    }
    if disk.identity.size_bytes < MIN_DISK_BYTES {
        reasons.push("容量不足（至少 16 GiB）".into());
    }
    disk.eligible = reasons.is_empty();
    disk.reasons = reasons;
}

fn skip_block(name: &str) -> bool {
    if SKIP_PREFIX.iter().any(|p| name.starts_with(p)) {
        return true;
    }
    if name.starts_with("fd") {
        return true;
    }
    SKIP_SUFFIX.iter().any(|s| name.ends_with(s))
}

#[derive(Debug, Default)]
struct Identifiers {
    ids: Vec<String>,
}

impl Identifiers {
    fn from_udev(name: &str, _dev: &str, udev: Option<&BTreeMap<String, String>>) -> Self {
        let mut ids = vec![name.to_string(), format!("/dev/{name}")];
        if let Some(map) = udev {
            for key in [
                "ID_FS_UUID",
                "ID_FS_UUID_ENC",
                "ID_FS_LABEL",
                "ID_FS_LABEL_ENC",
                "ID_PART_TABLE_UUID",
                "ID_PART_ENTRY_UUID",
            ] {
                if let Some(value) = map.get(key) {
                    let value = value.trim();
                    if !value.is_empty() {
                        ids.push(value.to_string());
                    }
                }
            }
        }
        Self { ids }
    }
    fn matches(&self, value: &str) -> bool {
        let value = value.trim();
        if value.is_empty() {
            return false;
        }
        if self.ids.iter().any(|id| id == value) {
            return true;
        }
        if let Some(base) = Path::new(value).file_name().and_then(|b| b.to_str()) {
            if self.ids.iter().any(|id| id == base) {
                return true;
            }
        }
        false
    }
}

fn matches_boot(
    ident: &Identifiers,
    sources: &[&str],
    cmd_uuid: Option<&str>,
    cmd_label: Option<&str>,
) -> bool {
    if sources.iter().any(|s| ident.matches(s)) {
        return true;
    }
    if let Some(uuid) = cmd_uuid {
        if ident.matches(uuid) {
            return true;
        }
    }
    if let Some(label) = cmd_label {
        if ident.matches(label) {
            return true;
        }
    }
    false
}

fn swap_matches(swaps: &[String], path: &str, ident: &Identifiers) -> bool {
    swaps.iter().any(|s| s == path || ident.matches(s))
}

fn mount_map(mounts: &[MountEntry]) -> HashMap<String, Vec<String>> {
    let mut map: HashMap<String, Vec<String>> = HashMap::new();
    for m in mounts {
        map.entry(m.dev.clone())
            .or_default()
            .push(m.mountpoint.clone());
    }
    for list in map.values_mut() {
        list.sort();
        list.dedup();
    }
    map
}

#[derive(Clone, Debug)]
pub struct MountEntry {
    pub dev: String,
    pub mountpoint: String,
    pub source: String,
    pub fstype: String,
}

fn parse_mountinfo(text: &str) -> Vec<MountEntry> {
    let mut out = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        if fields.len() < 10 {
            continue;
        }
        let Some(sep) = fields.iter().skip(6).position(|f| *f == "-").map(|i| i + 6) else {
            continue;
        };
        if sep + 2 >= fields.len() {
            continue;
        }
        out.push(MountEntry {
            dev: fields[2].into(),
            mountpoint: unescape_mountinfo(fields[4]),
            fstype: fields[sep + 1].into(),
            source: unescape_mountinfo(fields[sep + 2]),
        });
    }
    out
}

fn unescape_mountinfo(s: &str) -> String {
    let mut out = String::new();
    let mut chars = s.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\\' {
            let mut digits = String::new();
            for _ in 0..3 {
                if let Some(d) = chars.peek().copied() {
                    if d.is_ascii_digit() {
                        digits.push(d);
                        chars.next();
                    } else {
                        break;
                    }
                }
            }
            if digits.len() == 3 {
                if let Ok(code) = digits.parse::<u32>() {
                    if let Some(ch) = char::from_u32(code) {
                        out.push(ch);
                        continue;
                    }
                }
            }
            out.push('\\');
            out.push_str(&digits);
        } else {
            out.push(c);
        }
    }
    out
}

fn parse_swaps(text: &str) -> Vec<String> {
    text.lines()
        .skip(1)
        .filter_map(|line| line.split_whitespace().next())
        .map(unescape_mountinfo)
        .filter(|s| !s.is_empty())
        .collect()
}

#[derive(Clone, Debug, Default)]
struct Cmdline {
    uuid: Option<String>,
    label: Option<String>,
}

fn parse_cmdline(text: &str) -> Cmdline {
    let mut out = Cmdline::default();
    for token in text.split_whitespace() {
        let Some((key, value)) = token.split_once('=') else {
            continue;
        };
        match key {
            "archisosearchuuid" => out.uuid = Some(value.to_string()),
            "archisolabel" | "archisosearchlabel" => out.label = Some(value.to_string()),
            _ => {}
        }
    }
    out
}

fn parse_udev(text: &str) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    for line in text.lines() {
        let Some(rest) = line.strip_prefix("E:") else {
            continue;
        };
        let Some((key, value)) = rest.split_once('=') else {
            continue;
        };
        if !key.is_empty() {
            map.insert(key.to_string(), unescape_udev(value));
        }
    }
    map
}

fn unescape_udev(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\'
            && i + 3 < bytes.len()
            && (bytes[i + 1] == b'x' || bytes[i + 1] == b'X')
        {
            if let Some(pair) = std::str::from_utf8(&bytes[i + 2..i + 4]).ok() {
                if let Ok(byte) = u8::from_str_radix(pair, 16) {
                    out.push(byte);
                    i += 4;
                    continue;
                }
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn clean_text(s: &str) -> String {
    s.trim()
        .chars()
        .filter(|c| !c.is_control())
        .collect::<String>()
        .trim()
        .to_string()
}

fn at(root: &Path, rel: &str) -> PathBuf {
    root.join(rel.trim_start_matches('/'))
}

fn read_text(root: &Path, rel: &str) -> Option<String> {
    fs::read_to_string(at(root, rel)).ok()
}

fn read_trim(root: &Path, rel: &str) -> Option<String> {
    read_text(root, rel).map(|s| s.trim().to_string())
}

fn read_udev(root: &Path, dev: &str) -> Option<BTreeMap<String, String>> {
    if dev == "?" {
        return None;
    }
    read_text(root, &format!("run/udev/data/b{dev}")).map(|t| parse_udev(&t))
}

pub fn human_bytes(bytes: u64) -> String {
    const GIB: u64 = 1024 * 1024 * 1024;
    const MIB: u64 = 1024 * 1024;
    if bytes >= GIB && bytes % GIB == 0 {
        format!("{} GiB", bytes / GIB)
    } else if bytes >= GIB {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    } else if bytes >= MIB {
        format!("{} MiB", bytes / MIB)
    } else {
        format!("{bytes} B")
    }
}

pub fn preview_probe() -> ProbeResult {
    let mk = |path: &str,
              name: &str,
              dev: &str,
              size_gib: u64,
              model: &str,
              serial: Option<&str>,
              partitions: Vec<Partition>,
              filesystem: Option<&str>,
              partition_table: Option<&str>,
              boot_medium: bool,
              mountpoints: Vec<String>| {
        let mut disk = Disk {
            identity: DiskIdentity {
                path: path.into(),
                dev: dev.into(),
                size_bytes: size_gib * 1024 * 1024 * 1024,
                model: model.into(),
                serial: serial.map(Into::into),
                wwn: None,
            },
            name: name.into(),
            transport: "virtio".into(),
            removable: false,
            read_only: false,
            partitions,
            mountpoints,
            swap: false,
            filesystem: filesystem.map(Into::into),
            partition_table: partition_table.map(Into::into),
            logical_sector_size: 512,
            physical_sector_size: 512,
            boot_medium,
            unverified: false,
            eligible: false,
            reasons: Vec::new(),
        };
        assess(&mut disk);
        disk
    };
    ProbeResult {
        disks: vec![
            mk(
                "/dev/vda",
                "vda",
                "254:0",
                128,
                "虚拟 SSD",
                Some("MOTE-VDA-001"),
                Vec::new(),
                None,
                None,
                false,
                Vec::new(),
            ),
            mk(
                "/dev/vdb",
                "vdb",
                "254:16",
                512,
                "虚拟 HDD",
                Some("MOTE-VDB-002"),
                vec![Partition {
                    name: "vdb1".into(),
                    path: "/dev/vdb1".into(),
                    number: 1,
                    dev: "254:17".into(),
                    size_bytes: 512 * 1024 * 1024 * 1024,
                    filesystem: Some("ext4".into()),
                    mountpoints: Vec::new(),
                    swap: false,
                    boot_medium: false,
                    start_lba: None,
                    end_lba: None,
                    type_code: None,
                    partuuid: None,
                }],
                Some("ext4"),
                Some("gpt"),
                false,
                Vec::new(),
            ),
            mk(
                "/dev/sda",
                "sda",
                "8:0",
                16,
                "Live USB",
                None,
                Vec::new(),
                Some("iso9660"),
                Some("gpt"),
                true,
                Vec::new(),
            ),
        ],
        arch: "x86_64".into(),
        uefi: true,
        live_medium: Some("/dev/sda".into()),
        error: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static SEQ: AtomicU64 = AtomicU64::new(0);

    struct Fixture {
        root: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let seq = SEQ.fetch_add(1, Ordering::SeqCst);
            let root =
                std::env::temp_dir().join(format!("mote-probe-{}-{seq}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            fs::create_dir_all(root.join("sys/block")).unwrap();
            fs::create_dir_all(root.join("proc")).unwrap();
            fs::create_dir_all(root.join("proc/self")).unwrap();
            fs::create_dir_all(root.join("run/udev/data")).unwrap();
            fs::write(root.join("proc/cmdline"), "").unwrap();
            fs::write(root.join("proc/self/mountinfo"), "").unwrap();
            fs::write(
                root.join("proc/swaps"),
                "Filename Type Size Used Priority\n",
            )
            .unwrap();
            Self { root }
        }
        fn write(&self, rel: &str, value: &str) {
            let path = at(&self.root, rel);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, value).unwrap();
        }
        fn dir(&self, rel: &str) {
            fs::create_dir_all(at(&self.root, rel)).unwrap();
        }
        fn add_disk(&self, name: &str, dev: &str, size_gib: u64, udev: &str) {
            self.dir(&format!("sys/block/{name}/device"));
            self.write(&format!("sys/block/{name}/dev"), &format!("{dev}\n"));
            let sectors = size_gib * 1024 * 1024 * 1024 / 512;
            self.write(&format!("sys/block/{name}/size"), &format!("{sectors}\n"));
            self.write(&format!("sys/block/{name}/device/model"), "Fixture Disk \n");
            self.write(&format!("sys/block/{name}/removable"), "0\n");
            self.write(&format!("sys/block/{name}/ro"), "0\n");
            if !udev.is_empty() {
                self.write(&format!("run/udev/data/b{dev}"), udev);
            }
        }
        fn add_partition(&self, disk: &str, name: &str, dev: &str, number: u32, udev: &str) {
            self.dir(&format!("sys/block/{disk}/{name}"));
            self.write(&format!("sys/block/{disk}/{name}/dev"), &format!("{dev}\n"));
            self.write(
                &format!("sys/block/{disk}/{name}/partition"),
                &format!("{number}\n"),
            );
            self.write(
                &format!("sys/block/{disk}/{name}/size"),
                &format!("{}\n", 1024 * 1024 * 1024 / 512),
            );
            if !udev.is_empty() {
                self.write(&format!("run/udev/data/b{dev}"), udev);
            }
        }
        fn probe(&self) -> ProbeResult {
            probe_with(&self.root, "x86_64", true)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn blank_disk_is_eligible() {
        let f = Fixture::new();
        f.add_disk(
            "vda",
            "254:0",
            128,
            "E:ID_SERIAL=abc123\nE:ID_MODEL=Fixture Disk\n",
        );
        let r = f.probe();
        assert!(r.error.is_none());
        assert_eq!(r.disks.len(), 1);
        let d = &r.disks[0];
        assert!(d.eligible, "{:?}", d.reasons);
        assert_eq!(d.identity.path, "/dev/vda");
        assert_eq!(d.identity.serial.as_deref(), Some("abc123"));
        assert_eq!(d.identity.size_bytes, 128 * 1024 * 1024 * 1024);
    }

    #[test]
    fn partition_observation_fields_come_from_udev_and_geometry() {
        let f = Fixture::new();
        f.add_disk("vda", "254:0", 128, "E:ID_SERIAL=abc\n");
        f.add_partition(
            "vda",
            "vda1",
            "254:1",
            1,
            "E:ID_PART_ENTRY_OFFSET=2048\nE:ID_PART_ENTRY_SIZE=1048576\nE:ID_PART_ENTRY_TYPE=ef00\nE:ID_PART_ENTRY_UUID=11111111-1111-1111-1111-111111111111\n",
        );
        let r = f.probe();
        let p = &r.disks[0].partitions[0];
        assert_eq!(p.start_lba, Some(2048));
        assert_eq!(p.end_lba, Some(2048 + 1048576 - 1));
        assert_eq!(p.type_code.as_deref(), Some("ef00"));
        assert_eq!(
            p.partuuid.as_deref(),
            Some("11111111-1111-1111-1111-111111111111")
        );
    }

    #[test]
    fn sector_sizes_are_read_and_invalid_values_mark_unverified() {
        let f = Fixture::new();
        f.add_disk("vda", "254:0", 128, "E:ID_SERIAL=abc\n");
        f.write("sys/block/vda/queue/logical_block_size", "512\n");
        f.write("sys/block/vda/queue/physical_block_size", "4096\n");
        let r = f.probe();
        assert_eq!(r.disks[0].logical_sector_size, 512);
        assert_eq!(r.disks[0].physical_sector_size, 4096);
        assert!(r.disks[0].eligible);

        let f = Fixture::new();
        f.add_disk("vda", "254:0", 128, "E:ID_SERIAL=abc\n");
        f.write("sys/block/vda/queue/logical_block_size", "4096\n");
        f.write("sys/block/vda/queue/physical_block_size", "4096\n");
        let r = f.probe();
        assert_eq!(r.disks[0].logical_sector_size, 4096);
        assert!(r.disks[0].eligible);

        let f = Fixture::new();
        f.add_disk("vda", "254:0", 128, "E:ID_SERIAL=abc\n");
        f.write("sys/block/vda/queue/logical_block_size", "1024\n");
        let r = f.probe();
        assert!(!r.disks[0].eligible);
    }

    #[test]
    fn missing_udev_is_unknown() {
        let f = Fixture::new();
        f.add_disk("vda", "254:0", 128, "");
        let r = f.probe();
        let d = &r.disks[0];
        assert!(!d.eligible);
        assert!(d.reasons.iter().any(|s| s.contains("状态不明")));
    }

    #[test]
    fn partitioned_and_signed_disk_is_rejected() {
        let f = Fixture::new();
        f.add_disk("vdb", "254:16", 512, "E:ID_PART_TABLE_TYPE=gpt\n");
        f.add_partition(
            "vdb",
            "vdb1",
            "254:17",
            1,
            "E:ID_FS_TYPE=ext4\nE:ID_FS_USAGE=filesystem\n",
        );
        let r = f.probe();
        let d = &r.disks[0];
        assert!(!d.eligible);
        assert!(d.reasons.iter().any(|s| s.contains("已有分区")));
        assert!(d.reasons.iter().any(|s| s.contains("文件系统")));
        assert_eq!(d.partitions.len(), 1);
        assert_eq!(d.partitions[0].path, "/dev/vdb1");
        assert_eq!(d.partitions[0].filesystem.as_deref(), Some("ext4"));
    }

    #[test]
    fn mounted_partition_is_rejected() {
        let f = Fixture::new();
        f.add_disk("vdb", "254:16", 512, "E:ID_PART_TABLE_TYPE=gpt\n");
        f.add_partition("vdb", "vdb1", "254:17", 1, "E:ID_FS_TYPE=ext4\n");
        f.write(
            "proc/self/mountinfo",
            "36 25 254:17 / /mnt rw,relatime - ext4 /dev/vdb1 rw\n",
        );
        let r = f.probe();
        let d = &r.disks[0];
        assert!(!d.eligible);
        assert!(d.reasons.iter().any(|s| s.contains("已挂载")));
        assert_eq!(d.mountpoints, vec!["/mnt".to_string()]);
    }

    #[test]
    fn live_medium_is_excluded_by_mount_and_cmdline() {
        let f = Fixture::new();
        f.add_disk(
            "sdb",
            "8:16",
            16,
            "E:ID_FS_TYPE=iso9660\nE:ID_FS_UUID=ABCD-1234\n",
        );
        f.add_partition(
            "sdb",
            "sdb1",
            "8:17",
            1,
            "E:ID_FS_TYPE=iso9660\nE:ID_FS_UUID=ABCD-1234\n",
        );
        f.write(
            "proc/self/mountinfo",
            "91 25 8:17 / /run/archiso/bootmnt ro - iso9660 /dev/sdb1 ro\n",
        );
        let r = f.probe();
        let d = &r.disks[0];
        assert!(d.boot_medium);
        assert!(d.reasons.iter().any(|s| s == "安装介质"));
        assert_eq!(r.live_medium.as_deref(), Some("/dev/sdb"));

        let f2 = Fixture::new();
        f2.add_disk(
            "vdc",
            "254:32",
            32,
            "E:ID_FS_TYPE=iso9660\nE:ID_FS_UUID=FFFF-AAAA\n",
        );
        f2.write(
            "proc/cmdline",
            "BOOT_IMAGE=/arch/boot/x86_64/vmlinuz archisosearchuuid=FFFF-AAAA\n",
        );
        let r2 = f2.probe();
        assert!(r2.disks[0].boot_medium);
    }

    #[test]
    fn swap_and_small_disks_are_rejected() {
        let f = Fixture::new();
        f.add_disk("vda", "254:0", 128, "E:ID_SERIAL=abc\n");
        f.write(
            "proc/swaps",
            "Filename Type Size Used Priority\n/dev/vda partition 100 0 -2\n",
        );
        let r = f.probe();
        assert!(r.disks[0].reasons.iter().any(|s| s.contains("交换")));

        let f2 = Fixture::new();
        f2.add_disk("vda", "254:0", 8, "E:ID_SERIAL=abc\n");
        let r2 = f2.probe();
        assert!(r2.disks[0].reasons.iter().any(|s| s.contains("容量不足")));
    }

    #[test]
    fn loop_devices_are_hidden() {
        let f = Fixture::new();
        f.add_disk("loop0", "7:0", 64, "E:ID_SERIAL=x\n");
        f.add_disk("vda", "254:0", 64, "E:ID_SERIAL=x\n");
        let r = f.probe();
        assert_eq!(r.disks.len(), 1);
        assert_eq!(r.disks[0].name, "vda");
    }

    #[test]
    fn preview_has_expected_states() {
        let r = preview_probe();
        assert_eq!(r.disks.len(), 3);
        assert!(r.disks[0].eligible);
        assert!(!r.disks[1].eligible);
        assert!(r.disks[2].reasons.iter().any(|s| s == "安装介质"));
    }
}

//! S1a pure storage model: geometry, capacity, policy and plan validation.
//! This module performs no I/O and grants no write authority.
use crate::probe::MIN_DISK_BYTES;
use serde::{Deserialize, Serialize};

pub const STORAGE_PLAN_VERSION: u32 = 1;
pub const GPT_PRIMARY_RESERVED_SECTORS: u64 = 34;
pub const GPT_BACKUP_RESERVED_SECTORS: u64 = 33;
pub const ALIGNMENT_BYTES: u64 = 1024 * 1024;
pub const ESP_BYTES: u64 = 512 * 1024 * 1024;
pub const ROOT_OVERHEAD_PERCENT: u64 = 10;
pub const UPDATE_RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const ESP_REQUIRED_MARGIN_BYTES: u64 = 16 * 1024 * 1024;
pub const EXT4_DEFAULT_BYTES_PER_INODE: u64 = 16_384;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageGeometry {
    pub logical_sector_size: u32,
    pub physical_sector_size: u32,
    pub total_bytes: u64,
}

impl StorageGeometry {
    pub fn validate(&self) -> Result<(), String> {
        if !matches!(self.logical_sector_size, 512 | 4096) {
            return Err("不支持的逻辑扇区大小（仅支持 512 或 4096）".into());
        }
        if !matches!(self.physical_sector_size, 512 | 4096) {
            return Err("不支持的物理扇区大小（仅支持 512 或 4096）".into());
        }
        if self.physical_sector_size < self.logical_sector_size {
            return Err("物理扇区不能小于逻辑扇区".into());
        }
        if self.total_bytes < MIN_DISK_BYTES {
            return Err("目标磁盘容量不足（至少 16 GiB）".into());
        }
        if self.total_bytes % u64::from(self.logical_sector_size) != 0 {
            return Err("目标磁盘容量不是逻辑扇区的整数倍".into());
        }
        self.total_sectors()?;
        Ok(())
    }

    pub fn total_sectors(&self) -> Result<u64, String> {
        let sectors = self.total_bytes / u64::from(self.logical_sector_size);
        if sectors == 0 {
            return Err("目标磁盘扇区数量无效".into());
        }
        Ok(sectors)
    }

    pub fn alignment_sectors(&self) -> Result<u64, String> {
        let align_bytes = ALIGNMENT_BYTES.max(u64::from(self.physical_sector_size));
        let sectors = align_bytes.div_ceil(u64::from(self.logical_sector_size));
        (sectors > 0)
            .then_some(sectors)
            .ok_or_else(|| "分区对齐计算无效".into())
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StorageBudget {
    pub expanded_bytes: u64,
    pub root_required_bytes: u64,
    pub esp_required_bytes: u64,
    pub root_required_inodes: u64,
}

impl StorageBudget {
    pub fn from_expanded(
        expanded_bytes: u64,
        esp_required_bytes: u64,
        root_required_inodes: u64,
    ) -> Self {
        let overhead = expanded_bytes.saturating_mul(ROOT_OVERHEAD_PERCENT) / 100;
        let root_required_bytes = expanded_bytes
            .saturating_add(overhead)
            .saturating_add(UPDATE_RESERVE_BYTES);
        Self {
            expanded_bytes,
            root_required_bytes,
            esp_required_bytes,
            root_required_inodes,
        }
    }

    fn validate(&self) -> Result<(), String> {
        if self.expanded_bytes == 0 {
            return Err("展开系统大小无效".into());
        }
        if self.root_required_bytes < self.expanded_bytes {
            return Err("根分区预算小于展开系统大小".into());
        }
        if self.esp_required_bytes == 0 {
            return Err("ESP 预算无效".into());
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PartitionPlan {
    pub number: u32,
    pub name: String,
    pub type_code: String,
    pub filesystem: String,
    pub start_lba: u64,
    pub end_lba: u64,
    pub size_bytes: u64,
}

impl PartitionPlan {
    pub fn sectors(&self) -> Option<u64> {
        self.end_lba
            .checked_sub(self.start_lba)?
            .checked_add(1)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct StoragePlanV1 {
    pub version: u32,
    pub geometry: StorageGeometry,
    pub total_sectors: u64,
    pub first_usable_lba: u64,
    pub last_usable_lba: u64,
    pub alignment_sectors: u64,
    pub esp: PartitionPlan,
    pub root: PartitionPlan,
    pub budget: StorageBudget,
}

pub fn align_up(value: u64, alignment: u64) -> Result<u64, String> {
    if alignment == 0 {
        return Err("对齐单位无效".into());
    }
    let remainder = value % alignment;
    if remainder == 0 {
        return Ok(value);
    }
    value
        .checked_add(alignment - remainder)
        .ok_or_else(|| "分区对齐计算溢出".into())
}

fn make_partition(
    number: u32,
    name: &str,
    type_code: &str,
    filesystem: &str,
    start_lba: u64,
    end_lba: u64,
    sector_size: u32,
) -> Result<PartitionPlan, String> {
    let sectors = end_lba
        .checked_sub(start_lba)
        .and_then(|s| s.checked_add(1))
        .ok_or_else(|| "分区范围无效".to_string())?;
    let size_bytes = sectors
        .checked_mul(u64::from(sector_size))
        .ok_or_else(|| "分区大小计算溢出".to_string())?;
    Ok(PartitionPlan {
        number,
        name: name.into(),
        type_code: type_code.into(),
        filesystem: filesystem.into(),
        start_lba,
        end_lba,
        size_bytes,
    })
}

pub fn build_plan(
    geometry: StorageGeometry,
    budget: StorageBudget,
) -> Result<StoragePlanV1, String> {
    geometry.validate()?;
    budget.validate()?;
    let sector_size = u64::from(geometry.logical_sector_size);
    let total_sectors = geometry.total_sectors()?;
    let alignment_sectors = geometry.alignment_sectors()?;

    let first_usable_lba = align_up(GPT_PRIMARY_RESERVED_SECTORS, alignment_sectors)?;
    let last_usable_lba = total_sectors
        .checked_sub(
            GPT_BACKUP_RESERVED_SECTORS
                .checked_add(1)
                .ok_or_else(|| "GPT 保留区计算溢出".to_string())?,
        )
        .ok_or_else(|| "磁盘容量不足，无法容纳 GPT 保留区".to_string())?;
    if first_usable_lba > last_usable_lba {
        return Err("磁盘容量不足，无法容纳 GPT 分区".into());
    }

    let esp_exact_sectors = ESP_BYTES.div_ceil(sector_size);
    let esp_sectors = align_up(esp_exact_sectors, alignment_sectors)?;
    let esp_end_lba = first_usable_lba
        .checked_add(
            esp_sectors
                .checked_sub(1)
                .ok_or_else(|| "ESP 大小无效".to_string())?,
        )
        .ok_or_else(|| "ESP 范围计算溢出".to_string())?;
    if esp_end_lba > last_usable_lba {
        return Err("磁盘容量不足，无法容纳 512 MiB ESP".into());
    }
    let root_start_lba = align_up(
        esp_end_lba
            .checked_add(1)
            .ok_or_else(|| "根分区起点计算溢出".to_string())?,
        alignment_sectors,
    )?;
    if root_start_lba > last_usable_lba {
        return Err("磁盘容量不足，无法容纳 ext4 根分区".into());
    }

    let esp = make_partition(
        1,
        "MOTE_ESP",
        "EF00",
        "fat32",
        first_usable_lba,
        esp_end_lba,
        geometry.logical_sector_size,
    )?;
    let root = make_partition(
        2,
        "MOTE_ROOT",
        "8300",
        "ext4",
        root_start_lba,
        last_usable_lba,
        geometry.logical_sector_size,
    )?;

    if esp.size_bytes < ESP_BYTES {
        return Err("ESP 分区小于 512 MiB".into());
    }
    let esp_limit = esp
        .size_bytes
        .checked_sub(ESP_REQUIRED_MARGIN_BYTES)
        .ok_or_else(|| "ESP 分区空间不足".to_string())?;
    if budget.esp_required_bytes > esp_limit {
        return Err(format!(
            "ESP 空间不足：需要 {}，可用上限 {}",
            budget.esp_required_bytes, esp_limit
        ));
    }
    if budget.root_required_bytes > root.size_bytes {
        return Err(format!(
            "根分区空间不足：需要 {}，可用 {}",
            budget.root_required_bytes, root.size_bytes
        ));
    }
    let available_inodes = root.size_bytes / EXT4_DEFAULT_BYTES_PER_INODE;
    if budget.root_required_inodes > available_inodes {
        return Err(format!(
            "ext4 可用 inode 不足：需要 {}，估算可用 {}",
            budget.root_required_inodes, available_inodes
        ));
    }

    Ok(StoragePlanV1 {
        version: STORAGE_PLAN_VERSION,
        geometry,
        total_sectors,
        first_usable_lba,
        last_usable_lba,
        alignment_sectors,
        esp,
        root,
        budget,
    })
}

impl StoragePlanV1 {
    pub fn validate(&self) -> Result<(), String> {
        if self.version != STORAGE_PLAN_VERSION {
            return Err("存储方案版本不受支持".into());
        }
        if self.esp.number != 1
            || self.esp.name != "MOTE_ESP"
            || self.esp.type_code != "EF00"
            || self.esp.filesystem != "fat32"
            || self.root.number != 2
            || self.root.name != "MOTE_ROOT"
            || self.root.type_code != "8300"
            || self.root.filesystem != "ext4"
        {
            return Err("存储方案分区角色或文件系统不受支持".into());
        }
        let expected = build_plan(self.geometry, self.budget.clone())?;
        if expected != *self {
            return Err("存储方案与几何/容量预算重新推导不一致".into());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FirmwareMode {
    Uefi,
    LegacyCsm,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PartitionTableState {
    Empty,
    Gpt,
    Mbr,
    Hybrid,
    Damaged,
    Unknown,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetPolicyInput {
    pub arch: String,
    pub firmware: FirmwareMode,
    pub secure_boot: Option<bool>,
    pub trusted_boot_chain: bool,
    pub blank_evidence: bool,
    pub partition_table: PartitionTableState,
    pub has_filesystem_or_raid_signatures: bool,
    pub read_only: bool,
    pub mounted: bool,
    pub active_swap: bool,
    pub is_live_boot_medium: bool,
    pub source_chain_unknown: bool,
    pub geometry: StorageGeometry,
}

pub fn validate_target_policy(input: &TargetPolicyInput) -> Result<(), String> {
    if input.arch != "x86_64" {
        return Err(format!("仅支持 x86_64，当前为 {}", input.arch));
    }
    match input.firmware {
        FirmwareMode::Uefi => {}
        FirmwareMode::LegacyCsm => return Err("检测到 Legacy/CSM 启动；请重启并选择 UEFI 启动项".into()),
        FirmwareMode::Unknown => return Err("无法确认 UEFI 启动模式".into()),
    }
    match input.secure_boot {
        Some(false) => {}
        Some(true) if input.trusted_boot_chain => {}
        Some(true) => return Err("Secure Boot 已启用但没有已验证的信任链".into()),
        None => return Err("Secure Boot 状态未知，拒绝写入".into()),
    }
    input.geometry.validate()?;
    if !input.blank_evidence {
        return Err("无法证明目标盘为空白盘".into());
    }
    if input.partition_table != PartitionTableState::Empty {
        return Err("目标盘已有分区表或分区表损坏，不自动转换或修复".into());
    }
    if input.has_filesystem_or_raid_signatures {
        return Err("目标盘存在文件系统、LUKS/LVM/RAID 或阵列残留签名，拒绝写入".into());
    }
    if input.read_only {
        return Err("目标盘为只读".into());
    }
    if input.mounted {
        return Err("目标盘或其分区已挂载".into());
    }
    if input.active_swap {
        return Err("目标盘或其分区正在作为 swap 使用".into());
    }
    if input.is_live_boot_medium {
        return Err("目标盘是当前 Live 启动介质".into());
    }
    if input.source_chain_unknown {
        return Err("无法追溯 Live/部署源的全部物理父盘".into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn budget() -> StorageBudget {
        StorageBudget::from_expanded(1, 1, 0)
    }

    fn geometry(bytes: u64, logical: u32, physical: u32) -> StorageGeometry {
        StorageGeometry {
            logical_sector_size: logical,
            physical_sector_size: physical,
            total_bytes: bytes,
        }
    }

    fn valid_policy() -> TargetPolicyInput {
        TargetPolicyInput {
            arch: "x86_64".into(),
            firmware: FirmwareMode::Uefi,
            secure_boot: Some(false),
            trusted_boot_chain: false,
            blank_evidence: true,
            partition_table: PartitionTableState::Empty,
            has_filesystem_or_raid_signatures: false,
            read_only: false,
            mounted: false,
            active_swap: false,
            is_live_boot_medium: false,
            source_chain_unknown: false,
            geometry: geometry(32 * 1024 * 1024 * 1024, 512, 512),
        }
    }

    #[test]
    fn layout_for_512n_512e_and_4kn() {
        let gib16 = 16 * 1024 * 1024 * 1024;
        let n512 = build_plan(geometry(gib16, 512, 512), budget()).unwrap();
        assert_eq!(n512.alignment_sectors, 2048);
        assert_eq!(n512.first_usable_lba, 2048);
        assert_eq!(n512.esp.start_lba, 2048);
        assert_eq!(n512.esp.size_bytes, ESP_BYTES);
        assert_eq!(n512.esp.end_lba, 2048 + 1024 * 1024 - 1);
        assert_eq!(n512.root.start_lba, 2048 + 1024 * 1024);
        assert_eq!(n512.last_usable_lba, gib16 / 512 - 34);
        assert_eq!(n512.root.end_lba, n512.last_usable_lba);
        assert!(n512.esp.end_lba < n512.root.start_lba);
        n512.validate().unwrap();

        let e512 = build_plan(geometry(gib16, 512, 4096), budget()).unwrap();
        assert_eq!(e512.alignment_sectors, 2048);
        assert_eq!(e512.esp.start_lba, n512.esp.start_lba);

        let n4k = build_plan(geometry(gib16, 4096, 4096), budget()).unwrap();
        assert_eq!(n4k.alignment_sectors, 256);
        assert_eq!(n4k.first_usable_lba, 256);
        assert_eq!(n4k.esp.start_lba, 256);
        assert_eq!(n4k.esp.size_bytes, ESP_BYTES);
        assert_eq!(n4k.root.start_lba, 256 + 131072);
        n4k.validate().unwrap();
    }

    #[test]
    fn threshold_sector_and_overflow_boundaries() {
        let gib16 = 16 * 1024 * 1024 * 1024;
        assert!(build_plan(geometry(gib16 - 512, 512, 512), budget()).is_err());
        assert!(build_plan(geometry(gib16, 4096, 4096), budget()).is_ok());
        assert!(build_plan(geometry(u64::MAX, 512, 512), budget()).is_err());
        assert!(align_up(u64::MAX, 2).is_err());
        assert!(build_plan(geometry(gib16, 1024, 1024), budget()).is_err());
        assert!(build_plan(
            geometry(4 * 1024 * 1024 * 1024 * 1024, 512, 512),
            budget()
        )
        .is_ok());
    }

    #[test]
    fn budget_rejects_root_esp_and_inode_shortfalls() {
        let g = geometry(32 * 1024 * 1024 * 1024, 512, 512);
        let mut b = budget();
        b.expanded_bytes = g.total_bytes;
        assert!(build_plan(g, b).is_err());

        let mut b = budget();
        b.esp_required_bytes = ESP_BYTES;
        assert!(build_plan(g, b).is_err());

        let mut b = budget();
        b.root_required_inodes = g.total_bytes / EXT4_DEFAULT_BYTES_PER_INODE;
        assert!(build_plan(g, b).is_err());

        let mut b = budget();
        b.root_required_inodes = 0;
        assert!(build_plan(g, b).is_ok());
        assert!(build_plan(g, StorageBudget::default()).is_err());
    }

    #[test]
    fn forged_or_unknown_storage_plans_are_rejected() {
        let g = geometry(32 * 1024 * 1024 * 1024, 512, 512);
        let plan = build_plan(g, budget()).unwrap();
        for mutate in [
            |p: &mut StoragePlanV1| p.esp.start_lba += 1,
            |p: &mut StoragePlanV1| p.root.end_lba -= 1,
            |p: &mut StoragePlanV1| p.total_sectors += 1,
            |p: &mut StoragePlanV1| p.alignment_sectors = 1,
            |p: &mut StoragePlanV1| p.version = 2,
            |p: &mut StoragePlanV1| p.esp.filesystem = "exfat".into(),
            |p: &mut StoragePlanV1| p.root.filesystem = "btrfs".into(),
            |p: &mut StoragePlanV1| p.esp.size_bytes += 512,
            |p: &mut StoragePlanV1| p.budget.esp_required_bytes = ESP_BYTES,
        ] {
            let mut forged = plan.clone();
            mutate(&mut forged);
            assert!(forged.validate().is_err(), "{forged:?}");
        }
        let mut value = serde_json::to_value(&plan).unwrap();
        value["extra"] = serde_json::json!(1);
        assert!(serde_json::from_value::<StoragePlanV1>(value).is_err());
    }

    #[test]
    fn firmware_secure_boot_and_nonblank_policy_rejections() {
        assert!(validate_target_policy(&valid_policy()).is_ok());
        for mutate in [
            |p: &mut TargetPolicyInput| p.arch = "aarch64".into(),
            |p: &mut TargetPolicyInput| p.firmware = FirmwareMode::LegacyCsm,
            |p: &mut TargetPolicyInput| p.firmware = FirmwareMode::Unknown,
            |p: &mut TargetPolicyInput| p.secure_boot = None,
            |p: &mut TargetPolicyInput| p.secure_boot = Some(true),
            |p: &mut TargetPolicyInput| p.blank_evidence = false,
            |p: &mut TargetPolicyInput| p.partition_table = PartitionTableState::Gpt,
            |p: &mut TargetPolicyInput| p.partition_table = PartitionTableState::Mbr,
            |p: &mut TargetPolicyInput| p.partition_table = PartitionTableState::Damaged,
            |p: &mut TargetPolicyInput| p.has_filesystem_or_raid_signatures = true,
            |p: &mut TargetPolicyInput| p.read_only = true,
            |p: &mut TargetPolicyInput| p.mounted = true,
            |p: &mut TargetPolicyInput| p.active_swap = true,
            |p: &mut TargetPolicyInput| p.is_live_boot_medium = true,
            |p: &mut TargetPolicyInput| p.source_chain_unknown = true,
            |p: &mut TargetPolicyInput| p.geometry.total_bytes = 1024,
        ] {
            let mut input = valid_policy();
            mutate(&mut input);
            assert!(validate_target_policy(&input).is_err(), "{input:?}");
        }
        let mut trusted = valid_policy();
        trusted.secure_boot = Some(true);
        trusted.trusted_boot_chain = true;
        assert!(validate_target_policy(&trusted).is_ok());
    }
}

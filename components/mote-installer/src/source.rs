use ring::digest::{Context, SHA256};
use serde::{Deserialize, Serialize};
use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

pub const MANIFEST_FILE: &str = "manifest.json";
pub const SIGNATURE_FILE: &str = "manifest.json.sig";
pub const FORMAT_VERSION: u32 = 1;
pub const MAX_MANIFEST_BYTES: u64 = 1024 * 1024;
pub const LIVE_SOURCE_DIR: &str = "/opt/mote/source";
pub const LIVE_TRUSTED_KEYRING: &str = "/usr/share/mote/offline-keyring.gpg";
pub const ESP_BYTES: u64 = 512 * 1024 * 1024;
pub const UPDATE_RESERVE_BYTES: u64 = 2 * 1024 * 1024 * 1024;
pub const EXPANDED_OVERHEAD_PERCENT: u64 = 10;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OfflineManifest {
    pub format_version: u32,
    pub version: String,
    pub arch: String,
    pub image: String,
    pub image_sha256: String,
    pub image_size: u64,
    pub expanded_size: u64,
    pub file_count: u64,
    pub kernel: String,
    pub packages: Vec<ManifestPackage>,
    #[serde(default)]
    pub local_packages: Vec<ManifestPackage>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManifestPackage {
    pub name: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceBinding {
    pub manifest_sha256: String,
    pub format_version: u32,
    pub version: String,
    pub arch: String,
    pub image: String,
    pub image_sha256: String,
    pub image_size: u64,
    pub expanded_size: u64,
}

impl SourceBinding {
    pub fn validate(&self) -> Result<(), String> {
        if !valid_sha256(&self.manifest_sha256) {
            return Err("离线来源清单摘要不合法".into());
        }
        validate_common(
            self.format_version,
            &self.version,
            &self.arch,
            &self.image,
            &self.image_sha256,
            self.image_size,
            self.expanded_size,
        )
    }
}

pub fn binding_from_manifest(
    manifest_bytes: &[u8],
) -> Result<(SourceBinding, OfflineManifest), String> {
    let manifest: OfflineManifest =
        serde_json::from_slice(manifest_bytes).map_err(|_| "离线来源清单格式无效".to_string())?;
    manifest.validate()?;
    let binding = SourceBinding {
        manifest_sha256: sha256_hex(manifest_bytes),
        format_version: manifest.format_version,
        version: manifest.version.clone(),
        arch: manifest.arch.clone(),
        image: manifest.image.clone(),
        image_sha256: manifest.image_sha256.clone(),
        image_size: manifest.image_size,
        expanded_size: manifest.expanded_size,
    };
    Ok((binding, manifest))
}

impl OfflineManifest {
    pub fn contains_package(&self, name: &str) -> bool {
        self.packages
            .iter()
            .chain(self.local_packages.iter())
            .any(|package| package.name == name)
    }

    pub fn validate(&self) -> Result<(), String> {
        validate_common(
            self.format_version,
            &self.version,
            &self.arch,
            &self.image,
            &self.image_sha256,
            self.image_size,
            self.expanded_size,
        )?;
        if self.file_count == 0 {
            return Err("离线清单文件数量无效".into());
        }
        if !valid_text(&self.kernel, 128) {
            return Err("离线清单内核信息不合法".into());
        }
        if self.packages.is_empty() {
            return Err("离线清单缺少软件包表".into());
        }
        let mut names = std::collections::BTreeSet::new();
        for package in self.packages.iter().chain(self.local_packages.iter()) {
            if !valid_name(&package.name) || !valid_text(&package.version, 128) {
                return Err("离线清单软件包条目不合法".into());
            }
            if !names.insert(package.name.as_str()) {
                return Err("离线清单包含重复软件包".into());
            }
        }
        Ok(())
    }
}

fn validate_common(
    format_version: u32,
    version: &str,
    arch: &str,
    image: &str,
    image_sha256: &str,
    image_size: u64,
    expanded_size: u64,
) -> Result<(), String> {
    if format_version != FORMAT_VERSION {
        return Err("离线镜像格式版本不受支持".into());
    }
    if arch != "x86_64" {
        return Err("离线镜像架构不受支持".into());
    }
    if !valid_version(version) {
        return Err("离线镜像版本标识不合法".into());
    }
    if !valid_image_filename(image) {
        return Err("离线镜像文件名不合法".into());
    }
    if !valid_sha256(image_sha256) {
        return Err("离线镜像摘要不合法".into());
    }
    if image_size == 0 || expanded_size == 0 {
        return Err("离线镜像大小无效".into());
    }
    Ok(())
}

pub fn valid_version(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        && value != "."
        && value != ".."
}

pub fn valid_image_filename(value: &str) -> bool {
    (1..=160).contains(&value.len())
        && value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_' | b'+'))
        && value != "."
        && value != ".."
        && !value.starts_with('.')
}

pub fn valid_name(value: &str) -> bool {
    (1..=64).contains(&value.len())
        && value.bytes().all(|b| {
            b.is_ascii_lowercase()
                || b.is_ascii_digit()
                || matches!(b, b'@' | b'.' | b'_' | b'+' | b'-')
        })
        && value.starts_with(|c: char| c.is_ascii_alphanumeric())
}

fn valid_text(value: &str, max: usize) -> bool {
    !value.is_empty() && value.len() <= max && !value.chars().any(|c| c.is_control())
}

pub fn valid_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
}

pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&ring::digest::digest(&SHA256, bytes).as_ref())
}

fn hex(bytes: &[u8]) -> String {
    const DIGITS: &[u8; 16] = b"0123456789abcdef";
    let mut out = String::with_capacity(bytes.len() * 2);
    for byte in bytes {
        out.push(DIGITS[(byte >> 4) as usize] as char);
        out.push(DIGITS[(byte & 0xf) as usize] as char);
    }
    out
}

pub fn sha256_file(path: &Path) -> Result<(String, u64), String> {
    let mut file = File::open(path).map_err(|err| format!("无法读取离线镜像：{err}"))?;
    let mut context = Context::new(&SHA256);
    let mut buffer = vec![0u8; 256 * 1024];
    let mut total = 0u64;
    loop {
        let read = file
            .read(&mut buffer)
            .map_err(|err| format!("读取离线镜像失败：{err}"))?;
        if read == 0 {
            break;
        }
        total = total
            .checked_add(read as u64)
            .ok_or_else(|| "离线镜像大小溢出".to_string())?;
        context.update(&buffer[..read]);
    }
    Ok((hex(context.finish().as_ref()), total))
}

pub fn inspect_source_with(
    source_dir: &Path,
    verify_signature: impl Fn(&[u8], &[u8]) -> Result<(), String>,
) -> Result<(SourceBinding, OfflineManifest), String> {
    let manifest_path = source_dir.join(MANIFEST_FILE);
    let metadata =
        fs::symlink_metadata(&manifest_path).map_err(|_| "找不到离线来源清单".to_string())?;
    if !metadata.file_type().is_file() || metadata.len() == 0 || metadata.len() > MAX_MANIFEST_BYTES
    {
        return Err("离线来源清单文件类型或大小不合法".into());
    }
    let manifest_bytes =
        fs::read(&manifest_path).map_err(|_| "无法读取离线来源清单".to_string())?;
    let (binding, _) = binding_from_manifest(&manifest_bytes)?;
    let manifest = verify_source_with(source_dir, &binding, verify_signature)?;
    Ok((binding, manifest))
}

fn verify_source_binding_with(
    source_dir: &Path,
    binding: &SourceBinding,
    verify_signature: impl Fn(&[u8], &[u8]) -> Result<(), String>,
) -> Result<(OfflineManifest, PathBuf), String> {
    binding.validate()?;
    let manifest_path = source_dir.join(MANIFEST_FILE);
    let metadata =
        fs::symlink_metadata(&manifest_path).map_err(|_| "找不到离线来源清单".to_string())?;
    if !metadata.file_type().is_file() || metadata.len() == 0 || metadata.len() > MAX_MANIFEST_BYTES
    {
        return Err("离线来源清单文件类型或大小不合法".into());
    }
    let manifest_bytes =
        fs::read(&manifest_path).map_err(|_| "无法读取离线来源清单".to_string())?;
    if sha256_hex(&manifest_bytes) != binding.manifest_sha256 {
        return Err("离线来源清单摘要与方案不一致".into());
    }
    let manifest: OfflineManifest =
        serde_json::from_slice(&manifest_bytes).map_err(|_| "离线来源清单格式无效".to_string())?;
    manifest.validate()?;
    if manifest.format_version != binding.format_version
        || manifest.version != binding.version
        || manifest.arch != binding.arch
        || manifest.image != binding.image
        || manifest.image_sha256 != binding.image_sha256
        || manifest.image_size != binding.image_size
        || manifest.expanded_size != binding.expanded_size
    {
        return Err("离线来源清单与方案绑定不一致".into());
    }
    let signature_path = source_dir.join(SIGNATURE_FILE);
    let signature_meta =
        fs::symlink_metadata(&signature_path).map_err(|_| "找不到离线来源清单签名".to_string())?;
    if !signature_meta.file_type().is_file()
        || signature_meta.len() == 0
        || signature_meta.len() > 64 * 1024
    {
        return Err("离线来源清单签名文件类型或大小不合法".into());
    }
    let signature =
        fs::read(&signature_path).map_err(|_| "无法读取离线来源清单签名".to_string())?;
    verify_signature(&manifest_bytes, &signature)
        .map_err(|err| format!("离线来源清单签名验证失败：{err}"))?;
    let image_path = source_dir.join(&manifest.image);
    let image_meta =
        fs::symlink_metadata(&image_path).map_err(|_| "找不到离线系统镜像".to_string())?;
    if !image_meta.file_type().is_file() || image_meta.len() != binding.image_size {
        return Err("离线系统镜像类型或大小与清单不一致".into());
    }
    Ok((manifest, image_path))
}

/// Verify manifest signature, binding and image metadata without reading the
/// full image payload. Callers that write to disk must still call
/// `verify_source_with` immediately before the first write.
pub fn verify_source_manifest_with(
    source_dir: &Path,
    binding: &SourceBinding,
    verify_signature: impl Fn(&[u8], &[u8]) -> Result<(), String>,
) -> Result<OfflineManifest, String> {
    let (manifest, _) = verify_source_binding_with(source_dir, binding, verify_signature)?;
    Ok(manifest)
}

pub fn verify_source_with(
    source_dir: &Path,
    binding: &SourceBinding,
    verify_signature: impl Fn(&[u8], &[u8]) -> Result<(), String>,
) -> Result<OfflineManifest, String> {
    let (manifest, image_path) = verify_source_binding_with(source_dir, binding, verify_signature)?;
    let (image_sha256, image_size) = sha256_file(&image_path)?;
    if image_size != binding.image_size || image_sha256 != binding.image_sha256 {
        return Err("离线系统镜像摘要不匹配（介质损坏或被篡改）".into());
    }
    Ok(manifest)
}

pub fn required_capacity(expanded_size: u64) -> u64 {
    let overhead = expanded_size.saturating_mul(EXPANDED_OVERHEAD_PERCENT) / 100;
    expanded_size
        .saturating_add(overhead)
        .saturating_add(ESP_BYTES)
        .saturating_add(UPDATE_RESERVE_BYTES)
}

pub fn verify_capacity(manifest: &OfflineManifest, disk_bytes: u64) -> Result<(), String> {
    let required = required_capacity(manifest.expanded_size);
    if disk_bytes < required {
        return Err(format!(
            "目标磁盘容量不足：展开系统与更新余量至少需要 {}，当前为 {}",
            crate::probe::human_bytes(required),
            crate::probe::human_bytes(disk_bytes)
        ));
    }
    Ok(())
}

pub fn verify_signature_gpgv(
    keyring: &Path,
    manifest: &[u8],
    signature: &[u8],
) -> Result<(), String> {
    if manifest.is_empty() || signature.is_empty() {
        return Err("待验证的清单或签名数据为空".into());
    }
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let dir = std::env::temp_dir().join(format!("mote-gpgv-{}-{nanos}", std::process::id()));
    let create = || -> Result<(), String> {
        fs::DirBuilder::new()
            .mode(0o700)
            .create(&dir)
            .map_err(|err| format!("无法创建签名校验临时目录：{err}"))?;
        let manifest_path = dir.join("manifest.json");
        let sig_path = dir.join("manifest.json.sig");
        for (path, data) in [(&manifest_path, manifest), (&sig_path, signature)] {
            let mut opts = OpenOptions::new();
            opts.write(true).create_new(true).mode(0o600);
            let mut file = opts
                .open(path)
                .map_err(|err| format!("无法写入签名校验临时文件：{err}"))?;
            file.write_all(data)
                .and_then(|_| file.sync_all())
                .map_err(|err| format!("无法写入签名校验临时文件：{err}"))?;
        }
        let output = Command::new("gpgv")
            .arg("--homedir")
            .arg(&dir)
            .arg("--keyring")
            .arg(keyring)
            .arg(&sig_path)
            .arg(&manifest_path)
            .env("LC_ALL", "C")
            .stdin(Stdio::null())
            .output()
            .map_err(|err| format!("无法运行 gpgv：{err}"))?;
        if output.status.success() {
            Ok(())
        } else {
            let mut tail = String::from_utf8_lossy(&output.stderr).into_owned();
            if tail.len() > 600 {
                tail = tail
                    .chars()
                    .rev()
                    .take(600)
                    .collect::<String>()
                    .chars()
                    .rev()
                    .collect();
            }
            Err(format!("gpgv 拒绝离线清单签名：{}", tail.trim()))
        }
    };
    let result = create();
    let _ = fs::remove_dir_all(&dir);
    result
}

#[cfg(test)]
pub(crate) mod test_support {
    use super::*;
    use std::fs;
    use std::path::PathBuf;

    pub struct Fixture {
        pub dir: PathBuf,
        pub binding: SourceBinding,
        pub manifest: OfflineManifest,
    }

    pub fn temp_dir(tag: &str) -> PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "mote-installer-{tag}-{}-{nanos}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    pub fn binding_for_tests() -> SourceBinding {
        SourceBinding {
            manifest_sha256: "a".repeat(64),
            format_version: FORMAT_VERSION,
            version: "2026.12.18-preview.1".into(),
            arch: "x86_64".into(),
            image: "root.squashfs".into(),
            image_sha256: "b".repeat(64),
            image_size: 1,
            expanded_size: 1,
        }
    }

    pub fn fixture(tag: &str, expanded_size: u64) -> Fixture {
        let dir = temp_dir(tag);
        let image = b"offline-root-image-bytes".to_vec();
        let image_sha256 = sha256_hex(&image);
        let manifest = OfflineManifest {
            format_version: FORMAT_VERSION,
            version: "2026.12.18-preview.1".into(),
            arch: "x86_64".into(),
            image: "root.squashfs".into(),
            image_sha256,
            image_size: image.len() as u64,
            expanded_size,
            file_count: 42,
            kernel: "7.3.9-arch1-1".into(),
            packages: vec![ManifestPackage {
                name: "mote-desktop".into(),
                version: "0.1.0-1".into(),
            }],
            local_packages: Vec::new(),
        };
        let manifest_bytes = serde_json::to_vec(&manifest).unwrap();
        fs::write(dir.join(MANIFEST_FILE), &manifest_bytes).unwrap();
        fs::write(dir.join(SIGNATURE_FILE), b"valid-signature").unwrap();
        fs::write(dir.join(&manifest.image), &image).unwrap();
        let (binding, _) = binding_from_manifest(&manifest_bytes).unwrap();
        Fixture {
            dir,
            binding,
            manifest,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::test_support::fixture;
    use super::*;
    use std::fs;

    fn accept(_: &[u8], sig: &[u8]) -> Result<(), String> {
        if sig == b"valid-signature" {
            Ok(())
        } else {
            Err("未知签名".into())
        }
    }

    #[test]
    fn manifest_and_binding_validate_and_reject_fields() {
        let fx = fixture("manifest", 4 * 1024 * 1024 * 1024);
        assert!(fx.binding.validate().is_ok());
        assert!(fx.manifest.validate().is_ok());
        let mut bad = fx.manifest.clone();
        bad.format_version = 2;
        assert!(bad.validate().is_err());
        bad = fx.manifest.clone();
        bad.arch = "aarch64".into();
        assert!(bad.validate().is_err());
        bad = fx.manifest.clone();
        bad.image = "../root.squashfs".into();
        assert!(bad.validate().is_err());
        bad = fx.manifest.clone();
        bad.packages.push(bad.packages[0].clone());
        assert!(bad.validate().is_err());
        let mut binding = fx.binding.clone();
        binding.manifest_sha256 = "abc".into();
        assert!(binding.validate().is_err());
    }

    #[test]
    fn manifest_rejects_unknown_json_fields() {
        let fx = fixture("unknown", 4 * 1024 * 1024 * 1024);
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(fx.dir.join(MANIFEST_FILE)).unwrap()).unwrap();
        value["unexpected"] = serde_json::json!(true);
        let bytes = serde_json::to_vec(&value).unwrap();
        assert!(serde_json::from_slice::<OfflineManifest>(&bytes).is_err());
    }

    #[test]
    fn verifies_source_and_rejects_corruption() {
        let fx = fixture("verify", 4 * 1024 * 1024 * 1024);
        let manifest = verify_source_with(&fx.dir, &fx.binding, accept).unwrap();
        assert_eq!(manifest, fx.manifest);

        let mut wrong_digest = fx.binding.clone();
        wrong_digest.manifest_sha256 = "0".repeat(64);
        assert!(verify_source_with(&fx.dir, &wrong_digest, accept).is_err());

        let mut wrong_version = fx.binding.clone();
        wrong_version.version = "other".into();
        assert!(verify_source_with(&fx.dir, &wrong_version, accept).is_err());

        assert!(
            verify_source_with(&fx.dir, &fx.binding, |_, _| Err("signature bad".into())).is_err()
        );

        let image_path = fx.dir.join(&fx.manifest.image);
        let mut image = fs::read(&image_path).unwrap();
        image[0] ^= 0xff;
        fs::write(&image_path, &image).unwrap();
        assert!(verify_source_manifest_with(&fx.dir, &fx.binding, accept).is_ok());
        assert!(verify_source_with(&fx.dir, &fx.binding, accept).is_err());
    }

    #[test]
    fn rejects_missing_or_symlink_source_files() {
        let fx = fixture("symlink", 4 * 1024 * 1024 * 1024);
        let real = fx.dir.join("real-image");
        fs::rename(fx.dir.join(&fx.manifest.image), &real).unwrap();
        std::os::unix::fs::symlink(&real, fx.dir.join(&fx.manifest.image)).unwrap();
        assert!(verify_source_with(&fx.dir, &fx.binding, accept).is_err());
        let fx = fixture("missing-sig", 4 * 1024 * 1024 * 1024);
        fs::remove_file(fx.dir.join(SIGNATURE_FILE)).unwrap();
        assert!(verify_source_with(&fx.dir, &fx.binding, accept).is_err());
        let fx = fixture("missing", 4 * 1024 * 1024 * 1024);
        fs::remove_file(fx.dir.join(&fx.manifest.image)).unwrap();
        assert!(verify_source_with(&fx.dir, &fx.binding, accept).is_err());
    }

    #[test]
    fn sha256_matches_known_vector() {
        assert_eq!(
            sha256_hex(b"abc"),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
    }

    #[test]
    fn capacity_includes_expanded_esp_and_update_margin() {
        let fx = fixture("capacity", 4 * 1024 * 1024 * 1024);
        let required = required_capacity(fx.manifest.expanded_size);
        assert!(required > 4 * 1024 * 1024 * 1024 + ESP_BYTES + UPDATE_RESERVE_BYTES);
        assert!(verify_capacity(&fx.manifest, 128 * 1024 * 1024 * 1024).is_ok());
        assert!(verify_capacity(&fx.manifest, required - 1).is_err());
    }
}

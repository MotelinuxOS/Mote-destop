use crate::exec;
use crate::plan::{Backend, InstallPlan};
use crate::probe::{Disk, ProbeResult};
use crate::source::{self, OfflineManifest};
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

pub trait InstallWriter {
    fn begin(&mut self, plan: &InstallPlan) -> Result<(), String>;
    fn finish(&mut self, plan: &InstallPlan) -> Result<(), String>;
}

#[derive(Clone, Debug)]
pub struct SessionLog {
    path: PathBuf,
}

impl SessionLog {
    pub fn new(path: impl Into<PathBuf>) -> Self {
        Self { path: path.into() }
    }

    pub fn authorize(&self, session_id: &str) -> Result<(), String> {
        if !crate::plan::valid_session_id(session_id) {
            return Err("安装会话标识不合法".into());
        }
        let existing = fs::read_to_string(&self.path).unwrap_or_default();
        if existing.lines().any(|line| line.trim() == session_id) {
            return Err("安装确认已使用，拒绝重放".into());
        }
        if let Some(parent) = self.path.parent() {
            fs::create_dir_all(parent).map_err(|err| format!("无法创建会话记录目录：{err}"))?;
        }
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .mode(0o600)
            .open(&self.path)
            .map_err(|err| format!("无法记录安装会话：{err}"))?;
        writeln!(file, "{session_id}").map_err(|err| format!("无法记录安装会话：{err}"))?;
        file.sync_all()
            .map_err(|err| format!("无法保存安装会话记录：{err}"))?;
        Ok(())
    }
}

pub struct Prepared {
    pub disk: Disk,
    pub manifest: Option<OfflineManifest>,
}

pub fn prepare(
    plan: &InstallPlan,
    probe: &ProbeResult,
    source_dir: &Path,
    verify_signature: impl Fn(&[u8], &[u8]) -> Result<(), String>,
) -> Result<Prepared, String> {
    plan.validate()?;
    let disk = exec::verify_against_probe(plan, probe)?;
    let manifest = match plan.backend {
        Backend::Offline => {
            let binding = plan
                .source
                .as_ref()
                .ok_or_else(|| "离线安装方案缺少来源绑定".to_string())?;
            let manifest = source::verify_source_with(source_dir, binding, verify_signature)?;
            source::verify_capacity(&manifest, disk.identity.size_bytes)?;
            Some(manifest)
        }
        Backend::Online => None,
    };
    Ok(Prepared { disk, manifest })
}

pub fn execute(
    plan: &InstallPlan,
    probe: &ProbeResult,
    source_dir: &Path,
    verify_signature: impl Fn(&[u8], &[u8]) -> Result<(), String>,
    sessions: &SessionLog,
    writer: &mut dyn InstallWriter,
) -> Result<(), String> {
    let _prepared = prepare(plan, probe, source_dir, verify_signature)?;
    sessions.authorize(&plan.session_id)?;
    writer.begin(plan)?;
    writer.finish(plan)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::plan::{Backend, ExecEvent, PLAN_VERSION};
    use crate::probe::preview_probe;
    use crate::source::test_support::{self, fixture};
    use crate::source::SourceBinding;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[derive(Default)]
    struct CountingWriter {
        begun: usize,
        finished: usize,
    }

    impl InstallWriter for CountingWriter {
        fn begin(&mut self, _: &InstallPlan) -> Result<(), String> {
            self.begun += 1;
            Ok(())
        }

        fn finish(&mut self, _: &InstallPlan) -> Result<(), String> {
            self.finished += 1;
            Ok(())
        }
    }

    fn accept(_: &[u8], sig: &[u8]) -> Result<(), String> {
        if sig == b"valid-signature" {
            Ok(())
        } else {
            Err("未知签名".into())
        }
    }

    fn offline_plan(binding: SourceBinding) -> InstallPlan {
        InstallPlan {
            version: PLAN_VERSION,
            backend: Backend::Offline,
            session_id: "0123456789abcdef".into(),
            source: Some(binding),
            disk: preview_probe().disks[0].identity.clone(),
            timezone: "Asia/Shanghai".into(),
            locale: "zh_CN.UTF-8".into(),
            keymap: "us".into(),
            hostname: "mote".into(),
            user: "mote".into(),
            software: vec!["foot".into()],
            esp_mib: crate::plan::ESP_MIB,
            root_fs: crate::plan::ROOT_FS.into(),
            bootloader: crate::plan::BOOTLOADER.into(),
            boot_mode: crate::plan::BOOT_MODE.into(),
        }
    }

    fn run(
        plan: &InstallPlan,
        probe: &ProbeResult,
        dir: &Path,
        sessions: &SessionLog,
        writer: &mut CountingWriter,
    ) -> Result<(), String> {
        execute(plan, probe, dir, accept, sessions, writer)
    }

    static SEQ: AtomicUsize = AtomicUsize::new(0);
    fn session_log(tag: &str) -> (SessionLog, PathBuf) {
        let path = test_support::temp_dir(tag).join("sessions");
        let _ = SEQ.fetch_add(1, Ordering::Relaxed);
        (SessionLog::new(&path), path)
    }

    #[test]
    fn valid_offline_plan_writes_only_after_all_checks() {
        let fx = fixture("tx-ok", 4 * 1024 * 1024 * 1024);
        let plan = offline_plan(fx.binding.clone());
        let probe = preview_probe();
        let (sessions, _log) = session_log("tx-ok");
        let mut writer = CountingWriter::default();
        run(&plan, &probe, &fx.dir, &sessions, &mut writer).unwrap();
        assert_eq!((writer.begun, writer.finished), (1, 1));
    }

    #[test]
    fn rejects_corrupt_source_without_writing() {
        let fx = fixture("tx-corrupt", 4 * 1024 * 1024 * 1024);
        let plan = offline_plan(fx.binding.clone());
        let probe = preview_probe();
        let image_path = fx.dir.join(&fx.manifest.image);
        let mut image = fs::read(&image_path).unwrap();
        image[0] ^= 0xff;
        fs::write(&image_path, &image).unwrap();
        let (sessions, _log) = session_log("tx-corrupt");
        let mut writer = CountingWriter::default();
        let err = run(&plan, &probe, &fx.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("摘要")); 
        assert_eq!(writer.begun, 0);

        let fx = fixture("tx-unsigned", 4 * 1024 * 1024 * 1024);
        fs::write(fx.dir.join(source::SIGNATURE_FILE), b"bad-signature").unwrap();
        let plan = offline_plan(fx.binding.clone());
        let mut writer = CountingWriter::default();
        let err = run(&plan, &probe, &fx.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("签名"));
        assert_eq!(writer.begun, 0);
    }

    #[test]
    fn rejects_changed_source_and_old_plan_without_writing() {
        let fx = fixture("tx-source", 4 * 1024 * 1024 * 1024);
        let mut plan = offline_plan(fx.binding.clone());
        plan.source.as_mut().unwrap().version = "tampered".into();
        assert!(plan.validate().is_ok());
        let probe = preview_probe();
        let (sessions, _log) = session_log("tx-source");
        let mut writer = CountingWriter::default();
        let err = run(&plan, &probe, &fx.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("绑定") || err.contains("版本"));
        assert_eq!(writer.begun, 0);

        let mut old_plan = offline_plan(fx.binding.clone());
        old_plan.version = 2;
        let mut writer = CountingWriter::default();
        let err = run(&old_plan, &probe, &fx.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("版本"));
        assert_eq!(writer.begun, 0);

        let mut json = serde_json::to_value(offline_plan(fx.binding.clone())).unwrap();
        json["backend"] = serde_json::json!("offline-fast");
        assert!(serde_json::from_value::<InstallPlan>(json).is_err());
    }

    #[test]
    fn rejects_device_changes_and_capacity_shortfall_without_writing() {
        let fx = fixture("tx-device", 4 * 1024 * 1024 * 1024);
        let plan = offline_plan(fx.binding.clone());
        let probe = preview_probe();
        let (sessions, _log) = session_log("tx-device");

        let mut changed = probe.clone();
        changed.disks[0].identity.serial = Some("OTHER".into());
        let mut writer = CountingWriter::default();
        let err = run(&plan, &changed, &fx.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("标识"));
        assert_eq!(writer.begun, 0);

        let mut mounted = probe.clone();
        mounted.disks[0].eligible = false;
        mounted.disks[0].reasons = vec!["已挂载".into()];
        let mut writer = CountingWriter::default();
        let err = run(&plan, &mounted, &fx.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("已挂载"));
        assert_eq!(writer.begun, 0);

        let huge = fixture("tx-capacity", 200 * 1024 * 1024 * 1024 * 1024);
        let huge_plan = offline_plan(huge.binding.clone());
        let mut writer = CountingWriter::default();
        let err = run(&huge_plan, &probe, &huge.dir, &sessions, &mut writer).unwrap_err();
        assert!(err.contains("容量"));
        assert_eq!(writer.begun, 0);
    }

    #[test]
    fn rejects_replayed_session_without_writing() {
        let fx = fixture("tx-replay", 4 * 1024 * 1024 * 1024);
        let plan = offline_plan(fx.binding.clone());
        let probe = preview_probe();
        let (sessions, _log) = session_log("tx-replay");
        let mut writer = CountingWriter::default();
        run(&plan, &probe, &fx.dir, &sessions, &mut writer).unwrap();
        let mut replay_writer = CountingWriter::default();
        let err = run(&plan, &probe, &fx.dir, &sessions, &mut replay_writer).unwrap_err();
        assert!(err.contains("重放"));
        assert_eq!(replay_writer.begun, 0);
    }

    #[test]
    fn online_plan_does_not_require_offline_source() {
        let mut plan = offline_plan(crate::source::test_support::binding_for_tests());
        plan.backend = Backend::Online;
        plan.source = None;
        let probe = preview_probe();
        let dir = test_support::temp_dir("tx-online");
        let (sessions, _log) = session_log("tx-online");
        let mut writer = CountingWriter::default();
        run(&plan, &probe, &dir, &sessions, &mut writer).unwrap();
        assert_eq!((writer.begun, writer.finished), (1, 1));
    }

    #[test]
    fn events_still_serialize() {
        let line = ExecEvent::Done.to_line();
        assert!(line.contains("done"));
    }
}

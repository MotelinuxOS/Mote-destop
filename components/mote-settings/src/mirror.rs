use std::collections::BTreeSet;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

pub const MIRRORLIST_PATH: &str = "/etc/pacman.d/mirrorlist";
pub const CANDIDATES_PATH: &str = "/usr/share/mote/config/mirror-candidates/arch.mirrorlist";
const MAX_SELECT_MIRRORS: usize = 8;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorCandidate {
    pub template: String,
    pub probe_url: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MirrorSelection {
    pub text: String,
    pub reachable: usize,
    pub total: usize,
    pub chosen: Option<String>,
    pub ranked: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectReport {
    pub changed: bool,
    pub dry_run: bool,
    pub source: String,
    pub total: usize,
    pub reachable: usize,
    pub chosen: Option<String>,
    pub servers: Vec<String>,
    pub wrote: Vec<String>,
    pub warnings: Vec<String>,
}

pub fn parse_candidates(text: &str) -> Vec<MirrorCandidate> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        if !key.trim().eq_ignore_ascii_case("server") {
            continue;
        }
        let value = value.trim();
        if !(value.starts_with("https://") || value.starts_with("http://")) {
            continue;
        }
        let url = value.replace("$repo", "core").replace("$arch", "x86_64");
        if url.contains('$') || url.contains(char::is_whitespace) {
            continue;
        }
        if seen.insert(url.clone()) {
            out.push(MirrorCandidate {
                template: value.to_string(),
                probe_url: url,
            });
        }
    }
    out
}

pub fn select_with<F>(text: &str, mut probe: F) -> MirrorSelection
where
    F: FnMut(&str) -> Result<Duration, String>,
{
    let candidates = parse_candidates(text);
    let total = candidates.len();
    if total == 0 {
        return MirrorSelection {
            text: text.to_string(),
            reachable: 0,
            total: 0,
            chosen: None,
            ranked: Vec::new(),
        };
    }
    let limit = total.min(MAX_SELECT_MIRRORS);
    let mut reachable = Vec::new();
    let mut unreachable = Vec::new();
    for (index, candidate) in candidates.into_iter().enumerate() {
        if index < limit {
            match probe(&candidate.probe_url) {
                Ok(latency) => reachable.push((latency, index, candidate)),
                Err(_) => unreachable.push((index, candidate)),
            }
        } else {
            unreachable.push((index, candidate));
        }
    }
    if reachable.is_empty() {
        return MirrorSelection {
            text: text.to_string(),
            reachable: 0,
            total,
            chosen: None,
            ranked: Vec::new(),
        };
    }
    reachable.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    let reachable_count = reachable.len();
    let mut out = String::from(
        "## Mote selected Arch mirrors (ranked by reachability/latency; unreachable kept as fallback)\n",
    );
    let mut ranked = Vec::new();
    for (_, _, candidate) in &reachable {
        out.push_str(&format!("Server = {}\n", candidate.template));
        ranked.push(candidate.probe_url.clone());
    }
    for (_, candidate) in &unreachable {
        out.push_str(&format!("Server = {}\n", candidate.template));
    }
    MirrorSelection {
        text: out,
        reachable: reachable_count,
        total,
        chosen: ranked.first().cloned(),
        ranked,
    }
}

fn probe_mirror_url(url: &str) -> Result<Duration, String> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout_read(Duration::from_secs(5))
        .timeout_write(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .redirects(5)
        .user_agent("mote-system-config/0.1")
        .build();
    let start = Instant::now();
    match agent.head(url).call() {
        Ok(resp) if (200..300).contains(&resp.status()) => Ok(start.elapsed()),
        Ok(resp) => Err(format!("HTTP {}", resp.status())),
        Err(ureq::Error::Status(code, _)) => Err(format!("HTTP {code}")),
        Err(ureq::Error::Transport(err)) => Err(err.to_string()),
    }
}

pub fn select(text: &str) -> MirrorSelection {
    select_with(text, probe_mirror_url)
}

pub const REFLECTOR_LINKS: &[&str] = &[
    "etc/systemd/system/timers.target.wants/reflector.timer",
    "etc/systemd/system/multi-user.target.wants/reflector.service",
];

pub fn reflector_enabled_links(root: &Path) -> Vec<PathBuf> {
    REFLECTOR_LINKS
        .iter()
        .map(|rel| root.join(rel))
        .filter(|path| {
            fs::symlink_metadata(path)
                .map(|meta| meta.file_type().is_symlink())
                .unwrap_or(false)
        })
        .collect()
}

pub fn disable_reflector_at(root: &Path, dry_run: bool) -> Result<Vec<String>, String> {
    let links = reflector_enabled_links(root);
    if dry_run {
        return Ok(links.iter().map(|p| p.display().to_string()).collect());
    }
    let mut removed = Vec::new();
    for link in links {
        fs::remove_file(&link)
            .map_err(|err| format!("无法禁用 reflector {}：{err}", link.display()))?;
        removed.push(link.display().to_string());
    }
    Ok(removed)
}

pub fn select_at(root: &Path, dry_run: bool) -> Result<SelectReport, String> {
    select_at_with(root, dry_run, probe_mirror_url)
}

pub fn select_at_with<F>(
    root: &Path,
    dry_run: bool,
    probe: F,
) -> Result<SelectReport, String>
where
    F: FnMut(&str) -> Result<Duration, String>,
{
    let mirrorlist = root.join(MIRRORLIST_PATH.trim_start_matches('/'));
    let candidate_path = root.join(CANDIDATES_PATH.trim_start_matches('/'));
    let (source, candidates_text) = match fs::read_to_string(&candidate_path) {
        Ok(text) if !parse_candidates(&text).is_empty() => (CANDIDATES_PATH.to_string(), text),
        _ => {
            let text = fs::read_to_string(&mirrorlist)
                .map_err(|err| format!("无法读取 {}：{err}", mirrorlist.display()))?;
            (MIRRORLIST_PATH.to_string(), text)
        }
    };
    let selection = select_with(&candidates_text, probe);
    let mut report = SelectReport {
        changed: false,
        dry_run,
        source,
        total: selection.total,
        reachable: selection.reachable,
        chosen: selection.chosen.clone(),
        servers: selection.ranked.clone(),
        wrote: Vec::new(),
        warnings: Vec::new(),
    };
    if !reflector_enabled_links(root).is_empty() {
        report.warnings.push(
            "检测到 reflector 自动配置已启用；实际执行 mirror select 时会停止并禁用它，避免覆盖 mirrorlist"
                .into(),
        );
    }
    if selection.reachable == 0 {
        report
            .warnings
            .push("没有可达的 Arch 镜像，保持原 mirrorlist".into());
        return Ok(report);
    }
    let current = fs::read_to_string(&mirrorlist).unwrap_or_default();
    if current == selection.text {
        return Ok(report);
    }
    report.changed = true;
    if dry_run {
        return Ok(report);
    }
    if let Some(parent) = mirrorlist.parent() {
        fs::create_dir_all(parent)
            .map_err(|err| format!("无法创建 {}：{err}", parent.display()))?;
    }
    if !current.is_empty() {
        let backup = mirrorlist.with_extension("mote-backup");
        if !backup.exists() {
            fs::copy(&mirrorlist, &backup).map_err(|err| {
                format!("无法备份 {} 到 {}：{err}", mirrorlist.display(), backup.display())
            })?;
        }
    }
    let tmp_name = format!(
        "{}.mote-tmp-{}",
        mirrorlist
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("mirrorlist"),
        std::process::id()
    );
    let tmp_path = mirrorlist.with_file_name(tmp_name);
    let _ = fs::remove_file(&tmp_path);
    let mut opts = OpenOptions::new();
    opts.write(true).create_new(true).mode(0o600);
    let mut file = opts
        .open(&tmp_path)
        .map_err(|err| format!("无法写入临时 mirrorlist {}：{err}", tmp_path.display()))?;
    let write_result = file
        .write_all(selection.text.as_bytes())
        .and_then(|_| file.sync_all());
    if let Err(err) = write_result {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("无法写入 mirrorlist：{err}"));
    }
    drop(file);
    if let Err(err) = fs::set_permissions(&tmp_path, fs::Permissions::from_mode(0o644)) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("无法设置 mirrorlist 权限：{err}"));
    }
    if let Err(err) = fs::rename(&tmp_path, &mirrorlist) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!("无法替换 {}：{err}", mirrorlist.display()));
    }
    report.wrote.push(mirrorlist.display().to_string());
    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn temp_root(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "mote-mirror-{tag}-{}",
            std::process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn selection_ranks_latency_and_keeps_fallback() {
        let text = "\
Server = https://slow.example/$repo/os/$arch
Server = https://fast.example/$repo/os/$arch
Server = https://down.example/$repo/os/$arch
";
        let selection = select_with(text, |url| {
            if url.contains("down.example") {
                Err("timeout".into())
            } else if url.contains("slow.example") {
                Ok(Duration::from_millis(250))
            } else {
                Ok(Duration::from_millis(30))
            }
        });
        assert_eq!(selection.total, 3);
        assert_eq!(selection.reachable, 2);
        assert_eq!(
            selection.chosen.as_deref(),
            Some("https://fast.example/core/os/x86_64")
        );
        let lines: Vec<&str> = selection
            .text
            .lines()
            .filter(|line| line.starts_with("Server = "))
            .collect();
        assert_eq!(
            lines,
            vec![
                "Server = https://fast.example/$repo/os/$arch",
                "Server = https://slow.example/$repo/os/$arch",
                "Server = https://down.example/$repo/os/$arch",
            ]
        );
    }

    #[test]
    fn no_reachable_mirror_keeps_original_text() {
        let text = "Server = https://one.example/$repo/os/$arch\n";
        let selection = select_with(text, |_| Err("dns".into()));
        assert_eq!(selection.text, text);
        assert_eq!(selection.reachable, 0);
        assert!(selection.chosen.is_none());
    }

    #[test]
    fn select_at_writes_ranked_mirrorlist_and_is_idempotent() {
        let root = temp_root("write");
        let mirrorlist = root.join(MIRRORLIST_PATH.trim_start_matches('/'));
        let candidates = root.join(CANDIDATES_PATH.trim_start_matches('/'));
        fs::create_dir_all(mirrorlist.parent().unwrap()).unwrap();
        fs::create_dir_all(candidates.parent().unwrap()).unwrap();
        fs::write(
            &mirrorlist,
            "Server = https://old.example/$repo/os/$arch\n",
        )
        .unwrap();
        fs::write(
            &candidates,
            "Server = https://slow.example/$repo/os/$arch\nServer = https://fast.example/$repo/os/$arch\n",
        )
        .unwrap();
        let probe = |url: &str| {
            if url.contains("slow.example") {
                Ok(Duration::from_millis(200))
            } else {
                Ok(Duration::from_millis(10))
            }
        };
        let dry = select_at_with(&root, true, probe).unwrap();
        assert!(dry.changed);
        assert!(dry.wrote.is_empty());
        assert!(fs::read_to_string(&mirrorlist).unwrap().contains("old.example"));
        let first = select_at_with(&root, false, probe).unwrap();
        assert!(first.changed);
        assert_eq!(first.wrote, vec![mirrorlist.display().to_string()]);
        let written = fs::read_to_string(&mirrorlist).unwrap();
        let first_server = written
            .lines()
            .find(|line| line.starts_with("Server = "))
            .unwrap();
        assert_eq!(first_server, "Server = https://fast.example/$repo/os/$arch");
        assert!(mirrorlist.with_extension("mote-backup").exists());
        let second = select_at_with(&root, false, probe).unwrap();
        assert!(!second.changed);
        assert!(second.wrote.is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn select_at_warns_when_reflector_is_enabled() {
        let root = temp_root("reflector");
        let mirrorlist = root.join(MIRRORLIST_PATH.trim_start_matches('/'));
        let candidates = root.join(CANDIDATES_PATH.trim_start_matches('/'));
        fs::create_dir_all(mirrorlist.parent().unwrap()).unwrap();
        fs::create_dir_all(candidates.parent().unwrap()).unwrap();
        fs::write(&mirrorlist, "Server = https://old.example/$repo/os/$arch\n").unwrap();
        fs::write(
            &candidates,
            "Server = https://fast.example/$repo/os/$arch\n",
        )
        .unwrap();
        let wants = root.join("etc/systemd/system/timers.target.wants");
        fs::create_dir_all(&wants).unwrap();
        std::os::unix::fs::symlink(
            "/usr/lib/systemd/system/reflector.timer",
            wants.join("reflector.timer"),
        )
        .unwrap();
        let report =
            select_at_with(&root, true, |_| Ok(Duration::from_millis(10))).unwrap();
        assert!(report.warnings.iter().any(|w| w.contains("reflector")));
        let dry = disable_reflector_at(&root, true).unwrap();
        assert_eq!(dry.len(), 1);
        assert!(wants.join("reflector.timer").is_symlink());
        let removed = disable_reflector_at(&root, false).unwrap();
        assert_eq!(removed.len(), 1);
        assert!(!wants.join("reflector.timer").exists());
        assert!(disable_reflector_at(&root, false).unwrap().is_empty());
        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn select_at_keeps_original_when_no_candidate_is_reachable() {
        let root = temp_root("offline");
        let mirrorlist = root.join(MIRRORLIST_PATH.trim_start_matches('/'));
        fs::create_dir_all(mirrorlist.parent().unwrap()).unwrap();
        let original = "Server = https://one.example/$repo/os/$arch\n";
        fs::write(&mirrorlist, original).unwrap();
        let report = select_at_with(&root, false, |_| Err("no network".into())).unwrap();
        assert!(!report.changed);
        assert_eq!(fs::read_to_string(&mirrorlist).unwrap(), original);
        assert_eq!(report.warnings.len(), 1);
        let _ = fs::remove_dir_all(&root);
    }
}

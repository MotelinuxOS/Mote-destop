use std::{
    fs::{self, OpenOptions},
    io::Write,
    os::unix::fs::PermissionsExt,
    path::Path,
    process,
    time::{SystemTime, UNIX_EPOCH},
};

pub const PACMAN_CONF: &str = "/etc/pacman.conf";
pub const SOURCE_CONF: &str = "/usr/share/mote/repo.conf";
pub const STRONG_SIGLEVEL: &str = "Required DatabaseOptional";
pub const DEV_SIGLEVEL: &str = "Optional TrustAll";
pub const DEFAULT_REPO_URL: &str = "https://motelinuxos.github.io/mote-catalog/x86_64";
pub const BLOCK_BEGIN: &str = "# >>> Mote repository (managed by mote-system-config)";
pub const BLOCK_END: &str = "# <<< Mote repository";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepoState {
    Ok,
    LegacyInline,
    Missing,
    Duplicate,
    Invalid,
}

impl RepoState {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Ok => "ok",
            Self::LegacyInline => "legacy-inline",
            Self::Missing => "missing",
            Self::Duplicate => "duplicate",
            Self::Invalid => "invalid",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepoReport {
    pub state: RepoState,
    pub usable: bool,
    pub secure: bool,
    pub managed_block: bool,
    pub server: Option<String>,
    pub siglevel: Option<String>,
    pub source_conf_present: bool,
    pub issues: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct RepairOptions {
    pub repo_url: Option<String>,
    pub siglevel: Option<String>,
    pub dry_run: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RepairReport {
    pub changed: bool,
    pub dry_run: bool,
    pub migrated_inline: bool,
    pub server: String,
    pub siglevel: String,
    pub state_after: RepoState,
    pub wrote: Vec<String>,
    pub warnings: Vec<String>,
}

#[derive(Clone, Debug)]
struct MoteSection {
    start_line: usize,
    end_line: usize,
    managed: bool,
    keys: Vec<(String, String)>,
}

fn strip_value_quotes(value: &str) -> &str {
    let value = value.trim();
    if value.len() >= 2
        && ((value.starts_with('"') && value.ends_with('"'))
            || (value.starts_with('\'') && value.ends_with('\'')))
    {
        &value[1..value.len() - 1]
    } else {
        value
    }
}

fn strip_comment(line: &str) -> String {
    let mut out = String::new();
    let mut quote: Option<char> = None;
    let mut escaped = false;
    for ch in line.chars() {
        if escaped {
            out.push(ch);
            escaped = false;
            continue;
        }
        if ch == '\\' && quote.is_some() {
            out.push(ch);
            escaped = true;
            continue;
        }
        match quote {
            Some(q) if ch == q => {
                quote = None;
                out.push(ch);
            }
            Some(_) => out.push(ch),
            None if ch == '\'' || ch == '"' => {
                quote = Some(ch);
                out.push(ch);
            }
            None if ch == '#' => break,
            None => out.push(ch),
        }
    }
    out
}

fn section_header(trimmed: &str) -> Option<String> {
    if trimmed.starts_with('[') && trimmed.ends_with(']') && trimmed.len() > 2 {
        Some(trimmed[1..trimmed.len() - 1].trim().to_ascii_lowercase())
    } else {
        None
    }
}

fn parse_mote_sections(text: &str) -> Vec<MoteSection> {
    let lines: Vec<&str> = text.lines().collect();
    let mut out = Vec::new();
    let mut index = 0usize;
    while index < lines.len() {
        let trimmed = strip_comment(lines[index]);
        if section_header(&trimmed).as_deref() != Some("mote") {
            index += 1;
            continue;
        }
        let start = index;
        index += 1;
        let mut keys = Vec::new();
        while index < lines.len() && section_header(&strip_comment(lines[index])).is_none() {
            let cleaned = strip_comment(lines[index]);
            let line = cleaned.trim();
            if !line.is_empty()
                && let Some((key, value)) = line.split_once('=')
            {
                keys.push((
                    key.trim().to_ascii_lowercase(),
                    strip_value_quotes(value).to_string(),
                ));
            }
            index += 1;
        }
        let end = index;
        let managed = start > 0
            && lines[start - 1].trim() == BLOCK_BEGIN
            && lines[start + 1..end]
                .iter()
                .any(|line| line.trim() == BLOCK_END);
        out.push(MoteSection {
            start_line: start,
            end_line: end,
            managed,
            keys,
        });
    }
    out
}

pub fn normalize_siglevel(value: &str) -> Result<&'static str, String> {
    let value = value.trim();
    if value == "required" || value == "strict" || value == STRONG_SIGLEVEL {
        Ok(STRONG_SIGLEVEL)
    } else if value == "trustall" || value == "dev" || value == DEV_SIGLEVEL {
        Ok(DEV_SIGLEVEL)
    } else {
        Err(format!(
            "不支持的 Mote SigLevel：{value}（仅允许 Required DatabaseOptional 或开发预览 Optional TrustAll）"
        ))
    }
}

pub fn validate_repo_url(value: &str) -> Result<String, String> {
    let url = value.trim();
    if url.is_empty()
        || url.chars().any(|c| c.is_whitespace() || c.is_control())
        || url.starts_with("file://")
        || !(url.starts_with("https://") || url.starts_with("http://"))
    {
        return Err("Mote 仓库 Server 必须是 http(s) URL，禁止 file:// 或空白字符".into());
    }
    Ok(url.to_string())
}

fn validate_section(
    section: &MoteSection,
) -> (Option<String>, Option<String>, Vec<String>, Vec<String>) {
    let mut servers = Vec::new();
    let mut siglevels = Vec::new();
    let mut issues = Vec::new();
    let mut warnings = Vec::new();
    for (key, value) in &section.keys {
        match key.as_str() {
            "server" => servers.push(value.clone()),
            "siglevel" => siglevels.push(value.clone()),
            other => issues.push(format!("不支持的 [mote] 配置项：{other}")),
        }
    }
    if servers.is_empty() {
        issues.push("[mote] 缺少 Server".into());
    } else if servers.len() > 1 {
        issues.push("[mote] 包含重复 Server".into());
    }
    if siglevels.is_empty() {
        issues.push("[mote] 缺少 SigLevel".into());
    } else if siglevels.len() > 1 {
        issues.push("[mote] 包含重复 SigLevel".into());
    }
    let server = match servers.into_iter().next() {
        Some(value) => match validate_repo_url(&value) {
            Ok(value) => Some(value),
            Err(err) => {
                issues.push(err);
                None
            }
        },
        None => None,
    };
    let sig = match siglevels.into_iter().next() {
        Some(value) => match normalize_siglevel(&value) {
            Ok(value) => Some(value.to_string()),
            Err(err) => {
                issues.push(err);
                None
            }
        },
        None => None,
    };
    if let (Some(server), Some(sig)) = (server.as_deref(), sig.as_deref()) {
        if sig == STRONG_SIGLEVEL && !server.starts_with("https://") {
            issues.push(format!(
                "{STRONG_SIGLEVEL} 需要 HTTPS 仓库地址，当前为 {server}"
            ));
        }
        if sig == DEV_SIGLEVEL {
            warnings.push(format!(
                "使用开发信任级别 {DEV_SIGLEVEL}；正式发布必须补齐 mote-keyring 并使用 {STRONG_SIGLEVEL}"
            ));
            if server.starts_with("http://") {
                warnings.push("使用未加密 HTTP 仓库；仅限开发预览测试机".into());
            }
        }
    }
    (server, sig, issues, warnings)
}

fn first_valid_candidates(sections: &[MoteSection]) -> (Option<String>, Option<String>) {
    let mut server = None;
    let mut siglevel = None;
    let ordered = sections
        .iter()
        .filter(|s| s.managed)
        .chain(sections.iter().filter(|s| !s.managed));
    for section in ordered {
        for (key, value) in &section.keys {
            if key == "server"
                && server.is_none()
                && let Ok(url) = validate_repo_url(value)
            {
                server = Some(url);
            }
            if key == "siglevel"
                && siglevel.is_none()
                && let Ok(sig) = normalize_siglevel(value)
            {
                siglevel = Some(sig.to_string());
            }
        }
    }
    (server, siglevel)
}

pub fn inspect_at(pacman_conf: &Path, source_conf: &Path) -> RepoReport {
    let mut issues = Vec::new();
    let mut warnings = Vec::new();
    let text = match fs::read_to_string(pacman_conf) {
        Ok(text) => text,
        Err(err) => {
            issues.push(format!("无法读取 {}：{err}", pacman_conf.display()));
            String::new()
        }
    };
    let sections = parse_mote_sections(&text);
    let managed_block = sections.iter().any(|section| section.managed);
    let mut server = None;
    let mut siglevel = None;
    let state = if !issues.is_empty() {
        RepoState::Invalid
    } else if sections.is_empty() {
        RepoState::Missing
    } else if sections.len() > 1 {
        issues.push("检测到多个 [mote] 段".into());
        RepoState::Duplicate
    } else {
        let section = &sections[0];
        let (s, sig, section_issues, section_warnings) = validate_section(section);
        server = s;
        siglevel = sig;
        issues.extend(section_issues);
        warnings.extend(section_warnings);
        if !issues.is_empty() {
            RepoState::Invalid
        } else if section.managed {
            RepoState::Ok
        } else {
            warnings.push(
                "当前 [mote] 为未标记的内联配置；可运行 mote-system-config repo repair 迁移为受管块"
                    .into(),
            );
            RepoState::LegacyInline
        }
    };
    let usable = matches!(state, RepoState::Ok | RepoState::LegacyInline)
        && server.is_some()
        && siglevel.is_some();
    let secure = usable
        && siglevel.as_deref() == Some(STRONG_SIGLEVEL)
        && server
            .as_deref()
            .is_some_and(|server| server.starts_with("https://"));
    RepoReport {
        state,
        usable,
        secure,
        managed_block,
        server,
        siglevel,
        source_conf_present: source_conf.is_file(),
        issues,
        warnings,
    }
}

pub fn inspect() -> RepoReport {
    inspect_at(Path::new(PACMAN_CONF), Path::new(SOURCE_CONF))
}

fn canonical_block(server: &str, siglevel: &str) -> String {
    format!(
        "{BLOCK_BEGIN}\n[mote]\nSigLevel = {siglevel}\nServer = {server}\n{BLOCK_END}\n"
    )
}

fn rebuild_pacman_conf(original: &str, sections: &[MoteSection], server: &str, siglevel: &str) -> Result<(String, bool), String> {
    let lines: Vec<&str> = original.lines().collect();
    let mut remove = vec![false; lines.len()];
    let mut removed_any = false;
    for section in sections {
        removed_any = true;
        for flag in &mut remove[section.start_line..section.end_line] {
            *flag = true;
        }
        if section.start_line > 0 && lines[section.start_line - 1].trim() == BLOCK_BEGIN {
            remove[section.start_line - 1] = true;
        }
        if section.end_line > 0 && lines[section.end_line - 1].trim() == BLOCK_END {
            remove[section.end_line - 1] = true;
        }
    }
    for (index, line) in lines.iter().enumerate() {
        if line.trim() == BLOCK_BEGIN || line.trim() == BLOCK_END {
            remove[index] = true;
        }
    }
    let mut kept = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        if !remove[index] {
            kept.push(*line);
        }
    }
    let mut body = kept.join("\n");
    body = body.trim_end().to_string();
    if body.trim().is_empty() {
        return Err("pacman.conf 为空或只有 [mote] 段，拒绝覆盖".into());
    }
    let out = format!("{body}\n\n{}", canonical_block(server, siglevel));
    Ok((out, removed_any))
}

fn atomic_write(path: &Path, content: &[u8]) -> Result<(), String> {
    let parent = path
        .parent()
        .ok_or_else(|| format!("无效路径：{}", path.display()))?;
    if !parent.is_dir() {
        return Err(format!("目录不存在：{}", parent.display()));
    }
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("无效文件名：{}", path.display()))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let tmp = parent.join(format!(".{file_name}.mote-tmp-{}-{nonce}", process::id()));
    let mode = fs::metadata(path)
        .map(|m| m.permissions().mode())
        .unwrap_or(0o644);
    let result = (|| -> Result<(), String> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&tmp)
            .map_err(|e| format!("无法创建临时文件 {}：{e}", tmp.display()))?;
        file.write_all(content)
            .map_err(|e| format!("写入 {} 失败：{e}", tmp.display()))?;
        file.sync_all()
            .map_err(|e| format!("同步 {} 失败：{e}", tmp.display()))?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(mode))
            .map_err(|e| format!("设置权限失败：{e}"))?;
        fs::rename(&tmp, path).map_err(|e| format!("替换 {} 失败：{e}", path.display()))
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

fn backup(path: &Path, old: &[u8]) -> Result<(), String> {
    let file_name = path
        .file_name()
        .and_then(|name| name.to_str())
        .ok_or_else(|| format!("无效文件名：{}", path.display()))?;
    atomic_write(&path.with_file_name(format!("{file_name}.mote-backup")), old)
}

fn restore(path: &Path, old: &[u8]) -> Result<(), String> {
    atomic_write(path, old)
}

pub fn repair_at(
    pacman_conf: &Path,
    source_conf: &Path,
    options: &RepairOptions,
) -> Result<RepairReport, String> {
    let original = fs::read_to_string(pacman_conf)
        .map_err(|err| format!("无法读取 {}：{err}", pacman_conf.display()))?;
    let sections = parse_mote_sections(&original);
    let source_sections = match fs::read_to_string(source_conf) {
        Ok(text) => parse_mote_sections(&text),
        Err(_) => Vec::new(),
    };
    let (existing_server, existing_sig) = first_valid_candidates(&sections);
    let (source_server, source_sig) = first_valid_candidates(&source_sections);
    let server = match options.repo_url.as_deref() {
        Some(value) => validate_repo_url(value)?,
        None => existing_server
            .or(source_server)
            .unwrap_or_else(|| DEFAULT_REPO_URL.to_string()),
    };
    let siglevel = match options.siglevel.as_deref() {
        Some(value) => normalize_siglevel(value)?.to_string(),
        None => existing_sig
            .or(source_sig)
            .unwrap_or_else(|| STRONG_SIGLEVEL.to_string()),
    };
    if siglevel == STRONG_SIGLEVEL && !server.starts_with("https://") {
        return Err(format!(
            "{STRONG_SIGLEVEL} 需要 HTTPS 仓库地址，当前为 {server}；开发预览请显式使用 --siglevel trustall"
        ));
    }
    let (new_conf, removed_any) = rebuild_pacman_conf(&original, &sections, &server, &siglevel)?;
    let changed = new_conf != original;
    let had_legacy_inline = sections.iter().any(|section| !section.managed);
    let migrated_inline = changed && (removed_any || had_legacy_inline);
    let mut warnings = Vec::new();
    if siglevel == DEV_SIGLEVEL {
        warnings.push(format!(
            "使用开发信任级别 {DEV_SIGLEVEL}；正式发布必须补齐 mote-keyring 并使用 {STRONG_SIGLEVEL}"
        ));
        if server.starts_with("http://") {
            warnings.push("使用未加密 HTTP 仓库；仅限开发预览测试机".into());
        }
    }
    let mut wrote = Vec::new();
    if !options.dry_run && changed {
        backup(pacman_conf, original.as_bytes())?;
        atomic_write(pacman_conf, new_conf.as_bytes())?;
        wrote.push(pacman_conf.display().to_string());
        let actual = inspect_at(pacman_conf, source_conf);
        if !actual.usable {
            let _ = restore(pacman_conf, original.as_bytes());
            return Err(format!(
                "写入后自检失败，已回滚：{}",
                actual.issues.join("；")
            ));
        }
    }
    let state_after = if changed {
        RepoState::Ok
    } else {
        inspect_at(pacman_conf, source_conf).state
    };
    Ok(RepairReport {
        changed,
        dry_run: options.dry_run,
        migrated_inline,
        server,
        siglevel,
        state_after,
        wrote,
        warnings,
    })
}

pub fn repair(options: &RepairOptions) -> Result<RepairReport, String> {
    repair_at(Path::new(PACMAN_CONF), Path::new(SOURCE_CONF), options)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        path::PathBuf,
        sync::atomic::{AtomicUsize, Ordering},
    };

    static SEQ: AtomicUsize = AtomicUsize::new(0);

    fn fixture(tag: &str) -> (PathBuf, PathBuf) {
        let n = SEQ.fetch_add(1, Ordering::Relaxed);
        let dir = std::env::temp_dir().join(format!(
            "mote-repo-test-{tag}-{}-{n}",
            process::id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        (dir.join("pacman.conf"), dir.join("repo.conf"))
    }

    fn official_conf() -> String {
        "[options]\nSigLevel = Required DatabaseOptional\n\n[core]\nInclude = /etc/pacman.d/mirrorlist\n\n[extra]\nInclude = /etc/pacman.d/mirrorlist\n\n# user comment\n".into()
    }

    #[test]
    fn reports_ok_for_managed_https_block() {
        let (pacman, source) = fixture("ok");
        fs::write(
            &pacman,
            format!(
                "{}\n{}",
                official_conf(),
                canonical_block("https://example.invalid/x86_64", STRONG_SIGLEVEL)
            ),
        )
        .unwrap();
        let report = inspect_at(&pacman, &source);
        assert_eq!(report.state, RepoState::Ok);
        assert!(report.usable);
        assert!(report.secure);
        assert!(report.managed_block);
        assert!(report.issues.is_empty());
        let _ = fs::remove_dir_all(pacman.parent().unwrap());
    }

    #[test]
    fn detects_legacy_inline_and_repairs_idempotently() {
        let (pacman, source) = fixture("inline");
        let original = format!(
            "{}\n# inline query\n[mote]\nSigLevel = Optional TrustAll\nServer = http://192.0.2.10:8000/x86_64\n",
            official_conf()
        );
        fs::write(&pacman, &original).unwrap();
        let report = inspect_at(&pacman, &source);
        assert_eq!(report.state, RepoState::LegacyInline);
        assert!(report.usable);
        assert!(!report.managed_block);
        assert!(!report.secure);
        assert!(report.warnings.iter().any(|w| w.contains("Optional TrustAll")));

        let dry = repair_at(
            &pacman,
            &source,
            &RepairOptions {
                dry_run: true,
                ..Default::default()
            },
        )
        .unwrap();
        assert!(dry.changed);
        assert!(dry.migrated_inline);
        assert_eq!(fs::read_to_string(&pacman).unwrap(), original);

        let fixed = repair_at(&pacman, &source, &RepairOptions::default()).unwrap();
        assert!(fixed.changed);
        assert!(fixed.migrated_inline);
        assert_eq!(fixed.server, "http://192.0.2.10:8000/x86_64");
        assert_eq!(fixed.siglevel, DEV_SIGLEVEL);
        let text = fs::read_to_string(&pacman).unwrap();
        assert!(text.contains("[core]"));
        assert!(text.contains("[extra]"));
        assert!(text.contains("# user comment"));
        assert_eq!(text.matches("[mote]").count(), 1);
        assert_eq!(text.matches(BLOCK_BEGIN).count(), 1);
        assert_eq!(text.matches(BLOCK_END).count(), 1);
        assert!(text.contains("Server = http://192.0.2.10:8000/x86_64"));
        assert!(pacman.with_file_name("pacman.conf.mote-backup").is_file());

        let again = repair_at(&pacman, &source, &RepairOptions::default()).unwrap();
        assert!(!again.changed);
        assert!(!again.migrated_inline);
        assert_eq!(inspect_at(&pacman, &source).state, RepoState::Ok);
        let _ = fs::remove_dir_all(pacman.parent().unwrap());
    }

    #[test]
    fn repairs_missing_from_source_and_default() {
        let (pacman, source) = fixture("missing");
        fs::write(&pacman, official_conf()).unwrap();
        fs::write(
            &source,
            "[mote]\nSigLevel = Optional TrustAll\nServer = https://mirror.example.invalid/x86_64\n",
        )
        .unwrap();
        let report = inspect_at(&pacman, &source);
        assert_eq!(report.state, RepoState::Missing);
        assert!(report.source_conf_present);
        let fixed = repair_at(&pacman, &source, &RepairOptions::default()).unwrap();
        assert_eq!(fixed.server, "https://mirror.example.invalid/x86_64");
        assert_eq!(fixed.siglevel, DEV_SIGLEVEL);
        assert!(fixed.changed);
        let after = inspect_at(&pacman, &source);
        assert_eq!(after.state, RepoState::Ok);
        assert!(after.usable);

        let (pacman2, source2) = fixture("default");
        fs::write(&pacman2, official_conf()).unwrap();
        let fixed = repair_at(&pacman2, &source2, &RepairOptions::default()).unwrap();
        assert_eq!(fixed.server, DEFAULT_REPO_URL);
        assert_eq!(fixed.siglevel, STRONG_SIGLEVEL);
        assert!(fixed.warnings.is_empty());
        let _ = fs::remove_dir_all(pacman.parent().unwrap());
        let _ = fs::remove_dir_all(pacman2.parent().unwrap());
    }

    #[test]
    fn detects_duplicates_and_missing_block() {
        let (pacman, source) = fixture("duplicate");
        let original = format!(
            "{}\n{}",
            official_conf(),
            canonical_block("https://example.invalid/x86_64", STRONG_SIGLEVEL)
        );
        let with_extra = format!(
            "{original}\n[mote]\nSigLevel = Required DatabaseOptional\nServer = https://old.invalid/x86_64\n"
        );
        fs::write(&pacman, &with_extra).unwrap();
        let report = inspect_at(&pacman, &source);
        assert_eq!(report.state, RepoState::Duplicate);
        assert!(!report.usable);
        assert!(report.managed_block);
        let fixed = repair_at(&pacman, &source, &RepairOptions::default()).unwrap();
        assert_eq!(fixed.server, "https://example.invalid/x86_64");
        let text = fs::read_to_string(&pacman).unwrap();
        assert_eq!(text.matches("[mote]").count(), 1);
        assert_eq!(inspect_at(&pacman, &source).state, RepoState::Ok);

        let (pacman2, source2) = fixture("missing");
        fs::write(&pacman2, official_conf()).unwrap();
        let report2 = inspect_at(&pacman2, &source2);
        assert_eq!(report2.state, RepoState::Missing);
        assert!(!report2.usable);
        let fixed2 = repair_at(
            &pacman2,
            &source2,
            &RepairOptions {
                repo_url: Some("https://repo.example.invalid/x86_64".into()),
                siglevel: Some("required".into()),
                dry_run: false,
            },
        )
        .unwrap();
        assert_eq!(fixed2.siglevel, STRONG_SIGLEVEL);
        assert_eq!(inspect_at(&pacman2, &source2).state, RepoState::Ok);
        let _ = fs::remove_dir_all(pacman.parent().unwrap());
        let _ = fs::remove_dir_all(pacman2.parent().unwrap());
    }

    #[test]
    fn rejects_unsafe_inputs_without_modifying_files() {
        let (pacman, source) = fixture("unsafe");
        fs::write(
            &pacman,
            format!(
                "{}\n[mote]\nSigLevel = Never\nServer = file:///srv/repo\n",
                official_conf()
            ),
        )
        .unwrap();
        let before = fs::read_to_string(&pacman).unwrap();
        let report = inspect_at(&pacman, &source);
        assert_eq!(report.state, RepoState::Invalid);
        assert!(!report.usable);
        assert!(report.issues.iter().any(|i| i.contains("file://")));
        assert!(repair_at(
            &pacman,
            &source,
            &RepairOptions {
                repo_url: Some("http://insecure.example.invalid/x86_64".into()),
                siglevel: Some("required".into()),
                dry_run: false,
            }
        )
        .is_err());
        assert_eq!(fs::read_to_string(&pacman).unwrap(), before);
        let _ = fs::remove_dir_all(pacman.parent().unwrap());
    }

    #[test]
    fn status_reports_missing_when_pacman_conf_absent() {
        let (pacman, source) = fixture("absent");
        let report = inspect_at(&pacman, &source);
        assert_eq!(report.state, RepoState::Invalid);
        assert!(!report.usable);
        assert!(report.issues.iter().any(|i| i.contains("无法读取")));
        let _ = fs::remove_dir_all(pacman.parent().unwrap());
    }
}

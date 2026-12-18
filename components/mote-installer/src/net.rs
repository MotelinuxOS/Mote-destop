use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::time::{Duration, Instant};

pub const MIRRORLIST_PATH: &str = "/etc/pacman.d/mirrorlist";
const MAX_MIRRORS: usize = 4;
const MAX_SELECT_MIRRORS: usize = 8;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MirrorCheck {
    pub ok: bool,
    pub network: bool,
    pub checked: usize,
    pub total: usize,
    pub mirror: Option<String>,
    pub message: String,
}

#[derive(Clone, Debug)]
pub struct MirrorError {
    pub network: bool,
    pub message: String,
}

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

pub fn parse_mirror_candidates(text: &str) -> Vec<MirrorCandidate> {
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

pub fn parse_mirrorlist(text: &str) -> Vec<String> {
    parse_mirror_candidates(text)
        .into_iter()
        .map(|candidate| candidate.probe_url)
        .collect()
}

pub fn select_mirrorlist_with<F>(text: &str, mut probe: F) -> MirrorSelection
where
    F: FnMut(&str) -> Result<Duration, MirrorError>,
{
    let candidates = parse_mirror_candidates(text);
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

fn check_url_once(url: &str) -> Result<(), MirrorError> {
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(3))
        .timeout_read(Duration::from_secs(5))
        .timeout_write(Duration::from_secs(5))
        .timeout(Duration::from_secs(8))
        .redirects(5)
        .user_agent("mote-installer/0.1")
        .build();
    match agent.head(url).call() {
        Ok(resp) if (200..300).contains(&resp.status()) => Ok(()),
        Ok(resp) => Err(MirrorError {
            network: false,
            message: format!("HTTP {}", resp.status()),
        }),
        Err(ureq::Error::Status(code, _)) => Err(MirrorError {
            network: false,
            message: format!("HTTP {code}"),
        }),
        Err(ureq::Error::Transport(err)) => Err(MirrorError {
            network: true,
            message: err.to_string(),
        }),
    }
}

pub fn probe_mirror_url(url: &str) -> Result<Duration, MirrorError> {
    let start = Instant::now();
    check_url_once(url)?;
    Ok(start.elapsed())
}

pub fn select_mirrorlist(text: &str) -> MirrorSelection {
    select_mirrorlist_with(text, probe_mirror_url)
}

pub fn check_mirrors_with<F>(mirrorlist: &str, mut check: F) -> MirrorCheck
where
    F: FnMut(&str) -> Result<(), MirrorError>,
{
    let candidates = parse_mirrorlist(mirrorlist);
    let total = candidates.len();
    if candidates.is_empty() {
        return MirrorCheck {
            ok: false,
            network: false,
            checked: 0,
            total: 0,
            mirror: None,
            message: "未找到可用的 Arch 镜像列表".into(),
        };
    }
    let mut reached_http = false;
    let mut last_error = String::new();
    let limit = candidates.len().min(MAX_MIRRORS);
    for (index, url) in candidates.iter().take(limit).enumerate() {
        let result = check(url);
        match result {
            Ok(()) => {
                return MirrorCheck {
                    ok: true,
                    network: true,
                    checked: index + 1,
                    total,
                    mirror: Some(url.clone()),
                    message: format!("Arch 软件源可用：{}", short_host(url)),
                };
            }
            Err(err) => {
                if !err.network {
                    reached_http = true;
                }
                last_error = err.message;
            }
        }
    }
    MirrorCheck {
        ok: false,
        network: reached_http,
        checked: limit,
        total,
        mirror: None,
        message: if reached_http {
            format!("Arch 镜像检查未通过：{last_error}")
        } else {
            "无法连接 Arch 软件源，请检查网络连接后重试".into()
        },
    }
}

fn short_host(url: &str) -> String {
    let rest = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
        .unwrap_or(url);
    rest.split('/').next().unwrap_or(rest).to_string()
}

pub fn check_url(url: &str) -> Result<(), MirrorError> {
    check_url_once(url)
}

pub fn check_mirrors() -> MirrorCheck {
    match fs::read_to_string(MIRRORLIST_PATH) {
        Ok(text) => check_mirrors_with(&text, check_url),
        Err(_) => MirrorCheck {
            ok: false,
            network: false,
            checked: 0,
            total: 0,
            mirror: None,
            message: "未找到 Arch 镜像列表".into(),
        },
    }
}

pub fn preview_check() -> MirrorCheck {
    MirrorCheck {
        ok: true,
        network: true,
        checked: 1,
        total: 1,
        mirror: Some("https://mirror.example/archlinux/core/os/x86_64/core.db".into()),
        message: "预览：Arch 软件源可用（示例）".into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::thread;

    #[test]
    fn parses_only_active_http_servers() {
        let text = "\
# Server = https://commented/archlinux/$repo/os/$arch
Server = https://mirror.one/archlinux/$repo/os/$arch
Server=https://mirror.one/archlinux/$repo/os/$arch
Server = http://mirror.two/$repo/os/$arch
Server = file:///local/$repo/os/$arch
Server = https://mirror.three/$repo/os/$arch?x=$other
";
        let urls = parse_mirrorlist(text);
        assert_eq!(
            urls,
            vec![
                "https://mirror.one/archlinux/core/os/x86_64".to_string(),
                "http://mirror.two/core/os/x86_64".to_string(),
            ]
        );
    }

    #[test]
    fn returns_first_reachable_mirror() {
        let list = "\
Server = https://a.example/$repo/os/$arch
Server = https://b.example/$repo/os/$arch
";
        let mut calls = 0;
        let report = check_mirrors_with(list, |url| {
            calls += 1;
            if url.contains("a.example") {
                Err(MirrorError {
                    network: true,
                    message: "timeout".into(),
                })
            } else {
                Ok(())
            }
        });
        assert!(report.ok);
        assert_eq!(calls, 2);
        assert_eq!(report.checked, 2);
        assert_eq!(
            report.mirror.as_deref(),
            Some("https://b.example/core/os/x86_64")
        );
    }

    #[test]
    fn distinguishes_no_network_from_bad_mirror() {
        let list = "Server = https://a.example/$repo/os/$arch\n";
        let no_net = check_mirrors_with(list, |_| {
            Err(MirrorError {
                network: true,
                message: "dns".into(),
            })
        });
        assert!(!no_net.ok);
        assert!(!no_net.network);
        assert!(no_net.message.contains("检查网络"));

        let http = check_mirrors_with(list, |_| {
            Err(MirrorError {
                network: false,
                message: "HTTP 404".into(),
            })
        });
        assert!(!http.ok);
        assert!(http.network);
        assert!(http.message.contains("404"));
    }

    fn serve_once(status: &'static str) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        thread::spawn(move || {
            if let Ok((mut stream, _)) = listener.accept() {
                let mut buf = [0u8; 1024];
                let _ = stream.read(&mut buf);
                let response =
                    format!("HTTP/1.1 {status}\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                let _ = stream.write_all(response.as_bytes());
            }
        });
        format!("http://{addr}/core/os/x86_64/core.db")
    }

    #[test]
    fn real_http_head_success_and_status_error() {
        let url = serve_once("200 OK");
        assert!(check_url(&url).is_ok());
        let url = serve_once("404 Not Found");
        let err = check_url(&url).unwrap_err();
        assert!(!err.network);
        assert!(err.message.contains("404"));
    }

    #[test]
    fn missing_mirrorlist_is_reported() {
        let report = check_mirrors_with("", |_| Ok(()));
        assert!(!report.ok);
        assert_eq!(report.total, 0);
    }

    #[test]
    fn mirror_selection_ranks_by_latency_and_keeps_unreachable_as_fallback() {
        let list = "\
Server = https://slow.example/$repo/os/$arch
Server = https://fast.example/$repo/os/$arch
Server = https://down.example/$repo/os/$arch
";
        let selection = select_mirrorlist_with(list, |url| {
            if url.contains("down.example") {
                Err(MirrorError {
                    network: true,
                    message: "timeout".into(),
                })
            } else if url.contains("slow.example") {
                Ok(Duration::from_millis(300))
            } else {
                Ok(Duration::from_millis(20))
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
    fn mirror_selection_keeps_original_when_nothing_reachable() {
        let list = "Server = https://a.example/$repo/os/$arch\nServer = https://b.example/$repo/os/$arch\n";
        let selection = select_mirrorlist_with(list, |_| {
            Err(MirrorError {
                network: true,
                message: "dns".into(),
            })
        });
        assert_eq!(selection.text, list);
        assert_eq!(selection.reachable, 0);
        assert_eq!(selection.total, 2);
        assert!(selection.chosen.is_none());
        assert!(selection.ranked.is_empty());
    }
}

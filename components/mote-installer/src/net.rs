use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;
use std::fs;
use std::time::Duration;

pub const MIRRORLIST_PATH: &str = "/etc/pacman.d/mirrorlist";
const MAX_MIRRORS: usize = 4;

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

pub fn parse_mirrorlist(text: &str) -> Vec<String> {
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
            out.push(url);
        }
    }
    out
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
}

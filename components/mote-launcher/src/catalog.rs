use cpui::IconName;
use std::collections::BTreeSet;

use unicode_normalization::UnicodeNormalization;

fn fold(input: &str) -> String {
    input.nfkc().flat_map(char::to_lowercase).collect()
}

// Aliases are indexed once, never converted on each keystroke. Pinyin is intentionally
// limited to known roles; arbitrary localized names stay searchable in their own script.
fn aliases(categories: &str, id: &str) -> String {
    let mut result = String::new();
    for role in categories.split(';') {
        let words = match role {
            "FileManager" | "FileTools" => {
                "文件管理器 檔案管理員 文件夹 資料夾 wenjianguanliqi wjglq"
            }
            "TerminalEmulator" => "终端 終端 命令行 zhongduan zd",
            "WebBrowser" => "浏览器 瀏覽器 liulanqi llq",
            "Network" => "网络 網路 互联网 wangluo",
            "TextEditor" => "文本编辑器 文字編輯器 记事本 bianjiqi bjq",
            "Graphics" | "Photography" => "图像 图片 圖片 相册 照片 tupian",
            "Audio" | "Music" | "AudioVideoEditing" => "音乐 音樂 音频 yinyue",
            "Video" => "视频 影片 播放器 shipin",
            "Settings" => "设置 設定 系统设置 shezhi",
            "Development" => "编程 开发 開發 kaifa",
            "Office" => "办公 辦公 bangong",
            "Calculator" => "计算器 計算機 jisuanqi jsq",
            _ => continue,
        };
        result.push(' ');
        result.push_str(words);
    }
    let key = id.to_lowercase();
    let name = key
        .trim_end_matches(".desktop")
        .rsplit('.')
        .next()
        .unwrap_or("");
    let extra = match name {
        "firefox" => "火狐 浏览器 瀏覽器 huohu liulanqi llq",
        "chromium" | "google-chrome" => "谷歌浏览器 瀏覽器 liulanqi llq",
        "flea" | "thunar" | "dolphin" | "nautilus" => "文件管理器 檔案管理員 wenjianguanliqi wjglq",
        "foot" | "alacritty" | "kitty" => "终端 終端 zhongduan zd",
        "mote-control" | "control" => "控制中心 kongzhizhongxin kzzx",
        "mote-settings" => "系统设置 設定 shezhi",
        _ => "",
    };
    result.push(' ');
    result.push_str(extra);
    result
}

pub struct Entry {
    pub id: String,
    pub name: String,
    pub category: &'static str,
    pub icon: IconName,
    folded: String,
    terms: String,
}
impl Entry {
    fn new(id: &str, name: &str, categories: &str, keywords: &str) -> Self {
        let has = |key: &str| categories.split(';').any(|v| v == key);
        let (category, icon) = if has("FileManager") {
            ("Tools", IconName::Folder)
        } else if has("TerminalEmulator") {
            ("Tools", IconName::Terminal)
        } else if has("Network") {
            ("Internet", IconName::Globe)
        } else if has("Graphics") {
            ("Media", IconName::Image)
        } else if has("AudioVideo") || has("Audio") || has("Video") {
            ("Media", IconName::Music)
        } else if has("Development") {
            ("Work", IconName::Code)
        } else if has("Office") || has("TextEditor") {
            ("Work", IconName::FileText)
        } else if has("Settings") || has("System") {
            ("Tools", IconName::Settings)
        } else {
            ("Other", IconName::Layers)
        };
        let folded = fold(name);
        let terms = fold(&format!(
            "{folded} {id} {categories} {keywords} {}",
            aliases(categories, id)
        ));
        Self {
            id: id.into(),
            name: name.into(),
            category,
            icon,
            folded,
            terms,
        }
    }
}

pub fn search(entries: &[Entry], query: &str, group: &str, stars: &BTreeSet<String>) -> Vec<usize> {
    let q = fold(query.trim());
    let words: Vec<_> = q.split_whitespace().collect();
    let mut found: Vec<_> = entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            let starred = stars.contains(&e.id);
            if !(group == "All" || (group == "Saved" && starred) || group == e.category)
                || !words.iter().all(|w| e.terms.contains(w))
            {
                return None;
            }
            let rank = if e.folded == q {
                0
            } else if e.folded.starts_with(&q) {
                1
            } else if e.folded.contains(&q) {
                2
            } else {
                3
            };
            Some((rank, !starred, &e.folded, &e.id, i))
        })
        .collect();
    found.sort_unstable();
    found.into_iter().map(|row| row.4).collect()
}

pub fn demo() -> Vec<Entry> {
    [
        ("files", "Files", "FileManager", "Flea 文件管理器"),
        (
            "firefox",
            "Firefox",
            "Network;WebBrowser",
            "browser web 浏览器",
        ),
        ("foot", "Foot", "TerminalEmulator", "shell 终端"),
        (
            "settings",
            "Control Center",
            "Settings",
            "Mote 控制中心 设置",
        ),
        ("editor", "Text Editor", "TextEditor", "notes 编辑器"),
        ("photos", "Photos", "Graphics", "pictures 图片"),
        ("music", "Music", "AudioVideo;Audio", "player 音乐"),
        ("code", "Code", "Development", "editor 开发"),
    ]
    .into_iter()
    .map(|(id, name, group, tags)| Entry::new(id, name, group, tags))
    .collect()
}

#[cfg(target_os = "linux")]
pub fn installed() -> Vec<Entry> {
    use gio::prelude::*;
    gio::AppInfo::all()
        .into_iter()
        .filter_map(|info| {
            let desktop = info.downcast::<gio::DesktopAppInfo>().ok()?;
            let id = desktop.id()?;
            if !desktop.should_show()
                || id.contains(['\n', '\r', '/'])
                || id == "mote-launcher.desktop"
            {
                return None;
            }
            let categories = desktop.categories().unwrap_or_default();
            let mut tags = desktop
                .keywords()
                .iter()
                .map(|s| s.as_str())
                .collect::<Vec<_>>()
                .join(" ");
            // GIO's localized getters otherwise follow the process locale only.
            if let Some(path) = desktop.filename() {
                let keyfile = gio::glib::KeyFile::new();
                if keyfile
                    .load_from_file(path, gio::glib::KeyFileFlags::KEEP_TRANSLATIONS)
                    .is_ok()
                {
                    for field in ["Name", "GenericName", "Keywords"] {
                        for locale in [
                            "",
                            "[zh_CN]",
                            "[zh_TW]",
                            "[zh_HK]",
                            "[zh]",
                            "[zh_Hans]",
                            "[zh_Hant]",
                        ] {
                            if let Ok(value) =
                                keyfile.string("Desktop Entry", &format!("{field}{locale}"))
                            {
                                tags.push(' ');
                                tags.push_str(&value);
                            }
                        }
                    }
                }
            }
            Some(Entry::new(&id, &desktop.display_name(), &categories, &tags))
        })
        .collect()
}

#[cfg(target_os = "linux")]
pub fn launch(id: &str) -> bool {
    use gio::prelude::*;
    // Only look up an ID selected from the visible catalog. Never execute search text.
    gio::DesktopAppInfo::new(id).is_some_and(|app| {
        app.should_show() && app.launch(&[], None::<&gio::AppLaunchContext>).is_ok()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn chinese_search_outside_demo() {
        let apps = [
            Entry::new(
                "org.example.Browser.desktop",
                "Fox",
                "Network;WebBrowser;",
                "",
            ),
            Entry::new("org.example.File.desktop", "Files", "FileManager;", ""),
            Entry::new("custom.desktop", "星空笔记", "Office;", "繁體中文"),
        ];
        for (q, idx) in [
            ("瀏覽器", 0),
            ("浏览器 ＦＯＸ", 0),
            ("llq", 0),
            ("檔案管理員", 1),
            ("wenjian", 1),
            ("文件管", 1),
            ("星空", 2),
            ("繁體", 2),
        ] {
            assert_eq!(search(&apps, q, "All", &BTreeSet::new()), vec![idx], "{q}");
        }
    }
    #[test]
    fn ranking() {
        let apps = demo();
        let stars = BTreeSet::from(["firefox".into()]);
        assert_eq!(search(&apps, "", "All", &stars)[0], 1);
        assert_eq!(search(&apps, "终端", "Tools", &stars), vec![2]);
        assert_eq!(search(&apps, " FIRE web ", "All", &stars), vec![1]);
        assert!(search(&apps, "foot", "Saved", &stars).is_empty());
        assert!(search(&apps, "; echo foo", "All", &stars).is_empty());
    }
}

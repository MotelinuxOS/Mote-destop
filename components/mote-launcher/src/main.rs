mod catalog;
use catalog::Entry;
use cpui::{App, IconName as Icon, Key, Options, Theme, Ui};
use std::{
    collections::BTreeSet,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
};

const PAGE: usize = 6;
const WIDTH: u32 = 536;
const HEIGHT: u32 = 454;
const GROUPS: [&str; 7] = [
    "All", "Saved", "Internet", "Work", "Media", "Tools", "Other",
];
fn theme() -> Theme {
    mote_style::Style::default().theme()
}
fn config() -> Option<PathBuf> {
    std::env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            std::env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })
        .map(|p| p.join("mote-launcher/favorites"))
}
fn store(path: &Path, stars: &BTreeSet<String>) -> io::Result<()> {
    use std::os::unix::fs::OpenOptionsExt;
    fs::create_dir_all(path.parent().unwrap())?;
    let temp = path.with_extension(format!("{}.tmp", std::process::id()));
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&temp)?;
    let result = (|| {
        for id in stars {
            writeln!(file, "{id}")?
        }
        file.sync_all()?;
        fs::rename(&temp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
    }
    result
}
struct Launcher {
    apps: Vec<Entry>,
    query: String,
    group: &'static str,
    stars: BTreeSet<String>,
    path: Option<PathBuf>,
    matches: Vec<usize>,
    selected: usize,
    message: String,
    preview: bool,
    chinese: bool,
}
impl Launcher {
    fn new(preview: bool) -> Self {
        let (apps, stars, path) = if preview {
            (
                catalog::demo(),
                BTreeSet::from(["files".into(), "firefox".into()]),
                None,
            )
        } else {
            #[cfg(target_os = "linux")]
            let apps = catalog::installed();
            #[cfg(not(target_os = "linux"))]
            let apps = Vec::new();
            let path = config();
            let stars = path
                .as_ref()
                .and_then(|p| fs::read_to_string(p).ok())
                .unwrap_or_default()
                .lines()
                .map(str::to_owned)
                .collect();
            (apps, stars, path)
        };
        let matches = catalog::search(&apps, "", "All", &stars);
        Self {
            apps,
            stars,
            path,
            matches,
            query: String::new(),
            group: "All",
            selected: 0,
            message: String::new(),
            preview,
            chinese: ["LC_ALL", "LC_MESSAGES", "LANG"]
                .iter()
                .filter_map(|key| std::env::var(key).ok())
                .find(|s| !s.is_empty())
                .is_some_and(|s| s.starts_with("zh")),
        }
    }
    fn filter(&mut self) {
        self.matches = catalog::search(&self.apps, &self.query, self.group, &self.stars);
        self.selected = 0;
        self.message.clear();
    }
    fn star(&mut self, i: usize) {
        let id = &self.apps[i].id;
        let mut updated = self.stars.clone();
        if !updated.remove(id) {
            updated.insert(id.clone());
        }
        if !self.preview
            && !self
                .path
                .as_ref()
                .is_some_and(|p| store(p, &updated).is_ok())
        {
            self.message = "Could not save favorites".into();
            return;
        }
        self.stars = updated;
        self.filter();
        if let Some(pos) = self.matches.iter().position(|&n| n == i) {
            self.selected = pos;
        }
    }
    fn activate(&mut self, i: usize, ui: &mut Ui<'_>) {
        let app = &self.apps[i];
        if self.preview {
            self.message = format!("Preview · {}", app.name);
        } else {
            #[cfg(target_os = "linux")]
            if catalog::launch(&app.id) {
                ui.quit();
                return;
            }
            self.message = "Could not launch app".into();
        }
        ui.request_repaint();
    }
    fn navigate(&mut self, delta: isize) {
        self.selected = self
            .selected
            .saturating_add_signed(delta)
            .min(self.matches.len().saturating_sub(1));
        self.message.clear();
    }
}
impl App for Launcher {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let mut open = None;
        let mut save = None;
        let mut delta = 0;
        // IME commits can arrive in the same frame as the candidate-confirming Enter.
        let composing = !ui.input().preedit.is_empty() || !ui.input().text.is_empty();
        if !composing {
            if ui.take_key(Key::Escape) {
                ui.quit();
                return;
            }
            for (k, n) in [
                (Key::Down, 1),
                (Key::Up, -1),
                (Key::PageDown, PAGE as isize),
                (Key::PageUp, -(PAGE as isize)),
            ] {
                if ui.take_key(k) {
                    delta = n;
                }
            }
        }
        ui.column().fill().p(20).gap(12).children(|ui| {
            let input = ui
                .text_input(&mut self.query)
                .autofocus()
                .w_fill()
                .icon(Icon::Search)
                .placeholder(if self.chinese {
                    "搜索应用、中文名或关键词…"
                } else {
                    "Search applications…"
                })
                .clearable()
                .response();
            if input.changed() {
                self.filter()
            }
            if delta != 0 {
                self.navigate(delta);
                ui.request_repaint()
            }
            if !composing && input.submitted() {
                open = self.matches.get(self.selected).copied();
            }
            ui.row().gap(4).w_fill().children(|ui| {
                for group in GROUPS {
                    let b = ui.button(group).small();
                    if (if self.group == group {
                        b.primary()
                    } else {
                        b.ghost()
                    })
                    .clicked()
                    {
                        self.group = group;
                        self.filter();
                        ui.focus(&input);
                        ui.request_repaint();
                    }
                }
            });
            let start = self.selected / PAGE * PAGE;
            ui.card().w_fill().h_fill().p(10).gap(6).children(|ui| {
                if self.matches.is_empty() {
                    ui.spacer();
                    ui.text(if self.group == "Saved" && self.stars.is_empty() {
                        "Star an app to save it here."
                    } else {
                        "No matching applications."
                    })
                    .muted();
                    ui.spacer();
                }
                for (n, &idx) in self.matches.iter().enumerate().skip(start).take(PAGE) {
                    let app = &self.apps[idx];
                    ui.key(&app.id, |ui| {
                        ui.row().w_fill().items_center().gap(8).children(|ui| {
                            let b = ui
                                .button(&app.name)
                                .icon(app.icon)
                                .large()
                                .w_fill()
                                .tooltip(&app.id);
                            if (if n == self.selected {
                                b.primary()
                            } else {
                                b.ghost()
                            })
                            .clicked()
                            {
                                open = Some(idx);
                            }
                            let saved = self.stars.contains(&app.id);
                            let label =
                                format!("{} {}", if saved { "Unsave" } else { "Save" }, app.name);
                            let b = ui
                                .button(&label)
                                .icon(Icon::Star)
                                .icon_only()
                                .tooltip(&label);
                            if (if saved { b.primary() } else { b.ghost() }).clicked() {
                                save = Some(idx);
                            }
                        });
                    });
                }
            });
            ui.row().w_fill().items_center().gap(6).children(|ui| {
                ui.text(if !self.message.is_empty() {
                    &self.message
                } else if self.preview {
                    "Preview · Enter to try"
                } else {
                    "Enter to open · Esc to close"
                })
                .text_sm()
                .muted();
                ui.spacer();
                ui.text(format!(
                    "{} / {}",
                    usize::from(!self.matches.is_empty()) + self.selected,
                    self.matches.len()
                ))
                .text_sm();
                if ui
                    .button("Previous")
                    .ghost()
                    .icon(Icon::ChevronUp)
                    .icon_only()
                    .tooltip("Previous page")
                    .disabled(start == 0)
                    .clicked()
                {
                    self.navigate(-(PAGE as isize));
                    ui.focus(&input);
                    ui.request_repaint();
                }
                if ui
                    .button("Next")
                    .ghost()
                    .icon(Icon::ChevronDown)
                    .icon_only()
                    .tooltip("Next page")
                    .disabled(start + PAGE >= self.matches.len())
                    .clicked()
                {
                    self.navigate(PAGE as isize);
                    ui.focus(&input);
                    ui.request_repaint();
                }
            });
            if let Some(i) = save {
                self.star(i);
                ui.focus(&input);
                ui.request_repaint();
            }
            if let Some(i) = open {
                self.activate(i, ui);
            }
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut preview = !cfg!(target_os = "linux");
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--preview" => preview = true,
            "-h" | "--help" => {
                println!("mote-launcher [--preview]");
                return Ok(());
            }
            _ => return Err("Unknown argument".into()),
        }
    }
    cpui::run(
        Options::new("Mote Launcher")
            .app_id("org.motelinux.Launcher")
            .theme(if preview {
                theme()
            } else {
                mote_style::Style::load().theme()
            })
            .size(WIDTH, HEIGHT)
            .resizable(false),
        Launcher::new(preview),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn preview() -> Harness<Launcher> {
        let mut app = Launcher::new(true);
        app.chinese = false;
        Harness::with(Setup::new().size(WIDTH, HEIGHT).theme(theme()), app)
    }
    #[test]
    fn chinese_composition() {
        let mut h = preview();
        h.compose("zhongduan");
        h.key(Key::Down);
        assert_eq!(h.app.selected, 0);
        h.key(Key::Enter);
        assert!(h.app.message.is_empty());
        h.ctx.input.preedit.clear();
        h.ctx.input.text.push_str("终端");
        h.ctx.input.push_key(Key::Enter);
        h.frame();
        assert_eq!(h.app.query, "终端");
        assert_eq!(h.app.matches, vec![2]);
        assert!(h.app.message.is_empty());
        h.key(Key::Enter);
        assert_eq!(h.app.message, "Preview · Foot");
    }
    #[test]
    fn keyboard() {
        let mut h = preview();
        h.type_text("fi");
        h.key(Key::Down);
        h.key(Key::Enter);
        assert_eq!(h.app.message, "Preview · Firefox");
        assert!(h.app.path.is_none());
    }
    #[test]
    fn filter_save_and_page() {
        let mut h = preview();
        h.key(Key::PageDown);
        assert_eq!(h.app.selected, 6);
        h.click(Role::Button, "Tools");
        h.click(Role::Button, "Save Foot");
        h.click(Role::Button, "Saved");
        assert_eq!(h.app.matches.len(), 3);
        h.click(Role::Button, "Unsave Foot");
        assert_eq!(h.app.matches.len(), 2);
        h.type_text("not-found");
        h.key(Key::Enter);
        assert!(h.app.matches.is_empty() && h.app.message.is_empty());
    }
    #[test]
    fn save_only_ids() {
        let path = std::env::temp_dir().join(format!("mote-launcher-test-{}", std::process::id()));
        fs::create_dir(&path).unwrap();
        let file = path.join("favorites");
        store(&file, &BTreeSet::from(["foot.desktop".into()])).unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "foot.desktop\n");
        fs::remove_file(file).unwrap();
        fs::remove_dir(path).unwrap();
    }
    #[test]
    #[ignore = "manual preview export"]
    fn render() {
        let mut h = preview();
        h.settle();
        h.assert_snapshot("launcher");
        #[cfg(target_os = "macos")]
        {
            let mut fonts = cpui_test::fonts();
            fonts.ui.push(cpui::FontSpec::Path(
                "/System/Library/Fonts/Hiragino Sans GB.ttc".into(),
            ));
            let mut zh = Harness::with(
                Setup::new().size(WIDTH, HEIGHT).fonts(fonts).theme(theme()),
                Launcher::new(true),
            );
            zh.type_text("文件管理器");
            zh.settle();
            zh.assert_snapshot("launcher-zh");
        }
    }
}

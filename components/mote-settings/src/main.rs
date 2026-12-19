mod pages;
mod system;
use cpui::{App, IconName as Icon, Options, Ui};
use pages::Pages;
#[cfg(target_os = "linux")]
mod linux;
const WIDTH: u32 = 850;
const HEIGHT: u32 = 552;
const LAUNCHER: &str = "mote-panel";
const FIELDS: [(&str, &str, Icon); 6] = [
    (LAUNCHER, "顶栏启动器", Icon::Layers),
    ("inode/directory", "文件夹", Icon::Folder),
    ("text/plain", "纯文本", Icon::FileText),
    ("application/pdf", "PDF 文档", Icon::File),
    ("x-scheme-handler/https", "HTTPS 链接", Icon::Globe),
    ("x-scheme-handler/http", "HTTP 链接", Icon::Globe),
];

struct Choice {
    options: Vec<(String, String)>,
    saved: String,
    selected: String,
    locked: bool,
}
impl Choice {
    fn new(mut options: Vec<(String, String)>, saved: String, locked: bool) -> Self {
        if !options.iter().any(|(key, _)| key == &saved) {
            options.insert(
                0,
                (
                    saved.clone(),
                    if saved.is_empty() {
                        "尚未设置".into()
                    } else {
                        saved.clone()
                    },
                ),
            );
        }
        Self {
            options,
            selected: saved.clone(),
            saved,
            locked,
        }
    }
    fn changed(&self) -> bool {
        !self.locked
            && self.saved != self.selected
            && !self.selected.is_empty()
            && self.options.iter().any(|(id, _)| id == &self.selected)
    }
}
struct Settings {
    pages: Pages,
    preview: bool,
    choices: Vec<Choice>,
    status: String,
}
impl Settings {
    fn new(preview: bool) -> Self {
        #[cfg(target_os = "linux")]
        if !preview {
            return Self {
                pages: Pages::new(false),
                preview,
                choices: FIELDS
                    .iter()
                    .map(|(mime, _, _)| linux::read(mime))
                    .collect(),
                status: String::new(),
            };
        }
        let choices = [
            ["自动选择", "Mote Launcher", "Fuzzel"],
            ["Flea", "Thunar", "Dolphin"],
            ["Text Editor", "Kate", "Mousepad"],
            ["Evince", "Okular", "Firefox"],
            ["Firefox", "Chromium", "Brave"],
            ["Firefox", "Chromium", "Brave"],
        ]
        .into_iter()
        .map(|names| {
            Choice::new(
                names.into_iter().map(|n| (n.into(), n.into())).collect(),
                names[0].into(),
                false,
            )
        })
        .collect();
        Self {
            pages: Pages::new(true),
            preview,
            choices,
            status: String::new(),
        }
    }
    fn apply(&mut self) {
        let mut failures = Vec::new();
        for (row, field) in self.choices.iter_mut().zip(FIELDS) {
            if !row.changed() {
                continue;
            }
            if self.preview {
                row.saved = row.selected.clone();
                continue;
            }
            #[cfg(target_os = "linux")]
            if linux::apply(field.0, &row.selected) {
                row.saved = row.selected.clone();
                continue;
            }
            failures.push(field.1);
        }
        self.status = if failures.is_empty() {
            if self.preview {
                "仅更新预览，未修改系统".into()
            } else {
                "已保存默认应用".into()
            }
        } else {
            format!("未生效：{}", failures.join("、"))
        };
    }
    fn revert(&mut self) {
        for row in &mut self.choices {
            row.selected = row.saved.clone()
        }
        self.status.clear()
    }
}
impl Settings {
    fn defaults(&mut self, ui: &mut Ui<'_>) {
        ui.scroll().w_fill().h_fill().children(|ui| {
            ui.card().w_fill().p(16).gap(14).children(|ui| {
                for ((id, label, icon), row) in FIELDS.into_iter().zip(&mut self.choices) {
                    ui.key(id, |ui| {
                        ui.row().w_fill().items_center().gap(10).children(|ui| {
                            let color = ui.theme().accent;
                            ui.icon(icon).text_color(color);
                            ui.text(label).font_medium();
                            ui.spacer();
                            if row.changed() {
                                ui.text("待保存").text_sm().muted();
                            }
                            if ui
                                .select(&mut row.selected, &row.options)
                                .w(230)
                                .aria_label(label)
                                .disabled(row.locked || row.options.len() < 2)
                                .changed()
                            {
                                self.status.clear();
                                ui.request_repaint()
                            }
                        });
                    });
                }
            });
        });
        if self.choices[0].locked {
            ui.text("顶栏启动器由 MOTE_LAUNCHER 环境变量指定。")
                .muted()
                .text_sm();
        }
        let dirty = self.choices.iter().any(Choice::changed);
        ui.row().w_fill().gap(10).items_center().children(|ui| {
            ui.text(if self.status.is_empty() {
                if self.preview {
                    "演示数据，不写入系统"
                } else {
                    "只更改当前用户的设置"
                }
            } else {
                &self.status
            })
            .text_sm()
            .muted();
            ui.spacer();
            if ui.button("撤销更改").outline().disabled(!dirty).clicked() {
                self.revert();
                ui.request_repaint();
            }
            if ui.button("应用").primary().disabled(!dirty).clicked() {
                self.apply();
                ui.request_repaint();
            }
        });
    }
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut preview = !cfg!(target_os = "linux");
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--preview" => preview = true,
            "--help" | "-h" => {
                println!("mote-settings [--preview]");
                return Ok(());
            }
            _ => return Err("Unknown option".into()),
        }
    }
    let app = Settings::new(preview);
    cpui::run(
        Options::new("Mote 设置")
            .theme(app.pages.saved.theme())
            .app_id("org.motelinux.Settings")
            .size(WIDTH, HEIGHT)
            .min_size(760, 480),
        app,
    )?;
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn preview() -> Harness<Settings> {
        let mut fonts = cpui_test::fonts();
        #[cfg(target_os = "macos")]
        fonts.ui.push(cpui::FontSpec::Path(
            "/System/Library/Fonts/Hiragino Sans GB.ttc".into(),
        ));
        #[cfg(not(target_os = "macos"))]
        fonts
            .ui
            .push(cpui::FontSpec::Name("Noto Sans CJK SC".into()));
        Harness::with(
            Setup::new()
                .size(WIDTH, HEIGHT)
                .fonts(fonts)
                .theme(mote_style::Style::default().theme()),
            Settings::new(true),
        )
    }
    #[test]
    fn preview_and_revert() {
        let mut h = preview();
        h.app.choices[1].selected = "Thunar".into();
        h.frame();
        h.click(Role::Button, "撤销更改");
        assert_eq!(h.app.choices[1].selected, "Flea");
        h.app.choices[0].selected = "Fuzzel".into();
        h.frame();
        h.click(Role::Button, "应用");
        assert_eq!(h.app.choices[0].saved, "Fuzzel");
        assert!(h.app.status.contains("预览"));
    }
    #[test]
    fn locked_or_unknown_is_not_a_change() {
        let mut c = Choice::new(vec![("a".into(), "A".into())], "".into(), true);
        c.selected = "a".into();
        assert!(!c.changed());
        c.locked = false;
        c.selected = "b".into();
        assert!(!c.changed());
    }
    #[test]
    fn search_by_chinese_keyword() {
        let mut h = preview();
        h.click(Role::TextInput, "搜索设置");
        h.compose("nei");
        h.type_text("内存");
        h.key(cpui::Key::Enter);
        assert!(h.find(Role::Label, "已用内存").is_some());
        h.key(cpui::Key::Escape);
        assert!(h.find(Role::Button, "快捷键").is_some());
    }
    #[test]
    fn live_theme_and_revert() {
        let mut h = preview();
        h.click(Role::Button, "外观");
        h.click(Role::Button, "深色");
        h.settle();
        assert!(h.ctx.theme().is_dark());
        h.click(Role::Button, "撤销更改");
        h.settle();
        assert!(!h.ctx.theme().is_dark());
        for accent in mote_style::Accent::ALL.into_iter().rev() {
            h.click(Role::Button, accent.label());
            h.settle();
            assert_eq!(h.ctx.theme().accent, accent.color(false));
            h.click(Role::Button, "保存外观");
            assert_eq!(h.app.pages.saved.accent, accent);
        }
    }
    #[test]
    fn power_demo_requires_apply() {
        let mut h = preview();
        h.click(Role::Button, "电源管理");
        h.click(Role::Button, "节能");
        h.click(Role::Button, "应用模式");
        assert!(h.find(Role::Label, "仅更新预览").is_some());
    }
    #[test]
    fn wallpaper_resources_follow_visibility() {
        let mut h = preview();
        h.click(Role::Button, "外观");
        h.settle();
        assert!(h.app.pages.wallpaper.is_none());
        h.click(Role::Button, "壁纸");
        h.settle();
        let wall = h.app.pages.wallpaper.as_mut().unwrap();
        wall.draft.mode = "tile".into();
        wall.draft.image = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/snapshots/macos/dark.png"
        )
        .into();
        h.frame();
        assert!(h.app.pages.wallpaper.as_ref().unwrap().preview.is_some());
        h.click(Role::Button, "外观");
        h.settle();
        let wall = h.app.pages.wallpaper.as_ref().unwrap();
        assert!(wall.preview.is_none());
        assert_eq!(wall.draft.mode, "tile");
        h.click(Role::Button, "壁纸");
        h.settle();
        assert!(h.app.pages.wallpaper.as_ref().unwrap().preview.is_some());
    }

    #[test]
    fn wallpaper_page_preview_requires_save() {
        let mut h = preview();
        h.click(Role::Button, "壁纸");
        h.settle();
        let wall = h.app.pages.wallpaper.as_mut().unwrap();
        assert!(wall.draft == mote_settings::wallpaper::Wallpaper::default());
        wall.draft.mode = "tile".into();
        h.frame();
        h.click(Role::Button, "保存壁纸");
        let wall = h.app.pages.wallpaper.as_mut().unwrap();
        assert_eq!(wall.saved.mode, "tile");
        assert!(wall.note.contains("预览"));
        wall.draft.mode = "fit".into();
        h.frame();
        h.click(Role::Button, "撤销更改");
        h.frame();
        let wall = h.app.pages.wallpaper.as_mut().unwrap();
        assert_eq!(wall.draft.mode, "tile");
        assert_eq!(wall.bundled[0].0, "Mote Grid");
        wall.draft.image = "/tmp/custom.png".into();
        h.settle();
        h.click(Role::Button, "Mote Grid");
        h.settle();
        assert_eq!(
            h.app.pages.wallpaper.as_ref().unwrap().draft.image,
            mote_settings::wallpaper::DEFAULT_IMAGE
        );
    }

    #[test]
    #[ignore = "manual preview export"]
    fn render() {
        let mut h = preview();
        h.settle();
        h.assert_snapshot("settings");
        for (name, file) in [
            ("系统性能", "performance"),
            ("显示器", "display"),
            ("快捷键", "keys"),
            ("电源管理", "power"),
            ("关于系统", "about"),
            ("外观", "style"),
        ] {
            h.click(Role::Button, name);
            h.move_to((0., 0.));
            h.settle();
            h.assert_snapshot(file);
        }
        h.click(Role::Button, "深色");
        h.click(Role::Button, "鸢尾紫");
        h.move_to((0., 0.));
        h.settle();
        h.assert_snapshot("dark");
    }
}

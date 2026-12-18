use crate::{
    App, Choice, Icon, Settings, Ui,
    system::{self, Rows},
};
use cpui::Key;
use mote_style::{Accent, Style};
use std::sync::mpsc::{self, Receiver};

#[derive(Clone, Copy, PartialEq, Debug)]
enum Page {
    Defaults,
    Look,
    Displays,
    Keys,
    Power,
    Performance,
    About,
}
use Page::*;
const NAV: [(Page, Icon, &str, &str, &str); 7] = [
    (
        Defaults,
        Icon::Layers,
        "默认应用",
        "选择打开文件、链接和应用列表时使用的程序。",
        "文件夹 浏览器 启动器 pdf defaults launcher",
    ),
    (
        Look,
        Icon::Palette,
        "外观",
        "调整设置、启动器、顶栏和控制中心的配色与动画。",
        "颜色 主题 深色 浅色 动画 appearance theme",
    ),
    (
        Displays,
        Icon::Monitor,
        "显示器",
        "当前会话报告的屏幕信息。",
        "显示 分辨率 缩放 屏幕 display",
    ),
    (
        Keys,
        Icon::Keyboard,
        "快捷键",
        "Labwc 配置中显式声明的按键绑定。",
        "键盘 截图 组合键 shortcuts keyboard",
    ),
    (
        Power,
        Icon::Battery,
        "电源管理",
        "可用的模式由系统电源服务提供。",
        "电池 节能 平衡 性能模式 power battery",
    ),
    (
        Performance,
        Icon::Cpu,
        "系统性能",
        "按需读取系统快照，不在后台持续采样。",
        "cpu 内存 处理器 调频 负载 performance ram",
    ),
    (
        About,
        Icon::Info,
        "关于系统",
        "系统与当前桌面会话。",
        "版本 内核 架构 wayland about linux",
    ),
];
enum Reply {
    Read(Option<Choice>),
    Apply(bool),
}
pub(super) struct Pages {
    demo_keys: Rows,
    scale: u32,
    page: Page,
    query: String,
    pub saved: Style,
    draft: Style,
    rows: Rows,
    usage: Option<f64>,
    power: Option<Choice>,
    pending: Option<Receiver<Reply>>,
    power_note: String,
    note: String,
}
impl Pages {
    pub fn new(preview: bool) -> Self {
        let saved = if preview {
            Style::default()
        } else {
            Style::load()
        };
        Self {
            demo_keys: vec![],
            scale: 100,
            page: Defaults,
            query: String::new(),
            saved,
            draft: saved,
            rows: vec![],
            usage: None,
            power: None,
            pending: None,
            note: String::new(),
            power_note: String::new(),
        }
    }
    fn switch(&mut self, page: Page, preview: bool, ui: &mut Ui<'_>) {
        self.page = page;
        self.rows.clear();
        self.note.clear();
        match page {
            Performance => (self.rows, self.usage) = system::performance(preview),
            About => self.rows = system::about(preview),
            Keys if preview && !self.demo_keys.is_empty() => self.rows = self.demo_keys.clone(),
            Keys => match system::bindings(preview) {
                Ok(rows) => self.rows = rows,
                Err(err) => self.note = err.into(),
            },
            Power if self.power.is_none() && self.pending.is_none() => self.load_power(preview, ui),
            _ => {}
        }
        ui.request_repaint()
    }
    fn start(&mut self, ui: &mut Ui<'_>, job: impl FnOnce() -> Reply + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.pending = Some(rx);
        let wake = ui.waker();
        std::thread::spawn(move || {
            let _ = tx.send(job());
            wake.wake();
        });
        ui.request_repaint()
    }
    fn load_power(&mut self, preview: bool, ui: &mut Ui<'_>) {
        self.power_note.clear();
        if preview {
            if self.power.is_none() {
                self.power = system::read_power(true);
            }
        } else {
            self.start(ui, || Reply::Read(system::read_power(false)));
        }
    }
    fn finish(&mut self) {
        let Some(rx) = &self.pending else { return };
        match rx.try_recv() {
            Err(mpsc::TryRecvError::Empty) => return,
            Err(_) => self.power_note = "无法读取服务响应".into(),
            Ok(Reply::Read(choice)) => self.power = choice,
            Ok(Reply::Apply(ok)) => {
                if ok && let Some(row) = &mut self.power {
                    row.saved = row.selected.clone();
                }
                self.power_note = if ok {
                    "已切换电源模式"
                } else {
                    "未能确认更改，请刷新后检查"
                }
                .into();
            }
        }
        self.pending = None;
    }
    fn sidebar(&mut self, preview: bool, ui: &mut Ui<'_>) {
        ui.column()
            .w(196)
            .h_fill()
            .p(14)
            .gap(8)
            .bg_surface()
            .children(|ui| {
                ui.row().items_center().p(6).gap(8).children(|ui| {
                    ui.icon(Icon::Settings).size(22);
                    ui.heading("Mote 设置");
                });
                let search = ui
                    .text_input(&mut self.query)
                    .w_fill()
                    .clearable()
                    .icon(Icon::Search)
                    .aria_label("搜索设置")
                    .placeholder("搜索设置")
                    .response();
                let query = self.query.trim().to_lowercase();
                let mut first = true;
                for (page, icon, name, _, tags) in NAV {
                    if !query
                        .split_whitespace()
                        .all(|q| name.contains(q) || tags.contains(q))
                    {
                        continue;
                    }
                    let button = ui.button(name).w_fill().icon(icon);
                    let clicked = if page == self.page {
                        button.primary()
                    } else {
                        button.ghost()
                    }
                    .clicked();
                    if clicked
                        || (first
                            && search.submitted()
                            && ui.input().preedit.is_empty()
                            && ui.input().text.is_empty())
                    {
                        self.switch(page, preview, ui);
                    }
                    first = false;
                }
                if first {
                    ui.text("没有匹配的设置").muted();
                }
                ui.spacer();
                ui.text(if preview {
                    "预览 · 不写入系统"
                } else {
                    "Mote Linux"
                })
                .text_sm()
                .muted();
            });
    }
    fn appearance(&mut self, preview: bool, ui: &mut Ui<'_>) {
        let before = self.draft;
        ui.card().w_fill().p(18).gap(18).children(|ui| {
            ui.text("明暗模式").font_medium();
            ui.row().w_fill().gap(10).children(|ui| {
                for (name, icon, dark) in [("浅色", Icon::Sun, false), ("深色", Icon::Moon, true)]
                {
                    let b = ui.button(name).icon(icon).large().w_fill();
                    if (if self.draft.dark == dark {
                        b.primary()
                    } else {
                        b.outline()
                    })
                    .clicked()
                    {
                        self.draft.dark = dark;
                    }
                }
            });
            ui.text("强调色").font_medium();
            for row in Accent::ALL.chunks(3) {
                ui.row().w_fill().gap(8).children(|ui| {
                    for &accent in row {
                        let label = accent.label();
                        let color = accent.color(self.draft.dark);
                        ui.column().w_fill().gap(6).children(|ui| {
                            ui.column().w_fill().h(6).bg(color).children(|_| {});
                            let b = ui.button(label).w_fill();
                            if (if accent == self.draft.accent {
                                b.primary()
                            } else {
                                b.outline()
                            })
                            .clicked()
                            {
                                self.draft.accent = accent;
                            }
                        });
                    }
                });
            }
            ui.checkbox(&mut self.draft.reduced_motion, "减少动画");
        });
        if self.draft != before {
            self.note.clear();
            ui.set_theme(self.draft.theme());
            ui.request_repaint();
        }
        ui.text("当前窗口实时预览。保存后，启动器和控制中心下次打开、顶栏重启后生效。")
            .muted()
            .text_sm();
        ui.spacer();
        let dirty = self.draft != self.saved;
        ui.row().w_fill().items_center().gap(10).children(|ui| {
            ui.text(&self.note).muted();
            ui.spacer();
            if ui.button("撤销更改").outline().disabled(!dirty).clicked() {
                self.draft = self.saved;
                self.note.clear();
                ui.set_theme(self.saved.theme());
                ui.request_repaint();
            }
            if ui.button("保存外观").primary().disabled(!dirty).clicked() {
                if preview || self.draft.save().is_ok() {
                    self.saved = self.draft;
                    self.note = if preview {
                        "仅更新预览"
                    } else {
                        "已保存外观"
                    }
                    .into();
                } else {
                    self.note = "无法写入外观配置".into()
                }
                ui.request_repaint();
            }
        });
    }
    fn power(&mut self, preview: bool, ui: &mut Ui<'_>) {
        let busy = self.pending.is_some();
        let mut apply = None;
        ui.card().w_fill().p(20).gap(16).children(|ui| {
            if let Some(row) = &mut self.power {
                for (id, name) in &row.options {
                    let icon = match id.as_str() {
                        "power-saver" => Icon::Battery,
                        "balanced" => Icon::Settings,
                        _ => Icon::Zap,
                    };
                    let b = ui.button(name).large().icon(icon).w_fill().disabled(busy);
                    if (if *id == row.selected {
                        b.primary()
                    } else {
                        b.outline()
                    })
                    .clicked()
                    {
                        row.selected = id.clone();
                        self.power_note.clear();
                        ui.request_repaint()
                    }
                }
                ui.text("切换模式可能影响整机功耗与续航，不会替换内核。")
                    .muted()
                    .text_sm();
            } else if !busy {
                ui.text("未检测到可用的 power-profiles-daemon，或当前用户无权访问。");
            }
        });
        ui.spacer();
        ui.row().items_center().w_fill().gap(10).children(|ui| {
            ui.text(if busy {
                "正在读取系统状态…"
            } else {
                &self.power_note
            })
            .text_sm()
            .muted();
            ui.spacer();
            if ui.button("刷新").outline().disabled(busy).clicked() {
                self.load_power(preview, ui)
            }
            if let Some(row) = &mut self.power
                && ui
                    .button("应用模式")
                    .disabled(busy || !row.changed())
                    .primary()
                    .clicked()
            {
                if preview {
                    row.saved = row.selected.clone();
                    self.power_note = "仅更新预览".into();
                    ui.request_repaint()
                } else {
                    apply = Some(row.selected.clone());
                }
            }
        });
        if let Some(id) = apply {
            self.start(ui, move || Reply::Apply(system::apply_power(&id)))
        }
    }
    fn info(&mut self, preview: bool, ui: &mut Ui<'_>) {
        if self.page == Displays {
            self.rows = if preview {
                vec![(
                    "显示器 1".into(),
                    format!("1920 × 1080  ·  {}%", self.scale),
                )]
            } else {
                ui.monitors()
                    .iter()
                    .enumerate()
                    .map(|(n, m)| {
                        (
                            format!("显示器 {}", n + 1),
                            format!(
                                "{:.0} × {:.0}  ·  {:.0}%",
                                m.bounds.w,
                                m.bounds.h,
                                m.scale * 100.
                            ),
                        )
                    })
                    .collect()
            };
        }
        ui.scroll().w_fill().h_fill().children(|ui| {
            ui.card().w_fill().p(20).gap(18).children(|ui| {
                if self.rows.is_empty() {
                    ui.text(if self.note.is_empty() {
                        "暂无可显示的信息"
                    } else {
                        &self.note
                    })
                    .muted();
                }
                if preview && self.page == Displays {
                    ui.row().w_fill().items_center().children(|ui| {
                        ui.text("模拟缩放");
                        ui.spacer();
                        ui.select(
                            &mut self.scale,
                            &[(100, "100%"), (125, "125%"), (150, "150%"), (200, "200%")],
                        )
                        .w(180)
                        .aria_label("模拟缩放");
                    });
                    ui.text(format!(
                        "可用逻辑尺寸  ·  {} × {}",
                        192000 / self.scale,
                        108000 / self.scale
                    ))
                    .muted();
                }
                for (n, (name, val)) in self.rows.iter_mut().enumerate() {
                    ui.row().w_fill().gap(12).items_center().children(|ui| {
                        ui.text(name.as_str()).muted();
                        ui.spacer();
                        if preview && self.page == Keys {
                            let options = [
                                "Super + Enter",
                                "Super + Space",
                                "Super + q",
                                "Print",
                                "Super + Print",
                                "Super + t",
                                "Super + r",
                                "Super + Shift + s",
                            ]
                            .map(|key| (key.to_string(), key));
                            ui.select(val, &options).w(210).aria_label(name.as_str());
                            return;
                        }
                        ui.text(if val.is_empty() {
                            "不可用"
                        } else {
                            val.as_str()
                        })
                        .font_medium();
                    });
                    if self.page == Performance
                        && n == 0
                        && let Some(ratio) = self.usage
                    {
                        ui.progress(ratio);
                    }
                }
            });
        });
        if preview && self.page == Keys {
            let conflict = has_conflict(&self.rows);
            ui.row().w_fill().items_center().gap(10).children(|ui| {
                ui.text(if conflict {
                    "组合键重复，请更换"
                } else {
                    "仅在本次预览中生效"
                })
                .muted();
                ui.spacer();
                if ui.button("撤销更改").outline().clicked() {
                    self.switch(Keys, true, ui);
                }
                if ui.button("应用预览").primary().disabled(conflict).clicked() {
                    self.demo_keys = self.rows.clone();
                }
            });
            return;
        }
        if matches!(self.page, Performance | Keys | About) {
            ui.row().w_fill().items_center().children(|ui| {
                ui.text(if self.page == Keys {
                    "只读 · 不含合成器内置快捷键"
                } else if preview {
                    "预览数据 · 非实机测量"
                } else {
                    "只读 · 手动刷新"
                })
                .muted()
                .text_sm();
                ui.spacer();
                if ui.button("刷新").outline().icon(Icon::Refresh).clicked() {
                    self.switch(self.page, preview, ui);
                }
            });
        }
        if self.page == Displays {
            if preview {
                ui.text("仅模拟可用空间，不改变实际输出。").muted();
            } else {
                ui.row().w_fill().items_center().children(|ui| {
                    ui.text(&self.note).muted();
                    ui.spacer();
                    if ui.button("打开 wdisplays").outline().clicked() {
                        match std::process::Command::new("/usr/bin/wdisplays").spawn() {
                            Ok(mut child) => {
                                self.note.clear();
                                std::thread::spawn(move || {
                                    let _ = child.wait();
                                });
                            }
                            Err(_) => self.note = "无法打开，请检查是否安装 wdisplays".into(),
                        }
                    }
                });
            }
        }
    }
}
impl App for Settings {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        self.pages.finish();
        if !self.pages.query.is_empty() && ui.input().preedit.is_empty() && ui.take_key(Key::Escape)
        {
            self.pages.query.clear();
        }
        ui.row().fill().children(|ui| {
            self.pages.sidebar(self.preview, ui);
            let page = self.pages.page;
            ui.key(page as usize, |ui| {
                ui.column().w_fill().h_fill().p(26).gap(15).children(|ui| {
                    let (_, icon, title, description, _) =
                        NAV.iter().find(|n| n.0 == page).unwrap();
                    ui.row().w_fill().items_center().gap(10).children(|ui| {
                        ui.icon(*icon).size(22);
                        ui.heading(title);
                    });
                    ui.text(description).muted();
                    match page {
                        Defaults => self.defaults(ui),
                        Look => self.pages.appearance(self.preview, ui),
                        Power => self.pages.power(self.preview, ui),
                        _ => self.pages.info(self.preview, ui),
                    }
                });
            });
        });
    }
}

fn has_conflict(rows: &Rows) -> bool {
    rows.iter()
        .enumerate()
        .any(|(i, (_, key))| rows[..i].iter().any(|(_, prior)| prior == key))
}
#[test]
fn duplicate_keys() {
    let mut rows = system::bindings(true).unwrap();
    assert!(!has_conflict(&rows));
    rows[1].1 = rows[0].1.clone();
    assert!(has_conflict(&rows));
}

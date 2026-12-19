//! Shared top bar. The Wayland host handles real actions after the CPUI pass.
use crate::{Center, H, W};
use chrono::{Local, Timelike};
use cpui::{App, Bitmap, IconName as Icon, Key, Options, Response, Ui, Window};
use std::time::Duration;

// An explicit choice is authoritative. Never run a second launcher after a user cancels.
#[cfg(any(target_os = "linux", test))]
pub fn launch_with<T>(
    preference: Option<std::ffi::OsString>,
    mut start: impl FnMut(&std::ffi::OsStr) -> std::io::Result<T>,
) -> std::io::Result<T> {
    if let Some(exe) = preference.filter(|s| !s.is_empty()) {
        return start(&exe);
    }
    match start(std::ffi::OsStr::new("fuzzel")) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            start(std::ffi::OsStr::new("mote-launcher"))
        }
        result => result,
    }
}

#[cfg(any(target_os = "linux", test))]
fn configured_launcher(text: &str) -> Option<std::ffi::OsString> {
    match text.trim() {
        name @ ("fuzzel" | "mote-launcher") => Some(name.into()),
        _ => None,
    }
}
#[cfg(target_os = "linux")]
pub fn launcher_preference() -> Option<std::ffi::OsString> {
    use std::{env, fs, path::PathBuf};
    if let Some(exe) = env::var_os("MOTE_LAUNCHER").filter(|s| !s.is_empty()) {
        return Some(exe);
    }
    let dir = env::var_os("XDG_CONFIG_HOME")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .or_else(|| {
            env::var_os("HOME")
                .map(PathBuf::from)
                .filter(|p| p.is_absolute())
                .map(|p| p.join(".config"))
        })?;
    let text = fs::read_to_string(dir.join("mote/launcher")).ok()?;
    configured_launcher(&text)
}
pub const HEIGHT: u32 = 42;

#[derive(Clone, Debug)]
pub struct Workspace {
    pub id: u32,
    pub name: String,
    pub active: bool,
    pub can_activate: bool,
    pub urgent: bool,
}
#[derive(Debug, PartialEq)]
pub enum Action {
    Launch,
    Activate(u32),
    Control,
    Tray(String),
    TrayMenu(String),
    TrayMenuEvent(i32),
}

#[derive(Clone)]
pub struct MenuEntry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub checked: Option<bool>,
    pub children: Vec<MenuEntry>,
}

#[derive(Clone)]
pub struct Item {
    pub address: String,
    pub title: String,
    pub icon: Option<Bitmap>,
}
pub struct Panel {
    logo: Bitmap,
    pub spaces: Vec<Workspace>,
    pub tray: Vec<Item>,
    pub action: Option<Action>,
    pub demo: bool,
    pub message: Option<String>,
    pub menu_target: Option<(Response, String)>,
    pub menu_entries: Vec<MenuEntry>,
    pub menu_loading: bool,
    pub menu_error: bool,
    menu_open: bool,
    battery: Option<(u8, bool)>,
    minute: u32,
    date: bool,
}

fn until_next_minute(second: u32, millis: u32) -> Duration {
    Duration::from_millis(60_000 - u64::from(second * 1000 + millis).min(59_999))
}
impl Panel {
    pub fn new(demo: bool) -> Self {
        let spaces = if demo {
            (1..=3)
                .map(|id| Workspace {
                    id,
                    name: format!("Workspace {id}"),
                    active: id == 1,
                    can_activate: true,
                    urgent: false,
                })
                .collect()
        } else {
            Vec::new()
        };
        Self {
            logo: Bitmap::from_png(include_bytes!("../assets/mote.png"))
                .expect("bundled Mote logo"),
            spaces,
            tray: Vec::new(),
            action: None,
            demo,
            message: None,
            menu_target: None,
            menu_entries: Vec::new(),
            menu_loading: false,
            menu_error: false,
            menu_open: false,
            battery: if demo { None } else { crate::system::battery() },
            minute: u32::MAX,
            date: false,
        }
    }
    fn clock(&mut self, ui: &mut Ui<'_>) {
        let now = Local::now();
        let text = if self.demo {
            if self.date {
                "Fri, Dec 18".to_owned()
            } else {
                "10:24".to_owned()
            }
        } else {
            if now.minute() != self.minute {
                self.minute = now.minute();
                self.battery = crate::system::battery();
            }
            ui.request_repaint_after(until_next_minute(
                now.second(),
                now.timestamp_subsec_millis(),
            ));
            now.format(if self.date { "%a, %b %e" } else { "%H:%M" })
                .to_string()
        };
        let icon = if self.date {
            Icon::Calendar
        } else {
            Icon::Clock
        };
        if ui
            .button(text)
            .ghost()
            .icon(icon)
            .tooltip("Toggle date and time")
            .clicked()
        {
            self.date = !self.date;
            ui.request_repaint()
        }
    }
    pub fn menu_result(&mut self, address: &str, items: Option<Vec<MenuEntry>>) {
        if !self
            .menu_target
            .as_ref()
            .is_some_and(|(_, current)| current == address)
        {
            return;
        }
        self.menu_loading = false;
        match items {
            Some(entries) => {
                self.menu_entries = entries;
                self.menu_error = false;
            }
            None => {
                self.menu_target = None;
                self.menu_entries.clear();
                self.menu_error = true;
            }
        }
    }
    fn menu(&mut self, ui: &mut Ui<'_>) {
        let Some((target, _)) = self.menu_target else {
            return;
        };
        let entries = self.menu_entries.clone();
        let loading = self.menu_loading;
        let error = self.menu_error;
        let mut chosen = None;
        let shown = ui.context_menu(&target).children(|ui| {
            if loading {
                ui.menu_item("Loading…");
            } else if error {
                ui.menu_item("Menu unavailable");
            } else if entries.is_empty() {
                ui.menu_item("No menu items");
            } else {
                render_menu_entries(ui, &entries, &mut chosen);
            }
        });
        if shown.is_some() {
            self.menu_open = true;
        } else if self.menu_open {
            self.menu_target = None;
            self.menu_entries.clear();
            self.menu_loading = false;
            self.menu_error = false;
            self.menu_open = false;
        }
        if let Some(id) = chosen {
            self.action = Some(Action::TrayMenuEvent(id));
        }
    }
}
fn render_menu_entries(ui: &mut Ui<'_>, entries: &[MenuEntry], chosen: &mut Option<i32>) {
    for entry in entries {
        if entry.separator {
            ui.menu_separator();
            continue;
        }
        if !entry.enabled {
            continue;
        }
        if !entry.children.is_empty() {
            ui.submenu(&entry.label).children(|ui| {
                render_menu_entries(ui, &entry.children, chosen);
            });
        } else {
            let item = ui.menu_item(&entry.label);
            let item = if let Some(checked) = entry.checked {
                item.checked(checked)
            } else {
                item
            };
            if item.clicked() {
                *chosen = Some(entry.id);
            }
        }
    }
}
fn divider(ui: &mut Ui<'_>) {
    let color = ui.theme().border;
    ui.row().w(1).h(20).bg(color);
}

impl App for Panel {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        let width = ui.window_size().0;
        let wide = width >= 800.;
        let side =
            ((width - if wide { 168. } else { 132. }) * 0.5).max(if wide { 180. } else { 88. });
        ui.column().fill().bg_surface().children(|ui| {
            ui.row()
                .w_fill()
                .h_fill()
                .px(10)
                .gap(6)
                .items_center()
                .children(|ui| {
                    ui.row().w(side).items_center().gap(4).children(|ui| {
                        ui.row().font_semibold().children(|ui| {
                            let button = ui
                                .button("Mote")
                                .ghost()
                                .icon(&self.logo)
                                .tooltip("Applications");
                            if (if wide { button } else { button.icon_only() }).clicked() {
                                self.action = Some(Action::Launch);
                            }
                        });
                        if !self.spaces.is_empty() {
                            divider(ui);
                            let limit =
                                ((side - if wide { 112. } else { 64. }) / 32.).max(0.) as usize;
                            let active = self.spaces.iter().position(|s| s.active).unwrap_or(0);
                            let first = (active + 1).saturating_sub(limit);
                            ui.row()
                                .h(28)
                                .px(2)
                                .items_center()
                                .gap(2)
                                .bordered()
                                .children(|ui| {
                                    for (index, space) in
                                        self.spaces.iter().enumerate().skip(first).take(limit)
                                    {
                                        let button = ui
                                            .button((index + 1).to_string())
                                            .small()
                                            .w(28)
                                            .disabled(!space.can_activate)
                                            .tooltip(&space.name);
                                        if (if space.active {
                                            button.primary()
                                        } else if space.urgent {
                                            button.outline()
                                        } else {
                                            button.ghost()
                                        })
                                        .clicked()
                                        {
                                            self.action = Some(Action::Activate(space.id));
                                        }
                                    }
                                });
                        }
                    });
                    ui.spacer();
                    ui.row()
                        .h(28)
                        .px(10)
                        .items_center()
                        .gap(6)
                        .bg_muted()
                        .font_medium()
                        .children(|ui| self.clock(ui));
                    ui.spacer();
                    ui.row()
                        .w(side)
                        .items_center()
                        .justify_end()
                        .gap(4)
                        .children(|ui| {
                            if let Some(message) = &self.message {
                                if wide {
                                    ui.row().px(6).py(2).bg_muted().children(|ui| {
                                        ui.text(message).text_sm();
                                    });
                                } else {
                                    ui.text("!").tooltip(message);
                                }
                            } else {
                                if self.demo && wide {
                                    ui.row().px(6).py(2).bg_muted().children(|ui| {
                                        ui.text("Preview").muted().text_sm();
                                    });
                                }
                                let count =
                                    ((side - if wide { 236. } else { 62. }) / 36.).max(0.) as usize;
                                for item in self.tray.iter().take(count) {
                                    ui.key(&item.address, |ui| {
                                        let b = ui
                                            .button(&item.title)
                                            .ghost()
                                            .icon_only()
                                            .tooltip(&item.title);
                                        let response = (if let Some(icon) = &item.icon {
                                            b.icon(icon)
                                        } else {
                                            b.icon(Icon::Layers)
                                        })
                                        .response();
                                        if response.clicked() {
                                            self.action = Some(Action::Tray(item.address.clone()));
                                        } else if response.secondary_clicked() {
                                            self.menu_target =
                                                Some((response, item.address.clone()));
                                            self.menu_entries.clear();
                                            self.menu_loading = true;
                                            self.menu_error = false;
                                            self.menu_open = false;
                                            self.action =
                                                Some(Action::TrayMenu(item.address.clone()));
                                        }
                                    });
                                }
                            }
                            if let Some((percent, charging)) = self.battery {
                                let tip = if charging {
                                    "Battery charging"
                                } else {
                                    "Battery"
                                };
                                let button = ui
                                    .button(if wide {
                                        format!("{percent}%")
                                    } else {
                                        String::new()
                                    })
                                    .small()
                                    .icon(if percent <= 15 {
                                        Icon::BatteryLow
                                    } else {
                                        Icon::Battery
                                    })
                                    .tooltip(tip);
                                let button = if percent <= 15 {
                                    button.danger()
                                } else {
                                    button.outline()
                                };
                                if (if wide { button } else { button.icon_only() }).clicked() {
                                    self.action = Some(Action::Control);
                                }
                            }
                            if !self.tray.is_empty() || self.battery.is_some() {
                                divider(ui);
                            }
                            let control = ui
                                .button("Control Center")
                                .icon(Icon::Settings)
                                .outline()
                                .small()
                                .tooltip("Control Center");
                            if (if wide {
                                control.icon_end(Icon::ChevronDown)
                            } else {
                                control.icon_only()
                            })
                            .clicked()
                            {
                                self.action = Some(Action::Control);
                            }
                        });
                });
            ui.separator();
        });
        self.menu(ui);
        if self.demo
            && let Some(Action::Activate(id)) = self.action
        {
            for space in &mut self.spaces {
                space.active = space.id == id
            }
            self.action = None;
            ui.request_repaint();
        }
    }
}

// Native desktop preview: never spawn programs, use system controls or connect to D-Bus.
pub struct Preview {
    panel: Panel,
    center: Center,
}
impl Preview {
    pub fn new() -> Self {
        Self {
            panel: Panel::new(true),
            center: Center::new(true),
        }
    }
}
impl App for Preview {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.window() != Window::MAIN {
            if ui.key_pressed(Key::Escape) && !self.center.browsing {
                ui.close_window();
                return;
            }
            self.center.ui(ui);
            return;
        }
        self.panel.ui(ui);
        match self.panel.action.take() {
            Some(Action::Control) => {
                let id = Window::named("control");
                if !ui.is_window_open(id) {
                    self.center = Center::new(true);
                }
                ui.open_window(
                    id,
                    Options::new("Mote Control Center · Preview")
                        .size(W, H)
                        .theme(crate::theme(true)),
                );
            }
            Some(Action::Launch) => {
                self.panel.message = if self.panel.message.is_none() {
                    Some("Preview: Launcher".into())
                } else {
                    None
                };
                ui.request_repaint();
            }
            _ => {}
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn bar(width: u32) -> Harness<Panel> {
        Harness::with(
            Setup::new().size(width, HEIGHT).theme(crate::theme(true)),
            Panel::new(true),
        )
    }
    #[test]
    fn setting_only_accepts_known_names() {
        assert_eq!(configured_launcher("fuzzel\n"), Some("fuzzel".into()));
        assert_eq!(
            configured_launcher("mote-launcher"),
            Some("mote-launcher".into())
        );
        assert!(configured_launcher("auto").is_none());
        assert!(configured_launcher("fuzzel --arg").is_none());
        assert!(configured_launcher("/tmp/untrusted").is_none());
    }
    #[test]
    fn launcher_fallback() {
        use std::io::ErrorKind;
        let mut calls = Vec::new();
        launch_with(None, |exe| {
            calls.push(exe.to_string_lossy().into_owned());
            if exe == "fuzzel" {
                Err(ErrorKind::NotFound.into())
            } else {
                Ok(())
            }
        })
        .unwrap();
        assert_eq!(calls, ["fuzzel", "mote-launcher"]);
        let mut count = 0;
        let out = launch_with(Some("custom".into()), |exe| {
            assert_eq!(exe, "custom");
            count += 1;
            Err::<(), _>(ErrorKind::NotFound.into())
        });
        assert!(out.is_err());
        assert_eq!(count, 1);
        let status = launch_with(None, |exe| {
            assert_eq!(exe, "fuzzel");
            Ok(1)
        })
        .unwrap();
        assert_eq!(status, 1);
    }
    #[test]
    fn controls() {
        let mut h = bar(1024);
        h.click(Role::Button, "2");
        assert!(h.app.spaces[1].active && !h.app.spaces[0].active);
        h.click(Role::Button, "10:24");
        assert!(h.app.date);
        h.click(Role::Button, "Mote");
        assert_eq!(h.app.action.take(), Some(Action::Launch));
        h.click(Role::Button, "Control Center");
        assert_eq!(h.app.action.take(), Some(Action::Control));
    }
    #[test]
    fn real_bar_does_not_invent_devices() {
        let panel = Panel::new(false);
        assert!(panel.spaces.is_empty() && panel.tray.is_empty());
        assert_eq!(until_next_minute(59, 970), Duration::from_millis(30));
        assert_eq!(until_next_minute(0, 0), Duration::from_secs(60));
    }
    #[test]
    fn tray_and_compact_layout() {
        let mut h = bar(1024);
        h.app.tray.push(Item {
            address: ":1.20/Example".into(),
            title: "Example".into(),
            icon: None,
        });
        h.frame();
        h.click(Role::Button, "Example");
        assert_eq!(
            h.app.action.take(),
            Some(Action::Tray(":1.20/Example".into()))
        );
        h.resize(420, HEIGHT);
        h.click(Role::Button, "Control Center");
        assert_eq!(h.app.action.take(), Some(Action::Control));
    }
    #[test]
    fn idle_wakes_only_for_next_minute() {
        let mut h = Harness::with(
            Setup::new().size(960, HEIGHT).theme(crate::theme(true)),
            Panel::new(false),
        );
        h.frame();
        assert!(!h.output().repaint);
        assert!(h.output().wake.is_some());
    }
    #[test]
    #[ignore = "manual preview export"]
    fn render_panel() {
        let mut h = bar(1024);
        h.settle();
        h.assert_snapshot("panel");
        let mut h = bar(420);
        h.settle();
        h.assert_snapshot("panel-small");
        let dark = mote_style::Style {
            dark: true,
            ..mote_style::Style::default()
        }
        .theme();
        let mut h = Harness::with(
            Setup::new().size(1024, HEIGHT).theme(dark.clone()),
            Panel::new(true),
        );
        h.settle();
        h.assert_snapshot("panel-dark");
        let mut h = Harness::with(
            Setup::new().size(1024, HEIGHT).theme(dark),
            Panel::new(true),
        );
        h.app.battery = Some((76, false));
        h.app.tray.push(Item {
            address: ":1.20/Status".into(),
            title: "Status".into(),
            icon: None,
        });
        h.settle();
        h.assert_snapshot("panel-dark-status");
    }
}

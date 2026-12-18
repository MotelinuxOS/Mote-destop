mod devices;
#[cfg(target_os = "linux")]
mod layer;
mod panel;
mod system;
use devices::{Device, Kind, List};
enum Update {
    Status(State),
    Devices(List),
}

use cpui::{App, IconName as Icon, Key, Options, Theme, Ui};
use std::sync::mpsc::{self, Receiver};
use system::{Action, State};

const W: u32 = 408;
const H: u32 = 414;
fn theme(preview: bool) -> Theme {
    if preview {
        mote_style::Style::default()
    } else {
        mote_style::Style::load()
    }
    .theme()
}

struct Center {
    state: State,
    demo: bool,
    initial: bool,
    rx: Option<Receiver<(Update, bool)>>,
    devices: List,
    browsing: bool,
    error: bool,
    pending: Option<Action>,
}

impl Center {
    fn new(demo: bool) -> Self {
        Self {
            state: if demo {
                State::demo()
            } else {
                State::default()
            },
            demo,
            initial: !demo,
            rx: None,
            devices: if demo { List::demo() } else { List::default() },
            browsing: false,
            error: false,
            pending: None,
        }
    }
    fn dispatch(&mut self, ui: &mut Ui<'_>, action: Action) {
        if self.rx.is_some() {
            return;
        }
        self.error = false;
        if self.demo {
            self.state.preview(action);
            ui.request_repaint();
            return;
        }
        self.start(ui, move || {
            let (state, ok) = system::perform(action);
            (Update::Status(state), ok)
        });
    }
    fn start(&mut self, ui: &mut Ui<'_>, work: impl FnOnce() -> (Update, bool) + Send + 'static) {
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        let wake = ui.waker();
        std::thread::spawn(move || {
            let _ = tx.send(work());
            wake.wake();
        });
        ui.request_repaint();
    }
    fn load_devices(&mut self, ui: &mut Ui<'_>, target: Option<Device>) {
        if self.rx.is_some() {
            return;
        }
        self.error = false;
        if self.demo {
            if let Some(device) = target {
                self.devices.preview(&device);
            }
            ui.request_repaint();
        } else {
            self.start(ui, move || {
                let (list, ok) = List::request(target);
                (Update::Devices(list), ok)
            });
        }
    }
    fn device_page(&mut self, ui: &mut Ui<'_>) {
        let busy = self.rx.is_some();
        ui.column().p(20).w_fill().h_fill().gap(12).children(|ui| {
            ui.row().w_fill().items_center().gap(8).children(|ui| {
                if ui.button("Back").ghost().icon(Icon::ArrowLeft).clicked() {
                    self.browsing = false;
                    ui.request_repaint();
                }
                ui.heading("Devices");
                ui.spacer();
                if ui
                    .button("Refresh")
                    .disabled(busy)
                    .icon(Icon::Refresh)
                    .ghost()
                    .clicked()
                {
                    self.load_devices(ui, None);
                }
            });
            ui.text(if busy {
                "Updating devices…"
            } else if self.error {
                "Could not confirm the change. Refresh to retry."
            } else if self.demo {
                "Preview only · No device changes."
            } else {
                "Only saved networks and paired devices."
            })
            .text_sm()
            .muted();
            let mut chosen = None;
            ui.scroll().w_fill().h_fill().children(|ui| {
                ui.column().w_fill().gap(12).children(|ui| {
                    for (name, items, enabled) in [
                        ("Wi-Fi", &self.devices.wifi, self.state.wifi),
                        ("Bluetooth", &self.devices.bluetooth, self.state.bluetooth),
                    ] {
                        ui.card().w_fill().p(14).gap(10).children(|ui| {
                            ui.text(name).font_semibold();
                            if enabled != Some(true) || items.is_none() {
                                ui.text(if enabled == Some(false) {
                                    "Off · Enable in Control Center"
                                } else if busy {
                                    "Reading…"
                                } else {
                                    "Unavailable"
                                })
                                .muted();
                                return;
                            }
                            let Some(list) = items else { return };
                            if list.is_empty() {
                                ui.text("No saved devices").muted();
                            }
                            for device in list {
                                ui.key((name, &device.id), |ui| {
                                    ui.row().w_fill().gap(8).items_center().children(|ui| {
                                        ui.icon(if device.kind == Kind::Wifi {
                                            Icon::Wifi
                                        } else {
                                            Icon::Bluetooth
                                        });
                                        let mut short: String =
                                            device.name.chars().take(17).collect();
                                        if short != device.name {
                                            short.push('…')
                                        }
                                        ui.text(&short).tooltip(&device.name);
                                        ui.spacer();
                                        let current = device.active && device.kind == Kind::Wifi;
                                        let label = if current {
                                            "Connected"
                                        } else if device.active {
                                            "Disconnect"
                                        } else {
                                            "Connect"
                                        };
                                        if ui
                                            .button(label)
                                            .small()
                                            .outline()
                                            .disabled(busy || current)
                                            .aria_label(format!("{label} {}", device.name))
                                            .clicked()
                                        {
                                            chosen = Some(device.clone());
                                        }
                                    });
                                });
                            }
                        });
                    }
                });
            });
            if chosen.is_some() {
                self.load_devices(ui, chosen);
            }
        });
    }
    fn level(&mut self, ui: &mut Ui<'_>, sound: bool) {
        let (name, icon, min, reading) = if sound {
            ("Volume", Icon::VolumeHigh, 0, self.state.audio.map(|a| a.0))
        } else {
            ("Brightness", Icon::Sun, 5, self.state.light)
        };
        let mut value = match (sound, self.pending) {
            (true, Some(Action::Volume(n))) | (false, Some(Action::Light(n))) => n,
            _ => reading.unwrap_or(min),
        };
        ui.column().w_fill().gap(4).children(|ui| {
            ui.row().w_fill().gap(8).items_center().children(|ui| {
                ui.icon(icon);
                ui.text(name).font_medium();
                ui.spacer();
                if reading.is_some() {
                    ui.text(format!("{value}%")).tabular_nums(true);
                } else {
                    ui.text("Unavailable").muted();
                }
            });
            let response = ui
                .slider(&mut value, min..=100)
                .aria_label(name)
                .disabled(reading.is_none())
                .response();
            if response.changed() {
                self.pending = Some(if sound {
                    Action::Volume(value)
                } else {
                    Action::Light(value)
                });
            }
            if (response.released() || (response.changed() && !response.pressed()))
                && matches!(
                    (sound, self.pending),
                    (true, Some(Action::Volume(_))) | (false, Some(Action::Light(_)))
                )
                && let Some(action) = self.pending.take()
            {
                self.dispatch(ui, action);
            }
        });
    }
}

fn toggle(ui: &mut Ui<'_>, name: &str, icon: Icon, value: Option<bool>) -> bool {
    ui.button(name)
        .icon(icon)
        .w_fill()
        .large()
        .disabled(value.is_none())
        .variant(if value == Some(true) {
            cpui::ButtonVariant::Primary
        } else {
            cpui::ButtonVariant::Outline
        })
        .tooltip(match value {
            Some(true) => "On",
            Some(false) => "Off",
            None => "Unavailable",
        })
        .clicked()
}
impl App for Center {
    fn ui(&mut self, ui: &mut Ui<'_>) {
        if ui.key_pressed(Key::Escape) {
            if self.browsing {
                self.browsing = false;
                ui.request_repaint();
                return;
            }
            ui.quit();
            return;
        }
        if self.initial {
            self.initial = false;
            self.dispatch(ui, Action::Refresh);
        }
        if let Some(rx) = &self.rx {
            match rx.try_recv() {
                Ok((state, ok)) => {
                    self.rx = None;
                    match state {
                        Update::Status(data) => self.state = data,
                        Update::Devices(list) => self.devices = list,
                    }
                    self.error = !ok;
                }
                Err(mpsc::TryRecvError::Disconnected) => {
                    self.rx = None;
                    self.error = true
                }
                _ => {}
            }
        }
        if self.browsing {
            self.device_page(ui);
            return;
        }
        let busy = self.rx.is_some();
        ui.scroll().w_fill().h_fill().children(|ui| {
            ui.column()
                .w_fill()
                .p(20)
                .gap(14)
                .disabled(busy)
                .children(|ui| {
                    ui.row().w_fill().items_center().gap(8).children(|ui| {
                        ui.heading("Control Center");
                        ui.spacer();
                        if self.demo {
                            ui.text("Preview").muted();
                        }
                        if ui
                            .button("Devices")
                            .small()
                            .outline()
                            .icon_end(Icon::ChevronRight)
                            .clicked()
                        {
                            self.browsing = true;
                            self.load_devices(ui, None);
                        }
                        if ui
                            .button("Refresh")
                            .icon(Icon::Refresh)
                            .icon_only()
                            .tooltip("Refresh")
                            .ghost()
                            .clicked()
                        {
                            self.dispatch(ui, Action::Refresh);
                        }
                    });
                    ui.row().gap(10).w_fill().children(|ui| {
                        if toggle(ui, "Wi-Fi", Icon::Wifi, self.state.wifi) {
                            self.dispatch(ui, Action::Wifi(self.state.wifi != Some(true)));
                        }
                        if toggle(ui, "Bluetooth", Icon::Bluetooth, self.state.bluetooth) {
                            self.dispatch(
                                ui,
                                Action::Bluetooth(self.state.bluetooth != Some(true)),
                            );
                        }
                    });
                    ui.card().w_fill().p(16).gap(12).children(|ui| {
                        self.level(ui, false);
                        self.level(ui, true);
                        if let Some((_, muted)) = self.state.audio
                            && ui
                                .button(if muted { "Unmute" } else { "Mute" })
                                .icon(if muted { Icon::VolumeOff } else { Icon::Volume })
                                .small()
                                .outline()
                                .clicked()
                        {
                            self.dispatch(ui, Action::Mute(!muted));
                        }
                    });
                    ui.card().w_fill().p(14).gap(10).children(|ui| {
                        ui.row().gap(8).items_center().children(|ui| {
                            ui.icon(Icon::Battery);
                            ui.text("Power mode").font_medium();
                        });
                        ui.row().gap(6).w_fill().children(|ui| {
                            for (label, id) in [
                                ("Saver", "power-saver"),
                                ("Balanced", "balanced"),
                                ("Performance", "performance"),
                            ] {
                                let selected = self.state.profile.as_deref() == Some(id);
                                let b = ui
                                    .button(label)
                                    .small()
                                    .disabled(self.state.profile.is_none());
                                if (if selected { b.primary() } else { b.outline() }).clicked()
                                    && !selected
                                {
                                    self.dispatch(ui, Action::Profile(id));
                                }
                            }
                        });
                    });
                    ui.text(if busy {
                        "Reading device status…"
                    } else if self.error {
                        "Change not confirmed. Refresh to check."
                    } else if self.demo {
                        "Preview only · Your device is not affected."
                    } else {
                        "Unavailable controls are disabled."
                    })
                    .text_sm()
                    .muted();
                });
        });
    }
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut demo = !cfg!(target_os = "linux");
    let mut bar = false;
    let mut popup = false;
    for arg in std::env::args().skip(1) {
        match arg.as_str() {
            "--panel" => bar = true,
            "--popup" => popup = true,
            "--preview" => demo = true,
            "-h" | "--help" => {
                println!(
                    "mote-shell [--panel | --popup] [--preview]\nDefault: control center window. --preview never changes the system."
                );
                return Ok(());
            }
            _ => return Err(format!("Unknown option: {arg}").into()),
        }
    }
    if bar && popup {
        return Err("Choose --panel or --popup, not both".into());
    }
    if bar {
        #[cfg(target_os = "linux")]
        if !demo {
            return layer::run(false, true);
        }
        cpui::run(
            Options::new("Mote Panel · Preview")
                .size(1024, panel::HEIGHT)
                .min_size(360, panel::HEIGHT)
                .theme(theme(true)),
            panel::Preview::new(),
        )?;
        return Ok(());
    }
    #[cfg(target_os = "linux")]
    if popup {
        return layer::run(demo, false);
    }
    cpui::run(
        Options::new("Mote Control Center")
            .app_id("org.motelinux.Control")
            .size(W, H)
            .min_size(W, 300)
            .theme(theme(demo)),
        Center::new(demo),
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    fn preview() -> Harness<Center> {
        Harness::with(
            Setup::new().size(W, H).theme(theme(true)),
            Center::new(true),
        )
    }
    #[test]
    fn sliders_commit_on_release() {
        let mut h = preview();
        h.press_at((188., 212.));
        h.move_to((304., 212.));
        assert_eq!(h.app.state.audio, Some((45, false)));
        h.release_at((304., 212.));
        assert!(h.app.state.audio.unwrap().0 > 70);
        h.click_at((105., 164.));
        assert!(h.app.state.light.unwrap() < 40);
        assert!(h.app.pending.is_none());
    }
    #[test]
    fn controls() {
        let mut h = preview();
        h.click(Role::Button, "Wi-Fi");
        assert_eq!(h.app.state.wifi, Some(false));
        h.click(Role::Button, "Bluetooth");
        assert_eq!(h.app.state.bluetooth, Some(true));
        h.click(Role::Button, "Mute");
        assert_eq!(h.app.state.audio, Some((45, true)));
        h.click(Role::Button, "Saver");
        assert_eq!(h.app.state.profile.as_deref(), Some("power-saver"));
        assert!(h.app.rx.is_none());
    }
    #[test]
    fn device_navigation() {
        let mut h = preview();
        h.click(Role::Button, "Bluetooth");
        h.click(Role::Button, "Devices");
        h.click(Role::Button, "Connect Home");
        assert!(h.app.devices.wifi.as_ref().unwrap()[1].active);
        h.click(Role::Button, "Disconnect Keyboard");
        assert!(!h.app.devices.bluetooth.as_ref().unwrap()[1].active);
        h.click(Role::Button, "Back");
        assert!(!h.app.browsing);
        assert!(h.app.rx.is_none());
    }
    #[test]
    #[ignore = "manual preview export"]
    fn render() {
        let mut h = preview();
        h.settle();
        h.assert_snapshot("control");
        h.click(Role::Button, "Bluetooth");
        h.click(Role::Button, "Devices");
        h.move_to((1., 1.));
        h.settle();
        h.assert_snapshot("devices");
    }
}

//! Wayland panel and transient control hosts. CPUI owns widgets; SCTK owns the surface and SHM buffers.
mod tray;
mod watcher;
mod workspace;
use crate::{
    Center, H, W,
    panel::{self, Action, Panel},
    theme,
};
use std::sync::mpsc::{self, Receiver};
enum Notice {
    Tray(Vec<panel::Item>),
    TrayMenu {
        address: String,
        items: Option<Vec<panel::MenuEntry>>,
    },
    Failed(&'static str),
    Completed,
}

use calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic, ping::make_ping};
use calloop_wayland_source::WaylandSource;
use cpui::{Context, Key, Offscreen, Waker};
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState, SurfaceData},
    delegate_compositor, delegate_layer, delegate_output, delegate_pointer, delegate_registry,
    delegate_seat, delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{
        Capability, SeatHandler, SeatState,
        pointer::{
            CursorIcon, PointerEvent, PointerEventKind, PointerHandler, ThemeSpec, ThemedPointer,
        },
    },
    shell::{
        WaylandSurface,
        wlr_layer::{
            Anchor, KeyboardInteractivity, Layer, LayerShell, LayerShellHandler, LayerSurface,
            LayerSurfaceConfigure,
        },
    },
    shm::{Shm, ShmHandler, slot::SlotPool},
};
use std::{
    error::Error,
    os::{
        linux::net::SocketAddrExt,
        unix::net::{SocketAddr, UnixDatagram},
    },
    time::{Duration, Instant},
};
use wayland_client::{
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
    globals::registry_queue_init,
    protocol::{
        wl_keyboard::{self, WlKeyboard},
        wl_output::{self, WlOutput},
        wl_pointer::WlPointer,
        wl_seat::WlSeat,
        wl_shm,
        wl_surface::WlSurface,
    },
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Q = QueueHandle<Host>;
struct Host {
    registry: RegistryState,
    compositor: CompositorState,
    outputs: OutputState,
    seats: SeatState,
    shm: Shm,
    pool: SlotPool,
    layer: LayerSurface,
    keyboard: Option<WlKeyboard>,
    pointer: Option<ThemedPointer>,
    app: Center,
    panel: Option<Panel>,
    workspaces: workspace::Workspaces,
    notices: Receiver<Notice>,
    sender: mpsc::Sender<Notice>,
    wake_ui: Waker,
    launcher_running: bool,
    ctx: Context,
    target: Option<Offscreen>,
    scale: i32,
    size: (u32, u32),
    ready: bool,
    dirty: bool,
    exit: bool,
    wake: Option<Instant>,
}

// Abstract socket disappears on exit, including crashes. No PID files or signals.
fn toggle_socket(demo: bool, bar: bool) -> Result<Option<UnixDatagram>> {
    use std::hash::{DefaultHasher, Hash, Hasher};
    let mut hash = DefaultHasher::new();
    (
        std::env::var_os("XDG_RUNTIME_DIR"),
        std::env::var_os("WAYLAND_DISPLAY"),
        demo,
        bar,
    )
        .hash(&mut hash);
    let addr = SocketAddr::from_abstract_name(format!("mote-control-{:x}", hash.finish()))?;
    match UnixDatagram::bind_addr(&addr) {
        Ok(s) => Ok(Some(s)),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
            if bar {
                return Err("Mote Panel already running".into());
            }
            let socket = UnixDatagram::unbound()?;
            socket.set_nonblocking(true)?;
            socket.send_to_addr(b"close", &addr)?;
            Ok(None)
        }
        Err(e) => Err(e.into()),
    }
}

pub fn run(demo: bool, bar: bool) -> Result<()> {
    let Some(socket) = toggle_socket(demo, bar)? else {
        return Ok(());
    };
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Host>(&conn)?;
    let q = queue.handle();
    let compositor = CompositorState::bind(&globals, &q)?;
    let shell = LayerShell::bind(&globals, &q)?;
    let shm = Shm::bind(&globals, &q)?;
    let pool = SlotPool::new((W * H * 4) as usize, &shm)?;
    let layer = shell.create_layer_surface(
        &q,
        compositor.create_surface(&q),
        Layer::Top,
        Some(if bar { "mote-panel" } else { "mote-control" }),
        None,
    );
    let mut workspaces = workspace::Workspaces::default();
    if bar {
        layer.set_anchor(Anchor::TOP | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, panel::HEIGHT);
        layer.set_exclusive_zone(panel::HEIGHT as i32);
        layer.set_keyboard_interactivity(KeyboardInteractivity::None);
        workspaces.manager = globals.bind(&q, 1..=1, ()).ok();
    } else {
        layer.set_anchor(Anchor::TOP | Anchor::RIGHT);
        layer.set_size(W, H);
        layer.set_margin(8, 10, 0, 0);
        layer.set_exclusive_zone(0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
    }
    let mut events = EventLoop::<Host>::try_new()?;
    let (ping, source) = make_ping()?;
    events
        .handle()
        .insert_source(source, |_, _, p| p.dirty = true)?;
    events.handle().insert_source(
        Generic::new(socket, Interest::READ, Mode::Level),
        |_, sock, p| {
            let mut msg = [0; 6];
            if sock.recv(&mut msg)? == 5 && &msg[..5] == b"close" && p.panel.is_none() {
                p.exit = true;
            }
            Ok(PostAction::Continue)
        },
    )?;
    let mut palette = theme(demo);
    palette.motion = 0.;
    let mut ctx = Context::new(palette);
    let wake_ui = Waker::new(move || ping.ping());
    ctx.set_waker(wake_ui.clone());
    let (sender, notices) = mpsc::channel();
    if bar {
        tray::start(sender.clone(), wake_ui.clone());
    }
    let mut popup = Host {
        registry: RegistryState::new(&globals),
        compositor,
        outputs: OutputState::new(&globals, &q),
        seats: SeatState::new(&globals, &q),
        shm,
        pool,
        layer,
        keyboard: None,
        pointer: None,
        app: Center::new(demo),
        panel: bar.then(|| Panel::new(false)),
        workspaces,
        sender,
        notices,
        wake_ui,
        launcher_running: false,
        ctx,
        target: None,
        scale: 1,
        size: (W, H),
        ready: false,
        dirty: false,
        exit: false,
        wake: None,
    };
    popup.layer.commit();
    queue.roundtrip(&mut popup)?;
    WaylandSource::new(conn, queue).insert(events.handle())?;
    while !popup.exit {
        if popup.ready && (popup.dirty || popup.wake.is_some_and(|when| when <= Instant::now())) {
            popup.draw()?;
        }
        if popup.exit {
            break;
        }
        let timeout = if popup.dirty && popup.ready {
            Some(Duration::from_millis(16))
        } else {
            popup
                .wake
                .map(|when| when.saturating_duration_since(Instant::now()))
        };
        events.dispatch(timeout, &mut popup)?;
    }
    Ok(())
}
impl Host {
    fn draw(&mut self) -> Result<()> {
        self.dirty = false;
        let (w, h) = self.size;
        if self.target.is_none() {
            self.target = Some(Offscreen::new(w as f32, h as f32, self.scale as f32)?);
        }
        let target = self.target.as_mut().unwrap();
        let frame = if let Some(panel) = &mut self.panel {
            for msg in self.notices.try_iter() {
                match msg {
                    Notice::Tray(items) => panel.tray = items,
                    Notice::TrayMenu { address, items } => {
                        panel.menu_result(&address, items);
                    }
                    Notice::Completed => self.launcher_running = false,
                    Notice::Failed(text) => {
                        panel.message = Some(text.into());
                    }
                }
            }
            self.ctx.frame(target, panel)
        } else {
            self.ctx.frame(target, &mut self.app)
        };
        self.exit |= frame.quit || frame.close_window;
        self.wake = frame.wake;
        self.dirty = frame.repaint;
        if self.exit {
            return Ok(());
        }
        let shot = target.snapshot();
        let (width, height) = (shot.width as i32, shot.height as i32);
        let (buf, bytes) =
            self.pool
                .create_buffer(width, height, width * 4, wl_shm::Format::Xrgb8888)?;
        for (dst, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&shot.pixels) {
            dst.copy_from_slice(&pixel.to_ne_bytes())
        }
        let surf = self.layer.wl_surface();
        surf.set_buffer_scale(self.scale);
        surf.damage(0, 0, w as i32, h as i32);
        buf.attach_to(surf)?;
        self.layer.commit();
        if let Some(panel) = &mut self.panel
            && let Some(action) = panel.action.take()
        {
            panel.message = None;
            self.dirty = true;
            let tx = self.sender.clone();
            let wake = self.wake_ui.clone();
            match action {
                Action::Activate(id) => self.workspaces.activate(id),
                Action::Control => {
                    std::thread::spawn(move || {
                        if let Err(err) = run(false, false) {
                            eprintln!("Mote control: {err}");
                            let _ = tx.send(Notice::Failed("Control unavailable"));
                            wake.wake();
                        }
                    });
                }
                Action::Launch if !self.launcher_running => {
                    self.launcher_running = true;
                    std::thread::spawn(move || {
                        let result =
                            crate::panel::launch_with(crate::panel::launcher_preference(), |exe| {
                                std::process::Command::new(exe).status()
                            });
                        if result.is_err() {
                            let _ = tx.send(Notice::Failed("Launcher unavailable"));
                        }
                        let _ = tx.send(Notice::Completed);
                        wake.wake();
                    });
                }
                Action::Launch => {}
                Action::Tray(address) => tray::activate(address, tx, wake),
                Action::TrayMenu(address) => tray::context_menu(address, tx, wake),
                Action::TrayMenuEvent(id) => {
                    if let Some((_, address)) = panel.menu_target.clone() {
                        tray::menu_event(address, id, tx, wake);
                    }
                }
            }
        }
        Ok(())
    }
}
impl CompositorHandler for Host {
    fn scale_factor_changed(&mut self, _: &Connection, _: &Q, s: &WlSurface, factor: i32) {
        if s == self.layer.wl_surface() {
            self.scale = factor.clamp(1, 4);
            self.target = None;
            self.dirty = true;
        }
    }
    fn transform_changed(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: wl_output::Transform) {
    }
    fn frame(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: u32) {}
    fn surface_enter(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: &WlOutput) {}
    fn surface_leave(&mut self, _: &Connection, _: &Q, _: &WlSurface, _: &WlOutput) {}
}
impl LayerShellHandler for Host {
    fn closed(&mut self, _: &Connection, _: &Q, _: &LayerSurface) {
        self.exit = true
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &Q,
        _: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (w, h) = c.new_size;
        let size = if self.panel.is_some() {
            (if w == 0 { W } else { w }, panel::HEIGHT)
        } else {
            (
                if w == 0 { W } else { w.min(W) },
                if h == 0 { H } else { h.min(H) },
            )
        };
        if self.size != size {
            self.size = size;
            self.target = None
        }
        self.ready = true;
        self.dirty = true;
    }
}
impl OutputHandler for Host {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
    fn update_output(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
}
impl SeatHandler for Host {
    fn seat_state(&mut self) -> &mut SeatState {
        &mut self.seats
    }
    fn new_seat(&mut self, _: &Connection, _: &Q, _: WlSeat) {}
    fn remove_seat(&mut self, _: &Connection, _: &Q, _: WlSeat) {}
    fn new_capability(&mut self, _: &Connection, q: &Q, seat: WlSeat, cap: Capability) {
        match cap {
            Capability::Pointer if self.pointer.is_none() => {
                self.pointer = self
                    .seats
                    .get_pointer_with_theme::<Self, SurfaceData>(
                        q,
                        &seat,
                        self.shm.wl_shm(),
                        self.compositor.create_surface(q),
                        ThemeSpec::System,
                    )
                    .ok()
            }
            Capability::Keyboard if self.keyboard.is_none() => {
                self.keyboard = Some(seat.get_keyboard(q, ()))
            }
            _ => {}
        }
    }
    fn remove_capability(&mut self, _: &Connection, _: &Q, _: WlSeat, cap: Capability) {
        match cap {
            Capability::Pointer => self.pointer = None,
            Capability::Keyboard => {
                if let Some(k) = self.keyboard.take()
                    && k.version() >= 3
                {
                    k.release()
                }
            }
            _ => {}
        }
    }
}
impl PointerHandler for Host {
    fn pointer_frame(&mut self, conn: &Connection, _: &Q, _: &WlPointer, events: &[PointerEvent]) {
        for e in events {
            if &e.surface != self.layer.wl_surface() {
                continue;
            }
            let input = &mut self.ctx.input;
            input.pointer = Some((e.position.0 as f32, e.position.1 as f32));
            match e.kind {
                PointerEventKind::Enter { .. } => {
                    if let Some(p) = &self.pointer {
                        let _ = p.set_cursor(conn, CursorIcon::Default);
                    }
                }
                PointerEventKind::Leave { .. } => input.pointer = None,
                PointerEventKind::Press { button: 0x110, .. } => {
                    input.pressed = true;
                    input.down = true
                }
                PointerEventKind::Release { button: 0x110, .. } => {
                    input.released = true;
                    input.down = false
                }
                PointerEventKind::Press { button: 0x111, .. } => input.secondary = true,
                PointerEventKind::Axis { vertical, .. } => input.scroll -= vertical.absolute as f32,
                _ => {}
            }
            self.dirty = true;
        }
    }
}
impl Dispatch<WlKeyboard, ()> for Host {
    fn event(
        p: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &Q,
    ) {
        match event {
            wl_keyboard::Event::Leave { surface, .. } if &surface == p.layer.wl_surface() => {
                p.exit = true
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                // Non-text navigation only: Linux input-event codes, independent of the keymap.
                let key = match key {
                    1 => Key::Escape,
                    15 => Key::Tab,
                    28 => Key::Enter,
                    57 => Key::Space,
                    103 => Key::Up,
                    105 => Key::Left,
                    106 => Key::Right,
                    108 => Key::Down,
                    _ => return,
                };
                p.ctx.input.push_key(key);
                p.dirty = true;
            }
            _ => {}
        }
    }
}
impl ShmHandler for Host {
    fn shm_state(&mut self) -> &mut Shm {
        &mut self.shm
    }
}
impl ProvidesRegistryState for Host {
    fn registry(&mut self) -> &mut RegistryState {
        &mut self.registry
    }
    registry_handlers![OutputState, SeatState];
}
delegate_registry!(Host);
delegate_shm!(Host);
delegate_layer!(Host);
delegate_pointer!(Host);
delegate_output!(Host);
delegate_seat!(Host);
delegate_compositor!(Host);

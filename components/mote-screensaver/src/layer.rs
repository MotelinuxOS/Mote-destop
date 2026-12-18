//! Minimal Wayland layer-shell host for the Mote Grid idle screensaver.
//! One overlay surface per output, no daemon, no polling. It never authenticates:
//! swaylock remains the lock path. Any real input closes this visual layer.
use super::app::{self, Saver};
use calloop::{EventLoop, Interest, Mode, PostAction, generic::Generic};
use calloop_wayland_source::WaylandSource;
use cpui::{Context, Offscreen, Theme};
use mote_style::Style;
use smithay_client_toolkit::{
    compositor::{CompositorHandler, CompositorState},
    delegate_compositor, delegate_layer, delegate_output, delegate_registry, delegate_seat,
    delegate_shm,
    output::{OutputHandler, OutputState},
    registry::{ProvidesRegistryState, RegistryState},
    registry_handlers,
    seat::{Capability, SeatHandler, SeatState},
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
    env,
    error::Error,
    hash::{DefaultHasher, Hash, Hasher},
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
        wl_pointer::{self, WlPointer},
        wl_seat::WlSeat,
        wl_shm,
        wl_surface::WlSurface,
    },
};

type Result<T> = std::result::Result<T, Box<dyn Error>>;
type Q = QueueHandle<Host>;

struct Surface {
    output: WlOutput,
    layer: LayerSurface,
    target: Option<Offscreen>,
    ctx: Context,
    scale: i32,
    size: (u32, u32),
    ready: bool,
}

struct Host {
    registry: RegistryState,
    compositor: CompositorState,
    outputs: OutputState,
    seats: SeatState,
    shm: Shm,
    pool: SlotPool,
    shell: LayerShell,
    fonts: cpui::FontSet,
    app: Saver,
    theme: Theme,
    surfaces: Vec<Surface>,
    keyboard: Option<WlKeyboard>,
    pointer: Option<WlPointer>,
    wake: Option<Instant>,
    dirty: bool,
    exit: bool,
    started: Instant,
}

fn socket_addr() -> Result<SocketAddr> {
    let mut hash = DefaultHasher::new();
    (
        env::var_os("XDG_RUNTIME_DIR"),
        env::var_os("WAYLAND_DISPLAY"),
    )
        .hash(&mut hash);
    Ok(SocketAddr::from_abstract_name(format!(
        "mote-screensaver-{:x}",
        hash.finish()
    ))?)
}

fn bind_control() -> Result<Option<UnixDatagram>> {
    let addr = socket_addr()?;
    match UnixDatagram::bind_addr(&addr) {
        Ok(socket) => Ok(Some(socket)),
        Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => Ok(None),
        Err(e) => Err(e.into()),
    }
}

pub fn stop() -> Result<()> {
    let addr = socket_addr()?;
    let socket = UnixDatagram::unbound()?;
    let _ = socket.send_to_addr(b"close", &addr);
    // One-shot stop waits briefly for the active layer to release its socket so
    // a following swaylock surface is not raced by a stale overlay.
    for _ in 0..20 {
        match UnixDatagram::bind_addr(&addr) {
            Ok(released) => {
                drop(released);
                break;
            }
            Err(e) if e.kind() == std::io::ErrorKind::AddrInUse => {
                std::thread::sleep(Duration::from_millis(10));
            }
            Err(_) => break,
        }
    }
    Ok(())
}

// One-shot startup guard: never draw a visual idle layer over a real locker.
fn lock_active() -> bool {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return false;
    };
    entries.flatten().any(|entry| {
        std::fs::read_to_string(entry.path().join("comm"))
            .is_ok_and(|comm| matches!(comm.trim(), "swaylock" | "gtklock" | "hyprlock"))
    })
}

pub fn run() -> Result<()> {
    let Some(socket) = bind_control()? else {
        return Ok(());
    };
    if lock_active() {
        return Ok(());
    }
    let conn = Connection::connect_to_env()?;
    let (globals, mut queue) = registry_queue_init::<Host>(&conn)?;
    let q = queue.handle();
    let compositor = CompositorState::bind(&globals, &q)?;
    let shell = LayerShell::bind(&globals, &q)?;
    let shm = Shm::bind(&globals, &q)?;
    let pool = SlotPool::new(1024 * 1024, &shm)?;
    let style = Style::load();
    let (fonts, display) = app::fonts();
    let theme = app::theme(&style);
    let mut host = Host {
        registry: RegistryState::new(&globals),
        compositor,
        outputs: OutputState::new(&globals, &q),
        seats: SeatState::new(&globals, &q),
        shm,
        pool,
        shell,
        fonts,
        app: Saver::new(style, display),
        theme,
        surfaces: Vec::new(),
        keyboard: None,
        pointer: None,
        wake: None,
        dirty: true,
        exit: false,
        started: Instant::now(),
    };
    queue.roundtrip(&mut host)?;
    let mut events = EventLoop::<Host>::try_new()?;
    events.handle().insert_source(
        Generic::new(socket, Interest::READ, Mode::Level),
        |_, sock, host| {
            let mut msg = [0; 6];
            if sock.recv(&mut msg)? == 5 && &msg[..5] == b"close" {
                host.exit = true;
            }
            Ok(PostAction::Continue)
        },
    )?;
    WaylandSource::new(conn, queue).insert(events.handle())?;
    while !host.exit {
        if host.dirty || host.wake.is_some_and(|when| when <= Instant::now()) {
            host.dirty = false;
            host.draw()?;
        }
        if host.exit {
            break;
        }
        let timeout = if host.dirty {
            Some(Duration::from_millis(16))
        } else {
            host.wake
                .map(|when| when.saturating_duration_since(Instant::now()))
        };
        events.dispatch(timeout, &mut host)?;
    }
    Ok(())
}

impl Host {
    fn activity(&mut self) {
        if self.started.elapsed() > Duration::from_millis(200) {
            self.exit = true;
        }
    }

    fn draw(&mut self) -> Result<()> {
        let Host {
            surfaces,
            fonts,
            app,
            pool,
            wake,
            dirty,
            ..
        } = self;
        for surface in surfaces.iter_mut() {
            if !surface.ready || surface.size.0 == 0 || surface.size.1 == 0 {
                continue;
            }
            let (w, h) = surface.size;
            if surface.target.is_none() {
                surface.target = Some(Offscreen::with_fonts(
                    w as f32,
                    h as f32,
                    surface.scale as f32,
                    fonts,
                )?);
            }
            let target = surface.target.as_mut().expect("screensaver target");
            let frame = surface.ctx.frame(target, app);
            *wake = frame.wake;
            *dirty |= frame.repaint;
            let shot = target.snapshot();
            let (width, height) = (shot.width as i32, shot.height as i32);
            let (buf, bytes) =
                pool.create_buffer(width, height, width * 4, wl_shm::Format::Xrgb8888)?;
            for (dst, pixel) in bytes.as_chunks_mut::<4>().0.iter_mut().zip(&shot.pixels) {
                dst.copy_from_slice(&pixel.to_ne_bytes())
            }
            let surf = surface.layer.wl_surface();
            surf.set_buffer_scale(surface.scale);
            surf.damage(0, 0, w as i32, h as i32);
            buf.attach_to(surf)?;
            surface.layer.commit();
        }
        Ok(())
    }

    fn create_surface(&mut self, q: &Q, output: WlOutput) {
        let layer = self.shell.create_layer_surface(
            q,
            self.compositor.create_surface(q),
            Layer::Overlay,
            Some("mote-screensaver"),
            Some(&output),
        );
        layer.set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        layer.set_size(0, 0);
        layer.set_exclusive_zone(0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.commit();
        self.surfaces.push(Surface {
            output,
            layer,
            target: None,
            ctx: Context::new(self.theme.clone()),
            scale: 1,
            size: (0, 0),
            ready: false,
        });
    }
}

impl CompositorHandler for Host {
    fn scale_factor_changed(&mut self, _: &Connection, _: &Q, s: &WlSurface, factor: i32) {
        for surface in &mut self.surfaces {
            if surface.layer.wl_surface() == s {
                surface.scale = factor.clamp(1, 4);
                surface.target = None;
                self.dirty = true;
            }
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
        self.exit = true;
    }
    fn configure(
        &mut self,
        _: &Connection,
        _: &Q,
        layer: &LayerSurface,
        c: LayerSurfaceConfigure,
        _: u32,
    ) {
        let (w, h) = c.new_size;
        let size = (if w == 0 { 1920 } else { w }, if h == 0 { 1080 } else { h });
        if let Some(surface) = self.surfaces.iter_mut().find(|s| &s.layer == layer) {
            if surface.size != size {
                surface.size = size;
                surface.target = None;
            }
            surface.ready = true;
            self.dirty = true;
        }
    }
}

impl OutputHandler for Host {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.outputs
    }
    fn new_output(&mut self, _: &Connection, q: &Q, output: WlOutput) {
        self.create_surface(q, output);
        self.dirty = true;
    }
    fn update_output(&mut self, _: &Connection, _: &Q, _: WlOutput) {}
    fn output_destroyed(&mut self, _: &Connection, _: &Q, output: WlOutput) {
        if let Some(index) = self
            .surfaces
            .iter()
            .position(|surface| surface.output.id() == output.id())
        {
            let surface = self.surfaces.remove(index);
            surface.layer.wl_surface().destroy();
            self.dirty = true;
        }
    }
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
                self.pointer = Some(seat.get_pointer(q, ()))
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
                if let Some(keyboard) = self.keyboard.take()
                    && keyboard.version() >= 3
                {
                    keyboard.release()
                }
            }
            _ => {}
        }
    }
}

impl Dispatch<WlKeyboard, ()> for Host {
    fn event(
        host: &mut Self,
        _: &WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _: &Q,
    ) {
        if matches!(
            event,
            wl_keyboard::Event::Key {
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            }
        ) {
            host.activity();
        }
    }
}

impl Dispatch<WlPointer, ()> for Host {
    fn event(
        host: &mut Self,
        _: &WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        _: &Q,
    ) {
        if matches!(
            event,
            wl_pointer::Event::Motion { .. }
                | wl_pointer::Event::Button { .. }
                | wl_pointer::Event::Axis { .. }
        ) {
            host.activity();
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
delegate_output!(Host);
delegate_seat!(Host);
delegate_compositor!(Host);

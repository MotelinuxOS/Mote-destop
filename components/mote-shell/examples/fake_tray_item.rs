//! Test-only StatusNotifierItem that registers with the watcher, changes its
//! title/icon, and exits so owner-vanish cleanup can be exercised in a VM.
use std::{
    error::Error,
    sync::{Arc, Mutex},
    thread,
    time::Duration,
};
use zbus::{blocking::{Connection, Proxy}, interface, object_server::SignalEmitter};

#[derive(Clone)]
struct Shared {
    title: Arc<Mutex<String>>,
}

struct Item(Shared);

#[interface(name = "org.kde.StatusNotifierItem")]
impl Item {
    #[zbus(property)]
    fn category(&self) -> String {
        "ApplicationStatus".into()
    }

    #[zbus(property)]
    fn id(&self) -> String {
        "mote-fake-tray".into()
    }

    #[zbus(property)]
    fn title(&self) -> String {
        self.0.title.lock().unwrap().clone()
    }

    #[zbus(property)]
    fn status(&self) -> String {
        "Active".into()
    }

    #[zbus(property)]
    fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
        let mut pixels = vec![0_u8; 24 * 24 * 4];
        for (index, pixel) in pixels.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            let ring = (index % 24).abs_diff(12) < 8;
            pixel.copy_from_slice(if ring {
                &[0xac, 0x9a, 0xff, 0xff]
            } else {
                &[0x70, 0xd6, 0xbc, 0xff]
            });
        }
        vec![(24, 24, pixels)]
    }

    fn activate(&self, _x: i32, _y: i32) {}

    #[zbus(signal)]
    async fn new_title(emitter: SignalEmitter<'_>) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn new_icon(emitter: SignalEmitter<'_>) -> zbus::Result<()>;
}

fn main() -> Result<(), Box<dyn Error>> {
    let conn = Connection::session()?;
    let shared = Shared {
        title: Arc::new(Mutex::new("Fake Tray One".into())),
    };
    conn.object_server()
        .at("/StatusNotifierItem", Item(shared.clone()))?;
    conn.request_name("org.mote.FakeTray")?;
    let watcher = Proxy::new(
        &conn,
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
    )?;
    watcher.call_method("RegisterStatusNotifierItem", &("org.mote.FakeTray",))?;
    println!("registered");
    thread::sleep(Duration::from_secs(2));
    *shared.title.lock().unwrap() = "Fake Tray Two".into();
    let emitter = SignalEmitter::new(conn.inner(), "/StatusNotifierItem")?;
    zbus::block_on(Item::new_title(emitter.clone()))?;
    println!("new-title");
    thread::sleep(Duration::from_secs(2));
    zbus::block_on(Item::new_icon(emitter))?;
    println!("new-icon");
    thread::sleep(Duration::from_secs(2));
    Ok(())
}

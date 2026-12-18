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
    let mut args = std::env::args().skip(1);
    let name = args.next().unwrap_or_else(|| "org.mote.FakeTray".into());
    let label = args.next().unwrap_or_else(|| "Fake Tray".into());
    let hold = args
        .next()
        .and_then(|v| v.parse().ok())
        .unwrap_or(2)
        .max(1);
    let burst = args
        .next()
        .and_then(|v| v.parse::<u32>().ok())
        .unwrap_or(1)
        .max(1);
    let conn = Connection::session()?;
    let shared = Shared {
        title: Arc::new(Mutex::new(format!("{label} One"))),
    };
    conn.object_server()
        .at("/StatusNotifierItem", Item(shared.clone()))?;
    conn.request_name(name.as_str())?;
    let watcher = Proxy::new(
        &conn,
        "org.kde.StatusNotifierWatcher",
        "/StatusNotifierWatcher",
        "org.kde.StatusNotifierWatcher",
    )?;
    watcher.call_method("RegisterStatusNotifierItem", &(name.as_str(),))?;
    println!("registered={name}");
    thread::sleep(Duration::from_secs(hold));
    let emitter = SignalEmitter::new(conn.inner(), "/StatusNotifierItem")?;
    if burst > 1 {
        for i in 0..burst {
            *shared.title.lock().unwrap() = format!("{label} {i}");
            zbus::block_on(Item::new_title(emitter.clone()))?;
        }
        println!("burst={name} count={burst}");
    } else {
        *shared.title.lock().unwrap() = format!("{label} Two");
        zbus::block_on(Item::new_title(emitter.clone()))?;
        println!("new-title={name}");
    }
    thread::sleep(Duration::from_secs(hold));
    zbus::block_on(Item::new_icon(emitter))?;
    println!("new-icon={name}");
    thread::sleep(Duration::from_secs(hold));
    Ok(())
}

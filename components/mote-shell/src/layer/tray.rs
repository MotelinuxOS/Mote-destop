//! Host items from an existing StatusNotifierWatcher. Never contend for its bus name.
use super::Notice;
use crate::panel::Item;
use cpui::{Bitmap, Waker};
use std::{sync::mpsc::Sender, time::Duration};
use zbus::blocking::{Connection, Proxy, connection::Builder};

fn session() -> zbus::Result<Connection> {
    Builder::session()?
        .method_timeout(Duration::from_secs(2))
        .build()
}
fn proxy<'a>(bus: &'a Connection, address: &'a str) -> zbus::Result<Proxy<'a>> {
    let (name, path) = address
        .find('/')
        .map(|i| address.split_at(i))
        .unwrap_or((address, "/StatusNotifierItem"));
    Proxy::new(bus, name, path, "org.kde.StatusNotifierItem")
}
fn bitmap(images: Vec<(i32, i32, Vec<u8>)>) -> Option<Bitmap> {
    let (w, h, mut raw) = images
        .into_iter()
        .filter(|(w, h, b)| {
            (1..=256).contains(w) && (1..=256).contains(h) && b.len() == (w * h * 4) as usize
        })
        .min_by_key(|(w, _, _)| w.abs_diff(32))?;
    // SNI stores ARGB pixels in network byte order.
    for pixel in raw.as_chunks_mut::<4>().0 {
        pixel.rotate_left(1)
    }
    Bitmap::from_rgba(w as u32, h as u32, raw)
}
fn watch(tx: Sender<Notice>, wake: Waker) -> zbus::Result<()> {
    let conn = session()?;
    let watcher = zbus::blocking::proxy::Builder::<Proxy<'_>>::new(&conn)
        .destination("org.kde.StatusNotifierWatcher")?
        .path("/StatusNotifierWatcher")?
        .interface("org.kde.StatusNotifierWatcher")?
        .cache_properties(zbus::proxy::CacheProperties::No)
        .build()?;
    let name = format!("org.kde.StatusNotifierHost-{}", std::process::id());
    conn.request_name(name.as_str())?;
    let mut signals = watcher.receive_all_signals()?;
    watcher.call_method("RegisterStatusNotifierHost", &(name.as_str(),))?;
    loop {
        let addresses: Vec<String> = watcher.get_property("RegisteredStatusNotifierItems")?;
        let mut items = vec![];
        for address in addresses.into_iter().take(16) {
            let Ok(item) = proxy(&conn, &address) else {
                continue;
            };
            if item
                .get_property::<String>("Status")
                .is_ok_and(|v| v == "Passive")
            {
                continue;
            }
            let title = item
                .get_property::<String>("Title")
                .ok()
                .filter(|s| !s.is_empty())
                .unwrap_or_else(|| address.clone());
            let icon = item.get_property("IconPixmap").ok().and_then(bitmap);
            items.push(Item {
                address: address.clone(),
                title,
                icon,
            });
        }
        if tx.send(Notice::Tray(items)).is_err() {
            break;
        }
        wake.wake();
        if signals.next().is_none() {
            break;
        }
    }
    Ok(())
}
pub(super) fn start(tx: Sender<Notice>, wake: Waker) {
    std::thread::spawn(move || {
        if let Err(e) = watch(tx, wake) {
            eprintln!("Optional tray unavailable: {e}");
        }
    });
}
pub(super) fn activate(address: String, tx: Sender<Notice>, wake: Waker) {
    std::thread::spawn(move || {
        if session()
            .and_then(|conn| proxy(&conn, &address)?.call_method("Activate", &(0i32, 0i32)))
            .is_err()
        {
            let _ = tx.send(Notice::Failed("Tray action failed"));
            wake.wake();
        }
    });
}

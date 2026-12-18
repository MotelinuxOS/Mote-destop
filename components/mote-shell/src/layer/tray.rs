//! Host items from an existing StatusNotifierWatcher. Never contend for its bus name.
use super::Notice;
use crate::panel::Item;
use cpui::{Bitmap, Waker};
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::{self, Sender},
    time::Duration,
};
use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator, Proxy, connection::Builder},
    message::Type,
};

const ICON_TARGET_PX: i32 = 24;
const ICON_MAX_PX: i32 = 64;
type Pixmap = (i32, i32, Vec<u8>);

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
fn select_pixmap(images: Vec<Pixmap>) -> Option<(i32, i32, Vec<u8>)> {
    images
        .into_iter()
        .filter(|(w, h, b)| {
            (1..=ICON_MAX_PX).contains(w)
                && (1..=ICON_MAX_PX).contains(h)
                && b.len() == (w * h * 4) as usize
        })
        .min_by_key(|(w, _, _)| w.abs_diff(ICON_TARGET_PX))
}
fn pixel_hash(w: i32, h: i32, raw: &[u8]) -> u64 {
    let mut hash = 0xcbf29ce484222325_u64;
    for byte in w
        .to_le_bytes()
        .into_iter()
        .chain(h.to_le_bytes())
        .chain(raw.iter().copied())
    {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x100000001b3);
    }
    hash
}
fn bitmap_from_pixmap(w: i32, h: i32, mut raw: Vec<u8>) -> Option<Bitmap> {
    // SNI stores ARGB pixels in network byte order.
    for pixel in raw.as_chunks_mut::<4>().0 {
        pixel.rotate_left(1)
    }
    Bitmap::from_rgba(w as u32, h as u32, raw)
}
#[derive(Default)]
struct IconCache {
    entries: HashMap<String, (u64, Bitmap)>,
}
impl IconCache {
    fn get(&mut self, address: &str, images: Vec<Pixmap>) -> Option<Bitmap> {
        let (w, h, raw) = select_pixmap(images)?;
        let hash = pixel_hash(w, h, &raw);
        if let Some((cached_hash, bitmap)) = self.entries.get(address)
            && *cached_hash == hash
        {
            return Some(bitmap.clone());
        }
        let bitmap = bitmap_from_pixmap(w, h, raw)?;
        self.entries
            .insert(address.to_owned(), (hash, bitmap.clone()));
        Some(bitmap)
    }
    fn retain(&mut self, addresses: &HashSet<String>) {
        self.entries.retain(|address, _| addresses.contains(address));
    }
}
fn same_items(a: &[Item], b: &[Item]) -> bool {
    a.len() == b.len()
        && a.iter().zip(b).all(|(x, y)| {
            x.address == y.address
                && x.title == y.title
                && match (&x.icon, &y.icon) {
                    (None, None) => true,
                    (Some(x), Some(y)) => x == y,
                    _ => false,
                }
        })
}
enum Event {
    Refresh,
    Ended,
}

fn load_items(
    conn: &Connection,
    watcher: &Proxy<'_>,
    cache: &mut IconCache,
) -> zbus::Result<Vec<Item>> {
    let addresses: Vec<String> = watcher.get_property("RegisteredStatusNotifierItems")?;
    let mut items = vec![];
    let mut seen = HashSet::new();
    for address in addresses.into_iter().take(16) {
        let Ok(item) = proxy(conn, &address) else {
            continue;
        };
        if item
            .get_property::<String>("Status")
            .is_ok_and(|v| v == "Passive")
        {
            continue;
        }
        seen.insert(address.clone());
        let title = item
            .get_property::<String>("Title")
            .ok()
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| address.clone());
        let icon = item
            .get_property::<Vec<Pixmap>>("IconPixmap")
            .ok()
            .and_then(|images| cache.get(&address, images));
        items.push(Item {
            address: address.clone(),
            title,
            icon,
        });
    }
    cache.retain(&seen);
    Ok(items)
}

fn spawn_watcher_events(tx: Sender<Event>) {
    std::thread::spawn(move || {
        let run = || -> zbus::Result<()> {
            let conn = session()?;
            let watcher = zbus::blocking::proxy::Builder::<Proxy<'_>>::new(&conn)
                .destination("org.kde.StatusNotifierWatcher")?
                .path("/StatusNotifierWatcher")?
                .interface("org.kde.StatusNotifierWatcher")?
                .cache_properties(zbus::proxy::CacheProperties::No)
                .build()?;
            let mut signals = watcher.receive_all_signals()?;
            loop {
                if signals.next().is_none() {
                    break;
                }
                if tx.send(Event::Refresh).is_err() {
                    break;
                }
            }
            Ok(())
        };
        let _ = run();
        let _ = tx.send(Event::Ended);
    });
}

fn spawn_item_events(tx: Sender<Event>) {
    std::thread::spawn(move || {
        let Ok(conn) = session() else {
            return;
        };
        let Ok(rule) = MatchRule::builder()
            .msg_type(Type::Signal)
            .interface("org.kde.StatusNotifierItem")
            .map(|b| b.build())
        else {
            return;
        };
        let Ok(mut messages) = MessageIterator::for_match_rule(rule, &conn, Some(64)) else {
            return;
        };
        while let Some(Ok(_)) = messages.next() {
            if tx.send(Event::Refresh).is_err() {
                break;
            }
        }
    });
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
    watcher.call_method("RegisterStatusNotifierHost", &(name.as_str(),))?;
    let (event_tx, event_rx) = mpsc::channel();
    spawn_watcher_events(event_tx.clone());
    spawn_item_events(event_tx);
    let mut cache = IconCache::default();
    let mut last_items: Option<Vec<Item>> = None;
    loop {
        let items = load_items(&conn, &watcher, &mut cache)?;
        let changed = last_items
            .as_deref()
            .is_none_or(|last| !same_items(last, &items));
        if changed {
            if tx.send(Notice::Tray(items.clone())).is_err() {
                break;
            }
            last_items = Some(items);
            wake.wake();
        }
        match event_rx.recv() {
            Ok(Event::Refresh) => {}
            _ => break,
        }
    }
    Ok(())
}
pub(super) fn start(tx: Sender<Notice>, wake: Waker) {
    std::thread::spawn(move || {
        let _watcher = super::watcher::ensure();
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
#[cfg(test)]
mod tests {
    use super::*;

    fn pixmap(w: i32, h: i32, value: u8) -> Pixmap {
        (w, h, vec![value; (w * h * 4) as usize])
    }

    #[test]
    fn pixmap_selection_caps_size_and_prefers_target() {
        let selected = select_pixmap(vec![
            pixmap(256, 256, 1),
            pixmap(32, 32, 2),
            pixmap(16, 16, 3),
        ])
        .expect("candidate");
        assert_eq!((selected.0, selected.1, selected.2[0]), (16, 16, 3));
        assert!(select_pixmap(vec![pixmap(128, 128, 1)]).is_none());
        assert!(select_pixmap(vec![(24, 24, vec![0; 3])]).is_none());
    }

    #[test]
    fn icon_cache_reuses_until_pixels_change_and_drops_removed_items() {
        let mut cache = IconCache::default();
        let first = cache.get("app/a", vec![pixmap(24, 24, 1)]).unwrap();
        let calls_before = cache.entries.len();
        let second = cache.get("app/a", vec![pixmap(24, 24, 1)]).unwrap();
        assert_eq!(first, second);
        assert_eq!(cache.entries.len(), calls_before);
        let changed = cache.get("app/a", vec![pixmap(24, 24, 2)]).unwrap();
        assert_ne!(first, changed);
        cache.get("app/b", vec![pixmap(24, 24, 3)]);
        cache.retain(&HashSet::from(["app/a".to_string()]));
        assert!(cache.entries.contains_key("app/a"));
        assert!(!cache.entries.contains_key("app/b"));
    }

    #[test]
    fn unchanged_items_do_not_request_a_paint() {
        let icon = bitmap_from_pixmap(2, 2, vec![0; 16]);
        let item = |title: &str| Item {
            address: "app/a".into(),
            title: title.into(),
            icon: icon.clone(),
        };
        assert!(same_items(&[item("A")], &[item("A")]));
        assert!(!same_items(&[item("A")], &[item("B")]));
        assert!(!same_items(&[item("A")], &[]));
    }
}

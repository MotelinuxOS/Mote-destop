//! Host items from an existing StatusNotifierWatcher. Never contend for its bus name.
use super::Notice;
use crate::panel::Item;
use cpui::{Bitmap, Waker};
use std::{
    collections::{HashMap, HashSet},
    sync::mpsc::{self, Sender},
    time::{Duration, Instant},
};
use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator, Proxy, connection::Builder},
    message::Type,
    zvariant::OwnedValue,
};

const ICON_TARGET_PX: i32 = 24;
const ICON_MAX_PX: i32 = 64;
const MAX_TITLE_CHARS: usize = 120;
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
    fn remove(&mut self, address: &str) {
        self.entries.remove(address);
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
    Item { sender: String, path: String },
    Ended,
}

fn address_parts(address: &str) -> Option<(&str, &str)> {
    let index = address.find('/')?;
    let (bus, path) = address.split_at(index);
    (!bus.is_empty() && path.starts_with('/')).then_some((bus, path))
}

fn unique_owner(conn: &Connection, bus: &str) -> Option<String> {
    if bus.starts_with(':') {
        return Some(bus.to_owned());
    }
    let dbus = Proxy::new(
        conn,
        "org.freedesktop.DBus",
        "/org/freedesktop/DBus",
        "org.freedesktop.DBus",
    )
    .ok()?;
    let reply = dbus.call_method("GetNameOwner", &(bus,)).ok()?;
    reply.body().deserialize::<String>().ok()
}

fn clean_title(address: &str, title: Option<String>) -> String {
    let cleaned: String = title
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_TITLE_CHARS)
        .collect();
    let cleaned = cleaned.trim();
    if cleaned.is_empty() {
        address.to_owned()
    } else {
        cleaned.to_owned()
    }
}

fn property<T: TryFrom<OwnedValue>>(
    props: &HashMap<String, OwnedValue>,
    name: &str,
) -> Option<T> {
    let value = props.get(name)?.try_clone().ok()?;
    T::try_from(value).ok()
}

fn get_all_item(
    conn: &Connection,
    address: &str,
) -> Option<(Option<String>, Option<String>, Option<Vec<Pixmap>>)> {
    let (bus, path) = address_parts(address)?;
    let props = Proxy::new(
        conn,
        bus,
        path,
        "org.freedesktop.DBus.Properties",
    )
    .ok()?;
    let reply = props
        .call_method("GetAll", &("org.kde.StatusNotifierItem",))
        .ok()?;
    let map: HashMap<String, OwnedValue> = reply.body().deserialize().ok()?;
    let status = if map.contains_key("Status") {
        Some(property::<String>(&map, "Status")?)
    } else {
        None
    };
    let title = if map.contains_key("Title") {
        Some(property::<String>(&map, "Title")?)
    } else {
        None
    };
    let icon = if map.contains_key("IconPixmap") {
        Some(property::<Vec<Pixmap>>(&map, "IconPixmap")?)
    } else {
        None
    };
    Some((status, title, icon))
}

fn load_item(
    conn: &Connection,
    address: &str,
    cache: &mut IconCache,
) -> zbus::Result<Option<Item>> {
    let (status, title, images) = if let Some(all) = get_all_item(conn, address) {
        all
    } else {
        let item = proxy(conn, address)?;
        (
            item.get_property::<String>("Status").ok(),
            item.get_property::<String>("Title").ok(),
            item.get_property::<Vec<Pixmap>>("IconPixmap").ok(),
        )
    };
    if status.is_some_and(|v| v == "Passive") {
        return Ok(None);
    }
    let title = clean_title(address, title);
    let icon = images.and_then(|images| cache.get(address, images));
    Ok(Some(Item {
        address: address.to_owned(),
        title,
        icon,
    }))
}

fn load_items(
    conn: &Connection,
    watcher: &Proxy<'_>,
    cache: &mut IconCache,
    owners: &mut HashMap<(String, String), String>,
) -> zbus::Result<Vec<Item>> {
    let addresses: Vec<String> = watcher.get_property("RegisteredStatusNotifierItems")?;
    let mut items = vec![];
    let mut seen = HashSet::new();
    let mut next_owners = HashMap::new();
    for address in addresses.into_iter().take(16) {
        if let Some((bus, path)) = address_parts(&address)
            && let Some(owner) = unique_owner(conn, bus)
        {
            next_owners.insert((owner, path.to_owned()), address.clone());
        }
        let Ok(maybe_item) = load_item(conn, &address, cache) else {
            continue;
        };
        let Some(item) = maybe_item else {
            continue;
        };
        seen.insert(address);
        items.push(item);
    }
    cache.retain(&seen);
    *owners = next_owners;
    Ok(items)
}

fn spawn_watcher_events(tx: mpsc::SyncSender<Event>) {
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

fn spawn_item_events(tx: mpsc::SyncSender<Event>) {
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
        while let Some(Ok(message)) = messages.next() {
            let header = message.header();
            let (Some(sender), Some(path)) = (header.sender(), header.path()) else {
                continue;
            };
            let _ = tx.try_send(Event::Item {
                sender: sender.to_string(),
                path: path.to_string(),
            });
        }
    });
}

const TRAY_RETRY_START: Duration = Duration::from_millis(500);
const TRAY_RETRY_MAX: Duration = Duration::from_secs(5);
const COALESCE_WINDOW: Duration = Duration::from_millis(50);
const RECONCILE_QUIET: Duration = Duration::from_millis(300);
const RECONCILE_MAX: Duration = Duration::from_secs(2);

fn next_backoff(current: Duration) -> Duration {
    (current * 2).min(TRAY_RETRY_MAX)
}

// Ok(true) means the watcher/event stream ended and the caller may retry;
// Ok(false) means the UI receiver is gone and the tray thread should stop.
fn watch(tx: Sender<Notice>, wake: Waker) -> zbus::Result<bool> {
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
    let (event_tx, event_rx) = mpsc::sync_channel(64);
    spawn_watcher_events(event_tx.clone());
    spawn_item_events(event_tx);
    let mut cache = IconCache::default();
    let mut owners = HashMap::new();
    let mut items: Vec<Item> = Vec::new();
    let mut last_items: Option<Vec<Item>> = None;
    let mut pending: HashSet<String> = HashSet::new();
    let mut need_full = true;
    let mut dirty = true;
    let mut flush_at = Some(Instant::now());
    let mut reconcile_at: Option<Instant> = None;
    let mut reconcile_deadline: Option<Instant> = None;
    loop {
        let now = Instant::now();
        if need_full || (!pending.is_empty() && flush_at.is_some_and(|due| due <= now)) {
            if let Some(due) = flush_at
                && due > now
                && !need_full
            {
                // Wait for the coalescing window to expire before flushing item updates.
            } else if need_full {
                items = load_items(&conn, &watcher, &mut cache, &mut owners)?;
                pending.clear();
                need_full = false;
                flush_at = None;
                reconcile_at = None;
                reconcile_deadline = None;
                dirty = true;
            } else {
                for address in pending.drain() {
                    match load_item(&conn, &address, &mut cache) {
                        Ok(Some(item)) => {
                            if let Some(existing) =
                                items.iter_mut().find(|i| i.address == address)
                            {
                                *existing = item;
                            } else {
                                items.push(item);
                            }
                        }
                        Ok(None) => {
                            items.retain(|item| item.address != address);
                            cache.remove(&address);
                        }
                        Err(_) => {}
                    }
                }
                flush_at = None;
                dirty = true;
                if reconcile_at.is_none() {
                    reconcile_at = Some(Instant::now() + RECONCILE_QUIET);
                }
            }
        }
        if (reconcile_at.is_some_and(|due| due <= Instant::now())
            || reconcile_deadline.is_some_and(|due| due <= Instant::now()))
            && !need_full
            && pending.is_empty()
            && flush_at.is_none()
        {
            items = load_items(&conn, &watcher, &mut cache, &mut owners)?;
            reconcile_at = None;
            reconcile_deadline = None;
            dirty = true;
        }
        if dirty {
            let changed = last_items
                .as_deref()
                .is_none_or(|last| !same_items(last, &items));
            if changed {
                if tx.send(Notice::Tray(items.clone())).is_err() {
                    return Ok(false);
                }
                last_items = Some(items.clone());
                wake.wake();
            }
            dirty = false;
        }
        let wait_until = [flush_at, reconcile_at, reconcile_deadline]
            .into_iter()
            .flatten()
            .min();
        let timeout = wait_until.map(|when| when.saturating_duration_since(Instant::now()));
        let first = match timeout {
            Some(timeout) => match event_rx.recv_timeout(timeout) {
                Ok(event) => Some(event),
                Err(mpsc::RecvTimeoutError::Timeout) => None,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            },
            None => match event_rx.recv() {
                Ok(event) => Some(event),
                Err(_) => break,
            },
        };
        let mut events = Vec::new();
        if let Some(event) = first {
            events.push(event);
            while let Ok(event) = event_rx.try_recv() {
                events.push(event);
            }
        }
        let mut ended = false;
        for event in events {
            let now = Instant::now();
            match event {
                Event::Refresh => {
                    need_full = true;
                }
                Event::Item { sender, path } => {
                    if let Some(address) = owners.get(&(sender, path)).cloned() {
                        pending.insert(address);
                    }
                    reconcile_at = Some(now + RECONCILE_QUIET);
                    reconcile_deadline.get_or_insert(now + RECONCILE_MAX);
                }
                Event::Ended => {
                    ended = true;
                }
            }
        }
        if ended {
            return Ok(true);
        }
        if (need_full || !pending.is_empty()) && flush_at.is_none() {
            flush_at = Some(Instant::now() + COALESCE_WINDOW);
        }
    }
    #[allow(unreachable_code)]
    Ok(true)
}
pub(super) fn start(tx: Sender<Notice>, wake: Waker) {
    std::thread::spawn(move || {
        let mut backoff = TRAY_RETRY_START;
        loop {
            let watcher = super::watcher::ensure();
            let outcome = watch(tx.clone(), wake.clone());
            drop(watcher);
            match outcome {
                Ok(false) => break,
                Ok(true) => {
                    backoff = TRAY_RETRY_START;
                }
                Err(e) => {
                    eprintln!("Optional tray unavailable (retrying): {e}");
                }
            }
            std::thread::sleep(backoff);
            backoff = next_backoff(backoff);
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

pub(super) fn context_menu(address: String, tx: Sender<Notice>, wake: Waker) {
    std::thread::spawn(move || {
        if session()
            .and_then(|conn| proxy(&conn, &address)?.call_method("ContextMenu", &(0i32, 0i32)))
            .is_err()
        {
            let _ = tx.send(Notice::Failed("Tray menu failed"));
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
    fn retry_backoff_is_capped() {
        assert_eq!(next_backoff(TRAY_RETRY_START), Duration::from_secs(1));
        assert_eq!(next_backoff(Duration::from_secs(4)), TRAY_RETRY_MAX);
        assert_eq!(next_backoff(TRAY_RETRY_MAX), TRAY_RETRY_MAX);
    }

    #[test]
    fn titles_are_bounded_and_control_characters_removed() {
        assert_eq!(clean_title("app/a", None), "app/a");
        assert_eq!(clean_title("app/a", Some("  Hello\u{7}\nWorld  ".into())), "HelloWorld");
        let long = "x".repeat(MAX_TITLE_CHARS + 20);
        assert_eq!(clean_title("app/a", Some(long)).chars().count(), MAX_TITLE_CHARS);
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

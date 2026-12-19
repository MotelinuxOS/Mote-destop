//! Standard org.kde.StatusNotifierWatcher host, owned only when no other watcher exists.
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};
use zbus::{
    MatchRule,
    blocking::{Connection, MessageIterator},
    fdo::RequestNameFlags,
    interface,
    message::{Header, Type},
    object_server::SignalEmitter,
};

const BUS_NAME: &str = "org.kde.StatusNotifierWatcher";
const OBJECT_PATH: &str = "/StatusNotifierWatcher";
const MAX_ITEMS: usize = 64;
const MAX_HOSTS: usize = 8;

#[derive(Default)]
struct State {
    items: BTreeSet<String>,
    hosts: BTreeSet<String>,
}

fn normalize_address(sender: Option<&str>, service: &str) -> Option<String> {
    let service = service.trim();
    if service.is_empty() || service.len() > 512 || service.chars().any(char::is_control) {
        return None;
    }
    if service.starts_with('/') {
        if service.chars().any(char::is_whitespace) {
            return None;
        }
        let sender = sender?;
        return Some(format!("{sender}{service}"));
    }
    if service.contains('/') || service.chars().any(char::is_whitespace) {
        return None;
    }
    Some(format!("{service}/StatusNotifierItem"))
}

#[derive(Clone, Default)]
pub(super) struct Watcher {
    state: Arc<Mutex<State>>,
}

fn emit_item_registered(emitter: SignalEmitter<'_>, address: String) {
    let emitter = emitter.to_owned();
    let _ = std::thread::Builder::new()
        .name("mote-tray-signal".into())
        .spawn(move || {
            let _ = zbus::block_on(Watcher::status_notifier_item_registered(emitter, &address));
        });
}

fn emit_item_unregistered(emitter: SignalEmitter<'_>, address: String) {
    let emitter = emitter.to_owned();
    let _ = std::thread::Builder::new()
        .name("mote-tray-signal".into())
        .spawn(move || {
            let _ = zbus::block_on(Watcher::status_notifier_item_unregistered(
                emitter, &address,
            ));
        });
}

fn emit_host_registered(emitter: SignalEmitter<'_>) {
    let emitter = emitter.to_owned();
    let _ = std::thread::Builder::new()
        .name("mote-tray-signal".into())
        .spawn(move || {
            let _ = zbus::block_on(Watcher::status_notifier_host_registered(emitter));
        });
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl Watcher {
    #[zbus(property)]
    fn registered_status_notifier_items(&self) -> Vec<String> {
        self.state
            .lock()
            .map(|s| s.items.iter().cloned().collect())
            .unwrap_or_default()
    }

    #[zbus(property)]
    fn is_status_notifier_host_registered(&self) -> bool {
        self.state
            .lock()
            .map(|s| !s.hosts.is_empty())
            .unwrap_or(false)
    }

    #[zbus(property)]
    fn protocol_version(&self) -> i32 {
        0
    }

    fn register_status_notifier_item(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        service: String,
    ) -> zbus::fdo::Result<()> {
        let sender = header.sender().map(|s| s.to_string());
        let address = normalize_address(sender.as_deref(), &service).ok_or_else(|| {
            zbus::fdo::Error::InvalidArgs("invalid StatusNotifierItem address".into())
        })?;
        let inserted = self
            .state
            .lock()
            .map(|mut s| {
                if s.items.contains(&address) {
                    Ok(false)
                } else if s.items.len() >= MAX_ITEMS {
                    Err(zbus::fdo::Error::LimitsExceeded(format!(
                        "too many StatusNotifierItems (max {MAX_ITEMS})"
                    )))
                } else {
                    s.items.insert(address.clone());
                    Ok(true)
                }
            })
            .unwrap_or(Ok(false))?;
        if inserted {
            emit_item_registered(emitter, address);
        }
        Ok(())
    }

    fn register_status_notifier_host(
        &self,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        service: String,
    ) -> zbus::fdo::Result<()> {
        let service = service.trim();
        if service.is_empty() || service.len() > 512 || service.chars().any(char::is_control) {
            return Err(zbus::fdo::Error::InvalidArgs(
                "invalid StatusNotifierHost service".into(),
            ));
        }
        let inserted = self
            .state
            .lock()
            .map(|mut s| {
                if s.hosts.contains(service) {
                    Ok(false)
                } else if s.hosts.len() >= MAX_HOSTS {
                    Err(zbus::fdo::Error::LimitsExceeded(format!(
                        "too many StatusNotifierHosts (max {MAX_HOSTS})"
                    )))
                } else {
                    s.hosts.insert(service.to_owned());
                    Ok(true)
                }
            })
            .unwrap_or(Ok(false))?;
        if inserted {
            emit_host_registered(emitter);
        }
        Ok(())
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_host_registered(emitter: SignalEmitter<'_>) -> zbus::Result<()>;
}

fn remove_bus(state: &mut State, bus: &str) -> Vec<String> {
    let mut removed = Vec::new();
    state.items.retain(|address| {
        let owned = address.starts_with(bus) && address[bus.len()..].starts_with('/');
        if owned {
            removed.push(address.clone());
        }
        !owned
    });
    state.hosts.retain(|host| host != bus);
    removed
}

fn watch_owner_changes(conn: Connection, watcher: Watcher) {
    let Ok(listener) = Connection::session() else {
        return;
    };
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.freedesktop.DBus")
        .and_then(|b| b.interface("org.freedesktop.DBus"))
        .and_then(|b| b.member("NameOwnerChanged"))
        .map(|b| b.build());
    let Ok(rule) = rule else {
        return;
    };
    let Ok(mut messages) = MessageIterator::for_match_rule(rule, &listener, Some(64)) else {
        return;
    };
    while let Some(Ok(message)) = messages.next() {
        let Ok((name, _old, new_owner)) = message.body().deserialize::<(String, String, String)>()
        else {
            continue;
        };
        if !new_owner.is_empty() {
            continue;
        }
        let removed = watcher
            .state
            .lock()
            .map(|mut state| remove_bus(&mut state, &name))
            .unwrap_or_default();
        if removed.is_empty() {
            continue;
        }
        let Ok(emitter) = SignalEmitter::new(conn.inner(), OBJECT_PATH) else {
            continue;
        };
        for address in removed {
            emit_item_unregistered(emitter.clone(), address);
        }
    }
}

pub(super) fn ensure() -> Option<Connection> {
    let conn = Connection::session().ok()?;
    let watcher = Watcher::default();
    conn.object_server().at(OBJECT_PATH, watcher.clone()).ok()?;
    match conn.request_name_with_flags(BUS_NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(_) => {
            let connection = conn.clone();
            let _ = std::thread::Builder::new()
                .name("mote-tray-owner".into())
                .spawn(move || watch_owner_changes(connection, watcher));
            Some(conn)
        }
        Err(_) => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_normalized_without_shell_metacharacter_risk() {
        assert_eq!(
            normalize_address(Some(":1.4"), "/StatusNotifierItem"),
            Some(":1.4/StatusNotifierItem".into())
        );
        assert_eq!(
            normalize_address(None, "org.example.App"),
            Some("org.example.App/StatusNotifierItem".into())
        );
        assert_eq!(normalize_address(None, "/StatusNotifierItem"), None);
        assert_eq!(normalize_address(None, "bad name"), None);
        assert_eq!(normalize_address(None, "org.example.App/Status"), None);
        assert_eq!(normalize_address(None, ""), None);
    }

    #[test]
    fn state_tracks_items_and_hosts_once() {
        let watcher = Watcher::default();
        {
            let mut state = watcher.state.lock().unwrap();
            assert!(state.items.insert(":1.4/StatusNotifierItem".into()));
            assert!(!state.items.insert(":1.4/StatusNotifierItem".into()));
            assert!(state.hosts.insert("org.kde.StatusNotifierHost-1".into()));
        }
        assert_eq!(
            watcher.registered_status_notifier_items(),
            vec![":1.4/StatusNotifierItem".to_string()]
        );
        assert!(watcher.is_status_notifier_host_registered());
        assert_eq!(watcher.protocol_version(), 0);
    }

    #[test]
    fn vanished_bus_is_removed_without_touching_prefix_matches() {
        let mut state = State::default();
        state.items.insert(":1.4/StatusNotifierItem".into());
        state.items.insert(":1.40/StatusNotifierItem".into());
        state
            .items
            .insert("org.example.App/StatusNotifierItem".into());
        state.hosts.insert(":1.4".into());
        assert_eq!(
            remove_bus(&mut state, ":1.4"),
            vec![":1.4/StatusNotifierItem".to_string()]
        );
        assert!(state.items.contains(":1.40/StatusNotifierItem"));
        assert!(state.items.contains("org.example.App/StatusNotifierItem"));
        assert!(state.hosts.is_empty());
        assert_eq!(
            remove_bus(&mut state, "org.example.App"),
            vec!["org.example.App/StatusNotifierItem".to_string()]
        );
    }
}

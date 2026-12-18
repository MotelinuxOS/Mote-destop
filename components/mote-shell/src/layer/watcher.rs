//! Standard org.kde.StatusNotifierWatcher host, owned only when no other watcher exists.
use std::{
    collections::BTreeSet,
    sync::{Arc, Mutex},
};
use zbus::{
    blocking::Connection,
    fdo::RequestNameFlags,
    interface,
    message::Header,
    object_server::SignalEmitter,
};

const BUS_NAME: &str = "org.kde.StatusNotifierWatcher";
const OBJECT_PATH: &str = "/StatusNotifierWatcher";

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
            .map(|mut s| s.items.insert(address.clone()))
            .unwrap_or(false);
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
            .map(|mut s| s.hosts.insert(service.to_owned()))
            .unwrap_or(false);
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
    async fn status_notifier_host_registered(emitter: SignalEmitter<'_>) -> zbus::Result<()>;
}

pub(super) fn ensure() -> Option<Connection> {
    let conn = Connection::session().ok()?;
    conn.object_server()
        .at(OBJECT_PATH, Watcher::default())
        .ok()?;
    match conn.request_name_with_flags(BUS_NAME, RequestNameFlags::DoNotQueue.into()) {
        Ok(_) => Some(conn),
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
}

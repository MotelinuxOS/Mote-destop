//! Explicitly requested list of saved profiles and paired devices. Never scan or pair.
use crate::system::run;
#[derive(Clone, Debug)]
pub struct Device {
    pub name: String,
    pub active: bool,
    pub kind: Kind,
    pub(super) id: String,
}
#[derive(Copy, Clone, PartialEq, Debug)]
pub enum Kind {
    Wifi,
    Bluetooth,
}

fn valid_id(s: &str, kind: Kind) -> bool {
    let (sep, lengths) = match kind {
        Kind::Wifi => ('-', &[8, 4, 4, 4, 12][..]),
        Kind::Bluetooth => (':', &[2, 2, 2, 2, 2, 2][..]),
    };
    let mut fields = s.split(sep);
    lengths.iter().all(|len| {
        fields
            .next()
            .is_some_and(|v| v.len() == *len && v.bytes().all(|b| b.is_ascii_hexdigit()))
    }) && fields.next().is_none()
}
fn make(kind: Kind, id: &str, name: &str, active: bool) -> Option<Device> {
    let name: String = name
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(64)
        .collect();
    if !valid_id(id, kind) || name.is_empty() {
        return None;
    }
    Some(Device {
        kind,
        id: id.into(),
        name,
        active,
    })
}
fn profiles(text: &str) -> Vec<Device> {
    text.lines()
        .filter_map(|row| {
            let mut cols = row.splitn(4, ':');
            let id = cols.next()?;
            if !matches!(cols.next()?, "802-11-wireless" | "wifi") {
                return None;
            }
            let active = !matches!(cols.next()?, "" | "--");
            make(Kind::Wifi, id, cols.next()?, active)
        })
        .collect()
}
fn paired(text: &str, connected: &str) -> Vec<Device> {
    fn parse(s: &str) -> Option<(&str, &str)> {
        s.strip_prefix("Device ")?.split_once(' ')
    }
    let ids: Vec<_> = connected
        .lines()
        .filter_map(parse)
        .map(|(id, _)| id)
        .collect();
    text.lines()
        .filter_map(parse)
        .filter_map(|(id, name)| make(Kind::Bluetooth, id, name, ids.contains(&id)))
        .collect()
}

#[derive(Default)]
pub struct List {
    pub wifi: Option<Vec<Device>>,
    pub bluetooth: Option<Vec<Device>>,
}
impl List {
    pub fn demo() -> Self {
        Self {
            wifi: Some(profiles(
                "00000000-0000-0000-0000-000000000001:wifi:wlan0:Studio\n00000000-0000-0000-0000-000000000002:wifi::Home",
            )),
            bluetooth: Some(paired(
                "Device 02:00:00:00:00:01 Headphones\nDevice 02:00:00:00:00:02 Keyboard",
                "Device 02:00:00:00:00:02 Keyboard",
            )),
        }
    }
    pub fn preview(&mut self, target: &Device) {
        match target.kind {
            Kind::Wifi => {
                if let Some(list) = &mut self.wifi {
                    for item in list {
                        item.active = item.id == target.id;
                    }
                }
            }
            Kind::Bluetooth => {
                if let Some(item) = self
                    .bluetooth
                    .iter_mut()
                    .flatten()
                    .find(|d| d.id == target.id)
                {
                    item.active = !item.active;
                }
            }
        }
    }
    fn read() -> Self {
        let wifi = run(
            "nmcli",
            &[
                "-t",
                "-e",
                "no",
                "-f",
                "UUID,TYPE,DEVICE,NAME",
                "connection",
                "show",
            ],
        )
        .map(|s| profiles(&s));
        let bluetooth = run("bluetoothctl", &["devices", "Paired"])
            .and_then(|s| run("bluetoothctl", &["devices", "Connected"]).map(|c| paired(&s, &c)));
        Self { wifi, bluetooth }
    }
    pub fn request(target: Option<Device>) -> (Self, bool) {
        let Some(device) = target else {
            return (Self::read(), true);
        };
        let ok = match device.kind {
            Kind::Wifi => run(
                "nmcli",
                &["--wait", "9", "connection", "up", "uuid", &device.id],
            ),
            Kind::Bluetooth => run(
                "bluetoothctl",
                &[
                    if device.active {
                        "disconnect"
                    } else {
                        "connect"
                    },
                    &device.id,
                ],
            ),
        }
        .is_some();
        let list = Self::read();
        let entries = if device.kind == Kind::Wifi {
            &list.wifi
        } else {
            &list.bluetooth
        };
        let confirmed = entries
            .iter()
            .flatten()
            .any(|d| d.id == device.id && d.active != device.active);
        (list, ok && confirmed)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn identifiers_and_names() {
        assert!(!valid_id("--help", Kind::Bluetooth));
        assert!(profiles("123:wifi::X").is_empty());
        let list = profiles("00000000-0000-0000-0000-000000000001:802-11-wireless::home:5G");
        assert_eq!(list[0].name, "home:5G");
        assert!(!list[0].active);
        assert!(
            paired(
                "Device 00:11:22:33:44:55 Two words",
                "Device 00:11:22:33:44:55 Two words"
            )[0]
            .active
        );
    }
}

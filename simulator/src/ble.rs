//! The firmware's BLE characteristics, emulated for the app's dev mode.
//!
//! Same names, UUIDs, payloads and behaviour as the real machine (see
//! docs/BLE_PROTOCOL.md); only the transport differs (HTTP + Server-Sent
//! Events instead of BLE), so the app can swap one for the other.

use std::collections::VecDeque;

use serde::Serialize;

/// Largest single write, as on BLE.
pub const MAX_WRITE_BYTES: usize = 512;
/// Notifications kept per characteristic for subscribers that poll.
const NOTIFY_BACKLOG: usize = 32;

#[derive(Debug, Clone, Copy, Serialize)]
pub struct CharacteristicInfo {
    pub name: &'static str,
    pub service: &'static str,
    pub uuid: &'static str,
    pub read: bool,
    pub write: bool,
    pub notify: bool,
}

pub const CHARACTERISTICS: [CharacteristicInfo; 4] = [
    CharacteristicInfo {
        name: "snapshot_state",
        service: "02550882-1f94-4b1e-a448-e2f7691ac386",
        uuid: "799f64c7-362b-44b9-9413-2d2ee8e5a784",
        read: true,
        write: false,
        notify: true,
    },
    CharacteristicInfo {
        name: "shot_profile",
        service: "497b30e0-c4be-4bca-8a38-cc74e84cd4ce",
        uuid: "e0caff18-2598-4bac-86f7-50b06c3478a6",
        read: true,
        write: true,
        notify: true,
    },
    CharacteristicInfo {
        name: "shot_control",
        service: "497b30e0-c4be-4bca-8a38-cc74e84cd4ce",
        uuid: "c43b872a-86ad-49c4-b0e1-f13b0a5e77a5",
        read: true,
        write: true,
        notify: true,
    },
    CharacteristicInfo {
        name: "machine_configuration",
        service: "497b30e0-c4be-4bca-8a38-cc74e84cd4ce",
        uuid: "35124b97-6292-4c46-ae49-21171df21527",
        read: true,
        write: true,
        notify: true,
    },
];

/// Find a characteristic by name or UUID (case-insensitive).
pub fn lookup(id: &str) -> Option<&'static CharacteristicInfo> {
    CHARACTERISTICS
        .iter()
        .find(|c| c.name.eq_ignore_ascii_case(id) || c.uuid.eq_ignore_ascii_case(id))
}

struct Characteristic {
    value: Vec<u8>,
    /// (sequence number, value) of recent notifications.
    notifications: VecDeque<(u64, Vec<u8>)>,
}

pub struct BleEmulator {
    chars: Vec<Characteristic>,
    next_seq: u64,
}

impl BleEmulator {
    pub fn new() -> Self {
        BleEmulator {
            chars: CHARACTERISTICS
                .iter()
                .map(|_| Characteristic { value: Vec::new(), notifications: VecDeque::new() })
                .collect(),
            next_seq: 1,
        }
    }

    fn index(name: &str) -> usize {
        CHARACTERISTICS
            .iter()
            .position(|c| c.name == name)
            .unwrap_or_else(|| panic!("unknown characteristic {name}"))
    }

    pub fn read(&self, name: &str) -> Vec<u8> {
        self.chars[Self::index(name)].value.clone()
    }

    /// Set the value without notifying (like `set_value` alone on the ESP).
    pub fn set_value(&mut self, name: &str, value: impl Into<Vec<u8>>) {
        self.chars[Self::index(name)].value = value.into();
    }

    /// Set the value and notify subscribers (like `set_value(..).notify()`).
    pub fn notify(&mut self, name: &str, value: impl Into<Vec<u8>>) {
        let value = value.into();
        let seq = self.next_seq;
        self.next_seq += 1;
        let c = &mut self.chars[Self::index(name)];
        c.value = value.clone();
        c.notifications.push_back((seq, value));
        while c.notifications.len() > NOTIFY_BACKLOG {
            c.notifications.pop_front();
        }
    }

    /// Sequence number a new subscriber starts after (it gets only new notifications).
    pub fn latest_seq(&self) -> u64 {
        self.next_seq - 1
    }

    /// Notifications on `name` newer than `after`.
    pub fn notifications_since(&self, name: &str, after: u64) -> Vec<(u64, Vec<u8>)> {
        self.chars[Self::index(name)]
            .notifications
            .iter()
            .filter(|(seq, _)| *seq > after)
            .cloned()
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lookup_by_name_or_uuid() {
        assert_eq!(lookup("shot_profile").unwrap().uuid, "e0caff18-2598-4bac-86f7-50b06c3478a6");
        assert_eq!(lookup("E0CAFF18-2598-4BAC-86F7-50B06C3478A6").unwrap().name, "shot_profile");
        assert!(lookup("nope").is_none());
    }

    #[test]
    fn subscribers_only_get_new_notifications() {
        let mut ble = BleEmulator::new();
        ble.notify("snapshot_state", b"one".to_vec());
        let start = ble.latest_seq();
        ble.notify("snapshot_state", b"two".to_vec());
        ble.notify("shot_profile", b"other".to_vec());
        let got = ble.notifications_since("snapshot_state", start);
        assert_eq!(got.len(), 1);
        assert_eq!(got[0].1, b"two");
        assert_eq!(ble.read("snapshot_state"), b"two");
    }

    #[test]
    fn set_value_does_not_notify() {
        let mut ble = BleEmulator::new();
        ble.set_value("shot_profile", b"status".to_vec());
        assert!(ble.notifications_since("shot_profile", 0).is_empty());
        assert_eq!(ble.read("shot_profile"), b"status");
    }
}

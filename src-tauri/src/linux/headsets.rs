use crate::{
    device_catalog::{category, receiver_name, Candidate},
    domain::{Device, Level},
};
use serde::Serialize;
use std::{collections::BTreeMap, fs, path::Path, sync::atomic::AtomicBool};

#[derive(Clone)]
pub struct DiscoveredHid {
    pub id: String,
    name: String,
    kind: &'static str,
    transport: &'static str,
    nodes: Vec<String>,
    related_id: Option<String>,
}

impl DiscoveredHid {
    pub fn candidate(&self, at: u64) -> Option<Candidate> {
        Some(Candidate {
            device: Device {
                id: self.id.clone(),
                name: self.name.clone(),
                category: self.kind.into(),
                source: "linux_hid".into(),
                connection: self.transport.into(),
                level: Level::Unknown,
                charging: false,
                at,
            },
            calibration: false,
            related_id: self.related_id.clone(),
        })
    }

    pub fn can_calibrate(&self) -> bool {
        false
    }
}

#[derive(Serialize)]
pub struct CapturedReport;

fn usb_peripheral(node: &str, metadata: &str) -> Option<DiscoveredHid> {
    let (bus, model) = node.split_once(':')?;
    if bus != "0003" {
        return None;
    }
    let (model, _) = model.split_once('.')?;
    let fields: BTreeMap<_, _> = metadata
        .lines()
        .filter_map(|line| line.split_once('='))
        .collect();
    let name = fields.get("HID_NAME")?.trim();
    if name.is_empty() || name.chars().any(char::is_control) {
        return None;
    }
    // These are the receiver IDs used by the Windows G733 adapter.
    let g733_receiver = matches!(model, "046D:0AB5" | "046D:0AFE" | "046D:0B1F");
    let receiver = g733_receiver || receiver_name(name);
    let kind = category(name);
    if kind == "other" && !receiver {
        return None;
    }
    let physical = fields
        .get("HID_PHYS")?
        .split_once('/')
        .map_or(fields["HID_PHYS"], |(port, _)| port);
    if !physical.starts_with("usb-") || physical.chars().any(char::is_control) {
        return None;
    }
    // The physical USB path groups auxiliary collections. The port keeps equal models separate.
    let id = format!("linux-hid:{model}:{physical}");
    if id.len() > 256 {
        return None;
    }
    Some(DiscoveredHid {
        id,
        name: name.chars().take(100).collect(),
        kind,
        transport: if receiver { "usb_receiver" } else { "usb" },
        nodes: vec![node.to_owned()],
        related_id: None,
    })
}

pub fn discover(_: bool, _: bool) -> Vec<DiscoveredHid> {
    let mut peripherals = BTreeMap::<String, DiscoveredHid>::new();
    for entry in fs::read_dir("/sys/bus/hid/devices")
        .into_iter()
        .flatten()
        .flatten()
        .take(160)
    {
        let name = entry.file_name();
        let Some(node) = name.to_str() else { continue };
        let Ok(metadata) = fs::read_to_string(entry.path().join("uevent")) else {
            continue;
        };
        let Some(mut device) = usb_peripheral(node, &metadata) else {
            continue;
        };
        if let Some(previous) = peripherals.get_mut(&device.id) {
            previous.nodes.append(&mut device.nodes);
        } else {
            peripherals.insert(device.id.clone(), device);
        }
    }
    peripherals.into_values().collect()
}

pub fn link_upower(items: &mut [DiscoveredHid], paths: &[(String, String)]) {
    for item in items {
        let mut matches = paths.iter().filter(|(path, _)| {
            Path::new(path)
                .iter()
                .any(|part| item.nodes.iter().any(|node| part == node.as_str()))
        });
        if let (Some((_, id)), None) = (matches.next(), matches.next()) {
            item.related_id = Some(id.clone());
        }
    }
}

pub fn capture(_: &DiscoveredHid, _: &AtomicBool) -> Vec<CapturedReport> {
    Vec::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usb_paths_group_collections_keep_identical_models_apart_and_exclude_unrelated_interfaces() {
        let scan = |node, port, name| {
            usb_peripheral(
                node,
                &format!("HID_NAME={name}\nHID_PHYS=usb-pci-{port}/input0\n"),
            )
        };
        let mouse = scan("0003:046D:B010.0001", "1", "USB Wireless Mouse").unwrap();
        let cloned = scan("0003:046D:B010.0002", "2", "USB Wireless Mouse").unwrap();
        let sibling = scan("0003:046D:B010.0003", "1", "USB Wireless Mouse").unwrap();
        assert_eq!(mouse.id, sibling.id);
        assert_ne!(mouse.id, cloned.id);
        assert!(scan("0003:1234:4321.0004", "3", "Storage interface").is_none());
        assert!(scan("0005:1234:4321.0004", "4", "Keyboard").is_none());
        let headset = scan("0003:046D:0AB5.0001", "3", "G733 Gaming Headset").unwrap();
        assert_eq!(headset.transport, "usb_receiver");
        let paths = vec![(
            "/sys/devices/0003:046D:B010.0001/power_supply/battery".into(),
            "upower:a".into(),
        )];
        let mut items = vec![mouse, cloned];
        link_upower(&mut items, &paths);
        assert_eq!(items[0].related_id.as_deref(), Some("upower:a"));
        assert!(items[1].related_id.is_none());
    }
}

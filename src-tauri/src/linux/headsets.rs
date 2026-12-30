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
    let g733_receiver = g733_model(model);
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

fn g733_model(model: &str) -> bool {
    matches!(model, "046D:0AB5" | "046D:0AFE" | "046D:0B1F")
}

// Accept only a Telephony / Phone Mute input in report 8. Skip data by HID
// item length: bytes inside another item must never look like a usage.
fn phone_descriptor(mut bytes: &[u8]) -> bool {
    let (mut page, mut report, mut mute) = (0, 0, false);
    let mut found = false;
    while let Some((&tag, rest)) = bytes.split_first() {
        let size = [0, 1, 2, 4][usize::from(tag & 3)];
        if tag == 0xfe || rest.len() < size {
            return false;
        }
        let (data, tail) = rest.split_at(size);
        bytes = tail;
        let mut word = [0; 4];
        word[..size].copy_from_slice(data);
        let value = u32::from_le_bytes(word);
        match tag & 0xfc {
            0x04 => page = value,
            0x84 => report = value,
            0x08 => mute |= (page == 0x0b && value == 0x2f) || value == 0x000b002f,
            0xa4 | 0xb4 => return false, // unsupported global push/pop
            _ if tag & 0x0c == 0 => {
                if tag & 0xfc == 0x80 && report == 8 && mute && value & 1 == 0 {
                    found = true;
                }
                mute = false;
            }
            _ => {}
        }
    }
    found
}

fn phone_node(root: &Path, usb: &Path, model: &str) -> Option<String> {
    let mut matches = fs::read_dir(root).ok()?.flatten().filter_map(|entry| {
        let node = entry.path().canonicalize().ok()?;
        let hid = node.parent()?.parent()?;
        let (identity, _) = hid.file_name()?.to_str()?.split_once('.')?;
        if !hid.starts_with(usb) || identity.strip_prefix("0003:")? != model {
            return None;
        }
        let descriptor = fs::read(hid.join("report_descriptor")).ok()?;
        phone_descriptor(&descriptor).then(|| node.to_str().map(str::to_owned))?
    });
    let node = matches.next()?;
    matches.next().is_none().then_some(node)
}

pub(crate) fn microphone_link(key: String) -> crate::microphone::Link {
    use crate::microphone::Link;
    let usb = Path::new(&key);
    if usb.starts_with("/sys/devices") {
        if let (Ok(vid), Ok(pid)) = (
            fs::read_to_string(usb.join("idVendor")),
            fs::read_to_string(usb.join("idProduct")),
        ) {
            let model = format!("{}:{}", vid.trim(), pid.trim()).to_ascii_uppercase();
            if g733_model(&model) {
                let phone = phone_node(Path::new("/sys/class/hidraw"), usb, &model);
                return Link::G733 {
                    endpoint: Some(key),
                    phone,
                };
            }
        }
    }
    Link::System(key)
}

#[cfg(any(target_arch = "x86_64", target_arch = "aarch64"))]
pub(crate) fn microphone_muted(path: &str) -> Option<bool> {
    use std::{
        ffi::{c_int, c_ulong},
        os::{fd::AsRawFd, unix::fs::FileTypeExt},
    };
    unsafe extern "C" {
        fn ioctl(fd: c_int, request: c_ulong, ...) -> c_int;
    }
    // linux/hidraw.h HIDIOCGINPUT(2): _IOWR('H', 0x0a, unsigned char[2]).
    const GET_INPUT: c_ulong = 0xc002_480a;
    let node = Path::new(path);
    let name = node.file_name()?.to_str()?;
    let index = name.strip_prefix("hidraw")?;
    if index.is_empty() || !index.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let file = fs::File::open(Path::new("/dev").join(name)).ok()?;
    // hidraw numbers can be recycled after unplugging. Verify the original
    // USB interface after opening and before sending any read request.
    if !file.metadata().ok()?.file_type().is_char_device()
        || Path::new("/sys/class/hidraw")
            .join(name)
            .canonicalize()
            .ok()?
            != node
    {
        return None;
    }
    let mut report = [8u8, 0];
    // SAFETY: file is live and the writable buffer is exactly the encoded length.
    let count = unsafe { ioctl(file.as_raw_fd(), GET_INPUT, report.as_mut_ptr()) };
    if count != 2 {
        return None;
    }
    crate::microphone::g733_mute(&report)
}

#[cfg(not(any(target_arch = "x86_64", target_arch = "aarch64")))]
pub(crate) fn microphone_muted(_: &str) -> Option<bool> {
    None
}

#[test]
fn g733_telephony_only_accepts_the_expected_input() {
    let descriptor = [5, 11, 9, 1, 0xa1, 1, 0x85, 8, 9, 0x2f, 0x81, 6, 0xc0];
    assert!(phone_descriptor(&descriptor));
    for (offset, value) in [(1, 1), (7, 9), (9, 0x20), (10, 0x91), (11, 1)] {
        let mut other = descriptor;
        other[offset] = value;
        assert!(!phone_descriptor(&other));
    }
    assert!(!phone_descriptor(&descriptor[..11]));
    assert!(!phone_descriptor(&[5, 11, 0x85, 8, 0x27, 9, 0x2f, 0x81, 6]));
    assert_eq!(microphone_muted("/dev/unrelated"), None);
}

#[test]
fn g733_phone_follows_the_usb_port_and_rejects_ambiguous_nodes() {
    use std::os::unix::fs::symlink;
    let root = std::env::temp_dir().join(format!("radar-g733-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let class = root.join("class");
    fs::create_dir(&class).unwrap();
    for model in ["046D:0AB5", "046D:0AFE", "046D:0B1F"] {
        assert!(g733_model(model));
        let device = root.join(model);
        let attach = |port: &str, num: usize| {
            let hid = device.join(port).join(format!("0003:{model}.{num:04}"));
            let node = hid.join("hidraw").join(format!("hidraw{num}"));
            fs::create_dir_all(&node).unwrap();
            fs::write(
                hid.join("report_descriptor"),
                [5, 11, 0x85, 8, 9, 0x2f, 0x81, 6],
            )
            .unwrap();
            symlink(&node, class.join(format!("{model}-{num}"))).unwrap();
            node
        };
        let first = attach("1-1", 1);
        attach("1-10", 2);
        let usb = device.join("1-1");
        assert_eq!(phone_node(&class, &usb, model).as_deref(), first.to_str());
        attach("1-1", 3);
        assert!(phone_node(&class, &usb, model).is_none());
    }
    assert!(!g733_model("046D:FFFF"));
    fs::remove_dir_all(root).unwrap();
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

pub use crate::device_catalog::category;
#[cfg(not(feature = "custom-protocol"))]
pub use crate::device_catalog::samples;
use crate::domain::{Device, Level};
use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};
use windows::{
    core::{RuntimeType, GUID},
    Devices::{
        Bluetooth::{
            BluetoothCacheMode, BluetoothConnectionStatus, BluetoothLEDevice,
            GenericAttributeProfile::GattCommunicationStatus,
        },
        Enumeration::DeviceInformation,
    },
    Gaming::Input::RawGameController,
    Storage::Streams::DataReader,
    System::Power::BatteryStatus,
};
use windows_future::{AsyncStatus, IAsyncOperation};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Battery {
    kind: u8,
    level: u8,
}

#[link(name = "xinput1_4", kind = "raw-dylib")]
extern "system" {
    fn XInputGetBatteryInformation(slot: u32, device: u8, out: *mut Battery) -> u32;
}

fn xinput_level(status: u32, b: Battery) -> Option<Level> {
    if status != 0 || b.kind == 0 {
        return None;
    }
    Some(match b.kind {
        1 => Level::Wired,
        2 | 3 if b.level <= 3 => Level::Tier(b.level),
        _ => Level::Unknown,
    })
}

pub fn xinput(at: u64) -> Vec<Device> {
    (0..4)
        .filter_map(|slot| {
            let mut b = Battery::default();
            let status = unsafe { XInputGetBatteryInformation(slot, 0, &mut b) };
            let level = xinput_level(status, b)?;
            Some(Device {
                id: format!("xinput:{slot}"),
                name: format!("Xbox · Ranura {}", slot + 1),
                category: "controller".into(),
                source: "xinput".into(),
                connection: if level == Level::Wired {
                    "wired"
                } else if matches!(b.kind, 2 | 3) {
                    "wireless"
                } else {
                    "unknown"
                }
                .into(),
                level,
                charging: false,
                at,
            })
        })
        .collect()
}

#[repr(C)]
struct Property {
    key: GUID,
    id: u32,
}
const LEVEL: Property = Property {
    key: GUID::from_u128(0x104ea319_6ee2_4701_bd47_8ddbf425bbe5),
    id: 2,
};
const CONNECTED: Property = Property {
    key: GUID::from_u128(0x83da6326_97a6_4088_9453_a1923f573b29),
    id: 15,
};
const NAME: Property = Property {
    key: GUID::from_u128(0xb725f130_47ef_101a_a5f1_02608c9eebac),
    id: 10,
};
const CONTAINER: Property = Property {
    key: GUID::from_u128(0x8c7ed206_3f8a_4827_b3ab_ae9e1faefc6c),
    id: 2,
};
const ADDRESS_CLASS: &str = "{e0cbf06c-cd8b-4647-bb8a-263b43f0f974}";
const SYSTEM_CLASS: &str = "{4d36e97d-e325-11ce-bfc1-08002be10318}";

#[link(name = "cfgmgr32", kind = "raw-dylib")]
extern "system" {
    fn CM_Get_Device_ID_List_SizeW(size: *mut u32, filter: *const u16, flags: u32) -> u32;
    fn CM_Get_Device_ID_ListW(filter: *const u16, out: *mut u16, length: u32, flags: u32) -> u32;
    fn CM_Get_Parent(parent: *mut u32, node: u32, flags: u32) -> u32;
    fn CM_Get_Device_IDW(node: u32, id: *mut u16, length: u32, flags: u32) -> u32;
    fn CM_Locate_DevNodeW(out: *mut u32, id: *const u16, flags: u32) -> u32;
    fn CM_Get_DevNode_PropertyW(
        node: u32,
        key: *const Property,
        kind: *mut u32,
        out: *mut u8,
        size: *mut u32,
        flags: u32,
    ) -> u32;
}

fn nodes(class: &str) -> Vec<(String, u32)> {
    class_nodes(class, 0x300)
}

fn class_nodes(class: &str, flags: u32) -> Vec<(String, u32)> {
    let class: Vec<u16> = class.encode_utf16().chain([0]).collect();
    let mut size = 0;
    if unsafe { CM_Get_Device_ID_List_SizeW(&mut size, class.as_ptr(), flags) } != 0
        || !(2..=1048576).contains(&size)
    {
        return Vec::new();
    }
    let mut ids = vec![0u16; size as usize];
    if unsafe { CM_Get_Device_ID_ListW(class.as_ptr(), ids.as_mut_ptr(), size, flags) } != 0 {
        return Vec::new();
    }
    ids.split(|b| *b == 0)
        .take_while(|id| !id.is_empty())
        .filter_map(|id| {
            let terminated: Vec<_> = id.iter().copied().chain([0]).collect();
            let mut node = 0;
            (unsafe { CM_Locate_DevNodeW(&mut node, terminated.as_ptr(), 0) } == 0)
                .then(|| (String::from_utf16_lossy(id), node))
        })
        .collect()
}

pub fn paired_bluetooth_ids() -> impl Iterator<Item = String> {
    const FILTER_CLASS: u32 = 0x200;
    class_nodes(ADDRESS_CLASS, FILTER_CLASS)
        .into_iter()
        .filter_map(|(id, _)| {
            let id = id.to_ascii_uppercase();
            let address = id
                .strip_prefix("BTHENUM\\DEV_")
                .or_else(|| id.strip_prefix("BTHLE\\DEV_"))?;
            Some(format!("bt:{:012x}", mac(address)?))
        })
}
fn property(node: u32, key: &Property) -> Option<Vec<u8>> {
    let mut buf = vec![0; 512];
    let mut size = buf.len() as u32;
    let mut kind = 0;
    (unsafe { CM_Get_DevNode_PropertyW(node, key, &mut kind, buf.as_mut_ptr(), &mut size, 0) } == 0
        && size > 0)
        .then(|| {
            buf.truncate(size as usize);
            buf
        })
}

fn hid_node(path: &str) -> Option<u32> {
    let mut fields = path.split('#');
    fields.next()?;
    let id = format!("HID\\{}\\{}", fields.next()?, fields.next()?);
    locate(&id)
}
pub fn node_container(id: &str) -> Option<String> {
    container(locate(id)?)
}
fn locate(id: &str) -> Option<u32> {
    let id = crate::native::wide(id);
    let mut node = 0;
    if unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) } != 0 {
        return None;
    }
    Some(node)
}

pub fn hid_container(path: &str) -> Option<String> {
    container(hid_node(path)?)
}

pub fn hid_transport(path: &str) -> &'static str {
    let Some(mut node) = hid_node(path) else {
        return "unknown";
    };
    for _ in 0..8 {
        let mut id = [0u16; 256];
        if unsafe { CM_Get_Device_IDW(node, id.as_mut_ptr(), id.len() as u32, 0) } != 0 {
            break;
        }
        let length = id.iter().position(|&ch| ch == 0).unwrap_or(id.len());
        let id = String::from_utf16_lossy(&id[..length]).to_ascii_uppercase();
        if id.starts_with("BTHLE") || id.starts_with("BTHENUM") {
            return "bluetooth";
        }
        if id.starts_with("USB\\VID_") {
            return "usb";
        }
        let mut parent = 0;
        if unsafe { CM_Get_Parent(&mut parent, node, 0) } != 0 {
            break;
        }
        node = parent;
    }
    "unknown"
}

fn container(node: u32) -> Option<String> {
    let key = property(node, &CONTAINER)?;
    if key.len() != 16 || key.iter().all(|byte| *byte == 0) {
        return None;
    }
    Some(key.iter().map(|byte| format!("{byte:02x}")).collect())
}
pub fn bluetooth_containers() -> BTreeMap<String, Option<String>> {
    let mut linked = BTreeMap::new();
    for (identity, node) in nodes(ADDRESS_CLASS) {
        let Some(address) = device_mac(&identity) else {
            continue;
        };
        let Some(key) = container(node) else { continue };
        let id = format!("bt:{address:012x}");
        linked
            .entry(key)
            .and_modify(|existing: &mut Option<String>| {
                if existing.as_deref() != Some(&id) {
                    *existing = None;
                }
            })
            .or_insert(Some(id));
    }
    linked
}

fn mac(text: &str) -> Option<u64> {
    let word = text.get(..12)?;
    word.bytes()
        .all(|b| b.is_ascii_hexdigit())
        .then(|| u64::from_str_radix(word, 16).ok())
        .flatten()
}
fn device_mac(id: &str) -> Option<u64> {
    let id = id.to_ascii_uppercase();
    if let Some(rest) = id
        .strip_prefix("BTHENUM\\DEV_")
        .or_else(|| id.strip_prefix("BTHLE\\DEV_"))
    {
        return mac(rest);
    }
    let (prefix, _) = id.rsplit_once("_C")?;
    mac(prefix.rsplit_once('&')?.1)
}
fn node_name(node: u32) -> Option<String> {
    let bytes = property(node, &NAME)?;
    let wide: Vec<_> = bytes
        .chunks_exact(2)
        .map(|b| u16::from_le_bytes([b[0], b[1]]))
        .take_while(|c| *c != 0)
        .collect();
    String::from_utf16(&wide).ok()
}
fn bluetooth_os(at: u64, discovery: bool) -> BTreeMap<u64, Device> {
    let entries = nodes(ADDRESS_CLASS);
    let parents: BTreeMap<_, _> = entries
        .iter()
        .filter_map(|(id, node)| device_mac(id).map(|addr| (addr, *node)))
        .collect();
    let mut found = BTreeMap::new();
    for (id, node) in entries.into_iter().chain(
        nodes(SYSTEM_CLASS)
            .into_iter()
            .filter(|(id, _)| id.starts_with("BTHENUM\\")),
    ) {
        let Some(addr) = device_mac(&id) else {
            continue;
        };
        let parent = parents.get(&addr).copied().unwrap_or(node);
        if found
            .get(&addr)
            .is_some_and(|device: &Device| device.level.valid())
            || !property(parent, &CONNECTED).is_some_and(|b| b[0] != 0)
        {
            continue;
        }
        let level = property(node, &LEVEL).map(|b| b[0]).filter(|n| *n <= 100);
        let name = node_name(parent).unwrap_or_else(|| {
            crate::i18n::text("Dispositivo Bluetooth", "Bluetooth device").into()
        });
        let kind = category(&name);
        if level.is_none() && (!discovery || kind == "other") {
            continue;
        }
        found.insert(
            addr,
            Device {
                id: format!("bt:{addr:012x}"),
                name,
                category: kind.into(),
                source: "bluetooth_windows".into(),
                connection: "bluetooth".into(),
                level: level.map_or(Level::Unknown, Level::Percent),
                charging: false,
                at,
            },
        );
    }
    found
}
fn wait<T: RuntimeType>(op: IAsyncOperation<T>) -> Option<T> {
    let end = Instant::now() + Duration::from_millis(1400);
    while op.Status().ok()? == AsyncStatus::Started {
        if Instant::now() >= end {
            let _ = op.Cancel();
            return None;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    op.GetResults().ok()
}
// Refresh service discovery only during an explicit inventory. Periodic polls
// keep the cached service list and always read the battery value uncached.
fn service_cache(discovery: bool) -> BluetoothCacheMode {
    if discovery {
        BluetoothCacheMode::Uncached
    } else {
        BluetoothCacheMode::Cached
    }
}

fn ble_level(dev: &BluetoothLEDevice, discovery: bool) -> Option<u8> {
    let service = GUID::from_u128(0x0000180f_0000_1000_8000_00805f9b34fb);
    let characteristic = GUID::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);
    let services = wait(
        dev.GetGattServicesForUuidWithCacheModeAsync(service, service_cache(discovery))
            .ok()?,
    )?;
    if services.Status().ok()? != GattCommunicationStatus::Success {
        return None;
    }
    let services = services.Services().ok()?;
    for srv in services {
        let Some(chars) = srv
            .GetCharacteristicsForUuidWithCacheModeAsync(characteristic, service_cache(discovery))
            .ok()
            .and_then(wait)
        else {
            continue;
        };
        if chars.Status().ok()? != GattCommunicationStatus::Success {
            continue;
        }
        for ch in chars.Characteristics().ok()? {
            let Some(value) = ch
                .ReadValueWithCacheModeAsync(BluetoothCacheMode::Uncached)
                .ok()
                .and_then(wait)
            else {
                continue;
            };
            if value.Status().ok()? == GattCommunicationStatus::Success {
                if let Ok(level) =
                    DataReader::FromBuffer(&value.Value().ok()?).and_then(|r| r.ReadByte())
                {
                    if level <= 100 {
                        return Some(level);
                    }
                }
            }
        }
    }
    None
}
fn device_name(name: String, fallback: &str) -> String {
    let name: String = name.chars().filter(|ch| !ch.is_control()).collect();
    if name.trim().is_empty() {
        fallback.to_owned()
    } else {
        name.trim().to_owned()
    }
}

fn bluetooth_ble(found: &mut BTreeMap<u64, Device>, at: u64, discovery: bool) -> Option<()> {
    let selector = BluetoothLEDevice::GetDeviceSelectorFromConnectionStatus(
        BluetoothConnectionStatus::Connected,
    )
    .ok()?;
    let infos = wait(DeviceInformation::FindAllAsyncAqsFilter(&selector).ok()?)?;
    for info in infos
        .into_iter()
        .filter(|d| d.Pairing().and_then(|p| p.IsPaired()).unwrap_or(false))
        .take(24)
    {
        let Some(dev) = info
            .Id()
            .ok()
            .and_then(|id| BluetoothLEDevice::FromIdAsync(&id).ok())
            .and_then(wait)
        else {
            continue;
        };
        let Ok(addr) = dev.BluetoothAddress() else {
            continue;
        };
        if found.get(&addr).is_some_and(|device| device.level.valid())
            || dev.ConnectionStatus().ok() != Some(BluetoothConnectionStatus::Connected)
        {
            continue;
        }
        let level = ble_level(&dev, discovery);
        let fallback = crate::i18n::text("Dispositivo Bluetooth LE", "Bluetooth LE device");
        let name = info
            .Name()
            .map(|s| device_name(s.to_string(), fallback))
            .unwrap_or_else(|_| fallback.into());
        let kind = match dev.Appearance().and_then(|v| v.Category()).unwrap_or(0) {
            15 => match dev.Appearance().and_then(|v| v.SubCategory()).unwrap_or(0) {
                1 => "keyboard",
                2 => "mouse",
                3 => "controller",
                _ => category(&name),
            },
            _ => category(&name),
        };
        if level.is_none() && (!discovery || kind == "other") {
            continue;
        }
        found.insert(
            addr,
            Device {
                id: format!("bt:{addr:012x}"),
                name,
                category: kind.into(),
                source: "ble".into(),
                connection: "bluetooth".into(),
                level: level.map_or(Level::Unknown, Level::Percent),
                charging: false,
                at,
            },
        );
    }
    Some(())
}

fn gaming_hid(at: u64, discovery: bool) -> Vec<Device> {
    let Ok(devices) = RawGameController::RawGameControllers() else {
        return Vec::new();
    };
    devices
        .into_iter()
        .filter_map(|d| {
            let wireless = d.IsWireless().unwrap_or(false);
            let vendor = d.HardwareVendorId().unwrap_or_default();
            let product = d.HardwareProductId().unwrap_or_default();
            if crate::headsets::is_g733(vendor, product) {
                return None;
            }
            let stable: String = d
                .NonRoamableId()
                .ok()?
                .to_string()
                .chars()
                .filter(|ch| !ch.is_control())
                .collect();
            if stable.is_empty() {
                return None;
            }
            let name = device_name(
                d.DisplayName().ok()?.to_string(),
                crate::i18n::text("Mando", "Controller"),
            );
            let name = if generic_game_controller(&name) {
                match (vendor, product) {
                    (
                        0x045e,
                        0x02e0 | 0x02fd | 0x0b05 | 0x0b12 | 0x0b13 | 0x0b20 | 0x0b21 | 0x0b22,
                    ) => "Xbox Wireless Controller".into(),
                    _ => name,
                }
            } else {
                name
            };
            let battery = (|| {
                let report = d.TryGetBatteryReport().ok()?;
                let status = report.Status().ok()?;
                if status == BatteryStatus::NotPresent {
                    return None;
                }
                let full = report
                    .FullChargeCapacityInMilliwattHours()
                    .ok()?
                    .Value()
                    .ok()?;
                let remaining = report
                    .RemainingCapacityInMilliwattHours()
                    .ok()?
                    .Value()
                    .ok()?;
                if full <= 0 || !(0..=full).contains(&remaining) {
                    return None;
                }
                let level =
                    ((i64::from(remaining) * 100 + i64::from(full) / 2) / i64::from(full)) as u8;
                Some((Level::Percent(level), status == BatteryStatus::Charging))
            })();
            if battery.is_none() && !(discovery && wireless) {
                return None;
            }
            let (level, charging) = battery.unwrap_or((Level::Unknown, false));
            Some(Device {
                id: format!("hid:{stable}"),
                name,
                category: "controller".into(),
                source: "windows_hid".into(),
                connection: if wireless { "wireless" } else { "system" }.into(),
                level,
                charging,
                at,
            })
        })
        .collect()
}

pub fn other(
    at: u64,
    bluetooth: bool,
    discovery: bool,
) -> (Vec<Device>, Vec<crate::device_catalog::Candidate>) {
    let mut found = gaming_hid(at, discovery);
    if bluetooth {
        let mut bt = bluetooth_os(at, discovery);
        bluetooth_ble(&mut bt, at, discovery);
        found.extend(bt.into_values());
    }
    let (mut readings, unreadable): (Vec<_>, Vec<_>) =
        found.into_iter().partition(|d| d.level.valid());
    // The receiver is itself evidence even when the supported headset cannot reply.
    let mut links = crate::microphone::Links::new();
    if readings
        .iter()
        .any(|d| d.category == "headset" && d.id.starts_with("bt:"))
    {
        for (key, id) in bluetooth_containers() {
            if let Some(id) = id.filter(|id| {
                readings
                    .iter()
                    .any(|d| d.category == "headset" && &d.id == id)
            }) {
                links.insert(id, crate::microphone::Link::System(key));
            }
        }
    }
    readings.extend(crate::headsets::scan(at, &mut links));
    crate::microphone::replace(links);
    let candidates = unreadable
        .into_iter()
        .map(|device| crate::device_catalog::Candidate {
            device,
            calibration: false,
            related_id: None,
        })
        .collect();
    (readings, candidates)
}

fn generic_game_controller(name: &str) -> bool {
    let name = name
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase();
    name.starts_with("hid-compliant game controller")
        || name.starts_with("dispositivo de juego compatible con hid")
}

pub fn merge(mut pads: Vec<Device>, other: &[Device]) -> Vec<Device> {
    // XInput exposes only a slot, not a PnP container or Bluetooth address.
    // Equal names or the presence of one Xbox cannot establish a physical match.
    pads.extend(other.iter().cloned());
    pads
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_inventory_refreshes_ble_services() {
        assert_eq!(service_cache(false), BluetoothCacheMode::Cached);
        assert_eq!(service_cache(true), BluetoothCacheMode::Uncached);
    }

    #[test]
    fn matching_controller_names_do_not_establish_identity() {
        let first = Device {
            id: "xinput:1".into(),
            name: "Xbox Wireless Controller".into(),
            category: "controller".into(),
            source: "xinput".into(),
            connection: "wireless".into(),
            level: Level::Tier(2),
            charging: false,
            at: 100,
        };
        let second = Device {
            id: "bt:abc".into(),
            level: Level::Percent(76),
            ..first.clone()
        };
        let third = Device {
            id: "bt:def".into(),
            level: Level::Percent(42),
            ..first.clone()
        };
        let merged = merge(vec![first], &[second, third]);
        assert_eq!(
            merged.iter().map(|d| d.id.as_str()).collect::<Vec<_>>(),
            ["xinput:1", "bt:abc", "bt:def"]
        );
        assert_eq!(merged[1].level, Level::Percent(76));
        assert_eq!(merged[2].level, Level::Percent(42));
    }
    #[test]
    fn xbox_distinguishes_zero_usb_unknown_and_disconnected() {
        assert_eq!(xinput_level(1167, Battery { kind: 2, level: 0 }), None);
        assert_eq!(
            xinput_level(0, Battery { kind: 1, level: 0 }),
            Some(Level::Wired)
        );
        assert_eq!(
            xinput_level(
                0,
                Battery {
                    kind: 255,
                    level: 0
                }
            ),
            Some(Level::Unknown)
        );
        assert_eq!(
            xinput_level(0, Battery { kind: 2, level: 0 }),
            Some(Level::Tier(0))
        );
    }
    #[test]
    fn classic_and_ble_share_address() {
        assert_eq!(
            device_mac("BTHENUM\\DEV_0123456789AB\\1"),
            device_mac("BTHLE\\DEV_0123456789AB\\1")
        );
        assert_eq!(
            device_mac("BTHENUM\\{service}\\0&0123456789AB_C000000"),
            Some(0x0123456789AB)
        );
        assert_eq!(device_mac("HID\\PID_9834"), None);
    }
}

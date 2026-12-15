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
#[derive(Default)]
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
                    "usb"
                } else {
                    "wireless"
                }
                .into(),
                level,
                charging: false,
                at,
            })
        })
        .collect()
}

pub fn category(name: &str) -> &'static str {
    let name = name.to_lowercase();
    if [
        "xbox",
        "controller",
        "gamepad",
        "dualsense",
        "dualshock",
        "8bitdo",
        "mando",
    ]
    .iter()
    .any(|s| name.contains(s))
    {
        "controller"
    } else if ["mouse", "ratón", "trackball", "mx master", "mx anywhere"]
        .iter()
        .any(|s| name.contains(s))
    {
        "mouse"
    } else if ["keyboard", "teclado", "keychron", "mx keys"]
        .iter()
        .any(|s| name.contains(s))
    {
        "keyboard"
    } else if [
        "headset",
        "headphone",
        "buds",
        "airpods",
        "air dots",
        "audífonos",
        "wh-",
        "wf-",
        "qc45",
    ]
    .iter()
    .any(|s| name.contains(s))
    {
        "headset"
    } else {
        "other"
    }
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

pub fn hid_container(path: &str) -> Option<String> {
    let mut fields = path.split('#');
    fields.next()?;
    let id = crate::native::wide(&format!("HID\\{}\\{}", fields.next()?, fields.next()?));
    let mut node = 0;
    if unsafe { CM_Locate_DevNodeW(&mut node, id.as_ptr(), 0) } != 0 {
        return None;
    }
    let key = property(node, &CONTAINER)?;
    if key.len() != 16 || key.iter().all(|byte| *byte == 0) {
        return None;
    }
    Some(key.iter().map(|byte| format!("{byte:02x}")).collect())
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
fn bluetooth_os(at: u64) -> BTreeMap<u64, Device> {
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
        if found.contains_key(&addr) || !property(parent, &CONNECTED).is_some_and(|b| b[0] != 0) {
            continue;
        }
        let Some(level) = property(node, &LEVEL).map(|b| b[0]).filter(|n| *n <= 100) else {
            continue;
        };
        let name = node_name(parent).unwrap_or_else(|| "Dispositivo Bluetooth".into());
        let kind = category(&name);
        found.insert(
            addr,
            Device {
                id: format!("bt:{addr:012x}"),
                name,
                category: kind.into(),
                source: "bluetooth_windows".into(),
                connection: "bluetooth".into(),
                level: Level::Percent(level),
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
fn ble_level(dev: &BluetoothLEDevice) -> Option<u8> {
    let service = GUID::from_u128(0x0000180f_0000_1000_8000_00805f9b34fb);
    let characteristic = GUID::from_u128(0x00002a19_0000_1000_8000_00805f9b34fb);
    let services = wait(
        dev.GetGattServicesForUuidWithCacheModeAsync(service, BluetoothCacheMode::Cached)
            .ok()?,
    )?;
    if services.Status().ok()? != GattCommunicationStatus::Success {
        return None;
    }
    let services = services.Services().ok()?;
    for srv in services {
        let Some(chars) = srv
            .GetCharacteristicsForUuidWithCacheModeAsync(characteristic, BluetoothCacheMode::Cached)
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

fn bluetooth_ble(found: &mut BTreeMap<u64, Device>, at: u64) -> Option<()> {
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
        if found.contains_key(&addr)
            || dev.ConnectionStatus().ok() != Some(BluetoothConnectionStatus::Connected)
        {
            continue;
        }
        let Some(level) = ble_level(&dev) else {
            continue;
        };
        let name = info
            .Name()
            .map(|s| device_name(s.to_string(), "Dispositivo BLE"))
            .unwrap_or_else(|_| "Dispositivo BLE".into());
        let kind = match dev.Appearance().and_then(|v| v.Category()).unwrap_or(0) {
            15 => match dev.Appearance().and_then(|v| v.SubCategory()).unwrap_or(0) {
                1 => "keyboard",
                2 => "mouse",
                3 => "controller",
                _ => category(&name),
            },
            _ => category(&name),
        };
        found.insert(
            addr,
            Device {
                id: format!("bt:{addr:012x}"),
                name,
                category: kind.into(),
                source: "ble".into(),
                connection: "bluetooth".into(),
                level: Level::Percent(level),
                charging: false,
                at,
            },
        );
    }
    Some(())
}

fn gaming_hid(at: u64) -> Vec<Device> {
    let Ok(devices) = RawGameController::RawGameControllers() else {
        return Vec::new();
    };
    devices
        .into_iter()
        .filter_map(|d| {
            if !d.IsWireless().ok()? {
                return None;
            }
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
            let name = device_name(d.DisplayName().ok()?.to_string(), "Mando inalámbrico");
            let name = if generic_game_controller(&name) {
                match (vendor, product) {
                    (
                        0x045e,
                        0x02e0 | 0x02fd | 0x0b05 | 0x0b12 | 0x0b13 | 0x0b20 | 0x0b21 | 0x0b22,
                    ) => "Xbox Wireless Controller".into(),
                    _ => return None,
                }
            } else {
                name
            };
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
            Some(Device {
                id: format!("hid:{stable}"),
                name,
                category: "controller".into(),
                source: "windows_hid".into(),
                connection: "wireless".into(),
                level: Level::Percent(level),
                charging: status == BatteryStatus::Charging,
                at,
            })
        })
        .collect()
}

pub fn other(at: u64, bluetooth: bool) -> Vec<Device> {
    let mut found = gaming_hid(at);
    found.extend(crate::headsets::scan(at));
    if bluetooth {
        let mut bt = bluetooth_os(at);
        bluetooth_ble(&mut bt, at);
        let bt_names: Vec<_> = bt
            .values()
            .filter(|d| d.category == "controller")
            .map(|d| d.name.to_lowercase())
            .collect();
        found.retain(|d| !bt_names.contains(&d.name.to_lowercase()));
        found.extend(bt.into_values());
    }
    found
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
    let named = other
        .iter()
        .filter(|d| d.category == "controller" && d.name.to_ascii_lowercase().contains("xbox"));
    let one_pad = pads.len() == 1;
    let mut xbox = named;
    if let (Some(pad), Some(reading), None) = (pads.first_mut(), xbox.next(), xbox.next()) {
        if one_pad && pad.level != Level::Wired {
            pad.name = reading.name.clone();
            if reading.level.valid() && reading.at.abs_diff(pad.at) <= 65 {
                if reading.id.starts_with("bt:") {
                    pad.id = reading.id.clone();
                }
                pad.level = reading.level.clone();
                pad.source = reading.source.clone();
                pad.charging = reading.charging;
                pad.connection = reading.connection.clone();
                pad.at = reading.at;
            }
        }
    }
    let has_xinput = !pads.is_empty();
    pads.extend(
        other
            .iter()
            .filter(|d| {
                !generic_game_controller(&d.name)
                    && !(has_xinput
                        && d.category == "controller"
                        && d.name.to_lowercase().contains("xbox"))
            })
            .cloned(),
    );
    pads
}

pub fn samples(at: u64, count: usize) -> Vec<Device> {
    let labels = [
        ("Xbox Wireless Controller", "controller", 76),
        ("G733 Gaming Headset", "headset", 85),
        ("Mouse inalámbrico", "mouse", 92),
        ("Teclado", "keyboard", 97),
    ];
    (0..count)
        .map(|i| {
            let (name, kind, level) = labels[i % labels.len()];
            Device {
                id: format!("demo:{i}"),
                name: if i < 4 {
                    name.into()
                } else {
                    format!("{name} {}", i / 4 + 1)
                },
                category: kind.into(),
                source: "demo".into(),
                connection: "simulation".into(),
                level: Level::Percent(level),
                charging: i == 2,
                at,
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_xbox_uses_the_named_reading_without_duplicating_its_xinput_slot() {
        let xinput = Device {
            id: "xinput:1".into(),
            name: "Xbox · Ranura 2".into(),
            category: "controller".into(),
            source: "xinput".into(),
            connection: "wireless".into(),
            level: Level::Tier(2),
            charging: false,
            at: 100,
        };
        let xbox = Device {
            id: "bt:abc".into(),
            name: "Xbox Wireless Controller".into(),
            source: "bluetooth_windows".into(),
            connection: "bluetooth".into(),
            level: Level::Percent(76),
            ..xinput.clone()
        };
        let headset = Device {
            id: "g733:abc".into(),
            name: "G733 Gaming Headset".into(),
            category: "headset".into(),
            source: "logitech_g733".into(),
            connection: "usb_receiver".into(),
            level: Level::Percent(85),
            ..xinput.clone()
        };
        let ghost = Device {
            id: "hid:ghost".into(),
            name: "Dispositivo de juego  compatible con HID".into(),
            source: "windows_hid".into(),
            category: "other".into(),
            level: Level::Percent(10),
            ..xinput.clone()
        };
        let alias = Device {
            id: "bt:ghost".into(),
            name: " HID-compliant game controller (2) ".into(),
            source: "bluetooth_windows".into(),
            ..ghost.clone()
        };
        assert!(merge(Vec::new(), &[ghost.clone(), alias.clone()]).is_empty());
        let merged = merge(vec![xinput], &[ghost, xbox, headset, alias]);
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].id, "bt:abc");
        assert_eq!(merged[0].name, "Xbox Wireless Controller");
        assert_eq!(merged[0].level, Level::Percent(76));
        assert_eq!(merged[1].level, Level::Percent(85));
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

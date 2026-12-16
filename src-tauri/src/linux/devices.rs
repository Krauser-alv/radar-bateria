pub use crate::device_catalog::{category, samples};
use crate::domain::{Device, Level};
use gio::glib::{variant::ObjectPath, Variant};
use gio::{Cancellable, DBusCallFlags};
use std::{collections::HashMap, iter};

const SERVICE: &str = "org.freedesktop.UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const ROOT: &str = "/org/freedesktop/UPower";

pub fn xinput(_: u64) -> Vec<Device> {
    Vec::new()
}

pub fn paired_bluetooth_ids() -> iter::Empty<String> {
    iter::empty()
}

pub fn merge(mut pads: Vec<Device>, other: &[Device]) -> Vec<Device> {
    pads.extend_from_slice(other);
    pads
}

pub fn other(at: u64, bluetooth: bool) -> Vec<Device> {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::System, None::<&Cancellable>) else {
        return Vec::new();
    };
    let Ok(reply) = bus.call_sync(
        Some(SERVICE),
        ROOT,
        SERVICE,
        "EnumerateDevices",
        None,
        None,
        DBusCallFlags::NONE,
        1000,
        None::<&Cancellable>,
    ) else {
        return Vec::new();
    };
    let Some((paths,)) = reply.get::<(Vec<ObjectPath>,)>() else {
        return Vec::new();
    };
    let query = Variant::from((DEVICE,));
    paths
        .iter()
        .filter_map(|path| {
            let reply = bus
                .call_sync(
                    Some(SERVICE),
                    path.as_str(),
                    "org.freedesktop.DBus.Properties",
                    "GetAll",
                    Some(&query),
                    None,
                    DBusCallFlags::NONE,
                    1000,
                    None::<&Cancellable>,
                )
                .ok()?;
            let (props,) = reply.get::<(HashMap<String, Variant>,)>()?;
            reading(path.as_str(), &props, at, bluetooth)
        })
        .collect()
}

fn reading(
    path: &str,
    props: &HashMap<String, Variant>,
    at: u64,
    bluetooth: bool,
) -> Option<Device> {
    let kind = props.get("Type")?.get::<u32>()?;
    if kind <= 1 || props.get("IsPresent").and_then(Variant::get::<bool>) != Some(true) {
        return None;
    }
    let native = props
        .get("NativePath")
        .and_then(Variant::str)
        .unwrap_or_default();
    let wireless = kind == 28
        || native.starts_with("/org/bluez/")
        || native.contains("/bluetooth/")
        || native.starts_with("dev_");
    if wireless && !bluetooth {
        return None;
    }
    let state = props
        .get("State")
        .and_then(Variant::get::<u32>)
        .unwrap_or(0);
    let level = match props.get("BatteryLevel").and_then(Variant::get::<u32>) {
        Some(4) => Level::Tier(0),
        Some(3) => Level::Tier(1),
        Some(6) => Level::Tier(2),
        Some(7 | 8) => Level::Tier(3),
        _ => {
            let percent = props.get("Percentage")?.get::<f64>()?;
            let updated = props
                .get("UpdateTime")
                .and_then(Variant::get::<u64>)
                .unwrap_or(0);
            if !(0.0..=100.0).contains(&percent) || (state == 0 && updated == 0) {
                return None;
            }
            Level::Percent(percent.round() as u8)
        }
    };
    let (fallback, device_category) = match kind {
        2 => ("Batería", "other"),
        3 => ("UPS", "other"),
        5 => ("Ratón", "mouse"),
        6 => ("Teclado", "keyboard"),
        12 => ("Mando", "controller"),
        17 | 19 => ("Audífonos", "headset"),
        _ => ("Dispositivo", "other"),
    };
    let name = props
        .get("Model")
        .and_then(Variant::str)
        .map(str::trim)
        .filter(|name| !name.is_empty())
        .unwrap_or(fallback);
    Some(Device {
        id: format!("upower:{path}"),
        name: name.to_owned(),
        category: if device_category == "other" {
            category(name)
        } else {
            device_category
        }
        .into(),
        source: "upower".into(),
        connection: if wireless { "bluetooth" } else { "system" }.into(),
        level,
        charging: state == 1,
        at,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reports_present_batteries_with_known_values() {
        let mut props = HashMap::from([
            ("Type".to_owned(), 17u32.into()),
            ("IsPresent".to_owned(), true.into()),
            ("State".to_owned(), 1u32.into()),
            ("Percentage".to_owned(), 67.5f64.into()),
            ("Model".to_owned(), "Audífonos de prueba".into()),
            ("NativePath".to_owned(), "/org/bluez/hci0/dev_test".into()),
        ]);
        let path = "/org/freedesktop/UPower/devices/headset_test";
        let device = reading(path, &props, 42, true).unwrap();
        assert_eq!(device.category, "headset");
        assert_eq!(device.level, Level::Percent(68));
        assert!(device.charging);
        assert!(reading(path, &props, 42, false).is_none());
        props.insert("IsPresent".into(), false.into());
        assert!(reading(path, &props, 42, true).is_none());
        props.insert("IsPresent".into(), true.into());
        props.insert("State".into(), 0u32.into());
        assert!(reading(path, &props, 42, true).is_none());
        props.insert("UpdateTime".into(), 41u64.into());
        let updated = reading(path, &props, 42, true).unwrap();
        assert_eq!(updated.level, Level::Percent(68));
        assert!(!updated.charging);
        props.insert("BatteryLevel".into(), 3u32.into());
        assert_eq!(
            reading(path, &props, 42, true).unwrap().level,
            Level::Tier(1)
        );
    }
}

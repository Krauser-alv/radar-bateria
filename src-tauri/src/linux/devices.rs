use crate::battery::{ChargeState, InternalReading};
pub use crate::device_catalog::{category, samples};
use crate::domain::{Device, Level};
use gio::glib::{variant::ObjectPath, Variant};
use gio::{Cancellable, DBusCallFlags, DBusError};
use std::{collections::HashMap, iter};

const SERVICE: &str = "org.freedesktop.UPower";
const DEVICE: &str = "org.freedesktop.UPower.Device";
const ROOT: &str = "/org/freedesktop/UPower";
type Properties = HashMap<String, Variant>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScanError {
    Bus,
    Enumerate,
    Partial,
}

impl ScanError {
    pub fn message(self) -> &'static str {
        match self {
            Self::Bus => "No se pudo conectar al bus del sistema para consultar UPower.",
            Self::Enumerate => "UPower no respondió con una lista de dispositivos.",
            Self::Partial => "UPower no pudo leer todos los dispositivos.",
        }
    }
}

#[derive(Default)]
pub struct Scan {
    pub devices: Vec<Device>,
    pub internal: Vec<InternalReading>,
    pub error: Option<ScanError>,
}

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

pub fn other(at: u64, bluetooth: bool) -> Result<Scan, ScanError> {
    let Ok(bus) = gio::bus_get_sync(gio::BusType::System, None::<&Cancellable>) else {
        return Err(ScanError::Bus);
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
        return Err(ScanError::Enumerate);
    };
    let Some((paths,)) = reply.get::<(Vec<ObjectPath>,)>() else {
        return Err(ScanError::Enumerate);
    };
    let query = Variant::from((DEVICE,));
    Ok(scan(
        paths.iter().map(ObjectPath::as_str),
        at,
        bluetooth,
        |path| {
            match bus.call_sync(
                Some(SERVICE),
                path,
                "org.freedesktop.DBus.Properties",
                "GetAll",
                Some(&query),
                None,
                DBusCallFlags::NONE,
                1000,
                None::<&Cancellable>,
            ) {
                Ok(reply) => reply
                    .get::<(Properties,)>()
                    .map(|(props,)| Some(props))
                    .ok_or(()),
                // The device can disappear between enumeration and the property query.
                Err(error) if error.matches(DBusError::UnknownObject) => Ok(None),
                Err(_) => Err(()),
            }
        },
    ))
}

fn scan<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    at: u64,
    bluetooth: bool,
    mut properties: impl FnMut(&str) -> Result<Option<Properties>, ()>,
) -> Scan {
    let mut result = Scan::default();
    for path in paths {
        match properties(path) {
            Ok(Some(props)) => {
                result.internal.extend(internal_reading(path, &props, at));
                result.devices.extend(reading(path, &props, at, bluetooth));
            }
            Ok(None) => {}
            Err(()) => result.error = Some(ScanError::Partial),
        }
    }
    result
}

fn internal_reading(path: &str, props: &Properties, at: u64) -> Option<InternalReading> {
    if props.get("Type")?.get::<u32>()? != 2
        || !props.get("PowerSupply")?.get::<bool>()?
        || !props.get("IsPresent")?.get::<bool>()?
    {
        return None;
    }
    let value = |name| props.get(name).and_then(Variant::get::<f64>);
    let design_mwh = value("EnergyFullDesign").map(|wh| wh * 1000.0);
    let full_mwh = value("EnergyFull").map(|wh| wh * 1000.0);
    let charge = value("Percentage")
        .filter(|value| (0.0..=100.0).contains(value))
        .or_else(|| {
            let full = full_mwh.filter(|value| *value > 0.0)?;
            let percent = value("Energy")? * 100_000.0 / full;
            (0.0..=100.0).contains(&percent).then_some(percent)
        });
    let state = match props.get("State").and_then(Variant::get::<u32>) {
        Some(1) => ChargeState::Charging,
        Some(2) => ChargeState::Discharging,
        Some(4) => ChargeState::Full,
        Some(5) => ChargeState::Connected,
        _ => ChargeState::Unknown,
    };
    Some(InternalReading {
        id: format!("upower:{path}"),
        charge,
        design_mwh,
        full_mwh,
        state,
        cycles: props
            .get("ChargeCycles")
            .and_then(Variant::get::<i32>)
            .and_then(|n| u32::try_from(n).ok()),
        time_to_empty: props
            .get("TimeToEmpty")
            .and_then(Variant::get::<i64>)
            .and_then(|n| u64::try_from(n).ok()),
        at: props
            .get("UpdateTime")
            .and_then(Variant::get::<u64>)
            .filter(|n| *n > 0 && *n <= at),
    })
}

pub(crate) fn reading(path: &str, props: &Properties, at: u64, bluetooth: bool) -> Option<Device> {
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
    let updated = props.get("UpdateTime")?.get::<u64>()?;
    if updated == 0 || updated > at {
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
            if !(0.0..=100.0).contains(&percent) {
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
        at: updated,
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
        assert!(reading(path, &props, 42, true).is_none());
        props.insert("UpdateTime".into(), 43u64.into());
        assert!(reading(path, &props, 42, true).is_none());
        props.insert("UpdateTime".into(), 41u64.into());
        let device = reading(path, &props, 42, true).unwrap();
        assert_eq!(device.at, 41);
        assert_eq!(device.category, "headset");
        assert_eq!(device.level, Level::Percent(68));
        assert!(device.charging);
        assert!(reading(path, &props, 42, false).is_none());
        props.insert("IsPresent".into(), false.into());
        assert!(reading(path, &props, 42, true).is_none());
        props.insert("IsPresent".into(), true.into());
        props.insert("State".into(), 0u32.into());
        props.insert("UpdateTime".into(), 0u64.into());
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

    #[test]
    fn system_batteries_use_milliwatt_hours_and_hide_stale_live_values() {
        let mut props = Properties::from([
            ("Type".into(), 2u32.into()),
            ("PowerSupply".into(), true.into()),
            ("IsPresent".into(), true.into()),
            ("EnergyFullDesign".into(), 60.0f64.into()),
            ("EnergyFull".into(), 55.2f64.into()),
            ("Energy".into(), 46.92f64.into()),
            ("ChargeCycles".into(), 186i32.into()),
            ("State".into(), 2u32.into()),
            ("UpdateTime".into(), 1000u64.into()),
            ("TimeToEmpty".into(), 3600i64.into()),
        ]);
        let scan = scan(["/bat0", "/bat1"], 1100, true, |_| Ok(Some(props.clone())));
        assert_eq!(scan.internal.len(), 2);
        assert_ne!(scan.internal[0].id, scan.internal[1].id);
        let report = scan.internal[0]
            .clone()
            .health(1100, 75, Default::default());
        assert!(report.stale);
        assert!(report.charge.is_none());
        assert!(report.runtime_minutes.is_none());
        assert_eq!(report.health, Some(92.0));
        assert_eq!(report.cycles, Some(186));
        props.insert("PowerSupply".into(), false.into());
        assert!(internal_reading("/peripheral", &props, 1000).is_none());
        props.insert("PowerSupply".into(), true.into());
        props.insert("ChargeCycles".into(), (-1i32).into());
        let fresh =
            internal_reading("/bat0", &props, 1001)
                .unwrap()
                .health(1001, 75, Default::default());
        assert_eq!(fresh.charge.unwrap().round(), 85.0);
        assert_eq!(fresh.runtime_minutes, Some(60));
        assert!(fresh.cycles.is_none());
    }

    #[test]
    fn empty_enumeration_and_disconnect_races_are_distinct_from_read_errors() {
        let empty = scan([], 42, true, |_| unreachable!());
        assert!(empty.devices.is_empty());
        assert_eq!(empty.error, None);
        let removed = scan(["/device"], 42, true, |_| Ok(None));
        assert!(removed.devices.is_empty());
        assert_eq!(removed.error, None);
        let unavailable = scan(["/device"], 42, true, |_| Err(()));
        assert!(unavailable.devices.is_empty());
        assert_eq!(unavailable.error, Some(ScanError::Partial));

        let partial = scan(["/good", "/missing"], 42, true, |path| {
            if path == "/good" {
                Ok(Some(HashMap::from([
                    ("Type".into(), 6u32.into()),
                    ("IsPresent".into(), true.into()),
                    ("UpdateTime".into(), 40u64.into()),
                    ("Percentage".into(), 25.0f64.into()),
                ])))
            } else {
                Err(())
            }
        });
        assert_eq!(partial.devices[0].at, 40);
        assert_eq!(partial.error, Some(ScanError::Partial));
    }
}

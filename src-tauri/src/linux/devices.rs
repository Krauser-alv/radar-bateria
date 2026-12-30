use crate::battery::{ChargeState, InternalReading, InternalScan, SystemCharge};
pub use crate::device_catalog::category;
#[cfg(not(feature = "custom-protocol"))]
pub use crate::device_catalog::samples;
use crate::domain::{Device, Level};
use gio::glib::{variant::ObjectPath, Variant};
use gio::{Cancellable, DBusCallFlags, DBusError};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    iter,
    rc::Rc,
};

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
            Self::Bus => crate::i18n::text(
                "No se pudo conectar al bus del sistema para consultar UPower.",
                "Could not connect to the system bus to query UPower.",
            ),
            Self::Enumerate => crate::i18n::text(
                "UPower no respondió con una lista de dispositivos.",
                "UPower did not return a device list.",
            ),
            Self::Partial => crate::i18n::text(
                "UPower no pudo leer todos los dispositivos.",
                "UPower could not read all devices.",
            ),
        }
    }
}

#[derive(Default)]
pub struct Scan {
    pub devices: Vec<Device>,
    pub discovery: Vec<crate::device_catalog::Candidate>,
    mic_links: crate::microphone::Links,
    pub hid_links: Vec<(String, String)>,
    pub internal: InternalScan,
    pub error: Option<ScanError>,
}

pub fn xinput(_: u64) -> Vec<Device> {
    Vec::new()
}

pub fn paired_bluetooth_ids() -> iter::Empty<String> {
    iter::empty()
}

pub use crate::domain::merge_by_id as merge;

pub fn other(at: u64, bluetooth: bool, discovery: bool) -> Result<Scan, ScanError> {
    let mut scan = collect(at, bluetooth, false, discovery);
    crate::microphone::replace(
        scan.as_mut()
            .map(|s| std::mem::take(&mut s.mic_links))
            .unwrap_or_default(),
    );
    scan
}

pub fn power(at: u64) -> Result<InternalScan, ScanError> {
    Ok(collect(at, false, true, false)?.internal)
}

const PROPERTIES: &str = "org.freedesktop.DBus.Properties";
const DISPLAY: &str = "/org/freedesktop/UPower/devices/DisplayDevice";
const BUS: &str = "org.freedesktop.DBus";

fn upower_call(
    bus: &gio::DBusConnection,
    path: &str,
    interface: &str,
    method: &str,
    args: Option<&Variant>,
) -> Result<Variant, gio::glib::Error> {
    bus.call_sync(
        Some(SERVICE),
        path,
        interface,
        method,
        args,
        None,
        DBusCallFlags::NO_AUTO_START,
        1000,
        None::<&Cancellable>,
    )
}

fn properties(bus: &gio::DBusConnection, path: &str) -> Result<Option<Properties>, ()> {
    match upower_call(
        bus,
        path,
        PROPERTIES,
        "GetAll",
        Some(&Variant::from((DEVICE,))),
    ) {
        Ok(reply) => reply
            .get::<(Properties,)>()
            .map(|(props,)| Some(props))
            .ok_or(()),
        // The device can disappear between enumeration and the property query.
        Err(error) if error.matches(DBusError::UnknownObject) => Ok(None),
        Err(_) => Err(()),
    }
}

fn collect(
    at: u64,
    bluetooth: bool,
    internal_only: bool,
    discovery: bool,
) -> Result<Scan, ScanError> {
    let bus = gio::bus_get_sync(gio::BusType::System, None::<&Cancellable>)
        .map_err(|_| ScanError::Bus)?;
    let reply = upower_call(&bus, ROOT, SERVICE, "EnumerateDevices", None)
        .map_err(|_| ScanError::Enumerate)?;
    let (paths,) = reply
        .get::<(Vec<ObjectPath>,)>()
        .ok_or(ScanError::Enumerate)?;
    let mut result = scan(
        paths.iter().map(ObjectPath::as_str),
        at,
        bluetooth,
        |path| properties(&bus, path),
        internal_only,
        discovery,
    );
    if !result.internal.batteries.is_empty() {
        // The UPower API guarantees DisplayDevice's path, including across service restarts.
        result.internal.system = properties(&bus, DISPLAY)
            .ok()
            .flatten()
            .and_then(|props| display_reading(&props, at));
    }
    Ok(result)
}

#[derive(Clone, Copy)]
pub enum PowerEvent {
    Update,
    Topology,
    Sleep(bool),
}

pub struct PowerWatch {
    context: gio::glib::MainContext,
    state: Rc<Cell<Option<PowerEvent>>>,
    paths: Rc<RefCell<Vec<String>>>,
    _subscriptions: Vec<gio::SignalSubscription>,
}

impl PowerWatch {
    pub fn connect() -> Option<Self> {
        let context = gio::glib::MainContext::new();
        let state = Rc::new(Cell::new(None));
        let paths = Rc::new(RefCell::new(Vec::<String>::new()));
        let subscriptions = context
            .with_thread_default(|| {
                let bus = gio::bus_get_sync(gio::BusType::System, None::<&Cancellable>).ok()?;
                let update = state.clone();
                let known = paths.clone();
                let properties = bus.subscribe_to_signal(
                    Some(SERVICE),
                    Some(PROPERTIES),
                    Some("PropertiesChanged"),
                    None,
                    Some(DEVICE),
                    gio::DBusSignalFlags::NONE,
                    move |signal| {
                        if (signal.object_path == DISPLAY
                            || known.borrow().iter().any(|p| p == signal.object_path))
                            && update.get().is_none()
                        {
                            update.set(Some(PowerEvent::Update));
                        }
                    },
                );
                let topology = state.clone();
                let devices = bus.subscribe_to_signal(
                    Some(SERVICE),
                    Some(SERVICE),
                    None,
                    Some(ROOT),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |signal| {
                        if matches!(signal.signal_name, "DeviceAdded" | "DeviceRemoved")
                            && !matches!(topology.get(), Some(PowerEvent::Sleep(_)))
                        {
                            topology.set(Some(PowerEvent::Topology));
                        }
                    },
                );
                let topology = state.clone();
                let owner = bus.subscribe_to_signal(
                    Some(BUS),
                    Some(BUS),
                    Some("NameOwnerChanged"),
                    Some("/org/freedesktop/DBus"),
                    Some(SERVICE),
                    gio::DBusSignalFlags::NONE,
                    move |_| {
                        if !matches!(topology.get(), Some(PowerEvent::Sleep(_))) {
                            topology.set(Some(PowerEvent::Topology));
                        }
                    },
                );
                let power = state.clone();
                let sleep = bus.subscribe_to_signal(
                    Some("org.freedesktop.login1"),
                    Some("org.freedesktop.login1.Manager"),
                    Some("PrepareForSleep"),
                    Some("/org/freedesktop/login1"),
                    None,
                    gio::DBusSignalFlags::NONE,
                    move |signal| {
                        if let Some((sleeping,)) = signal.parameters.get::<(bool,)>() {
                            power.set(Some(PowerEvent::Sleep(sleeping)));
                        }
                    },
                );
                Some(vec![properties, devices, owner, sleep])
            })
            .ok()
            .flatten()?;
        Some(Self {
            context,
            state,
            paths,
            _subscriptions: subscriptions,
        })
    }

    pub fn paths(&self, power: &InternalScan) {
        *self.paths.borrow_mut() = power
            .batteries
            .iter()
            .filter_map(|b| b.id.strip_prefix("upower:").map(str::to_owned))
            .collect();
    }

    pub fn pending(&self) -> Option<PowerEvent> {
        while self.context.pending() {
            self.context.iteration(false);
        }
        self.state.take()
    }

    pub fn update(&self, at: u64) -> Result<InternalScan, ScanError> {
        let bus = gio::bus_get_sync(gio::BusType::System, None::<&Cancellable>)
            .map_err(|_| ScanError::Bus)?;
        let paths = self.paths.borrow();
        let mut scan = scan(
            paths.iter().map(String::as_str),
            at,
            false,
            |path| properties(&bus, path),
            true,
            false,
        );
        if !scan.internal.batteries.is_empty() {
            scan.internal.system = properties(&bus, DISPLAY)
                .ok()
                .flatten()
                .and_then(|props| display_reading(&props, at));
        }
        Ok(scan.internal)
    }
}

fn scan<'a>(
    paths: impl IntoIterator<Item = &'a str>,
    at: u64,
    bluetooth: bool,
    mut properties: impl FnMut(&str) -> Result<Option<Properties>, ()>,
    internal_only: bool,
    discovery: bool,
) -> Scan {
    let mut result = Scan::default();
    for path in paths {
        match properties(path) {
            Ok(Some(props)) => {
                if path == DISPLAY {
                    continue;
                }
                if internal_pack(&props) {
                    result
                        .internal
                        .batteries
                        .extend(internal_reading(path, &props, at));
                } else if !internal_only {
                    let reading = reading(path, &props, at, bluetooth);
                    if let Some(device) = reading {
                        if let Some(native) = props
                            .get("NativePath")
                            .and_then(Variant::str)
                            .filter(|_| discovery)
                        {
                            result
                                .hid_links
                                .push((native.to_owned(), device.id.clone()));
                        }
                        if device.category == "headset" {
                            if let Some(key) = ["NativePath", "Serial"].iter().find_map(|k| {
                                crate::microphone::platform::key(props.get(*k)?.str()?)
                            }) {
                                result.mic_links.insert(
                                    device.id.clone(),
                                    crate::headsets::microphone_link(key),
                                );
                            }
                        }
                        result.devices.push(device);
                    } else if let Some(device) = discovery
                        .then(|| peripheral(path, &props, at, bluetooth))
                        .flatten()
                    {
                        result.discovery.push(crate::device_catalog::Candidate {
                            device,
                            calibration: false,
                            related_id: None,
                        });
                    }
                }
            }
            Ok(None) => {}
            Err(()) => result.error = Some(ScanError::Partial),
        }
    }
    result.internal.incomplete = result.error.is_some();
    result.internal.batteries.sort_by(|a, b| a.id.cmp(&b.id));
    result
}

fn is_battery(props: &Properties) -> bool {
    props.get("Type").and_then(Variant::get::<u32>) == Some(2)
}

fn internal_pack(props: &Properties) -> bool {
    is_battery(props) && props.get("PowerSupply").and_then(Variant::get::<bool>) == Some(true)
}

fn present(props: &Properties) -> bool {
    props.get("IsPresent").and_then(Variant::get::<bool>) == Some(true)
}

fn reported_at(props: &Properties, now: u64) -> Option<u64> {
    props
        .get("UpdateTime")
        .and_then(Variant::get::<u64>)
        .filter(|at| *at > 0 && *at <= now)
}

fn power_state(props: &Properties, charge: Option<f64>) -> ChargeState {
    match props.get("State").and_then(Variant::get::<u32>) {
        Some(1) => ChargeState::Charging,
        Some(2 | 3) => ChargeState::Discharging,
        Some(4) if charge.is_some_and(|percent| percent.round() < 100.0) => ChargeState::Connected,
        Some(4) => ChargeState::Full,
        Some(5) if charge == Some(100.0) => ChargeState::Full,
        Some(5) => ChargeState::Connected,
        _ => ChargeState::Unknown,
    }
}

fn display_reading(props: &Properties, now: u64) -> Option<SystemCharge> {
    if !is_battery(props) || !present(props) {
        return None;
    }
    let percent = props.get("Percentage")?.get::<f64>()?;
    (0.0..=100.0).contains(&percent).then(|| SystemCharge {
        percent,
        state: power_state(props, Some(percent)),
        at: reported_at(props, now),
    })
}

fn internal_reading(path: &str, props: &Properties, at: u64) -> Option<InternalReading> {
    if !internal_pack(props) || !present(props) {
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
    let state = power_state(props, charge);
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
        at: reported_at(props, at),
    })
}

fn peripheral(path: &str, props: &Properties, at: u64, bluetooth: bool) -> Option<Device> {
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
    let (fallback, device_category) = match kind {
        2 => (crate::i18n::text("Batería", "Battery"), "other"),
        3 => ("UPS", "other"),
        5 => (crate::i18n::text("Ratón", "Mouse"), "mouse"),
        6 => (crate::i18n::text("Teclado", "Keyboard"), "keyboard"),
        12 => (crate::i18n::text("Mando", "Controller"), "controller"),
        17 | 19 => (crate::i18n::text("Audífonos", "Headphones"), "headset"),
        _ => (crate::i18n::text("Periférico", "Peripheral"), "other"),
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
        connection: if wireless {
            "bluetooth"
        } else if native.split('/').any(|segment| {
            segment
                .strip_prefix("usb")
                .is_some_and(|bus| !bus.is_empty() && bus.bytes().all(|b| b.is_ascii_digit()))
        }) {
            "usb"
        } else {
            "system"
        }
        .into(),
        level: Level::Unknown,
        charging: false,
        at,
    })
}

pub(crate) fn reading(path: &str, props: &Properties, at: u64, bluetooth: bool) -> Option<Device> {
    let mut device = peripheral(path, props, at, bluetooth)?;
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
            if !(0.0..=100.0).contains(&percent)
                || (percent == 0.0
                    && state == 0
                    && props.get("BatteryLevel").and_then(Variant::get::<u32>) != Some(1))
            {
                return None;
            }
            Level::Percent(percent.round() as u8)
        }
    };
    device.level = level;
    device.charging = state == 1;
    device.at = updated;
    Some(device)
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
        let scan = scan(
            ["/bat0", "/bat1"],
            1100,
            true,
            |_| Ok(Some(props.clone())),
            false,
            true,
        );
        assert_eq!(scan.internal.batteries.len(), 2);
        assert!(scan.devices.is_empty());
        assert_ne!(scan.internal.batteries[0].id, scan.internal.batteries[1].id);
        let report = scan.internal.batteries[0]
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
        let empty = scan([], 42, true, |_| unreachable!(), false, true);
        assert!(empty.devices.is_empty());
        assert_eq!(empty.error, None);
        let removed = scan(["/device"], 42, true, |_| Ok(None), false, true);
        assert!(removed.devices.is_empty());
        assert_eq!(removed.error, None);
        let unavailable = scan(["/device"], 42, true, |_| Err(()), false, true);
        assert!(unavailable.devices.is_empty());
        assert_eq!(unavailable.error, Some(ScanError::Partial));

        let partial = scan(
            ["/good", "/missing"],
            42,
            true,
            |path| {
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
            },
            false,
            true,
        );
        assert_eq!(partial.devices[0].at, 40);
        assert_eq!(partial.error, Some(ScanError::Partial));
    }

    #[test]
    fn bluetooth_disabled_keeps_usb_and_never_turns_unknown_into_zero() {
        let usb = Properties::from([
            ("Type".into(), 5u32.into()),
            ("IsPresent".into(), true.into()),
            (
                "NativePath".into(),
                "/sys/devices/usb1/1-2/0003:ABCD:1200.0001".into(),
            ),
            ("UpdateTime".into(), 95u64.into()),
            ("State".into(), 2u32.into()),
            ("Percentage".into(), 48.0f64.into()),
        ]);
        let mut bt = usb.clone();
        bt.insert("NativePath".into(), "/org/bluez/hci0/dev_fixture".into());
        let mut unknown = usb.clone();
        unknown.insert("Percentage".into(), 0.0f64.into());
        unknown.insert("State".into(), 0u32.into());
        unknown.insert("BatteryLevel".into(), 0u32.into());
        let mut zero = unknown.clone();
        zero.insert("BatteryLevel".into(), 1u32.into());
        assert_eq!(
            reading("/zero", &zero, 100, false).unwrap().level,
            Level::Percent(0)
        );
        let report = scan(
            ["/usb", "/bt", "/unknown"],
            100,
            false,
            |path| {
                Ok(Some(match path {
                    "/bt" => bt.clone(),
                    "/usb" => usb.clone(),
                    _ => unknown.clone(),
                }))
            },
            false,
            true,
        );
        assert_eq!(report.devices.len(), 1);
        assert_eq!(report.devices[0].connection, "usb");
        assert_eq!(report.devices[0].level, Level::Percent(48));
        assert_eq!(report.discovery.len(), 1);
        assert_eq!(report.discovery[0].device.level, Level::Unknown);
    }

    #[test]
    fn aggregate_distinguishes_ups_age_and_charge_limit() {
        let mut props = Properties::from([
            ("Type".into(), 2u32.into()),
            ("PowerSupply".into(), true.into()),
            ("IsPresent".into(), true.into()),
            ("EnergyFullDesign".into(), 50.0f64.into()),
            ("EnergyFull".into(), 50.0f64.into()),
            ("Percentage".into(), 79.6f64.into()),
            ("UpdateTime".into(), 1_000u64.into()),
            ("State".into(), 5u32.into()),
        ]);
        let d = display_reading(&props, 1010).unwrap();
        assert_eq!(d.current(1010, 75), Some(80));
        assert_eq!(d.state, ChargeState::Connected);
        assert_eq!(d.current(1076, 75), None);
        assert_eq!(d.at, display_reading(&props, 1076).unwrap().at);
        let pack =
            internal_reading("/bat0", &props, 1010)
                .unwrap()
                .health(1010, 75, Default::default());
        assert_eq!(pack.health, Some(100.0));
        assert_eq!(pack.state, ChargeState::Connected);
        props.insert("State".into(), 1u32.into());
        assert_eq!(
            display_reading(&props, 1010).unwrap().state,
            ChargeState::Charging
        );
        props.insert("State".into(), 5u32.into());
        props.insert("Percentage".into(), 100.0f64.into());
        assert_eq!(
            display_reading(&props, 1010).unwrap().state,
            ChargeState::Full
        );
        props.insert("Type".into(), 3u32.into());
        assert!(display_reading(&props, 1010).is_none());
    }
}

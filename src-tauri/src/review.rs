use crate::{
    battery::{ChargeState, InternalReading, InternalScan, SystemCharge},
    changed,
    domain::{Device, KnownDevice, Level, Settings},
    now, tick, Shared,
};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

pub const OFFLINE: &str = "review:offline";

const DEVICES: [(&str, &str, &str, &str, Level); 4] = [
    (
        "review:controller",
        "Xbox Review Controller",
        "controller",
        "xinput",
        Level::Tier(2),
    ),
    (
        "review:headset",
        "Review Headset",
        "headset",
        "ble",
        Level::Percent(81),
    ),
    (
        "review:mouse",
        "Review Mouse",
        "mouse",
        "ble",
        Level::Percent(55),
    ),
    (
        "review:keyboard",
        "Review Keyboard",
        "keyboard",
        "ble",
        Level::Percent(96),
    ),
];

pub fn configure(settings: &mut Settings, discovery: bool) {
    settings.tracked = Some(
        DEVICES
            .iter()
            .map(|(id, ..)| id.to_string())
            .chain([OFFLINE.to_string()])
            .collect(),
    );
    if discovery {
        settings.tracked = Some(
            ["review:registered", "review:hidden", OFFLINE]
                .map(String::from)
                .into(),
        );
        settings.language = crate::i18n::Preference::Es;
    }
    settings.show_internal_batteries = Some(true);
    settings.shortcut_enabled = false;
    settings.startup = false;
    settings.enabled = false;
}

fn readings(at: u64) -> Vec<Device> {
    DEVICES
        .iter()
        .map(|(id, name, category, source, level)| Device {
            id: (*id).into(),
            name: (*name).into(),
            category: (*category).into(),
            source: (*source).into(),
            connection: "simulation".into(),
            level: level.clone(),
            charging: *id == "review:keyboard",
            at,
        })
        .collect()
}

fn discovery_devices(at: u64, empty: bool) -> (Vec<Device>, Vec<crate::device_catalog::Candidate>) {
    let reading =
        |id: &str, name: &str, category: &str, source: &str, connection: &str, level| Device {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            source: source.into(),
            connection: connection.into(),
            level,
            charging: false,
            at,
        };
    let mut devices = vec![reading(
        "review:registered",
        "Review Tracked Mouse",
        "mouse",
        "ble",
        "bluetooth",
        Level::Percent(44),
    )];
    if empty {
        return (devices, Vec::new());
    }
    devices.extend([
        reading(
            "review:discover-xbox",
            "Xbox Wireless Controller (simulado)",
            "controller",
            "xinput",
            "wireless",
            Level::Tier(2),
        ),
        reading(
            "review:discover-ble",
            "Review BLE Mouse",
            "mouse",
            "ble",
            "bluetooth",
            Level::Percent(64),
        ),
        reading(
            "review:discover-ble2",
            "Review BLE Mouse",
            "mouse",
            "ble",
            "bluetooth",
            Level::Percent(36),
        ),
        reading(
            "review:discover-bt",
            "Review Bluetooth Headphones",
            "headset",
            "bluetooth_windows",
            "bluetooth",
            Level::Percent(52),
        ),
        reading(
            "review:discover-g733",
            "Logitech G733 (simulado)",
            "headset",
            "logitech_g733",
            "usb_receiver",
            Level::Percent(78),
        ),
        reading(
            "review:receiver-waiting",
            "Logitech G733 · receptor de prueba",
            "headset",
            "logitech_g733",
            "usb_receiver",
            Level::Unknown,
        ),
        reading(
            "review:hidden",
            "Review Hidden Keyboard",
            "keyboard",
            "ble",
            "bluetooth",
            Level::Percent(93),
        ),
    ]);
    let candidates = [
        (
            reading(
                "review:discover-usb",
                "Review USB Keyboard",
                "keyboard",
                "hid",
                "usb",
                Level::Unknown,
            ),
            None,
        ),
        (
            reading(
                "review:discover-alias",
                "Review BLE Mouse",
                "mouse",
                "hid",
                "bluetooth",
                Level::Unknown,
            ),
            Some("review:discover-ble".into()),
        ),
    ]
    .into_iter()
    .map(|(device, related_id)| crate::device_catalog::Candidate {
        device,
        calibration: false,
        related_id,
    })
    .collect();
    (devices, candidates)
}

fn power(at: u64) -> InternalScan {
    InternalScan {
        batteries: vec![
            InternalReading {
                id: "review:internal-1".into(),
                charge: Some(80.0),
                design_mwh: Some(60000.0),
                full_mwh: Some(54000.0),
                cycles: Some(142),
                state: ChargeState::Discharging,
                time_to_empty: Some(21600),
                at: Some(at),
            },
            InternalReading {
                id: "review:internal-2".into(),
                charge: Some(55.0),
                design_mwh: Some(30000.0),
                full_mwh: Some(24000.0),
                cycles: Some(220),
                state: ChargeState::Discharging,
                time_to_empty: Some(14400),
                at: Some(at),
            },
        ],
        system: Some(SystemCharge {
            percent: 72.31,
            state: ChargeState::Discharging,
            at: Some(at),
        }),
        incomplete: false,
    }
}

pub fn start(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<Shared>();
        let mut due = Instant::now();
        {
            let mut model = state.model.lock().unwrap();
            if model.discovery_review && !model.settings.devices.contains_key("review:hidden") {
                model
                    .settings
                    .devices
                    .entry("review:hidden".into())
                    .or_default()
                    .hidden = true;
            }
            model.remember_device(KnownDevice {
                id: OFFLINE.into(),
                name: "Review Offline Mouse".into(),
                category: "mouse".into(),
            });
        }
        loop {
            let requested = state.scan.swap(false, Ordering::Relaxed)
                | state.refresh.swap(false, Ordering::Relaxed);
            let at = now();
            let mut model = state.model.lock().unwrap();
            let editing = model.edit.is_some();
            let refresh = requested || Instant::now() >= due;
            if refresh {
                if model.discovery_review {
                    let (mut devices, candidates) = discovery_devices(at, model.discovery_empty);
                    if !model.settings.bluetooth {
                        devices.retain(|device| device.connection != "bluetooth");
                    }
                    model.other = devices;
                    model.discovery_extra = candidates;
                } else {
                    model.other = readings(at);
                }
                model.update_power(power(at), at);
                model.apply_readings(at);
                model.search_completed = model.search_requested;
                model.search_input_completed = model.search_requested;
                model.discovery_requested = false;
                model.discovery_in_flight = false;
                due = Instant::now() + Duration::from_secs(model.settings.poll_devices_secs);
            }
            drop(model);
            if refresh {
                changed(&handle);
            }
            if editing {
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || tick(&app));
            }
            std::thread::sleep(Duration::from_millis(if editing { 100 } else { 500 }));
        }
    });
}

#[cfg(target_os = "linux")]
pub fn report_hud(app: &AppHandle, native_windows: usize) {
    if !std::env::args().any(|arg| arg == "--review-hud-report") {
        return;
    }
    let state = app.state::<Shared>();
    let model = state.model.lock().unwrap();
    if !model.app_review {
        return;
    }
    let widgets: Vec<_> = model.layers.values().flat_map(|layer| layer.widgets.iter()).map(|widget| serde_json::json!({"id": widget.key, "geometry": widget.geometry, "rows": widget.rows.len(), "opacity": widget.opacity})).collect();
    let report = serde_json::json!({"capabilities":model.hud_capabilities, "native_windows": native_windows, "panel_open": app.get_webview_window("main").is_some(), "compact":model.compact_open, "widgets":widgets});
    if let Ok(json) = serde_json::to_vec_pretty(&report) {
        let file = model.dir.join("review-hud.json");
        let temporary = file.with_extension("tmp");
        if std::fs::write(&temporary, json).is_ok() {
            let _ = std::fs::rename(temporary, file);
        }
    }
}

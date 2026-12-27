use crate::{
    battery::{ChargeState, InternalReading, InternalScan, SystemCharge},
    changed,
    domain::{BatteryMode, Device, KnownDevice, Level, ManualDevice, Settings},
    now, tick, Model, Shared,
};
use std::{
    sync::atomic::Ordering,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

pub const OFFLINE: &str = "review:offline";
const TRANSITION: &str = "review:source-transition";
const TRANSITION_NAME: &str = "Review Battery Source";

#[derive(Clone, Copy, PartialEq, serde::Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiscoveryScene {
    Mixed,
    Empty,
    Manual,
    Automatic,
    Zero,
    Receiver,
    Offline,
}

pub fn select_discovery_scene(model: &mut Model, value: &str) -> Result<(), String> {
    let scene = match value {
        "mixed" => DiscoveryScene::Mixed,
        "empty" => DiscoveryScene::Empty,
        "manual" => DiscoveryScene::Manual,
        "automatic" => DiscoveryScene::Automatic,
        "zero" => DiscoveryScene::Zero,
        "receiver" => DiscoveryScene::Receiver,
        "offline" => DiscoveryScene::Offline,
        _ => return Err(crate::i18n::tr("native.unknown_action").into()),
    };
    if scene == DiscoveryScene::Manual {
        let mut settings = model.settings.clone();
        configure_transition(&mut settings);
        model.save_settings(&settings)?;
        model.settings = settings;
        model.revision += 1;
        model.other.retain(|device| device.id != TRANSITION);
    }
    model.discovery_scene = scene;
    Ok(())
}

fn configure_transition(settings: &mut Settings) {
    settings.manual_devices.insert(
        TRANSITION.into(),
        ManualDevice {
            name: TRANSITION_NAME.into(),
            category: "headset".into(),
            percent: 20,
            at: now(),
            mode: BatteryMode::Fallback,
            automatic_seen: false,
        },
    );
    if let Some(tracked) = settings.tracked.as_mut() {
        tracked.insert(TRANSITION.into());
    }
}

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
        configure_transition(settings);
    }
    settings.show_internal_batteries = Some(true);
    settings.shortcut_enabled = false;
    settings.startup = false;
    settings.check_updates = false;
    settings.update_prompt_seen = true;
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

fn discovery_devices(
    at: u64,
    scene: DiscoveryScene,
) -> (Vec<Device>, Vec<crate::device_catalog::Candidate>) {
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
    let level = match scene {
        DiscoveryScene::Automatic => Some(Level::Percent(78)),
        DiscoveryScene::Zero => Some(Level::Percent(0)),
        DiscoveryScene::Receiver => Some(Level::Unknown),
        _ => None,
    };
    if let Some(level) = level {
        devices.push(reading(
            TRANSITION,
            TRANSITION_NAME,
            "headset",
            "logitech_g733",
            "usb_receiver",
            level,
        ));
    }
    if scene != DiscoveryScene::Mixed {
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

pub fn start(app: &AppHandle, redesign: bool) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<Shared>();
        let mut due = Instant::now();
        {
            let mut model = state.model.lock().unwrap();
            if (model.discovery_review || redesign)
                && !model.settings.devices.contains_key("review:hidden")
            {
                model
                    .settings
                    .devices
                    .entry("review:hidden".into())
                    .or_default()
                    .hidden = true;
                if let Some(tracked) = model.settings.tracked.as_mut() {
                    tracked.insert("review:hidden".into());
                }
            }
            if !model.discovery_review {
                model.mics.insert("review:headset".into(), false);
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
            let mic_expired = model.expire_mics(Instant::now());
            let refresh = requested || Instant::now() >= due;
            if refresh {
                if model.discovery_review {
                    let (mut devices, candidates) = discovery_devices(at, model.discovery_scene);
                    if !model.settings.bluetooth {
                        devices.retain(|device| device.connection != "bluetooth");
                    }
                    model.other = devices;
                    model.discovery_extra = candidates;
                } else {
                    let mut devices = readings(at);
                    if redesign {
                        let (additional, candidates) = discovery_devices(at, DiscoveryScene::Mixed);
                        devices.extend(additional.into_iter().filter(|device| {
                            model.settings.bluetooth || device.connection != "bluetooth"
                        }));
                        model.discovery_extra = candidates;
                    }
                    model.other = devices;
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
            if refresh || mic_expired {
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

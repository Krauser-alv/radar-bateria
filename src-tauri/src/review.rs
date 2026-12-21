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

pub fn configure(settings: &mut Settings) {
    settings.tracked = Some(
        DEVICES
            .iter()
            .map(|(id, ..)| id.to_string())
            .chain([OFFLINE.to_string()])
            .collect(),
    );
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
                model.other = readings(at);
                model.update_power(power(at), at);
                model.apply_readings(at);
                model.search_completed = model.search_requested;
                model.discovery_requested = false;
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
        let _ = std::fs::write(model.dir.join("review-hud.json"), json);
    }
}

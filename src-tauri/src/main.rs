#![cfg_attr(windows, windows_subsystem = "windows")]

mod backup;
mod battery;
mod brand;
mod data;
mod device_catalog;
#[cfg_attr(target_os = "linux", path = "linux/devices.rs")]
mod devices;
mod domain;
mod geometry;
#[cfg_attr(target_os = "linux", path = "linux/headsets.rs")]
mod headsets;
mod health_view;
mod history;
#[cfg_attr(target_os = "linux", path = "linux/hud.rs")]
mod hud;
mod hud_runtime;
mod i18n;
mod microphone;
#[cfg_attr(target_os = "linux", path = "linux/native.rs")]
mod native;
mod panel;
#[cfg(not(feature = "custom-protocol"))]
mod review;
#[cfg(test)]
mod simulated_tests;
mod storage;
mod updates;

use domain::{Axis, Device, KnownDevice, Placement, Profile, Settings};
use geometry::Screen;
use geometry::{Layout, Rect};
use history::{History, HistoryView};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Mutex,
    },
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use tauri::{
    menu::{Menu, MenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, State, WebviewWindow, WebviewWindowBuilder,
};

const APP_NAME: &str = "Radar de Batería";

pub fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

#[derive(Clone, Debug, Serialize, PartialEq)]
struct Row {
    id: String,
    name: String,
    icon: String,
    level: domain::Level,
    charging: bool,
    low: bool,
    runtime: Option<history::BatteryTime>,
    mic_muted: Option<bool>,
    #[serde(skip)]
    mic_highlight: bool,
    demo: bool,
}
impl Row {
    fn needs_full_opacity(&self, smart: bool) -> bool {
        smart && !self.charging && self.level.score() <= 20
    }
}

const MASKS: &[u8; 7 * 64 * 64] = include_bytes!("hud-icons.alpha");
fn icon_index(kind: &str) -> usize {
    match kind {
        "controller" => 0,
        "headset" => 1,
        "mouse" => 2,
        "keyboard" => 3,
        "mic" => 5,
        "micOff" => 6,
        _ => 4,
    }
}
#[derive(Clone, Debug)]
struct Widget {
    key: String,
    rows: Vec<Row>,
    extra: usize,
    geometry: Rect,
    layout: Layout,
    opacity: u8,
    smart: bool,
    glass: bool,
}
#[derive(Clone, Debug)]
struct Layer {
    scale: f64,
    widgets: Vec<Widget>,
    size: u8,
    style: u8,
    editing: bool,
}
#[derive(Clone, Debug, Default, Serialize)]
struct HudCapabilities {
    session: &'static str,
    floating: bool,
    transparency: bool,
    click_through: bool,
    positioning: bool,
    multi_monitor: bool,
    global_shortcut: bool,
    fullscreen_detection: bool,
    drag: bool,
    compact: bool,
    layer_shell: bool,
}

#[cfg(windows)]
fn hud_capabilities() -> HudCapabilities {
    HudCapabilities {
        session: "win32",
        floating: true,
        transparency: true,
        click_through: true,
        positioning: true,
        multi_monitor: true,
        global_shortcut: true,
        fullscreen_detection: true,
        drag: true,
        ..HudCapabilities::default()
    }
}
#[cfg(target_os = "linux")]
fn hud_capabilities() -> HudCapabilities {
    hud::capabilities()
}

#[derive(Clone)]
#[cfg(windows)]
struct Drag {
    key: String,
    grab: (f64, f64),
    pending: Option<Placement>,
}
#[derive(Clone, Serialize)]
struct LowBatteryAlert {
    id: u64,
    name: String,
    level: domain::Level,
    preview: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
struct Notice {
    key: &'static str,
    name: String,
}

struct Model {
    dir: PathBuf,
    health_review: bool,
    app_review: bool,
    settings: Settings,
    revision: u64,
    screens: Vec<Screen>,
    hud_capabilities: HudCapabilities,
    reduce_transparency: bool,
    native_brand: (domain::Palette, domain::AppIcon),
    hud_runtime: BTreeMap<String, hud_runtime::Cached>,
    compact_open: bool,
    pads: Vec<Device>,
    other: Vec<Device>,
    #[cfg(target_os = "linux")]
    upower_error: Option<devices::ScanError>,
    internal_batteries: battery::InternalScan,
    power_since: u64,
    power_revision: u64,
    known_devices: BTreeMap<String, KnownDevice>,
    low: BTreeSet<String>,
    edit: Option<Instant>,
    #[cfg(windows)]
    drag: Option<Drag>,
    demo: usize,
    search_requested: u64,
    search_completed: u64,
    discovery_requested: bool,
    discovery_in_flight: bool,
    search_input_completed: u64,
    automatic_seen_pending: bool,
    discovery_extra: Vec<device_catalog::Candidate>,
    #[cfg(not(feature = "custom-protocol"))]
    discovery_review: bool,
    #[cfg(not(feature = "custom-protocol"))]
    discovery_scene: review::DiscoveryScene,
    inventory: Vec<headsets::DiscoveredHid>,
    mics: microphone::States,
    mic_until: BTreeMap<String, Instant>,
    layers: BTreeMap<String, Layer>,
    history: Option<History>,
    db_preferences: bool,
    message: Option<String>,
    notices: Vec<Notice>,
    low_battery_alert: Option<(Instant, LowBatteryAlert)>,
    fullscreen: bool,
    last_charge: BTreeMap<String, bool>,
    stale_seen: BTreeSet<String>,
    stale_due: Option<Instant>,
}
struct Shared {
    model: Mutex<Model>,
    #[cfg(windows)]
    software_rendering: AtomicBool,
    health_cache: Mutex<Option<health_view::Cached>>,
    hud_runtime_queue: Mutex<hud_runtime::Queue>,
    refresh: AtomicBool,
    other_updated: AtomicBool,
    #[cfg(windows)]
    power_update: AtomicBool,
    scan: AtomicBool,
    opening_panel: AtomicBool,
    #[cfg(windows)]
    hud: Mutex<hud::Hud>,
    capturing: AtomicBool,
    capture_cancel: AtomicBool,
}

impl Model {
    fn update_mics(&mut self, next: microphone::States, now: Instant) -> bool {
        if self.mics == next {
            return false;
        }
        self.mic_until.retain(|id, _| next.contains_key(id));
        for (id, muted) in &next {
            if self.mics.get(id).is_some_and(|old| old != muted) {
                self.mic_until
                    .insert(id.clone(), now + Duration::from_secs(2));
            }
        }
        self.mics = next;
        true
    }
    fn expire_mics(&mut self, now: Instant) -> bool {
        let before = self.mic_until.len();
        self.mic_until.retain(|_, until| *until > now);
        before != self.mic_until.len()
    }

    fn profile(&self) -> &Profile {
        self.settings.profile(&self.settings.active)
    }
    fn queue_search(&mut self, discovery: bool) -> bool {
        let pending = self.is_searching();
        if pending && (!discovery || self.discovery_requested || self.discovery_in_flight) {
            return false;
        }
        self.search_requested += 1;
        self.discovery_requested |= discovery;
        true
    }

    fn is_searching(&self) -> bool {
        self.search_completed.min(self.search_input_completed) != self.search_requested
    }

    fn readings(&self) -> Vec<Device> {
        devices::merge(self.pads.clone(), &self.other)
    }
    fn resolved_readings(&self, at: u64) -> BTreeMap<String, Device> {
        let mut raw: BTreeMap<_, _> = self
            .readings()
            .into_iter()
            .map(|d| (d.id.clone(), d))
            .collect();
        let mut resolved = BTreeMap::new();
        for id in self.settings.manual_devices.keys() {
            if let Some(device) = self.settings.resolve_battery(id, raw.remove(id), at) {
                resolved.insert(id.clone(), device);
            }
        }
        resolved.extend(
            raw.into_iter()
                .filter(|(_, d)| d.at <= at && domain::recent(d, &self.settings, at)),
        );
        resolved
    }

    fn peripheral_catalog(&self) -> BTreeMap<String, KnownDevice> {
        let mut catalog = self.known_devices.clone();
        for (id, manual) in &self.settings.manual_devices {
            catalog.entry(id.clone()).or_insert_with(|| KnownDevice {
                id: id.clone(),
                name: manual.name.clone(),
                category: manual.category.clone(),
            });
        }
        catalog
    }

    fn internal_devices(&self, at: u64) -> impl Iterator<Item = Device> + '_ {
        self.internal_batteries
            .batteries
            .iter()
            .enumerate()
            .map(move |(slot, reading)| {
                let mut device = reading.device(slot, at, self.settings.poll_devices_secs + 45);
                if let Some(known) = self.known_devices.get(&device.id) {
                    device.name.clone_from(&known.name);
                }
                device
            })
    }
    fn reset_power(&mut self, at: u64) {
        self.power_since = at;
        self.power_revision += 1;
        for battery in &mut self.internal_batteries.batteries {
            battery.at = None;
            if let Some(history) = &mut self.history {
                history.split_next(&battery.id);
            }
        }
        self.internal_batteries.system = None;
    }
    fn update_power(&mut self, scan: battery::InternalScan, at: u64) -> bool {
        let mut scan = scan;
        if scan.incomplete {
            // Keep catalog/history intact if the service goes away. Only keep stale
            // display data until a successful enumeration confirms removal.
            for previous in &self.internal_batteries.batteries {
                if !scan
                    .batteries
                    .iter()
                    .any(|reading| reading.id == previous.id)
                {
                    let mut previous = previous.clone();
                    previous.at = None;
                    scan.batteries.push(previous);
                }
            }
        }
        for reading in &mut scan.batteries {
            reading.at = reading.at.filter(|updated| *updated >= self.power_since);
        }
        if let Some(system) = &mut scan.system {
            system.at = system.at.filter(|updated| *updated >= self.power_since);
        }
        let freshness = self.settings.poll_devices_secs + 45;
        let changed = !self.internal_batteries.same_display(&scan, at, freshness);
        if changed {
            self.power_revision += 1;
        }
        self.internal_batteries = scan;
        let current: Vec<_> = self.internal_devices(at).collect();
        for device in &current {
            self.remember_device(device.into());
        }
        changed
    }
    fn remember_devices(&mut self, readings: &[Device]) {
        for device in readings {
            if self.settings.tracks(&device.id) {
                self.remember_device(device.into());
            }
        }
    }
    fn remember_device(&mut self, entry: KnownDevice) {
        if self.known_devices.get(&entry.id) == Some(&entry) {
            return;
        }
        if let Some(db) = &self.history {
            if let Err(error) = db.remember_device(&entry) {
                self.message = Some(format!(
                    "{}: {error}",
                    i18n::text(
                        "No se pudo guardar el dispositivo",
                        "Could not save the device"
                    )
                ));
                return;
            }
        }
        self.known_devices.insert(entry.id.clone(), entry);
    }
    fn apply_readings(&mut self, at: u64) {
        let readings = self.readings();
        self.remember_devices(&readings);
        for device in &readings {
            if device.level.valid() && device.at <= at && domain::recent(device, &self.settings, at)
            {
                if let Some(entry) = self.settings.manual_devices.get_mut(&device.id) {
                    self.automatic_seen_pending |= !entry.automatic_seen;
                    entry.automatic_seen = true;
                }
            }
        }
        // These observations belong to the engine and do not conflict with panel edits.
        if self.automatic_seen_pending {
            let settings = self.settings.clone();
            if let Err(error) = self.save_settings(&settings) {
                self.message = Some(error);
            }
        }
        // Reuse the same list: pass &[Device] to update_alerts to avoid cloning
        self.update_alerts(at, &readings);
        if self.settings.history {
            let devices: Vec<_> = readings
                .into_iter()
                .filter(|d| self.settings.tracks(&d.id) && domain::recent(d, &self.settings, at))
                .chain(
                    self.internal_devices(at)
                        .into_iter()
                        .filter(|device| device.level.valid()),
                )
                .collect();
            if let Some(db) = self.history.as_mut() {
                if let Err(error) = db.record(&devices[..], at, self.settings.retention) {
                    self.message = Some(error);
                }
            }
        }
        self.stale_alerts();
    }

    fn update_alerts(&mut self, at: u64, devices: &[Device]) {
        let mut next = BTreeSet::new();
        let mut notices = Vec::new();
        let mut low_alert = None;
        let mut charge = BTreeMap::new();
        let p = self.profile();
        for d in devices {
            if !domain::selectable(d, &self.settings, at) {
                continue;
            }
            let name = self
                .settings
                .devices
                .get(&d.id)
                .filter(|v| !v.alias.is_empty())
                .map_or(&d.name, |v| &v.alias);
            if let Some(before) = self.last_charge.get(&d.id) {
                if !before && d.charging && self.settings.notify_charging {
                    notices.push(Notice {
                        key: "native.charge_started",
                        name: name.clone(),
                    });
                } else if *before
                    && !d.charging
                    && d.level == domain::Level::Percent(100)
                    && self.settings.notify_charged
                {
                    notices.push(Notice {
                        key: "ui.carga_completa",
                        name: name.clone(),
                    });
                }
            }
            charge.insert(d.id.clone(), d.charging);
            if domain::is_low(
                d,
                p,
                self.settings.devices.get(&d.id),
                self.low.contains(&d.id),
            ) {
                if p.alerts && !self.low.contains(&d.id) {
                    notices.push(Notice {
                        key: "ui.bateria_baja",
                        name: name.clone(),
                    });
                    low_alert = Some((name.clone(), d.level.clone()));
                }
                next.insert(d.id.clone());
            }
        }
        self.notices.extend(notices);
        if self.notices.len() > 8 {
            self.notices.drain(..self.notices.len() - 8);
        }
        self.low = next;
        self.last_charge = charge;
        if let Some((name, level)) = low_alert {
            self.show_low_battery(name, level, false);
        }
    }
    /// Reuse the readings list after preferences change to avoid clearing
    /// low/last_charge state. Takes a deterministic `at` timestamp for recalculation.
    fn refresh_alerts_after_preferences(&mut self, at: u64) {
        let readings = self.readings();
        self.update_alerts(at, &readings);
    }
    fn show_low_battery(&mut self, name: String, level: domain::Level, preview: bool) {
        let id = self
            .low_battery_alert
            .as_ref()
            .map_or(1, |(_, alert)| alert.id + 1);
        self.low_battery_alert = Some((
            Instant::now(),
            LowBatteryAlert {
                id,
                name,
                level,
                preview,
            },
        ));
    }
    fn rows(&self, example: usize) -> Vec<Row> {
        self.rows_at(example, now())
    }

    fn rows_at(&self, example: usize, at: u64) -> Vec<Row> {
        #[cfg(feature = "custom-protocol")]
        let readings = self.readings();
        #[cfg(feature = "custom-protocol")]
        let example = {
            let _ = example;
            0
        };
        #[cfg(not(feature = "custom-protocol"))]
        let readings = if example > 0 {
            devices::samples(at, example)
        } else {
            self.readings()
        };
        let p = self.profile();
        let mut rows: Vec<_> = readings
            .into_iter()
            .filter(|d| {
                example > 0 || (domain::selectable(d, &self.settings, at) && domain::included(d, p))
            })
            .map(|d| {
                let opts = self.settings.devices.get(&d.id);
                let low = if example > 0 {
                    domain::is_low(&d, p, opts, false)
                } else {
                    self.low.contains(&d.id)
                };
                Row {
                    runtime: if p.style == 1 && example == 0 {
                        hud_runtime::cached(self, &d, at)
                    } else {
                        None
                    },
                    mic_highlight: example == 0 && self.mic_until.contains_key(&d.id),
                    mic_muted: if example == 0 {
                        self.mics.get(&d.id).copied()
                    } else {
                        None
                    },
                    id: d.id,
                    name: opts
                        .filter(|v| !v.alias.is_empty())
                        .map_or(d.name, |v| v.alias.clone()),
                    icon: opts
                        .filter(|v| !v.icon.is_empty())
                        .map_or(d.category, |v| v.icon.clone()),
                    level: d.level,
                    charging: d.charging,
                    low,
                    demo: example > 0,
                }
            })
            .collect();
        rows.sort_by_key(|r| (!r.low, r.level.score(), r.id.clone()));
        rows
    }

    fn stale_alerts(&mut self) {
        if !self.settings.history || !self.settings.notify_stale {
            return;
        }
        let clock = Instant::now();
        if self.stale_due.is_some_and(|due| due > clock) {
            return;
        }
        self.stale_due = Some(clock + Duration::from_secs(900));
        let Some(db) = self.history.as_ref() else {
            return;
        };
        let Ok(devices) = db.latest_devices() else {
            return;
        };
        let mut stale = BTreeSet::new();
        for (id, name, at) in devices {
            let prefs = self.settings.devices.get(&id);
            let days = prefs
                .and_then(|prefs| prefs.stale_days)
                .unwrap_or(self.settings.stale_days);
            if days == 0
                || prefs.is_some_and(|prefs| prefs.hidden)
                || now().saturating_sub(at) < 86400 * u64::from(days)
            {
                continue;
            }
            if !self.stale_seen.contains(&id) {
                let name = prefs
                    .filter(|prefs| !prefs.alias.is_empty())
                    .map_or(name.as_str(), |prefs| &prefs.alias);
                self.notices.push(Notice {
                    key: "native.stale",
                    name: name.to_owned(),
                });
            }
            stale.insert(id);
        }
        self.stale_seen = stale;
        if self.notices.len() > 8 {
            self.notices.drain(..self.notices.len() - 8);
        }
    }
    fn save_settings(&mut self, s: &Settings) -> Result<(), String> {
        let file_error = if self.db_preferences {
            None
        } else {
            storage::save(&self.dir, s).err()
        };
        if self.db_preferences || file_error.is_some() {
            let db = self.history.as_ref().ok_or_else(|| {
                file_error
                    .clone()
                    .unwrap_or_else(|| i18n::tr("native.settings_storage").into())
            })?;
            db.save_preferences(s).map_err(|e| {
                file_error.map_or_else(|| e.clone(), |file| format!("{file} SQLite: {e}"))
            })?;
            self.db_preferences = true;
        }
        self.automatic_seen_pending = false;
        Ok(())
    }

    fn persist(&mut self, mut s: Settings) -> Result<(), String> {
        for (id, entry) in &mut s.manual_devices {
            entry.automatic_seen |= self
                .settings
                .manual_devices
                .get(id)
                .is_some_and(|previous| previous.automatic_seen);
        }
        self.save_settings(&s)?;
        if let Some(db) = self.history.as_mut() {
            for (id, options) in &s.devices {
                let previous = self
                    .settings
                    .devices
                    .get(id)
                    .map_or(0, |old| old.battery.baseline_since());
                if previous != options.battery.baseline_since() {
                    db.split_next(id);
                }
            }
        }
        self.settings = s;
        self.revision += 1;
        Ok(())
    }
}

fn build_layers(m: &Model) -> BTreeMap<String, Layer> {
    build_layers_at(m, now())
}

fn build_layers_at(m: &Model, at: u64) -> BTreeMap<String, Layer> {
    let p = m.profile();
    let compact = !m.hud_capabilities.floating && m.compact_open;
    if !m.hud_capabilities.floating && !compact {
        return BTreeMap::new();
    }
    let editing = m.edit.is_some() && m.hud_capabilities.drag;
    if !compact
        && !editing
        && m.demo == 0
        && (!m.settings.enabled
            || (m.hud_capabilities.fullscreen_detection
                && m.settings.overlay_game
                && !m.fullscreen))
    {
        return BTreeMap::new();
    }
    let mut groups: BTreeMap<String, Vec<Row>> = BTreeMap::new();
    for row in m.rows_at(m.demo, at) {
        let key = if !compact && p.detached.contains(&row.id) {
            row.id.clone()
        } else {
            "group".into()
        };
        groups.entry(key).or_default().push(row);
    }
    if groups.is_empty() && editing {
        groups.insert("group".into(), m.rows_at(1, at));
    } else if groups.is_empty() && compact {
        groups.insert("group".into(), Vec::new());
    }
    let mut layers = BTreeMap::<String, Layer>::new();
    for (index, (key, mut rows)) in groups.into_iter().enumerate() {
        let place = p.positions.get(&key).cloned().unwrap_or_else(|| {
            let mut fallback = p.positions.get("group").cloned().unwrap_or_default();
            if key != "group" {
                fallback.y = Axis::Free(((index as f64) * 0.11 + 0.13) % 1.0);
            }
            fallback
        });
        #[cfg(windows)]
        let place = m
            .drag
            .as_ref()
            .filter(|d| d.key == key)
            .and_then(|d| d.pending.clone())
            .unwrap_or(place);
        let Some(screen) = geometry::screen_for(&m.screens, &place.monitor) else {
            continue;
        };
        let layout = geometry::layout(
            screen,
            p,
            rows.len(),
            rows.iter().any(|r| r.mic_muted.is_some()),
        );
        let bounds = geometry::positioned(screen, &place, layout);
        let extra = rows.len().saturating_sub(layout.max_cells);
        if extra > 0 {
            rows.truncate(layout.max_cells.saturating_sub(1));
        }
        let extra = if extra > 0 { extra + 1 } else { 0 };
        let widget = Widget {
            key,
            rows,
            extra,
            geometry: bounds,
            layout,
            opacity: if editing { 100 } else { p.opacity },
            smart: p.smart,
            glass: m.settings.appearance.hud_glass
                && m.hud_capabilities.transparency
                && !m.reduce_transparency,
        };
        let id = screen.id.clone();
        let layer = layers.entry(id).or_insert_with(|| Layer {
            scale: screen.scale,
            widgets: Vec::new(),
            size: p.size,
            style: p.style,
            editing,
        });
        layer.widgets.push(widget);
    }
    layers
}

#[cfg(windows)]
fn draw(app: &AppHandle) {
    let state = app.state::<Shared>();
    let layers = {
        let mut model = state.model.lock().unwrap();
        let layers = build_layers(&model);
        model.layers = layers.clone();
        layers
    };
    let result = state.hud.lock().unwrap().sync(app, &layers);
    if let Err(error) = result {
        state.model.lock().unwrap().message = Some(format!(
            "{}: {error}",
            i18n::text(
                "No se pudo dibujar el indicador",
                "Could not draw the indicator"
            )
        ));
    }
}
#[cfg(target_os = "linux")]
fn draw(app: &AppHandle) {
    let state = app.state::<Shared>();
    let (layers, capabilities, compact) = {
        let mut model = state.model.lock().unwrap();
        let layers = build_layers(&model);
        model.layers = layers.clone();
        (
            layers,
            model.hud_capabilities.clone(),
            !model.hud_capabilities.floating && model.compact_open,
        )
    };
    hud::sync(app, &layers, &capabilities, compact);
    #[cfg(not(feature = "custom-protocol"))]
    review::report_hud(app, hud::surface_count());
}

#[cfg(target_os = "linux")]
pub fn close_compact_indicator(app: &AppHandle) {
    app.state::<Shared>().model.lock().unwrap().compact_open = false;
    changed(app);
}

fn changed(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        update_brand(&handle);
        draw(&handle);
        hud_runtime::request(&handle, false);
        let _ = handle.emit_to("main", "volt-change", ());
    });
}
fn update_brand(app: &AppHandle) {
    let appearance = {
        let state = app.state::<Shared>();
        let mut model = state.model.lock().unwrap();
        let appearance = model.settings.appearance.clone();
        let choice = (appearance.palette, appearance.icon);
        if choice == model.native_brand {
            return;
        }
        model.native_brand = choice;
        appearance
    };
    if let Some(tray) = app.tray_by_id("volt") {
        let _ = tray.set_icon(Some(brand::icon(&appearance)));
    }
    if let Some(window) = app.get_webview_window("main") {
        let _ = window.set_icon(brand::icon(&appearance));
    }
}

fn app_title() -> &'static str {
    if tauri::is_dev() {
        i18n::tr("review.title")
    } else {
        APP_NAME
    }
}
pub fn show_panel(app: &AppHandle) {
    updates::maybe_check(app);
    if let Some(w) = app.get_webview_window("main") {
        native::round_panel_corners(&w);
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
        let _ = app.emit_to("main", "volt-change", ());
        return;
    }
    let state = app.state::<Shared>();
    if state.opening_panel.swap(true, Ordering::AcqRel) {
        return;
    }
    #[cfg(windows)]
    if !state
        .model
        .lock()
        .unwrap()
        .settings
        .tracks_automatic_devices()
    {
        state.refresh.store(true, Ordering::Relaxed);
        state.scan.store(true, Ordering::Relaxed);
    }
    let app = app.clone();
    std::thread::spawn(move || {
        let (review_data, icon) = {
            let state = app.state::<Shared>();
            let model = state.model.lock().unwrap();
            (
                (model.health_review || model.app_review).then(|| model.dir.join("webview")),
                brand::icon(&model.settings.appearance),
            )
        };
        let create_panel = || {
            app.config()
                .app
                .windows
                .iter()
                .find(|config| config.label == "main")
                .ok_or_else(|| i18n::tr("native.panel_config").to_owned())
                .and_then(|config| {
                    WebviewWindowBuilder::from_config(&app, config).map_err(|e| e.to_string())
                })
                .and_then(|builder| {
                    // All panels using the same WebView2 profile must use the same arguments
                    // until exit, even when the user changes the preference and reopens the panel.
                    #[cfg(windows)]
                    let builder = if app
                        .state::<Shared>()
                        .software_rendering
                        .load(Ordering::Relaxed)
                    {
                        builder.additional_browser_args("--disable-gpu")
                    } else {
                        builder
                    };
                    let builder = if let Some(path) = &review_data {
                        builder.data_directory(path.clone())
                    } else {
                        builder
                    };
                    builder
                        .title(app_title())
                        .icon(icon.clone())
                        .and_then(WebviewWindowBuilder::build)
                        .map_err(|e| e.to_string())
                })
        };
        let window = create_panel();
        // A runtime may reject custom options. Retry once with its defaults,
        // keeping the user's stored choice intact for the next launch.
        #[cfg(windows)]
        let window = if window.is_err()
            && app.get_webview_window("main").is_none()
            && app
                .state::<Shared>()
                .software_rendering
                .swap(false, Ordering::Relaxed)
        {
            create_panel()
        } else {
            window
        };
        let state = app.state::<Shared>();
        state.opening_panel.store(false, Ordering::Release);
        let handle = app.clone();
        let _ = app.run_on_main_thread(move || match window {
            Ok(_) => show_panel(&handle),
            Err(e) => native::startup_error(&format!(
                "{} {e}",
                i18n::text(
                    "Radar de Batería no pudo abrir el panel.",
                    "Radar de Batería could not open the panel."
                )
            )),
        });
    });
}
pub fn toggle(app: &AppHandle) {
    {
        let state = app.state::<Shared>();
        let mut m = state.model.lock().unwrap();
        let mut s = m.settings.clone();
        if m.demo > 0 {
            m.demo = 0;
        } else {
            s.enabled = !s.enabled;
            if let Err(e) = m.persist(s) {
                m.message = Some(e);
            }
        }
    }
    stop_edit(app);
}
pub fn stop_edit(app: &AppHandle) {
    {
        let state = app.state::<Shared>();
        let mut m = state.model.lock().unwrap();
        m.edit = None;
        #[cfg(windows)]
        {
            m.drag = None;
        }
    }
    native::escape(&app.state::<native::Host>(), false);
    changed(app);
}
#[cfg(windows)]
pub fn refresh_internal_power(app: &AppHandle) {
    app.state::<Shared>()
        .power_update
        .store(true, Ordering::Relaxed);
}

pub fn resume(app: &AppHandle) {
    {
        let state = app.state::<Shared>();
        let mut m = state.model.lock().unwrap();
        m.pads.clear();
        m.other.clear();
        m.low.clear();
        m.reset_power(now());
        #[cfg(windows)]
        state.power_update.store(true, Ordering::Relaxed);
        if let Some(h) = m.history.as_mut() {
            h.reset_sessions();
        }
        state.refresh.store(true, Ordering::Relaxed);
        state.scan.store(true, Ordering::Relaxed);
    }
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || stop_edit(&handle));
}
pub fn screen_change(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        let screens = native::screens(&handle);
        let capabilities = hud_capabilities();
        {
            let state = handle.state::<Shared>();
            let mut model = state.model.lock().unwrap();
            model.screens = screens;
            model.hud_capabilities = capabilities;
            model.reduce_transparency = native::reduces_transparency();
        }
        changed(&handle);
    });
}
fn edit(app: &AppHandle) {
    app.state::<Shared>().model.lock().unwrap().edit =
        Some(Instant::now() + Duration::from_secs(15));
    native::escape(&app.state::<native::Host>(), true);
    changed(app);
}

#[derive(Serialize)]
struct Snapshot {
    settings: Settings,
    system_language: &'static str,
    updates: updates::View,
    mics: microphone::States,
    revision: u64,
    devices: Vec<Device>,
    internal_devices: Vec<Device>,
    internal_devices_shown: bool,
    power_revision: u64,
    known_devices: Vec<KnownDevice>,
    discovery: Vec<device_catalog::Candidate>,
    #[cfg(not(feature = "custom-protocol"))]
    discovery_review: bool,
    #[cfg(not(feature = "custom-protocol"))]
    discovery_scene: review::DiscoveryScene,
    overlay_devices: Vec<String>,
    overlay_readable: Vec<String>,
    fullscreen: bool,
    rows: Vec<Row>,
    screens: Vec<Screen>,
    hud_capabilities: HudCapabilities,
    reduce_transparency: bool,
    compact_open: bool,
    demo: usize,
    searching: bool,
    search_completed: u64,
    editing: bool,
    message: Option<String>,
    notices: Vec<String>,
    low_battery_alert: Option<LowBatteryAlert>,
    health_review: bool,
    app_review: bool,
    diagnostic: Diagnostic,
}
#[derive(Serialize)]
struct Diagnostic {
    version: &'static str,
    platform: &'static str,
    data_path: String,
    overlay_windows: usize,
    sqlite: bool,
    #[cfg(target_os = "linux")]
    upower_error: Option<&'static str>,
}
#[tauri::command]
fn snapshot(state: State<Shared>, updates: State<updates::Updates>) -> Snapshot {
    let m = state.model.lock().unwrap();
    let time = now();
    let devices: Vec<_> = m.resolved_readings(time).into_values().collect();
    let overlay_devices = devices
        .iter()
        .filter(|d| domain::overlay_candidate(d, &m.settings))
        .map(|d| d.id.clone())
        .collect();
    let overlay_readable = devices
        .iter()
        .filter(|d| domain::selectable(d, &m.settings, time))
        .map(|device| device.id.clone())
        .collect();
    Snapshot {
        settings: m.settings.clone(),
        system_language: i18n::system_language(),
        updates: updates.view(),
        mics: m.mics.clone(),
        revision: m.revision,
        devices,
        internal_devices: m
            .internal_devices(time)
            .filter(|device| m.settings.shows_internal(&device.id))
            .collect(),
        power_revision: m.power_revision,
        internal_devices_shown: m.settings.show_internal_batteries.unwrap_or_else(|| {
            m.known_devices.values().any(|device| {
                device.category == "internal"
                    && m.settings.shows_internal(&device.id)
                    && !m
                        .settings
                        .devices
                        .get(&device.id)
                        .is_some_and(|options| options.hidden)
            })
        }),
        known_devices: m
            .peripheral_catalog()
            .into_values()
            .filter(|device| {
                if device.category == "internal" {
                    m.settings.shows_internal(&device.id)
                } else {
                    m.settings.tracks(&device.id)
                }
            })
            .collect(),
        discovery: m
            .discovery_extra
            .iter()
            .cloned()
            .chain(m.inventory.iter().filter_map(|item| item.candidate(time)))
            .filter(|item| {
                m.settings.bluetooth
                    || !matches!(
                        item.device.connection.as_str(),
                        "bluetooth" | "bluetooth_le"
                    )
            })
            .collect(),
        #[cfg(not(feature = "custom-protocol"))]
        discovery_review: m.discovery_review,
        #[cfg(not(feature = "custom-protocol"))]
        discovery_scene: m.discovery_scene,
        overlay_devices,
        overlay_readable,
        fullscreen: m.fullscreen,
        rows: m.rows(0),
        screens: m.screens.clone(),
        hud_capabilities: m.hud_capabilities.clone(),
        reduce_transparency: m.reduce_transparency,
        compact_open: m.compact_open,
        demo: m.demo,
        searching: m.is_searching(),
        search_completed: m.search_completed.min(m.search_input_completed),
        editing: m.edit.is_some(),
        message: m.message.clone(),
        notices: m
            .notices
            .iter()
            .map(|notice| format!("{} · {}", i18n::tr(notice.key), notice.name))
            .collect(),
        low_battery_alert: m
            .low_battery_alert
            .as_ref()
            .filter(|(started, _)| started.elapsed() < Duration::from_secs(8))
            .map(|(_, alert)| alert.clone()),
        health_review: m.health_review,
        app_review: m.app_review,
        diagnostic: Diagnostic {
            version: env!("CARGO_PKG_VERSION"),
            platform: std::env::consts::OS,
            data_path: m.dir.display().to_string(),
            overlay_windows: m.layers.values().map(|layer| layer.widgets.len()).sum(),
            sqlite: m.history.is_some(),
            #[cfg(target_os = "linux")]
            upower_error: m.upower_error.map(devices::ScanError::message),
        },
    }
}
#[tauri::command]
fn preferences(
    window: WebviewWindow,
    state: State<Shared>,
    settings: Settings,
    revision: u64,
) -> Result<u64, String> {
    let app = window.app_handle();
    let host = app.state::<native::Host>();
    let new_rev = {
        settings.validate()?;
        let mut m = state.model.lock().unwrap();
        if revision != m.revision {
            return Err(i18n::tr("native.settings_changed").into());
        }
        let old = m.settings.clone();
        if data::reduction(old.retention, settings.retention) {
            return Err(i18n::tr("data.preview_required").into());
        }
        let new_shortcut = settings.active_shortcut().to_owned();
        let old_shortcut = old.active_shortcut();
        if new_shortcut != old_shortcut {
            native::hotkey(&host, old_shortcut, &new_shortcut)?;
        }
        let startup_changed = !tauri::is_dev()
            && (settings.startup != old.startup
                || (settings.startup && settings.startup_minimized != old.startup_minimized));
        if startup_changed {
            if let Err(e) = native::startup(settings.startup, settings.startup_minimized) {
                let _ = native::hotkey(&host, &new_shortcut, old_shortcut);
                return Err(e);
            }
        }
        if let Err(e) = m.persist(settings) {
            if new_shortcut != old_shortcut {
                let _ = native::hotkey(&host, &new_shortcut, old_shortcut);
            }
            if startup_changed {
                let _ = native::startup(old.startup, old.startup_minimized);
            }
            return Err(e);
        }
        if m.settings.poll_secs != old.poll_secs {
            state.refresh.store(true, Ordering::Relaxed);
        }
        if m.settings.bluetooth != old.bluetooth
            || m.settings.poll_devices_secs != old.poll_devices_secs
        {
            state.scan.store(true, Ordering::Relaxed);
            if !m.settings.bluetooth {
                m.other.retain(|d| d.connection != "bluetooth");
            }
        }
        if m.settings.notify_stale != old.notify_stale
            || m.settings.stale_days != old.stale_days
            || m.settings.history != old.history
        {
            m.stale_due = None;
            m.stale_alerts();
        }
        if !m.settings.history {
            if let Some(h) = m.history.as_mut() {
                h.reset_sessions();
            }
        }
        m.message = None;
        if m.settings.tracked != old.tracked {
            let instant = now();
            let mut devices: Vec<_> = m
                .discovery_extra
                .iter()
                .map(|item| item.device.clone())
                .chain(
                    m.inventory
                        .iter()
                        .filter_map(|item| item.candidate(instant))
                        .map(|item| item.device),
                )
                .collect();
            devices.extend(m.readings());
            m.remember_devices(&devices);
        }
        if m.settings.calibrated_devices != old.calibrated_devices {
            let calibrated: Vec<_> = m
                .settings
                .calibrated_devices
                .iter()
                .filter(|(id, _)| m.settings.tracks(id))
                .map(|(id, p)| KnownDevice {
                    id: id.clone(),
                    name: p.name.clone(),
                    category: p.category.clone(),
                })
                .collect();
            for device in calibrated {
                m.remember_device(device);
            }
        }
        i18n::activate(m.settings.language);
        m.refresh_alerts_after_preferences(now());
        (m.revision, m.settings.language != old.language)
    };
    if new_rev.1 {
        refresh_native_language(app);
    }
    updates::maybe_check(app);
    changed(app);
    Ok(new_rev.0)
}
#[derive(Deserialize)]
struct Legacy {
    enabled: bool,
    smart: bool,
    opacity: u8,
    corner: u8,
    monitor: usize,
    selected: [bool; 4],
    horizontal: bool,
    size: u8,
}
#[tauri::command]
fn migrate(window: WebviewWindow, state: State<Shared>, legacy: Legacy) -> Result<(), String> {
    let mut m = state.model.lock().unwrap();
    if m.settings.migrated || m.db_preferences || m.dir.join("settings.json").exists() {
        return Ok(());
    }
    let mut s = m.settings.clone();
    s.migrated = true;
    s.enabled = legacy.enabled;
    let p = &mut s.profiles[0];
    p.smart = legacy.smart;
    p.opacity = legacy.opacity.clamp(10, 100);
    p.size = if legacy.size == 85 {
        80
    } else if [80, 100, 125, 150].contains(&legacy.size) {
        legacy.size
    } else {
        100
    };
    p.horizontal = legacy.horizontal;
    for (i, on) in legacy.selected.iter().enumerate() {
        if !on {
            p.excluded.insert(format!("xinput:{i}"));
        }
    }
    let side = |far| if far { Axis::Far(16) } else { Axis::Near(16) };
    p.positions.insert(
        "group".into(),
        Placement {
            monitor: m
                .screens
                .get(legacy.monitor)
                .map_or(String::new(), |s| s.id.clone()),
            x: side(legacy.corner % 2 == 1),
            y: side(legacy.corner >= 2),
        },
    );
    m.persist(s)?;
    drop(m);
    changed(window.app_handle());
    Ok(())
}
#[tauri::command]
fn action(
    window: WebviewWindow,
    state: State<Shared>,
    kind: String,
    value: Option<String>,
) -> Result<(), String> {
    let app = window.app_handle();
    match kind.as_str() {
        "refresh" | "discover" => {
            let mut model = state.model.lock().unwrap();
            if !model.queue_search(kind == "discover") {
                return Ok(());
            }
            drop(model);
            state.refresh.store(true, Ordering::Relaxed);
            state.scan.store(true, Ordering::Relaxed);
            screen_change(app);
        }
        #[cfg(not(feature = "custom-protocol"))]
        "review_mic" => {
            let mut model = state.model.lock().unwrap();
            if !model.app_review || model.discovery_review {
                return Err(i18n::tr("native.unknown_action").into());
            }
            let mut mics = model.mics.clone();
            let id = "review:headset";
            let muted = !mics.get(id).copied().unwrap_or(false);
            mics.insert(id.into(), muted);
            model.update_mics(mics, Instant::now());
            drop(model);
            // Keep the panel, the preview and the native indicator in step.
            changed(app);
        }
        #[cfg(not(feature = "custom-protocol"))]
        "review_discovery" => {
            let mut model = state.model.lock().unwrap();
            if !model.discovery_review {
                return Err(i18n::tr("native.unknown_action").into());
            }
            review::select_discovery_scene(&mut model, value.as_deref().unwrap_or_default())?;
            model.queue_search(true);
            state.scan.store(true, Ordering::Relaxed);
            state.refresh.store(true, Ordering::Relaxed);
        }
        "hud_preview" => hud_runtime::request(app, true),
        "edit" => edit(app),
        "stop_edit" => stop_edit(app),
        "toggle" => toggle(app),
        "download_update" => updates::installer::start(app, false),
        "install_update" => updates::installer::install(app)?,
        "auto_download" => updates::preference(app, true)?,
        "manual_download" => updates::preference(app, false)?,
        "ack_update" => updates::ack(app)?,
        "check_updates" => updates::request(app, true),
        "skip_update" => updates::dismiss(app, true)?,
        "remind_update" => updates::dismiss(app, false)?,
        "open_releases" => native::open_releases(&window)?,
        "enable_news" => updates::news(app, true)?,
        "disable_news" => updates::news(app, false)?,
        "about_link" => {
            let url = about_link(value.as_deref().unwrap_or_default())
                .ok_or_else(|| i18n::tr("native.unknown_action").to_string())?;
            native::open_link(Some(&window), url)?;
        }
        #[cfg(target_os = "linux")]
        "compact_indicator" => {
            let mut model = state.model.lock().unwrap();
            if model.hud_capabilities.compact {
                model.compact_open = !model.compact_open;
            }
            drop(model);
            changed(app);
        }
        "bluetooth_settings" => native::open_bluetooth(&window)?,
        "cancel_capture" => state.capture_cancel.store(true, Ordering::Relaxed),
        #[cfg(not(feature = "custom-protocol"))]
        "demo" => {
            let count = value.and_then(|v| v.parse::<usize>().ok()).unwrap_or(4);
            let mut m = state.model.lock().unwrap();
            m.demo = count.min(15);
            drop(m);
            changed(app);
        }
        "preview_low_battery" => {
            let mut model = state.model.lock().unwrap();
            let threshold = model.profile().threshold.min(10);
            model.show_low_battery(
                i18n::tr("ui.dispositivo_de_prueba").into(),
                domain::Level::Percent(threshold),
                true,
            );
            drop(model);
            changed(app);
        }
        "updates" => {
            show_panel(app);
        }
        "quit" => panel::request(app, panel::Departure::Quit),
        _ => return Err(i18n::tr("native.unknown_action").into()),
    }
    Ok(())
}

#[tauri::command]
async fn capture_hid(app: AppHandle, id: String) -> Result<Vec<headsets::CapturedReport>, String> {
    let (device, state) = {
        let state = app.state::<Shared>();
        let device = state
            .model
            .lock()
            .unwrap()
            .inventory
            .iter()
            .find(|d| d.id == id && d.can_calibrate())
            .cloned()
            .ok_or(i18n::text(
                "Vuelve a buscar el dispositivo antes de escanearlo.",
                "Search for the device again before scanning.",
            ))?;
        (device, state)
    };
    if state.capturing.swap(true, Ordering::AcqRel) {
        return Err(i18n::text(
            "Ya hay un escaneo en curso.",
            "A scan is already in progress.",
        )
        .into());
    }
    state.capture_cancel.store(false, Ordering::Relaxed);
    let handle = app.clone();
    let result = tauri::async_runtime::spawn_blocking(move || {
        let state = handle.state::<Shared>();
        headsets::capture(&device, &state.capture_cancel)
    })
    .await;
    state.capturing.store(false, Ordering::Release);
    result.map_err(|error| error.to_string())
}
#[cfg(windows)]
fn start_drag(app: &AppHandle, key: &str, x: i32, y: i32) {
    let state = app.state::<Shared>();
    let mut model = state.model.lock().unwrap();
    if model.edit.is_none_or(|until| until <= Instant::now()) || model.drag.is_some() {
        return;
    }
    let widget = model.layers.values().find_map(|layer| {
        layer
            .widgets
            .iter()
            .find(|widget| widget.key == key && widget.geometry.contains(x, y))
            .map(|widget| (widget.geometry, layer.scale))
    });
    if let Some((bounds, scale)) = widget {
        model.drag = Some(Drag {
            key: key.to_owned(),
            grab: (
                f64::from(x - bounds.x) / scale,
                f64::from(y - bounds.y) / scale,
            ),
            pending: None,
        });
    }
}
#[tauri::command]
async fn history_view(
    app: AppHandle,
    device: Option<String>,
    days: u16,
) -> Result<HistoryView, String> {
    let since = history::period_start(days, now())?;
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Shared>();
        let path = state.model.lock().unwrap().dir.join("history.sqlite3");
        let reader = History::open_reader(&path)?;
        let (active, epoch) = {
            let model = state.model.lock().unwrap();
            let db = model
                .history
                .as_ref()
                .ok_or(i18n::tr("native.history_unavailable"))?;
            reader.begin_read()?;
            (
                db.active_history_session(device.as_deref()),
                db.health_erase_epoch(),
            )
        };
        let view = reader.panel_view(device.as_deref(), since, active)?;
        drop(reader);
        let model = state.model.lock().unwrap();
        if model
            .history
            .as_ref()
            .is_none_or(|db| db.health_erase_epoch() != epoch)
        {
            return Err(i18n::text(
                "El historial cambió. Inténtalo de nuevo.",
                "History changed. Try again.",
            )
            .into());
        }
        Ok(view)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
async fn export_history_csv(
    window: WebviewWindow,
    device: Option<String>,
    days: u16,
) -> Result<bool, String> {
    let since = history::period_start(days, now())?;
    let app = window.app_handle().clone();
    let (send, receive) = std::sync::mpsc::sync_channel(1);
    app.run_on_main_thread(move || {
        let _ = send.send(native::choose_history_csv(&window));
    })
    .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = receive.recv().map_err(|error| error.to_string())?? else {
            return Ok(false);
        };
        if !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| extension.eq_ignore_ascii_case("csv"))
        {
            return Err(i18n::text(
                "Elige un archivo con extensión .csv.",
                "Choose a file with the .csv extension.",
            )
            .into());
        }
        let state = app.state::<Shared>();
        let source = {
            let model = state.model.lock().unwrap();
            if model.history.is_none() {
                return Err(i18n::tr("native.history_unavailable").into());
            }
            model.dir.join("history.sqlite3")
        };
        History::open_reader(&source)?.export_csv(device.as_deref(), since, &path)?;
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

#[derive(Serialize)]
struct CardHistory {
    values: Vec<u8>,
    runtime: Option<history::BatteryTime>,
}

#[derive(Serialize)]
struct CardHistories {
    last_readings: BTreeMap<String, u64>,
    charts: BTreeMap<String, CardHistory>,
}

#[tauri::command]
async fn card_history(app: AppHandle) -> Result<CardHistories, String> {
    tauri::async_runtime::spawn_blocking(move || read_card_histories(&app))
        .await
        .map_err(|error| error.to_string())?
}

fn read_card_histories(app: &AppHandle) -> Result<CardHistories, String> {
    let state = app.state::<Shared>();
    let since = now().saturating_sub(30 * 86400);
    let path = state.model.lock().unwrap().dir.join("history.sqlite3");
    let reader = History::open_reader(&path)?;
    let (tracked, devices, mut series) = {
        let m = state.model.lock().unwrap();
        let db = m
            .history
            .as_ref()
            .ok_or(i18n::tr("native.history_unavailable"))?;
        reader.begin_read()?;
        let devices: Vec<_> = m
            .readings()
            .into_iter()
            .filter(|device| m.settings.tracks(&device.id))
            .take(24)
            .collect();
        let series = db.active_card_series(&devices);
        let mut tracked = m.settings.tracked.clone();
        if let Some(ids) = &mut tracked {
            ids.extend(
                m.known_devices
                    .values()
                    .filter(|device| {
                        device.category == "internal" && m.settings.shows_internal(&device.id)
                    })
                    .map(|device| device.id.clone()),
            );
        }
        (tracked, devices, series)
    };
    let last_readings = reader
        .latest_devices()?
        .into_iter()
        .filter(|(id, _, _)| tracked.as_ref().is_none_or(|ids| ids.contains(id)))
        .map(|(id, _, last)| (id, last))
        .collect();
    reader.read_card_series(&mut series, since)?;
    drop(reader);
    let charts = devices
        .into_iter()
        .filter_map(|device| {
            let data = series.remove(&device.id)?;
            let values = data
                .points
                .iter()
                .rev()
                .take(24)
                .rev()
                .map(|p| {
                    if p.kind == "tier" {
                        domain::Level::Tier(p.level).score()
                    } else {
                        p.level
                    }
                })
                .collect();
            let runtime = data.battery_time(&device);
            Some((device.id, CardHistory { values, runtime }))
        })
        .collect();
    Ok(CardHistories {
        last_readings,
        charts,
    })
}
#[tauri::command]
fn history_action(
    app: AppHandle,
    state: State<Shared>,
    kind: String,
    device: Option<String>,
) -> Result<(), String> {
    let mut m = state.model.lock().unwrap();
    match kind.as_str() {
        "clear" => {
            m.history
                .as_mut()
                .ok_or(i18n::tr("native.history_unavailable"))?
                .clear(device.as_deref())?;
            drop(m);
            *state.health_cache.lock().unwrap() = None;
        }
        "split" => {
            if !m.settings.history || m.history.is_none() {
                return Err(i18n::tr("native.history_enable").into());
            }
            let device = device
                .filter(|id| m.settings.tracks(id) && m.known_devices.contains_key(id))
                .ok_or(i18n::text(
                    "Elige un dispositivo en seguimiento para registrar el cambio.",
                    "Select a tracked device to record the change.",
                ))?;
            let mut settings = m.settings.clone();
            let battery = &mut settings.devices.entry(device.clone()).or_default().battery;
            battery.cells_changed = None;
            battery.cells_changed_at = Some(now());
            m.persist(settings)?;
            m.history.as_mut().unwrap().split_next(&device);
            drop(m);
        }
        _ => return Err(i18n::tr("native.unknown_action").into()),
    }
    changed(&app);
    Ok(())
}

fn tray_menu(app: &AppHandle) -> tauri::Result<Menu<tauri::Wry>> {
    let menu = Menu::new(app)?;
    let open = i18n::tr("native.open_app");
    menu.append(&MenuItem::with_id(app, "panel", open, true, None::<&str>)?)?;
    #[cfg(windows)]
    for (id, title) in [
        ("toggle", i18n::tr("native.toggle_indicator")),
        ("edit", i18n::tr("native.move_indicator")),
    ] {
        menu.append(&MenuItem::with_id(app, id, title, true, None::<&str>)?)?;
    }
    #[cfg(target_os = "linux")]
    {
        let floating = app
            .state::<Shared>()
            .model
            .lock()
            .unwrap()
            .hud_capabilities
            .floating;
        let (id, key) = if floating {
            ("toggle", "native.toggle_indicator")
        } else {
            ("compact", "hud.compact")
        };
        menu.append(&MenuItem::with_id(
            app,
            id,
            i18n::tr(key),
            true,
            None::<&str>,
        )?)?;
    }
    menu.append(&MenuItem::with_id(
        app,
        "updates",
        i18n::tr("updates.releases"),
        true,
        None::<&str>,
    )?)?;
    menu.append(&MenuItem::with_id(
        app,
        "quit",
        i18n::tr("native.quit_app"),
        true,
        None::<&str>,
    )?)?;
    Ok(menu)
}
struct TrayMenu(Menu<tauri::Wry>);

fn refresh_native_language(app: &AppHandle) {
    let handle = app.clone();
    let _ = app.run_on_main_thread(move || {
        if let Some(menu) = handle.try_state::<TrayMenu>() {
            for (id, key) in [
                ("panel", "native.open_app"),
                ("toggle", "native.toggle_indicator"),
                ("edit", "native.move_indicator"),
                ("compact", "hud.compact"),
                ("quit", "native.quit_app"),
            ] {
                if let Some(item) = menu.0.get(id) {
                    if let Some(item) = item.as_menuitem() {
                        let _ = item.set_text(i18n::tr(key));
                    }
                }
            }
        }
        if let Some(menu) = handle.try_state::<TrayMenu>() {
            if let Some(item) = menu.0.get("updates") {
                if let Some(item) = item.as_menuitem() {
                    let available = handle.state::<updates::Updates>().view().available;
                    let text = available.map_or_else(
                        || i18n::tr("updates.releases").to_owned(),
                        |version| i18n::tr("updates.available").replace("{version}", &version),
                    );
                    let _ = item.set_text(text);
                }
            }
        }
        if let Some(window) = handle.get_webview_window("main") {
            let _ = window.set_title(app_title());
        }
        if let Some(tray) = handle.tray_by_id("volt") {
            let _ = tray.set_tooltip(Some(app_title()));
        }
    });
}
fn tray_action(app: &AppHandle, menu: tauri::menu::MenuEvent) {
    match menu.id().as_ref() {
        "panel" => show_panel(app),
        "toggle" => toggle(app),
        "edit" => edit(app),
        #[cfg(target_os = "linux")]
        "compact" => {
            let state = app.state::<Shared>();
            let mut model = state.model.lock().unwrap();
            model.compact_open = !model.compact_open;
            drop(model);
            changed(app);
        }
        "quit" => panel::request(app, panel::Departure::Quit),
        _ => {}
    }
}

fn tick(app: &AppHandle) {
    let state = app.state::<Shared>();
    let m = state.model.lock().unwrap();
    let clock = Instant::now();
    if m.edit.is_some_and(|t| t <= clock) {
        drop(m);
        stop_edit(app);
        return;
    }
    #[cfg(windows)]
    let mut m = m;
    #[cfg(windows)]
    if let Some(mut drag) = m.drag.clone() {
        if let Ok(pos) = app.cursor_position() {
            let p = m.profile();
            let rows = m.rows(m.demo);
            let mut group = rows.iter().filter(|r| {
                if drag.key == "group" {
                    !p.detached.contains(&r.id)
                } else {
                    r.id == drag.key
                }
            });
            let count = group.clone().count();
            let has_mic = group.any(|r| r.mic_muted.is_some());
            if let Some(screen) =
                geometry::screen_at(&m.screens, pos.x.round() as i32, pos.y.round() as i32)
            {
                let l = geometry::layout(screen, p, count, has_mic);
                drag.pending = Some(geometry::dragged(
                    screen,
                    l,
                    pos.x.round() as i32,
                    pos.y.round() as i32,
                    drag.grab,
                ));
            }
        }
        if native::mouse_down() {
            m.drag = Some(drag);
        } else {
            m.drag = None;
            if let Some(place) = drag.pending {
                let id = m.profile().id.clone();
                let mut s = m.settings.clone();
                if let Some(p) = s.profiles.iter_mut().find(|p| p.id == id) {
                    p.positions.insert(drag.key, place);
                }
                if let Err(e) = m.persist(s) {
                    m.message = Some(e);
                }
            }
            drop(m);
            changed(app);
            return;
        }
    }
    drop(m);
    #[cfg(windows)]
    draw(app);
}
#[cfg(windows)]
fn needs_hardware_scan(app: &AppHandle, state: &Shared, model: &Model) -> bool {
    // Tracked hardware keeps its existing cadence in the tray. A panel or a pending
    // discovery still needs to see devices that have yet to be added.
    model.settings.tracks_automatic_devices()
        || model.is_searching()
        || state.opening_panel.load(Ordering::Acquire)
        || app.get_webview_window("main").is_some()
}

fn workers(app: &AppHandle) {
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<Shared>();
        let mut due = Instant::now();
        #[cfg(windows)]
        let mut power_due = due;
        let mut mic_due = due;
        let mut microphones = microphone::Sampler::default();
        #[cfg(target_os = "linux")]
        let mut power_watch = devices::PowerWatch::connect();
        #[cfg(target_os = "linux")]
        let mut sleeping = false;
        loop {
            #[cfg(windows)]
            if state.power_update.swap(false, Ordering::Relaxed) || Instant::now() >= power_due {
                let power = battery::windows::scan();
                let mut model = state.model.lock().unwrap();
                if model.update_power(power, now()) {
                    state.other_updated.store(true, Ordering::Relaxed);
                }
                power_due = Instant::now() + Duration::from_secs(model.settings.poll_devices_secs);
            }
            #[cfg(target_os = "linux")]
            if let Some(watch) = &power_watch {
                use devices::PowerEvent;
                let event = watch.pending();
                if let Some(PowerEvent::Sleep(suspend)) = event {
                    sleeping = suspend;
                    state.model.lock().unwrap().reset_power(now());
                    state.other_updated.store(true, Ordering::Relaxed);
                }
                if !sleeping && Instant::now() < due {
                    let result = match event {
                        Some(PowerEvent::Update) => Some(watch.update(now())),
                        Some(PowerEvent::Topology | PowerEvent::Sleep(false)) => {
                            Some(devices::power(now()))
                        }
                        _ => None,
                    };
                    if let Some(result) = result {
                        let mut model = state.model.lock().unwrap();
                        let changed = match result {
                            Ok(power) => {
                                if matches!(
                                    event,
                                    Some(PowerEvent::Topology | PowerEvent::Sleep(false))
                                ) {
                                    watch.paths(&power);
                                }
                                let recovered = matches!(
                                    model.upower_error,
                                    Some(devices::ScanError::Bus | devices::ScanError::Enumerate)
                                );
                                if recovered && !power.incomplete {
                                    model.upower_error = None;
                                }
                                model.update_power(power, now()) || recovered
                            }
                            Err(error) => {
                                let new_error = model.upower_error != Some(error);
                                model.upower_error = Some(error);
                                model.update_power(
                                    battery::InternalScan {
                                        incomplete: true,
                                        ..battery::InternalScan::default()
                                    },
                                    now(),
                                ) || new_error
                            }
                        };
                        if changed {
                            state.other_updated.store(true, Ordering::Relaxed);
                        }
                    }
                }
                if sleeping {
                    std::thread::sleep(Duration::from_millis(500));
                    continue;
                }
            }
            if Instant::now() >= mic_due {
                let mics = microphones.sample(|links| {
                    let panel = handle.get_webview_window("main").is_some_and(|w| {
                        w.is_visible().unwrap_or(false) && !w.is_minimized().unwrap_or(true)
                    });
                    let model = state.model.lock().unwrap();
                    (panel
                        && links.keys().any(|id| {
                            model.settings.tracks(id)
                                && !model.settings.devices.get(id).is_some_and(|d| d.hidden)
                        }))
                        || model
                            .layers
                            .values()
                            .flat_map(|l| &l.widgets)
                            .flat_map(|w| &w.rows)
                            .any(|row| !row.demo && links.contains_key(&row.id))
                });
                let mut model = state.model.lock().unwrap();
                if model.update_mics(mics, Instant::now()) {
                    drop(model);
                    changed(&handle);
                }
                mic_due = Instant::now() + Duration::from_secs(if cfg!(windows) { 2 } else { 4 });
            }
            let requested = state.scan.swap(false, Ordering::Relaxed);
            if requested || due <= Instant::now() {
                let (bluetooth, request, inventory, calibrated, migrate) = {
                    let mut model = state.model.lock().unwrap();
                    #[cfg(windows)]
                    if !needs_hardware_scan(&handle, &state, &model) {
                        due =
                            Instant::now() + Duration::from_secs(model.settings.poll_devices_secs);
                        drop(model);
                        std::thread::sleep(Duration::from_millis(500));
                        continue;
                    }
                    let inventory = std::mem::take(&mut model.discovery_requested);
                    model.discovery_in_flight = inventory;
                    (
                        model.settings.bluetooth,
                        model.search_requested,
                        inventory,
                        model.settings.calibrated_devices.clone(),
                        model.settings.tracked.is_none(),
                    )
                };
                let at = now();
                #[cfg(windows)]
                let (mut other, discovered) = devices::other(at, bluetooth, inventory);
                #[cfg(target_os = "linux")]
                let scan = devices::other(at, bluetooth, inventory);
                let legacy_ids = migrate
                    .then(|| {
                        devices::paired_bluetooth_ids()
                            .chain((0..4).map(|slot| format!("xinput:{slot}")))
                            .collect::<Vec<_>>()
                    })
                    .unwrap_or_default();
                let items = (inventory || !calibrated.is_empty())
                    .then(|| headsets::discover(bluetooth, inventory));
                #[cfg(target_os = "linux")]
                let (mut items, mut discovered) = (items, Vec::new());
                #[cfg(windows)]
                if !state.capturing.load(Ordering::Acquire) {
                    if let Some(items) = &items {
                        other.extend(headsets::calibrated(items, &calibrated, at));
                    }
                }
                let mut m = state.model.lock().unwrap();
                #[cfg(target_os = "linux")]
                let mut other = match scan {
                    Ok(scan) => {
                        m.upower_error = scan.error;
                        if power_watch.is_none() {
                            power_watch = devices::PowerWatch::connect();
                        }
                        if let Some(watch) = &power_watch {
                            watch.paths(&scan.internal);
                        }
                        m.update_power(scan.internal, at);
                        discovered = scan.discovery;
                        if let Some(items) = &mut items {
                            headsets::link_upower(items, &scan.hid_links);
                        }
                        scan.devices
                    }
                    Err(error) => {
                        m.upower_error = Some(error);
                        m.update_power(
                            battery::InternalScan {
                                incomplete: true,
                                ..battery::InternalScan::default()
                            },
                            at,
                        );
                        m.other.clone()
                    }
                };
                for device in &mut other {
                    if device.source == "calibrated_hid" && !device.level.valid() {
                        if let Some(previous) = m.other.iter().find(|d| {
                            d.id == device.id && d.level.valid() && at.saturating_sub(d.at) <= 65
                        }) {
                            device.level = previous.level.clone();
                            device.at = previous.at;
                        }
                    }
                }
                m.other = other
                    .into_iter()
                    .filter(|d| m.settings.bluetooth || d.connection != "bluetooth")
                    .collect();
                if inventory {
                    m.discovery_extra = discovered;
                    m.inventory = items.unwrap_or_default();
                }
                if m.settings.tracked.is_none() {
                    let mut tracked: BTreeSet<_> = m.readings().into_iter().map(|d| d.id).collect();
                    tracked.extend(legacy_ids);
                    tracked.extend(m.settings.devices.keys().cloned());
                    if let Some(db) = &m.history {
                        if let Ok(previous) = db.latest_devices() {
                            tracked.extend(previous.into_iter().filter_map(|(id, _, _)| {
                                (!m.known_devices
                                    .get(&id)
                                    .is_some_and(|known| known.category == "internal"))
                                .then_some(id)
                            }));
                        }
                    }
                    let mut migrated = m.settings.clone();
                    migrated.tracked = Some(tracked.into_iter().take(256).collect());
                    if let Err(error) = m.persist(migrated) {
                        m.message = Some(error);
                    }
                }
                m.search_completed = request;
                m.discovery_in_flight = false;
                state.other_updated.store(true, Ordering::Relaxed);
                due = Instant::now() + Duration::from_secs(m.settings.poll_devices_secs);
            }
            std::thread::sleep(Duration::from_millis(500));
        }
    });
    let handle = app.clone();
    std::thread::spawn(move || {
        let state = handle.state::<Shared>();
        let mut due = Instant::now();
        let mut next_tick = Instant::now();
        loop {
            let mut m = state.model.lock().unwrap();
            let instant = Instant::now();
            let requested = state.refresh.swap(false, Ordering::Relaxed);
            let scan = requested || instant >= due;
            let fullscreen = m.settings.overlay_game && native::fullscreen();
            let mut publish = fullscreen != m.fullscreen;
            m.fullscreen = fullscreen;
            if scan {
                #[cfg(windows)]
                if needs_hardware_scan(&handle, &state, &m) {
                    m.pads = devices::xinput(now());
                }
                #[cfg(target_os = "linux")]
                {
                    m.pads = devices::xinput(now());
                }
                m.search_input_completed = m.search_requested;
                due = instant
                    + Duration::from_secs(if m.pads.is_empty() {
                        m.settings.poll_secs.max(10)
                    } else {
                        m.settings.poll_secs
                    });
            }
            let other_updated = state.other_updated.swap(false, Ordering::Relaxed);
            if scan || other_updated {
                m.apply_readings(now());
                publish = true;
            }
            #[cfg(windows)]
            let dragging = m.drag.is_some();
            #[cfg(target_os = "linux")]
            let dragging = false;
            let editing = m.edit.is_some();
            let tick_due = instant >= next_tick && editing;
            let mic_expired = m.expire_mics(instant);
            let interval = if dragging {
                45
            } else if editing {
                150
            } else {
                350
            };
            drop(m);
            if publish {
                updates::maybe_check(&handle);
            }
            if publish || tick_due || mic_expired {
                let app = handle.clone();
                let _ = handle.run_on_main_thread(move || {
                    if tick_due {
                        tick(&app);
                    }
                    if publish {
                        changed(&app);
                    } else if mic_expired {
                        draw(&app);
                    }
                });
                next_tick = instant + Duration::from_millis(interval);
            }
            std::thread::sleep(Duration::from_millis(interval));
        }
    });
}

fn about_link(key: &str) -> Option<&'static str> {
    Some(match key {
        "web_es" => "https://batteryradar.pages.dev/es/",
        "web_en" => "https://batteryradar.pages.dev/en/",
        "notes_es" => "https://batteryradar.pages.dev/es/#versiones",
        "notes_en" => "https://batteryradar.pages.dev/en/#versiones",
        "bug" => "https://github.com/Krauser-alv/radar-bateria/issues/new?title=%5BBug%5D%20",
        "idea" => "https://github.com/Krauser-alv/radar-bateria/issues/new?title=%5BIdea%5D%20",
        "project" => "https://github.com/Krauser-alv/radar-bateria",
        "credits" => "https://github.com/Krauser-alv/radar-bateria/blob/main/LICENSE-BATTERY-HUB",
        "licenses" => {
            "https://github.com/Krauser-alv/radar-bateria/blob/main/docs/LICENCIAS-TERCEROS.md"
        }
        _ => return None,
    })
}
#[test]
fn about_opens_only_known_destinations() {
    for key in [
        "web_es", "web_en", "notes_es", "notes_en", "bug", "idea", "project", "credits", "licenses",
    ] {
        let url = about_link(key).unwrap();
        assert!(
            url.starts_with("https://batteryradar.pages.dev/")
                || url.starts_with("https://github.com/Krauser-alv/radar-bateria")
        );
    }
    for key in ["", "https://example.org", "bug?body=private", "file:///tmp"] {
        assert_eq!(about_link(key), None)
    }
}

fn main() {
    let redesign_review = tauri::is_dev() && std::env::args().any(|arg| arg == "--redesign-review");
    let Some(instance) = native::instance(redesign_review) else {
        return;
    };
    let activation = instance.signal;
    let result = tauri::Builder::default()
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(panel::Lifecycle::default())
        .manage(updates::Updates::default())
        .manage(data::Actions::default())
        .invoke_handler(tauri::generate_handler![
            snapshot,
            card_history,
            panel::panel_lifecycle,
            capture_hid,
            preferences,
            migrate,
            action,
            history_view,
            health_view::battery_health,
            history_action,
            export_history_csv,
            data::retention_preview,
            data::apply_retention,
            data::cancel_retention,
            data::storage_info,
            data::open_data_folder,
            backup::history_backup
        ])
        .setup(move |app| {
            let portable = std::env::args().any(|argument| argument == "--portable");
            let health_review =
                tauri::is_dev() && std::env::args().any(|arg| arg == "--health-review");
            let app_review = tauri::is_dev() && std::env::args().any(|arg| arg == "--app-review");
            let large_review = app_review && std::env::args().any(|arg| arg == "--review-large");
            #[cfg(not(feature = "custom-protocol"))]
            let discovery_review =
                app_review && std::env::args().any(|arg| arg == "--discovery-review");
            #[cfg(feature = "custom-protocol")]
            let discovery_review = false;
            let dir = if app_review {
                std::env::current_exe()?.with_file_name(if redesign_review && large_review {
                    "Volt-1.3-review-large"
                } else if redesign_review {
                    "Volt-1.3-review"
                } else if discovery_review {
                    "Volt-1.2-discovery-review"
                } else if large_review {
                    "Volt-1.2-review-large"
                } else {
                    "Volt-1.2-review"
                })
            } else if health_review {
                std::env::current_exe()?.with_file_name(if redesign_review {
                    "Volt-1.3-hardware-review"
                } else {
                    "Volt-health-review"
                })
            } else if portable {
                let executable = std::env::current_exe()?;
                executable.with_file_name("Volt-data")
            } else if tauri::is_dev() {
                app.path().app_local_data_dir()?.join("pruebas")
            } else {
                app.path().app_local_data_dir()?
            };
            std::fs::create_dir_all(&dir)?;
            i18n::activate(i18n::Preference::System);
            let (mut settings, mut message) = storage::load(&dir);
            i18n::activate(settings.language);
            #[cfg(not(feature = "custom-protocol"))]
            if app_review
                && !dir.join("settings.json").exists()
                && !dir.join("history.sqlite3").exists()
            {
                review::configure(&mut settings, discovery_review);
                if let Err(error) = storage::save(&dir, &settings) {
                    message = Some(error);
                }
            }
            if health_review
                && !dir.join("settings.json").exists()
                && !dir.join("history.sqlite3").exists()
            {
                // Populate the isolated review with devices that respond to the normal scan.
                settings.tracked = None;
            }
            let history = History::open(&dir.join("history.sqlite3"))
                .map_err(|e| {
                    message = Some(format!("{}: {e}", i18n::tr("ui.historial")));
                })
                .ok();
            #[cfg(not(feature = "custom-protocol"))]
            let mut history = history;
            #[cfg(not(feature = "custom-protocol"))]
            if app_review {
                if let Some(db) = history.as_mut() {
                    if let Err(error) = db.seed_review(now(), large_review) {
                        message = Some(error);
                    }
                }
            }
            let mut db_preferences = false;
            if let Some(db) = history.as_ref() {
                match db.load_preferences() {
                    Ok(Some(saved)) => {
                        settings = saved;
                        db_preferences = true;
                    }
                    Ok(None) => {}
                    Err(error) => {
                        message = Some(format!(
                            "{}: {error}",
                            i18n::text("Preferencias SQLite", "SQLite preferences")
                        ))
                    }
                }
            }
            i18n::activate(settings.language);
            app.state::<updates::Updates>().load(&dir);
            let host = native::Host::new(app.handle().clone())?;
            if let Err(e) = native::hotkey(&host, "", settings.active_shortcut()) {
                message = Some(e);
            }
            app.manage(host);
            let mut known_devices: BTreeMap<_, _> = history
                .as_ref()
                .and_then(|db| db.known_devices().ok())
                .unwrap_or_default()
                .into_iter()
                .map(|device| (device.id.clone(), device))
                .collect();
            let mut automatic_seen_pending = false;
            if let Some(db) = &history {
                for (id, name, _) in db.latest_devices().unwrap_or_default() {
                    if let Some(manual) = settings.manual_devices.get_mut(&id) {
                        automatic_seen_pending |= !manual.automatic_seen;
                        manual.automatic_seen = true;
                    }
                    if !settings.tracks(&id) || known_devices.contains_key(&id) {
                        continue;
                    }
                    let category = devices::category(&name).to_owned();
                    let entry = KnownDevice {
                        id: id.clone(),
                        name,
                        category,
                    };
                    if let Err(error) = db.remember_device(&entry) {
                        message = Some(format!(
                            "{}: {error}",
                            i18n::text(
                                "No se pudo recuperar un dispositivo",
                                "Could not recover a device"
                            )
                        ));
                    }
                    known_devices.insert(id, entry);
                }
            }
            let native_brand = (settings.appearance.palette, settings.appearance.icon);
            let initial_icon = brand::icon(&settings.appearance);
            let model = Model {
                dir,
                health_review,
                app_review,
                settings,
                revision: 0,
                screens: native::screens(app.handle()),
                hud_capabilities: hud_capabilities(),
                reduce_transparency: native::reduces_transparency(),
                native_brand,
                hud_runtime: BTreeMap::new(),
                compact_open: app_review && std::env::args().any(|arg| arg == "--review-compact"),
                pads: Vec::new(),
                other: Vec::new(),
                #[cfg(target_os = "linux")]
                upower_error: None,
                internal_batteries: battery::InternalScan::default(),
                power_since: 0,
                power_revision: 0,
                known_devices,
                low: BTreeSet::new(),
                edit: None,
                #[cfg(windows)]
                drag: None,
                demo: 0,
                search_requested: 0,
                search_completed: 0,
                discovery_requested: false,
                discovery_in_flight: false,
                search_input_completed: 0,
                discovery_extra: Vec::new(),
                #[cfg(not(feature = "custom-protocol"))]
                discovery_review,
                #[cfg(not(feature = "custom-protocol"))]
                discovery_scene: review::DiscoveryScene::Mixed,
                automatic_seen_pending,
                inventory: Vec::new(),
                mics: Default::default(),
                mic_until: Default::default(),
                layers: BTreeMap::new(),
                history,
                db_preferences,
                message,
                notices: Vec::new(),
                low_battery_alert: None,
                fullscreen: false,
                last_charge: BTreeMap::new(),
                stale_seen: BTreeSet::new(),
                stale_due: None,
            };
            app.manage(Shared {
                #[cfg(windows)]
                software_rendering: AtomicBool::new(model.settings.software_rendering),
                model: Mutex::new(model),
                health_cache: Mutex::new(None),
                hud_runtime_queue: Mutex::new(hud_runtime::Queue::default()),
                refresh: AtomicBool::new(true),
                other_updated: AtomicBool::new(false),
                #[cfg(windows)]
                power_update: AtomicBool::new(false),
                scan: AtomicBool::new(false),
                opening_panel: AtomicBool::new(false),
                #[cfg(windows)]
                hud: Mutex::new(hud::Hud::default()),
                capturing: AtomicBool::new(false),
                capture_cancel: AtomicBool::new(false),
            });
            let menu = tray_menu(app.handle())?;
            app.manage(TrayMenu(menu.clone()));
            let builder = TrayIconBuilder::with_id("volt")
                .menu(&menu)
                .tooltip(app_title())
                .show_menu_on_left_click(false)
                .on_menu_event(tray_action)
                .on_tray_icon_event(|tray, event| {
                    if matches!(
                        event,
                        TrayIconEvent::Click {
                            button: MouseButton::Left,
                            button_state: MouseButtonState::Up,
                            ..
                        }
                    ) {
                        show_panel(tray.app_handle());
                    }
                });
            builder.icon(initial_icon).build(app)?;
            native::watch_activation(activation, app.handle().clone());
            refresh_native_language(app.handle());
            updates::maybe_check(app.handle());
            #[cfg(target_os = "linux")]
            hud::watch_display(app.handle());
            if !std::env::args().any(|a| a == "--tray") {
                show_panel(app.handle());
            }
            #[cfg(not(feature = "custom-protocol"))]
            if app_review {
                review::start(app.handle(), redesign_review);
                return Ok(());
            }
            workers(app.handle());
            Ok(())
        })
        .on_window_event(panel::window_event)
        .build(tauri::generate_context!());
    match result {
        Ok(app) => app.run(|handle, event| match event {
            tauri::RunEvent::ExitRequested {
                code: None, api, ..
            } => api.prevent_exit(),
            tauri::RunEvent::Exit => {
                #[cfg(windows)]
                handle.state::<Shared>().hud.lock().unwrap().clear();
                #[cfg(target_os = "linux")]
                hud::clear();
                handle.state::<native::Host>().close();
            }
            _ => {}
        }),
        Err(e) => native::startup_error(&format!(
            "{} {e}",
            i18n::text(
                "Radar de Batería no pudo iniciar.",
                "Radar de Batería could not start."
            )
        )),
    }
}

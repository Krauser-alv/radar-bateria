use super::*;
use domain::Level;
use std::path::Path;

const START: u64 = 10_000;
const HEADSET: &str = "test:headset";
const MOUSE: &str = "test:mouse";

pub(super) fn model() -> Model {
    let bounds = Rect {
        x: 0,
        y: 0,
        w: 1920,
        h: 1080,
    };
    let settings = Settings {
        tracked: Some([HEADSET.to_owned(), MOUSE.to_owned()].into()),
        notify_charged: true,
        notify_charging: true,
        ..Settings::default()
    };
    Model {
        dir: PathBuf::new(),
        health_review: false,
        app_review: false,
        settings,
        revision: 0,
        screens: vec![Screen {
            id: "test-screen".into(),
            name: "Pantalla de prueba".into(),
            work: bounds,
            bounds,
            scale: 1.0,
            primary: true,
        }],
        hud_capabilities: HudCapabilities {
            floating: true,
            fullscreen_detection: true,
            drag: true,
            ..HudCapabilities::default()
        },
        reduce_transparency: false,
        native_brand: (domain::Palette::Titanium, domain::AppIcon::Bolt),
        hud_runtime: BTreeMap::new(),
        compact_open: false,
        pads: Vec::new(),
        other: Vec::new(),
        #[cfg(target_os = "linux")]
        upower_error: None,
        internal_batteries: crate::battery::InternalScan::default(),
        power_since: 0,
        power_revision: 0,
        known_devices: BTreeMap::new(),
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
        discovery_review: false,
        #[cfg(not(feature = "custom-protocol"))]
        discovery_scene: crate::review::DiscoveryScene::Mixed,
        automatic_seen_pending: false,
        inventory: Vec::new(),
        mics: Default::default(),
        mic_until: Default::default(),
        layers: BTreeMap::new(),
        history: Some(History::open(Path::new(":memory:")).unwrap()),
        db_preferences: false,
        message: None,
        notices: Vec::new(),
        low_battery_alert: None,
        fullscreen: false,
        last_charge: BTreeMap::new(),
        stale_seen: BTreeSet::new(),
        stale_due: None,
    }
}

pub(super) fn reading(id: &str, level: Level, at: u64) -> Device {
    Device {
        id: id.into(),
        name: id.into(),
        category: if id == HEADSET { "headset" } else { "mouse" }.into(),
        source: "ble".into(),
        connection: "test".into(),
        level,
        charging: false,
        at,
    }
}

fn apply(model: &mut Model, readings: Vec<Device>, at: u64) -> BTreeSet<String> {
    model.other = readings;
    model.apply_readings(at);
    assert!(model.message.is_none(), "{:?}", model.message);
    #[cfg(windows)]
    let rows = build_layers_at(model, at)
        .into_values()
        .flat_map(|layer| layer.widgets)
        .flat_map(|widget| widget.rows);
    #[cfg(target_os = "linux")]
    let rows = model.rows_at(0, at).into_iter();
    rows.map(|row| row.id).collect()
}

fn ids(devices: &[&str]) -> BTreeSet<String> {
    devices.iter().map(|id| id.to_string()).collect()
}

#[cfg(target_os = "linux")]
#[test]
fn upower_suspend_disconnect_and_reconnect_keep_the_measurement_time() {
    use gio::glib::Variant;
    use std::collections::HashMap;

    let mut m = model();
    let path = "/org/freedesktop/UPower/devices/headset_test";
    let id = format!("upower:{path}");
    m.settings.tracked = Some([id.clone(), MOUSE.to_owned()].into());
    let mut properties: HashMap<String, Variant> = HashMap::from([
        ("Type".into(), 17u32.into()),
        ("IsPresent".into(), true.into()),
        ("UpdateTime".into(), START.into()),
        ("Percentage".into(), 82.0f64.into()),
    ]);
    let reading_for_mouse = |at| vec![reading(MOUSE, Level::Percent(90), at)];
    let update = |m: &mut Model, properties: &HashMap<String, Variant>, at| {
        let mut devices = reading_for_mouse(at);
        devices.extend(devices::reading(path, properties, at, true));
        apply(m, devices, at)
    };
    assert_eq!(update(&mut m, &properties, START), ids(&[&id, MOUSE]));
    assert_eq!(update(&mut m, &properties, START + 30), ids(&[&id, MOUSE]));
    let wake = START + m.settings.poll_devices_secs + 46;
    assert_eq!(update(&mut m, &properties, wake), ids(&[MOUSE]));
    assert_eq!(
        apply(&mut m, reading_for_mouse(wake + 1), wake + 1),
        ids(&[MOUSE])
    );
    assert_eq!(
        m.history
            .as_ref()
            .unwrap()
            .view(Some(&id), 0)
            .unwrap()
            .points[0]
            .until,
        START
    );
    assert!(m.notices.is_empty());

    properties.insert("UpdateTime".into(), (wake + 2).into());
    properties.insert("Percentage".into(), 79.0f64.into());
    assert_eq!(update(&mut m, &properties, wake + 3), ids(&[&id, MOUSE]));
    let history = m.history.as_ref().unwrap().view(Some(&id), 0).unwrap();
    assert_eq!(history.sessions, 2);
    assert_eq!(
        history
            .points
            .iter()
            .map(|p| (p.at, p.level))
            .collect::<Vec<_>>(),
        [(START, 82), (wake + 2, 79)]
    );
    assert!(m.notices.is_empty());
}

#[test]
fn only_mic_transitions_highlight_and_repeated_changes_restart_the_timer() {
    let mut m = model();
    let start = Instant::now();
    let states = |muted| BTreeMap::from([(HEADSET.to_owned(), muted), ("other".to_owned(), false)]);
    m.update_mics(states(false), start);
    assert!(m.mic_until.is_empty());
    m.update_mics(states(true), start);
    assert_eq!(m.mic_until.len(), 1);
    assert!(m.mic_until.contains_key(HEADSET));
    assert!(!m.expire_mics(start + Duration::from_millis(1999)));
    m.update_mics(states(false), start + Duration::from_secs(2));
    assert!(!m.expire_mics(start + Duration::from_secs(3)));
    assert!(!m.update_mics(states(false), start + Duration::from_secs(3)));
    assert!(m.expire_mics(start + Duration::from_secs(4)));
    assert!(m.mic_until.is_empty());
    m.update_mics(states(true), start + Duration::from_secs(5));
    m.update_mics(Default::default(), start + Duration::from_secs(6));
    assert!(m.mic_until.is_empty());
}

#[test]
fn microphone_reaches_the_hud_without_a_panel_or_a_new_battery_reading() {
    let mut m = model();
    apply(
        &mut m,
        vec![reading(HEADSET, Level::Percent(78), START)],
        START,
    );
    for style in 0..=2 {
        m.settings.profiles[0].style = style;
        for state in [None, Some(true), Some(false), None] {
            m.mics = state
                .map(|value| BTreeMap::from([(HEADSET.to_owned(), value)]))
                .unwrap_or_default();
            let layers = build_layers_at(&m, START);
            let row = &layers.values().next().unwrap().widgets[0].rows[0];
            assert_eq!(row.mic_muted, state);
            assert_eq!(row.level, Level::Percent(78));
        }
    }
}

#[test]
fn panel_mic_state_shares_the_model_without_the_indicator() {
    let mut m = model();
    m.settings.enabled = false;
    apply(
        &mut m,
        vec![
            reading(HEADSET, Level::Percent(78), START),
            reading(MOUSE, Level::Percent(90), START),
        ],
        START,
    );
    let start = Instant::now();
    m.update_mics(BTreeMap::from([(HEADSET.to_owned(), false)]), start);
    m.update_mics(
        BTreeMap::from([(HEADSET.to_owned(), true)]),
        start + Duration::from_millis(10),
    );
    let rows = m.rows_at(0, START);
    let headset = rows.iter().find(|r| r.id == HEADSET).unwrap();
    assert_eq!(headset.mic_muted, Some(true));
    assert!(headset.mic_highlight);
    assert_eq!(
        rows.iter().find(|r| r.id == MOUSE).map(|r| r.mic_muted),
        Some(None)
    );
    let rows = m.rows_at(0, START + 30);
    assert_eq!(
        rows.iter().find(|r| r.id == HEADSET).unwrap().mic_muted,
        Some(true)
    );
    assert!(m.expire_mics(start + Duration::from_secs(3)));
    let rows = m.rows_at(0, START + 30);
    assert!(!rows.iter().find(|r| r.id == HEADSET).unwrap().mic_highlight);
}

#[test]
fn reconnect_restores_hud_and_preserves_the_previous_reading() {
    let mut m = model();
    assert!(apply(&mut m, vec![], START).is_empty());
    assert!(m.known_devices.is_empty());

    assert_eq!(
        apply(
            &mut m,
            vec![reading(HEADSET, Level::Percent(82), START)],
            START
        ),
        ids(&[HEADSET])
    );
    assert!(apply(&mut m, vec![], START + 15).is_empty());
    assert!(m.known_devices.contains_key(HEADSET));
    let history = m.history.as_ref().unwrap();
    assert_eq!(history.latest_devices().unwrap()[0].2, START);
    assert_eq!(history.view(Some(HEADSET), 0).unwrap().points[0].level, 82);
    assert!(m.notices.is_empty());

    let resumed = START + 90;
    assert_eq!(
        apply(
            &mut m,
            vec![reading(HEADSET, Level::Percent(78), resumed)],
            resumed
        ),
        ids(&[HEADSET])
    );
    let history = m.history.as_ref().unwrap().view(Some(HEADSET), 0).unwrap();
    assert_eq!(history.sessions, 2);
    assert_eq!(
        history
            .points
            .iter()
            .map(|point| point.level)
            .collect::<Vec<_>>(),
        [82, 78]
    );
    assert!(m.notices.is_empty());
}

#[test]
fn sleeping_or_disconnected_devices_do_not_append_stale_data_or_false_alerts() {
    let mut m = model();
    let mut charging = reading(HEADSET, Level::Percent(18), START);
    charging.charging = true;
    apply(&mut m, vec![charging.clone()], START);
    let notices = m.notices.clone();
    let low_alert_id = m.low_battery_alert.as_ref().map(|(_, alert)| alert.id);

    let edge = START + m.settings.poll_devices_secs + 45;
    assert_eq!(apply(&mut m, vec![charging.clone()], edge), ids(&[HEADSET]));
    assert!(apply(&mut m, vec![], edge + 1).is_empty());
    assert!(apply(&mut m, vec![charging], edge + 2).is_empty());
    assert!(apply(
        &mut m,
        vec![reading(HEADSET, Level::Unknown, edge + 3)],
        edge + 3
    )
    .is_empty());
    assert_eq!(m.notices, notices);
    assert_eq!(
        m.low_battery_alert.as_ref().map(|(_, alert)| alert.id),
        low_alert_id
    );
    let db = m.history.as_ref().unwrap();
    let history = db.view(Some(HEADSET), 0).unwrap();
    assert_eq!(history.points.len(), 1);
    assert_eq!(
        (history.points[0].level, history.points[0].until),
        (18, START)
    );

    let fresh = edge + 5;
    assert_eq!(
        apply(
            &mut m,
            vec![reading(HEADSET, Level::Percent(100), fresh)],
            fresh
        ),
        ids(&[HEADSET])
    );
    assert_eq!(m.notices, notices);
    assert_eq!(
        m.history.as_ref().unwrap().latest_devices().unwrap()[0].2,
        fresh
    );
}

#[test]
fn sixty_independent_device_cycles_keep_catalog_and_history_consistent() {
    let mut m = model();
    for index in 0..60 {
        let at = START + index * 10;
        assert_eq!(
            apply(&mut m, vec![reading(HEADSET, Level::Percent(80), at)], at),
            ids(&[HEADSET])
        );
        assert_eq!(
            apply(
                &mut m,
                vec![
                    reading(HEADSET, Level::Percent(80), at),
                    reading(MOUSE, Level::Percent(90), at + 1)
                ],
                at + 1
            ),
            ids(&[HEADSET, MOUSE])
        );
        assert_eq!(
            apply(
                &mut m,
                vec![reading(MOUSE, Level::Percent(90), at + 2)],
                at + 2
            ),
            ids(&[MOUSE])
        );
        assert!(apply(&mut m, vec![], at + 3).is_empty());
        assert!(m.last_charge.is_empty());
        assert!(m.low.is_empty());
    }
    assert!(m.notices.is_empty());
    assert!(m.low_battery_alert.is_none());
    assert_eq!(m.known_devices.len(), 2);
    let db = m.history.as_ref().unwrap();
    assert_eq!(db.known_devices().unwrap().len(), 2);
    assert_eq!(db.view(Some(HEADSET), 0).unwrap().points.len(), 60);
    assert_eq!(db.view(Some(MOUSE), 0).unwrap().points.len(), 60);
}

#[test]
fn source_recovery_of_hidden_device_preserves_history_preferences_and_overlay_identity() {
    let mut m = model();
    m.db_preferences = true;
    m.settings.manual_devices.insert(
        HEADSET.into(),
        domain::ManualDevice {
            name: "Saved".into(),
            category: "headset".into(),
            percent: 20,
            at: START - 60,
            mode: domain::BatteryMode::Fallback,
            automatic_seen: false,
        },
    );
    m.settings.devices.insert(
        HEADSET.into(),
        domain::DeviceOptions {
            alias: "Personal headset".into(),
            hidden: true,
            ..domain::DeviceOptions::default()
        },
    );
    assert_eq!(
        m.resolved_readings(START)[HEADSET].level,
        Level::Percent(20)
    );
    let before = m.settings.clone();
    assert!(apply(
        &mut m,
        vec![reading(HEADSET, Level::Percent(78), START)],
        START
    )
    .is_empty());
    let effective = m.resolved_readings(START);
    assert_eq!(effective.len(), 1);
    assert_eq!(effective[HEADSET].level, Level::Percent(78));
    assert!(
        m.history
            .as_ref()
            .unwrap()
            .load_preferences()
            .unwrap()
            .unwrap()
            .manual_devices[HEADSET]
            .automatic_seen
    );

    // A draft opened before recovery can edit preferences without losing the hardware observation.
    let mut draft = before;
    draft.devices.get_mut(HEADSET).unwrap().hidden = false;
    m.persist(draft).unwrap();
    let rows = m.rows_at(0, START);
    assert_eq!(rows[0].id, HEADSET);
    assert_eq!(rows[0].name, "Personal headset");
    assert_eq!(rows[0].level, Level::Percent(78));
    assert!(apply(&mut m, vec![], START + 1).is_empty());
    assert!(!m.resolved_readings(START + 1).contains_key(HEADSET));
    let db = m.history.as_ref().unwrap();
    assert_eq!(db.view(Some(HEADSET), 0).unwrap().points[0].level, 78);
    m.settings = db.load_preferences().unwrap().unwrap();
    assert_eq!(m.settings.manual_devices[HEADSET].percent, 20);
    assert!(!m.resolved_readings(START + 1).contains_key(HEADSET));
    assert_eq!(
        apply(
            &mut m,
            vec![reading(HEADSET, Level::Percent(0), START + 30)],
            START + 30
        ),
        ids(&[HEADSET])
    );
    assert_eq!(m.rows_at(0, START + 30)[0].level, Level::Percent(0));
}

#[test]
fn internal_visibility_preserves_existing_explicit_selection() {
    let id = "upower:/org/freedesktop/UPower/devices/battery_BAT0";
    let mut settings = Settings::default();
    assert!(!settings.shows_internal(id));
    settings.tracked.as_mut().unwrap().insert(id.into());
    assert!(settings.shows_internal(id));
    settings.show_internal_batteries = Some(false);
    assert!(!settings.shows_internal(id));
    assert!(settings.tracks(id));
    settings.show_internal_batteries = Some(true);
    assert!(settings.shows_internal("internal:second"));
}

#[test]
fn internal_power_history_survives_sleep_removal_and_upower_failure() {
    use crate::battery::{ChargeState, InternalReading, InternalScan};

    let mut m = model();
    let id = "upower:/org/freedesktop/UPower/devices/battery_BAT0";
    m.settings.tracked.as_mut().unwrap().insert(id.into());
    m.known_devices.insert(
        id.into(),
        KnownDevice {
            id: id.into(),
            name: "Batería del portátil".into(),
            category: "other".into(),
        },
    );
    let sample = |at, charge| InternalScan {
        batteries: vec![InternalReading {
            id: id.into(),
            charge: Some(charge),
            design_mwh: Some(50_000.0),
            full_mwh: Some(37_500.0),
            cycles: Some(300),
            state: ChargeState::Discharging,
            time_to_empty: Some(3600),
            at: Some(at),
        }],
        ..InternalScan::default()
    };
    m.update_power(sample(START, 80.0), START);
    m.apply_readings(START);
    assert_eq!(m.known_devices[id].category, "internal");
    assert_eq!(m.known_devices[id].name, "Batería del portátil");
    assert!(m.readings().is_empty());
    assert!(m.low.is_empty());
    let t = START + 20;
    m.update_power(sample(t, 80.0), t);
    m.apply_readings(t);
    let history = || vec![(id.to_owned(), String::from("Batería del portátil"), START)];
    assert_eq!(
        m.history.as_ref().unwrap().latest_devices().unwrap(),
        history()
    );
    m.reset_power(t + 1);
    m.update_power(sample(t, 80.0), t + 2);
    assert_eq!(
        m.internal_devices(t + 2).next().unwrap().level,
        Level::Unknown
    );
    m.update_power(
        InternalScan {
            incomplete: true,
            ..InternalScan::default()
        },
        t + 3,
    );
    assert_eq!(m.internal_batteries.batteries.len(), 1);
    m.update_power(sample(t + 4, 78.0), t + 4);
    m.apply_readings(t + 4);
    m.update_power(InternalScan::default(), t + 5);
    m.apply_readings(t + 5);
    assert!(m.internal_batteries.batteries.is_empty());
    assert!(m.settings.shows_internal(id));
    assert_eq!(
        m.history.as_ref().unwrap().latest_devices().unwrap()[0].2,
        t + 4
    );
}

#[test]
fn discovery_waits_for_both_sources_and_coalesces_duplicate_searches() {
    let mut model = model();
    assert!(model.queue_search(false));
    assert!(!model.queue_search(false));
    assert!(model.queue_search(true));
    assert!(!model.queue_search(true));
    model.discovery_in_flight = std::mem::take(&mut model.discovery_requested);
    model.search_completed = model.search_requested;
    assert!(model.is_searching());
    assert!(!model.queue_search(true));
    model.discovery_in_flight = false;
    model.search_input_completed = model.search_requested;
    assert!(!model.is_searching());
    assert!(model.queue_search(true));
}

#[test]
fn stable_ids_keep_the_first_reading_in_order_even_when_names_match() {
    let first = reading(HEADSET, Level::Percent(80), START);
    let mut second = reading("test:second", Level::Percent(90), START);
    second.name = first.name.clone();
    let third = reading(MOUSE, Level::Percent(50), START);
    let duplicate = reading(HEADSET, Level::Percent(10), START + 1);
    let pads = vec![first.clone(), second.clone(), duplicate.clone()];
    let other = [duplicate, third.clone(), third.clone()];
    let merged = domain::merge_by_id(pads, &other);
    assert_eq!(merged, vec![first, second, third]);
}

#[test]
fn regression_apply_readings_reuses_list_no_duplicate_notices() {
    let mut m = model();
    m.settings.profiles[0].threshold = 20;
    m.settings.enabled = false;
    m.hud_capabilities.floating = false;
    m.settings.history = false;

    let low = |at| reading(MOUSE, Level::Percent(15), at);
    apply(&mut m, vec![low(START)], START);
    assert!(m.low_battery_alert.is_some());
    assert_eq!(m.notices.len(), 1);
    let notices = m.notices.clone();
    apply(&mut m, vec![low(START + 30)], START + 30);
    assert_eq!(m.notices, notices);

    apply(&mut m, vec![], START + 60);
    assert!(m.low.is_empty());
    assert!(m.last_charge.is_empty());

    let recovered = reading(MOUSE, Level::Percent(80), START + 90);
    let known = domain::KnownDevice::from(&recovered);
    apply(&mut m, vec![recovered], START + 90);
    assert_eq!(m.known_devices.get(MOUSE), Some(&known));
    assert!(m.low.is_empty());
    assert!(m
        .history
        .as_ref()
        .unwrap()
        .latest_devices()
        .unwrap()
        .is_empty());
}

#[test]
fn preferences_refresh_preserves_low_charge_and_notices() {
    use crate::domain::Palette;
    let mut m = model();
    m.settings.profiles[0].threshold = 20;
    let low = |at| reading(MOUSE, Level::Percent(15), at);
    apply(&mut m, vec![low(START)], START);
    let alert_id = m.low_battery_alert.as_ref().unwrap().1.id;
    let notices = m.notices.clone();
    assert_eq!(notices.len(), 1);
    assert_eq!(m.settings.appearance.palette, Palette::Titanium);

    let assert_unchanged = |m: &Model| {
        assert!(m.low.contains(MOUSE));
        assert_eq!(m.last_charge.get(MOUSE), Some(&false));
        assert_eq!(m.low_battery_alert.as_ref().unwrap().1.id, alert_id);
        assert_eq!(m.notices, notices);
    };
    m.settings.appearance.palette = Palette::Blue;
    for _ in 0..2 {
        m.refresh_alerts_after_preferences(START + 1);
        assert_unchanged(&m);
    }
    apply(&mut m, vec![low(START + 30)], START + 30);
    assert_unchanged(&m);

    assert!(m.settings.tracked.as_mut().unwrap().remove(MOUSE));
    m.refresh_alerts_after_preferences(START + 31);
    assert!(!m.low.contains(MOUSE));
    assert!(!m.last_charge.contains_key(MOUSE));
    assert_eq!(m.notices, notices);
}

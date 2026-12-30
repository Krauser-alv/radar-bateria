use crate::{domain::Settings, history::History, i18n, native, Shared};
use serde::Deserialize;
use std::{
    path::{Path, PathBuf},
    sync::mpsc,
    time::{SystemTime, UNIX_EPOCH},
};
use tauri::{AppHandle, Manager, WebviewWindow};

pub fn unique_path(dir: &Path, prefix: &str) -> PathBuf {
    let stamp = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos();
    dir.join(format!("{prefix}-{}-{stamp}.sqlite3", std::process::id()))
}

fn same_path(left: &Path, right: &Path) -> bool {
    match (left.canonicalize(), right.canonicalize()) {
        (Ok(left), Ok(right)) => left == right,
        _ => left == right,
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    Create,
    History,
    Complete,
}

pub fn prune_automatic(dir: &Path, prefix: &str, keep: usize) {
    let mut copies: Vec<_> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            entry.file_type().is_ok_and(|kind| kind.is_file())
                && name
                    .strip_prefix(prefix)
                    .and_then(|s| s.strip_suffix(".sqlite3"))
                    .is_some_and(|stem| {
                        stem.split_once('-').is_some_and(|(pid, time)| {
                            pid.parse::<u32>().is_ok() && time.parse::<u128>().is_ok()
                        })
                    })
        })
        .collect();
    copies.sort_by_cached_key(|entry| entry.metadata().and_then(|m| m.modified()).ok());
    let excess = copies.len().saturating_sub(keep);
    for old in copies.into_iter().take(excess) {
        let _ = std::fs::remove_file(old.path());
    }
}

#[tauri::command]
pub async fn history_backup(window: WebviewWindow, mode: Mode) -> Result<bool, String> {
    let restore = !matches!(mode, Mode::Create);
    let app = window.app_handle().clone();
    let (send, receive) = mpsc::sync_channel(1);
    let picker = window.clone();
    app.run_on_main_thread(move || {
        let _ = send.send(native::choose_history_backup(&picker, restore));
    })
    .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = receive.recv().map_err(|error| error.to_string())?? else {
            return Ok(false);
        };
        if restore {
            return restore_history(&window, &path, matches!(mode, Mode::Complete));
        } else {
            backup_history(&app, &path)?;
        }
        Ok(true)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn backup_history(app: &AppHandle, path: &Path) -> Result<(), String> {
    let state = app.state::<Shared>();
    let (source, settings, dir) = {
        let model = state.model.lock().unwrap();
        if model.history.is_none() {
            return Err(i18n::tr("native.history_unavailable").into());
        }
        (
            model.dir.join("history.sqlite3"),
            model.settings.clone(),
            model.dir.clone(),
        )
    };
    if same_path(&source, path) {
        return Err(i18n::tr("history.backup_same").into());
    }
    let db = History::open_reader(&source)?;
    let parent = path.parent().ok_or(i18n::tr("history.backup_invalid"))?;
    let temporary = unique_path(parent, ".radar-backup");
    let result = db
        .backup_to(&temporary, &settings)
        .and_then(|_| native::move_file(&temporary, path).map_err(|error| error.to_string()));
    if result.is_err() {
        let _ = std::fs::remove_file(&temporary);
    }
    if result.is_ok() {
        crate::data::mark_backup(&dir);
    }
    result
}

fn portable_settings(
    mut restored: Settings,
    current: &Settings,
    screens: &[crate::geometry::Screen],
) -> Settings {
    // Keep OS registrations and only retain HID bindings already known locally.
    restored.startup = current.startup;
    restored.startup_minimized = current.startup_minimized;
    restored.software_rendering = current.software_rendering;
    restored.shortcut = current.shortcut.clone();
    restored.shortcut_enabled = current.shortcut_enabled;
    // Consent belongs to the current installation, even when a copy has opted in.
    restored.check_updates = current.check_updates;
    restored.update_prompt_seen = current.update_prompt_seen;
    restored
        .calibrated_devices
        .retain(|id, _| current.calibrated_devices.contains_key(id));
    // Shortening retention has its own preview and confirmation.
    restored.retention = restore_retention(current.retention, Some(restored.retention));
    for profile in &mut restored.profiles {
        for placement in profile.positions.values_mut() {
            if !screens.iter().any(|screen| screen.id == placement.monitor) {
                placement.monitor.clear();
            }
        }
    }
    restored
}

fn restore_retention(current: u16, incoming: Option<u16>) -> u16 {
    incoming
        .filter(|&days| !crate::data::reduction(current, days))
        .unwrap_or(current)
}

fn expiring_readings(staged: &Path, retention: u16, at: u64) -> Result<u64, String> {
    if retention == 0 {
        return Ok(0);
    }
    let cutoff = at.saturating_sub(u64::from(retention) * 86400);
    Ok(History::open_reader(staged)?
        .retention_impact(cutoff)?
        .readings)
}

fn confirm_expiring(window: &WebviewWindow, retention: u16, readings: u64) -> Result<bool, String> {
    let dialog = window.clone();
    let text = i18n::tr("data.restore_expiring")
        .replace("{days}", &retention.to_string())
        .replace("{readings}", &readings.to_string());
    let (send, receive) = mpsc::sync_channel(1);
    window
        .app_handle()
        .run_on_main_thread(move || {
            let _ = send.send(native::confirm_restore_retention(&dialog, &text));
        })
        .map_err(|error| error.to_string())?;
    receive.recv().map_err(|error| error.to_string())?
}

fn restore_history(window: &WebviewWindow, path: &Path, complete: bool) -> Result<bool, String> {
    let app = window.app_handle();
    let state = app.state::<Shared>();
    let dir = state.model.lock().unwrap().dir.clone();
    if same_path(&dir.join("history.sqlite3"), path) {
        return Err(i18n::tr("history.backup_same").into());
    }
    // Copy the input from a read-only handle to a private snapshot before validating it.
    let staged = unique_path(&dir, ".restore");
    let result = (|| {
        History::open_reader(path)?.copy_to(&staged, None)?;
        History::validate_backup(&staged)?;
        let incoming = if complete {
            Some(
                History::open_reader(&staged)?
                    .load_preferences()
                    .map_err(|_| i18n::tr("data.invalid_settings"))?
                    .ok_or(i18n::tr("data.invalid_settings"))?,
            )
        } else {
            None
        };
        let incoming_retention = incoming.as_ref().map(|settings| settings.retention);
        let previous_retention = state.model.lock().unwrap().settings.retention;
        let retention = restore_retention(previous_retention, incoming_retention);
        let expiring = expiring_readings(&staged, retention, crate::now())?;
        if expiring > 0 && !confirm_expiring(window, retention, expiring)? {
            return Ok(false);
        }
        let mut model = state.model.lock().unwrap();
        let current = model.settings.clone();
        if current.retention != previous_retention {
            return Err(i18n::tr("data.preview_changed").into());
        }
        let restored = incoming.map(|s| portable_settings(s, &current, &model.screens));
        if let Some(settings) = &restored {
            settings.validate()?;
        }
        let folder = dir.join("backups");
        std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
        let safety = unique_path(&folder, "restore");
        let db = model
            .history
            .as_mut()
            .ok_or(i18n::tr("native.history_unavailable"))?;
        db.backup_to(&safety, &current)?;
        crate::data::mark_backup(&dir);
        prune_automatic(&folder, "restore-", 3);
        let known = db.restore(&staged, restored.as_ref())?;
        if let Some(settings) = restored {
            model.db_preferences = true;
            model.settings = settings;
            model.known_devices.clear();
            model.stale_due = None;
            if !model.settings.bluetooth {
                model
                    .other
                    .retain(|device| device.connection != "bluetooth");
            }
            i18n::activate(model.settings.language);
            state
                .refresh
                .store(true, std::sync::atomic::Ordering::Relaxed);
            state.scan.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        model
            .known_devices
            .extend(known.into_iter().map(|d| (d.id.clone(), d)));
        model.revision += 1;
        drop(model);
        *state.health_cache.lock().unwrap() = None;
        crate::refresh_native_language(app);
        crate::changed(app);
        Ok(true)
    })();
    let _ = std::fs::remove_file(&staged);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::domain::{Device, DeviceOptions, HidCalibration, KnownDevice, Level, Navigation};
    use crate::i18n::Preference;
    use std::collections::BTreeSet;

    fn sample_device(
        id: &str,
        name: &str,
        category: &str,
        source: &str,
        level: Level,
        at: u64,
    ) -> Device {
        Device {
            id: id.into(),
            name: name.into(),
            category: category.into(),
            source: source.into(),
            connection: "wireless".into(),
            level,
            charging: false,
            at,
        }
    }

    fn seed_batches(db: &mut History, batches: &[(u64, [Device; 2])]) {
        for (_, devices) in batches {
            for device in devices {
                db.remember_device(&KnownDevice::from(device)).unwrap();
            }
        }
        for (at, devices) in batches {
            db.record(devices, *at, 0).unwrap();
        }
    }

    #[test]
    fn sqlite_backup_recovers_rail_preferences_when_settings_file_is_absent_or_invalid() {
        let dir = tempfile::tempdir().unwrap();
        let origin_path = dir.path().join("origin.sqlite3");
        let backup_path = dir.path().join("preferences-backup.sqlite3");
        let at = 1_700_000_000;
        let mut preferences = Settings {
            navigation: Navigation::Rail,
            rail_expanded: true,
            retention: 90,
            language: Preference::En,
            ..Settings::default()
        };
        preferences.devices.insert(
            "synthetic:mouse".into(),
            DeviceOptions {
                alias: "Ratón de origen".into(),
                hidden: true,
                ..DeviceOptions::default()
            },
        );
        preferences.devices.insert(
            "synthetic:headset".into(),
            DeviceOptions {
                alias: "Auriculares de origen".into(),
                hidden: false,
                ..DeviceOptions::default()
            },
        );
        preferences.validate().unwrap();
        let batches = [
            (
                at,
                [
                    sample_device(
                        "synthetic:mouse",
                        "Mouse",
                        "mouse",
                        "ble",
                        Level::Percent(82),
                        at,
                    ),
                    sample_device(
                        "synthetic:headset",
                        "Headset",
                        "headset",
                        "usb",
                        Level::Percent(68),
                        at,
                    ),
                ],
            ),
            (
                at + 60,
                [
                    sample_device(
                        "synthetic:mouse",
                        "Mouse",
                        "mouse",
                        "ble",
                        Level::Percent(79),
                        at + 60,
                    ),
                    sample_device(
                        "synthetic:headset",
                        "Headset",
                        "headset",
                        "usb",
                        Level::Percent(64),
                        at + 60,
                    ),
                ],
            ),
        ];
        let source_points = {
            let mut origin = History::open(&origin_path).unwrap();
            seed_batches(&mut origin, &batches);
            origin.save_preferences(&preferences).unwrap();
            origin.backup_to(&backup_path, &preferences).unwrap();
            origin.panel_view(None, 0, None).unwrap().points
        };
        assert_eq!(source_points.len(), 4);
        History::validate_backup(&backup_path).unwrap();

        for (case, invalid) in [("missing", None), ("invalid", Some("{not-json"))] {
            let install = dir.path().join(case);
            std::fs::create_dir_all(&install).unwrap();
            if let Some(contents) = invalid {
                std::fs::write(install.join("settings.json"), contents).unwrap();
            }
            let (stored, warning) = crate::storage::load(&install);
            assert_eq!(warning.is_some(), invalid.is_some());
            assert_eq!(stored.navigation, Navigation::Dock);
            assert!(!stored.rail_expanded);
            if invalid.is_some() {
                let recoveries = std::fs::read_dir(&install)
                    .unwrap()
                    .filter_map(Result::ok)
                    .filter(|entry| {
                        entry
                            .file_name()
                            .to_string_lossy()
                            .starts_with("settings-recovery-")
                    })
                    .count();
                assert_eq!(recoveries, 1);
            }
            let incoming = History::open_reader(&backup_path)
                .unwrap()
                .load_preferences()
                .unwrap()
                .unwrap();
            let restored = portable_settings(incoming, &stored, &[]);
            restored.validate().unwrap();
            assert_eq!(restored.navigation, Navigation::Rail);
            assert!(restored.rail_expanded);
            assert_eq!(restored.devices["synthetic:mouse"].alias, "Ratón de origen");
            assert!(restored.devices["synthetic:mouse"].hidden);
            assert_eq!(
                restored.devices["synthetic:headset"].alias,
                "Auriculares de origen"
            );
            assert!(!restored.devices["synthetic:headset"].hidden);

            let target_path = install.join("history.sqlite3");
            {
                let mut target = History::open(&target_path).unwrap();
                target.restore(&backup_path, Some(&restored)).unwrap();
            }
            let reopened = History::open(&target_path).unwrap();
            let saved = reopened.load_preferences().unwrap().unwrap();
            saved.validate().unwrap();
            assert_eq!(saved.navigation, Navigation::Rail);
            assert!(saved.rail_expanded);
            assert_eq!(saved.devices["synthetic:mouse"].alias, "Ratón de origen");
            assert!(saved.devices["synthetic:mouse"].hidden);
            let view = reopened.panel_view(None, 0, None).unwrap();
            assert_eq!(view.points, source_points);
            assert_eq!(view.total_points, 4);
            assert_eq!(reopened.storage_counts().unwrap().devices, 2);
        }
    }

    #[test]
    fn complete_restore_ports_navigation_while_history_only_keeps_destination_preferences() {
        let dir = tempfile::tempdir().unwrap();
        let origin_path = dir.path().join("origin.sqlite3");
        let backup_path = dir.path().join("backup.sqlite3");
        let history_only_path = dir.path().join("history-only.sqlite3");
        let complete_path = dir.path().join("complete.sqlite3");
        let at = 1_700_000_000;

        let mut origin_preferences = Settings {
            navigation: Navigation::Rail,
            rail_expanded: true,
            retention: 180,
            language: Preference::En,
            shortcut: "Ctrl+Shift+R".into(),
            check_updates: true,
            update_prompt_seen: false,
            startup: true,
            startup_minimized: false,
            ..Settings::default()
        };
        origin_preferences.profiles[0].name = "Origen".into();
        origin_preferences.devices.insert(
            "origin:mouse".into(),
            DeviceOptions {
                alias: "Ratón origen".into(),
                hidden: true,
                ..DeviceOptions::default()
            },
        );
        origin_preferences.devices.insert(
            "origin:headset".into(),
            DeviceOptions {
                alias: "Auriculares origen".into(),
                hidden: false,
                ..DeviceOptions::default()
            },
        );
        let local_origin = HidCalibration {
            name: "Calibración local de origen".into(),
            category: "mouse".into(),
            usage_page: 0xff00,
            usage: 0x01,
            report_id: 1,
            offset: 2,
            maximum: 255,
        };
        origin_preferences
            .calibrated_devices
            .insert("local-cal".into(), local_origin.clone());
        origin_preferences.calibrated_devices.insert(
            "foreign-cal".into(),
            HidCalibration {
                name: "Calibración ajena".into(),
                category: "mouse".into(),
                usage_page: 0xff00,
                usage: 0x02,
                report_id: 2,
                offset: 3,
                maximum: 255,
            },
        );
        origin_preferences.validate().unwrap();

        let mut target_preferences = Settings {
            software_rendering: true,
            navigation: Navigation::Dock,
            rail_expanded: false,
            retention: 90,
            language: Preference::Es,
            shortcut: "Ctrl+Alt+B".into(),
            shortcut_enabled: false,
            check_updates: false,
            update_prompt_seen: true,
            startup: false,
            startup_minimized: true,
            ..Settings::default()
        };
        target_preferences.profiles[0].name = "Destino".into();
        target_preferences.devices.insert(
            "target:keyboard".into(),
            DeviceOptions {
                alias: "Teclado destino".into(),
                hidden: true,
                ..DeviceOptions::default()
            },
        );
        target_preferences.devices.insert(
            "target:mouse".into(),
            DeviceOptions {
                alias: "Ratón destino".into(),
                hidden: false,
                ..DeviceOptions::default()
            },
        );
        target_preferences.calibrated_devices.insert(
            "local-cal".into(),
            HidCalibration {
                name: "Calibración local de destino".into(),
                category: "mouse".into(),
                usage_page: 0xff00,
                usage: 0x01,
                report_id: 1,
                offset: 4,
                maximum: 511,
            },
        );
        target_preferences.validate().unwrap();

        let origin_batches = [
            (
                at,
                [
                    sample_device(
                        "origin:mouse",
                        "Ratón origen",
                        "mouse",
                        "ble",
                        Level::Percent(82),
                        at,
                    ),
                    sample_device(
                        "origin:headset",
                        "Auriculares origen",
                        "headset",
                        "usb",
                        Level::Percent(68),
                        at,
                    ),
                ],
            ),
            (
                at + 60,
                [
                    sample_device(
                        "origin:mouse",
                        "Ratón origen",
                        "mouse",
                        "ble",
                        Level::Percent(79),
                        at + 60,
                    ),
                    sample_device(
                        "origin:headset",
                        "Auriculares origen",
                        "headset",
                        "usb",
                        Level::Percent(64),
                        at + 60,
                    ),
                ],
            ),
        ];
        let target_batches = [
            (
                at - 1_000,
                [
                    sample_device(
                        "target:keyboard",
                        "Teclado destino",
                        "keyboard",
                        "usb",
                        Level::Percent(95),
                        at - 1_000,
                    ),
                    sample_device(
                        "target:mouse",
                        "Ratón destino",
                        "mouse",
                        "ble",
                        Level::Percent(55),
                        at - 1_000,
                    ),
                ],
            ),
            (
                at - 940,
                [
                    sample_device(
                        "target:keyboard",
                        "Teclado destino",
                        "keyboard",
                        "usb",
                        Level::Percent(93),
                        at - 940,
                    ),
                    sample_device(
                        "target:mouse",
                        "Ratón destino",
                        "mouse",
                        "ble",
                        Level::Percent(52),
                        at - 940,
                    ),
                ],
            ),
        ];
        let origin_points = {
            let mut origin = History::open(&origin_path).unwrap();
            seed_batches(&mut origin, &origin_batches);
            origin.save_preferences(&origin_preferences).unwrap();
            origin.backup_to(&backup_path, &origin_preferences).unwrap();
            origin.panel_view(None, 0, None).unwrap().points
        };
        assert_eq!(origin_points.len(), 4);

        let seed_target = |path: &Path| {
            let mut db = History::open(path).unwrap();
            seed_batches(&mut db, &target_batches);
            db.save_preferences(&target_preferences).unwrap();
        };
        seed_target(&history_only_path);
        seed_target(&complete_path);

        let before_history_only = History::open(&history_only_path)
            .unwrap()
            .load_preferences()
            .unwrap()
            .unwrap();
        {
            let mut db = History::open(&history_only_path).unwrap();
            let known = db.restore(&backup_path, None).unwrap();
            let ids: BTreeSet<_> = known.iter().map(|device| device.id.as_str()).collect();
            assert_eq!(
                ids,
                BTreeSet::from([
                    "origin:headset",
                    "origin:mouse",
                    "target:keyboard",
                    "target:mouse"
                ])
            );
        }
        let reopened = History::open(&history_only_path).unwrap();
        let after_history_only = reopened.load_preferences().unwrap().unwrap();
        assert_eq!(
            serde_json::to_value(&after_history_only).unwrap(),
            serde_json::to_value(&before_history_only).unwrap()
        );
        assert_eq!(after_history_only.navigation, Navigation::Dock);
        assert!(!after_history_only.rail_expanded);
        assert_eq!(after_history_only.language, Preference::Es);
        assert_eq!(after_history_only.retention, 90);
        assert_eq!(
            after_history_only.devices["target:keyboard"].alias,
            "Teclado destino"
        );
        assert!(after_history_only.devices["target:keyboard"].hidden);
        assert_eq!(
            after_history_only.devices["target:mouse"].alias,
            "Ratón destino"
        );
        assert!(!after_history_only.devices["target:mouse"].hidden);
        assert!(!after_history_only.devices.contains_key("origin:mouse"));
        let view = reopened.panel_view(None, 0, None).unwrap();
        assert_eq!(view.points, origin_points);
        assert_eq!(view.total_points, 4);
        assert_eq!(reopened.storage_counts().unwrap().devices, 4);

        let incoming = History::open_reader(&backup_path)
            .unwrap()
            .load_preferences()
            .unwrap()
            .unwrap();
        assert_eq!(incoming.navigation, Navigation::Rail);
        assert!(incoming.rail_expanded);
        let portable = portable_settings(incoming, &target_preferences, &[]);
        portable.validate().unwrap();
        assert_eq!(portable.navigation, Navigation::Rail);
        assert!(portable.rail_expanded);
        assert_eq!(portable.language, Preference::En);
        assert_eq!(portable.retention, 180);
        assert_eq!(portable.shortcut, target_preferences.shortcut);
        assert_eq!(
            portable.shortcut_enabled,
            target_preferences.shortcut_enabled
        );
        assert_eq!(portable.startup, target_preferences.startup);
        assert!(portable.software_rendering);
        assert_eq!(
            portable.startup_minimized,
            target_preferences.startup_minimized
        );
        assert_eq!(portable.check_updates, target_preferences.check_updates);
        assert_eq!(
            portable.update_prompt_seen,
            target_preferences.update_prompt_seen
        );
        assert_eq!(portable.calibrated_devices.len(), 1);
        assert_eq!(portable.calibrated_devices["local-cal"], local_origin);
        assert!(!portable.calibrated_devices.contains_key("foreign-cal"));
        assert_eq!(portable.devices["origin:mouse"].alias, "Ratón origen");
        assert!(portable.devices["origin:mouse"].hidden);
        assert_eq!(
            portable.devices["origin:headset"].alias,
            "Auriculares origen"
        );
        assert!(!portable.devices["origin:headset"].hidden);
        assert!(!portable.devices.contains_key("target:keyboard"));
        {
            let mut db = History::open(&complete_path).unwrap();
            let known = db.restore(&backup_path, Some(&portable)).unwrap();
            let ids: BTreeSet<_> = known.iter().map(|device| device.id.as_str()).collect();
            assert_eq!(ids, BTreeSet::from(["origin:headset", "origin:mouse"]));
        }
        let reopened = History::open(&complete_path).unwrap();
        let saved = reopened.load_preferences().unwrap().unwrap();
        saved.validate().unwrap();
        assert_eq!(
            serde_json::to_value(&saved).unwrap(),
            serde_json::to_value(&portable).unwrap()
        );
        assert_eq!(saved.navigation, Navigation::Rail);
        assert!(saved.rail_expanded);
        assert_eq!(saved.language, Preference::En);
        assert_eq!(saved.retention, 180);
        assert_eq!(saved.devices["origin:mouse"].alias, "Ratón origen");
        assert!(saved.devices["origin:mouse"].hidden);
        assert!(!saved.devices.contains_key("target:keyboard"));
        let view = reopened.panel_view(None, 0, None).unwrap();
        assert_eq!(view.points, origin_points);
        assert_eq!(view.total_points, 4);
        assert_eq!(reopened.storage_counts().unwrap().devices, 2);
    }

    #[test]
    fn restoring_old_history_respects_retention_and_local_consent_after_restart() {
        let dir = unique_path(&std::env::temp_dir(), "radar-close-fixture");
        std::fs::create_dir(&dir).unwrap();
        let old_path = dir.join("old.sqlite3");
        let data_path = dir.join("history.sqlite3");
        let current = crate::storage::parse(
            br#"{"version":3,"retention":90,"check_updates":false,"update_prompt_seen":true}"#,
        )
        .unwrap();
        assert_eq!(current.retention, 90);
        assert!(current.update_prompt_seen && !current.check_updates);
        let incoming = Settings {
            retention: 30,
            check_updates: true,
            update_prompt_seen: true,
            language: i18n::Preference::En,
            ..Settings::default()
        };
        let at = 500 * 86400;
        {
            let mut origin = History::open(Path::new(":memory:")).unwrap();
            let sample = Device {
                id: "old-device".into(),
                name: "Restored device".into(),
                category: "mouse".into(),
                source: "ble".into(),
                connection: "wireless".into(),
                level: Level::Percent(75),
                charging: false,
                at: at - 91 * 86400,
            };
            origin.record(&[sample], at, 0).unwrap();
            origin.backup_to(&old_path, &incoming).unwrap();
        }
        let effective = restore_retention(current.retention, Some(incoming.retention));
        assert_eq!(effective, 90);
        assert_eq!(expiring_readings(&old_path, effective, at).unwrap(), 1);
        assert_eq!(expiring_readings(&old_path, 0, at).unwrap(), 0);
        assert_eq!(expiring_readings(&old_path, 180, at).unwrap(), 0);
        let restored = portable_settings(incoming, &current, &[]);
        {
            let mut target = History::open(&data_path).unwrap();
            target.restore(&old_path, Some(&restored)).unwrap();
        }
        {
            let restarted = History::open(&data_path).unwrap();
            let saved = restarted.load_preferences().unwrap().unwrap();
            assert_eq!(saved.retention, 90);
            assert_eq!(saved.language, i18n::Preference::En);
            assert!(saved.update_prompt_seen && !saved.check_updates);
            let history = restarted.panel_view(Some("old-device"), 0, None).unwrap();
            assert_eq!(history.points[0].level, 75);
        }
        std::fs::remove_dir_all(dir).unwrap();
    }
}

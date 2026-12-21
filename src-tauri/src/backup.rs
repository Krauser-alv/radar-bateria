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
    use crate::domain::{Device, Level};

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

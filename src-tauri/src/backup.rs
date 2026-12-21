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
    let handle = window.clone();
    app.run_on_main_thread(move || {
        let _ = send.send(native::choose_history_backup(&handle, restore));
    })
    .map_err(|error| error.to_string())?;
    tauri::async_runtime::spawn_blocking(move || {
        let Some(path) = receive.recv().map_err(|error| error.to_string())?? else {
            return Ok(false);
        };
        if restore {
            restore_history(&app, &path, matches!(mode, Mode::Complete))?;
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
    restored
        .calibrated_devices
        .retain(|id, _| current.calibrated_devices.contains_key(id));
    // Shortening retention has its own preview and confirmation.
    if crate::data::reduction(current.retention, restored.retention) {
        restored.retention = current.retention;
    }
    for profile in &mut restored.profiles {
        for placement in profile.positions.values_mut() {
            if !screens.iter().any(|screen| screen.id == placement.monitor) {
                placement.monitor.clear();
            }
        }
    }
    restored
}

fn restore_history(app: &AppHandle, path: &Path, complete: bool) -> Result<(), String> {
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
        let mut model = state.model.lock().unwrap();
        let current = model.settings.clone();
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
        Ok(())
    })();
    let _ = std::fs::remove_file(&staged);
    result
}

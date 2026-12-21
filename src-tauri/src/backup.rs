use crate::{history::History, i18n, native, Shared};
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

#[tauri::command]
pub async fn history_backup(window: WebviewWindow, restore: bool) -> Result<bool, String> {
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
            restore_history(&app, &path)?;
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
    let (source, settings) = {
        let model = state.model.lock().unwrap();
        if model.history.is_none() {
            return Err(i18n::tr("native.history_unavailable").into());
        }
        (model.dir.join("history.sqlite3"), model.settings.clone())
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
    result
}

fn restore_history(app: &AppHandle, path: &Path) -> Result<(), String> {
    let state = app.state::<Shared>();
    let mut model = state.model.lock().unwrap();
    let source = model.dir.join("history.sqlite3");
    if same_path(&source, path) {
        return Err(i18n::tr("history.backup_same").into());
    }
    History::validate_backup(path)?;
    let safety = unique_path(&model.dir, "history-before-restore");
    let settings = model.settings.clone();
    let db = model
        .history
        .as_mut()
        .ok_or(i18n::tr("native.history_unavailable"))?;
    // Only the history tables are restored. A complete pre-restore snapshot
    // is committed to a separate file before touching the current database.
    db.backup_to(&safety, &settings)?;
    db.restore_readings(path)?;
    let known = db.known_devices()?;
    model
        .known_devices
        .extend(known.into_iter().map(|d| (d.id.clone(), d)));
    model.revision += 1;
    // Health's own revision check invalidates an in-flight read safely.
    drop(model);
    *state.health_cache.lock().unwrap() = None;
    crate::changed(app);
    Ok(())
}

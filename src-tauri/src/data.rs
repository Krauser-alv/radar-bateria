use crate::{backup, history::History, i18n, native, Shared};
use serde::Serialize;
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, Manager, State};

const MAX_DAYS: u16 = 730;
const PREVIEW_TTL: u64 = 600;
const LAST_BACKUP: &str = "last-backup.txt";

#[derive(Clone, Copy, Debug, Serialize, PartialEq, Eq)]
pub struct Impact {
    pub readings: u64,
    pub devices: u64,
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Preview {
    pub days: u16,
    pub cutoff: u64,
    pub impact: Impact,
    revision: u64,
    created: u64,
}

#[derive(Default)]
pub struct Actions(Mutex<Option<Preview>>);

fn valid(days: u16) -> bool {
    days == 0 || (7..=MAX_DAYS).contains(&days)
}

pub fn reduction(previous: u16, next: u16) -> bool {
    next != 0 && (previous == 0 || next < previous)
}

#[tauri::command]
pub async fn retention_preview(app: AppHandle, days: u16) -> Result<Preview, String> {
    if !valid(days) {
        return Err(i18n::tr("native.settings_invalid").into());
    }
    tauri::async_runtime::spawn_blocking(move || {
        let shared = app.state::<Shared>();
        let (path, previous, revision, history_available) = {
            let model = shared.model.lock().unwrap();
            (
                model.dir.join("history.sqlite3"),
                model.settings.retention,
                model.revision,
                model.history.is_some(),
            )
        };
        let created = crate::now();
        let cutoff = created.saturating_sub(u64::from(days) * 86400);
        let impact = if reduction(previous, days) {
            if !history_available {
                return Err(i18n::tr("native.history_unavailable").into());
            }
            History::open_reader(&path)?.retention_impact(cutoff)?
        } else {
            Impact {
                readings: 0,
                devices: 0,
            }
        };
        let preview = Preview {
            days,
            cutoff,
            impact,
            revision,
            created,
        };
        *app.state::<Actions>().0.lock().unwrap() = Some(preview);
        Ok(preview)
    })
    .await
    .map_err(|error| error.to_string())?
}

fn current_preview(preview: Preview, days: u16, revision: u64, now: u64, impact: Impact) -> bool {
    preview.days == days
        && preview.revision == revision
        && now >= preview.created
        && now - preview.created <= PREVIEW_TTL
        && preview.impact == impact
}

#[tauri::command]
pub async fn apply_retention(app: AppHandle, days: u16, backup_first: bool) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || {
        let actions = app.state::<Actions>();
        let preview = actions
            .0
            .lock()
            .unwrap()
            .take()
            .ok_or(i18n::tr("data.preview_changed"))?;
        let shared = app.state::<Shared>();
        let mut model = shared.model.lock().unwrap();
        let reducing = reduction(model.settings.retention, days);
        let impact = if reducing {
            model
                .history
                .as_ref()
                .ok_or(i18n::tr("native.history_unavailable"))?
                .retention_impact(preview.cutoff)?
        } else {
            Impact {
                readings: 0,
                devices: 0,
            }
        };
        if !current_preview(preview, days, model.revision, crate::now(), impact) {
            return Err(i18n::tr("data.preview_changed").into());
        }
        if reducing && backup_first {
            let db = model
                .history
                .as_ref()
                .ok_or(i18n::tr("native.history_unavailable"))?;
            let folder = model.dir.join("backups");
            std::fs::create_dir_all(&folder).map_err(|error| error.to_string())?;
            db.backup_to(&backup::unique_path(&folder, "retention"), &model.settings)?;
            mark_backup(&model.dir);
            backup::prune_automatic(&folder, "retention-", 3);
        }
        let mut settings = model.settings.clone();
        settings.retention = days;
        model.persist(settings)?;
        drop(model);
        crate::changed(&app);
        Ok(())
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn cancel_retention(state: State<Actions>) {
    state.0.lock().unwrap().take();
}

#[derive(Serialize)]
pub struct StorageInfo {
    counts: Option<Impact>,
    bytes: u64,
    last_backup: Option<u64>,
    retention: u16,
}

fn storage_bytes(dir: &Path) -> u64 {
    let size = |file: PathBuf| {
        std::fs::metadata(file)
            .ok()
            .filter(|m| m.is_file())
            .map_or(0, |m| m.len())
    };
    let current = [
        "settings.json",
        "updates.json",
        "history.sqlite3",
        "history.sqlite3-wal",
        "history.sqlite3-shm",
        LAST_BACKUP,
    ]
    .into_iter()
    .map(|name| size(dir.join(name)))
    .sum::<u64>();
    let automatic = std::fs::read_dir(dir.join("backups"))
        .into_iter()
        .flatten()
        .filter_map(Result::ok)
        .filter(|e| e.file_type().is_ok_and(|kind| kind.is_file()))
        .map(|e| size(e.path()))
        .sum::<u64>();
    current.saturating_add(automatic)
}

pub fn mark_backup(dir: &Path) {
    let _ = std::fs::write(dir.join(LAST_BACKUP), crate::now().to_string());
}

#[tauri::command]
pub async fn storage_info(app: AppHandle) -> Result<StorageInfo, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Shared>();
        let (dir, retention, history) = {
            let model = state.model.lock().unwrap();
            (
                model.dir.clone(),
                model.settings.retention,
                model.history.is_some(),
            )
        };
        let last_backup = std::fs::read_to_string(dir.join(LAST_BACKUP))
            .ok()
            .and_then(|v| v.parse().ok());
        let counts = history
            .then(|| History::open_reader(&dir.join("history.sqlite3"))?.storage_counts())
            .transpose()?;
        Ok(StorageInfo {
            counts,
            bytes: storage_bytes(&dir),
            last_backup,
            retention,
        })
    })
    .await
    .map_err(|error| error.to_string())?
}

#[tauri::command]
pub fn open_data_folder(app: AppHandle) -> Result<(), String> {
    let dir = app.state::<Shared>().model.lock().unwrap().dir.clone();
    native::open_data_folder(&dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn retention_confirmation_is_single_use_and_bound_to_the_current_impact() {
        let data = Impact {
            readings: 16,
            devices: 2,
        };
        let preview = Preview {
            days: 90,
            cutoff: 55,
            impact: data,
            revision: 3,
            created: 100,
        };
        let actions = Actions::default();
        *actions.0.lock().unwrap() = Some(preview);
        assert!(actions.0.lock().unwrap().take().is_some());
        assert!(actions.0.lock().unwrap().take().is_none());
        assert!(current_preview(preview, 90, 3, 100, data));
        assert!(!current_preview(preview, 90, 4, 100, data));
        assert!(!current_preview(preview, 60, 3, 100, data));
        assert!(!current_preview(preview, 90, 3, 701, data));
        assert!(!current_preview(
            preview,
            90,
            3,
            100,
            Impact {
                readings: 17,
                ..data
            }
        ));
    }

    #[test]
    fn moving_away_from_indefinite_or_shortening_a_limit_is_destructive() {
        assert!(reduction(0, 730));
        assert!(reduction(730, 90));
        assert!(!reduction(90, 730));
        assert!(!reduction(90, 0));
        assert!(valid(730));
        assert!(!valid(731));
    }
}

use crate::{
    domain::{self, Device, Level},
    history::{BatteryTime, History},
    Model, Shared,
};
use std::{collections::BTreeMap, sync::atomic::Ordering};
use tauri::{AppHandle, Manager};

// Reuse the same estimate as the cards. The key changes only with battery evidence,
// the session, history retention, or the elapsed time of a discrete tier.
#[derive(Clone, PartialEq, Eq)]
struct Key {
    revision: u64,
    session: Option<i64>,
    source: String,
    level: Level,
    cutoff: u64,
    retention: u16,
    tier_time: u64,
}

pub struct Cached {
    key: Key,
    estimate: Option<BatteryTime>,
}

fn key(model: &Model, device: &Device, at: u64) -> Option<Key> {
    if !model.settings.history
        || device.charging
        || !domain::selectable(device, &model.settings, at)
    {
        return None;
    }
    let history = model.history.as_ref()?;
    Some(Key {
        revision: history.health_device_revision(&device.id),
        session: history.active_history_session(Some(&device.id)),
        source: device.source.clone(),
        level: device.level.clone(),
        cutoff: at.saturating_sub(30 * 86400) / 3600,
        retention: model.settings.retention,
        tier_time: if matches!(device.level, Level::Tier(_)) {
            at / 300
        } else {
            0
        },
    })
}

pub fn cached(model: &Model, device: &Device, at: u64) -> Option<BatteryTime> {
    let entry = model.hud_runtime.get(&device.id)?;
    (key(model, device, at)? == entry.key)
        .then(|| entry.estimate.clone())
        .flatten()
}

pub fn request(app: &AppHandle, preview: bool) {
    let state = app.state::<Shared>();
    if state.hud_runtime_busy.swap(true, Ordering::AcqRel) {
        return;
    }
    let at = crate::now();
    let work = {
        let mut model = state.model.lock().unwrap();
        let visible = !model.layers.is_empty() && (model.settings.enabled || model.compact_open);
        if model.profile().style != 1
            || !(visible || preview)
            || !model.settings.history
            || model.demo != 0
        {
            None
        } else {
            let selected: Vec<_> = model
                .readings()
                .into_iter()
                .filter(|device| domain::included(device, model.profile()))
                .filter_map(|device| key(&model, &device, at).map(|key| (device, key)))
                .take(24)
                .collect();
            model
                .hud_runtime
                .retain(|id, _| selected.iter().any(|(device, _)| &device.id == id));
            let missing: Vec<_> = selected
                .into_iter()
                .filter(|(device, key)| {
                    model
                        .hud_runtime
                        .get(&device.id)
                        .is_none_or(|entry| &entry.key != key)
                })
                .collect();
            (!missing.is_empty()).then(|| (model.dir.join("history.sqlite3"), missing))
        }
    };
    let Some((path, missing)) = work else {
        state.hud_runtime_busy.store(false, Ordering::Release);
        return;
    };
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let state = app.state::<Shared>();
        let result = (|| -> Result<BTreeMap<String, Cached>, String> {
            let reader = History::open_reader(&path)?;
            let devices: Vec<_> = missing.iter().map(|(device, _)| device.clone()).collect();
            let mut series = {
                let model = state.model.lock().unwrap();
                let history = model
                    .history
                    .as_ref()
                    .ok_or(crate::i18n::tr("native.history_unavailable"))?;
                reader.begin_read()?;
                history.active_card_series(&devices)
            };
            reader.read_card_series(&mut series, at.saturating_sub(30 * 86400))?;
            Ok(missing
                .into_iter()
                .map(|(device, key)| {
                    let estimate = series
                        .remove(&device.id)
                        .and_then(|data| data.battery_time(&device));
                    (device.id, Cached { key, estimate })
                })
                .collect())
        })();
        let updated = if let Ok(entries) = result {
            let mut model = state.model.lock().unwrap();
            if model.settings.history {
                let current = model.readings();
                for (id, entry) in entries {
                    if current
                        .iter()
                        .find(|device| device.id == id)
                        .and_then(|device| key(&model, device, crate::now()))
                        .as_ref()
                        == Some(&entry.key)
                    {
                        model.hud_runtime.insert(id, entry);
                    }
                }
                true
            } else {
                false
            }
        } else {
            false
        };
        state.hud_runtime_busy.store(false, Ordering::Release);
        if updated {
            crate::changed(&app);
        }
    });
}

pub fn label(runtime: Option<&BatteryTime>, charging: bool) -> String {
    fn duration(minutes: u64) -> String {
        match minutes {
            0 => "<1 min".into(),
            1..=59 => format!("{minutes} min"),
            _ if minutes % 60 == 0 => format!("{} h", minutes / 60),
            _ => format!("{} h {} min", minutes / 60, minutes % 60),
        }
    }
    if charging {
        return crate::i18n::tr("ui.cargando_2").into();
    }
    match runtime {
        Some(time) if time.low_minutes == time.high_minutes => {
            format!("≈ {}", duration(time.low_minutes))
        }
        Some(time) => format!(
            "≈ {}–{}",
            duration(time.low_minutes),
            duration(time.high_minutes)
        ),
        None => crate::i18n::tr("redesign.hud_calculating").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::simulated_tests::{model, reading};

    #[test]
    fn cached_estimate_survives_unchanged_plateau_but_not_a_new_reading_or_erasure() {
        let mut model = model();
        let id = "test:headset";
        let at = 10_000;
        let initial = reading(id, Level::Percent(78), at);
        model.other = vec![initial.clone()];
        model.apply_readings(at);
        let runtime = BatteryTime {
            low_minutes: 60,
            high_minutes: 80,
            target: "10 %".into(),
            recent: true,
        };
        model.hud_runtime.insert(
            id.into(),
            Cached {
                key: key(&model, &initial, at).unwrap(),
                estimate: Some(runtime.clone()),
            },
        );
        let plateau = reading(id, Level::Percent(78), at + 30);
        model.other = vec![plateau.clone()];
        model.apply_readings(at + 30);
        assert_eq!(cached(&model, &plateau, at + 30), Some(runtime.clone()));
        let drop = reading(id, Level::Percent(77), at + 60);
        model.other = vec![drop.clone()];
        model.apply_readings(at + 60);
        assert_eq!(cached(&model, &drop, at + 60), None);
        model.hud_runtime.insert(
            id.into(),
            Cached {
                key: key(&model, &drop, at + 60).unwrap(),
                estimate: Some(runtime),
            },
        );
        model.history.as_mut().unwrap().clear(Some(id)).unwrap();
        assert!(cached(&model, &drop, at + 60).is_none());
    }
}

use crate::{
    domain::{self, Device, Level},
    history::{BatteryTime, History},
    Model, Shared,
};
use std::{collections::BTreeMap, path::PathBuf};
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

// Only one blocking worker runs at a time. Requests arriving meanwhile are
// coalesced, keeping preview permission and letting the worker reuse its thread.
#[derive(Default)]
pub struct Queue {
    running: bool,
    pending: bool,
    pending_preview: bool,
}

impl Queue {
    fn request(&mut self, preview: bool) -> Option<bool> {
        self.pending = true;
        self.pending_preview |= preview;
        if self.running {
            return None;
        }
        self.running = true;
        Some(self.take())
    }

    fn take(&mut self) -> bool {
        self.pending = false;
        std::mem::take(&mut self.pending_preview)
    }

    fn retry(&mut self, preview: bool) {
        self.pending = true;
        self.pending_preview |= preview;
    }

    fn next(&mut self) -> Option<bool> {
        if self.pending {
            return Some(self.take());
        }
        self.running = false;
        None
    }
}

struct Work {
    at: u64,
    path: PathBuf,
    missing: Vec<(Device, Key)>,
    preview: bool,
}

fn wanted(model: &Model, preview: bool) -> bool {
    let visible = !model.layers.is_empty() && (model.settings.enabled || model.compact_open);
    model.profile().style == 1 && (visible || preview) && model.settings.history && model.demo == 0
}

fn prepare_work(model: &mut Model, at: u64, preview: bool) -> Option<Work> {
    if !wanted(model, preview) {
        return None;
    }
    let selected: Vec<_> = model
        .readings()
        .into_iter()
        .filter(|device| domain::included(device, model.profile()))
        .filter_map(|device| key(model, &device, at).map(|key| (device, key)))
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
    (!missing.is_empty()).then(|| Work {
        at,
        path: model.dir.join("history.sqlite3"),
        missing,
        preview,
    })
}

fn apply_entries(
    model: &mut Model,
    entries: BTreeMap<String, Cached>,
    at: u64,
    preview: bool,
) -> (bool, bool) {
    if !wanted(model, preview) {
        return (false, false);
    }
    let current = model.readings();
    let mut applied = false;
    let mut retry = false;
    for (id, entry) in entries {
        let current_key = current
            .iter()
            .find(|device| device.id == id)
            .filter(|device| domain::included(device, model.profile()))
            .and_then(|device| key(model, device, at));
        match current_key {
            Some(current_key) if current_key == entry.key => {
                model.hud_runtime.insert(id, entry);
                applied = true;
            }
            Some(_) => retry = true,
            None => {}
        }
    }
    (applied, retry)
}

fn process_work(app: &AppHandle, state: &Shared, work: Work) -> bool {
    let preview = work.preview;
    let result = (|| -> Result<BTreeMap<String, Cached>, String> {
        let reader = History::open_reader(&work.path)?;
        let devices: Vec<_> = work
            .missing
            .iter()
            .map(|(device, _)| device.clone())
            .collect();
        let mut series = {
            let model = state.model.lock().unwrap();
            let history = model
                .history
                .as_ref()
                .ok_or(crate::i18n::tr("native.history_unavailable"))?;
            reader.begin_read()?;
            history.active_card_series(&devices)
        };
        reader.read_card_series(&mut series, work.at.saturating_sub(30 * 86400))?;
        Ok(work
            .missing
            .into_iter()
            .map(|(device, key)| {
                let estimate = series
                    .remove(&device.id)
                    .and_then(|data| data.battery_time(&device));
                (device.id, Cached { key, estimate })
            })
            .collect())
    })();
    let (applied, retry) = match result {
        Ok(entries) => apply_entries(
            &mut state.model.lock().unwrap(),
            entries,
            crate::now(),
            preview,
        ),
        Err(_) => (false, false),
    };
    if applied {
        crate::changed(app);
    }
    retry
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
    let mut preview = {
        let mut queue = state.hud_runtime_queue.lock().unwrap();
        let Some(preview) = queue.request(preview) else {
            return;
        };
        preview
    };
    loop {
        let work = {
            let mut model = state.model.lock().unwrap();
            prepare_work(&mut model, crate::now(), preview)
        };
        if let Some(work) = work {
            let app = app.clone();
            tauri::async_runtime::spawn_blocking(move || {
                let state = app.state::<Shared>();
                let mut work = Some(work);
                loop {
                    let current = match work.take() {
                        Some(work) => Some(work),
                        None => {
                            let mut model = state.model.lock().unwrap();
                            prepare_work(&mut model, crate::now(), preview)
                        }
                    };
                    let retry = current
                        .map(|work| process_work(&app, &state, work))
                        .unwrap_or(false);
                    let next = {
                        let mut queue = state.hud_runtime_queue.lock().unwrap();
                        if retry {
                            queue.retry(preview);
                        }
                        queue.next()
                    };
                    match next {
                        Some(next_preview) => preview = next_preview,
                        None => break,
                    }
                }
            });
            return;
        }
        let next = {
            let mut queue = state.hud_runtime_queue.lock().unwrap();
            queue.next()
        };
        match next {
            Some(next_preview) => preview = next_preview,
            None => return,
        }
    }
}

#[derive(Clone, Copy)]
pub(crate) struct ChargeStyle {
    pub inset: f64,
    pub icon: f64,
    pub gap: f64,
    pub mic: f64,
    pub font: f64,
}

pub(crate) fn charge_style(style: u8) -> ChargeStyle {
    if style == 2 {
        ChargeStyle {
            inset: 4.0,
            icon: 20.0,
            gap: 4.0,
            mic: 16.0,
            font: 12.0,
        }
    } else {
        ChargeStyle {
            inset: 10.0,
            icon: 25.0,
            gap: 7.0,
            mic: 18.0,
            font: 15.0,
        }
    }
}

pub fn tier_label(tier: u8) -> &'static str {
    crate::i18n::tr(match tier {
        0 => "ui.critica",
        1 => "ui.baja",
        2 => "ui.media",
        3 => "ui.completa",
        _ => "ui.sin_lectura",
    })
}

pub fn charge_label(level: &Level, charging: bool, low: bool) -> String {
    let prefix = if charging {
        "⚡"
    } else if low {
        "!"
    } else {
        ""
    };
    match level {
        Level::Percent(n) => format!("{prefix}{n}%"),
        Level::Tier(n) => format!("{prefix}{}", tier_label(*n)),
        _ => "↕".into(),
    }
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
    fn hud_labels_keep_discrete_levels_distinct_from_percentages() {
        for (tier, score) in [5, 35, 65, 100].into_iter().enumerate() {
            let level = Level::Tier(tier as u8);
            assert_eq!(level.score(), score);
            let text = charge_label(&level, false, false);
            assert!(!text.is_empty() && !text.contains('%'));
            assert_eq!(charge_label(&level, false, true), format!("!{text}"));
            assert_eq!(charge_label(&level, true, false), format!("⚡{text}"));
            assert_eq!(charge_label(&level, true, true), format!("⚡{text}"));
        }
        assert_eq!(charge_label(&Level::Percent(0), false, false), "0%");
        assert_eq!(charge_label(&Level::Percent(40), true, true), "⚡40%");
        assert_eq!(charge_label(&Level::Unknown, false, false), "↕");
        let regular = charge_style(1);
        let minimal = charge_style(2);
        assert!(minimal.inset < regular.inset);
        assert!(minimal.icon < regular.icon);
        assert!(minimal.gap < regular.gap);
        assert!(minimal.mic < regular.mic);
        assert!(minimal.font < regular.font);
    }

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

    #[test]
    fn overlapping_requests_are_coalesced_and_preview_survives() {
        let mut queue = Queue::default();
        assert_eq!(queue.request(false), Some(false));
        assert_eq!(queue.request(false), None);
        assert_eq!(queue.request(true), None);
        assert_eq!(queue.request(false), None);
        assert_eq!(queue.next(), Some(true));
        assert_eq!(queue.next(), None);
        assert_eq!(queue.request(true), Some(true));
        assert_eq!(queue.next(), None);

        assert_eq!(queue.request(false), Some(false));
        queue.retry(true);
        assert_eq!(queue.request(false), None);
        assert_eq!(queue.next(), Some(true));
        queue.retry(true);
        assert_eq!(queue.request(false), None);
        assert_eq!(queue.next(), Some(true));
        assert_eq!(queue.next(), None);
    }

    #[test]
    fn prepare_reuses_cache_and_requests_only_missing_devices() {
        let mut model = model();
        let at = 10_000;
        let initial = reading("test:headset", Level::Percent(78), at);
        model.other = vec![initial.clone()];
        model.apply_readings(at);
        let work = prepare_work(&mut model, at, true).unwrap();
        assert_eq!(work.missing.len(), 1);
        assert_eq!(work.missing[0].0.id, "test:headset");
        let (device, key) = work.missing.into_iter().next().unwrap();
        let runtime = BatteryTime {
            low_minutes: 60,
            high_minutes: 80,
            target: "10 %".into(),
            recent: true,
        };
        model.hud_runtime.insert(
            device.id.clone(),
            Cached {
                key,
                estimate: Some(runtime.clone()),
            },
        );
        assert!(prepare_work(&mut model, at, true).is_none());
        assert_eq!(cached(&model, &initial, at), Some(runtime));
    }

    #[test]
    fn apply_discards_stale_device_responses_and_retries_changed_keys() {
        let mut model = model();
        let at = 10_000;
        let initial = reading("test:headset", Level::Percent(78), at);
        model.other = vec![initial.clone()];
        model.apply_readings(at);
        let stale_key = key(&model, &initial, at).unwrap();
        let old_estimate = BatteryTime {
            low_minutes: 60,
            high_minutes: 80,
            target: "10 %".into(),
            recent: true,
        };
        let entries = BTreeMap::from([(
            "test:headset".to_owned(),
            Cached {
                key: stale_key,
                estimate: Some(old_estimate),
            },
        )]);
        let changed = reading("test:headset", Level::Percent(77), at + 30);
        model.other = vec![changed.clone()];
        model.apply_readings(at + 30);
        assert_eq!(
            apply_entries(&mut model, entries, at + 30, true),
            (false, true)
        );
        assert!(model.hud_runtime.is_empty());
        assert_eq!(cached(&model, &changed, at + 30), None);

        let work = prepare_work(&mut model, at + 30, true).unwrap();
        assert_eq!(work.missing.len(), 1);
        let (device, fresh_key) = work.missing.into_iter().next().unwrap();
        let estimate = BatteryTime {
            low_minutes: 40,
            high_minutes: 50,
            target: "10 %".into(),
            recent: false,
        };
        assert_eq!(
            apply_entries(
                &mut model,
                BTreeMap::from([(
                    device.id.clone(),
                    Cached {
                        key: fresh_key.clone(),
                        estimate: Some(estimate.clone()),
                    },
                )]),
                at + 30,
                true,
            ),
            (true, false)
        );
        assert_eq!(cached(&model, &changed, at + 30), Some(estimate));

        let mut charging = reading("test:headset", Level::Percent(76), at + 60);
        charging.charging = true;
        model.other = vec![charging.clone()];
        model.apply_readings(at + 60);
        assert_eq!(
            apply_entries(
                &mut model,
                BTreeMap::from([(
                    device.id.clone(),
                    Cached {
                        key: fresh_key,
                        estimate: None,
                    },
                )]),
                at + 60,
                true,
            ),
            (false, false)
        );
        assert_eq!(cached(&model, &charging, at + 60), None);
    }

    #[test]
    fn empty_or_failed_round_releases_queue_and_allows_retry() {
        let mut model = model();
        assert_eq!(
            apply_entries(&mut model, BTreeMap::new(), 10_000, true),
            (false, false)
        );
        let mut queue = Queue::default();
        assert_eq!(queue.request(false), Some(false));
        queue.retry(false);
        assert_eq!(queue.next(), Some(false));
        queue.retry(true);
        assert_eq!(queue.next(), Some(true));
        for round in 0..100 {
            let preview = round % 2 == 0;
            queue.retry(preview);
            assert_eq!(queue.next(), Some(preview));
        }
        assert_eq!(queue.next(), None);
        assert_eq!(queue.request(true), Some(true));
        assert_eq!(queue.next(), None);
    }

    #[test]
    fn mid_flight_disable_discards_non_preview_results_without_notifying() {
        let mut model = model();
        let at = 10_000;
        let reading = reading("test:headset", Level::Percent(78), at);
        model.other = vec![reading.clone()];
        model.apply_readings(at);
        model.layers = crate::build_layers_at(&model, at);
        assert!(!model.layers.is_empty());
        let work = prepare_work(&mut model, at, false).unwrap();
        let (device, key) = work.missing.into_iter().next().unwrap();
        assert_eq!(device.id, "test:headset");
        let estimate = BatteryTime {
            low_minutes: 60,
            high_minutes: 80,
            target: "10 %".into(),
            recent: true,
        };
        let entries = || {
            BTreeMap::from([(
                device.id.clone(),
                Cached {
                    key: key.clone(),
                    estimate: Some(estimate.clone()),
                },
            )])
        };
        model.settings.enabled = false;
        assert_eq!(
            apply_entries(&mut model, entries(), at, false),
            (false, false)
        );
        assert!(model.hud_runtime.is_empty());
        assert_eq!(cached(&model, &reading, at), None);
        assert_eq!(
            apply_entries(&mut model, entries(), at, true),
            (true, false)
        );
        assert_eq!(cached(&model, &reading, at), Some(estimate.clone()));
        model.hud_runtime.clear();
        model.settings.enabled = true;
        model.settings.history = false;
        assert_eq!(
            apply_entries(&mut model, entries(), at, false),
            (false, false)
        );
        assert_eq!(
            apply_entries(&mut model, entries(), at, true),
            (false, false)
        );
        assert!(model.hud_runtime.is_empty());
    }
}

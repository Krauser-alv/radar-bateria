use crate::{
    battery::{self, trends, ChargeState, InternalHealth, InternalReading, Metadata, Peripheral},
    domain::{self, Device, Level},
    history::History,
    Shared,
};
use serde::Serialize;
use std::{collections::BTreeMap, path::Path};
use tauri::{AppHandle, Manager};

#[derive(Serialize)]
pub struct View {
    batteries: Vec<InternalHealth>,
    peripherals: Vec<Peripheral>,
    incomplete: bool,
    history_enabled: bool,
    history_available: bool,
}

#[derive(PartialEq, Eq)]
struct Query {
    revision: u64,
    // The exact retention boundary is applied on misses. Limit aging of the cached
    // snapshot to the same one-minute interval as the visible health refresh.
    minute: u64,
    days: u16,
    devices: BTreeMap<String, u64>,
}

pub struct Cached {
    query: Query,
    analyses: BTreeMap<String, trends::Analysis>,
}

#[tauri::command]
pub async fn battery_health(app: AppHandle, examples: bool) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if examples {
            Ok(example(crate::now()))
        } else {
            read(&app)
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

fn read(app: &AppHandle) -> Result<View, String> {
    let state = app.state::<Shared>();
    #[cfg(windows)]
    let internal = battery::windows::scan();
    #[cfg(target_os = "linux")]
    let internal = state.model.lock().unwrap().internal_batteries.clone();
    let now = crate::now();
    let (batteries, peers, path, query, history_enabled, history_available) = {
        let model = state.model.lock().unwrap();
        let batteries: Vec<_> = internal
            .batteries
            .into_iter()
            .map(|reading| {
                let metadata = model
                    .settings
                    .devices
                    .get(&reading.id)
                    .map(|value| value.battery.clone())
                    .unwrap_or(Metadata {
                        power: battery::PowerSource::Integrated,
                        ..Metadata::default()
                    });
                reading.health(now, model.settings.poll_devices_secs + 45, metadata)
            })
            .collect();
        let readings: BTreeMap<_, _> = model
            .readings()
            .into_iter()
            .map(|d| (d.id.clone(), d))
            .collect();
        let mut devices = BTreeMap::new();
        let mut known = model.known_devices.clone();
        known.extend(model.settings.manual_devices.iter().map(|(id, manual)| {
            (
                id.clone(),
                domain::KnownDevice {
                    id: id.clone(),
                    name: manual.name.clone(),
                    category: manual.category.clone(),
                },
            )
        }));
        let peers: Vec<_> = known
            .values()
            .filter_map(|known| {
                let options = model.settings.devices.get(&known.id);
                if !model.settings.tracks(&known.id)
                    || options.is_some_and(|option| option.hidden)
                    || batteries.iter().any(|battery| battery.id == known.id)
                {
                    return None;
                }
                let metadata = options
                    .map(|option| option.battery.clone())
                    .unwrap_or_default();
                let name = options
                    .filter(|option| !option.alias.is_empty())
                    .map(|option| &option.alias)
                    .unwrap_or(&known.name)
                    .clone();
                let reading = readings.get(&known.id);
                let manual = model.settings.manual_devices.get(&known.id);
                let current = reading.filter(|device| domain::recent(device, &model.settings, now));
                if manual.is_none() {
                    devices.insert(known.id.clone(), metadata.baseline_since());
                }
                let peer = Peripheral {
                    id: known.id.clone(),
                    name,
                    category: known.category.clone(),
                    charge: manual
                        .map(|value| Level::Percent(value.percent))
                        .or_else(|| current.map(|device| device.level.clone()))
                        .unwrap_or(Level::Unknown),
                    charging: current.is_some_and(|device| device.charging),
                    stale: manual.is_none()
                        && (current.is_none()
                            || current.is_some_and(|d| d.level == Level::Unknown)),
                    manual: manual.is_some(),
                    metadata,
                    trends: trends::Summary::default(),
                    recommendations: Vec::new(),
                };
                Some((peer, current.cloned()))
            })
            .collect();
        let query = Query {
            revision: model.history.as_ref().map_or(0, History::health_revision),
            minute: now / 60,
            days: model.settings.retention,
            devices,
        };
        (
            batteries,
            peers,
            model.dir.join("history.sqlite3"),
            query,
            model.settings.history,
            model.history.is_some(),
        )
    };
    let data = if history_available {
        summarize(&state, &path, query, peers, now)?
    } else {
        peers.into_iter().map(|(peer, _)| peer).collect()
    };
    let mut peripherals = data;
    for peer in &mut peripherals {
        peer.recommend();
    }
    peripherals.sort_by(|left, right| left.name.to_lowercase().cmp(&right.name.to_lowercase()));
    Ok(View {
        batteries,
        peripherals,
        incomplete: internal.incomplete,
        history_enabled,
        history_available,
    })
}

fn summarize(
    state: &Shared,
    path: &Path,
    query: Query,
    peers: Vec<(Peripheral, Option<Device>)>,
    now: u64,
) -> Result<Vec<Peripheral>, String> {
    let mut cache = state.health_cache.lock().unwrap();
    if cache.as_ref().is_none_or(|current| current.query != query) {
        let reader = History::open_reader(path)?;
        let since = now.saturating_sub(u64::from(query.days) * 86400);
        let analyses = reader.health_analyses(&query.devices, since, now)?;
        *cache = Some(Cached { query, analyses });
    }
    let Cached { query, analyses } = cache.as_ref().unwrap();
    // A read overlapping erasure must not return the previous snapshot to the panel.
    let current_erase_epoch = state
        .model
        .lock()
        .unwrap()
        .history
        .as_ref()
        .map_or(0, History::health_erase_epoch);
    if current_erase_epoch > query.revision {
        *cache = None;
        return Err("El historial cambió. Vuelve a consultar la salud de batería.".into());
    }
    Ok(peers
        .into_iter()
        .map(|(mut peer, reading)| {
            if let Some(analysis) = analyses.get(&peer.id) {
                let compatible = reading.as_ref().and_then(|device| match device.level {
                    Level::Tier(_) => Some((device.source.as_str(), true)),
                    Level::Percent(_) => Some((device.source.as_str(), false)),
                    _ => None,
                });
                peer.trends = analysis.clone().summarize(compatible);
            }
            peer
        })
        .collect())
}

fn example(now: u64) -> View {
    let batteries = [(92, 186), (64, 594)]
        .into_iter()
        .map(|(health, cycles)| {
            InternalReading {
                id: format!("example:internal:{health}"),
                charge: Some(if health == 92 { 85.0 } else { 52.0 }),
                design_mwh: Some(60_000.0),
                full_mwh: Some(600.0 * f64::from(health)),
                cycles: Some(cycles),
                state: ChargeState::Discharging,
                time_to_empty: Some(if health == 92 { 23700 } else { 9600 }),
                at: Some(now),
            }
            .health(
                now,
                65,
                Metadata {
                    power: battery::PowerSource::Integrated,
                    ..Metadata::default()
                },
            )
        })
        .collect();
    let peripherals = [
        (
            "headset",
            "Logitech G733",
            Level::Percent(71),
            &[110, 105, 109, 108, 112, 110, 81, 80, 79, 82, 80, 45][..],
        ),
        (
            "controller",
            "Mando Xbox",
            Level::Tier(2),
            &[420, 416, 430, 423, 425, 418, 418, 424, 414, 424, 428, 421],
        ),
        ("mouse", "Ratón Bluetooth", Level::Percent(64), &[180]),
        ("keyboard", "Teclado inalámbrico", Level::Unknown, &[]),
    ]
    .into_iter()
    .map(|(category, name, charge, durations)| {
        let tier = matches!(charge, Level::Tier(_));
        let kind = if tier { "tier" } else { "percent" };
        let levels = if tier { [3, 2, 1, 0] } else { [82, 80, 70, 60] };
        let mut analysis = trends::Analysis::default();
        for (index, minutes) in durations.iter().enumerate() {
            let at = now.saturating_sub((durations.len() - index) as u64 * 86400);
            let seconds = minutes * 60;
            for (start, end, level) in [
                (at, at + 30, levels[0]),
                (at + 60, at + 30 + seconds / 2, levels[1]),
                (at + 60 + seconds / 2, at + 30 + seconds, levels[2]),
                (at + 60 + seconds, at + 90 + seconds, levels[3]),
            ] {
                analysis.read(
                    trends::Reading {
                        source: "example",
                        kind,
                        session: index as i64,
                        at: start,
                        until: end,
                        level,
                        charging: false,
                    },
                    0,
                    now,
                );
            }
        }
        if category == "headset" {
            let at = now.saturating_sub(3600);
            analysis.read(
                trends::Reading {
                    source: "example",
                    kind,
                    session: 25,
                    at,
                    until: at,
                    level: 100,
                    charging: true,
                },
                0,
                now,
            );
        }
        let mut peer = Peripheral {
            id: format!("example:{category}"),
            name: name.into(),
            category: category.into(),
            charge,
            charging: false,
            stale: category == "keyboard",
            manual: false,
            metadata: Metadata::default(),
            trends: analysis.summarize(None),
            recommendations: Vec::new(),
        };
        peer.recommend();
        peer
    })
    .collect();
    View {
        batteries,
        peripherals,
        incomplete: false,
        history_enabled: true,
        history_available: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn examples_cover_multiple_internal_batteries_and_discrete_and_incomplete_peripherals() {
        let view = example(3_000_000);
        assert_eq!(view.batteries.len(), 2);
        assert_eq!(view.batteries[0].condition, Some("good"));
        assert_eq!(view.batteries[1].condition, Some("reduced"));
        assert_eq!(
            view.peripherals[0].trends.direction,
            trends::Direction::Down
        );
        assert!(view.peripherals[1].trends.tier);
        assert!(matches!(view.peripherals[1].charge, Level::Tier(2)));
        assert_eq!(
            view.peripherals[2].trends.confidence,
            trends::Confidence::Low
        );
        assert_eq!(
            view.peripherals[3].trends.confidence,
            trends::Confidence::None
        );
        assert!(battery::InternalScan::default().batteries.is_empty());
    }
}

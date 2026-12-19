#[cfg(any(dev, test))]
use crate::battery::{ChargeState, InternalReading};
use crate::{
    battery::{trends, InternalHealth, Metadata, Peripheral, PowerSource},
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
    system_charge: Option<u8>,
    peripherals: Vec<Peripheral>,
    incomplete: bool,
    history_enabled: bool,
    history_available: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct Version {
    changed: u64,
    after: u64,
    days: u16,
}

struct Query {
    revision: u64,
    days: u16,
    devices: BTreeMap<String, Version>,
}

const RETENTION_STEP: u64 = 3600;
const DAY: u64 = 86400;

impl Query {
    fn cutoff(&self, now: u64) -> u64 {
        // Round up to the hour so no expired row can survive in a cache hit.
        now.saturating_sub(u64::from(self.days) * DAY)
            .div_ceil(RETENTION_STEP)
            * RETENTION_STEP
    }
}

struct Entry {
    version: Version,
    expires: u64,
    analysis: trends::Analysis,
}

impl Entry {
    fn new(version: Version, analysis: trends::Analysis) -> Self {
        let expires = analysis.first_seen().map_or(u64::MAX, |at| {
            at / RETENTION_STEP * RETENTION_STEP + u64::from(version.days) * DAY + 1
        });
        Self {
            version,
            expires,
            analysis,
        }
    }

    fn current(&self, version: Version, now: u64) -> bool {
        self.version == version && now < self.expires
    }
}

#[derive(Default)]
pub struct Cached {
    entries: BTreeMap<String, Entry>,
}

impl Cached {
    fn refresh(
        &mut self,
        query: &Query,
        now: u64,
        load: impl FnOnce(
            &BTreeMap<String, u64>,
            u64,
        ) -> Result<BTreeMap<String, trends::Analysis>, String>,
    ) -> Result<(), String> {
        self.entries.retain(|id, _| query.devices.contains_key(id));
        let missing: BTreeMap<_, _> = query
            .devices
            .iter()
            .filter(|(id, version)| {
                self.entries
                    .get(*id)
                    .is_none_or(|entry| !entry.current(**version, now))
            })
            .map(|(id, version)| (id.clone(), version.after))
            .collect();
        if !missing.is_empty() {
            let analyses = load(&missing, query.cutoff(now))?;
            self.entries
                .extend(analyses.into_iter().map(|(id, analysis)| {
                    let entry = Entry::new(query.devices[&id], analysis);
                    (id, entry)
                }));
        }
        Ok(())
    }
}

#[tauri::command]
pub async fn battery_health(app: AppHandle, examples: bool) -> Result<View, String> {
    tauri::async_runtime::spawn_blocking(move || {
        if examples {
            #[cfg(dev)]
            {
                Ok(example(crate::now()))
            }
            #[cfg(not(dev))]
            {
                Err("Los ejemplos de salud están disponibles en modo de desarrollo.".into())
            }
        } else {
            read(&app)
        }
    })
    .await
    .map_err(|error| error.to_string())?
}

fn read(app: &AppHandle) -> Result<View, String> {
    let state = app.state::<Shared>();
    let now = crate::now();
    let (
        batteries,
        system_charge,
        incomplete,
        peers,
        path,
        query,
        history_enabled,
        history_available,
    ) = {
        let model = state.model.lock().unwrap();
        let internal = &model.internal_batteries;
        let system_charge = internal.system_percent(now, model.settings.poll_devices_secs + 45);
        let batteries: Vec<_> = internal
            .batteries
            .iter()
            .cloned()
            .map(|reading| {
                let metadata = model
                    .settings
                    .devices
                    .get(&reading.id)
                    .map(|value| value.battery.clone())
                    .unwrap_or(Metadata {
                        power: PowerSource::Integrated,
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
                    || known.category == "internal"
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
                    devices.insert(
                        known.id.clone(),
                        Version {
                            changed: model
                                .history
                                .as_ref()
                                .map_or(0, |db| db.health_device_revision(&known.id)),
                            after: metadata.baseline_since(),
                            days: model.settings.retention,
                        },
                    );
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
            days: model.settings.retention,
            devices,
        };
        (
            batteries,
            system_charge,
            internal.incomplete,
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
        system_charge,
        incomplete,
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
    let cached = cache.get_or_insert_with(Cached::default);
    cached.refresh(&query, now, |missing, cutoff| {
        History::open_reader(path)?.health_analyses(missing, cutoff, now)
    })?;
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
            if let Some(entry) = cached.entries.get(&peer.id) {
                let compatible = reading.as_ref().and_then(|device| match device.level {
                    Level::Tier(_) => Some((device.source.as_str(), true)),
                    Level::Percent(_) => Some((device.source.as_str(), false)),
                    _ => None,
                });
                peer.trends = entry.analysis.clone().summarize(compatible);
            }
            peer
        })
        .collect())
}

#[cfg(any(dev, test))]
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
                    power: PowerSource::Integrated,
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
        let levels: &[u8] = if tier {
            &[3, 2, 1, 0]
        } else {
            &[83, 79, 76, 73, 70, 67, 64, 61, 58]
        };
        let mut analysis = trends::Analysis::default();
        for (index, minutes) in durations.iter().enumerate() {
            let at = now.saturating_sub((durations.len() - index) as u64 * 86400);
            let seconds = minutes * 60;
            let interval = seconds / (levels.len() as u64 - 1);
            for (step, &level) in levels.iter().enumerate() {
                let start = at + step as u64 * interval;
                let end = start + interval - 30;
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
                    at: at - 30,
                    until: at - 15,
                    level: 98,
                    charging: true,
                },
                0,
                now,
            );
            analysis.read(
                trends::Reading {
                    source: "example",
                    kind,
                    session: 26,
                    at,
                    until: at,
                    level: 100,
                    charging: false,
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
        system_charge: Some(68),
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
    fn cache_queries_only_devices_whose_history_changed() {
        let version = Version {
            changed: 4,
            after: 0,
            days: 7,
        };
        let mut query = Query {
            revision: 4,
            days: 7,
            devices: BTreeMap::from([("a".into(), version), ("b".into(), version)]),
        };
        let mut cached = Cached::default();
        let fake_load = |missing: &BTreeMap<String, u64>| {
            Ok(missing
                .keys()
                .map(|id| (id.clone(), trends::Analysis::default()))
                .collect())
        };
        cached
            .refresh(&query, 1000, |missing, _| {
                assert_eq!(missing.len(), 2);
                fake_load(missing)
            })
            .unwrap();
        cached
            .refresh(&query, 1180, |_, _| {
                panic!("unchanged device sent to SQLite")
            })
            .unwrap();
        query.revision = 5;
        query.devices.get_mut("a").unwrap().changed = 5;
        cached
            .refresh(&query, 1240, |missing, _| {
                assert_eq!(missing, &BTreeMap::from([("a".into(), 0)]));
                fake_load(missing)
            })
            .unwrap();
        cached
            .refresh(&query, 1600, |_, _| {
                panic!("unchanged device sent to SQLite")
            })
            .unwrap();
    }

    #[test]
    fn cache_reuses_unchanged_observations_and_expires_at_retention_boundary() {
        let version = Version {
            changed: 4,
            after: 0,
            days: 7,
        };
        let mut analysis = trends::Analysis::default();
        analysis.read(
            trends::Reading {
                source: "usb",
                kind: "percent",
                session: 1,
                at: 3700,
                until: 3700,
                level: 80,
                charging: false,
            },
            0,
            3700,
        );
        let entry = Entry::new(version, analysis);
        let expires = 7 * DAY + 3601;
        assert!(entry.current(version, expires - 1));
        assert!(!entry.current(version, expires));
        assert!(!entry.current(
            Version {
                changed: 5,
                ..version
            },
            expires - 1
        ));
        assert!(!entry.current(
            Version {
                after: 10,
                ..version
            },
            expires - 1
        ));
        for now in [expires - 1, expires, expires + 1] {
            let query = Query {
                revision: 1,
                days: 7,
                devices: BTreeMap::new(),
            };
            assert_eq!(3700 >= query.cutoff(now), entry.current(version, now));
        }
    }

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
        assert!(crate::battery::InternalScan::default().batteries.is_empty());
    }
}

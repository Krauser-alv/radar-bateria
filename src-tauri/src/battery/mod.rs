pub mod trends;
#[cfg(windows)]
pub mod windows;

use crate::domain::Level;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum PowerSource {
    #[default]
    Unknown,
    Integrated,
    Alkaline,
    RechargeableCells,
    Removable,
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(default, deny_unknown_fields)]
pub struct Metadata {
    pub power: PowerSource,
    pub purchased: Option<String>,
    pub installed: Option<String>,
    pub cells_changed: Option<String>,
    pub cells_changed_at: Option<u64>,
}

impl Metadata {
    pub fn valid(&self, now: u64) -> bool {
        [&self.purchased, &self.installed, &self.cells_changed]
            .into_iter()
            .flatten()
            .all(|value| date_timestamp(value).is_some_and(|time| time <= now + 86400))
            && self
                .cells_changed_at
                .is_none_or(|time| time > 0 && time <= now)
    }

    pub fn baseline_since(&self) -> u64 {
        // Start on the following UTC day for manual dates. The time of the change is unknown.
        [
            self.installed
                .as_deref()
                .and_then(date_timestamp)
                .map(|t| t + 86400),
            self.cells_changed
                .as_deref()
                .and_then(date_timestamp)
                .map(|t| t + 86400),
            self.cells_changed_at,
        ]
        .into_iter()
        .flatten()
        .max()
        .unwrap_or(0)
    }

    pub fn is_default(&self) -> bool {
        self == &Self::default()
    }
}

fn date_timestamp(value: &str) -> Option<u64> {
    let [year, month, day] = <[&str; 3]>::try_from(value.split('-').collect::<Vec<_>>()).ok()?;
    if year.len() != 4
        || month.len() != 2
        || day.len() != 2
        || !value.bytes().all(|b| b.is_ascii_digit() || b == b'-')
    {
        return None;
    }
    let (year, month, day) = (
        year.parse::<u64>().ok()?,
        month.parse::<usize>().ok()?,
        day.parse::<u64>().ok()?,
    );
    let leap = |y: u64| y % 4 == 0 && (y % 100 != 0 || y % 400 == 0);
    let (year, month) = ((year >= 1970).then_some(year)?, month.checked_sub(1)?);
    let months = [
        31,
        if leap(year) { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if !(1..=*months.get(month)?).contains(&day) {
        return None;
    }
    let last = year - 1;
    let leaps = last / 4 - last / 100 + last / 400;
    let days = (year - 1970) * 365 + leaps - 477 + months[..month].iter().sum::<u64>() + day - 1;
    Some(days * 86400)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ChargeState {
    Unknown,
    Charging,
    Discharging,
    Full,
    Connected,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemCharge {
    pub percent: f64,
    pub state: ChargeState,
    pub at: Option<u64>,
}

impl SystemCharge {
    pub fn current(&self, now: u64, freshness: u64) -> Option<u8> {
        (fresh(self.at, now, freshness) && (0.0..=100.0).contains(&self.percent))
            .then(|| self.percent.round() as u8)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InternalScan {
    pub batteries: Vec<InternalReading>,
    pub system: Option<SystemCharge>,
    pub incomplete: bool,
}

impl InternalScan {
    pub fn same_display(&self, other: &Self, now: u64, freshness: u64) -> bool {
        self.incomplete == other.incomplete
            && self.system_percent(now, freshness) == other.system_percent(now, freshness)
            && self.batteries.len() == other.batteries.len()
            && self.batteries.iter().zip(&other.batteries).all(|(a, b)| {
                // A timestamp-only confirmation can renew stale data, but does not
                // invalidate a view that already displays the same current reading.
                let mut a = a.clone();
                let mut b = b.clone();
                a.at = fresh(a.at, now, freshness).then_some(1);
                b.at = fresh(b.at, now, freshness).then_some(1);
                a == b
            })
    }

    pub fn system_percent(&self, now: u64, freshness: u64) -> Option<u8> {
        let system = self.system.as_ref()?;
        system.current(now, freshness).or_else(|| {
            // Some UPower versions only timestamp changes to the composite.
            // Confirm it using all current pack readings without retimestamping it.
            (!self.incomplete
                && !self.batteries.is_empty()
                && self.batteries.iter().all(|b| fresh(b.at, now, freshness))
                && (0.0..=100.0).contains(&system.percent))
            .then(|| system.percent.round() as u8)
        })
    }
}

fn fresh(at: Option<u64>, now: u64, freshness: u64) -> bool {
    at.is_some_and(|at| at > 0 && at <= now && now - at <= freshness)
}

#[derive(Clone, Debug, PartialEq)]
pub struct InternalReading {
    pub id: String,
    pub charge: Option<f64>,
    pub design_mwh: Option<f64>,
    pub full_mwh: Option<f64>,
    pub cycles: Option<u32>,
    pub state: ChargeState,
    pub time_to_empty: Option<u64>,
    pub at: Option<u64>,
}

#[derive(Serialize)]
pub struct InternalHealth {
    pub id: String,
    pub charge: Option<f64>,
    pub design_mwh: Option<f64>,
    pub full_mwh: Option<f64>,
    pub health: Option<f64>,
    pub wear: Option<f64>,
    pub cycles: Option<u32>,
    pub state: ChargeState,
    pub runtime_minutes: Option<u64>,
    pub stale: bool,
    pub condition: Option<&'static str>,
    pub recommendation: Option<&'static str>,
    pub metadata: Metadata,
}

impl InternalReading {
    pub fn device(&self, slot: usize, now: u64, freshness: u64) -> crate::domain::Device {
        let level = self
            .charge
            .filter(|p| (0.0..=100.0).contains(p) && fresh(self.at, now, freshness))
            .map_or(Level::Unknown, |p| Level::Percent(p.round() as u8));
        crate::domain::Device {
            id: self.id.clone(),
            name: format!("Batería interna {}", slot + 1),
            category: "internal".into(),
            source: "internal".into(),
            connection: "system".into(),
            level,
            charging: self.state == ChargeState::Charging,
            at: self.at.unwrap_or_default(),
        }
    }

    pub fn health(self, now: u64, freshness: u64, metadata: Metadata) -> InternalHealth {
        let design_mwh = capacity(self.design_mwh);
        let full_mwh = capacity(self.full_mwh);
        // Reject incompatible units and retain tolerances slightly above 100%.
        let health = design_mwh
            .zip(full_mwh)
            .map(|(design, full)| full / design * 100.0)
            .filter(|value| *value > 0.0 && *value <= 150.0);
        let stale = !fresh(self.at, now, freshness);
        let condition = health.map(|value| match value {
            n if n >= 90.0 => "good",
            n if n >= 80.0 => "moderate",
            _ => "reduced",
        });
        let runtime_minutes = (!stale && self.state == ChargeState::Discharging)
            .then_some(self.time_to_empty)
            .flatten()
            .filter(|seconds| (1..=7 * 86400).contains(seconds))
            .map(|seconds| seconds.div_ceil(60));
        InternalHealth {
            id: self.id,
            charge: self.charge.filter(|n| !stale && (0.0..=100.0).contains(n)),
            design_mwh,
            full_mwh,
            health,
            wear: health.map(|n| (100.0 - n).max(0.0)),
            cycles: self.cycles,
            state: if stale {
                ChargeState::Unknown
            } else {
                self.state
            },
            runtime_minutes,
            stale,
            condition,
            recommendation: if stale {
                Some("stale")
            } else if condition == Some("reduced") {
                Some("manufacturer")
            } else {
                None
            },
            metadata,
        }
    }
}

fn capacity(value: Option<f64>) -> Option<f64> {
    value.filter(|n| n.is_finite() && *n >= 1.0)
}

#[derive(Clone, Debug, Serialize)]
pub struct Peripheral {
    pub source: Option<String>,
    pub id: String,
    pub name: String,
    pub category: String,
    pub charge: Level,
    pub charging: bool,
    pub stale: bool,
    pub manual: bool,
    pub receiver_waiting: bool,
    pub metadata: Metadata,
    pub trends: trends::Summary,
    pub recommendations: Vec<&'static str>,
}

impl Peripheral {
    pub fn recommend(&mut self) {
        use trends::{Confidence, Direction};
        if self.stale {
            self.recommendations.push("stale");
        }
        if self.manual
            || matches!(
                self.trends.confidence,
                Confidence::None | Confidence::Collecting | Confidence::Low
            )
        {
            self.recommendations
                .push(if self.manual { "manual" } else { "more_data" });
            return;
        }
        if self.trends.anomaly && !self.stale {
            self.recommendations.push("drain");
        }
        match self.trends.direction {
            Direction::Down => {
                self.recommendations.push("decline");
                if self.trends.tier
                    && self.trends.ordinal_band.is_none()
                    && self.trends.confidence == Confidence::High
                    && self
                        .trends
                        .change_percent
                        .is_some_and(|change| change <= -30.0)
                    && self.metadata.power == PowerSource::Alkaline
                    && !self.stale
                {
                    self.recommendations.push("try_cells");
                }
            }
            Direction::Stable if !self.trends.anomaly => self.recommendations.push("stable"),
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn report(design: Option<f64>, full: Option<f64>) -> InternalHealth {
        InternalReading {
            id: "internal:1".into(),
            charge: Some(85.0),
            design_mwh: design,
            full_mwh: full,
            cycles: None,
            state: ChargeState::Discharging,
            time_to_empty: Some(3600),
            at: Some(100),
        }
        .health(120, 65, Metadata::default())
    }

    #[test]
    fn physical_capacity_cases_and_unknown_cycles() {
        assert_eq!(report(Some(60000.0), Some(60000.0)).health, Some(100.0));
        let degraded = report(Some(60000.0), Some(36000.0));
        assert_eq!((degraded.health, degraded.wear), (Some(60.0), Some(40.0)));
        assert_eq!(degraded.recommendation, Some("manufacturer"));
        let above = report(Some(60000.0), Some(63000.0));
        assert_eq!((above.health, above.wear), (Some(105.0), Some(0.0)));
        for design in [None, Some(0.0), Some(f64::NAN), Some(45.0)] {
            assert_eq!(report(design, Some(60000.0)).health, None);
        }
        assert_eq!(report(Some(60000.0), Some(0.0)).health, None);
        assert_eq!(above.cycles, None);
    }

    #[test]
    fn dates_validate_and_changes_set_a_cutoff() {
        assert_eq!(date_timestamp("1970-01-01"), Some(0));
        assert_eq!(date_timestamp("2000-02-29"), Some(951782400));
        assert!(date_timestamp("2026-02-29").is_none());
        assert!(date_timestamp("2026-00-19").is_none());
        assert!(date_timestamp("2026-01-+1").is_none());
        let metadata = Metadata {
            installed: Some("2000-02-29".into()),
            cells_changed_at: Some(951900000),
            ..Metadata::default()
        };
        assert_eq!(metadata.baseline_since(), 951900000);
        assert!(!metadata.valid(951890000));
    }

    #[test]
    fn strong_partial_trend_does_not_suggest_replacing_cells() {
        let trend = trends::Summary {
            direction: trends::Direction::Down,
            confidence: trends::Confidence::High,
            change_percent: Some(-40.0),
            estimated_total_minutes: Some(120),
            ..Default::default()
        };
        let mut reading = Peripheral {
            source: None,
            id: "test".into(),
            name: "Prueba".into(),
            category: "other".into(),
            charge: Level::Percent(55),
            charging: false,
            stale: false,
            manual: false,
            receiver_waiting: false,
            metadata: Metadata {
                power: PowerSource::Alkaline,
                ..Default::default()
            },
            trends: trend,
            recommendations: Vec::new(),
        };
        reading.recommend();
        assert_eq!(reading.recommendations, ["decline"]);
    }

    #[test]
    fn insufficient_history_never_suggests_cells() {
        let mut reading = Peripheral {
            source: None,
            id: "1".into(),
            name: "Prueba".into(),
            category: "other".into(),
            charge: Level::Tier(1),
            charging: false,
            stale: false,
            manual: false,
            receiver_waiting: false,
            metadata: Metadata {
                power: PowerSource::Alkaline,
                ..Metadata::default()
            },
            trends: trends::Summary::default(),
            recommendations: Vec::new(),
        };
        reading.recommend();
        assert_eq!(reading.recommendations, ["more_data"]);
    }
}

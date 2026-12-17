use serde::Serialize;
use std::collections::VecDeque;

// A gap beyond the recorder's continuity window is never counted as discharge.
pub const MAX_GAP: u64 = 65;
const WINDOW: usize = 6;
const SPARKLINE: usize = 12;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Confidence {
    #[default]
    None,
    Collecting,
    Low,
    Medium,
    High,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Direction {
    #[default]
    Unknown,
    Stable,
    Up,
    Down,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct Summary {
    pub tier: bool,
    pub typical_minutes: Option<u64>,
    pub baseline_minutes: Option<u64>,
    pub recent_minutes: Option<u64>,
    pub change_percent: Option<f64>,
    pub observed_seconds: u64,
    pub valid_sessions: usize,
    pub confidence: Confidence,
    pub direction: Direction,
    pub first_seen: Option<u64>,
    pub last_full: Option<u64>,
    pub anomaly: bool,
    pub chart: Vec<u64>,
}

pub struct Reading<'a> {
    pub source: &'a str,
    pub kind: &'a str,
    pub session: i64,
    pub at: u64,
    pub until: u64,
    pub level: u8,
    pub charging: bool,
}

#[derive(Clone, Copy)]
struct Previous {
    session: i64,
    level: u8,
    until: u64,
    charging: bool,
}

#[derive(Clone, Default)]
pub struct Analysis {
    source: String,
    tier: bool,
    previous: Option<Previous>,
    elapsed: Option<u64>,
    first_seen: Option<u64>,
    last_full: Option<u64>,
    has_data: bool,
    count: usize,
    observed: u64,
    early: Vec<u64>,
    recent: VecDeque<u64>,
}

impl Analysis {
    pub fn read(&mut self, row: Reading<'_>, since: u64, now: u64) {
        let tier = row.kind == "tier";
        if !(tier && row.level <= 3 || row.kind == "percent" && row.level <= 100)
            || row.source.is_empty()
            || row.at > row.until
            || row.until > now
        {
            self.previous = None;
            self.elapsed = None;
            return;
        }
        self.first_seen.get_or_insert(row.at);
        if row.at < since {
            return;
        }
        if self.source != row.source || self.tier != tier {
            let first_seen = self.first_seen;
            *self = Self {
                first_seen,
                source: row.source.into(),
                tier,
                ..Self::default()
            };
        }
        self.has_data = true;
        if row.charging && !tier && row.level == 100 {
            self.last_full = Some(row.at);
        }
        let previous = self.previous.replace(Previous {
            session: row.session,
            level: row.level,
            until: row.until,
            charging: row.charging,
        });
        let continuous = previous.filter(|p| {
            !p.charging
                && !row.charging
                && p.session == row.session
                && p.level > row.level
                && row.at >= p.until
                && row.at - p.until <= MAX_GAP
        });
        if continuous.is_none() {
            self.elapsed = None;
            return;
        }
        let (start, finish) = if tier { (2, 0) } else { (80, 60) };
        let previous = continuous.unwrap();
        // Exact transitions keep the initial and recent samples comparable. A tier stays ordinal.
        if row.level == start {
            self.elapsed = Some(0);
        } else if row.level >= finish {
            if let Some(elapsed) = &mut self.elapsed {
                *elapsed += row.at - previous.until;
                if row.level == finish {
                    let elapsed = *elapsed;
                    self.elapsed = None;
                    if elapsed >= MAX_GAP {
                        self.record(elapsed);
                    }
                    return;
                }
            }
        } else {
            self.elapsed = None;
        }
        if let Some(elapsed) = &mut self.elapsed {
            // A long plateau is measurable discharge time only with continuous observations
            // and a subsequent drop. Reject unusually long plateaus as likely idle/mixed use.
            let duration = row.until - row.at;
            let plateau_limit = if tier { 24 * 3600 } else { 2 * 3600 };
            if duration > plateau_limit {
                self.elapsed = None;
            } else {
                *elapsed += duration;
            }
        }
    }

    fn record(&mut self, seconds: u64) {
        self.count += 1;
        self.observed += seconds;
        if self.early.len() < WINDOW {
            self.early.push(seconds);
        }
        if self.recent.len() == SPARKLINE {
            self.recent.pop_front();
        }
        self.recent.push_back(seconds);
    }

    pub fn summarize(self, current_source: Option<(&str, bool)>) -> Summary {
        let mut summary = Summary {
            first_seen: self.first_seen,
            ..Summary::default()
        };
        if current_source.is_some_and(|(source, tier)| source != self.source || tier != self.tier) {
            summary.tier = current_source.is_some_and(|(_, tier)| tier);
            return summary;
        }
        summary.tier = self.tier;
        summary.last_full = self.last_full;
        summary.observed_seconds = self.observed;
        summary.valid_sessions = self.count;
        summary.confidence = match self.count {
            0 if !self.has_data => Confidence::None,
            0 => Confidence::Collecting,
            1..=5 => Confidence::Low,
            _ => Confidence::Medium,
        };
        let recent: Vec<_> = self.recent.iter().copied().collect();
        summary.chart = recent.iter().map(|seconds| seconds.div_ceil(60)).collect();
        summary.typical_minutes =
            (recent.len() >= 3).then(|| (robust(&recent).0 / 60.0).round() as u64);
        // Never overlap baseline and recent samples. High confidence requires six samples
        // per window, with no more than one outlier and <=20% relative median deviation.
        if self.count < 6 {
            return summary;
        }
        let width = (self.count / 2).min(WINDOW);
        let early = robust(&self.early[..width]);
        let current = robust(&recent[recent.len() - width..]);
        if !early.2 || !current.2 {
            summary.confidence = Confidence::Low;
            return summary;
        }
        if width == WINDOW && early.1 <= 0.20 && current.1 <= 0.20 {
            summary.confidence = Confidence::High;
        }
        let change = (current.0 / early.0 - 1.0) * 100.0;
        summary.baseline_minutes = Some((early.0 / 60.0).round() as u64);
        summary.recent_minutes = Some((current.0 / 60.0).round() as u64);
        summary.change_percent = Some(change);
        let sustained = recent
            .iter()
            .rev()
            .take(width)
            .filter(|&&value| (value as f64) < early.0 * 0.85)
            .count();
        summary.direction = if change <= -15.0 && sustained * 3 >= width * 2 {
            Direction::Down
        } else if change >= 15.0 {
            Direction::Up
        } else if change.abs() < 15.0 {
            Direction::Stable
        } else {
            Direction::Unknown
        };
        // One unusually short latest discharge relative to previously recent sessions.
        let previous_recent = &recent[recent.len().saturating_sub(WINDOW + 1)..recent.len() - 1];
        let previous = robust(previous_recent);
        summary.anomaly = previous.2
            && previous.1 <= 0.20
            && (*recent.last().unwrap() as f64) <= previous.0 * 0.60;
        summary
    }
}

// Medians tolerate one atypical discharge in either window. MAD measures consistency
// without letting the same unusual session steer the typical duration or reference.
fn robust(values: &[u64]) -> (f64, f64, bool) {
    let values: Vec<_> = values.iter().map(|value| *value as f64).collect();
    let center = median(values.clone());
    let deviations: Vec<_> = values.iter().map(|value| (value - center).abs()).collect();
    let mad = median(deviations.clone());
    let outliers = deviations
        .iter()
        .filter(|&&delta| delta > (3.0 * mad).max(center * 0.25))
        .count();
    (center, mad / center, outliers <= 1 && mad / center <= 0.35)
}

fn median(mut values: Vec<f64>) -> f64 {
    values.sort_unstable_by(f64::total_cmp);
    (values[(values.len() - 1) / 2] + values[values.len() / 2]) / 2.0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_separate_windows_and_detects_one_anomalous_discharge() {
        let mut analysis = Analysis::default();
        for seconds in [2400; 6].into_iter().chain([1680; 5]).chain([500]) {
            analysis.record(seconds);
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.confidence, Confidence::High);
        assert_eq!(summary.direction, Direction::Down);
        assert_eq!(
            (summary.baseline_minutes, summary.recent_minutes),
            (Some(40), Some(28))
        );
        assert!(summary.anomaly);
    }

    pub(super) fn reading(session: i64, at: u64, until: u64, level: u8) -> Reading<'static> {
        Reading {
            source: "xinput",
            kind: "tier",
            session,
            at,
            until,
            level,
            charging: false,
        }
    }

    #[test]
    fn tiers_require_observed_transitions_and_discard_suspension_and_incomplete_sessions() {
        let mut analysis = Analysis::default();
        for row in [
            reading(1, 100, 150, 3),
            reading(1, 160, 1000, 2),
            reading(1, 2000, 2010, 1),
            reading(2, 2020, 2050, 0),
            reading(3, 3000, 3030, 3),
            reading(3, 3040, 3600, 2),
            reading(3, 3610, 4000, 1),
            reading(3, 4010, 4040, 0),
            reading(4, 5000, 5030, 3),
            reading(4, 5040, 5100, 2),
        ] {
            analysis.read(row, 0, 6000)
        }
        let summary = analysis.summarize(Some(("xinput", true)));
        assert!(summary.tier);
        assert_eq!(summary.valid_sessions, 1);
        assert_eq!(summary.observed_seconds, 970);
        assert_eq!(summary.confidence, Confidence::Low);
        assert!(summary.change_percent.is_none());
    }

    #[test]
    fn replacement_discards_earlier_sessions_and_sources_never_mix() {
        let mut analysis = Analysis::default();
        for row in [
            reading(1, 10, 11, 3),
            reading(1, 12, 200, 2),
            reading(1, 210, 400, 1),
            reading(1, 410, 420, 0),
            reading(2, 500, 510, 3),
        ] {
            analysis.read(row, 450, 520);
        }
        let summary = analysis.summarize(Some(("other", false)));
        assert_eq!(summary.first_seen, Some(10));
        assert_eq!(summary.valid_sessions, 0);
        assert_eq!(summary.confidence, Confidence::None);
    }

    #[test]
    fn large_histories_keep_only_fixed_windows() {
        let mut analysis = Analysis::default();
        for _ in 0..100_000 {
            analysis.record(3600)
        }
        assert_eq!(analysis.early.len(), WINDOW);
        assert_eq!(analysis.recent.len(), SPARKLINE);
        let summary = analysis.summarize(None);
        assert_eq!(summary.valid_sessions, 100_000);
        assert_eq!(summary.direction, Direction::Stable);
    }
}

use serde::Serialize;
use std::collections::VecDeque;

pub const MAX_GAP: u64 = 65;
const WINDOW: usize = 6;
const SPARKLINE: usize = 12;
// Reject long or ambiguous plateaus instead of spreading a drop over their idle time.
// The ordinal reference retains its wider limit because tiers are much coarser.
const MAX_PERCENT_PLATEAU: u64 = 30 * 60;
const MAX_TIER_PLATEAU: u64 = 24 * 3600;
const MAX_PERCENT_DROP: u8 = 15;
const MIN_PARTIAL_SECONDS: u64 = 10 * 60;
const MIN_PARTIAL_POINTS: u8 = 5;
const MIN_RATE_SESSIONS: usize = 3;
const RATE_BANDS: [(u8, u8); 2] = [(90, 50), (55, 20)];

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
    pub estimated_total_minutes: Option<u64>,
    pub observed_segment_minutes: Option<u64>,
    pub reference_sessions: usize,
    pub ordinal_band: Option<(u8, u8)>,
    pub ordinal_minutes: Option<u64>,
    pub rate_per_hour: Option<f64>,
    pub rate_band: Option<(u8, u8)>,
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
    pub recent_charge: Vec<(u64, u8)>,
    pub rate_min_sessions: Option<usize>,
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
    at: u64,
    level: u8,
    until: u64,
    charging: bool,
}

#[derive(Clone, Default)]
struct Samples {
    count: usize,
    observed: u64,
    early: Vec<u64>,
    recent: VecDeque<u64>,
}

impl Samples {
    fn add(&mut self, seconds: u64, observed: u64) {
        self.count += 1;
        self.observed += observed;
        if self.early.len() < WINDOW {
            self.early.push(seconds);
        }
        if self.recent.len() == SPARKLINE {
            self.recent.pop_front();
        }
        self.recent.push_back(seconds);
    }

    fn typical(&self, minimum: usize) -> Option<f64> {
        (self.recent.len() >= minimum)
            .then(|| robust(&self.recent.iter().copied().collect::<Vec<_>>()).0)
    }

    fn typical_rate(&self) -> Option<f64> {
        if self.recent.len() < MIN_RATE_SESSIONS {
            return None;
        }
        let recent: Vec<_> = self.recent.iter().rev().take(WINDOW).copied().collect();
        let (center, _, consistent) = robust(&recent);
        consistent.then_some(center)
    }

    fn summarize(&self, summary: &mut Summary) {
        summary.observed_seconds = self.observed;
        summary.valid_sessions = self.count;
        if self.count > 0 {
            summary.confidence = Confidence::Low;
        }
        let recent: Vec<_> = self.recent.iter().copied().collect();
        summary.chart = recent.iter().map(|seconds| seconds.div_ceil(60)).collect();
        if self.count < 6 {
            return;
        }
        // Distinct reference and recent windows. High confidence requires six samples
        // per window, at most one outlier and <=20% relative median deviation.
        let width = (self.count / 2).min(WINDOW);
        let early = robust(&self.early[..width]);
        let current = robust(&recent[recent.len() - width..]);
        if !early.2 || !current.2 {
            return;
        }
        summary.confidence = if width == WINDOW && early.1 <= 0.20 && current.1 <= 0.20 {
            Confidence::High
        } else {
            Confidence::Medium
        };
        let change = (current.0 / early.0 - 1.0) * 100.0;
        summary.baseline_minutes = Some(minutes(early.0));
        summary.recent_minutes = Some(minutes(current.0));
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
        let previous_recent = &recent[recent.len().saturating_sub(WINDOW + 1)..recent.len() - 1];
        let previous = robust(previous_recent);
        summary.anomaly = previous.2
            && previous.1 <= 0.20
            && (*recent.last().unwrap() as f64) <= previous.0 * 0.60;
    }
}

#[derive(Clone, Copy, Default)]
struct Segment {
    points: u8,
    steps: u8,
    seconds: u64,
}

impl Segment {
    fn representative(self) -> bool {
        self.steps >= 2 && self.points >= MIN_PARTIAL_POINTS && self.seconds >= MIN_PARTIAL_SECONDS
    }
}

#[derive(Clone, Default)]
struct Rate {
    samples: Samples,
    current: Segment,
    best: Segment,
}

impl Rate {
    fn end_segment(&mut self) {
        if self.current.representative() && self.current.points > self.best.points {
            self.best = self.current;
        }
        self.current = Segment::default();
    }

    fn end_session(&mut self) {
        self.end_segment();
        let best = std::mem::take(&mut self.best);
        if best.representative() {
            let full_seconds = best.seconds * 100 / u64::from(best.points);
            self.samples.add(full_seconds, best.seconds);
        }
    }
}

#[derive(Clone, Default)]
pub struct Analysis {
    source: String,
    tier: bool,
    previous: Option<Previous>,
    session: Option<i64>,
    reference_start: Option<u64>,
    ordinal_start: Option<u64>,
    first_seen: Option<u64>,
    last_full: Option<u64>,
    has_data: bool,
    reference: Samples,
    ordinal: [Samples; 2],
    rates: [Rate; RATE_BANDS.len()],
    recent_charge: VecDeque<(u64, u8)>,
}

impl Analysis {
    pub fn first_seen(&self) -> Option<u64> {
        self.first_seen
    }

    pub fn read(&mut self, row: Reading<'_>, since: u64, now: u64) {
        let tier = row.kind == "tier";
        if !(tier && row.level <= 3 || row.kind == "percent" && row.level <= 100)
            || row.source.is_empty()
            || row.at > row.until
            || row.until > now
        {
            self.previous = None;
            self.end_segment();
            return;
        }
        self.first_seen.get_or_insert(row.at);
        if row.at < since {
            return;
        }
        if self.source != row.source || self.tier != tier {
            *self = Self {
                first_seen: self.first_seen,
                source: row.source.into(),
                tier,
                ..Self::default()
            };
        }
        self.has_data = true;
        if self.session != Some(row.session) {
            for rate in &mut self.rates {
                rate.end_session();
            }
            self.session = Some(row.session);
            self.reference_start = None;
            self.ordinal_start = None;
        }
        let previous = self.previous.replace(Previous {
            session: row.session,
            at: row.at,
            level: row.level,
            until: row.until,
            charging: row.charging,
        });
        let adjacent = previous.filter(|p| row.at >= p.until && row.at - p.until <= MAX_GAP);
        if !tier
            && row.level == 100
            && (row.charging || adjacent.is_some_and(|p| p.charging && p.level < 100))
        {
            self.last_full = Some(row.at);
        }
        let continuous = adjacent.filter(|p| {
            !p.charging
                && !row.charging
                && p.session == row.session
                && p.level > row.level
                && p.until - p.at
                    <= if tier {
                        MAX_TIER_PLATEAU
                    } else {
                        MAX_PERCENT_PLATEAU
                    }
                && (tier || p.level - row.level <= MAX_PERCENT_DROP)
        });
        let Some(previous) = continuous else {
            self.end_segment();
            return;
        };
        if self.recent_charge.back() != Some(&(previous.at, previous.level)) {
            self.recent_charge.clear();
            self.recent_charge.push_back((previous.at, previous.level));
        }
        if self.recent_charge.len() == SPARKLINE {
            self.recent_charge.pop_front();
        }
        self.recent_charge.push_back((row.at, row.level));
        if tier {
            // A partial ordinal span needs both transitions around it. An initial
            // reading in a tier does not tell when the device entered that tier.
            if previous.level != row.level + 1 {
                self.end_segment();
                return;
            }
            if let Some(start) = self.ordinal_start.replace(row.at) {
                let elapsed = row.at - start;
                if elapsed >= MAX_GAP && previous.level <= 2 {
                    self.ordinal[usize::from(2 - previous.level)].add(elapsed, elapsed);
                }
            }
            if row.level == 2 {
                self.reference_start = Some(row.at);
            } else if row.level == 0 {
                self.finish_reference(row.at);
            }
            return;
        }

        if previous.level > 80 && row.level <= 80 {
            self.reference_start = Some(crossing(previous, &row, 80));
        }
        if previous.level > 60 && row.level <= 60 {
            self.finish_reference(crossing(previous, &row, 60));
        }
        for (rate, (high, low)) in self.rates.iter_mut().zip(RATE_BANDS) {
            let top = previous.level.min(high);
            let bottom = row.level.max(low);
            if top <= bottom {
                rate.end_segment();
                continue;
            }
            // Work only inside a common charge band per device and source. A segment
            // needs several separate drops. At most one sample per session enters each band.
            // Count plateaus already inside the band. A plateau above the band
            // ends before the interpolated entry and contributes no in-band time.
            let start = if top == previous.level {
                previous.at
            } else {
                crossing(previous, &row, top)
            };
            let end = crossing(previous, &row, bottom);
            rate.current.points += top - bottom;
            rate.current.steps += 1;
            rate.current.seconds += end - start;
        }
    }

    fn end_segment(&mut self) {
        self.reference_start = None;
        self.ordinal_start = None;
        for rate in &mut self.rates {
            rate.end_segment();
        }
    }

    fn finish_reference(&mut self, end: u64) {
        if let Some(start) = self.reference_start.take() {
            let seconds = end.saturating_sub(start);
            if seconds >= MAX_GAP {
                self.reference.add(seconds, seconds);
            }
        }
    }

    pub fn summarize(mut self, current_source: Option<(&str, bool)>) -> Summary {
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
        summary.recent_charge = self.recent_charge.iter().copied().collect();
        if self.has_data {
            summary.confidence = Confidence::Collecting;
        }
        summary.reference_sessions = self.reference.count;
        summary.observed_segment_minutes = self.reference.typical(1).map(minutes);
        if self.tier {
            if self.reference.count < 6 {
                let narrow = self
                    .ordinal
                    .iter()
                    .zip([(2, 1), (1, 0)])
                    .filter(|(samples, _)| {
                        samples.count >= 3 && samples.count > self.reference.count
                    })
                    .max_by_key(|(samples, _)| samples.count);
                if let Some((samples, band)) = narrow {
                    summary.ordinal_band = Some(band);
                    summary.ordinal_minutes = samples.typical(3).map(minutes);
                    samples.summarize(&mut summary);
                    return summary;
                }
            }
            self.reference.summarize(&mut summary);
            return summary;
        }
        let selected = self
            .rates
            .iter_mut()
            .zip(RATE_BANDS)
            .map(|(rate, band)| {
                rate.end_session();
                (&rate.samples, band)
            })
            .filter(|(samples, _)| samples.count > 0)
            .max_by_key(|(samples, _)| samples.count);
        // Fall back to the verified reference when the partial estimator has too few
        // independent sessions. Never compare different bands or elapsed and extrapolated values.
        if let Some((samples, band)) = selected {
            if self.reference.count == 0
                || samples.count >= 6
                || (samples.count >= 3 && self.reference.count < 6)
            {
                summary.rate_band = Some(band);
                summary.rate_min_sessions = Some(MIN_RATE_SESSIONS);
                if let Some(seconds) = samples.typical_rate() {
                    summary.estimated_total_minutes = Some(minutes(seconds));
                    summary.rate_per_hour = Some(360_000.0 / seconds);
                }
                samples.summarize(&mut summary);
                if summary.estimated_total_minutes.is_none() {
                    summary.chart.clear();
                }
                return summary;
            }
        }
        self.reference.summarize(&mut summary);
        summary
    }
}

fn crossing(previous: Previous, row: &Reading<'_>, level: u8) -> u64 {
    // The old level was still observed at `until`. The change can only have
    // occurred between the last old reading and the first new one.
    previous.until
        + (row.at - previous.until) * u64::from(previous.level - level)
            / u64::from(previous.level - row.level)
}

fn minutes(seconds: f64) -> u64 {
    (seconds / 60.0).round() as u64
}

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

    fn tier(session: i64, at: u64, until: u64, level: u8) -> Reading<'static> {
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

    fn percent(session: i64, at: u64, until: u64, level: u8) -> Reading<'static> {
        Reading {
            source: "usb",
            kind: "percent",
            session,
            at,
            until,
            level,
            charging: false,
        }
    }

    #[test]
    fn compares_independent_windows_with_outlier() {
        let mut samples = Samples::default();
        for seconds in [2400; 6].into_iter().chain([1680; 5]).chain([500]) {
            samples.add(seconds, seconds);
        }
        let mut summary = Summary::default();
        samples.summarize(&mut summary);
        assert_eq!(summary.confidence, Confidence::High);
        assert_eq!(summary.direction, Direction::Down);
        assert_eq!(
            (summary.baseline_minutes, summary.recent_minutes),
            (Some(40), Some(28))
        );
        assert!(summary.anomaly);
    }

    #[test]
    fn tiers_are_ordinal_and_require_continuous_observation() {
        let mut analysis = Analysis::default();
        for row in [
            tier(1, 100, 150, 3),
            tier(1, 160, 1000, 2),
            tier(1, 2000, 2010, 1),
            tier(2, 2020, 2050, 0),
            tier(3, 3000, 3030, 3),
            tier(3, 3040, 3600, 2),
            tier(3, 3610, 4000, 1),
            tier(3, 4010, 4040, 0),
            tier(4, 5000, 5030, 3),
            tier(4, 5040, 5100, 2),
        ] {
            analysis.read(row, 0, 6000);
        }
        let summary = analysis.summarize(Some(("xinput", true)));
        assert!(summary.tier);
        assert_eq!(summary.valid_sessions, 1);
        assert_eq!(summary.observed_seconds, 970);
        assert_eq!(summary.observed_segment_minutes, Some(16));
        assert_eq!(summary.confidence, Confidence::Low);
        assert!(summary.estimated_total_minutes.is_none());
        assert!(summary.change_percent.is_none());
    }

    #[test]
    fn ordinal_partials_compare_the_same_step_without_converting_it_to_a_percent() {
        let mut analysis = Analysis::default();
        for session in 1..=6 {
            let at = session as u64 * 2000;
            for row in [
                tier(session, at, at + 570, 3),
                tier(session, at + 600, at + 1170, 2),
                tier(session, at + 1200, at + 1240, 1),
            ] {
                analysis.read(row, 0, 20_000);
            }
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.ordinal_band, Some((2, 1)));
        assert_eq!(summary.ordinal_minutes, Some(10));
        assert_eq!(summary.valid_sessions, 6);
        assert_eq!(summary.reference_sessions, 0);
        assert_eq!(summary.direction, Direction::Stable);
        assert!(summary.estimated_total_minutes.is_none());
        assert!(summary.rate_per_hour.is_none());
    }

    #[test]
    fn detects_both_boundaries_when_device_never_reports_exact_values() {
        let mut analysis = Analysis::default();
        for (i, level) in [84, 79, 73, 66, 59].into_iter().enumerate() {
            let at = 100 + i as u64 * 600;
            analysis.read(percent(1, at, at + 570, level), 0, 10_000);
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.reference_sessions, 1);
        // 80% is crossed at 694 s and 60% at 2495 s, after their respective plateaus.
        assert_eq!(summary.observed_seconds, 1801);
        assert_eq!(summary.observed_segment_minutes, Some(30));
        assert!(summary.estimated_total_minutes.is_none());
    }

    #[test]
    fn crossing_is_bounded_by_the_last_old_and_first_new_reading() {
        for (at, until, next_at, expected) in [
            (0, 1200, 1230, 1215),
            (100, 110, 140, 125),
            (100, 140, 140, 140),
        ] {
            let old = Previous {
                session: 1,
                at,
                until,
                level: 81,
                charging: false,
            };
            let new = percent(1, next_at, next_at, 79);
            assert_eq!(crossing(old, &new, 80), expected);
            assert_eq!(crossing(old, &new, 79), next_at);
        }
    }

    #[test]
    fn exact_reference_levels_include_only_plateaus_after_entry() {
        let mut analysis = Analysis::default();
        for row in [
            percent(1, 0, 1170, 82),
            percent(1, 1200, 1770, 80),
            percent(1, 1800, 2370, 70),
            percent(1, 2400, 2700, 60),
        ] {
            analysis.read(row, 0, 10_000);
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.reference_sessions, 1);
        assert_eq!(summary.observed_seconds, 1200);
        assert_eq!(summary.observed_segment_minutes, Some(20));
    }

    #[test]
    fn clipped_band_rates_preserve_valid_plateaus_and_match_the_total_estimate() {
        for (levels, band, seconds) in [
            (vec![92, 88, 78, 68, 58, 48], (90, 50), 1329),
            (vec![57, 53, 43, 33, 23, 19], (55, 20), 1327),
            (vec![90, 80, 70, 60, 50], (90, 50), 1320),
        ] {
            let mut analysis = Analysis::default();
            for id in 0..3 {
                for (index, &level) in levels.iter().enumerate() {
                    let at = id as u64 * 3000 + index as u64 * 330;
                    analysis.read(percent(id, at, at + 300, level), 0, 12_000);
                }
            }
            let summary = analysis.summarize(None);
            let points = u64::from(band.0 - band.1);
            let total = seconds * 100 / points;
            assert_eq!(summary.rate_band, Some(band));
            assert_eq!(summary.valid_sessions, 3);
            assert_eq!(summary.observed_seconds, 3 * seconds);
            assert_eq!(summary.estimated_total_minutes, Some(minutes(total as f64)));
            assert_eq!(summary.rate_per_hour, Some(360_000.0 / total as f64));
            assert!(
                (summary.rate_per_hour.unwrap() * seconds as f64 / 3600.0 - points as f64).abs()
                    < 0.02
            );
        }
    }

    #[test]
    fn reference_restarts_after_a_long_plateau_or_reconnection() {
        let mut analysis = Analysis::default();
        for row in [
            percent(1, 0, 30, 81),
            percent(1, 60, 1900, 79),
            percent(1, 1930, 1990, 69),
            percent(1, 2020, 2050, 59),
            percent(2, 3000, 3030, 81),
            percent(2, 3060, 3090, 79),
            percent(3, 3120, 3150, 69),
            percent(3, 3180, 3210, 59),
            percent(4, 5000, 5030, 81),
            percent(4, 5060, 5600, 79),
            percent(4, 5630, 6170, 69),
            percent(4, 6200, 6230, 59),
        ] {
            analysis.read(row, 0, 10_000);
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.reference_sessions, 1);
        assert_eq!(summary.observed_seconds, 1152);
    }

    #[test]
    fn independent_partials_estimate_full_runtime_in_one_band_and_find_trend() {
        let mut analysis = Analysis::default();
        for i in 0..12 {
            let step = if i < 6 { 600 } else { 420 };
            let at = 10_000 + i as u64 * 4000;
            for (j, level) in [76, 73, 70].into_iter().enumerate() {
                let time = at + j as u64 * step;
                analysis.read(percent(i, time, time + step - 30, level), 0, 70_000);
            }
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.reference_sessions, 0);
        assert_eq!(summary.valid_sessions, 12);
        assert_eq!(summary.direction, Direction::Down);
        assert_eq!(summary.confidence, Confidence::High);
        assert_eq!(summary.rate_band, Some((90, 50)));
        assert_eq!(summary.observed_seconds, 6 * 1200 + 6 * 840);
        assert_eq!(summary.baseline_minutes, Some(333));
        assert_eq!(summary.recent_minutes, Some(233));
    }

    #[test]
    fn frequently_sleeping_devices_only_count_continuous_representative_segments() {
        let mut analysis = Analysis::default();
        for session in 1..=4 {
            let at = session as u64 * 10_000;
            // Long idle plateau, unreliable single jump, then new uninterrupted samples.
            analysis.read(percent(session, at, at + 3570, 89), 0, 60_000);
            analysis.read(percent(session, at + 3600, at + 3630, 83), 0, 60_000);
            analysis.read(percent(session + 10, at + 5200, at + 5590, 78), 0, 60_000);
            analysis.read(percent(session + 10, at + 5620, at + 6010, 75), 0, 60_000);
            analysis.read(percent(session + 10, at + 6040, at + 6070, 72), 0, 60_000);
            // Reject an invalid/future reading and a disconnection/reconnection.
            analysis.read(percent(session + 10, at + 6200, 61_000, 69), 0, 60_000);
            analysis.read(percent(session + 20, at + 7000, at + 7200, 66), 0, 60_000);
        }
        let summary = analysis.summarize(None);
        assert_eq!(summary.valid_sessions, 4);
        assert_eq!(summary.observed_seconds, 4 * 840);
        assert_eq!(summary.estimated_total_minutes, Some(233));
        assert_eq!(summary.direction, Direction::Unknown);
    }

    #[test]
    fn charges_to_full_even_if_charging_flag_ends_on_new_session() {
        let mut analysis = Analysis::default();
        let mut charging = percent(1, 100, 120, 98);
        charging.charging = true;
        analysis.read(charging, 0, 2000);
        analysis.read(percent(2, 150, 190, 100), 0, 2000);
        analysis.read(percent(3, 1100, 1300, 100), 0, 2000);
        assert_eq!(analysis.clone().summarize(None).last_full, Some(150));
        let mut charging = percent(4, 1350, 1390, 97);
        charging.charging = true;
        analysis.read(charging, 0, 2000);
        analysis.read(percent(5, 1800, 1900, 100), 0, 2000);
        assert_eq!(analysis.summarize(None).last_full, Some(150));
    }

    #[test]
    fn replacement_discards_earlier_sessions_and_sources_never_mix() {
        let mut analysis = Analysis::default();
        for row in [
            tier(1, 10, 11, 3),
            tier(1, 12, 200, 2),
            tier(1, 210, 400, 1),
            tier(1, 410, 420, 0),
            tier(2, 500, 510, 3),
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
        let mut samples = Samples::default();
        for _ in 0..100_000 {
            samples.add(3600, 3600);
        }
        assert_eq!(samples.early.len(), WINDOW);
        assert_eq!(samples.recent.len(), SPARKLINE);
        let mut summary = Summary::default();
        samples.summarize(&mut summary);
        assert_eq!(summary.valid_sessions, 100_000);
        assert_eq!(summary.direction, Direction::Stable);
    }
}

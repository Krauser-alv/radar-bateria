use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Level {
    Tier(u8),
    Percent(u8),
    Wired,
    Unknown,
}
impl Level {
    pub fn valid(&self) -> bool {
        matches!(self, Self::Tier(0..=3) | Self::Percent(0..=100))
    }
    pub fn score(&self) -> u8 {
        match self {
            Self::Tier(n) => [5, 35, 65, 100][usize::from((*n).min(3))],
            Self::Percent(n) => *n,
            _ => 255,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Device {
    pub id: String,
    pub name: String,
    pub category: String,
    pub source: String,
    pub connection: String,
    pub level: Level,
    pub charging: bool,
    pub at: u64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct KnownDevice {
    pub id: String,
    pub name: String,
    pub category: String,
}

impl From<&Device> for KnownDevice {
    fn from(device: &Device) -> Self {
        Self {
            id: device.id.clone(),
            name: device.name.clone(),
            category: device.category.clone(),
        }
    }
}

#[cfg(any(target_os = "linux", test))]
pub fn merge_by_id(mut pads: Vec<Device>, other: &[Device]) -> Vec<Device> {
    let mut seen = BTreeSet::new();
    pads.retain(|d| seen.insert(d.id.clone()));
    for device in other {
        if seen.insert(device.id.clone()) {
            pads.push(device.clone());
        }
    }
    pads
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct DeviceOptions {
    pub alias: String,
    pub icon: String,
    pub threshold: Option<u8>,
    pub hidden: bool,
    pub stale_days: Option<u8>,
    #[serde(skip_serializing_if = "crate::battery::Metadata::is_default")]
    pub battery: crate::battery::Metadata,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualDevice {
    pub name: String,
    pub category: String,
    pub percent: u8,
    pub at: u64,
    #[serde(default)]
    pub mode: BatteryMode,
    #[serde(default)]
    pub automatic_seen: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BatteryMode {
    #[default]
    Fallback,
    Automatic,
    Manual,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HidCalibration {
    pub name: String,
    pub category: String,
    pub usage_page: u16,
    pub usage: u16,
    pub report_id: u8,
    pub offset: usize,
    pub maximum: u16,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Theme {
    pub version: u8,
    pub mode: String,
    pub background: String,
    pub text: String,
    pub accent: String,
    pub good: String,
    pub low: String,
    pub critical: String,
    pub font: String,
    pub radius: u8,
    pub spacing: u8,
}
impl Default for Theme {
    fn default() -> Self {
        Self {
            version: 1,
            mode: "system".into(),
            background: "#34251f".into(),
            text: "#fff4e8".into(),
            accent: "#f4ae96".into(),
            good: "#f4ae96".into(),
            low: "#ffd48a".into(),
            critical: "#ff9da9".into(),
            font: "system".into(),
            radius: 13,
            spacing: 8,
        }
    }
}
impl Theme {
    fn valid(&self) -> bool {
        self.version == 1
            && ["system", "light", "dark", "custom", "contrast"].contains(&self.mode.as_str())
            && ["system", "mono", "serif"].contains(&self.font.as_str())
            && self.radius <= 28
            && (4..=20).contains(&self.spacing)
            && [
                &self.background,
                &self.text,
                &self.accent,
                &self.good,
                &self.low,
                &self.critical,
            ]
            .into_iter()
            .all(|v| {
                v.len() == 7
                    && v.starts_with('#')
                    && v.as_bytes()[1..].iter().all(u8::is_ascii_hexdigit)
            })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum Axis {
    Near(u32),
    Far(u32),
    Free(f64),
}
impl Axis {
    fn valid(&self) -> bool {
        match self {
            Self::Near(n) | Self::Far(n) => *n <= 10000,
            Self::Free(n) => (0.0..=1.0).contains(n),
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq)]
#[serde(default, deny_unknown_fields)]
pub struct Placement {
    pub monitor: String,
    pub x: Axis,
    pub y: Axis,
}
impl Default for Placement {
    fn default() -> Self {
        Self {
            monitor: String::new(),
            x: Axis::Far(16),
            y: Axis::Near(16),
        }
    }
}
impl Placement {
    fn valid(&self) -> bool {
        safe(&self.monitor, 256) && self.x.valid() && self.y.valid()
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Profile {
    pub id: String,
    pub name: String,
    pub style: u8,
    pub size: u8,
    pub opacity: u8,
    pub smart: bool,
    pub alerts: bool,
    pub horizontal: bool,
    pub controllers: bool,
    pub categories: BTreeSet<String>,
    pub excluded: BTreeSet<String>,
    pub detached: BTreeSet<String>,
    pub positions: BTreeMap<String, Placement>,
    pub theme: Theme,
    pub threshold: u8,
    pub tier_threshold: u8,
}
impl Default for Profile {
    fn default() -> Self {
        Self {
            id: "gaming".into(),
            name: "Gaming".into(),
            style: 1,
            size: 100,
            opacity: 50,
            smart: true,
            alerts: true,
            horizontal: false,
            controllers: true,
            categories: BTreeSet::new(),
            excluded: BTreeSet::new(),
            detached: BTreeSet::new(),
            positions: BTreeMap::new(),
            theme: Theme::default(),
            threshold: 20,
            tier_threshold: 1,
        }
    }
}
impl Profile {
    fn valid(&self) -> bool {
        identifier(&self.id)
            && safe(&self.name, 64)
            && !self.name.trim().is_empty()
            && self.style <= 2
            && [80, 100, 125, 150].contains(&self.size)
            && (10..=100).contains(&self.opacity)
            && self.threshold <= 100
            && self.tier_threshold < 4
            && self.theme.valid()
            && self.categories.iter().all(|s| category(s))
            && ids(&self.excluded)
            && ids(&self.detached)
            && self.positions.len() <= 256
            && self
                .positions
                .iter()
                .all(|(id, p)| safe(id, 256) && p.valid())
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Palette {
    #[default]
    #[serde(alias = "emerald")]
    Titanium,
    Blue,
    Violet,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppIcon {
    #[default]
    Bolt,
    Rings,
    Sweep,
    Hex,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Surface {
    #[default]
    Solid,
    Glass,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Appearance {
    pub palette: Palette,
    pub icon: AppIcon,
    pub surface: Surface,
    pub glass_intensity: u8,
    pub hud_glass: bool,
}

impl Default for Appearance {
    fn default() -> Self {
        Self {
            palette: Palette::Titanium,
            icon: AppIcon::Bolt,
            surface: Surface::Solid,
            glass_intensity: 50,
            hud_glass: false,
        }
    }
}

impl Appearance {
    fn legacy() -> Self {
        Self {
            palette: Palette::Violet,
            ..Self::default()
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Navigation {
    #[default]
    Dock,
    Rail,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct Settings {
    #[serde(default = "Appearance::legacy")]
    pub appearance: Appearance,
    pub navigation: Navigation,
    pub rail_expanded: bool,
    pub check_updates: bool,
    pub update_prompt_seen: bool,
    pub language: crate::i18n::Preference,
    pub version: u8,
    pub enabled: bool,
    pub active: String,
    pub profiles: Vec<Profile>,
    pub devices: BTreeMap<String, DeviceOptions>,
    pub tracked: Option<BTreeSet<String>>,
    pub show_internal_batteries: Option<bool>,
    pub manual_devices: BTreeMap<String, ManualDevice>,
    pub calibrated_devices: BTreeMap<String, HidCalibration>,
    pub shortcut: String,
    pub shortcut_enabled: bool,
    pub overlay_game: bool,
    pub startup: bool,
    pub startup_minimized: bool,
    pub compact_cards: bool,
    pub manual_order: bool,
    pub device_order: Vec<String>,
    pub reduce_motion: bool,
    pub software_rendering: bool,
    pub notify_charging: bool,
    pub notify_charged: bool,
    pub notify_stale: bool,
    pub stale_days: u8,
    pub tray_close: bool,
    pub poll_secs: u64,
    pub poll_devices_secs: u64,
    pub bluetooth: bool,
    pub history: bool,
    pub retention: u16,
    pub migrated: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 4,
            appearance: Appearance::default(),
            navigation: Navigation::Dock,
            rail_expanded: false,
            check_updates: true,
            update_prompt_seen: true,
            language: crate::i18n::Preference::default(),
            enabled: true,
            active: "gaming".into(),
            profiles: vec![Profile {
                name: "General".into(),
                controllers: false,
                ..Profile::default()
            }],
            devices: BTreeMap::new(),
            tracked: Some(BTreeSet::new()),
            show_internal_batteries: None,
            manual_devices: BTreeMap::new(),
            calibrated_devices: BTreeMap::new(),
            shortcut: "Ctrl+Alt+B".into(),
            shortcut_enabled: true,
            overlay_game: false,
            startup: false,
            startup_minimized: true,
            compact_cards: false,
            manual_order: false,
            device_order: Vec::new(),
            reduce_motion: false,
            // Missing in pre-1.3 profiles. Explicit choices always win.
            software_rendering: cfg!(windows),
            notify_charging: false,
            notify_charged: false,
            notify_stale: false,
            stale_days: 7,
            tray_close: true,
            poll_secs: 30,
            poll_devices_secs: 30,
            bluetooth: true,
            history: true,
            retention: 0,
            migrated: false,
        }
    }
}
impl Settings {
    pub fn shows_internal(&self, id: &str) -> bool {
        self.show_internal_batteries.unwrap_or_else(|| {
            self.tracked.as_ref().is_some_and(|ids| ids.contains(id))
                || self.tracked.is_none() && self.devices.contains_key(id)
        })
    }

    pub fn validate(&self) -> Result<(), String> {
        let entries: BTreeSet<_> = self.profiles.iter().map(|p| p.id.as_str()).collect();
        let valid = self.version == 4
            && self.appearance.glass_intensity <= 100
            && self.profiles.len() <= 32
            && entries.len() == self.profiles.len()
            && entries.contains("gaming")
            && entries.contains(self.active.as_str())
            && self.profiles.iter().all(Profile::valid)
            && self.devices.len() <= 256
            && self.tracked.as_ref().is_none_or(ids)
            && self.manual_devices.len() <= 256
            && self.manual_devices.iter().all(|(id, device)| {
                safe(id, 256)
                    && safe(&device.name, 100)
                    && !device.name.is_empty()
                    && category(&device.category)
                    && device.percent <= 100
            })
            && self.calibrated_devices.len() <= 32
            && self.calibrated_devices.iter().all(|(id, device)| {
                safe(id, 256)
                    && safe(&device.name, 100)
                    && !device.name.is_empty()
                    && category(&device.category)
                    && device.usage_page >= 0xff00
                    && (1..=127).contains(&device.offset)
                    && (1..=25500).contains(&device.maximum)
            })
            && self.devices.iter().all(|(id, d)| {
                safe(id, 256)
                    && safe(&d.alias, 80)
                    && (d.icon.is_empty() || category(&d.icon))
                    && d.threshold.is_none_or(|n| n <= 100)
                    && d.stale_days.is_none_or(|n| n <= 14)
                    && d.battery.valid(crate::now())
            })
            && (1..=14).contains(&self.stale_days)
            && (2..=60).contains(&self.poll_secs)
            && (10..=60).contains(&self.poll_devices_secs)
            && self.device_order.len() <= 256
            && self.device_order.iter().all(|id| safe(id, 256))
            && (self.retention == 0 || (7..=730).contains(&self.retention))
            && (self.shortcut.is_empty() || shortcut(&self.shortcut).is_some());
        valid
            .then_some(())
            .ok_or_else(|| crate::i18n::tr("native.settings_invalid").into())
    }
    pub fn profile(&self, id: &str) -> &Profile {
        self.profiles
            .iter()
            .find(|p| p.id == id)
            .unwrap_or(&self.profiles[0])
    }

    pub fn tracks(&self, id: &str) -> bool {
        self.tracked
            .as_ref()
            .is_none_or(|tracked| tracked.contains(id))
    }

    #[cfg(windows)]
    pub fn tracks_automatic_devices(&self) -> bool {
        self.tracked.as_ref().is_none_or(|tracked| {
            tracked.iter().any(|id| match self.manual_devices.get(id) {
                Some(manual) => manual.mode != BatteryMode::Manual && !id.starts_with("manual:"),
                None => true,
            })
        })
    }

    pub fn resolve_battery(&self, id: &str, reading: Option<Device>, now: u64) -> Option<Device> {
        let current = reading.filter(|d| d.at <= now && recent(d, self, now));
        let Some(manual) = self.manual_devices.get(id) else {
            return current;
        };
        let use_manual = match manual.mode {
            BatteryMode::Manual => true,
            BatteryMode::Automatic => false,
            BatteryMode::Fallback => {
                !manual.automatic_seen
                    && !current.as_ref().is_some_and(|d| {
                        d.level.valid() || d.level == Level::Wired || d.source == "logitech_g733"
                    })
            }
        };
        if !use_manual {
            return current;
        }
        Some(Device {
            id: id.into(),
            name: current.as_ref().map_or(&manual.name, |d| &d.name).clone(),
            category: current
                .as_ref()
                .map_or(&manual.category, |d| &d.category)
                .clone(),
            source: "manual".into(),
            connection: current.map_or_else(|| "manual".into(), |d| d.connection),
            level: Level::Percent(manual.percent),
            charging: false,
            at: manual.at,
        })
    }

    pub fn uses_automatic(&self, id: &str) -> bool {
        self.manual_devices
            .get(id)
            .is_none_or(|manual| manual.mode != BatteryMode::Manual)
    }

    pub fn active_shortcut(&self) -> &str {
        if self.shortcut_enabled {
            &self.shortcut
        } else {
            ""
        }
    }
}

pub fn shortcut(text: &str) -> Option<(u32, u32)> {
    let mut parts: Vec<_> = text.split('+').map(str::trim).collect();
    let key = parts.pop()?.to_ascii_uppercase();
    let mut mods = 0;
    for modifier in parts {
        let bit = match modifier.to_ascii_lowercase().as_str() {
            "alt" => 1,
            "ctrl" => 2,
            "shift" => 4,
            "win" => 8,
            _ => return None,
        };
        if mods & bit != 0 {
            return None;
        }
        mods |= bit;
    }
    let key = match key.as_bytes() {
        [k @ (b'A'..=b'Z' | b'0'..=b'9')] => u32::from(*k),
        _ => {
            111 + key
                .strip_prefix('F')?
                .parse::<u32>()
                .ok()
                .filter(|n| (1..=12).contains(n))?
        }
    };
    (mods != 0).then_some((mods | 0x4000, key))
}

fn category(s: &str) -> bool {
    ["controller", "mouse", "keyboard", "headset", "other"].contains(&s)
}
fn safe(s: &str, max: usize) -> bool {
    s.chars().count() <= max && !s.chars().any(char::is_control)
}
fn ids(v: &BTreeSet<String>) -> bool {
    v.len() <= 256 && v.iter().all(|s| safe(s, 256))
}
fn identifier(s: &str) -> bool {
    !s.is_empty() && s.len() <= 48 && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-')
}

pub fn selectable(d: &Device, settings: &Settings, now: u64) -> bool {
    d.level.valid() && d.at <= now && recent(d, settings, now) && overlay_candidate(d, settings)
}

pub fn recent(d: &Device, settings: &Settings, now: u64) -> bool {
    let limit = if d.source == "xinput" {
        settings.poll_secs.max(10) + 5
    } else {
        settings.poll_devices_secs + 45
    };
    now.saturating_sub(d.at) <= limit
}

pub fn overlay_candidate(d: &Device, settings: &Settings) -> bool {
    d.source != "manual"
        && settings.uses_automatic(&d.id)
        && settings.tracks(&d.id)
        && !settings
            .devices
            .get(&d.id)
            .is_some_and(|prefs| prefs.hidden)
}

pub fn included(d: &Device, p: &Profile) -> bool {
    !p.excluded.contains(&d.id)
        && (!p.controllers || d.category == "controller")
        && (p.categories.is_empty() || p.categories.contains(&d.category))
}

pub fn is_low(d: &Device, p: &Profile, options: Option<&DeviceOptions>, was_low: bool) -> bool {
    let early = options.and_then(|o| o.threshold);
    !d.charging
        && match d.level {
            Level::Tier(n) => n <= early.unwrap_or(p.tier_threshold).min(3),
            Level::Percent(n) => {
                n <= early
                    .unwrap_or(p.threshold)
                    .saturating_add(if was_low { 4 } else { 0 })
            }
            _ => false,
        }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(windows)]
    #[test]
    fn tray_keeps_monitoring_hardware_and_legacy_tracking() {
        let mut settings = Settings::default();
        assert!(!settings.tracks_automatic_devices());
        let id = "manual:test".to_string();
        settings.tracked = Some(BTreeSet::from([id.clone()]));
        settings.manual_devices.insert(
            id,
            ManualDevice {
                name: "Prueba".into(),
                category: "other".into(),
                percent: 50,
                at: 1,
                mode: BatteryMode::Fallback,
                automatic_seen: false,
            },
        );
        assert!(!settings.tracks_automatic_devices());
        settings.tracked.as_mut().unwrap().insert("xinput:0".into());
        assert!(settings.tracks_automatic_devices());
        settings.tracked = None;
        assert!(settings.tracks_automatic_devices());
    }

    fn peripheral_with_backup() -> (Settings, Device) {
        let mut settings = Settings::default();
        let device = Device {
            id: "usb:receiver".into(),
            name: "Headset".into(),
            category: "headset".into(),
            source: "logitech_g733".into(),
            connection: "usb_receiver".into(),
            level: Level::Percent(78),
            charging: true,
            at: 200,
        };
        settings.tracked = Some(BTreeSet::from([device.id.clone()]));
        settings.manual_devices.insert(
            device.id.clone(),
            serde_json::from_value(serde_json::json!({
                "name": "Saved headset", "category": "headset", "percent":20, "at":100,
            }))
            .unwrap(),
        );
        (settings, device)
    }

    #[test]
    fn valid_hardware_has_priority_over_legacy_manual_backup_even_at_zero() {
        let (mut settings, mut device) = peripheral_with_backup();
        let id = device.id.clone();
        let manual = settings.resolve_battery(&id, None, 200).unwrap();
        assert_eq!(
            (manual.level, manual.source.as_str(), manual.at),
            (Level::Percent(20), "manual", 100)
        );
        assert_eq!(
            settings.resolve_battery(&id, Some(device.clone()), 200),
            Some(device.clone())
        );
        settings.manual_devices.get_mut(&id).unwrap().percent = 50;
        device.level = Level::Percent(0);
        assert_eq!(
            settings.resolve_battery(&id, Some(device.clone()), 200),
            Some(device.clone())
        );
        assert!(selectable(&device, &settings, 200));
    }

    #[test]
    fn unavailable_receiver_and_expired_or_disconnected_hardware_preserve_unknown() {
        let (mut settings, mut device) = peripheral_with_backup();
        let id = device.id.clone();
        device.level = Level::Unknown;
        assert_eq!(
            settings.resolve_battery(&id, Some(device.clone()), 200),
            Some(device.clone())
        );
        settings.manual_devices.get_mut(&id).unwrap().automatic_seen = true;
        assert_eq!(settings.resolve_battery(&id, None, 400), None);
        assert_eq!(
            settings.resolve_battery(&id, Some(device.clone()), 400),
            None
        );
        device.level = Level::Percent(78);
        device.at = 400;
        assert_eq!(
            settings.resolve_battery(&id, Some(device.clone()), 400),
            Some(device)
        );
    }

    #[test]
    fn explicit_manual_mode_and_prior_hardware_survive_restart_without_changing_identity() {
        let (mut settings, device) = peripheral_with_backup();
        let id = device.id.clone();
        let manual = settings.manual_devices.get_mut(&id).unwrap();
        manual.automatic_seen = true;
        manual.mode = BatteryMode::Manual;
        settings.devices.insert(
            id.clone(),
            DeviceOptions {
                alias: "Personal headset".into(),
                hidden: true,
                ..DeviceOptions::default()
            },
        );
        let mut restored: Settings =
            serde_json::from_slice(&serde_json::to_vec(&settings).unwrap()).unwrap();
        restored.validate().unwrap();
        let resolved = restored
            .resolve_battery(&id, Some(device.clone()), 200)
            .unwrap();
        assert_eq!(resolved.id, id);
        assert_eq!(resolved.level, Level::Percent(20));
        assert_eq!(resolved.connection, "usb_receiver");
        assert!(!resolved.charging);
        assert!(restored.devices[&id].hidden);
        assert_eq!(restored.devices[&id].alias, "Personal headset");
        assert!(!selectable(&device, &restored, 200));
        restored.devices.get_mut(&id).unwrap().hidden = false;
        assert!(!selectable(&device, &restored, 200));
        restored.manual_devices.get_mut(&id).unwrap().mode = BatteryMode::Automatic;
        assert!(selectable(&device, &restored, 200));
        assert_eq!(
            restored.resolve_battery(&id, Some(device.clone()), 200),
            Some(device)
        );
        assert_eq!(restored.resolve_battery(&id, None, 200), None);
        assert_eq!(restored.manual_devices[&id].percent, 20);
    }

    #[test]
    fn active_selector_is_independent_of_overlay_preference() {
        let mut s = Settings::default();
        s.tracked = None;
        let now = 100;
        let mut devices: Vec<_> = (0..15)
            .map(|n| Device {
                id: format!("pad:{n}"),
                name: "Xbox".into(),
                category: "controller".into(),
                source: "xinput".into(),
                connection: "wireless".into(),
                level: Level::Tier(0),
                charging: false,
                at: if n < 2 { now } else { 1 },
            })
            .collect();
        s.profiles[0].excluded.insert("pad:0".into());
        let select = |d: &Device| selectable(d, &s, now);
        assert_eq!(devices.iter().filter(|d| select(d)).count(), 2);
        assert_eq!(
            devices
                .iter()
                .filter(|d| select(d) && included(d, &s.profiles[0]))
                .count(),
            1
        );
        devices[0].level = Level::Wired;
        assert!(!select(&devices[0]));
        assert!(overlay_candidate(&devices[0], &s));
        devices[0].level = Level::Tier(2);
        assert!(select(&devices[0]));
        assert!(!included(&devices[0], &s.profiles[0]));
    }
    #[test]
    fn validation_rejects_executable_css_and_unsupported_schema() {
        let mut s = Settings::default();
        assert!(s.validate().is_ok());
        s.profiles[0].theme.background = "url(https://example.invalid)".into();
        assert!(s.validate().is_err());
    }
}

#[cfg(test)]
mod redesign_appearance_matrix {
    use super::*;

    #[test]
    fn settings_json_emerald_roundtrip_to_titanium() {
        let mut original = Settings {
            appearance: Appearance {
                palette: Palette::Titanium,
                icon: AppIcon::Hex,
                surface: Surface::Glass,
                glass_intensity: 77,
                hud_glass: true,
            },
            check_updates: false,
            compact_cards: true,
            poll_secs: 45,
            ..Settings::default()
        };
        original.profiles[0].name = "Custom".into();

        let expected = serde_json::to_value(&original).unwrap();
        assert_eq!(expected["appearance"]["palette"], "titanium");
        let mut legacy = expected.clone();
        legacy["appearance"]["palette"] = serde_json::json!("emerald");

        let migrated: Settings = serde_json::from_value(legacy).unwrap();
        assert_eq!(migrated.appearance.palette, Palette::Titanium);
        assert_eq!(serde_json::to_value(migrated).unwrap(), expected);
    }

    #[test]
    fn appearance_round_trips_without_changing_existing_preferences() {
        let mut original = Settings::default();
        original.check_updates = false;
        assert_eq!(original.appearance.palette, Palette::Titanium);
        let mut old = serde_json::to_value(&original).unwrap();
        old.as_object_mut().unwrap().remove("appearance");
        let migrated: Settings = serde_json::from_value(old.clone()).unwrap();
        assert_eq!(migrated.appearance.palette, Palette::Violet);
        let mut restored = serde_json::to_value(migrated).unwrap();
        restored.as_object_mut().unwrap().remove("appearance");
        assert_eq!(restored, old);
        for palette in [Palette::Titanium, Palette::Blue, Palette::Violet] {
            for icon in [AppIcon::Bolt, AppIcon::Rings, AppIcon::Sweep, AppIcon::Hex] {
                for surface in [Surface::Solid, Surface::Glass] {
                    for hud_glass in [true, false] {
                        for glass_intensity in [0, 1, 50, 99, 100, 101, 255] {
                            original.appearance = Appearance {
                                palette,
                                icon,
                                surface,
                                hud_glass,
                                glass_intensity,
                            };
                            let encoded = serde_json::to_value(&original).unwrap();
                            let decoded: Settings =
                                serde_json::from_value(encoded.clone()).unwrap();
                            assert_eq!(decoded.validate().is_ok(), glass_intensity <= 100);
                            assert_eq!(decoded.appearance, original.appearance);
                            assert_eq!(serde_json::to_value(decoded).unwrap(), encoded);
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod navigation_tests {
    use super::*;
    use crate::i18n::Preference;

    #[test]
    fn prior_settings_default_to_dock_and_preserve_other_preferences() {
        let mut prior = Settings::default();
        prior.appearance.palette = Palette::Blue;
        prior.appearance.icon = AppIcon::Hex;
        prior.appearance.surface = Surface::Glass;
        prior.profiles[0].name = "Trabajo".into();
        prior.profiles[0].size = 125;
        prior.profiles[0].theme.accent = "#123456".into();
        prior.shortcut = "Ctrl+Shift+R".into();
        prior.devices.insert(
            "xinput:0".into(),
            DeviceOptions {
                alias: "Mando".into(),
                hidden: true,
                ..DeviceOptions::default()
            },
        );
        prior.retention = 90;
        prior.language = Preference::En;

        let mut old = serde_json::to_value(&prior).unwrap();
        let fields = old.as_object_mut().unwrap();
        assert!(fields.remove("navigation").is_some());
        assert!(fields.remove("rail_expanded").is_some());
        assert!(fields.remove("software_rendering").is_some());
        assert!(old["appearance"].get("navigation").is_none());

        let decoded: Settings = serde_json::from_value(old.clone()).unwrap();
        decoded.validate().unwrap();
        assert_eq!(decoded.navigation, Navigation::Dock);
        assert!(!decoded.rail_expanded);
        assert_eq!(decoded.software_rendering, cfg!(windows));
        assert_eq!(decoded.appearance, prior.appearance);
        assert_eq!(decoded.profiles[0].name, "Trabajo");
        assert_eq!(decoded.profiles[0].size, 125);
        assert_eq!(decoded.profiles[0].theme.accent, "#123456");
        assert_eq!(decoded.shortcut, "Ctrl+Shift+R");
        assert_eq!(decoded.devices["xinput:0"].alias, "Mando");
        assert!(decoded.devices["xinput:0"].hidden);
        assert_eq!(decoded.retention, 90);
        assert_eq!(decoded.language, Preference::En);
        assert_eq!(
            serde_json::to_value(&decoded.profiles).unwrap(),
            old["profiles"]
        );
        assert_eq!(
            serde_json::to_value(&decoded.devices).unwrap(),
            old["devices"]
        );

        let restored = serde_json::to_value(&decoded).unwrap();
        assert_eq!(restored["navigation"], "dock");
        assert_eq!(restored["rail_expanded"], false);
        assert!(restored["appearance"].get("navigation").is_none());
    }

    #[test]
    fn panel_rendering_preference_round_trips_without_changing_the_theme() {
        assert_eq!(Settings::default().software_rendering, cfg!(windows));
        for software_rendering in [true, false] {
            let settings = Settings {
                software_rendering,
                ..Settings::default()
            };
            let stored = serde_json::to_vec(&settings).unwrap();
            let decoded: Settings = serde_json::from_slice(&stored).unwrap();
            decoded.validate().unwrap();
            assert_eq!(decoded.software_rendering, software_rendering);
            assert_eq!(decoded.appearance, settings.appearance);
        }
    }

    #[test]
    fn navigation_styles_and_expansion_round_trip_and_reject_unknown_values() {
        let base = Settings::default();
        assert_eq!(base.navigation, Navigation::Dock);
        assert!(!base.rail_expanded);
        for (navigation, encoded_name) in [(Navigation::Dock, "dock"), (Navigation::Rail, "rail")] {
            for expanded in [false, true] {
                let mut settings = base.clone();
                settings.navigation = navigation;
                settings.rail_expanded = expanded;
                let encoded = serde_json::to_value(&settings).unwrap();
                assert_eq!(encoded["navigation"], encoded_name);
                assert_eq!(encoded["rail_expanded"], expanded);
                assert!(encoded["appearance"].get("navigation").is_none());
                assert!(encoded["appearance"].get("rail_expanded").is_none());
                let decoded: Settings = serde_json::from_value(encoded.clone()).unwrap();
                decoded.validate().unwrap();
                assert_eq!(decoded.navigation, navigation);
                assert_eq!(decoded.rail_expanded, expanded);
                assert_eq!(serde_json::to_value(decoded).unwrap(), encoded);
            }
        }

        let mut unknown = serde_json::to_value(&base).unwrap();
        unknown["navigation"] = "top".into();
        assert!(serde_json::from_value::<Settings>(unknown).is_err());

        let mut misplaced = serde_json::to_value(&base).unwrap();
        misplaced["appearance"]["navigation"] = "rail".into();
        assert!(serde_json::from_value::<Settings>(misplaced).is_err());

        let mut extra = serde_json::to_value(base).unwrap();
        extra["navigation_style"] = "rail".into();
        assert!(serde_json::from_value::<Settings>(extra).is_err());
    }
}

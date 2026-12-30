use crate::{domain::Settings, native};
use std::{
    fs,
    io::{self, Write},
    path::Path,
};

pub fn load(dir: &Path) -> (Settings, Option<String>) {
    let path = dir.join("settings.json");
    let result = fs::read(&path);
    match result {
        Ok(data) => match parse(&data) {
            Ok(s) => (s, None),
            Err(error) => {
                let backup = dir.join(format!("settings-recovery-{}.json", crate::now()));
                let message = match fs::rename(path, &backup) {
                    Ok(()) => format!(
                        "{error} {} {}.",
                        crate::i18n::text(
                            "Se recuperaron los ajustes iniciales. Copia:",
                            "Default settings were recovered. Backup:"
                        ),
                        backup.file_name().unwrap_or_default().to_string_lossy()
                    ),
                    Err(_) => format!(
                        "{error} {}",
                        crate::i18n::text(
                            "Se recuperaron los ajustes iniciales en memoria.",
                            "Default settings were recovered in memory."
                        )
                    ),
                };
                (Settings::default(), Some(message))
            }
        },
        Err(e) if e.kind() == io::ErrorKind::NotFound => (Settings::default(), None),
        Err(e) => (
            Settings::default(),
            Some(format!(
                "{}: {e}",
                crate::i18n::text(
                    "No se pudo leer la configuración",
                    "Could not read settings"
                )
            )),
        ),
    }
}

pub fn parse(bytes: &[u8]) -> Result<Settings, String> {
    if bytes.len() > 262144 {
        return Err(crate::i18n::tr("native.settings_too_large").into());
    }
    let invalid = || crate::i18n::tr("native.settings_file_invalid").to_string();
    let mut document: serde_json::Value = serde_json::from_slice(bytes).map_err(|_| invalid())?;
    let fields = document.as_object_mut().ok_or_else(invalid)?;
    if fields.get("version").and_then(serde_json::Value::as_u64) == Some(1)
        || !fields.contains_key("version")
    {
        for removed in ["rules", "automation", "fullscreen"] {
            fields.remove(removed);
        }
    }
    if fields
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .unwrap_or(1)
        < 3
    {
        if let Some(profiles) = fields
            .get_mut("profiles")
            .and_then(serde_json::Value::as_array_mut)
        {
            for profile in profiles
                .iter_mut()
                .filter_map(serde_json::Value::as_object_mut)
            {
                profile.insert("style".into(), 1.into());
            }
        }
        fields.insert("version".into(), 3.into());
    }
    fields.entry("tracked").or_insert(serde_json::Value::Null);
    for removed in ["tray_battery", "tray_per_device", "tray_device_type"] {
        fields.remove(removed);
    }
    if fields.get("version").and_then(serde_json::Value::as_u64) == Some(3) {
        for (key, previous) in [("poll_devices_secs", 25), ("poll_secs", 5)] {
            if fields.get(key).and_then(serde_json::Value::as_u64) == Some(previous) {
                fields.insert(key.into(), 30.into());
            }
        }
        fields.insert("version".into(), 4.into());
    }
    if fields
        .get("language")
        .is_some_and(|value| !matches!(value.as_str(), Some("system" | "es" | "en")))
    {
        fields.insert("language".into(), "system".into());
    }
    let s: Settings = serde_json::from_value(document).map_err(|_| invalid())?;
    s.validate()?;
    Ok(s)
}

#[cfg(test)]
#[test]
fn appearance_legacy_migration_preserves_profile_and_data_preferences() {
    use crate::domain::{AppIcon, Palette, Surface};
    let fresh = Settings::default();
    assert_eq!(fresh.appearance.palette, Palette::Titanium);
    assert_eq!(fresh.appearance.surface, Surface::Solid);
    let mut old = serde_json::to_value(fresh).unwrap();
    old.as_object_mut().unwrap().remove("appearance");
    old["retention"] = 90.into();
    old["language"] = "en".into();
    old["profiles"][0]["opacity"] = 23.into();
    let mut settings = parse(&serde_json::to_vec(&old).unwrap()).unwrap();
    assert_eq!(settings.appearance.palette, Palette::Violet);
    assert_eq!(settings.retention, 90);
    assert_eq!(settings.language, crate::i18n::Preference::En);
    assert_eq!(settings.profiles[0].opacity, 23);
    settings.appearance.icon = AppIcon::Sweep;
    settings.appearance.surface = Surface::Glass;
    let restored = parse(&serde_json::to_vec(&settings).unwrap()).unwrap();
    assert_eq!(restored.appearance, settings.appearance);
    settings.appearance.glass_intensity = 101;
    assert!(settings.validate().is_err());
}

pub fn save(dir: &Path, s: &Settings) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(s).map_err(|e| e.to_string())?;
    parse(&bytes)?;
    let temp = dir.join("settings.tmp");
    let path = dir.join("settings.json");
    let mut file = fs::File::create(&temp).map_err(|e| {
        format!(
            "{}: {e}",
            crate::i18n::text(
                "No se pudo abrir la copia temporal",
                "Could not open the temporary file"
            )
        )
    })?;
    file.write_all(&bytes).map_err(|e| {
        format!(
            "{}: {e}",
            crate::i18n::text(
                "No se pudo escribir la configuración",
                "Could not write settings"
            )
        )
    })?;
    file.sync_all().map_err(|e| {
        format!(
            "{}: {e}",
            crate::i18n::text(
                "No se pudo sincronizar la configuración",
                "Could not synchronize settings"
            )
        )
    })?;
    drop(file);
    fs::rename(&temp, &path)
        .or_else(|_| native::move_file(&temp, &path))
        .map_err(|e| {
            format!(
                "{}: {e}",
                crate::i18n::text(
                    "No se pudo sustituir la configuración",
                    "Could not replace settings"
                )
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_only_the_old_polling_defaults() {
        let saved = br#"{"version":3,"poll_secs":5,"poll_devices_secs":40}"#;
        let s = parse(saved).unwrap();
        assert_eq!((s.poll_secs, s.poll_devices_secs), (30, 40));
        let customized = br#"{"version":4,"poll_secs":5,"poll_devices_secs":25}"#;
        let s = parse(customized).unwrap();
        assert_eq!((s.poll_secs, s.poll_devices_secs), (5, 25));
    }

    #[test]
    fn old_rules_are_discarded_and_the_selected_layout_is_preserved() {
        let old = serde_json::json!({
            "version": 1,
            "automation": true,
            "fullscreen": true,
            "tray_battery": true,
            "tray_per_device": true,
            "tray_device_type": false,
            "rules": [{ "executable": "game.exe", "profile": "work" }],
            "active": "work",
            "profiles": [
                { "id": "gaming", "name": "Gaming" },
                { "id": "work", "name": "Trabajo", "opacity": 42 }
            ],
            "devices": { "xinput:0": { "alias": "Mi mando" } }
        });
        let settings = parse(&serde_json::to_vec(&old).unwrap()).unwrap();
        assert_eq!(settings.version, 4);
        assert_eq!(settings.profile(&settings.active).opacity, 42);
        assert_eq!(settings.devices["xinput:0"].alias, "Mi mando");
        let upgraded = serde_json::to_value(settings).unwrap();
        for removed in [
            "automation",
            "fullscreen",
            "rules",
            "tray_battery",
            "tray_per_device",
            "tray_device_type",
        ] {
            assert!(upgraded.get(removed).is_none());
        }
    }

    #[test]
    fn navigation_preferences_save_and_reopen_without_touching_history() {
        use crate::domain::{AppIcon, DeviceOptions, Navigation, Palette, Surface};
        let dir = tempfile::tempdir().unwrap();
        let history = dir.path().join("history.sqlite3");
        fs::write(&history, b"synthetic-history-sentinel").unwrap();
        let mut expected = Settings::default();
        expected.appearance.palette = Palette::Blue;
        expected.appearance.icon = AppIcon::Hex;
        expected.appearance.surface = Surface::Glass;
        expected.profiles[0].name = "Trabajo".into();
        expected.profiles[0].theme.accent = "#123456".into();
        expected.shortcut = "Ctrl+Shift+R".into();
        expected.devices.insert(
            "xinput:0".into(),
            DeviceOptions {
                alias: "Mando".into(),
                hidden: true,
                ..DeviceOptions::default()
            },
        );
        expected.retention = 90;

        for (navigation, rail_expanded, encoded) in [
            (Navigation::Rail, true, "rail"),
            (Navigation::Dock, false, "dock"),
        ] {
            expected.navigation = navigation;
            expected.rail_expanded = rail_expanded;
            save(dir.path(), &expected).unwrap();
            let (loaded, error) = load(dir.path());
            assert!(error.is_none());
            loaded.validate().unwrap();
            assert_eq!(loaded.navigation, navigation);
            assert_eq!(loaded.rail_expanded, rail_expanded);
            assert_eq!(
                serde_json::to_value(&loaded).unwrap(),
                serde_json::to_value(&expected).unwrap()
            );
            let disk: serde_json::Value =
                serde_json::from_slice(&fs::read(dir.path().join("settings.json")).unwrap())
                    .unwrap();
            assert_eq!(disk["navigation"], encoded);
            assert_eq!(disk["rail_expanded"], rail_expanded);
            assert!(disk["appearance"].get("navigation").is_none());
            assert!(disk["appearance"].get("rail_expanded").is_none());
        }

        assert_eq!(fs::read(&history).unwrap(), b"synthetic-history-sentinel");
        let mut files: Vec<_> = fs::read_dir(dir.path())
            .unwrap()
            .map(|entry| entry.unwrap().file_name().into_string().unwrap())
            .collect();
        files.sort();
        assert_eq!(files, ["history.sqlite3", "settings.json"]);
    }
}

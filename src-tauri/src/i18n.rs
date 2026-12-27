use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicBool, Ordering},
        OnceLock,
    },
};

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Preference {
    #[default]
    System,
    Es,
    En,
}

static ENGLISH: AtomicBool = AtomicBool::new(false);
static SYSTEM: OnceLock<&'static str> = OnceLock::new();

fn from_tag(tag: &str) -> &'static str {
    if tag
        .split(['-', '_', '.', ':'])
        .next()
        .is_some_and(|tag| tag.eq_ignore_ascii_case("en"))
    {
        "en"
    } else {
        "es"
    }
}

#[cfg(windows)]
fn detect_system() -> &'static str {
    // The primary language identifier is independent of regional settings.
    if unsafe { windows_sys::Win32::Globalization::GetUserDefaultUILanguage() } & 0x03ff == 0x09 {
        "en"
    } else {
        "es"
    }
}

#[cfg(target_os = "linux")]
fn detect_system() -> &'static str {
    ["LC_ALL", "LC_MESSAGES", "LANG"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok())
        .find(|value| !value.trim().is_empty())
        .map_or("es", |tag| from_tag(&tag))
}

pub fn system_language() -> &'static str {
    SYSTEM.get_or_init(detect_system)
}

pub fn resolve(preference: Preference, system: &str) -> &'static str {
    match preference {
        Preference::System => from_tag(system),
        Preference::Es => "es",
        Preference::En => "en",
    }
}

pub fn activate(preference: Preference) {
    ENGLISH.store(
        resolve(preference, system_language()) == "en",
        Ordering::Relaxed,
    );
}

type Catalog = BTreeMap<String, String>;
static ES: OnceLock<Catalog> = OnceLock::new();
static EN: OnceLock<Catalog> = OnceLock::new();

fn catalog(english: bool) -> &'static Catalog {
    let (slot, json) = if english {
        (&EN, include_str!("../../src/locales/en.json"))
    } else {
        (&ES, include_str!("../../src/locales/es.json"))
    };
    slot.get_or_init(|| {
        let catalog: Catalog = serde_json::from_str(json).expect("built-in translation catalog");
        #[cfg(not(feature = "custom-protocol"))]
        let catalog = {
            let mut catalog = catalog;
            let review = if english {
                include_str!("../../src/locales/en.review.json")
            } else {
                include_str!("../../src/locales/es.review.json")
            };
            catalog.extend(
                serde_json::from_str::<Catalog>(
                    &review.replace("{version}", env!("CARGO_PKG_VERSION")),
                )
                .expect("review translation catalog"),
            );
            catalog
        };
        catalog
    })
}

pub fn translate(key: &'static str, english: bool) -> &'static str {
    catalog(english)
        .get(key)
        .or_else(|| catalog(false).get(key))
        .map_or(key, String::as_str)
}

pub fn tr(key: &'static str) -> &'static str {
    translate(key, ENGLISH.load(Ordering::Relaxed))
}

pub fn text(es: &'static str, en: &'static str) -> &'static str {
    if ENGLISH.load(Ordering::Relaxed) {
        en
    } else {
        es
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn system_and_manual_languages_use_spanish_fallback() {
        assert_eq!(resolve(Preference::System, "en_GB.UTF-8"), "en");
        assert_eq!(resolve(Preference::System, "de-DE"), "es");
        assert_eq!(resolve(Preference::En, "es-MX"), "en");
        assert_eq!(resolve(Preference::Es, "en-US"), "es");
    }

    #[test]
    fn native_catalogs_have_matching_keys() {
        assert_eq!(
            catalog(false).keys().collect::<Vec<_>>(),
            catalog(true).keys().collect::<Vec<_>>()
        );
        assert_eq!(translate("native.open_app", true), "Open Radar de Batería");
        assert_eq!(
            translate("native.open_app", false),
            "Abrir Radar de Batería"
        );
    }

    #[test]
    fn existing_preferences_preserve_values_and_default_language() {
        let previous = crate::storage::parse(br#"{"version":4,"poll_secs":42,"tracked":["known"],"devices":{"known":{"alias":"Custom Name"}}}"#).unwrap();
        assert_eq!(previous.language, Preference::System);
        let unsupported =
            crate::storage::parse(br#"{"version":4,"language":"fr","poll_secs":37}"#).unwrap();
        assert_eq!(unsupported.language, Preference::System);
        assert_eq!(unsupported.poll_secs, 37);
        assert_eq!(previous.poll_secs, 42);
        assert_eq!(previous.devices["known"].alias, "Custom Name");
        let mut current = previous;
        let dir = tempfile::tempdir().unwrap();
        for language in [Preference::Es, Preference::En, Preference::System] {
            current.language = language;
            crate::storage::save(dir.path(), &current).unwrap();
            let (restored, warning) = crate::storage::load(dir.path());
            assert!(warning.is_none());
            assert_eq!(restored.language, language);
            assert_eq!(restored.devices["known"].alias, "Custom Name");
        }
    }
}

use std::{collections::BTreeMap, sync::Mutex};

// Transient hardware links only. Never persist endpoint IDs or use display names.
#[derive(Clone)]
pub enum Link {
    System(String),
    G733 {
        endpoint: Option<String>,
        phone: Option<String>,
    },
}

impl Link {
    fn endpoint(&self) -> Option<&str> {
        match self {
            Self::System(key) => Some(key),
            Self::G733 { endpoint, .. } => endpoint.as_deref(),
        }
    }
}

pub type Links = BTreeMap<String, Link>;
static LINKS: Mutex<Links> = Mutex::new(BTreeMap::new());
pub fn replace(links: Links) {
    *LINKS.lock().unwrap() = links;
}

pub type States = BTreeMap<String, bool>;

// Only the hardware worker reads the OS. Missing entries mean "unknown".
pub fn sample(needed: impl FnOnce(&Links) -> bool) -> States {
    let links = LINKS.lock().unwrap().clone();
    if links.is_empty() || !needed(&links) {
        return States::new();
    }
    matched(&links, &platform::inputs().unwrap_or_default())
}

fn matched(links: &Links, inputs: &[(String, bool)]) -> States {
    links
        .iter()
        .filter_map(|(id, link)| {
            let system = link.endpoint().and_then(|key| {
                let mut matching = inputs.iter().filter(|(k, _)| k == key);
                let (_, muted) = matching.next()?;
                (matching.next().is_none()
                    && links.values().filter(|l| l.endpoint() == Some(key)).count() == 1)
                    .then_some(*muted)
            });
            let muted = match link {
                Link::System(_) => system,
                Link::G733 { phone, .. } => {
                    let hardware = phone.as_deref().and_then(crate::headsets::microphone_muted);
                    effective_mute(hardware, system)
                }
            };
            muted.map(|value| (id.clone(), value))
        })
        .collect()
}

// GET_REPORT snapshots only. An interrupt such as 08 00 is not an absolute mute state.
pub(crate) fn g733_mute(report: &[u8]) -> Option<bool> {
    match report {
        [0x08, 0x10] => Some(false),
        [0x08, 0x11] => Some(true),
        _ => None,
    }
}

#[test]
fn mute_is_an_absolute_snapshot_not_a_button_toggle() {
    assert_eq!(g733_mute(&[8, 0x11]), Some(true));
    assert_eq!(g733_mute(&[8, 0x11]), Some(true));
    assert_eq!(g733_mute(&[8, 0x10]), Some(false));
    for invalid in [&[8, 0][..], &[8, 0x12], &[9, 0x11], &[8], &[]] {
        assert_eq!(g733_mute(invalid), None);
    }
}

// Either mute blocks capture. The system reporting "open" alone cannot confirm
// that a G733 is unmuted if its USB snapshot is missing.
fn effective_mute(hardware: Option<bool>, system: Option<bool>) -> Option<bool> {
    if system == Some(true) {
        Some(true)
    } else {
        hardware
    }
}

#[test]
fn hardware_mute_and_system_mute_are_independent() {
    assert_eq!(effective_mute(Some(true), Some(false)), Some(true));
    assert_eq!(effective_mute(Some(false), Some(false)), Some(false));
    assert_eq!(effective_mute(Some(false), Some(true)), Some(true));
    assert_eq!(effective_mute(Some(true), None), Some(true));
    assert_eq!(effective_mute(None, Some(false)), None);
    assert_eq!(effective_mute(None, Some(true)), Some(true));
    assert_eq!(effective_mute(None, None), None);
}

#[cfg(windows)]
mod platform {
    use windows::Win32::{
        Media::Audio::{
            eCapture, Endpoints::IAudioEndpointVolume, IMMDeviceEnumerator, MMDeviceEnumerator,
            DEVICE_STATE_ACTIVE,
        },
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoTaskMemFree, CoUninitialize, CLSCTX_ALL,
            COINIT_MULTITHREADED,
        },
    };
    #[test]
    #[ignore = "requires a Windows audio endpoint"]
    fn live_capture() {
        let found = inputs().expect("Core Audio");
        assert!(!found.is_empty());
        let mut links = crate::microphone::Links::new();
        crate::headsets::scan(0, &mut links);
        println!(
            "inputs={} active_headsets={} matched={}",
            found.len(),
            links.len(),
            found
                .iter()
                .filter(|(id, _)| links
                    .values()
                    .any(|link| link.endpoint() == Some(id.as_str())))
                .count()
        );
    }
    struct Apartment;
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe { CoUninitialize() }
        }
    }
    pub fn inputs() -> Option<Vec<(String, bool)>> {
        // COM objects stay on this thread and are released before the apartment.
        unsafe {
            CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
            let _guard = Apartment;
            let enumerator: IMMDeviceEnumerator =
                CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let devices = enumerator
                .EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)
                .ok()?;
            let mut found = Vec::new();
            for i in 0..devices.GetCount().ok()? {
                let device = devices.Item(i).ok()?;
                let raw = device.GetId().ok()?;
                let id = raw.to_string();
                CoTaskMemFree(Some(raw.0.cast()));
                let Some(key) =
                    crate::devices::node_container(&format!("SWD\\MMDEVAPI\\{}", id.ok()?))
                else {
                    continue;
                };
                if let Ok(muted) = device
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .and_then(|v| v.GetMute())
                {
                    found.push((key, muted.as_bool()));
                }
            }
            Some(found)
        }
    }
}

#[cfg(target_os = "linux")]
pub mod platform {
    use std::{path::Path, process::Command};
    fn bluetooth(s: &str) -> Option<String> {
        let mac = s
            .rsplit("dev_")
            .next()?
            .replace('_', ":")
            .to_ascii_lowercase();
        (mac.len() == 17
            && mac.split(':').count() == 6
            && mac
                .split(':')
                .all(|v| v.len() == 2 && v.bytes().all(|b| b.is_ascii_hexdigit())))
        .then_some(mac)
    }
    pub fn key(path: &str) -> Option<String> {
        if let Some(mac) = bluetooth(path) {
            return Some(mac);
        }
        let path = Path::new(path);
        if !path.starts_with("/sys") {
            return None;
        }
        let real = path.canonicalize().ok()?;
        if !real.starts_with("/sys/devices") {
            return None;
        }
        real.ancestors()
            .find(|p| p.join("idVendor").is_file() && p.join("idProduct").is_file())
            .map(|p| p.to_string_lossy().into_owned())
    }
    fn source(v: &serde_json::Value) -> Option<(String, bool)> {
        let name = v["name"].as_str()?;
        if name.ends_with(".monitor") || v["properties"]["device.class"] == "monitor" {
            return None;
        }
        let props = &v["properties"];
        let id = [
            "api.bluez5.address",
            "device.string",
            "bluez.path",
            "sysfs.path",
        ]
        .iter()
        .find_map(|k| key(props[*k].as_str()?))?;
        Some((id, v["mute"].as_bool()?))
    }
    pub fn inputs() -> Option<Vec<(String, bool)>> {
        if !Path::new("/usr/bin/pactl").is_file() {
            return None;
        }
        let out = Command::new("/usr/bin/timeout")
            .args([
                "-k",
                "1",
                "2",
                "/usr/bin/pactl",
                "--format=json",
                "list",
                "sources",
            ])
            .output()
            .ok()?;
        if !out.status.success() {
            return None;
        }
        let data: Vec<serde_json::Value> = serde_json::from_slice(&out.stdout).ok()?;
        Some(data.iter().filter_map(source).collect())
    }
    #[test]
    fn bluez_matches_capture_only() {
        let mut v = serde_json::json!({"name":"bluez_input","mute":true,"properties":{"api.bluez5.address":"AA:BB:CC:00:11:22"}});
        assert_eq!(
            source(&v),
            Some((key("/org/bluez/hci0/dev_AA_BB_CC_00_11_22").unwrap(), true))
        );
        v["name"] = "output.monitor".into();
        assert_eq!(source(&v), None);
        assert_eq!(key("Generic Headset"), None);
    }
}

#[test]
fn requires_one_exact_input_for_both_states() {
    let links = Links::from([("h".into(), Link::System("usb".into()))]);
    for state in [false, true] {
        assert_eq!(
            matched(&links, &[("usb".into(), state)]).get("h"),
            Some(&state)
        );
    }
    let duplicate = Links::from([
        ("a".into(), Link::System("usb".into())),
        ("b".into(), Link::System("usb".into())),
    ]);
    assert!(matched(&duplicate, &[("usb".into(), true)]).is_empty());
    for cases in [
        vec![],
        vec![("other".into(), true)],
        vec![("usb".into(), true), ("usb".into(), false)],
    ] {
        assert!(matched(&links, &cases).is_empty());
    }
}

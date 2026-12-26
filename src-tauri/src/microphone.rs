use std::{collections::BTreeMap, sync::Mutex};

// Transient hardware links only. Never persist endpoint IDs or use display names.
pub type Links = BTreeMap<String, String>;
static LINKS: Mutex<Links> = Mutex::new(BTreeMap::new());
pub fn replace(links: Links) {
    *LINKS.lock().unwrap() = links;
}

#[tauri::command]
pub async fn muted_headsets() -> Vec<String> {
    let links = LINKS.lock().unwrap().clone();
    if links.is_empty() {
        return vec![];
    }
    tauri::async_runtime::spawn_blocking(move || {
        let inputs = platform::inputs().unwrap_or_default();
        muted(&links, &inputs)
    })
    .await
    .unwrap_or_default()
}
fn muted(links: &Links, inputs: &[(String, bool)]) -> Vec<String> {
    links
        .iter()
        .filter(|(_, key)| {
            let mut matching = inputs.iter().filter(|(k, _)| k == *key);
            matching.next().is_some_and(|(_, mute)| *mute)
                && matching.next().is_none()
                && links.values().filter(|k| k == *key).count() == 1
        })
        .map(|(id, _)| id.clone())
        .collect()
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
                .filter(|(id, _)| links.values().any(|key| key == id))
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
                let muted = device
                    .Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None)
                    .and_then(|v| v.GetMute())
                    .is_ok_and(|m| m.as_bool());
                found.push((key, muted));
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
fn requires_one_exact_muted_input() {
    let links = Links::from([("h".into(), "usb".into())]);
    assert_eq!(muted(&links, &[("usb".into(), true)]), ["h"]);
    for cases in [
        vec![],
        vec![("usb".into(), false)],
        vec![("other".into(), true)],
        vec![("usb".into(), true), ("usb".into(), false)],
    ] {
        assert!(muted(&links, &cases).is_empty());
    }
}

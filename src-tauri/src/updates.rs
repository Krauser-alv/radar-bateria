use serde::{Deserialize, Serialize};
use std::{
    sync::Mutex,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Manager};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const MAX_RESPONSE: usize = 256 * 1024;
pub const RELEASES: &str = "https://github.com/Krauser-alv/radar-bateria/releases";
const API_PATH: &str = "/repos/Krauser-alv/radar-bateria/releases/latest";

#[derive(Clone, Default, Serialize)]
pub struct View {
    pub checking: bool,
    pub checked: bool,
    pub failed: bool,
    pub available: Option<String>,
}

#[derive(Default)]
pub struct Updates {
    state: Mutex<State>,
}
#[derive(Default)]
struct State {
    last_attempt: Option<Instant>,
    view: View,
}

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    html_url: String,
    draft: bool,
    prerelease: bool,
}

fn version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.strip_prefix('v').unwrap_or(value).split('.');
    let nums = [
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
        parts.next()?.parse().ok()?,
    ];
    parts.next().is_none().then_some(nums)
}

fn available(data: &[u8], current: &str) -> Result<Option<String>, String> {
    let release: Release = serde_json::from_slice(data).map_err(|e| e.to_string())?;
    let next = version(&release.tag_name).ok_or("invalid version")?;
    let current = version(current).ok_or("invalid current version")?;
    if release.draft
        || release.prerelease
        || release.html_url != format!("{RELEASES}/tag/{}", release.tag_name)
    {
        return Err("invalid release".into());
    }
    Ok((next > current).then(|| release.tag_name.trim_start_matches('v').to_owned()))
}

impl Updates {
    pub fn view(&self) -> View {
        self.state.lock().unwrap().view.clone()
    }
}

pub fn request(app: &AppHandle, manual: bool) {
    let state = app.state::<Updates>();
    {
        let mut state = state.state.lock().unwrap();
        let interval = if manual {
            Duration::from_secs(30)
        } else {
            Duration::from_secs(86400)
        };
        if state.view.checking || state.last_attempt.is_some_and(|at| at.elapsed() < interval) {
            return;
        }
        state.last_attempt = Some(Instant::now());
        state.view.checking = true;
        state.view.failed = false;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = fetch().and_then(|bytes| available(&bytes, CURRENT));
        {
            let updates = handle.state::<Updates>();
            let mut state = updates.state.lock().unwrap();
            state.view.checking = false;
            match result {
                Ok(release) => {
                    state.view.checked = true;
                    state.view.available = release;
                    state.view.failed = false;
                }
                Err(_) => state.view.failed = true,
            }
        }
        crate::refresh_native_language(&handle);
        crate::changed(&handle);
    });
    crate::changed(app);
}

pub fn maybe_check(app: &AppHandle) {
    if app
        .state::<crate::Shared>()
        .model
        .lock()
        .unwrap()
        .settings
        .check_updates
    {
        request(app, false);
    }
}

#[cfg(windows)]
fn fetch() -> Result<Vec<u8>, String> {
    use crate::native::wide;
    use std::{
        ffi::c_void,
        ptr::{null, null_mut},
    };
    use windows_sys::Win32::Networking::WinHttp::*;
    struct Handle(*mut c_void);
    impl Handle {
        fn new(ptr: *mut c_void) -> Result<Self, String> {
            if ptr.is_null() {
                Err(std::io::Error::last_os_error().to_string())
            } else {
                Ok(Self(ptr))
            }
        }
    }
    impl Drop for Handle {
        fn drop(&mut self) {
            unsafe {
                WinHttpCloseHandle(self.0);
            }
        }
    }
    let checked = |ok: i32| {
        if ok == 0 {
            Err(std::io::Error::last_os_error().to_string())
        } else {
            Ok(())
        }
    };
    // Fixed HTTPS origin and path, OS certificate validation and proxy policy.
    // The only information sent is the app's generic product user agent.
    unsafe {
        let session = Handle::new(WinHttpOpen(
            wide("Radar de Bateria").as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            null(),
            null(),
            0,
        ))?;
        checked(WinHttpSetTimeouts(session.0, 5000, 5000, 5000, 10000))?;
        let connection = Handle::new(WinHttpConnect(
            session.0,
            wide("api.github.com").as_ptr(),
            443,
            0,
        ))?;
        let request = Handle::new(WinHttpOpenRequest(
            connection.0,
            wide("GET").as_ptr(),
            wide(API_PATH).as_ptr(),
            null(),
            null(),
            null(),
            WINHTTP_FLAG_SECURE,
        ))?;
        let redirect = WINHTTP_OPTION_REDIRECT_POLICY_NEVER;
        checked(WinHttpSetOption(
            request.0,
            WINHTTP_OPTION_REDIRECT_POLICY,
            (&redirect as *const u32).cast(),
            4,
        ))?;
        checked(WinHttpSendRequest(
            request.0,
            wide("Accept: application/vnd.github+json\r\n").as_ptr(),
            u32::MAX,
            null(),
            0,
            0,
            0,
        ))?;
        checked(WinHttpReceiveResponse(request.0, null_mut()))?;
        let mut status = 0u32;
        let mut length = 4u32;
        checked(WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            null(),
            (&mut status as *mut u32).cast(),
            &mut length,
            null_mut(),
        ))?;
        if status != 200 {
            return Err(format!("HTTP {status}"));
        }
        let mut bytes = Vec::new();
        loop {
            let mut block = [0u8; 8192];
            let mut read = 0u32;
            checked(WinHttpReadData(
                request.0,
                block.as_mut_ptr().cast(),
                block.len() as u32,
                &mut read,
            ))?;
            if read == 0 {
                break;
            }
            if bytes.len() + read as usize > MAX_RESPONSE {
                return Err("response too large".into());
            }
            bytes.extend_from_slice(&block[..read as usize]);
        }
        Ok(bytes)
    }
}

#[cfg(target_os = "linux")]
fn fetch() -> Result<Vec<u8>, String> {
    use gio::prelude::*;
    use soup3::prelude::*;
    let session = soup3::Session::new();
    session.set_timeout(10);
    session.set_user_agent("Radar de Bateria");
    let message = soup3::Message::new("GET", &format!("https://api.github.com{API_PATH}"))
        .map_err(|e| e.to_string())?;
    message.set_flags(soup3::MessageFlags::NO_REDIRECT);
    if let Some(headers) = message.request_headers() {
        headers.append("Accept", "application/vnd.github+json");
    }
    let stream = session
        .send(&message, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    if message.status() != soup3::Status::Ok {
        return Err("HTTP error".into());
    }
    let mut bytes = Vec::new();
    loop {
        let chunk = stream
            .read_bytes(8192, gio::Cancellable::NONE)
            .map_err(|e| e.to_string())?;
        if chunk.is_empty() {
            break;
        }
        if bytes.len() + chunk.len() > MAX_RESPONSE {
            return Err("response too large".into());
        }
        bytes.extend_from_slice(chunk.as_ref());
    }
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn json(tag: &str, url: &str, draft: bool, prerelease: bool) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({"tag_name":tag,"html_url":url,"draft":draft,"prerelease":prerelease})).unwrap()
    }
    #[test]
    fn detects_only_newer_stable_releases_from_the_official_repository() {
        assert_eq!(
            available(
                &json("v1.2.1", &format!("{RELEASES}/tag/v1.2.1"), false, false),
                "1.2.0"
            )
            .unwrap(),
            Some("1.2.1".into())
        );
        assert_eq!(
            available(
                &json("v1.1.0", &format!("{RELEASES}/tag/v1.1.0"), false, false),
                "1.2.0"
            )
            .unwrap(),
            None
        );
        assert!(available(
            &json("v9.0.0", "https://example.com/evil", false, false),
            "1.2.0"
        )
        .is_err());
        assert!(available(
            &json("v1.2.1", &format!("{RELEASES}/tag/v1.2.1"), false, true),
            "1.2.0"
        )
        .is_err());
        assert!(available(
            &json(
                "v1.2.1-beta",
                &format!("{RELEASES}/tag/v1.2.1-beta"),
                false,
                false
            ),
            "1.2.0"
        )
        .is_err());
    }
}

pub mod installer;
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager};

const CURRENT: &str = env!("CARGO_PKG_VERSION");
const MAX_RESPONSE: usize = 256 * 1024;
const CHECK_PERIOD: u64 = 86400;
const RETRY_PERIOD: u64 = 30;
pub const RELEASES: &str = "https://github.com/Krauser-alv/radar-bateria/releases";
const API_PATH: &str = "/repos/Krauser-alv/radar-bateria/releases/latest";
const DOWNLOADS: &str = "https://github.com/Krauser-alv/radar-bateria/releases/download/";

#[derive(Clone, Default, Serialize)]
pub struct View {
    pub auto_download: bool,
    pub transfer: &'static str,
    pub installed: bool,
    pub show_news: bool,
    pub news_pending: bool,
    pub checking: bool,
    pub checked: bool,
    pub failed: bool,
    pub available: Option<String>,
    pub last_check: Option<u64>,
    pub last_notified: Option<String>,
    pub skipped: Option<String>,
    pub remind_after: Option<u64>,
    pub pending_package: Option<String>,
    pub notes: Option<String>,
    pub distribution: &'static str,
    pub package: Option<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
struct DiskState {
    auto_download: Option<bool>,
    installing: Option<String>,
    installed: bool,
    running: Option<String>,
    news_seen: Option<String>,
    last_attempt: Option<u64>,
    last_check: Option<u64>,
    last_notified: Option<String>,
    skipped: Option<String>,
    reminder: Option<Reminder>,
    cached: Option<Offer>,
}

#[derive(Clone, Deserialize, Serialize)]
struct Reminder {
    version: String,
    after: u64,
}

#[derive(Default)]
pub struct Updates {
    state: Mutex<State>,
}

#[derive(Default)]
struct State {
    transfer: installer::Transfer,
    sending: bool,
    retry_notice: u64,
    file: Option<PathBuf>,
    disk: DiskState,
    checking: bool,
    failed: bool,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Offer {
    version: String,
    notes: String,
    files: Vec<Asset>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
struct Asset {
    platform: String,
    arch: String,
    format: String,
    file: String,
    url: String,
}

#[derive(Deserialize)]
struct GitHubRelease {
    tag_name: String,
    html_url: String,
    draft: bool,
    prerelease: bool,
    body: Option<String>,
    #[serde(default)]
    assets: Vec<GitHubAsset>,
}
#[derive(Deserialize)]
struct GitHubAsset {
    name: String,
    browser_download_url: String,
    state: String,
    size: u64,
}

// Public website contract, schemaVersion=1 (dist/data/latest.json).
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct WebsiteLatest {
    schema_version: u32,
    stable: String,
    release: WebsiteRelease,
}
#[derive(Deserialize)]
struct WebsiteRelease {
    version: String,
    url: String,
    preview: bool,
    notes: Vec<WebsiteNote>,
    assets: Vec<Asset>,
}
#[derive(Deserialize)]
struct WebsiteNote {
    text: String,
}

fn version(value: &str) -> Option<[u32; 3]> {
    let mut parts = value.split('.');
    let mut nums = [0; 3];
    for number in &mut nums {
        let text = parts.next()?;
        if text.is_empty()
            || !text.bytes().all(|byte| byte.is_ascii_digit())
            || text.len() > 1 && text.starts_with('0')
        {
            return None;
        }
        *number = text.parse().ok()?;
    }
    parts.next().is_none().then_some(nums)
}

fn classify(tag: &str, file: &str, url: &str) -> Option<Asset> {
    let release = tag.strip_prefix('v')?;
    version(release)?;
    if !file
        .bytes()
        .all(|byte| byte.is_ascii_alphanumeric() || b"._-".contains(&byte))
        || url != format!("{DOWNLOADS}{tag}/{file}")
    {
        return None;
    }
    let suffix = file.strip_prefix(&format!("Radar-de-Bateria-{release}-"))?;
    let (platform, arch, format) = if let Some(windows) = suffix.strip_prefix("Windows-") {
        let (arch, ending) = windows.split_once('-')?;
        let format = match ending {
            "Setup.exe" => "setup",
            "Portable.exe" => "portable-exe",
            "Portable.zip" => "portable-zip",
            _ => return None,
        };
        if !["x64", "x86", "arm64"].contains(&arch) {
            return None;
        }
        ("windows", arch, format)
    } else {
        let (arch, extension) = suffix.strip_prefix("Linux-")?.split_once('.')?;
        if !["x86_64", "aarch64"].contains(&arch) {
            return None;
        }
        let format = match extension {
            "deb" => "deb",
            "rpm" => "rpm",
            "AppImage" | "appimage" => "appimage",
            _ => return None,
        };
        ("linux", arch, format)
    };
    Some(Asset {
        platform: platform.into(),
        arch: arch.into(),
        format: format.into(),
        file: file.into(),
        url: url.into(),
    })
}

fn normalize_notes(s: &str) -> String {
    s.lines()
        .take(20)
        .map(str::trim)
        .collect::<Vec<_>>()
        .join("\n")
        .chars()
        .take(1800)
        .collect()
}

fn github(data: &[u8]) -> Result<Offer, String> {
    let release: GitHubRelease = serde_json::from_slice(data).map_err(|error| error.to_string())?;
    let tag = release.tag_name.as_str();
    let version = tag
        .strip_prefix('v')
        .filter(|v| version(v).is_some())
        .ok_or("invalid tag")?;
    if release.draft || release.prerelease || release.html_url != format!("{RELEASES}/tag/{tag}") {
        return Err("invalid release".into());
    }
    Ok(Offer {
        version: version.into(),
        notes: normalize_notes(release.body.as_deref().unwrap_or_default()),
        files: release
            .assets
            .into_iter()
            .filter(|asset| asset.state == "uploaded" && asset.size > 0)
            .filter_map(|asset| classify(tag, &asset.name, &asset.browser_download_url))
            .collect(),
    })
}

// Tested against the v1 website shape. The independent GitHub transport remains active
// while the website has no published endpoint.
#[allow(dead_code)]
fn website(data: &[u8]) -> Result<Offer, String> {
    let payload: WebsiteLatest = serde_json::from_slice(data).map_err(|error| error.to_string())?;
    let release = payload.release;
    let tag = format!("v{}", release.version);
    if payload.schema_version != 1
        || payload.stable != release.version
        || release.preview
        || version(&release.version).is_none()
        || release.url != format!("{RELEASES}/tag/{tag}")
    {
        return Err("invalid web catalog".into());
    }
    Ok(Offer {
        version: release.version,
        notes: normalize_notes(
            &release
                .notes
                .into_iter()
                .map(|n| n.text)
                .collect::<Vec<_>>()
                .join("\n"),
        ),
        files: release
            .assets
            .into_iter()
            .filter_map(|asset| {
                let valid = classify(&tag, &asset.file, &asset.url)?;
                (valid.platform == asset.platform
                    && valid.arch == asset.arch
                    && valid.format == asset.format)
                    .then_some(valid)
            })
            .collect(),
    })
}

#[derive(Clone, Copy)]
struct Target {
    platform: &'static str,
    arch: &'static str,
    distribution: &'static str,
}

fn target() -> Target {
    use std::sync::OnceLock;
    static TARGET: OnceLock<Target> = OnceLock::new();
    *TARGET.get_or_init(|| {
        let arch = std::env::consts::ARCH;
        #[cfg(windows)]
        {
            let arch = match arch {
                "x86_64" => "x64",
                "aarch64" => "arm64",
                other => other,
            };
            let distribution = if std::env::args().any(|arg| arg == "--portable") {
                "portable"
            } else if tauri::is_dev() {
                "unknown"
            } else {
                "setup"
            };
            Target {
                platform: "windows",
                arch,
                distribution,
            }
        }
        #[cfg(target_os = "linux")]
        {
            let distribution = linux_distribution();
            Target {
                platform: "linux",
                arch,
                distribution,
            }
        }
    })
}

#[cfg(target_os = "linux")]
fn linux_distribution() -> &'static str {
    use std::process::Command;

    let Ok(executable) = std::env::current_exe() else {
        return "unknown";
    };
    if let (Some(image), Some(mount)) = (std::env::var_os("APPIMAGE"), std::env::var_os("APPDIR")) {
        let image = Path::new(&image);
        if image.is_absolute()
            && image.is_file()
            && Path::new(&mount)
                .canonicalize()
                .is_ok_and(|dir| executable.starts_with(dir))
        {
            return "appimage";
        }
    }
    // The official DEB and RPM both install this executable. A loose copy elsewhere
    // and a distro that merely has the packaging tool are insufficient evidence.
    let path = "/usr/bin/volt";
    if executable != Path::new(path) {
        return "unknown";
    }

    let command = |program, args: &[&str]| {
        Command::new(program)
            .args(args)
            .env("LC_ALL", "C")
            .output()
            .ok()
            .filter(|output| output.status.success())
            .and_then(|output| String::from_utf8(output.stdout).ok())
    };
    let deb = command("/usr/bin/dpkg-query", &["--search", path]).is_some_and(|owner| {
        let Some((package, owned)) = owner.trim().split_once(": ") else {
            return false;
        };
        let name = package.split_once(':').map_or(package, |(name, _)| name);
        name == "radar-de-bateria"
            && owned == path
            && command(
                "/usr/bin/dpkg-query",
                &["--show", "--showformat=${db:Status-Status}", package],
            )
            .is_some_and(|status| status == "installed")
    });
    let rpm = command("/usr/bin/rpm", &["-qf", "--queryformat", "%{NAME}", path])
        .is_some_and(|owner| owner == "radar-de-bateria");
    match (deb, rpm) {
        (true, false) => "deb",
        (false, true) => "rpm",
        _ => "unknown",
    }
}

impl Offer {
    fn platform_assets(&self, target: Target) -> impl Iterator<Item = &Asset> {
        self.files
            .iter()
            .filter(move |asset| asset.platform == target.platform && asset.arch == target.arch)
    }

    fn compatible(&self, target: Target) -> bool {
        if target.distribution == "unknown" {
            self.platform_assets(target).next().is_some()
        } else {
            self.preferred(target).is_some()
        }
    }

    fn preferred(&self, target: Target) -> Option<&Asset> {
        let preferred = match target.distribution {
            "portable" => ["portable-zip", "portable-exe"].as_slice(),
            "setup" => ["setup"].as_slice(),
            "appimage" => ["appimage"].as_slice(),
            "deb" => ["deb"].as_slice(),
            "rpm" => ["rpm"].as_slice(),
            _ => return None,
        };
        preferred.iter().find_map(|format| {
            self.platform_assets(target)
                .find(|asset| asset.format == *format)
        })
    }
    fn newer_than(&self, current: &str) -> bool {
        matches!((version(&self.version),version(current)),(Some(next),Some(current)) if next>current)
    }
}

impl DiskState {
    fn auto_download(&self) -> bool {
        self.auto_download.unwrap_or(true)
    }

    fn record_start(&mut self, current: &str) {
        let previous = self.running.as_deref().or_else(|| {
            self.cached
                .as_ref()
                .filter(|o| self.last_notified.as_ref() == Some(&o.version) && o.version == current)
                .map(|_| "0.0.0")
        });
        if self.installing.as_deref() == Some(current)
            || previous
                .and_then(version)
                .zip(version(current))
                .is_some_and(|(old, new)| old < new)
        {
            self.installed = true;
            self.installing = None;
            self.skipped = None;
            self.reminder = None;
        }
        self.running = Some(current.to_owned());
    }
    fn news_pending(&self) -> bool {
        self.news_seen
            .as_deref()
            .and_then(version)
            .zip(version(CURRENT))
            .is_some_and(|(seen, current)| seen < current)
    }

    fn visible<'a>(&'a self, target: Target, now: u64) -> Option<&'a Offer> {
        self.cached.as_ref().filter(|offer| {
            offer.newer_than(CURRENT)
                && offer.compatible(target)
                && self.skipped.as_deref() != Some(offer.version.as_str())
                && self.reminder.as_ref().is_none_or(|reminder| {
                    reminder.version != offer.version || now >= reminder.after
                })
        })
    }
    fn pending_package(&self, target: Target) -> Option<&Offer> {
        self.cached
            .as_ref()
            .filter(|offer| offer.newer_than(CURRENT) && !offer.compatible(target))
    }

    fn mark_notification(&mut self, target: Target, now: u64) -> Option<String> {
        let offer = self.visible(target, now)?;
        let reminder = self
            .reminder
            .as_ref()
            .is_some_and(|r| r.version == offer.version && now >= r.after);
        if !reminder && self.last_notified.as_deref() == Some(offer.version.as_str()) {
            return None;
        }
        let version = offer.version.clone();
        self.last_notified = Some(version.clone());
        self.reminder = None;
        Some(version)
    }

    fn due(&self, now: u64, manual: bool) -> bool {
        self.last_attempt.is_none_or(|last| {
            now.saturating_sub(last) >= if manual { RETRY_PERIOD } else { CHECK_PERIOD }
        })
    }
}

impl Updates {
    pub fn load(&self, dir: &Path) {
        let file = dir.join("updates.json");
        let mut state = self.state.lock().unwrap();
        let mut disk: DiskState = fs::metadata(&file)
            .ok()
            .filter(|meta| meta.len() <= MAX_RESPONSE as u64)
            .and_then(|_| fs::read(&file).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default();
        if let Some(offer) = disk.cached.as_mut() {
            let tag = format!("v{}", offer.version);
            offer.notes = normalize_notes(&offer.notes);
            offer.files = offer
                .files
                .iter()
                .filter_map(|asset| classify(&tag, &asset.file, &asset.url))
                .collect();
        }
        state.file = Some(file);
        disk.record_start(CURRENT);
        if state.save(disk.clone()).is_err() {
            state.disk = disk;
        }
    }
    pub fn view(&self) -> View {
        let state = self.state.lock().unwrap();
        let target = target();
        let offer = state.disk.visible(target, crate::now());
        View {
            auto_download: state.disk.auto_download(),
            transfer: state.transfer.label(offer),
            installed: state.disk.installed,
            show_news: state.disk.news_seen.is_some(),
            news_pending: state.disk.news_pending(),
            checking: state.checking,
            checked: state.disk.last_check.is_some(),
            failed: state.failed,
            available: offer.map(|o| o.version.clone()),
            last_check: state.disk.last_check,
            last_notified: state.disk.last_notified.clone(),
            skipped: state.disk.skipped.clone(),
            remind_after: state.disk.reminder.as_ref().map(|r| r.after),
            pending_package: state
                .disk
                .pending_package(target)
                .map(|o| o.version.clone()),
            notes: offer
                .or_else(|| state.disk.pending_package(target))
                .map(|o| o.notes.clone())
                .filter(|text| !text.is_empty()),
            distribution: target.distribution,
            package: offer
                .and_then(|o| o.preferred(target))
                .map(|asset| asset.file.clone()),
        }
    }
    pub fn link(&self) -> String {
        let state = self.state.lock().unwrap();
        let target = target();
        if let Some(offer) = state.disk.visible(target, crate::now()) {
            if let Some(file) = offer.preferred(target) {
                return file.url.clone();
            }
            return format!("{RELEASES}/tag/v{}", offer.version);
        }
        state.disk.pending_package(target).map_or_else(
            || RELEASES.into(),
            |offer| format!("{RELEASES}/tag/v{}", offer.version),
        )
    }
}

impl State {
    fn save(&mut self, next: DiskState) -> Result<(), String> {
        let path = self.file.as_ref().ok_or("update storage unavailable")?;
        let temp = path.with_extension("tmp");
        let result = (|| {
            use std::io::Write;
            let mut output = fs::File::create(&temp)?;
            serde_json::to_writer(&mut output, &next)?;
            output.flush()?;
            output.sync_all()?;
            drop(output);
            crate::native::move_file(&temp, path)
        })();
        if result.is_err() {
            let _ = fs::remove_file(temp);
        }
        result.map_err(|error| error.to_string())?;
        self.disk = next;
        Ok(())
    }
}

pub fn preference(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let mut state = updates.state.lock().unwrap();
    let mut next = state.disk.clone();
    next.auto_download = Some(enabled);
    state.save(next)?;
    drop(state);
    if enabled {
        installer::start(app, true)
    }
    Ok(())
}
pub fn ack(app: &AppHandle) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let mut state = updates.state.lock().unwrap();
    let mut next = state.disk.clone();
    next.installed = false;
    if next.news_seen.is_some() {
        next.news_seen = Some(CURRENT.into());
    }
    state.save(next)
}
#[test]
fn automatic_updates_default_on_and_preserve_opt_out() {
    assert!(crate::domain::Settings::default().check_updates);
    let settings: crate::domain::Settings =
        serde_json::from_str(r#"{"check_updates":false}"#).unwrap();
    assert!(!settings.check_updates);
    assert!(DiskState::default().auto_download());
    let legacy: DiskState = serde_json::from_str("{}").unwrap();
    assert!(legacy.auto_download());
    let disabled: DiskState = serde_json::from_str(r#"{"auto_download":false}"#).unwrap();
    let saved = serde_json::to_vec(&disabled).unwrap();
    assert!(!serde_json::from_slice::<DiskState>(&saved)
        .unwrap()
        .auto_download());
}

#[test]
fn successful_update_requires_the_new_binary() {
    let mut disk = DiskState::default();
    disk.record_start("1.2.1");
    assert!(!disk.installed);
    disk.installing = Some("1.2.2".into());
    disk.record_start("1.2.1");
    assert!(!disk.installed);
    disk.record_start("1.2.2");
    assert!(disk.installed);
    disk.installed = false;
    disk.record_start("1.2.2");
    assert!(!disk.installed);
}
pub fn news(app: &AppHandle, enabled: bool) -> Result<(), String> {
    let updates = app.state::<Updates>();
    let mut state = updates.state.lock().unwrap();
    let mut next = state.disk.clone();
    next.news_seen = enabled.then(|| CURRENT.to_owned());
    state
        .save(next)
        .map_err(|_| crate::i18n::tr("updates.save_failed").to_string())
}

#[test]
fn news_requires_opt_in_and_a_newer_installation() {
    let mut disk: DiskState = serde_json::from_str("{}").unwrap();
    assert!(!disk.news_pending());
    for (last, expected) in [
        ("1.0.0", true),
        (CURRENT, false),
        ("9999.0.0", false),
        ("invalid", false),
    ] {
        disk.news_seen = Some(last.to_string());
        assert_eq!(disk.news_pending(), expected);
    }
}

pub fn dismiss(app: &AppHandle, skip: bool) -> Result<(), String> {
    let state = app.state::<Updates>();
    let mut state = state.state.lock().unwrap();
    let Some(offer) = state.disk.visible(target(), crate::now()) else {
        return Ok(());
    };
    let mut next = state.disk.clone();
    if skip {
        next.skipped = Some(offer.version.clone());
        next.reminder = None;
    } else {
        next.reminder = Some(Reminder {
            version: offer.version.clone(),
            after: crate::now() + CHECK_PERIOD,
        });
    }
    state
        .save(next)
        .map_err(|error| format!("{} ({error})", crate::i18n::tr("updates.save_failed")))?;
    drop(state);
    crate::refresh_native_language(app);
    crate::changed(app);
    Ok(())
}

fn notification(app: &AppHandle, state: &mut State, next: DiskState) {
    if state.save(next).is_err() {
        state.failed = true;
        return;
    }
    send_notice(app, state);
}

fn send_notice(app: &AppHandle, state: &mut State) {
    let now = crate::now();
    if state.sending || now < state.retry_notice {
        return;
    }
    let Some(offer) = state.disk.visible(target(), now) else {
        return;
    };
    if state.disk.last_notified.as_ref() == Some(&offer.version)
        && !state
            .disk
            .reminder
            .as_ref()
            .is_some_and(|r| r.version == offer.version && r.after <= now)
    {
        return;
    }
    let version = offer.version.clone();
    state.sending = true;
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let accepted = crate::native::notify_update(&version);
        let updates = handle.state::<Updates>();
        let mut state = updates.state.lock().unwrap();
        state.sending = false;
        if !accepted {
            state.retry_notice = crate::now() + 3600;
            return;
        }
        let mut next = state.disk.clone();
        if next.mark_notification(target(), crate::now()).as_deref() == Some(&version) {
            if state.save(next).is_err() {
                state.retry_notice = crate::now() + 3600;
            }
            drop(state);
            crate::refresh_native_language(&handle);
            crate::changed(&handle);
        }
    });
}

pub fn request(app: &AppHandle, manual: bool) {
    let state = app.state::<Updates>();
    {
        let mut state = state.state.lock().unwrap();
        let now = crate::now();
        let retry = (state.failed || state.disk.last_attempt > state.disk.last_check)
            && state
                .disk
                .last_attempt
                .is_some_and(|last| now.saturating_sub(last) >= 3600);
        if state.checking
            || matches!(state.transfer, installer::Transfer::Installing)
            || (!retry && !state.disk.due(now, manual))
        {
            return;
        }
        let mut next = state.disk.clone();
        next.last_attempt = Some(now);
        if state.save(next).is_err() {
            state.failed = true;
            return;
        }
        if matches!(state.transfer, installer::Transfer::Failed) {
            state.transfer = installer::Transfer::Idle;
        }
        state.checking = true;
        state.failed = false;
    }
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        let result = fetch()
            .or_else(|error| {
                if error.starts_with("HTTP 4") {
                    return Err(error);
                }
                std::thread::sleep(Duration::from_secs(2));
                fetch()
            })
            .and_then(|bytes| github(&bytes));
        {
            let updates = handle.state::<Updates>();
            let mut state = updates.state.lock().unwrap();
            state.checking = false;
            match result {
                Ok(offer) => {
                    let mut next = state.disk.clone();
                    next.last_check = Some(crate::now());
                    next.cached = Some(offer);
                    notification(&handle, &mut state, next);
                }
                Err(_) => state.failed = true,
            }
        }
        installer::start(&handle, true);
        crate::refresh_native_language(&handle);
        crate::changed(&handle);
    });
    crate::changed(app);
}

pub fn maybe_check(app: &AppHandle) {
    let enabled = app
        .state::<crate::Shared>()
        .model
        .lock()
        .unwrap()
        .settings
        .check_updates;
    {
        let updates = app.state::<Updates>();
        let mut state = updates.state.lock().unwrap();
        if enabled || state.disk.reminder.is_some() {
            send_notice(app, &mut state)
        }
    }
    if enabled {
        request(app, false);
        installer::start(app, true);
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
    use soup::prelude::*;
    let session = soup::Session::new();
    session.set_timeout(10);
    session.set_user_agent("Radar de Bateria");
    let message = soup::Message::new("GET", &format!("https://api.github.com{API_PATH}"))
        .map_err(|e| e.to_string())?;
    message.set_flags(soup::MessageFlags::NO_REDIRECT);
    if let Some(headers) = message.request_headers() {
        headers.append("Accept", "application/vnd.github+json");
    }
    let stream = session
        .send(&message, gio::Cancellable::NONE)
        .map_err(|e| e.to_string())?;
    if message.status() != soup::Status::Ok {
        return Err(format!(
            "HTTP {}",
            gio::glib::translate::IntoGlib::into_glib(message.status())
        ));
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

    fn offer(version: &str, platform: &str) -> Offer {
        let tag = format!("v{version}");
        let file = format!("Radar-de-Bateria-{version}-{platform}");
        let url = format!("{DOWNLOADS}{tag}/{file}");
        github(&serde_json::to_vec(&serde_json::json!({
            "tag_name":tag,"html_url":format!("{RELEASES}/tag/{tag}"),"draft":false,
            "prerelease":false,"body":"Notas","assets":[{"name":file,"browser_download_url":url,"state":"uploaded","size":101}]
        })).unwrap()).unwrap()
    }

    #[test]
    fn restart_keeps_the_24_hour_interval_and_manual_rate_limit() {
        let state = DiskState {
            last_attempt: Some(100_000),
            ..DiskState::default()
        };
        let disk: DiskState =
            serde_json::from_str(&serde_json::to_string(&state).unwrap()).unwrap();
        assert!(!disk.due(99_999, false));
        assert!(!disk.due(186_399, false));
        assert!(disk.due(186_400, false));
        assert!(!disk.due(100_029, true));
        assert!(disk.due(100_030, true));
    }

    fn future_patch(offset: u32) -> String {
        let [major, minor, patch] = version(CURRENT).unwrap();
        format!("{major}.{minor}.{}", patch + offset)
    }

    #[test]
    fn missing_package_added_after_publication_and_skipped_version() {
        let next = future_patch(1);
        let later = future_patch(2);
        let target = Target {
            platform: "windows",
            arch: "x64",
            distribution: "setup",
        };
        let mut disk = DiskState {
            cached: Some(offer(&next, "Linux-x86_64.deb")),
            ..DiskState::default()
        };
        assert!(disk.visible(target, 0).is_none());
        disk.cached = Some(offer(&next, "Windows-x64-Setup.exe"));
        assert_eq!(
            disk.visible(target, 0)
                .unwrap()
                .preferred(target)
                .unwrap()
                .format,
            "setup"
        );
        disk.skipped = Some(next);
        assert!(disk.visible(target, 0).is_none());
        disk.cached = Some(offer(&later, "Windows-x64-Setup.exe"));
        assert_eq!(disk.visible(target, 0).unwrap().version, later);
        disk.reminder = Some(Reminder {
            version: later,
            after: 86400,
        });
        assert!(disk.visible(target, 86399).is_none());
        assert!(disk.visible(target, 86400).is_some());
    }

    #[test]
    fn waits_for_the_exact_package_in_a_partially_published_release() {
        let next = future_patch(1);
        for (platform, arch, distribution, initial, added) in [
            (
                "windows",
                "x64",
                "setup",
                "Windows-x64-Portable.exe",
                "Windows-x64-Setup.exe",
            ),
            (
                "windows",
                "x64",
                "portable",
                "Windows-x64-Setup.exe",
                "Windows-x64-Portable.zip",
            ),
            (
                "windows",
                "x64",
                "portable",
                "Windows-x64-Setup.exe",
                "Windows-x64-Portable.exe",
            ),
            (
                "linux",
                "x86_64",
                "appimage",
                "Linux-x86_64.deb",
                "Linux-x86_64.AppImage",
            ),
            (
                "linux",
                "x86_64",
                "deb",
                "Linux-x86_64.rpm",
                "Linux-x86_64.deb",
            ),
            (
                "linux",
                "x86_64",
                "rpm",
                "Linux-x86_64.deb",
                "Linux-x86_64.rpm",
            ),
        ] {
            let target = Target {
                platform,
                arch,
                distribution,
            };
            let unknown = Target {
                distribution: "unknown",
                ..target
            };
            let mut disk = DiskState {
                cached: Some(offer(&next, initial)),
                ..DiskState::default()
            };
            assert!(disk.visible(unknown, 0).is_some());
            assert!(disk.visible(target, 0).is_none());
            assert_eq!(disk.pending_package(target).unwrap().version, next);
            assert!(disk.mark_notification(target, 0).is_none());
            assert!(disk.last_notified.is_none());
            disk.cached
                .as_mut()
                .unwrap()
                .files
                .extend(offer(&next, added).files);
            assert!(disk.pending_package(target).is_none());
            assert_eq!(
                disk.mark_notification(target, 86400).as_deref(),
                Some(next.as_str())
            );
            assert!(disk.mark_notification(target, 172800).is_none());
        }
    }

    #[test]
    fn website_schema_and_github_agree_on_distribution_and_validate_origin() {
        let offer = offer("1.2.1", "Linux-x86_64.deb");
        let raw = serde_json::json!({"schemaVersion":1,"stable":"1.2.1","release":{
            "version":"1.2.1","url":format!("{RELEASES}/tag/v1.2.1"),"preview":false,
            "notes":[{"type":"bullet","text":"Notas"}],"assets":offer.files
        }});
        let normalized = website(&serde_json::to_vec(&raw).unwrap()).unwrap();
        assert_eq!(normalized.files[0].format, "deb");
        assert_eq!(normalized.notes, "Notas");
        let target = Target {
            platform: "linux",
            arch: "x86_64",
            distribution: "unknown",
        };
        assert!(normalized.preferred(target).is_none());
        assert!(normalized.compatible(target));
        assert!(classify(
            "v1.2.1",
            &normalized.files[0].file,
            "https://example.invalid/download"
        )
        .is_none());
        assert!(!offer.newer_than("1.2.1"));
        assert!(version("1.02.0").is_none());
    }
}

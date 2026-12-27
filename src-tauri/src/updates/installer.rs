use super::{target, Asset, DiskState, Offer, Updates, RELEASES};
use std::{fs, io::Write, time::Duration};
use tauri::{AppHandle, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

pub(super) struct Package {
    update: Update,
    path: tempfile::TempPath,
}
#[derive(Default)]
pub(super) enum Transfer {
    #[default]
    Idle,
    Downloading,
    Ready(Box<Package>),
    Installing,
    Failed,
}
impl Transfer {
    pub(super) fn label(&self, available: Option<&Offer>) -> &'static str {
        match self {
            Self::Downloading => "downloading",
            Self::Installing => "installing",
            Self::Failed => "failed",
            Self::Ready(p) if available.is_some_and(|o| o.version == p.update.version) => "ready",
            _ => "idle",
        }
    }
}

fn package(disk: &DiskState) -> Option<(String, Asset)> {
    let t = target();
    let offer = disk.visible(t, crate::now())?;
    let file = if t.distribution == "portable" {
        offer
            .platform_assets(t)
            .find(|f| f.format == "portable-exe")?
    } else {
        offer.preferred(t)?
    };
    Some((offer.version.clone(), file.clone()))
}

async fn download(app: &AppHandle, version: &str, asset: &Asset) -> Result<Package, ()> {
    let endpoint = format!("{RELEASES}/download/v{version}/radar-updater.json");
    let updater = app
        .updater_builder()
        .target(format!(
            "{}-{}-{}",
            asset.platform, asset.arch, asset.format
        ))
        .endpoints(vec![endpoint.parse().map_err(|_| ())?])
        .map_err(|_| ())?
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|_| ())?;
    let mut update = updater.check().await.map_err(|_| ())?.ok_or(())?;
    if update.version != version || update.download_url.as_str() != asset.url {
        return Err(());
    }
    update.timeout = Some(Duration::from_secs(240));
    let bytes = update.download(|_, _| {}, || {}).await.map_err(|_| ())?;
    let mut file = tempfile::NamedTempFile::new().map_err(|_| ())?;
    file.write_all(&bytes).map_err(|_| ())?;
    file.flush().map_err(|_| ())?;
    Ok(Package {
        update,
        path: file.into_temp_path(),
    })
}

pub fn start(app: &AppHandle, automatic: bool) {
    if tauri::is_dev() {
        return;
    }
    if automatic
        && !app
            .state::<crate::Shared>()
            .model
            .lock()
            .unwrap()
            .settings
            .check_updates
    {
        return;
    }
    let (version, asset) = {
        let updates = app.state::<Updates>();
        let mut s = updates.state.lock().unwrap();
        let Some((version, asset)) = package(&s.disk) else {
            return;
        };
        if automatic && (!s.disk.auto_download() || matches!(s.transfer, Transfer::Failed)) {
            return;
        }
        if matches!(s.transfer, Transfer::Installing | Transfer::Downloading)
            || matches!(&s.transfer,Transfer::Ready(p) if p.update.version==version)
        {
            return;
        }
        s.transfer = Transfer::Downloading;
        (version, asset)
    };
    crate::changed(app);
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let result = download(&app, &version, &asset).await;
        let updates = app.state::<Updates>();
        let mut s = updates.state.lock().unwrap();
        s.transfer = if package(&s.disk).is_some_and(|(v, _)| v == version)
            && (!automatic || s.disk.auto_download())
        {
            result
                .map(|p| Transfer::Ready(Box::new(p)))
                .unwrap_or(Transfer::Failed)
        } else {
            Transfer::Idle
        };
        drop(s);
        crate::changed(&app);
    });
}

pub fn install(app: &AppHandle) -> Result<(), String> {
    let error = || crate::i18n::tr("updates.install_error").to_string();
    if tauri::is_dev() {
        return Err(error());
    }
    let staged = {
        let updates = app.state::<Updates>();
        let mut s = updates.state.lock().unwrap();
        let (version, asset) = package(&s.disk).ok_or_else(error)?;
        if !matches!(&s.transfer,Transfer::Ready(p) if p.update.version==version && p.update.download_url.as_str()==asset.url)
        {
            return Err(error());
        }
        let mut next = s.disk.clone();
        next.installing = Some(version);
        s.save(next).map_err(|_| error())?;
        let Transfer::Ready(p) = std::mem::replace(&mut s.transfer, Transfer::Installing) else {
            unreachable!()
        };
        p
    };
    crate::changed(app);
    let handle = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        match apply(*staged) {
            Ok(true) => handle.restart(),
            Ok(false) => {
                handle.exit(0);
                return;
            }
            Err(()) => {}
        }
        let updates = handle.state::<Updates>();
        let mut s = updates.state.lock().unwrap();
        s.transfer = Transfer::Failed;
        let mut next = s.disk.clone();
        next.installing = None;
        let _ = s.save(next);
        drop(s);
        crate::changed(&handle);
    });
    Ok(())
}

fn apply(package: Package) -> Result<bool, ()> {
    let Package { update, path } = package;
    let bytes = fs::read(&path).map_err(|_| ())?;
    drop(path);
    update.verify(&bytes).map_err(|_| ())?;
    #[cfg(windows)]
    if target().distribution == "portable" {
        let executable = std::env::current_exe().map_err(|_| ())?;
        let root = executable
            .parent()
            .filter(|d| d.file_name().is_some_and(|v| v == "app"))
            .and_then(|d| d.parent())
            .ok_or(())?;
        if !root.join("Radar de Batería.exe").is_file() {
            return Err(());
        }
        let mut out = tempfile::Builder::new()
            .suffix(".exe")
            .tempfile()
            .map_err(|_| ())?;
        out.write_all(&bytes).map_err(|_| ())?;
        let path = out.into_temp_path();
        std::process::Command::new(&path)
            .arg("/S")
            .env("RADAR_PORTABLE_UPDATE", root)
            .spawn()
            .map_err(|_| ())?;
        return Ok(false);
    }
    #[cfg(target_os = "linux")]
    if matches!(target().distribution, "deb" | "rpm") {
        let (tool, flag, ext) = if target().distribution == "deb" {
            ("/usr/bin/dpkg", "-i", ".deb")
        } else {
            ("/usr/bin/rpm", "-U", ".rpm")
        };
        let mut out = tempfile::Builder::new()
            .suffix(ext)
            .tempfile()
            .map_err(|_| ())?;
        out.write_all(&bytes).map_err(|_| ())?;
        let path = out.into_temp_path();
        let status = std::process::Command::new("/usr/bin/pkexec")
            .args([tool, flag])
            .arg(&path)
            .status()
            .map_err(|_| ())?;
        return status.success().then_some(true).ok_or(());
    }
    update.install(&bytes).map(|_| true).map_err(|_| ())
}

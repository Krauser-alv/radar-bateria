pub fn reduces_transparency() -> bool {
    gtk::Settings::default().is_some_and(|settings| {
        settings
            .gtk_theme_name()
            .is_some_and(|theme| theme.to_ascii_lowercase().contains("highcontrast"))
    })
}

use crate::geometry::Screen;
use gtk::prelude::*;
use std::{
    fs, io,
    os::linux::net::SocketAddrExt,
    os::unix::{
        fs::MetadataExt,
        net::{SocketAddr, UnixDatagram},
    },
    path::Path,
};
use tauri::{AppHandle, WebviewWindow};

pub struct Instance {
    pub signal: Option<UnixDatagram>,
}

pub fn instance(redesign_review: bool) -> Option<Instance> {
    let uid = fs::metadata("/proc/self").ok()?.uid();
    let mode = if redesign_review {
        "redesign"
    } else if tauri::is_dev() {
        "test"
    } else {
        "release"
    };
    let name = format!("dev.krauser.volt.{uid}.{mode}");
    let address = SocketAddr::from_abstract_name(name.as_bytes()).ok()?;
    match UnixDatagram::bind_addr(&address) {
        Ok(socket) => Some(Instance {
            signal: Some(socket),
        }),
        Err(error) if error.kind() == io::ErrorKind::AddrInUse => {
            if let Ok(client) = UnixDatagram::unbound() {
                let _ = client.send_to_addr(&[1], &address);
            }
            None
        }
        Err(error) => {
            startup_error(&format!(
                "{} ({error})",
                crate::i18n::text(
                    "No se pudo reservar la instancia de Radar.",
                    "Radar could not reserve its application instance."
                )
            ));
            None
        }
    }
}

pub fn watch_activation(signal: Option<UnixDatagram>, app: AppHandle) {
    if let Some(socket) = signal {
        std::thread::spawn(move || {
            while socket.recv(&mut [0]).is_ok() {
                let handle = app.clone();
                let _ = app.run_on_main_thread(move || crate::show_panel(&handle));
            }
        });
    }
}

pub struct Host;

impl Host {
    pub fn new(_: AppHandle) -> Result<Self, io::Error> {
        Ok(Self)
    }

    pub fn close(&self) {}
}

pub fn screens(_: &AppHandle) -> Vec<Screen> {
    crate::hud::screens()
}

fn choose_file(
    window: &WebviewWindow,
    title: &str,
    filename: &str,
    restore: bool,
) -> Result<Option<std::path::PathBuf>, String> {
    let parent = window.gtk_window().map_err(|error| error.to_string())?;
    let dialog = gtk::FileChooserDialog::builder()
        .title(title)
        .transient_for(&parent)
        .modal(true)
        .action(if restore {
            gtk::FileChooserAction::Open
        } else {
            gtk::FileChooserAction::Save
        })
        .build();
    dialog.add_buttons(&[
        (crate::i18n::tr("ui.cancelar"), gtk::ResponseType::Cancel),
        (
            if restore {
                crate::i18n::tr("history.restore")
            } else {
                crate::i18n::tr("native.save")
            },
            gtk::ResponseType::Accept,
        ),
    ]);
    if !restore {
        dialog.set_do_overwrite_confirmation(true);
        dialog.set_current_name(filename);
    }
    let path = (dialog.run() == gtk::ResponseType::Accept)
        .then(|| dialog.filename())
        .flatten();
    dialog.close();
    Ok(path)
}

pub fn choose_history_backup(
    window: &WebviewWindow,
    restore: bool,
) -> Result<Option<std::path::PathBuf>, String> {
    choose_file(
        window,
        crate::i18n::tr(if restore {
            "history.restore"
        } else {
            "history.backup"
        }),
        "Radar-history.sqlite3",
        restore,
    )
}

pub fn choose_history_csv(window: &WebviewWindow) -> Result<Option<std::path::PathBuf>, String> {
    choose_file(
        window,
        crate::i18n::tr("native.save_history"),
        "historial-radar.csv",
        false,
    )
}

pub fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

pub fn hotkey(_: &Host, _: &str, _: &str) -> Result<(), String> {
    Ok(())
}

pub fn startup(enabled: bool, _: bool) -> Result<(), String> {
    if enabled {
        return Err(crate::i18n::tr("native.startup_linux").into());
    }
    Ok(())
}

pub fn open_bluetooth(_: &WebviewWindow) -> Result<(), String> {
    Err(crate::i18n::tr("native.bluetooth_linux").into())
}

pub fn round_panel_corners(_: &WebviewWindow) {}
pub fn escape(_: &Host, _: bool) {}
pub fn fullscreen() -> bool {
    false
}
pub fn confirm_restore_retention(window: &WebviewWindow, text: &str) -> Result<bool, String> {
    let parent = window.gtk_window().map_err(|error| error.to_string())?;
    let dialog = gtk::MessageDialog::new(
        Some(&parent),
        gtk::DialogFlags::MODAL | gtk::DialogFlags::DESTROY_WITH_PARENT,
        gtk::MessageType::Warning,
        gtk::ButtonsType::None,
        text,
    );
    dialog.set_title(crate::i18n::tr("data.restore_retention_title"));
    dialog.add_buttons(&[
        (crate::i18n::tr("ui.cancelar"), gtk::ResponseType::Cancel),
        (
            crate::i18n::tr("history.restore_confirm"),
            gtk::ResponseType::Accept,
        ),
    ]);
    dialog.set_default_response(gtk::ResponseType::Cancel);
    let response = dialog.run();
    unsafe { dialog.destroy() };
    Ok(response == gtk::ResponseType::Accept)
}

pub fn startup_error(text: &str) {
    eprintln!("{text}");
}

pub fn open_releases_from_app(app: &AppHandle) -> Result<(), String> {
    use tauri::Manager;
    let url = app.state::<crate::updates::Updates>().link();
    open_link(None, &url)
}
pub fn open_link(_: Option<&WebviewWindow>, url: &str) -> Result<(), String> {
    gio::AppInfo::launch_default_for_uri(url, None::<&gio::AppLaunchContext>)
        .map_err(|error| error.to_string())
}
pub fn open_releases(window: &WebviewWindow) -> Result<(), String> {
    use tauri::Manager;
    open_releases_from_app(window.app_handle())
}

pub fn open_data_folder(path: &Path) -> Result<(), String> {
    use gio::prelude::*;
    let uri = gio::File::for_path(path).uri();
    gio::AppInfo::launch_default_for_uri(&uri, None::<&gio::AppLaunchContext>)
        .map_err(|error| format!("{} ({error})", crate::i18n::tr("data.folder_error")))
}

pub fn notify_update(version: &str) -> bool {
    use gio::glib::variant::ToVariant;
    let text = crate::i18n::tr("updates.available").replace("{version}", version);

    let Ok(bus) = gio::bus_get_sync(gio::BusType::Session, gio::Cancellable::NONE) else {
        return false;
    };
    let mut hints = std::collections::BTreeMap::new();
    hints.insert("urgency", 0u8.to_variant());
    let args = (
        "Radar de Batería",
        0u32,
        "battery",
        "Radar de Batería",
        text,
        Vec::<String>::new(),
        hints,
        6000i32,
    )
        .to_variant();
    bus.call_sync(
        Some("org.freedesktop.Notifications"),
        "/org/freedesktop/Notifications",
        "org.freedesktop.Notifications",
        "Notify",
        Some(&args),
        None,
        gio::DBusCallFlags::NONE,
        3000,
        gio::Cancellable::NONE,
    )
    .is_ok()
}

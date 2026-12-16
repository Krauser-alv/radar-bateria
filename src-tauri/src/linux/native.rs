use crate::geometry::{Rect, Screen};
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

pub fn instance() -> Option<Instance> {
    let uid = fs::metadata("/proc/self").ok()?.uid();
    let mode = if tauri::is_dev() { "test" } else { "release" };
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
                "No se pudo reservar la instancia de Radar: {error}"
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

pub fn screens(app: &AppHandle) -> Vec<Screen> {
    let primary = app.primary_monitor().ok().flatten().map(|m| *m.position());
    app.available_monitors()
        .unwrap_or_default()
        .into_iter()
        .map(|monitor| {
            let p = *monitor.position();
            let name = monitor.name().cloned().unwrap_or_else(|| "Pantalla".into());
            let area = monitor.work_area();
            Screen {
                id: format!("{name}:{}:{}", p.x, p.y),
                name,
                work: Rect {
                    x: area.position.x,
                    y: area.position.y,
                    w: area.size.width,
                    h: area.size.height,
                },
                bounds: Rect {
                    x: p.x,
                    y: p.y,
                    w: monitor.size().width,
                    h: monitor.size().height,
                },
                scale: monitor.scale_factor(),
                primary: primary == Some(p),
            }
        })
        .collect()
}

pub fn save_history_csv(window: &WebviewWindow, contents: &str) -> Result<bool, String> {
    let parent = window.gtk_window().map_err(|error| error.to_string())?;
    let dialog = gtk::FileChooserDialog::builder()
        .title("Guardar historial de Radar")
        .transient_for(&parent)
        .modal(true)
        .action(gtk::FileChooserAction::Save)
        .build();
    dialog.add_buttons(&[
        ("Cancelar", gtk::ResponseType::Cancel),
        ("Guardar", gtk::ResponseType::Accept),
    ]);
    dialog.set_do_overwrite_confirmation(true);
    dialog.set_current_name("historial-radar.csv");
    let path = (dialog.run() == gtk::ResponseType::Accept)
        .then(|| dialog.filename())
        .flatten();
    dialog.close();
    let Some(path) = path else { return Ok(false) };
    fs::write(path, contents).map_err(|error| error.to_string())?;
    Ok(true)
}

pub fn move_file(from: &Path, to: &Path) -> io::Result<()> {
    fs::rename(from, to)
}

pub fn hotkey(_: &Host, _: &str, _: &str) -> Result<(), String> {
    Ok(())
}

pub fn startup(enabled: bool, _: bool) -> Result<(), String> {
    if enabled {
        return Err("El inicio automático aún no está disponible en Linux.".into());
    }
    Ok(())
}

pub fn open_bluetooth(_: &WebviewWindow) -> Result<(), String> {
    Err("Abre Bluetooth en los ajustes de tu entorno de escritorio.".into())
}

pub fn round_panel_corners(_: &WebviewWindow) {}
pub fn escape(_: &Host, _: bool) {}
pub fn fullscreen() -> bool {
    false
}
pub fn mouse_down() -> bool {
    false
}
pub fn startup_error(text: &str) {
    eprintln!("{text}");
}

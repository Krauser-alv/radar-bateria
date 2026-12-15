#![windows_subsystem = "windows"]

use std::{io, os::windows::ffi::OsStrExt, process::Command, ptr::null_mut};

#[link(name = "user32", kind = "raw-dylib")]
extern "system" {
    fn MessageBoxW(
        owner: *mut core::ffi::c_void,
        message: *const u16,
        title: *const u16,
        flags: u32,
    ) -> i32;
}

fn open_portable() -> io::Result<()> {
    let launcher = std::env::current_exe()?;
    let folder = launcher
        .parent()
        .ok_or_else(|| io::Error::other("No se encuentra la carpeta del lanzador."))?;
    let app = folder.join("app");
    Command::new(app.join("volt.exe"))
        .arg("--portable")
        .current_dir(&app)
        .env("WEBVIEW2_USER_DATA_FOLDER", app.join("Volt-data/WebView2"))
        .spawn()?;
    Ok(())
}

fn main() {
    if let Err(error) = open_portable() {
        let message = format!(
            "Extrae todo el ZIP en una carpeta escribible y vuelve a intentarlo.\n\n{error}"
        );
        let message: Vec<_> = std::ffi::OsStr::new(&message)
            .encode_wide()
            .chain([0])
            .collect();
        let title: Vec<_> = "Radar de Batería".encode_utf16().chain([0]).collect();
        unsafe { MessageBoxW(null_mut(), message.as_ptr(), title.as_ptr(), 0x10) };
        std::process::exit(1);
    }
}

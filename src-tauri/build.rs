fn main() {
    println!("cargo:rerun-if-changed=icons/icon.ico");
    tauri_build::try_build(tauri_build::Attributes::new().app_manifest(
        tauri_build::AppManifest::new().commands(&[
            "snapshot",
            "preferences",
            "migrate",
            "action",
            "history_view",
            "history_action",
            "export_history_csv",
            "history_backup",
            "card_history",
            "capture_hid",
            "battery_health",
            "panel_lifecycle",
        ]),
    ))
    .expect("Configuración de Tauri válida");
}

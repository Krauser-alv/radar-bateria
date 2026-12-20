# Contribuir a Radar de Batería

Usa la misma copia de desarrollo y un perfil de pruebas separado de tus datos de uso. Ejecuta npm ci, npm test y npm run build. Comprueba Rust con cargo fmt --manifest-path src-tauri/Cargo.toml -- --check y cargo test --locked --manifest-path src-tauri/Cargo.toml.

Usa npm run dev para la interfaz simulada o npm run live para el panel nativo en modo portátil de desarrollo. Evita adjuntar datos de usuario o resultados que contengan rutas privadas.

Para distribuir una versión, valida el arranque desde una extracción limpia y comprueba los archivos con SHA-256. Las pruebas y los ajustes se realizan en vivo. Los cambios en el paquete vigente se hacen después de la aprobación y la validación.

## Portátiles de Windows x64

Ejecuta `scripts/Build-Portable.ps1` con PowerShell 7 y NSIS en el PATH. Indica la carpeta de los binarios actuales con `-BinaryDirectory`, una carpeta temporal vacía con `-StagingDirectory` y otra de salida con `-OutputDirectory`. El script genera el ZIP y el autoextraíble sin publicar ni reemplazar paquetes existentes.

Solo el lanzador se reutiliza. El script busca el ZIP oficial de 1.0.0 en `../releases` respecto al repositorio y, si falta, lo descarga de GitHub. Para trabajar sin conexión puedes indicar otro ZIP validado con `-LauncherArchive`. La huella SHA-256 del lanzador debe coincidir en todos los casos.

Si cambian `scripts/portable/launcher.rs` o su icono, valida el nuevo lanzador por separado antes de actualizar la referencia, el tamaño y la huella del script. Comprueba ambos formatos en una carpeta limpia y sobre una copia aislada de la versión previa. Verifica que se conserve `app/Volt-data`.

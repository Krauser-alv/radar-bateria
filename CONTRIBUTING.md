# Contribuir a Radar de Batería

Usa la misma copia de desarrollo y un perfil de pruebas separado de tus datos de uso. Ejecuta npm ci, npm test y npm run build. Comprueba Rust con cargo fmt --manifest-path src-tauri/Cargo.toml -- --check y cargo test --locked --manifest-path src-tauri/Cargo.toml.

Usa npm run dev para la interfaz simulada o npm run live para el panel nativo en modo portátil de desarrollo. Evita adjuntar datos de usuario o resultados que contengan rutas privadas.

Para distribuir una versión, valida el arranque desde una extracción limpia y comprueba los archivos con SHA-256. Las pruebas y los ajustes se realizan en vivo. Los cambios en el paquete vigente se hacen después de la aprobación y la validación.

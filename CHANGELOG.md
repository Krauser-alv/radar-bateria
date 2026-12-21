# Cambios / Changelog

## 1.2.0 · Experiencia multiplataforma

- Interfaz en español, inglés o idioma del sistema, con preferencias persistentes y traducción de panel, bandeja y mensajes nativos.
- Indicador nativo GTK3/Cairo para Linux. Compatible con X11 y con compositores Wayland que admiten Layer Shell. Vista compacta disponible cuando falta la capacidad de superposición.
- Retención indefinida predeterminada y hasta 730 días con límite. Reducir un límite requiere revisar el impacto y confirmar, con respaldo opcional.
- Migraciones SQLite versionadas y transaccionales. El apartado Datos y almacenamiento permite consultar el uso y restaurar el historial o recuperar también los ajustes compatibles.
- Historial desde 7 días hasta todo el registro, con gráficas acotadas y exportación CSV progresiva. La restauración avisa si el límite vigente puede retirar lecturas recuperadas y conserva el consentimiento local de actualizaciones.
- Consulta opcional de publicaciones oficiales, con avisos que esperan el formato instalado, notas de versión, omisión y recordatorio. La descarga requiere una acción explícita.

### English · Cross-platform experience

- Spanish, English or system language, with persistent preferences and localized panel, tray and native messages.
- Native GTK3/Cairo indicator for Linux. Supports X11 and Wayland compositors with Layer Shell, with a compact view when the overlay capability is unavailable.
- Indefinite retention by default or a limit of up to 730 days. Shortening retention requires reviewing the impact and confirming, with an optional backup.
- Versioned, transactional SQLite migrations. Data and storage shows disk usage and offers history-only or complete restoration of compatible settings.
- History from seven days through all saved readings, with bounded charts and streaming CSV export. Restore warns if current retention may remove recovered readings and preserves local update consent.
- Optional checks for official releases, with notices that wait for the installed format, release notes, skipping and reminders. Downloads require an explicit action.

## 1.0.0

- Primera publicación como repositorio independiente de Radar de Batería.
- Indicador Win32, historial SQLite, vistas de Dispositivos y Ajustes y paleta renovada con los temas claro y oscuro.
- Guardado con control de revisiones, recuperación de cambios concurrentes y cierre coordinado desde el panel, Alt+F4 y la bandeja.
- Consulta agrupada del historial con lectura fuera del bloqueo del modelo.
- Pruebas de suspensión, reconexión, múltiples dispositivos y recuperación del indicador con lecturas simuladas.
- Instalador para Windows x64 y distribución portátil sin datos de pruebas.

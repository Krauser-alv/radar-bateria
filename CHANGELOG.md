# Cambios / Changelog

## 1.3.1 · Micrófono de los Logitech G733 en Windows

En Windows, corregimos el icono del micrófono de los Logitech G733 que podía quedarse tachado después de reactivarlo. La tarjeta y el indicador flotante usan la misma lectura.

Si Windows y el receptor USB discrepan al iniciar y Radar todavía no puede confirmar el estado, la tarjeta muestra «Estado del micrófono desconocido» y el flotante omite el icono. El siguiente cambio de estado puede resolver la discrepancia.

Linux conserva el comportamiento de la 1.3.0. Para actualizar, busca actualizaciones en Ajustes o instala la misma edición con Radar cerrado. Si usas el ZIP portátil, conserva la carpeta `app/Volt-data`.

## 1.3.0 · Navegación e indicador por dispositivo

Elige un dock flotante o un riel lateral desde Ajustes → Apariencia. Personaliza la paleta y el icono, o usa la búsqueda global para llegar directamente a una opción.

- Consulta el micrófono en la tarjeta del dispositivo y en el indicador. Radar puede leer el botón físico de los Logitech G733 cuando el receptor expone un informe compatible. En Linux se necesita acceso de lectura a hidraw. Si el estado es desconocido, la ausencia del icono no garantiza que el micrófono esté activo.
- Con opacidad inteligente, solo se resaltan al 100 % los dispositivos en estado crítico que no estén cargando. Los demás mantienen la opacidad elegida.
- En Windows, el ahorro de memoria del panel está activado de forma predeterminada. Esta opción experimental puede aumentar el uso de CPU en algunos equipos. Si prefieres la aceleración gráfica, desactiva **Ahorro de memoria del panel** en Ajustes → Apariencia, sal de Radar desde la bandeja y vuelve a abrirlo.

### Actualizar desde la 1.2.3

Busca actualizaciones en Ajustes o instala la misma edición con Radar cerrado. La actualización conserva el catálogo, los ajustes y el historial sujeto a tu política de retención. En el ZIP portátil conserva la carpeta `app/Volt-data`. Antes de cambiar de equipo o edición, guarda un respaldo.

## 1.2.3 · Ajustes y actualización

- Actualizaciones y Ayuda se adaptan al ancho de la ventana. Las instalaciones nuevas activan los avisos y la descarga automática. Al actualizar se respetan las preferencias guardadas.

## 1.2.2 · Actualizaciones y ayuda

- En Ajustes puedes activar los avisos diarios y la descarga automática. Radar verifica la firma y la versión antes de instalar. Tú decides cuándo reiniciar.
- El panel mantiene visible el aviso y confirma la nueva versión cuando arranca.
- Acerca de Radar reúne las novedades, la ayuda, los créditos de Battery Hub y los enlaces para enviar comentarios.

### Cómo pasar a la 1.2.2
- Si usas una versión anterior, haz un respaldo y cierra Radar. Descarga e instala esta versión una vez con la misma edición. En la portátil, conserva app/Volt-data.
- La actualización integrada estará disponible para las siguientes versiones firmadas. En Linux, los paquetes DEB y RPM necesitan autorización del sistema mediante pkexec.

## 1.2.1 · Dispositivos y lecturas

- Añadir todos incorpora los dispositivos compatibles nuevos de una vez. Los ocultos se recuperan individualmente con Volver a mostrar.
- Los audífonos compatibles muestran un micrófono tachado junto a la carga cuando el sistema confirma el silencio. Sin icono, el estado puede ser desconocido. En Linux se requiere pactl con salida JSON.
- Radar identifica el origen de la lectura, incluido UPower en Linux. Un 100 % indica carga completa. La autonomía se estima a partir del historial y el desgaste requiere datos de capacidad.
- En Windows, la búsqueda manual vuelve a consultar los servicios Bluetooth compatibles.

### Web y actualización
- La web cambia de idioma sin recargar y reúne seis preguntas frecuentes.
- Antes de actualizar, respalda los datos y cierra Radar. Conserva la misma edición y, si usas el portátil, la carpeta app/Volt-data. Linux sigue en fase experimental.

## 1.2.0 · Experiencia multiplataforma

- Interfaz en español, inglés o idioma del sistema, con preferencias persistentes y traducción de panel, bandeja y mensajes nativos.
- Indicador nativo GTK3/Cairo para Linux. Compatible con X11 y con compositores Wayland que admiten Layer Shell. Vista compacta disponible cuando falta la capacidad de superposición.
- Retención indefinida predeterminada y hasta 730 días con límite. Reducir un límite requiere revisar el impacto y confirmar, con respaldo opcional.
- Migraciones SQLite versionadas y transaccionales. El apartado Datos y almacenamiento permite consultar el uso y restaurar el historial o recuperar también los ajustes compatibles.
- Historial desde 7 días hasta todo el registro, con gráficas acotadas y exportación CSV progresiva. La restauración avisa si el límite vigente puede retirar lecturas recuperadas y conserva el consentimiento local de actualizaciones.
- Consulta opcional de publicaciones oficiales, con avisos que esperan el formato instalado, notas de versión, omisión y recordatorio. La descarga requiere una acción explícita.

- Añadir dispositivo amplía la detección de periféricos Bluetooth, USB y con receptores inalámbricos. Las tarjetas indican la conexión y la fuente de lectura, agrupan interfaces cuando el sistema confirma su identidad y permiten volver a mostrar periféricos ocultos.
- Los accesorios detectados sin batería automática admiten seguimiento y registro manual. Una lectura automática reciente prevalece sobre el respaldo manual, salvo cuando se elige el modo manual permanente. La búsqueda sin resultados ofrece ayuda para varios tipos de conexión y permite volver a buscar.
- Linux complementa las lecturas de UPower con detección pasiva de accesorios y receptores USB. La lectura automática depende del modelo, la conexión y el controlador. [Compatibilidad por fabricante y plataforma](docs/COMPATIBILIDAD.md)

### English · Cross-platform experience

- Spanish, English or system language, with persistent preferences and localized panel, tray and native messages.
- Native GTK3/Cairo indicator for Linux. Supports X11 and Wayland compositors with Layer Shell, with a compact view when the overlay capability is unavailable.
- Indefinite retention by default or a limit of up to 730 days. Shortening retention requires reviewing the impact and confirming, with an optional backup.
- Versioned, transactional SQLite migrations. Data and storage shows disk usage and offers history-only or complete restoration of compatible settings.
- History from seven days through all saved readings, with bounded charts and streaming CSV export. Restore warns if current retention may remove recovered readings and preserves local update consent.
- Optional checks for official releases, with notices that wait for the installed format, release notes, skipping and reminders. Downloads require an explicit action.

- Add device broadens discovery for Bluetooth accessories, USB peripherals and wireless receivers. Cards identify the connection and battery source, group interfaces when the system confirms their identity, and let users recover hidden devices.
- Detected accessories without automatic battery readings can be tracked and updated manually. A recent automatic reading takes precedence over the manual fallback unless Always manual is selected. An empty search offers connection guidance and a retry action.
- Linux complements UPower readings with passive discovery of USB peripherals and receivers. Automatic readings depend on the model, connection and system driver. [Compatibility by manufacturer and platform](docs/COMPATIBILIDAD.md)

## 1.0.0

- Primera publicación como repositorio independiente de Radar de Batería.
- Indicador Win32, historial SQLite, vistas de Dispositivos y Ajustes y paleta renovada con los temas claro y oscuro.
- Guardado con control de revisiones, recuperación de cambios concurrentes y cierre coordinado desde el panel, Alt+F4 y la bandeja.
- Consulta agrupada del historial con lectura fuera del bloqueo del modelo.
- Pruebas de suspensión, reconexión, múltiples dispositivos y recuperación del indicador con lecturas simuladas.
- Instalador para Windows x64 y distribución portátil sin datos de pruebas.

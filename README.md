<p align="center"><img src="docs/logo.png" alt="" width="96"></p>

# Radar de Batería

[**Página oficial**](https://batteryradar.pages.dev/) · [English website](https://batteryradar.pages.dev/en/) · [Descargas / Downloads](https://github.com/Krauser-alv/radar-bateria/releases/tag/v1.2.2)

Radar de Batería muestra la carga de dispositivos compatibles. En Windows, el indicador flotante puede seguir visible con el panel cerrado. En Linux, el panel lee las baterías que el sistema expone mediante UPower. Los ajustes y las lecturas se guardan localmente.

## Radar de Batería 1.2.0 · Capturas / Screenshots

| [Español](https://batteryradar.pages.dev/es/#explorar) | [English](https://batteryradar.pages.dev/en/#explorar) |
| :---: | :---: |
| **Dispositivos · Windows** | **Devices · Windows** |
| [![Carga de cuatro periféricos en tema oscuro · Windows](website/public/images-1.2.0/windows-devices-dark.webp)](website/public/images-1.2.0/windows-devices-dark.webp) | [![Four peripheral battery levels in dark mode · Windows](website/public/images-1.2.0/en/windows-devices-dark.webp)](website/public/images-1.2.0/en/windows-devices-dark.webp) |
| **Salud de batería · Linux** | **Battery health · Linux** |
| [![Capacidad de las baterías internas y autonomía de los periféricos en tema claro · Linux](website/public/images-1.2.0/linux-health-light.webp)](website/public/images-1.2.0/linux-health-light.webp) | [![Internal battery capacity and peripheral battery life in light mode · Linux](website/public/images-1.2.0/en/linux-health-light.webp)](website/public/images-1.2.0/en/linux-health-light.webp) |

<details>
<summary>Historial y ajustes / History and settings</summary>

| [Español](https://batteryradar.pages.dev/es/#explorar) | [English](https://batteryradar.pages.dev/en/#explorar) |
| :---: | :---: |
| **Historial · Windows** | **History · Windows** |
| [![Sesiones de descarga de los audífonos · Windows](website/public/images-1.2.0/windows-history-light.webp)](website/public/images-1.2.0/windows-history-light.webp) | [![Wireless headset discharge sessions · Windows](website/public/images-1.2.0/en/windows-history-light.webp)](website/public/images-1.2.0/en/windows-history-light.webp) |
| **Ajustes · Linux** | **Settings · Linux** |
| [![Preferencias de apariencia y notificaciones · Linux](website/public/images-1.2.0/linux-settings-dark.webp)](website/public/images-1.2.0/linux-settings-dark.webp) | [![Appearance and notification preferences · Linux](website/public/images-1.2.0/en/linux-settings-dark.webp)](website/public/images-1.2.0/en/linux-settings-dark.webp) |

</details>

*Capturas con datos de ejemplo. Selecciona una imagen para ampliarla.*<br>
*Screenshots use sample data. Select an image to enlarge it.*

## Novedades de la 1.2.2 / What’s new

En Ajustes puedes activar los avisos diarios y la descarga automática. Radar verifica la firma y la versión antes de instalar. Tú decides cuándo reiniciar. El panel mantiene visible el aviso y confirma la nueva versión cuando arranca. Acerca de Radar reúne las novedades, la ayuda, los créditos de Battery Hub y los enlaces para enviar comentarios.

Turn on daily notifications and automatic downloads in Settings. Radar verifies the signature and version before installing. You decide when to restart. The dashboard keeps the update notice visible and confirms the new version at launch. About Radar brings together release notes, support, Battery Hub credits and feedback links.

Si usas una versión anterior, haz un respaldo y cierra Radar. Descarga e instala esta versión una vez con la misma edición. En la portátil, conserva app/Volt-data. La actualización integrada estará disponible para las siguientes versiones firmadas. En Linux, los paquetes DEB y RPM necesitan autorización del sistema mediante pkexec.

If you use an earlier version, back up your data and close Radar. Download and install this version once using the same edition. Keep app/Volt-data for portable installations. The built-in updater will be available for subsequent signed releases. On Linux, DEB and RPM updates require system approval through pkexec.

## Instalación

| Sistema | Descargas | SHA-256 |
| --- | --- | --- |
| Windows x64 | [Instalador](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/Radar-de-Bateria-1.2.2-Windows-x64-Setup.exe) · [Portable EXE](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/Radar-de-Bateria-1.2.2-Windows-x64-Portable.exe) · [Portable ZIP](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/Radar-de-Bateria-1.2.2-Windows-x64-Portable.zip) | [Huellas de Windows](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/SHA256SUMS.txt) |
| Linux x86-64 · experimental | [DEB](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/Radar-de-Bateria-1.2.2-Linux-x86_64.deb) · [RPM](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/Radar-de-Bateria-1.2.2-Linux-x86_64.rpm) · [AppImage](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/Radar-de-Bateria-1.2.2-Linux-x86_64.AppImage) | [Huellas de Linux](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.2.2/SHA256SUMS-Linux.txt) |

### Windows x64

Windows 10 u 11 de 64 bits con Microsoft Edge WebView2 Runtime.

- **Instalador para Windows.** Ejecuta Setup.exe para instalar la aplicación para tu cuenta.
- **Portátil.** Extrae el ZIP o ejecuta el autoextraíble en una carpeta escribible. Abre **Radar de Batería.exe** y conserva la carpeta `app` junto al lanzador.
- **Actualización del portátil.** Cierra Radar y respalda `app/Volt-data`. Extrae la nueva versión en la carpeta que contiene el lanzador anterior. El instalador utiliza otra ubicación para los datos.

### Linux x86-64 · edición experimental

- **Debian y Ubuntu.** Instala el archivo `.deb` con el gestor de paquetes o con `sudo apt install ./Radar-de-Bateria-1.2.2-Linux-x86_64.deb`.
- **Fedora y distribuciones compatibles con sus dependencias.** Instala el archivo `.rpm` con `sudo dnf install ./Radar-de-Bateria-1.2.2-Linux-x86_64.rpm`.
- **AppImage.** Dale permiso de ejecución al archivo y ábrelo. Para mostrar baterías, el sistema debe tener UPower activo. Si el entorno carece de FUSE, puedes usar `--appimage-extract-and-run`.

La edición experimental incluye el panel, las lecturas detectadas por UPower, las preferencias y el historial. En Linux, el indicador funciona en X11 y Wayland con Layer Shell, con vista compacta en otros entornos. El atajo global, el inicio automático, XInput y la calibración HID son funciones de Windows. La bandeja en Linux depende del entorno de escritorio. Las compilaciones se prueban en Ubuntu y la instalación del RPM se valida en Fedora. La compatibilidad con periféricos físicos en Linux sigue pendiente. [Compatibilidad y dependencias](docs/COMPATIBILIDAD.md#linux-x86-64)

## Uso

- **Salud de batería** separa la batería interna del equipo de los periféricos. Muestra la capacidad cuando el sistema la proporciona y estima la autonomía y las tendencias a partir del historial disponible.

- En **Añadir dispositivo**, selecciona los periféricos que quieres seguir. **Dispositivos** muestra sus lecturas y abre el historial, con exportación CSV y registro de cambios de pilas.
- En Windows, **Ajustes → Indicador flotante** permite elegir el estilo, la opacidad y la posición. El atajo inicial es **Ctrl + Alt + B**. El modo ventana sin bordes permite ver el indicador durante el juego.
- Las consultas pueden seguir activas con el panel cerrado. En Windows, los intervalos de XInput y de otros dispositivos se ajustan por separado.
- Las preferencias incluyen tema del sistema, claro u oscuro, tarjetas compactas, alias, orden y alertas configurables.

Consulta [los dispositivos y conexiones compatibles](docs/COMPATIBILIDAD.md).

## Datos y copias de seguridad

El portátil guarda los ajustes y el historial en **app/Volt-data**. La instalación usa la carpeta local del identificador **dev.krauser.volt**. En **Ajustes → Datos y almacenamiento** puedes abrir la carpeta, crear respaldos y elegir la retención. Las instalaciones nuevas conservan el historial sin límite. Las actualizaciones mantienen el límite anterior. Cierra Radar antes de copiar o restaurar la carpeta completa. El historial SQLite puede contener también las preferencias cuando la escritura de settings.json no está disponible. Se conserva el formato de datos de Volt.

## Desarrollo y rendimiento

El panel usa Vue 3 y Tauri 2 con WebView2 en Windows y WebKitGTK 4.1 en Linux. Rust consulta las fuentes de batería y guarda los datos en SQLite. El indicador flotante de Windows usa Win32. [Arquitectura](docs/ARQUITECTURA.md)

Usa Node.js 22.12 o posterior, Rust estable, herramientas de compilación x64 y WebView2. Instala las dependencias con npm ci y ejecuta npm run dev para la vista simulada o npm run live para el panel nativo con datos portátiles de desarrollo. [Desarrollo y pruebas](CONTRIBUTING.md)

Las 36 corridas comparativas del binario de auditoría registraron un pico de 8,73 MiB de memoria privada con solo el indicador y datos de demostración. La validación prolongada con periféricos físicos sigue pendiente. [Método y resultados](docs/RENDIMIENTO.md)

## Origen y agradecimientos

Radar de Batería nació inspirado en Battery Hub. Su enfoque de monitorizar periféricos de forma sencilla sirvió de punto de partida. A través de nuestro fork experimental y del proyecto Volt evolucionamos hacia una arquitectura con Rust, Tauri 2, Vue 3 y ventanas nativas de Windows. Agradecemos el trabajo de sus autores y colaboradores. [Battery Hub](https://github.com/battery-hub/battery-hub) · [Fork histórico](https://github.com/Krauser-alv/battery-hub)

El código propio se distribuye bajo MIT. Se conservan los avisos de Battery Hub y los recursos reutilizados. Las dependencias mantienen sus licencias. [Licencia](LICENSE) · [Atribuciones](LICENSE-BATTERY-HUB) · [Dependencias](docs/LICENCIAS-TERCEROS.md)

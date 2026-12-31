<p align="center"><img src="docs/logo.png" alt="" width="96"></p>

# Radar de Batería

[**Página oficial**](https://batteryradar.pages.dev/) · [English website](https://batteryradar.pages.dev/en/) · [Descargas / Downloads](https://github.com/Krauser-alv/radar-bateria/releases/tag/v1.3.1)

Radar de Batería muestra la carga de dispositivos compatibles. En Windows, el indicador flotante puede seguir visible con el panel cerrado. En Linux, el panel lee las baterías que el sistema expone mediante UPower. Los ajustes y las lecturas se guardan localmente.

## Radar de Batería 1.3 · Capturas / Screenshots

*Windows con datos de ejemplo · Windows with sample data*

| Español | English |
| :---: | :---: |
| **Dispositivos con la paleta Titanio** | **Devices with the Titanium palette** |
| [![Dispositivos con la paleta Titanio](docs/images-1.3.0/es/windows-devices-titanium-dark.webp)](docs/images-1.3.0/es/windows-devices-titanium-dark.webp) | [![Devices with the Titanium palette](docs/images-1.3.0/en/windows-devices-titanium-dark.webp)](docs/images-1.3.0/en/windows-devices-titanium-dark.webp) |

<details>
<summary>Salud, historial y ajustes / Health, history and settings</summary>

| Español | English |
| :---: | :---: |
| **Salud de batería y autonomía** | **Battery health and runtime** |
| [![Salud de batería y autonomía](docs/images-1.3.0/es/windows-health-dark.webp)](docs/images-1.3.0/es/windows-health-dark.webp) | [![Battery health and runtime](docs/images-1.3.0/en/windows-health-dark.webp)](docs/images-1.3.0/en/windows-health-dark.webp) |
| **Historial de descarga** | **Discharge history** |
| [![Historial de descarga](docs/images-1.3.0/es/windows-history-light.webp)](docs/images-1.3.0/es/windows-history-light.webp) | [![Discharge history](docs/images-1.3.0/en/windows-history-light.webp)](docs/images-1.3.0/en/windows-history-light.webp) |
| **Ajustes de apariencia** | **Appearance settings** |
| [![Ajustes de apariencia](docs/images-1.3.0/es/windows-settings-light.webp)](docs/images-1.3.0/es/windows-settings-light.webp) | [![Appearance settings](docs/images-1.3.0/en/windows-settings-light.webp)](docs/images-1.3.0/en/windows-settings-light.webp) |

</details>

## Novedades de la 1.3.1 / What’s new

En Windows, corregimos el icono del micrófono de los Logitech G733 que podía quedarse tachado después de reactivarlo. La tarjeta y el indicador flotante usan la misma lectura.

Si Windows y el receptor USB discrepan al iniciar y Radar todavía no puede confirmar el estado, la tarjeta muestra «Estado del micrófono desconocido» y el flotante omite el icono. El siguiente cambio de estado puede resolver la discrepancia.

Linux conserva el comportamiento de la 1.3.0. Para actualizar, busca actualizaciones en Ajustes o instala la misma edición con Radar cerrado. Si usas el ZIP portátil, conserva la carpeta `app/Volt-data`.

### English

On Windows, we fixed a Logitech G733 microphone icon that could stay crossed out after unmuting. The device card and floating overlay use the same reading.

When Windows and the USB receiver disagree at startup and Radar cannot confirm the state, the card shows an unknown microphone status and the overlay hides the icon. The next change can resolve the discrepancy.

Linux keeps the same microphone behavior as 1.3.0. Check for updates in Settings or close Radar and install the same edition. If you use the portable ZIP, keep the `app/Volt-data` folder.

## Instalación

| Sistema | Descargas | SHA-256 |
| --- | --- | --- |
| Windows x64 | [Instalador](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/Radar-de-Bateria-1.3.1-Windows-x64-Setup.exe) · [Portable EXE](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/Radar-de-Bateria-1.3.1-Windows-x64-Portable.exe) · [Portable ZIP](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/Radar-de-Bateria-1.3.1-Windows-x64-Portable.zip) | [Huellas de Windows](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/SHA256SUMS.txt) |
| Linux x86-64 · experimental | [DEB](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/Radar-de-Bateria-1.3.1-Linux-x86_64.deb) · [RPM](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/Radar-de-Bateria-1.3.1-Linux-x86_64.rpm) · [AppImage](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/Radar-de-Bateria-1.3.1-Linux-x86_64.AppImage) | [Huellas de Linux](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.1/SHA256SUMS-Linux.txt) |

### Windows x64

Windows 10 u 11 de 64 bits con Microsoft Edge WebView2 Runtime.

- **Instalador para Windows.** Ejecuta Setup.exe para instalar la aplicación para tu cuenta.
- **Portátil.** Extrae el ZIP o ejecuta el autoextraíble en una carpeta escribible. Abre **Radar de Batería.exe** y conserva la carpeta `app` junto al lanzador.
- **Actualización del portátil.** Cierra Radar y respalda `app/Volt-data`. Extrae la nueva versión en la carpeta que contiene el lanzador anterior. El instalador utiliza otra ubicación para los datos.

### Linux x86-64 · edición experimental

- **Debian y Ubuntu.** Instala el archivo `.deb` con el gestor de paquetes o con `sudo apt install ./Radar-de-Bateria-1.3.1-Linux-x86_64.deb`.
- **Fedora y distribuciones compatibles con sus dependencias.** Instala el archivo `.rpm` con `sudo dnf install ./Radar-de-Bateria-1.3.1-Linux-x86_64.rpm`.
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

En una prueba local de la 1.3.0 en Windows con el indicador activo y lecturas reales, Radar y WebView2 promediaron en conjunto 116,05 MB de memoria privada en foco y 116,69 MB con el panel minimizado. El consumo depende del equipo y del uso. [Método y resultados](docs/RENDIMIENTO.md)

## Origen y agradecimientos

Radar de Batería nació inspirado en Battery Hub. Su enfoque de monitorizar periféricos de forma sencilla sirvió de punto de partida. A través de nuestro fork experimental y del proyecto Volt evolucionamos hacia una arquitectura con Rust, Tauri 2, Vue 3 y ventanas nativas de Windows. Agradecemos el trabajo de sus autores y colaboradores. [Battery Hub](https://github.com/battery-hub/battery-hub) · [Fork histórico](https://github.com/Krauser-alv/battery-hub)

El código propio se distribuye bajo MIT. Se conservan los avisos de Battery Hub y los recursos reutilizados. Las dependencias mantienen sus licencias. [Licencia](LICENSE) · [Atribuciones](LICENSE-BATTERY-HUB) · [Dependencias](docs/LICENCIAS-TERCEROS.md)

<p align="center"><img src="docs/logo.png" alt="" width="96"></p>

# Radar de Batería

[**Página oficial**](https://batteryradar.pages.dev/) · [English website](https://batteryradar.pages.dev/en/) · [Descargas / Downloads](https://github.com/Krauser-alv/radar-bateria/releases/tag/v1.3.0)

Radar de Batería muestra la carga de dispositivos compatibles. En Windows, el indicador flotante puede seguir visible con el panel cerrado. En Linux, el panel lee las baterías que el sistema expone mediante UPower. Los ajustes y las lecturas se guardan localmente.

## Radar de Batería 1.3.0 · Capturas / Screenshots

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

## Novedades de la 1.3.0 / What’s new

Elige un dock flotante o un riel lateral desde Ajustes → Apariencia. Personaliza la paleta y el icono, o usa la búsqueda global para llegar directamente a una opción.

- Consulta el micrófono en la tarjeta del dispositivo y en el indicador. Radar puede leer el botón físico de los Logitech G733 cuando el receptor expone un informe compatible. En Linux se necesita acceso de lectura a hidraw. Si el estado es desconocido, la ausencia del icono no garantiza que el micrófono esté activo.
- Con opacidad inteligente, solo se resaltan al 100 % los dispositivos en estado crítico que no estén cargando. Los demás mantienen la opacidad elegida.
- En Windows, el ahorro de memoria del panel está activado de forma predeterminada. Esta opción experimental puede aumentar el uso de CPU en algunos equipos. Si prefieres la aceleración gráfica, desactiva **Ahorro de memoria del panel** en Ajustes → Apariencia, sal de Radar desde la bandeja y vuelve a abrirlo.

### Actualizar desde la 1.2.3

Busca actualizaciones en Ajustes o instala la misma edición con Radar cerrado. La actualización conserva el catálogo, los ajustes y el historial sujeto a tu política de retención. En el ZIP portátil conserva la carpeta `app/Volt-data`. Antes de cambiar de equipo o edición, guarda un respaldo.

### English

Choose a floating dock or a side rail in Settings → Appearance. Customize the palette and icon, or find a setting using global search.

- Compatible headsets show microphone status on the device card and the overlay. Radar can read the physical mute button on supported Logitech G733 receivers. Linux requires read access to hidraw. A missing icon does not mean the microphone is live.
- Smart opacity brings only critically low devices that are not charging to full opacity. Other devices keep your chosen setting.
- On Windows, the panel memory saver is on by default. This experimental setting may increase CPU usage on some computers. To use hardware acceleration, turn off **Panel memory saver** in Settings → Appearance, quit Radar from the system tray and reopen it.

To upgrade from 1.2.3, check for updates in Settings or close Radar and install the same edition. Your device list, preferences and history are preserved according to your retention settings. Keep `app/Volt-data` when updating a portable ZIP. Back up your data before switching computers or editions.

## Instalación

| Sistema | Descargas | SHA-256 |
| --- | --- | --- |
| Windows x64 | [Instalador](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/Radar-de-Bateria-1.3.0-Windows-x64-Setup.exe) · [Portable EXE](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/Radar-de-Bateria-1.3.0-Windows-x64-Portable.exe) · [Portable ZIP](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/Radar-de-Bateria-1.3.0-Windows-x64-Portable.zip) | [Huellas de Windows](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/SHA256SUMS.txt) |
| Linux x86-64 · experimental | [DEB](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/Radar-de-Bateria-1.3.0-Linux-x86_64.deb) · [RPM](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/Radar-de-Bateria-1.3.0-Linux-x86_64.rpm) · [AppImage](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/Radar-de-Bateria-1.3.0-Linux-x86_64.AppImage) | [Huellas de Linux](https://github.com/Krauser-alv/radar-bateria/releases/download/v1.3.0/SHA256SUMS-Linux.txt) |

### Windows x64

Windows 10 u 11 de 64 bits con Microsoft Edge WebView2 Runtime.

- **Instalador para Windows.** Ejecuta Setup.exe para instalar la aplicación para tu cuenta.
- **Portátil.** Extrae el ZIP o ejecuta el autoextraíble en una carpeta escribible. Abre **Radar de Batería.exe** y conserva la carpeta `app` junto al lanzador.
- **Actualización del portátil.** Cierra Radar y respalda `app/Volt-data`. Extrae la nueva versión en la carpeta que contiene el lanzador anterior. El instalador utiliza otra ubicación para los datos.

### Linux x86-64 · edición experimental

- **Debian y Ubuntu.** Instala el archivo `.deb` con el gestor de paquetes o con `sudo apt install ./Radar-de-Bateria-1.3.0-Linux-x86_64.deb`.
- **Fedora y distribuciones compatibles con sus dependencias.** Instala el archivo `.rpm` con `sudo dnf install ./Radar-de-Bateria-1.3.0-Linux-x86_64.rpm`.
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

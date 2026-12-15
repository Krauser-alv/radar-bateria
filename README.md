<p align="center"><img src="docs/logo.png" alt="" width="96"></p>

# Radar de Batería

Radar de Batería muestra la carga de periféricos compatibles en Windows. El indicador flotante nativo puede seguir visible con el panel cerrado. Los ajustes y las lecturas se guardan localmente.

![Panel Dispositivos en tema oscuro](docs/capturas/radar-oscuro.png)

[Captura en tema claro](docs/capturas/radar-claro.png)

## Instalación

Windows 10 u 11 de 64 bits con Microsoft Edge WebView2 Runtime. Descarga los paquetes en [GitHub Releases](https://github.com/Krauser-alv/radar-bateria/releases).

- **Instalador para Windows.** Ejecuta Setup.exe para instalar la aplicación para tu cuenta.
- **Paquete portátil.** Extrae el ZIP en una carpeta escribible y abre **Radar de Batería.exe**. Mantén junta la carpeta app con el lanzador. El portátil conserva sus datos junto al ejecutable.
- **Portátil autoextraíble.** Elige una carpeta escribible al ejecutar el archivo si prefieres extraer el mismo paquete sin abrir el ZIP.

## Uso

- En **Añadir dispositivo**, selecciona los periféricos que quieres seguir. **Dispositivos** muestra sus lecturas y abre el historial, con exportación CSV y registro de cambios de pilas.
- En **Ajustes → Indicador flotante**, elige el estilo, la opacidad y la posición. El atajo inicial es **Ctrl + Alt + B**. Para juegos, usa el modo ventana sin bordes.
- En bandeja, el indicador y las consultas pueden seguir activos con el panel cerrado. Los intervalos de XInput y de otros dispositivos se ajustan por separado.
- Las preferencias incluyen tema del sistema, claro u oscuro, tarjetas compactas, alias, orden y alertas configurables.

Consulta [los dispositivos y conexiones compatibles](docs/COMPATIBILIDAD.md).

## Datos y copias de seguridad

El portátil guarda los ajustes y el historial en **app/Volt-data**. La instalación usa la carpeta local del identificador **dev.krauser.volt**. La ruta se muestra en **Ajustes → Ayuda → Historial**. Cierra Radar antes de copiar o restaurar la carpeta completa. El historial SQLite puede contener también las preferencias cuando la escritura de settings.json no está disponible. Se conserva el formato de datos de Volt.

## Desarrollo y rendimiento

El panel usa Vue 3 y Tauri 2 con WebView2. Rust consulta las fuentes de batería, guarda los datos en SQLite y dibuja el indicador en Win32. [Arquitectura](docs/ARQUITECTURA.md)

Usa Node.js 22.12 o posterior, Rust estable, herramientas de compilación x64 y WebView2. Instala las dependencias con npm ci y ejecuta npm run dev para la vista simulada o npm run live para el panel nativo con datos portátiles de desarrollo. [Desarrollo y pruebas](CONTRIBUTING.md)

Las 36 corridas comparativas del binario de auditoría registraron un pico de 8,73 MiB de memoria privada con solo el indicador y datos de demostración. La validación prolongada con periféricos físicos sigue pendiente. [Método y resultados](docs/RENDIMIENTO.md)

## Origen y agradecimientos

Radar de Batería nació inspirado en Battery Hub. Su enfoque de monitorizar periféricos de forma sencilla sirvió de punto de partida. A través de nuestro fork experimental y del proyecto Volt evolucionamos hacia una arquitectura con Rust, Tauri 2, Vue 3 y ventanas nativas de Windows. Agradecemos el trabajo de sus autores y colaboradores. [Battery Hub](https://github.com/battery-hub/battery-hub) · [Fork histórico](https://github.com/Krauser-alv/battery-hub)

El código propio se distribuye bajo MIT. Se conservan los avisos de Battery Hub y los recursos reutilizados. Las dependencias mantienen sus licencias. [Licencia](LICENSE) · [Atribuciones](LICENSE-BATTERY-HUB) · [Dependencias](docs/LICENCIAS-TERCEROS.md)

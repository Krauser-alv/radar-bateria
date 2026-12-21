# Compatibilidad

| Fuente de Windows | Qué utiliza Radar |
| --- | --- |
| XInput | Hasta cuatro ranuras con los niveles que expone Windows. |
| Bluetooth clásico | Propiedades de batería del dispositivo activo cuando Windows las publica. |
| Bluetooth LE | Servicio de batería de periféricos emparejados y conectados. |
| HID inalámbrico | Informe de batería que expone el controlador de Windows. |
| Logitech G733 por USB | Lecturas HID++ de las variantes de receptor admitidas. Se observó un G733 físico al 100 % con renovaciones de lectura durante 90 segundos. |

La compatibilidad depende del modelo, su conexión y el controlador. La prueba con el G733 verificó lectura habitual mientras estaba activo. La suspensión y reconexión con hardware real siguen pendientes en uso cotidiano.

## Linux x86-64

Radar ofrece el panel de dispositivos, lecturas manuales, preferencias, historial SQLite y exportación CSV. Las lecturas automáticas proceden de UPower a través del bus del sistema. Solo están disponibles las baterías que UPower expone, como baterías internas, UPS y algunos ratones, teclados, mandos o audífonos. La bandeja requiere un entorno de escritorio que muestre indicadores de aplicaciones.

Radar usa la fecha de medición que informa UPower. Consultar varias veces la misma lectura no actualiza su fecha ni extiende el historial. Los datos sin fecha válida se descartan. Cuando una lectura supera el intervalo configurado para dispositivos más 45 segundos, el panel deja de contarla como activa y conserva lo que ya registró en el historial. Si falla la conexión o una consulta de UPower, el panel lo indica. Una búsqueda correcta puede terminar con la lista vacía.

En 1.1.0, el indicador flotante, el modo de juego automático, el atajo global, el inicio automático, XInput, la calibración HID y la lectura directa del receptor USB G733 corresponden a Windows. En Linux, el G733 solo aparece si el entorno expone su batería a través de UPower. La compatibilidad física en Linux está pendiente de verificación.

| Formato | Dependencias y entorno |
| --- | --- |
| DEB | Debian o Ubuntu con GTK 3, WebKitGTK 4.1, SQLite, Ayatana AppIndicator y UPower. Apt resuelve las dependencias declaradas. |
| RPM | Fedora con los equivalentes de GTK 3, WebKitGTK 4.1, SQLite, Ayatana AppIndicator y UPower. DNF resuelve las dependencias declaradas. |
| AppImage | Incluye las bibliotecas principales del panel. Necesita una sesión gráfica y UPower del sistema para lecturas automáticas. Si el sistema carece de FUSE, ejecuta el archivo con `--appimage-extract-and-run`. |

El flujo de GitHub Actions construye los paquetes en Ubuntu 22.04, verifica el contenido y las dependencias, instala el DEB con Apt y el RPM con DNF en Fedora. Las pruebas de arranque de los tres formatos usan una sesión gráfica virtual.

## Indicador Linux en desarrollo (1.2.0)

| Sesión | Estado de la implementación |
| --- | --- |
| X11 | Indicador nativo GTK/Cairo con posicionamiento, selección de elementos, transparencia cuando existe un compositor y paso de clics cuando GDK lo permite. Se verificó arranque sin panel, geometría y ausencia de foco en Openbox con Xvfb. |
| Wayland con Layer Shell | Se comprueba el protocolo en tiempo de ejecución. La biblioteca opcional libgtk-layer-shell.so.0 permite anclar el indicador a una salida. Verificado en Sway con backend headless. |
| Wayland sin Layer Shell | Alternativa de indicador compacto con ventana normal. Se detecta la ausencia del protocolo al iniciar. |
| KDE Plasma, Hyprland y GNOME | Compatibilidad real en esas sesiones de escritorio pendiente de pruebas específicas. |

El atajo global, el arrastre directo y la detección automática de pantalla completa permanecen disponibles en Windows. Linux ofrece las posiciones por pantalla y esquinas cuando el compositor lo permite. Los gestores de ventanas determinan el comportamiento con juegos en pantalla completa exclusiva.

En Linux, GTK Layer Shell es opcional y se busca en el sistema únicamente cuando GDK utiliza Wayland. La aplicación puede arrancar el panel sin esa biblioteca. Los formatos DEB, RPM y AppImage permanecen preparados para la futura validación de distribución. Las pruebas realizadas sobre Xvfb y compositores Wayland virtualizados se registran por separado de la compatibilidad con hardware y escritorios reales.

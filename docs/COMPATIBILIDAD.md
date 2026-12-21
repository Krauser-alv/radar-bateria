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


## Añadir dispositivo en 1.2.0

Abrir Añadir dispositivo o pedir una búsqueda actualiza la lista de accesorios. En Windows se consultan XInput, las propiedades Bluetooth de Windows, el servicio de batería BLE, Windows.Gaming.Input y el adaptador G733 disponible. La enumeración HID aporta candidatos y, cuando existen canales de informes de entrada compatibles, permite la calibración manual que ya ofrecía Radar. Los mandos con cable también se consultan mediante el informe nativo de batería si su controlador proporciona capacidades válidas. [Microsoft · XInput](https://learn.microsoft.com/en-us/windows/win32/api/xinput/ns-xinput-xinput_battery_information) · [Microsoft · Bluetooth y batería](https://learn.microsoft.com/en-us/windows-hardware/design/accessory-guidelines/bluetooth-accessory-guidelines/bluetooth-accessory-guidelines-battery-profiles-services) · [Microsoft · Informe de batería de mandos](https://learn.microsoft.com/en-us/uwp/api/windows.gaming.input.igamecontrollerbatteryinfo.trygetbatteryreport)

En Linux, UPower sigue proporcionando las lecturas de batería que el sistema recibe del kernel, los controladores y BlueZ. La búsqueda explícita también enumera metadatos de dispositivos HID USB en sysfs y ofrece seguimiento y lectura manual a los accesorios relevantes que no publican batería. Linux reconoce el receptor USB G733 por sus identificadores conocidos. Su lectura automática depende de UPower. [UPower · Propiedades de los dispositivos](https://upower.freedesktop.org/docs/Device.html) · [BlueZ · Battery1](https://github.com/bluez/bluez/blob/master/doc/org.bluez.Battery.rst) · [Logitech · G733](https://support.logi.com/hc/en-us/articles/17207077246871-Specification-G733)

La conexión física y la fuente de lectura se presentan por separado. Windows relaciona interfaces HID y Bluetooth por contenedor y dirección cuando el vínculo es inequívoco. Linux relaciona una entrada HID con UPower cuando la ruta nativa identifica ese mismo nodo. XInput solo proporciona un número de ranura. Los resultados de identidad incierta conservan entradas separadas, junto con los identificadores y los historiales anteriores. Desactivar las consultas Bluetooth mantiene activas las fuentes USB y XInput. Se conservan los intervalos independientes de 30 segundos.

Una lectura automática vigente, incluido el 0 %, prevalece sobre el respaldo manual del mismo identificador. Una vez detectada una fuente automática, perder la conexión muestra el estado sin lectura y conserva el último valor manual por separado. Se puede elegir **Solo automática** o **Siempre manual** en la tarjeta. Historial y autonomía utilizan observaciones de hardware. El indicador flotante muestra lecturas automáticas actuales de los dispositivos que las tienen seleccionadas.

En Windows se confirmó la detección de un receptor G733 físico con Bluetooth desactivado en Radar, sin respuesta de batería en esa sesión. En Linux se probaron UPower y la identificación USB con datos de prueba. Sigue pendiente repetir el ciclo de batería del G733 físico, validar un mando XInput activo, una lectura BLE física y probar receptores USB con hardware Linux. Que un accesorio aparezca en la búsqueda confirma su detección, mientras que la lectura automática requiere una fuente de batería compatible.

### Cobertura por ecosistema y vías futuras

| Ecosistema | Base disponible o vía documentada |
| --- | --- |
| Logitech G Series, LIGHTSPEED, Unifying y Bolt | El adaptador directo de Radar corresponde a G733 en Windows. Linux puede utilizar el dato de un controlador del sistema vía UPower. Solaar documenta otros receptores y modelos HID++ concretos, con licencia GPL-2.0. [Solaar](https://pwr-solaar.github.io/Solaar/index.html) · [Controlador HID++ de Linux](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-logitech-hidpp.c) |
| Microsoft Xbox y mandos compatibles | XInput y los informes del sistema son las vías actuales en Windows. El adaptador concreto y su controlador determinan la lectura. [Microsoft · XInput](https://learn.microsoft.com/en-us/windows/win32/api/xinput/ns-xinput-xinput_battery_information) |
| Sony DualShock y DualSense, Nintendo y 8BitDo | Los controladores PlayStation y Nintendo pueden publicar batería al kernel. Para algunos mandos 8BitDo, SDL documenta un adaptador específico y una API de energía. Queda validar cada combinación de modelo, firmware y conexión. [PlayStation](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-playstation.c) · [Nintendo](https://github.com/torvalds/linux/blob/master/drivers/hid/hid-nintendo.c) · [SDL 8BitDo](https://github.com/libsdl-org/SDL/blob/main/src/joystick/hidapi/SDL_hidapi_8bitdo.c) |
| SteelSeries Arctis, Corsair inalámbrico, Razer HyperSpeed y HyperX Cloud Wireless | HeadsetControl documenta implementaciones para modelos puntuales como Arctis 7P, Virtuoso XT/SE, BlackShark V2 Pro para PlayStation y Cloud II Wireless. Su implementación GPL-3.0 se consultó como referencia y requiere una decisión de licencia antes de cualquier integración. [HeadsetControl](https://github.com/Sapd/HeadsetControl) |
| ASUS ROG Wireless y Turtle Beach | Queda confirmar un proveedor de batería o una interfaz publicada por modelo y adaptador, con disponibilidad de hardware para verificarla. |
| Genéricos | Windows y UPower pueden publicar batería de periféricos compatibles. BLE utiliza el servicio estándar si el accesorio lo ofrece. La detección HID por sí sola permite monitoreo manual. [Microsoft · Battery Service](https://learn.microsoft.com/en-us/windows-hardware/design/accessory-guidelines/bluetooth-accessory-guidelines/bluetooth-accessory-guidelines-battery-profiles-services) |

Los adaptadores incorporados se mantienen en módulos Rust. Una futura ampliación puede aportar observaciones al catálogo mediante la misma estructura de identidad, conexión, fuente y nivel, con pruebas de lectura y reconexión por modelo.

# Arquitectura

Rust consulta XInput por separado de Bluetooth, HID y el receptor USB. El modelo conserva los dispositivos conocidos y marca como no elegibles para el indicador las lecturas vencidas. El historial SQLite agrupa lecturas consecutivas y conserva sesiones anteriores.

El panel Vue se abre bajo demanda con Tauri y WebView2. Cerrar a la bandeja libera su WebView. Los indicadores se dibujan en ventanas nativas Win32 con alfa por píxel. En modo normal dejan pasar los clics. El modo de edición admite arrastre a otro monitor y conserva el anclaje y la escala.

Las preferencias usan JSON con sustitución atómica y respaldo transaccional en SQLite. El panel conserva los cambios pendientes si Rust rechaza el guardado. Al reintentar combina las ediciones locales con la versión nativa vigente.

El historial de tarjetas toma una instantánea de lectura en SQLite y realiza la consulta agrupada fuera del bloqueo del modelo. Los datos y las identidades persistentes son compatibles con Volt.

## Desarrollo 1.2.0

Los catálogos locales español e inglés se comparten entre Vue y Rust. El idioma del panel se aplica mediante una preferencia reactiva; el idioma del sistema se obtiene mediante Windows o la configuración regional de Linux. Los identificadores, valores SQLite y el formato CSV se mantienen estables. Los menús nativos se actualizan cuando se guarda la preferencia.

El modelo común de indicadores construye grupos, dimensiones y posiciones a partir de las lecturas ya procesadas. Windows conserva Win32/GDI. Linux utiliza GTK3 y Cairo en el hilo gráfico, con una ventana nativa por elemento visible. En X11 se consultan las capacidades GDK y se solicita el estado encima de otras ventanas. En Wayland se carga opcionalmente la biblioteca GTK Layer Shell y se comprueba el protocolo antes de inicializar la superficie. Si falta, el usuario dispone de un indicador compacto nativo. El panel Vue mantiene sus mismos mecanismos de montaje bajo demanda y destrucción al cerrar.

La retención indefinida se representa con el valor 0. Las preferencias previas de retención se conservan. La copia de historial utiliza la API de respaldo SQLite, que incluye las transacciones comprometidas en el WAL. La restauración valida el archivo, crea una copia previa independiente, sustituye las lecturas en una transacción y conserva las preferencias vigentes. Los datos históricos y el catálogo se mantienen bajo claves estables.

La comprobación de versiones es opcional y manual o diaria cuando se activa la preferencia. Utiliza WinHTTP en Windows y libsoup, presente en WebKitGTK, en Linux. La petición HTTPS apunta a la API oficial de GitHub, sin identificadores del dispositivo ni autenticación. El resultado se limita a versiones estables y a un enlace conocido. La instalación de actualizaciones seguirá un proceso posterior con autenticidad verificada.

El modo `--app-review` se habilita en compilaciones de desarrollo de Tauri y utiliza un perfil separado con dispositivos e historial ficticios; `--review-large` genera 100 000 lecturas iniciales. Ninguno de estos datos forma parte de los paquetes publicados.

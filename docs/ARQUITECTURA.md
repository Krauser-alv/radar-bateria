# Arquitectura

Rust consulta XInput por separado de Bluetooth, HID y el receptor USB. El modelo conserva los dispositivos conocidos y marca como no elegibles para el indicador las lecturas vencidas. El historial SQLite agrupa lecturas consecutivas y conserva sesiones anteriores.

El panel Vue se abre bajo demanda con Tauri y WebView2. Cerrar a la bandeja libera su WebView. Los indicadores se dibujan en ventanas nativas Win32 con alfa por píxel. En modo normal dejan pasar los clics. El modo de edición admite arrastre a otro monitor y conserva el anclaje y la escala.

Las preferencias usan JSON con sustitución atómica y respaldo transaccional en SQLite. El panel conserva los cambios pendientes si Rust rechaza el guardado. Al reintentar combina las ediciones locales con la versión nativa vigente.

El historial de tarjetas toma una instantánea de lectura en SQLite y realiza la consulta agrupada fuera del bloqueo del modelo. Los datos y las identidades persistentes son compatibles con Volt.

## Desarrollo 1.2.0

Los catálogos locales español e inglés se comparten entre Vue y Rust. El idioma del panel se aplica mediante una preferencia reactiva; el idioma del sistema se obtiene mediante Windows o la configuración regional de Linux. Los identificadores, valores SQLite y el formato CSV se mantienen estables. Los menús nativos se actualizan cuando se guarda la preferencia.

El modelo común de indicadores construye grupos, dimensiones y posiciones a partir de las lecturas ya procesadas. Windows conserva Win32/GDI. Linux utiliza GTK3 y Cairo en el hilo gráfico, con una ventana nativa por elemento visible. En X11 se consultan las capacidades GDK y se solicita el estado encima de otras ventanas. En Wayland se carga opcionalmente la biblioteca GTK Layer Shell y se comprueba el protocolo antes de inicializar la superficie. Si falta, el usuario dispone de un indicador compacto nativo. El panel Vue mantiene sus mismos mecanismos de montaje bajo demanda y destrucción al cerrar.

La retención indefinida se representa con el valor 0. Los límites vigentes, incluidos los 90 días de instalaciones anteriores, se conservan y Ajustes muestra la alternativa indefinida. La copia utiliza la API de respaldo SQLite, que incluye las transacciones comprometidas en el WAL. La restauración valida el archivo, calcula las lecturas expuestas al límite vigente y pide confirmación si corresponde. Ambas modalidades crean un respaldo independiente. La modalidad completa sustituye historial, catálogo y preferencias compatibles en una transacción y conserva el consentimiento del equipo actual para consultar actualizaciones.

Historial y CSV comparten en Rust los períodos de 7, 30, 90, 180, 365 y 730 días y la opción de consultar todo. La vista usa una conexión SQLite de lectura bajo demanda. Envía totales, hasta 15 lecturas del conjunto o hasta 1.200 para la gráfica de un dispositivo. La exportación escribe progresivamente todas las lecturas de la selección desde SQLite y realiza un reemplazo del archivo al terminar.

La comprobación de versiones es opcional y manual o diaria cuando se activa la preferencia. Utiliza WinHTTP en Windows y libsoup, presente en WebKitGTK, en Linux. La petición HTTPS apunta a la API oficial de GitHub, sin identificadores del dispositivo ni autenticación. El resultado se limita a versiones estables y enlaces oficiales. Cuando se conoce el formato, solo un archivo para esa plataforma, arquitectura y formato habilita el aviso y el registro de versión notificada. Un formato desconocido conduce a la página de la publicación cuando existe algún archivo para la plataforma y arquitectura. En Linux, AppImage se reconoce mediante su entorno de ejecución y DEB o RPM por la propiedad de `/usr/bin/volt` registrada por el gestor correspondiente. [AppImage](https://docs.appimage.org/packaging-guide/environment-variables.html) · [dpkg-query](https://manpages.debian.org/trixie/dpkg/dpkg-query.1.en.html) · [RPM](https://rpm.org/docs/latest/man/rpm.8)

El modo `--app-review` se habilita en compilaciones de desarrollo de Tauri y utiliza un perfil separado con dispositivos e historial ficticios; `--review-large` genera 100 000 lecturas iniciales. Estas muestras y el botón de demostración se excluyen de las compilaciones de producción.

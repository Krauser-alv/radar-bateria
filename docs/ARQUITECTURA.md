# Arquitectura

Rust consulta XInput por separado de Bluetooth, HID y el receptor USB. El modelo conserva los dispositivos conocidos y marca como no elegibles para el indicador las lecturas vencidas. El historial SQLite agrupa lecturas consecutivas y conserva sesiones anteriores.

El panel Vue se abre bajo demanda con Tauri y WebView2. Cerrar a la bandeja libera su WebView. Los indicadores se dibujan en ventanas nativas Win32 con alfa por píxel. En modo normal dejan pasar los clics. El modo de edición admite arrastre a otro monitor y conserva el anclaje y la escala.

Las preferencias usan JSON con sustitución atómica y respaldo transaccional en SQLite. El panel conserva los cambios pendientes si Rust rechaza el guardado. Al reintentar combina las ediciones locales con la versión nativa vigente.

El historial de tarjetas toma una instantánea de lectura en SQLite y realiza la consulta agrupada fuera del bloqueo del modelo. Los datos y las identidades persistentes son compatibles con Volt.

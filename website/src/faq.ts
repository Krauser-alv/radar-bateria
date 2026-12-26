import type { Language } from './content'

export const faq: Record<Language, [string, string][]> = {
  es: [
    ['¿Qué dispositivos funcionan con Radar?', 'Mandos, audífonos, ratones y teclados compatibles por Bluetooth o receptor USB, además de baterías de portátiles. La lectura depende del modelo, la conexión y el controlador.'],
    ['¿Por qué no aparece la batería?', 'Activa el dispositivo y vuelve a buscar. Si usas un receptor USB, comprueba que esté conectado. Algunos receptores identifican el accesorio sin comunicar su carga. En ese caso puedes anotarla a mano.'],
    ['¿Qué significa el 100 % si no veo la salud?', 'El 100 % indica carga completa. En periféricos, Radar estima la autonomía a partir de varias descargas. Para medir el desgaste de una batería interna necesita las capacidades de diseño y de carga completa.'],
    ['¿Qué cambia entre Windows y Linux?', 'Windows admite XInput y el atajo global. Linux usa UPower para la carga y admite el indicador en X11 y Wayland con Layer Shell. En otros escritorios ofrece una vista compacta.'],
    ['¿Puedo usar Radar sin cuenta ni internet?', 'Sí. Es gratuito y guarda las lecturas y los ajustes en tu equipo. Las descargas y la búsqueda opcional de actualizaciones requieren internet.'],
    ['¿Cómo actualizo sin perder el historial?', 'Crea un respaldo en Ajustes → Datos y almacenamiento. Desde la 1.2.2 puedes actualizar dentro de Radar. En versiones anteriores, cierra la app e instala la misma edición. Si usas el portátil, conserva app/Volt-data.'],
  ],
  en: [
    ['Which devices work with Radar?', 'Supported controllers, headsets, mice and keyboards connected via Bluetooth or a USB receiver, plus laptop batteries. Readings depend on the model, connection and driver.'],
    ['Why is the battery level missing?', 'Wake the device and scan again. If you use a USB receiver, check that it is plugged in. Some receivers identify the accessory without reporting its charge. You can enter the level manually in that case.'],
    ['Why does Radar show 100% but no battery health?', '100% means fully charged. For peripherals, Radar estimates runtime from several discharges. To measure internal battery wear, it needs both design and full charge capacity.'],
    ['What differs between Windows and Linux?', 'Windows supports XInput and a global shortcut. Linux uses UPower for readings and supports the overlay on X11 and Wayland with Layer Shell. Other desktops offer a compact view.'],
    ['Can I use Radar offline without an account?', 'Yes. Radar is free and stores readings and preferences on your computer. Downloads and optional update checks require internet access.'],
    ['How do I update without losing my history?', 'Back up your data in Settings → Data and storage. From 1.2.2 you can update in Radar. With earlier versions, close Radar and install the same edition. For portable installations, keep app/Volt-data.'],
  ],
}

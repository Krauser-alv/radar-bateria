# Rendimiento

## 1.3.0 · Windows con el indicador activo

Se evaluó una compilación local optimizada con la configuración predeterminada del panel y lecturas reales. Se sumó la memoria privada de Radar y de sus procesos WebView2 en MB decimales. Después de 60 s de calentamiento se tomaron 25 muestras en dos minutos por estado. El indicador permaneció visible en las 50 muestras y al restaurar el panel.

| Estado del panel | Media antes del ajuste | Media con ahorro | Pico con ahorro |
| --- | ---: | ---: | ---: |
| En foco | 185,46 MB | 116,05 MB | 119,77 MB |
| Minimizado | 189,13 MB | 116,69 MB | 120,19 MB |

El equipo de prueba cumplió el objetivo de 160 MB en ambos escenarios. Los resultados pueden variar con el hardware, la escala de pantalla y la versión de WebView2. Esta medición breve no evalúa el consumo durante una jornada completa.

El ahorro experimental usa renderizado por software en Windows. Puede aumentar el uso de CPU. Para recuperar la aceleración gráfica, desactiva el ahorro en Ajustes → Apariencia, sal desde la bandeja y abre Radar de nuevo.

## Referencia histórica anterior a 1.0.0

En la auditoría anterior a 1.0.0 se completaron 36 corridas válidas entre el ZIP 0.5.0 y una compilación interna. Hubo tres corridas por versión y escenario, con un minuto de calentamiento y cinco de observación. El indicador y las tarjetas usaron datos de demostración cuando se requirieron lecturas estables.

| Escenario | Memoria media base, mediana (MiB) | Memoria media auditada, mediana (MiB) | Pico auditado (MiB) |
| --- | ---: | ---: | ---: |
| Bandeja | 5,60 | 5,54 | 6,53 |
| Solo indicador | 8,48 | 8,20 | 8,73 |
| Panel en foco | 184,94 | 183,72 | 225,57 |
| Panel minimizado | 184,38 | 187,25 | 221,86 |
| Panel sin foco | 184,39 | 183,60 | 189,59 |
| Uso activo | 229,49 | 229,00 | 240,28 |

La métrica es memoria privada del árbol de procesos. El escenario solo indicador registró cero procesos WebView2. Tras 20 cierres y reaperturas el panel volvió a liberar WebView2. En una comprobación posterior del desarrollo se completaron 60 alternancias del indicador con recursos estables en el proceso principal en seis puntos de control. El árbol con el panel abierto requiere una observación más larga.

En esa auditoría quedó pendiente medir el objetivo de 160 MB con periféricos reales. La prueba larga con el G733 perdió visibilidad del indicador y quedó fuera de la comparación. scripts/Measure-Volt.ps1 permite obtener mediciones temporales fuera de la aplicación.

# Rendimiento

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

El límite objetivo de 160 MB con periféricos reales sigue pendiente. La prueba larga con el G733 perdió visibilidad del indicador y quedó fuera de la comparación. scripts/Measure-Volt.ps1 permite obtener mediciones temporales fuera de la aplicación.

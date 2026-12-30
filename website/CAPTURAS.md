# Capturas y revisión local

## Recursos de la interfaz 1.3.0

La web utiliza exclusivamente el conjunto `public/images-1.3.0/`. Los archivos en español están en la raíz del conjunto y los de inglés en `en/`.

- **Portada y galería:** capturas Windows WebView2 de la interfaz real, tomadas con un perfil de revisión y dispositivos ficticios. Las 28 imágenes originales coinciden por SHA-256 con las entregadas en `Radar-Capturas-130`.
- **Personalización:** Titanio, Azul y Violeta, con tema claro y oscuro. Se cargan bajo demanda y la ampliación utiliza la captura completa (1200 × 900).
- **Indicador nativo:** cuatro capturas nuevas de la ventana Win32 de la instancia 1.3.0 de revisión, 385 × 280, con mando, ratón, teclado y auriculares ficticios. Se configuraron español/inglés y tema claro/oscuro en un perfil exclusivo. El indicador nativo conserva su superficie oscura en ambas configuraciones observadas; el fondo neutro de la toma corresponde al tema. La interfaz y las lecturas proceden del ejecutable, sin recreación gráfica.
- **Tarjetas sociales:** dos composiciones PNG 1200 × 630 con el logotipo, la captura actual de Dispositivos y la captura auténtica del indicador nativo, en cada idioma. Open Graph y Twitter Cards apuntan a estas imágenes.

Las tomas de panel tienen variantes WebP de 480 × 360 para el `srcset`; el indicador tiene variantes de 240 px de ancho. La ampliación muestra el archivo grande. El catálogo y los paquetes candidatos se mantienen fuera de los recursos públicos.

## Capturas pendientes

La galería muestra Windows. Las capturas reales de Linux 1.3.0 siguen pendientes, por lo que la compatibilidad de Linux se describe en las funciones, descargas y tabla de compatibilidad. Cuando existan las tomas, incorporar las variantes de Linux en ambos idiomas y temas y reintroducir su selector visual.

## Revisión local de la distribución

La vista de revisión puede mostrar los seis archivos candidatos de la versión 1.3.0 sin alterar el catálogo oficial. Con Node y las dependencias de la web instaladas:

```powershell
$env:RADAR_PREVIEW_PACKAGES = 'C:\Users\USER\Documents\Codex\Radar-Final-130\candidato'
node audit/review.mjs
```

Abre http://localhost:4180/radar-bateria/es/. El servidor escucha exclusivamente en loopback, valida las seis huellas SHA-256 y sirve sus archivos mediante rutas locales. La compilación de producción continúa usando `src/releases.json` y las descargas oficiales sincronizadas desde GitHub. Las rutas locales y el catálogo candidato se crean únicamente en el servidor de revisión.

## Sustitución de recursos

Mantén los nombres actuales, los dos idiomas, los temas y las variantes reducidas. Ejecuta `npm run build` y comprueba las imágenes ampliadas y los metadatos sociales. Usa únicamente capturas de la interfaz real con datos de demostración.

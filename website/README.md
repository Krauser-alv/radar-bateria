# Radar de Batería · Website

Página oficial bilingüe, con Vue 3, TypeScript y Vite. La web vive en su propio directorio con dependencias y ciclo de compilación independientes. La aplicación de escritorio conserva su código y configuración.

## Desarrollo local

Requiere Node.js 22 y npm. Desde la carpeta `website`:

```sh
npm ci
npm run dev
```

- Vista raíz y detección del idioma: http://localhost:4173/radar-bateria/
- Español: http://localhost:4173/radar-bateria/es/
- English: http://localhost:4173/radar-bateria/en/

La recarga en vivo se limita a los archivos de la web.

```sh
npm test
npm run check
npm run build
npm run preview
```

La compilación genera HTML estático en la raíz y en las dos rutas de idioma. Vue hidrata los componentes interactivos sobre ese HTML. Los estilos iniciales y el tema se resuelven antes de montar la app. La fase de verificación comprueba contenido, idiomas, metadatos, navegación por anclas, identificadores y recursos locales.

## Datos de descargas

El archivo `src/releases.json` es la última instantánea válida de GitHub Releases. Incluye versiones, notas de publicación en texto seguro, fecha, archivos, tamaño y SHA-256. Se puede refrescar con:

```sh
npm run sync
```

El comando consulta todas las publicaciones del repositorio oficial y asocia los archivos con sus manifiestos SHA256SUMS. Comprueba los digests de GitHub cuando existen. Un refresco fallido conserva la instantánea anterior. Con `--strict` devuelve un error y permite impedir un despliegue incompleto. El navegador usa el catálogo incorporado en la compilación.

### Metadatos públicos

La compilación genera `dist/data/latest.json` y `dist/data/releases.json` a partir del mismo catálogo. Ambos declaran `schemaVersion: 1` y `stable` con el identificador semántico de versión. El primero contiene `release` para la versión estable y el segundo `versions` para el historial. Cada publicación incluye `version`, `title`, `url`, `date` (UTC ISO-8601), `preview`, `notes` (tipo y texto, en español) y `assets`; cuando el cuerpo de la release separa el inglés con un encabezado `## English`, incluye además `notesEn` con esas notas en inglés. Los archivos incluyen `platform`, `arch`, `format`, `file`, `url`, `bytes` y `sha256` (minúsculas o null cuando no está disponible).

Las rutas de publicación son `/data/latest.json` y `/data/releases.json`. Una revisión del catálogo que retroceda la versión estable o pierda archivos ya publicados se rechaza y conserva la instantánea anterior. Las incorporaciones posteriores de archivos en una publicación existente se sincronizan de forma normal. Estos documentos son metadatos informativos. Un futuro sistema de instalación automática requerirá autenticidad adicional mediante firmas verificadas por el aplicativo.

## Idiomas y capturas

- `src/content.ts` y `src/faq.ts` contienen la redacción española e inglesa. TypeScript comprueba que ambos idiomas tengan las mismas propiedades.
- `src/release-translations.json` contiene las traducciones inglesas revisadas de versiones anteriores (1.0.0 a 1.2.3). Las releases con `notesEn` usan directamente su sección inglesa oficial. Si se modifica una nota oficial o se publica una versión aún sin traducción revisada ni sección inglesa, se presenta el original en español con su idioma identificado.
- `public/images-1.3.0/` contiene las capturas de la interfaz, indicador nativo y tarjetas sociales actuales. Consulta [CAPTURAS.md](CAPTURAS.md) para el inventario y la revisión local.
- `src/content.ts` define `previewAvailability` para la vista «Prueba el aspecto de Radar»: por ahora solo hay variantes de Dispositivos. Si falta una toma, se quita de esa lista y la demostración oculta e indica la variante.
- `CAPTURAS.md` enumera el inventario integrado, las capturas pendientes de Linux y los pasos para añadir o reemplazar archivos.
- `public/icons/` contiene el logo oficial y el favicon original.
- Para una actualización pública, reemplazar las capturas solo después de publicar la versión correspondiente. Comprobar visualmente que no muestran nombres, rutas, identificadores ni datos personales.

## Publicación

La web oficial se publica en [Cloudflare Pages](https://batteryradar.pages.dev/) desde `main`, con el directorio raíz `website`, salida `dist` y el comando siguiente.

```sh
npm run sync && RADAR_WEBSITE_BASE=/ RADAR_WEBSITE_URL=https://batteryradar.pages.dev/ npm run build
```

Cloudflare sincroniza el catálogo durante cada compilación. El flujo Radar Website compara el commit público (`/data/commit.txt`) y la huella del catálogo (`/data/releases.json`) con la compilación validada. Tras un cambio de la web en `main`, da un minuto de margen a la integración nativa. Las publicaciones y ediciones de versiones, las revisiones programadas y las ejecuciones manuales también comprueban el catálogo, aunque el código no haya cambiado.

Si detecta diferencias, el flujo solicita una compilación de `main` mediante el secreto de Actions `CLOUDFLARE_PAGES_DEPLOY_HOOK` del proyecto `batteryradar`. Verifica el sitio público antes de declarar éxito. Si se rota el enlace en Cloudflare Pages, actualiza el secreto del repositorio y ejecuta Radar Website en `main`. Evita guardar el enlace en código o registros.

El flujo `.github/workflows/radar-website.yml` conserva los enlaces de GitHub Pages. Después de validar la web, ejecuta `node scripts/github-redirects.mjs` solo en la copia de GitHub Pages. Este paso sustituye las tres páginas HTML por redirecciones y conserva las imágenes y los catálogos JSON. Mantén activa la variable `RADAR_WEBSITE_PUBLISH=true` para publicar estos cambios.

## Funciones de seguridad y accesibilidad

Los enlaces de los paquetes se validan contra la ruta exacta del repositorio. El contenido externo se presenta como texto de Vue, sin inyección de HTML. La web utiliza CSP, recursos locales, almacenamiento local para tema e idioma y sin integración de rastreadores. Las notas de privacidad distinguen la aplicación del alojamiento de Cloudflare y las descargas de GitHub.

La navegación, pestañas de imagen y acordeones cuentan con controles semánticos y estados accesibles. Los movimientos de radar respetan la reducción de movimiento y se detienen fuera de pantalla. La verificación automatizada del navegador se debe completar antes de declarar que se alcanza WCAG 2.2 AA o los objetivos Lighthouse.

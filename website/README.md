# Radar de Batería · Website

Página oficial bilingüe, con Vue 3, TypeScript y Vite. La web vive en su propio directorio con dependencias y ciclo de compilación independientes. La aplicación de escritorio conserva su código y configuración.

## Desarrollo local

Requiere Node.js 22 y npm. Desde la carpeta `website`:

```sh
npm ci
npm run dev
```

- Vista raíz y detección del idioma: http://127.0.0.1:4173/radar-bateria/
- Español: http://127.0.0.1:4173/radar-bateria/es/
- English: http://127.0.0.1:4173/radar-bateria/en/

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

## Idiomas y capturas

- `src/content.ts` y `src/faq.ts` contienen la redacción española e inglesa. TypeScript comprueba que ambos idiomas tengan las mismas propiedades.
- Las notas de publicación conservan su idioma original e indican esta condición en inglés. Las traducciones editoriales futuras se pueden asociar a la versión únicamente tras revisar el contenido publicado.
- `public/images/` contiene capturas reales del aplicativo en WebView2 y WebKitGTK, convertidas a WebP. Proceden de las pruebas aisladas de la serie 1.1.0 con datos ficticios. El indicador corresponde a una captura real previa de la serie 1.0 de desarrollo. Antes de publicar la web conviene sustituir ese recurso por una captura del indicador de la edición estable 1.1.0 y revisar el selector de ejemplos en las capturas de Salud.
- `public/icons/` contiene el logo oficial y el favicon original.
- Para una actualización pública, reemplazar las capturas solo después de publicar la versión correspondiente. Comprobar visualmente que no muestran nombres, rutas, identificadores ni datos personales.

## Publicación

El flujo `.github/workflows/radar-website.yml` comprueba los cambios y prepara GitHub Pages. La variable de repositorio `RADAR_WEBSITE_PUBLISH` debe habilitarse expresamente cuando se apruebe la publicación. Mientras esté ausente o tenga otro valor, el trabajo de despliegue permanece desactivado.

Tras esa aprobación, configurar GitHub Pages para usar GitHub Actions. El flujo solo despliega la rama principal o un evento de release cuyo checkout apunta a la rama principal. Admite ejecución manual, cambios de la web, publicación o edición de releases y sincronización periódica. Ante un error de sincronización, la compilación y el despliegue se detienen y la página pública anterior conserva su estado.

Para un futuro dominio propio, configurar `RADAR_WEBSITE_BASE` y `RADAR_WEBSITE_URL` durante la compilación. Conservar la barra final en ambos valores.

## Funciones de seguridad y accesibilidad

Los enlaces de los paquetes se validan contra la ruta exacta del repositorio. El contenido externo se presenta como texto de Vue, sin inyección de HTML. La web utiliza CSP, recursos locales, almacenamiento local para tema e idioma y sin integración de rastreadores. Las notas de privacidad distinguen la aplicación del alojamiento de GitHub.

La navegación, pestañas de imagen y acordeones cuentan con controles semánticos y estados accesibles. Los movimientos de radar respetan la reducción de movimiento y se detienen fuera de pantalla. La verificación automatizada del navegador se debe completar antes de declarar que se alcanza WCAG 2.2 AA o los objetivos Lighthouse.

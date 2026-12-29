# Tareas de LectorInteractivo

Plan asociado [Lector de libros interactivos para Windows](../plan/lector-libros-interactivos.md). Los números de apartado remiten a «Implementación y aceptación». Los contratos, límites y criterios del plan rigen las tareas.

## [x] T1. Preparar el proyecto y validar el manifiesto

Plan §1. Dependencias ninguna. Archivos `package.json`, configuración de TypeScript, `src/format/manifest.ts` y `tests/fixtures/book.json`.

- [x] Configurar npm, TypeScript y los comandos de comprobación que se usarán durante el desarrollo.
- [x] Definir `BookManifest` y `BookPage` e implementar `parseManifest(bytes)` con la versión, el tamaño, los tipos, las rutas, los identificadores y la página inicial especificados en el plan.
- [x] Guardar el JSON del plan en `tests/fixtures/book.json`, comprobarlo con `parseManifest` y cubrir JSON inválido, versión desconocida, identificadores o rutas repetidos y página inicial ausente. El lector y la CLI consumirán el mismo validador.

## [x] T2. Leer el contenedor ZIP64 por entrada

Plan §1. Depende de T1. Archivo `src/main/book/archive.ts`.

- [x] Implementar `openArchive(path, signal)`, `getEntry`, `readEntry` y `close` con `yauzl`. Mantener el índice y el descriptor del archivo abierto para lecturas posteriores.
- [x] Validar el contenedor y las referencias del manifiesto. Aplicar los límites, los métodos admitidos y la validación de nombres, tipos, posiciones y tamaños indicada en el plan.
- [x] Verificar en un libro pequeño el flujo completo, los subrangos STORE, el cierre y la cancelación. Cubrir archivo truncado, entrada repetida y ruta de página ausente. Confirmar que las entradas se sirven sin extraer el archivo a disco.

## [x] T3. Empaquetar libros y demostrar el acceso directo a 5 GiB

Plan §1. Depende de T1 y T2. Archivos `tools/pack.ts` y `package.json`.

- [x] Implementar `npm run pack:book -- <carpeta> <salida.libi>` con `yazl`, validación compartida y selección STORE o DEFLATE acorde al formato. Crear la salida mediante un temporal y conservar el archivo previo si la ruta ya existe o el empaquetado falla.
- [x] Empaquetar un libro pequeño y comprobar que la salida abre con `openArchive`. Verificar también los códigos de salida, la limpieza del temporal y la conservación del archivo previo.
- [x] Generar un libro de 5 GiB durante la comprobación e instrumentar los bytes leídos al abrir el manifiesto y saltar a una página. Confirmar que no se leen los recursos ajenos a la página y que el lector accede a entradas ubicadas más allá de los primeros 4 GiB.

## [x] T4. Servir páginas y multimedia en una vista aislada

Plan §2. Depende de T2 y T3. Archivos `src/main/index.ts`, `src/main/book/protocol.ts` y `src/main/book/view.ts`.

- [x] Registrar `libi://<openId>/<ruta>` en la sesión de contenido. Resolver recursos usando el índice de `BookArchive`. Implementar MIME, validación de origen y método y cancelación de flujos.
- [x] Implementar `GET` y `HEAD`, el rango simple para STORE y las respuestas `200`, `206`, `403`, `404`, `405` y `416` descritas en el plan. Comprobar los encabezados y los bytes devueltos en los rangos inicial, abierto y de sufijo.
- [x] Crear `createBookView()` con Chromium, un origen nuevo por apertura, sandbox, política de contenido, separación de la interfaz y restricciones de red, permisos y navegación. Confirmar la carga de CSS, JS y SVG relativos y el salto en un vídeo local.

## [x] T5. Verificar el aislamiento y el cierre en Windows

Plan §2. Depende de T4. Archivos `src/main/book/view.ts`, `src/main/book/protocol.ts` y `src/main/index.ts` para cualquier corrección que revele la comprobación.

- [x] Verificar que la vista de contenido carece de acceso a Node, al puente de la interfaz y a archivos locales, y deniega permisos, descargas, navegación externa, ventanas nuevas, acceso a recursos de otro libro y salida de red fuera del protocolo local. Registrar las pruebas de Fetch, WebSocket y WebRTC con la red disponible y verificar el aislamiento y la limpieza de localStorage e IndexedDB según «Aislamiento».
- [x] Con una vista de prueba, comprobar la carga local sin conexión, la cancelación de lecturas y la liberación de recursos al cerrar. Ejecutar las cargas acotadas de CPU y memoria del plan, registrar el consumo y confirmar que el anfitrión puede cerrar la vista durante cada carga. La recuperación desde la interfaz se verifica en T7.

**IMPORTANTE REVISAR** antes de distribuir el lector. Si una comprobación exige cambiar la arquitectura de aislamiento aprobada, actualizar primero el plan según `RSDD.md`.

## [x] T6. Coordinar navegación y guardar el progreso

Plan §3. Depende de T4 y T5. Archivos `src/main/book/controller.ts`, `src/main/book/progress.ts`, `src/shared/reader.ts`, `src/preload/index.ts` y `src/main/index.ts`.

- [x] Implementar `BookController`, `ReaderState` y el puente `window.reader` con los canales del plan y validación de emisor y argumentos. El controlador gestiona el selector, apertura, cambio y cierre de libro, además de los vínculos a páginas declaradas. Incluir `setTopInset`, validar `reader:set-top-inset` y aplicar los límites de la vista descritos en «Interfaz de lectura» al recibir medidas, redimensionar y recrear la vista.
- [x] Aplicar la generación de navegación para que un salto antiguo no sustituya la página vigente. Mantener el libro activo si se cancela el selector o falla la validación del siguiente. Detectar cambios observables en el archivo durante su uso.
- [x] Implementar lectura y escritura atómica del progreso por UUID. Comprobar que se retoma la última página cargada correctamente y que se usa la inicial al faltar el progreso, estar dañado o apuntar a una página eliminada. Simular un fallo de escritura y verificar que `warning` contiene `PROGRESS_SAVE_FAILED` sin perder la página ni cambiar `ready`. Comprobar que se limpia al guardar o cerrar y que una escritura antigua no altera otra apertura.

## [x] T7. Construir y comprobar la interfaz del lector

Plan §3. Depende de T6. Archivos `src/reader/index.html`, `src/reader/index.ts` y `src/reader/styles.css`.

- [x] Conectar la interfaz al puente para abrir y cerrar un libro, seleccionar una entrada del índice, avanzar o retroceder y reintentar un destino. Mostrar página actual, carga y errores de forma accesible. Verificar navegación por teclado y foco visible. Medir la barra y el índice con `ResizeObserver` y enviar la altura por `setTopInset`. Verificar que la vista no tapa controles al desplegar, plegar o redimensionar, incluso con un índice largo. Comprobar el anuncio accesible de un fallo de guardado sin bloquear la lectura.
- [x] Aplicar el texto mínimo descrito en «Interfaz de lectura». Verificar que la pantalla inicial ofrece «Abrir libro», que el título aparece una sola vez durante la lectura y que cada icono tiene nombre accesible y ayuda al recibir el foco o pasar el puntero. Mantener el menú de la aplicación como punto de integración futuro del Modo edición.
- [x] Comprobar el recorrido de extremo a extremo con un libro real. Cubrir saltos rápidos, apertura inválida con libro activo, cierre y reapertura y cancelación del selector. Detener el proceso de contenido, verificar que la barra y el índice siguen operativos y que «Reintentar» recrea la vista con los límites correctos y carga el destino. Comprobar también que se puede elegir otra página tras el fallo.

## [x] T8. Crear el libro de IA desde cero y empaquetar la aplicación

Plan §4. Depende de T3 y T7. Rutas `examples/ia-desde-cero/`, `package.json` y configuración de Electron Forge.

- [x] Crear *Inteligencia artificial desde cero* con portada y lecciones progresivas de fundamentos de IA, aprendizaje automático, redes neuronales y aprendizaje profundo, e IA generativa y modelos de lenguaje. Implementar los ejercicios, la animación SVG y los vídeos locales definidos en el alcance del plan.
- [x] Generar el `.libi` con la CLI, comprobar que el archivo final mide entre 225 000 000 y 275 000 000 bytes, inclusive y empaquetar la app para Windows x64. Abrir la obra desde la aplicación empaquetada con el equipo desconectado, recorrer todas las lecciones, comprobar sus ejercicios y saltar a una posición intermedia de un vídeo. Repetir todas las comprobaciones de «Aislamiento» y registrar los resultados para el binario distribuible.

## [x] T9. Medir saltos de página en un libro de 5 GiB

Plan §4. Depende de T8. Usar la CLI de T3 y el ejecutable empaquetado de T8. Crear `tools/measure-reader.ps1` con Windows UI Automation y `System.Diagnostics.Stopwatch` según el protocolo del §4.

- [x] Generar el libro de referencia de 5 GiB con al menos 250 páginas, hasta 2 MiB de recursos de arranque por página medida y multimedia pesada en STORE. Incluir en cada destino el botón accesible identificado por página y el indicador «Pendiente»/«Listo». Registrar en `resultados/entorno.txt` equipo, versión de Windows, SSD y compilación.
- [x] Medir 30 saltos a destinos distintos sin visitas previas distribuidos por el archivo, sin caché de aplicación para la página elegida y con el libro abierto. Cronometrar desde la selección hasta que la página se muestre y su control responda a un clic automatizado. Detener la medición al aparecer «Listo» para el destino elegido. Registrar la apertura en `resultados/entorno.txt` y las muestras, memoria y bytes leídos en `resultados/lectura.csv`. Invalidar la serie ante fallos o saltos de más de 30 s.
- [x] Comprobar que el percentil 95 (valor 29 de los 30 tiempos válidos ordenados de menor a mayor) es de 1 s o menos en el equipo registrado. Si se supera, identificar el coste de lectura, renderizado o arranque del código y mantener pendiente la aceptación del apartado.

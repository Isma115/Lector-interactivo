# Lector de libros interactivos para Windows

Plan para revisión. Todas las casillas corresponden a trabajo de implementación.

## Punto de partida

`especi.txt` pide un formato nuevo para documentos grandes, con interacción, UI y animaciones SVG, y un lector que permita recorrerlos página a página. La carpeta del proyecto contiene documentación y carece de código, almacén de datos y pila técnica existente. Las rutas y símbolos de implementación de este plan son nuevos.

Está confirmado que la primera versión será una aplicación de escritorio para Windows que abra libros locales y funcione sin conexión. El libro debe poder contener página a página una miniaplicación web, incluidos ejemplos de simulación. Se toma un libro de 5 GiB y el acceso a una página en un segundo como caso de referencia medible.

## Alcance de la primera versión

El usuario abre un archivo `.libi`, consulta su índice y puede elegir cualquier página, avanzar, retroceder o volver al índice. Al reabrir el libro se recupera la última página que se cargó correctamente. Una página puede presentar texto, imágenes, SVG animado y código JavaScript propio. Los recursos compartidos se empaquetan una sola vez. Un vídeo se puede cargar al solicitarlo y reproducir desde un punto intermedio.

El libro de ejemplo, **Inteligencia artificial desde cero**, tendrá un tamaño objetivo de 250 MB en su archivo `.libi` final. Se aceptan de 225 a 275 MB (±10 %), ambos extremos incluidos, medidos como 225 000 000 a 275 000 000 bytes. Empezará con una portada que permita iniciar el recorrido sin conocimientos previos de programación ni de estadística. Sus lecciones introducirán los conceptos antes de usarlos en los siguientes ejercicios.

| Lección | Interacción |
| --- | --- |
| Qué es la IA | Resolver una misma clasificación con reglas escritas y con un modelo que aprende de ejemplos. |
| Datos y aprendizaje automático | Entrenar un clasificador con un conjunto pequeño de datos incluido en el libro. Probarlo con ejemplos reservados y observar qué ocurre cuando memoriza el entrenamiento. |
| Redes neuronales y aprendizaje profundo | Cambiar los pesos de una neurona y avanzar por una animación SVG del entrenamiento de una red pequeña para ver cómo cambian sus predicciones y su error. |
| IA generativa y modelos de lenguaje | Elegir el siguiente fragmento de texto en una demostración que predice a partir de frecuencias y ver cómo distintas elecciones producen continuaciones diferentes. Explicar cómo esa idea se relaciona con los modelos de lenguaje actuales. |

El libro incluirá vídeos explicativos locales con salto a posiciones intermedias. Las interacciones se ejecutarán con JavaScript y datos incluidos en el `.libi`, sin conexión. La CLI de empaquetado convierte la carpeta fuente en un libro que abre el lector.

La tienda, las cuentas, la sincronización, la importación de EPUB y los libros remotos se sitúan fuera de esta versión. La aplicación recuerda la página. Las variables de la simulación se reinician al volver a cargarla.

### Interfaz de lectura

La página del libro ocupa el área principal. La barra del lector muestra el título del libro una sola vez y usa iconos para abrir, cerrar, mostrar el índice y pasar de página. Cada icono tiene nombre accesible y una ayuda breve al pasar el puntero o recibir el foco. El índice desplegable muestra los títulos de las páginas y resalta la actual. En la pantalla inicial basta la acción «Abrir libro». Durante la carga o ante un fallo se muestra únicamente el estado necesario y, cuando proceda, la acción «Reintentar». Este criterio se aplica a los controles del lector. Cada autor decide el contenido de sus páginas.

La barra y el índice desplegable ocupan espacio encima de la página. El índice tiene desplazamiento interno y una altura máxima del 40 % del área cliente. En `src/reader/index.ts`, un `ResizeObserver` mide el borde inferior del bloque de controles al iniciar, desplegar, plegar o redimensionar. Con zoom de la interfaz fijo al 100 %, envía la altura redondeada hacia arriba en píxeles lógicos mediante `window.reader.setTopInset(height: number): void` (canal `reader:set-top-inset`, envío unidireccional). El proceso principal valida el marco emisor y exige un entero seguro no negativo.

En `src/main/index.ts`, al recibir la medida, cambiar el tamaño de la ventana o recrear la vista, se toman el ancho y alto del área cliente y se limita la medida a ese alto. Se aplica `setBounds({ x: 0, y: margen, width: ancho, height: alto - margen })` a la vista. Se oculta hasta la primera medida y cuando no queda espacio. El contenido nunca debe tapar los controles ni el índice.

### Espacio reservado para el Modo edición

El mismo programa podrá alternar entre lectura y edición. Se reserva el menú de la aplicación como punto de entrada, con la denominación «Modo edición» y una acción para volver a la lectura. El menú de la primera versión mostrará las acciones disponibles. La vista aislada de las páginas se conserva como superficie de lectura y podrá reutilizarse para la vista previa. Las futuras operaciones de edición deberán pasar por la interfaz de la aplicación y su propio contrato. El alcance de la edición y el guardado se detallarán en un plan específico antes de implementarlos.

| Escenario | Resultado observable |
| --- | --- |
| Primera apertura válida | Aparece el índice y se muestra la página inicial. |
| Reapertura y salto desde el índice | Se recupera la página guardada y se puede saltar directamente a la página elegida. |
| Salto mientras existe otra carga pendiente | Solo el destino más reciente puede marcarse como activo y guardarse como progreso. |
| Simulación y búsqueda en vídeo con el equipo desconectado | Los controles responden y el vídeo puede saltar a otra posición usando el archivo local. |
| Formato desconocido, manifiesto roto o entrada de página ausente | Se explica el motivo y el usuario puede escoger otro archivo. |
| Error al leer una página, recurso ausente o proceso de contenido detenido | El índice sigue disponible. El usuario puede reintentar o elegir otra página. |
| Cancelación del selector | Se conserva el libro abierto y su página. |

## Decisiones de diseño

- **Aplicación.** Electron y TypeScript con npm, una interfaz HTML/CSS propia y un ejecutable para Windows x64 generado con Electron Forge. Chromium proporciona HTML, CSS, JS, SVG y Canvas. El contenido se aloja en un `WebContentsView` independiente de la interfaz del lector. Cada apertura recibe un origen distinto dentro de una sesión de contenido en memoria. [WebContentsView](https://www.electronjs.org/docs/latest/api/web-contents-view) · [Seguridad de Electron](https://www.electronjs.org/docs/latest/tutorial/security) · [Electron Forge](https://www.electronforge.io/)
- **Contenedor.** `.libi` v1 usa ZIP con soporte ZIP64 y un manifiesto propio. Se usa `yauzl` para leer el directorio central y abrir entradas por posición. El lector conserva abierto el archivo y sirve recursos en streaming. [Documentación de yauzl](https://github.com/thejoshwolfe/yauzl) · [Precedente de lectura selectiva en WACZ](https://specs.webrecorder.net/wacz/1.2.0/)
- **Autoría.** Una carpeta con el manifiesto y los recursos es la fuente editable. Una CLI con `yazl` produce el archivo distribuible, incluido ZIP64 cuando corresponde. El archivo publicado es de solo lectura para el reproductor. El manifiesto declara la navegación. El libro ejecuta código de página dentro del navegador integrado. [Documentación de yazl](https://github.com/thejoshwolfe/yazl)
- **Progreso.** Se guarda localmente por identificador estable del libro. Una revisión puede conservar el punto de lectura si mantiene los identificadores de página. Los datos de navegación se guardan desde la aplicación.

### Contrato del formato `.libi` v1

La raíz contiene `book.json` en UTF-8. Campos obligatorios y ejemplo:

```json
{
  "format": "libi",
  "version": 1,
  "id": "15e755f1-55e8-4ed5-ae1d-861aa075e91c",
  "title": "Inteligencia artificial desde cero",
  "startPage": "portada",
  "pages": [
    { "id": "portada", "title": "Portada", "path": "pages/portada/index.html" },
    { "id": "aprendizaje-automatico", "title": "Datos y aprendizaje automático", "path": "pages/aprendizaje-automatico/index.html" }
  ]
}
```

- `id` es un UUID que el autor conserva entre revisiones. `pages` contiene al menos una página, en orden de lectura, con identificadores únicos formados por letras ASCII minúsculas, números y guiones. Los títulos admiten Unicode y deben contener texto. `startPage` corresponde a un identificador existente. Cada página tiene una ruta HTML existente y distinta.
- Las entradas se identifican por rutas relativas con segmentos ASCII en minúsculas (`a-z`, `0-9`, `.`, `_`, `-`) y separador `/`. Se rechazan segmentos vacíos, `.` y `..`, rutas absolutas, barras invertidas, rutas duplicadas, enlaces simbólicos, entradas cifradas y métodos ajenos a STORE y DEFLATE. Se comprueba que los tamaños y posiciones caben en enteros seguros, que las lecturas quedan dentro del contenedor y que los tamaños declarados cuadran con los bytes servidos. La implementación consume flujos acotados, sin extraer entradas a disco.
- El máximo inicial es de 20 000 entradas de archivo, `book.json` de 1 MiB descomprimido y 64 MiB declarados por entrada DEFLATE. Vídeo, audio y archivos mayores de 64 MiB van en STORE. La CLI comprueba los mismos límites antes de generar la salida. Los límites acotan el trabajo por entrada y el tamaño del índice sin impedir un archivo de varios GiB.
- Los recursos resuelven URLs relativas normales. Para enlazar a otra página se usa un enlace a su ruta registrada en el manifiesto. El lector controla la transición y actualiza el índice y el progreso. Los fragmentos dentro de una página conservan el comportamiento normal del navegador. Los libros pueden incluir bibliotecas JS y recursos compartidos internamente. Escribir código externo en línea dentro del HTML queda fuera del contrato de scripts de v1: se referencian archivos JS locales.
- El libro usa tipos MIME definidos por el lector a partir de la extensión. HTML, CSS, JavaScript, JSON, SVG, imágenes rasterizadas, WOFF2, MP4, WebM, MP3, Ogg y WASM son tipos reconocidos. El uso de WASM se habilita mediante la política de contenido, sin permitir `eval` de JavaScript. Otros archivos empaquetados se sirven como binario para consumo por código del libro. La capacidad de decodificar un vídeo depende también del códec incluido en el binario de Chromium.

### Componentes y contratos

```mermaid
flowchart LR
    F[Carpeta fuente] --> T[CLI pack] --> Z[Libro .libi]
    U[Interfaz del lector] -->|window.reader| M[Proceso principal]
    M --> C[Controlador de libro y navegación]
    C --> V[WebContentsView de contenido]
    C --> S[Progreso local]
    V -->|libi://origen/ruta| P[Protocolo de recursos]
    P --> A[Índice ZIP y flujos]
    A --> Z
```

| Ruta propuesta | Símbolo y responsabilidad | Consumidor |
| --- | --- | --- |
| `src/format/manifest.ts` | `parseManifest(bytes)` y tipos `BookManifest` y `BookPage`. Valida versión, campos y rutas. | Lector y CLI |
| `src/main/book/archive.ts` | `openArchive(path, signal)` → `BookArchive`. Indexa una vez y conserva el descriptor. `getEntry(path)` expone tamaños y método. `readEntry(path, options)` devuelve un flujo completo o un subrango STORE. `close()` cancela flujos y libera el descriptor. | Controlador y protocolo |
| `src/main/book/protocol.ts` | `registerBookProtocol(session, getActiveBook)` registra `libi://<openId>/<ruta>`. Valida origen, método y ruta. Construye la respuesta MIME y vincula su cancelación al flujo. | Chromium en la vista de contenido |
| `src/main/book/view.ts` | `createBookView()` configura el entorno aislado. `loadPage(url)` carga una página y devuelve el resultado del `loadURL` vigente. `close()` destruye el contenido. | Controlador |
| `src/main/book/controller.ts` | `BookController.openFromDialog()`, `navigate(pageId)`, `getState()` y `close()`. Posee el libro activo y serializa el cambio de libro y el guardado. | IPC de la interfaz |
| `src/main/book/progress.ts` | `loadProgress(bookId)` y `saveProgress(bookId, pageId)`. Lee y escribe estado local validado. | Controlador |
| `src/main/index.ts`, `src/preload/index.ts`, `src/reader/index.html`, `src/reader/index.ts`, `src/reader/styles.css`, `src/shared/reader.ts` | Arranque, contrato `ReaderState`, puente `window.reader`, ventana y controles del lector. | Usuario y proceso principal |
| `tools/pack.ts`, `examples/ia-desde-cero/` | `npm run pack:book -- <carpeta> <salida.libi>` y obra de ejemplo. Devuelve código de salida distinto de cero ante errores. Publica el archivo únicamente al terminar el flujo. Si la salida existe, informa del conflicto y conserva el archivo anterior. | Autor y comprobaciones |

La interfaz del lector llama a `window.reader.openBook()`, `goTo(pageId)`, `closeBook()` y `getState()`. Las llamadas usan `ipcRenderer.invoke`, con los canales `reader:open`, `reader:go-to`, `reader:close` y `reader:get-state`. `onStateChange(listener)` recibe `reader:state` y devuelve la función de desuscripción. `ReaderState` incluye `status` (`idle`, `opening`, `loading`, `ready`, `error`), `book` (`id`, `title`, lista ordenada de `{id,title}`), `currentPageId`, `targetPageId` y el último `error` con `code` y `message`. Libro, página activa, destino y error son anulables. El proceso principal valida emisor y argumentos, publica instantáneas y conserva las rutas locales fuera de la interfaz. Cancelar el diálogo devuelve el estado anterior. Reintentar ejecuta `goTo` sobre `targetPageId`. Se añade `warning: { code: "PROGRESS_SAVE_FAILED", message: string } | null`, inicialmente `null`. Una advertencia de guardado se anuncia en la barra sin cambiar `ready`, el destino ni la página activa. Se borra al guardar correctamente o cerrar el libro. Los resultados de escritura de una apertura anterior se descartan para la interfaz.

Errores de dominio: `UNREADABLE_BOOK`, `INVALID_BOOK`, `UNSUPPORTED_VERSION`, `LIMIT_EXCEEDED`, `UNKNOWN_PAGE`, `PAGE_LOAD_FAILED` y `BOOK_CHANGED`. Los detalles técnicos quedan disponibles para diagnóstico en el proceso principal. Una entrada con lectura fallida después de iniciar la respuesta termina el flujo. Un recurso secundario ausente recibe `404` y se registra para diagnóstico. El ejemplo muestra su propio aviso cuando no puede cargar un recurso imprescindible para su interacción.

El protocolo acepta `GET` y `HEAD`. Responde `200` al recurso completo, `206` a un rango simple válido de una entrada STORE, `416` ante un rango inválido o múltiple para STORE, `404` si el libro o la ruta no existen, `403` ante una ruta u origen no admitidos y `405` para otros métodos. Se aceptan rangos cerrados, abiertos y de sufijo. Una solicitud de rango para DEFLATE recibe la representación completa con `200`. En HEAD se envían los encabezados de la representación completa sin cuerpo. Las respuestas `206` incluyen `Content-Range`, `Content-Length` y `Accept-Ranges: bytes`. Para los rangos internos de `BookArchive`, el inicio es inclusivo y el final es exclusivo. El protocolo transforma los intervalos inclusivos del encabezado HTTP. [Peticiones por rangos](https://developer.mozilla.org/en-US/docs/Web/HTTP/Guides/Range_requests) · [Protocolos de Electron](https://www.electronjs.org/docs/latest/api/protocol/)

### Aislamiento

**IMPORTANTE REVISAR** antes de distribuir el lector. El capítulo es código ajeno. La vista del libro tiene sandbox y aislamiento de contexto activados, integración de Node desactivada, seguridad web activada y carece de `preload` e IPC. La interfaz del lector tiene un entorno separado con un puente acotado y valida el marco emisor en el proceso principal.

El protocolo del libro se registra como estándar, seguro y apto para streaming y Fetch, sin privilegios para eludir CSP ni habilitar Service Workers. La política de contenido parte de `default-src 'none'` y permite scripts locales y compilación WASM, estilos locales, recursos multimedia y fuentes del origen del libro, imágenes locales y `data:` para imágenes, y conexiones de recursos al propio origen. Se bloquean marcos, objetos, formularios, `base` externo y workers en v1. Se rechazan navegación fuera del libro, ventanas nuevas, descargas y solicitudes de permisos de navegador o dispositivos. `webRequest.onBeforeRequest` aplica una lista de admisión con el único origen virtual abierto. La sesión de contenido se configura además con `enableNetworkEmulation({ offline: true })`. Además, en `createBookView()` se aplica `webContents.setWebRTCIPHandlingPolicy("disable_non_proxied_udp")` antes de la primera carga: la comprobación de T5 mostró que el filtro `webRequest` y la emulación offline no impiden por sí solos el tráfico UDP de WebRTC hacia un servidor STUN, y esta política elimina los candidatos srflx en la vista de prueba. La verificación en el apartado 2 comprueba que estas medidas conservan la carga del protocolo local y cubre también conexiones ajenas a las solicitudes HTTP convencionales. La aceptación exige demostrar que la política aplicada se cumple con el binario y la configuración distribuidos. [Seguridad de Electron](https://www.electronjs.org/docs/latest/tutorial/security) · [Permisos y sesiones](https://www.electronjs.org/docs/latest/api/session)

Las validaciones del contenedor y del protocolo se aplican también a libros generados fuera de la CLI. La URL se convierte en una clave exacta del índice; el lector comprueba esquema, origen y ruta y solo sirve desde el descriptor abierto. La aplicación no pasa rutas ni identificadores de archivos del equipo al contenido. El estado web del libro se mantiene en memoria con un origen nuevo por apertura y se limpia al cerrar. Las pruebas de aislamiento usan documentos de comprobación que intentan operaciones ordinarias fuera de las capacidades permitidas y verifican que la aplicación las deniega.

En Windows se ejecutan las siguientes comprobaciones en T5 con una vista de prueba y de nuevo en T8 con el ejecutable final. Se registra el resultado de cada caso y la versión probada. Un fallo impide aceptar el aislamiento.

- Con la red del equipo disponible, observar el tráfico de los procesos de contenido durante intentos controlados de Fetch, WebSocket y WebRTC (ICE con servidor STUN de prueba). Verificar que no sale tráfico hacia los destinos de prueba y que los recursos locales siguen funcionando. La denegación del micrófono por sí sola no acredita el bloqueo de WebRTC.
- Escribir marcadores en localStorage e IndexedDB. Comprobar que otro libro y una reapertura del original no pueden leerlos, y que al cerrar se eliminan los datos del origen anterior.
- Ejecutar por separado una carga intensa de CPU y una asignación de memoria acotada durante diez segundos. Registrar CPU y memoria del proceso, comprobar que el anfitrión puede cerrar la vista durante la carga y que al cerrar se liberan el proceso dedicado o sus recursos y las lecturas pendientes. Esto verifica la capacidad de cierre sin imponer cuotas de ejecución.

### Datos y ciclo de vida

- La fuente de verdad de cada libro es su archivo abierto. El descriptor, el índice, el origen y la generación de navegación viven en memoria. Cada apertura comprueba que el fichero es regular. Se validan cambios observables mediante tamaño y fecha de modificación del descriptor al navegar y ante errores de lectura. Si el libro cambia, se descarta la sesión afectada y se pide volver a abrir el archivo.
- El progreso se guarda en `app.getPath('userData')/progress/<uuid>.json` con `{ "version": 1, "lastPageId": "aprendizaje-automatico" }`. Se escribe mediante fichero temporal en el mismo directorio y reemplazo atómico. Las escrituras de una misma obra se serializan. Si el dato falta, está dañado, pertenece a una versión desconocida o apunta a una página que desapareció, se usa `startPage`. Un fallo de escritura se comunica sin perder el acceso al libro. El MVP parte sin datos previos que migrar.
- Abrir otro archivo valida primero el candidato sin modificar el libro activo. Si la validación falla se mantiene el libro anterior y se informa del intento. Tras aceptar el candidato, cerrar el libro anterior invalida su generación, cancela sus flujos y libera su vista y descriptor. La misma limpieza se aplica al cerrar la aplicación. La CLI limpia el temporal si el empaquetado falla.
- Cada salto cancela la navegación anterior. Solo el resultado de la generación vigente actualiza `currentPageId` y encola el guardado. La vista enruta vínculos a páginas declaradas hacia `navigate(pageId)`. Un cierre del proceso de contenido vuelve a crear la vista en el siguiente reintento. Los controles del lector permanecen operativos en su propio proceso de renderizado.

```mermaid
sequenceDiagram
    actor L as Lector
    participant UI as Interfaz
    participant C as Controlador
    participant A as Archivo ZIP
    participant V as Vista de contenido
    participant P as Protocolo
    L->>UI: Abrir libro y elegir archivo
    UI->>C: openFromDialog()
    C->>A: openArchive(path, signal)
    A-->>C: Índice y manifiesto válidos
    C->>V: loadPage(URL de inicio o progreso)
    V->>P: GET del HTML y sus recursos
    P->>A: readEntry(ruta, opciones)
    A-->>P: Flujo completo o rango STORE
    P-->>V: Respuesta con MIME
    V-->>C: Carga vigente completada
    C-->>UI: ReaderState ready
    L->>UI: Elegir una página del índice
    UI->>C: navigate(pageId)
    C->>V: Cancelar carga anterior y abrir destino
```

## Implementación y aceptación

### [x] 1. Definir el formato y probar el acceso directo

- [x] Crear `src/format/manifest.ts`, `src/main/book/archive.ts` y `tools/pack.ts`. Preparar `package.json`, TypeScript y los comandos de comprobación. Validar también en la CLI las rutas y límites del lector. Para probar el manifiesto sin depender del libro final, guardar el JSON de ejemplo en `tests/fixtures/book.json` y usar copias modificadas para los casos inválidos.
- [x] Comprobar un libro pequeño y un archivo ZIP64 de 5 GiB. Generar los datos de relleno en el momento de la prueba, en vez de guardar un binario grande en el proyecto. Instrumentar los bytes leídos y comprobar que abrir el manifiesto y una página elegida no requiere recorrer el contenido de otras páginas ni extraer el archivo.
- [x] Verificar manifiesto inválido, versión desconocida, entradas repetidas, archivo truncado y cancelación de flujo. Confirmar que un empaquetado que falla conserva una salida existente.

### [x] 2. Integrar Chromium, el protocolo y el aislamiento

- [x] Con el archivo validado del apartado 1, crear `src/main/book/protocol.ts`, `src/main/book/view.ts` y el arranque en `src/main/index.ts`. Cubrir rutas relativas, scripts, SVG y reproducción de vídeo con salto por rango.
- [x] Validar el aislamiento en Windows antes de empaquetar el lector. Comprobar permisos, solicitudes de red y archivos locales, navegación externa, ventanas, accesos cruzados entre libros y las comprobaciones de WebRTC, almacenamiento y consumo de recursos de «Aislamiento». Comprobar el cierre y la liberación de recursos con una vista de prueba. Verificar los códigos `200`, `206`, `404` y `416` y la cancelación efectiva de lecturas.

### [x] 3. Implementar navegación y progreso

- [x] Sobre la vista del apartado 2, implementar el controlador, el almacén, el contrato de IPC y la interfaz declarados en la tabla. Incluir selector de archivo, índice, controles anterior/siguiente, estado de carga y acción de reintentar. Permitir recorrer los controles con teclado, mantener el foco visible y marcar la página activa en el índice.
- [x] Aplicar los criterios de «Interfaz de lectura». Comprobar la pantalla inicial, la barra durante la lectura, el índice, los estados de carga y error y los nombres accesibles de los controles. Reservar el menú de la aplicación como punto de entrada futuro al Modo edición. Verificar el ajuste de `WebContentsView` al desplegar y plegar el índice, cambiar el tamaño de la ventana y recrear la vista.
- [x] Verificar navegación rápida, apertura inválida con libro activo, cierre y reapertura, recuperación con datos de progreso dañados o con una página eliminada, y fallo de escritura con lectura operativa. Detener el proceso de contenido, comprobar que siguen disponibles la barra y el índice y que «Reintentar» recrea la vista y carga el destino.

### [x] 4. Publicar el ejemplo y medir la experiencia

- [x] Crear `examples/ia-desde-cero/` con la portada, las lecciones, sus interacciones y los vídeos locales definidos en el alcance. Empaquetarlo mediante la CLI y comprobar que el archivo final cumple el intervalo de 225 a 275 MB. Generar la aplicación para Windows x64 y verificar sin red que cada interacción responde y que el vídeo permite saltar a otra posición. Repetir todas las comprobaciones de aislamiento en el ejecutable final.
- [x] Crear un libro de referencia de 5 GiB con al menos 250 páginas, recursos de arranque de hasta 2 MiB por página medida y multimedia pesada en STORE. Registrar modelo de equipo, versión de Windows, SSD y compilación. Medir 30 saltos a destinos distribuidos por el archivo, sin caché de aplicación para la página elegida, con el libro ya abierto y usando el lector empaquetado. Medir desde la selección hasta que la página se muestra y un control del ejemplo responde a un clic automatizado. La meta es p95 de 1 s o menos en ese equipo. Registrar la apertura inicial por separado, así como bytes leídos y memoria. Si el objetivo falla, atribuir el tiempo a lectura, renderizado o arranque del código y dejar pendiente la aceptación hasta cumplir la meta.

En `tools/measure-reader.ps1`, automatizar el lector empaquetado mediante Windows UI Automation y medir con `System.Diagnostics.Stopwatch`. Usar 30 destinos distintos sin visitas previas, excluida la página inicial. Cada destino tendrá un botón accesible con el identificador de página y un indicador visible que cambia de «Pendiente» a «Listo» al pulsarlo. Iniciar el reloj justo antes de seleccionar el destino en el índice, activar el botón visible y habilitado de ese destino y detener el reloj cuando aparezca su indicador «Listo». Si una interacción falla o supera 30 s, registrar el fallo e invalidar la serie. No descartar muestras lentas.

Guardar en `resultados/lectura.csv` el destino, duración en ms, resultado, memoria de trabajo agregada de los procesos del lector y diferencia de sus contadores de bytes leídos durante cada salto. Estos contadores incluyen otras lecturas del proceso. T3 mide por separado los bytes del archivo. Registrar la apertura y el entorno en `resultados/entorno.txt`. Con 30 saltos válidos, ordenar los tiempos de menor a mayor y tomar el valor 29 como p95 (rango más próximo).

Para verificar la implementación se permiten el chequeo de tipos, pruebas focalizadas del formato y del protocolo, comprobaciones funcionales de interfaz y las mediciones del apartado 4. El plan no incluye resultados de ejecución del producto.

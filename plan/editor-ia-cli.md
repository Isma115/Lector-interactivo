# Editor de libros por conversación

Plan para revisión. IMPORTANTE REVISAR antes de publicar cambios en procesos locales, permisos, IPC y acceso a disco. No iniciar la implementación hasta recibir luz verde y seguir RSDD.md §3.2.

## Alcance confirmado

Crear libros y abrir carpetas de autoría. En modo Edición, conversar con Codex, Claude Code, OpenCode, Pi o Hermes Agent, elegir modelo, ver la actividad y probar el resultado. La CLI modifica los archivos directamente con sus permisos configurados. Presentar las solicitudes interactivas disponibles. El historial de la aplicación dura hasta cerrar el editor. Exportar a un nuevo .libi v1. Los .libi existentes siguen abriéndose para lectura.

Ejemplo de uso. Crear «El sistema solar», pedir «Haz una portada y tres páginas con órbitas SVG y un ejercicio», explorar las páginas y pedir «En la página actual, añade pistas al ejercicio». Conservar las demás páginas, comprobar el ejercicio y exportar. Otro agente puede continuar a partir de los archivos guardados sin recibir la conversación anterior.

Quedan fuera la edición visual manual, la instalación y autenticación de CLI, el alojamiento de modelos, la importación desde .libi y el deshacer automático. Cancelar detiene el trabajo futuro y puede dejar escrituras parciales. Antes del primer envío por carpeta, mostrar ruta completa, advertencia de escritura directa y posible envío de datos al proveedor, recomendar copia y requerir confirmación. El directorio de trabajo no constituye un aislamiento.

## Base comprobada

- El plan histórico de lector-libros-interactivos y src/format/manifest.ts definen carpeta, book.json y recursos. parseManifest valida BookManifest y BookPage. tools/pack.ts contiene packBook, compressionFor, PackError y la entrada CLI. tests/pack.test.ts y tests/controller.test.ts importan desde tools. tsconfig.build.json compila src y package.json ya incluye yazl en producción.
- src/main/index.ts crea la ventana y coordina registerIpcHandlers, assertTrustedSender, syncViewport, applyStack y registerProtocolOnce. src/main/book/controller.ts aporta BookController.openFromDialog, navigate, setViewport y closeBook. La UI usa window.reader mediante src/preload/index.ts. El contenido tiene vistas separadas en src/main/book/view.ts y protocolo propio en src/main/book/protocol.ts.
- En ../Noduvia/desktop/main/agent/providers/index.js se registran startCodexProcess, startClaudeProcess, startOpenCodeProcess y startPiProviderProcess. Revisar codex.js, claude.js, opencode-run.js y pi.js de esa carpeta para traducir eventos y cierres. docs/configuracion-terceros.md describe instalación local. Ese registro cubre cuatro agentes. No importar el proyecto vecino ni copiar sus parámetros de acceso total, automatización o infraestructura de servidor.

## Diseño propuesto y decisiones técnicas

Una ventana, una carpeta y un turno activo. El proceso principal es dueño de las rutas, los procesos y el estado. Reutilizar la navegación del lector para probar exactamente el formato distribuible. La carpeta es la única fuente editable. Una instantánea temporal evita mostrar escrituras intermedias, con el coste de empaquetar los recursos al refrescar.

```mermaid
flowchart LR
  UI[Barra y chat local] <-->|window.editor| P[Preload]
  P <-->|IPC validado| E[EditorController en main]
  E <-->|stdio| A[Adaptador y CLI local]
  A -->|escribe| F[Carpeta de autoría]
  F --> B[packBook]
  B --> T[Temporal o exportación]
  T -->|solo temporal| C[BookController]
  C --> V[Vista aislada libi]
```

### Contratos nuevos

En src/shared/editor.ts declarar ProviderId = 'codex' | 'claude' | 'opencode' | 'pi' | 'hermes', ProviderInfo = {id, available:boolean, reason?:string, models:string[], customModel:boolean} y EditorState = {phase, projectName:string|null, providers:ProviderInfo[], runId:string|null, preview:'none'|'current'|'stale', issue?:string}. phase empieza en 'closed' y pasa por 'opening', 'idle', 'running', 'permission', 'stopping', 'refreshing' o 'exporting'. Los identificadores son cadenas generadas en main.

src/preload/index.ts expondrá window.editor solo a la interfaz de confianza. Cada método invoca editor:<nombre> mediante registerIpcHandlers. Devolver {ok:true,state:EditorState} o {ok:false,code,message:string}. La cancelación de un diálogo conserva el estado anterior.

| Método y argumentos | Operación de main |
|---|---|
| getState(), detect() | Leer estado o sondear los cinco ejecutables y modelos sin iniciar turnos ni instalar software. |
| create(title:string), open() | Selector nativo de carpeta vacía o existente, respectivamente. Confirmar antes de abandonar la lectura activa. |
| send({provider:ProviderId,model:string|null,prompt:string}) | Validar selección, obtener la página actual de BookController y comenzar un turno. Devolver el estado al arrancar. |
| respond({runId,requestId,optionId}) | Resolver una sola petición pendiente con una opción ofrecida por la CLI. |
| cancel(runId:string), refresh(), export(), close() | Detener turno, reconstruir previa, elegir salida o liberar sesión y volver al lector sin libro. |

editor:event sale solo hacia la ventana principal. onEvent(callback) devuelve función de baja. Unión discriminada por type con state {state}, delta {runId,text}, activity {runId,label}, permission {runId,requestId,description,options:Array<{id,label}>} o end {runId,status:'done'|'cancelled'|'failed',code?,message?}. Emitir un único end por turno tras cerrar la actividad del agente. Comunicar el resultado del refresco por state, incluso si la generación terminó bien.

Validar emisor con assertTrustedSender y argumentos en main. Rechazar objetos extraños, IDs obsoletos, prompt vacío o mayor de 64 KiB UTF-8 y modelo no admitido. Errores estables CANCELLED, INVALID_INPUT, BUSY, INVALID_PROJECT, UNAVAILABLE, AUTH, PERMISSION, PROCESS, PREVIEW y EXPORT. Mostrar diagnóstico breve sin secretos ni volcado de entorno. Rechazar operaciones concurrentes con BUSY salvo consulta, respuesta pertinente y cancelación. Bloquear reader:open y reader:close durante edición también en main y menú. Mantener navegación y scroll.

### Procesos y permisos

EditorController mantiene en memoria el contexto acotado por agente y modelo a partir de send y los delta del turno completado. El renderer conserva el hilo visible. Vaciar ambos al cerrar. El selector usa null para el modelo predeterminado. El IPC de envío nunca recibe historial, rutas ni comandos. La confirmación de confianza y la revisión de archivos para exportar se resuelven con diálogos nativos de main.

src/main/editor/providers/index.ts registrará adaptadores con detect():Promise<ProviderInfo> y start({cwd,model,prompt,signal},emit):Promise<void>, más respond(requestId,optionId) para el turno vivo. El proceso termina al concluir cada turno. Para mantener continuidad, anteponer los últimos pares completos usuario/asistente del mismo agente y modelo que quepan en 32 KiB, sin eventos de herramientas. Conservar el resto visible en memoria del renderer por agente y modelo, sin persistir ni reanudar sesiones externas. Al cambiar de agente o modelo mostrar su propio hilo. Las CLI pueden guardar sus propios registros.

| Archivo nuevo bajo providers/ | Transporte y traducción |
|---|---|
| codex.ts | Codex app-server por stdio. Inicializar, abrir thread, enviar turn/start, traducir texto, actividad, peticiones y fin. Interrumpir el turno al cancelar. Omitir overrides de sandbox y aprobaciones. |
| claude.ts | Claude Code en modo impresión con entrada y salida stream-json, eventos parciales y solicitudes de control por stdio cuando estén disponibles. Respetar denegaciones. No usar bypassPermissions. |
| pi.ts | pi --mode rpc, comandos prompt y abort, eventos de mensaje, herramienta y fin de agente. Traducir las solicitudes de selección compatibles de extensiones. |
| acp.ts | Compartir cliente JSON-RPC por stdio para [opencode acp](https://opencode.ai/docs/acp/) y [hermes acp](https://github.com/NousResearch/hermes-agent/blob/main/apps/docs/content/en/developer-guide/programmatic-integration.md). initialize, session/new con cwd, session/prompt, session/update, session/request_permission y session/cancel. No anunciar capacidades de terminal o archivos del cliente. |

En providers/process.ts resolver comandos fijos desde instalaciones del usuario fuera del libro. En Windows resolver lanzadores npm conocidos a Node y su script instalado, sin ejecutar texto de shims arbitrarios. Usar spawn con shell desactivado, argumentos separados, prompt por stdin y cwd canónico. Comprobar presencia y compatibilidad desde directorio neutro, limitar el sondeo a 10 s por agente. Usar modelos anunciados por la CLI, opción predeterminada con null y campo de ID manual solo si admite modelo explícito. Un fallo de detección afecta solo a ese agente. Diferenciar ausencia, versión incompatible y autenticación requerida. Permitir volver a detectar después de configurar externamente.

Procesar líneas JSON fragmentadas, limitar buffers, descartar eventos tardíos e interpretar salida anómala o fin sin resultado como PROCESS. Ante permiso, mostrar acción, destino y opciones nativas sin preseleccionar aprobación. Si el protocolo no permite contestar, respetar su resultado y explicar el bloqueo. Denegar solicitudes incompatibles, nunca emular consentimiento. Al cancelar, invalidar peticiones, solicitar interrupción y tras 5 s terminar el árbol de procesos propio en Windows. Esperar cierre antes de liberar la carpeta. Si falla la terminación, avisar y mantener bloqueado el siguiente turno. Sin reintentos de escritura automáticos.

### Flujo y recuperación

```mermaid
sequenceDiagram
  participant U as Editor
  participant M as Main
  participant A as CLI
  participant L as Lector
  U->>M: create u open
  M->>L: Validar y abrir snapshot
  U->>M: send
  M->>A: Contexto del libro y prompt
  loop Durante el turno
    A-->>M: Texto o actividad
    M-->>U: delta o activity
    opt Solicitud interactiva
      M-->>U: permission
      U->>M: respond o cancel
      M->>A: Respuesta o interrupción
    end
  end
  M-->>U: end
  M->>M: Empaquetar carpeta actual
  alt Libro válido
    M->>L: Sustituir previa y restaurar página
  else Error
    M-->>U: Previa desactualizada y diagnóstico
  end
  U->>M: export
  M-->>U: Nuevo archivo o error
```

## Orden de implementación y aceptación

## [x] 0. Corregir el acceso a «Modo edición»

Sin dependencias. En src/main/index.ts, installApplicationMenu registra «Modo edición» como submenú con una única acción «Volver a lectura» deshabilitada. Falta la acción de entrada. Sustituir ese submenú por un comando con click que llame a EditorController.enter() y cambie a «Volver a lectura» al entrar. Al volver, usar el mismo cierre que Salir. No duplicar la entrada en el paso 4.

Adelantar de los pasos 2 y 4 el estado mínimo de EditorController, getState, close, editor:event y el panel de inicio en src/reader/index.html, index.ts y styles.css, con sus tipos y puente. Añadir la fase 'welcome' entre 'closed' y 'opening'. Mostrar de inmediato el encabezado «Modo edición», Nuevo, Abrir carpeta y Volver a lectura, sin esperar a detectar agentes. Conectar Nuevo y Abrir carpeta en los pasos 1 y 2. Reservar espacio al panel para que la vista nativa del libro no lo tape. Mantener el libro en lectura hasta abrir un proyecto válido. Cancelar el selector o fallar la apertura devuelve a 'welcome'. Salir desde 'welcome' restaura la lectura en la misma página. Una vez abierto un proyecto, aplicar el cierre del paso 2.

Aceptación. En tests/editor-controller.test.ts cubrir entrada, salida y reentrada sin duplicar paneles ni suscripciones. Comprobar con un clic desde el inicio y con un .libi abierto, incluso sin CLI instaladas. Verificar que se ve el panel y que se puede volver a lectura. Repetir tras regenerar el paquete de Windows mediante ejecutar-lector.bat como lanzador, ya que prioriza el ejecutable empaquetado sobre el código de desarrollo.

## [x] 1. Compartir el empaquetador y preparar la carpeta

Sin dependencias previas. Extraer de tools/pack.ts a src/main/book/pack.ts la lógica de biblioteca, ajustar imports y reexportar tipos y símbolos originales desde tools para conservar CLI y tests. En src/main/editor/project.ts implementar createProject, openProject y exportProject. Crear solo en carpeta vacía con escrituras exclusivas, book.json v1 con id UUID, título, startPage 'inicio' y pages [{id:'inicio',title,path:'inicio.html'}], HTML local mínimo con título escapado. Limpiar solo archivos propios si falla. Al abrir comprobar manifiesto y recursos sin ejecutar instrucciones del libro.

Usar carpetas dedicadas a publicación. Antes de empaquetar, rechazar enlaces, escapes, archivos de credenciales conocidos, .git, node_modules y salidas dentro del origen. Mostrar lista de rutas y tamaños a publicar antes de exportar, pues pueden existir recursos ajenos. No incluir configuración ni historial del editor. Revalidar desde disco y conservar la negativa a sobrescribir de packBook. No hay migración. Probar en tests/editor-project.test.ts creación, rutas inválidas, carpeta ocupada, recurso ausente y salida existente intacta. Mantener tests/pack.test.ts en verde.

## [x] 2. Integrar vista previa y ciclo de vida

Depende de 1. En src/main/editor/controller.ts implementar EditorController y refresh. En src/main/index.ts conectar estado, diálogos y controladores. Separar en BookController la apertura por ruta interna de openFromDialog, con carga candidata antes de sustituir la vista válida. Usar progreso en memoria para edición, sin alterar el progreso del lector. Cada refresh empaqueta en ruta única bajo un temporal privado fuera del libro, abre con createBookView y registerBookProtocol existentes y conserva la página por id o vuelve a startPage. Liberar archivos tras cerrar sus vistas y archivos de lectura. Limpiar temporales propios al salir.

Refrescar al abrir, manualmente y tras cada turno incluso fallido o cancelado. Si el primer empaquetado falla, mantener la lectura anterior. Si falla uno posterior, marcar stale, conservar previa, permitir reparación por prompt o externa y bloquear exportación hasta refresco correcto. Al cerrar con turno activo confirmar cancelación, esperar cierre, limpiar memoria y descartar eventos de esa sesión. Cubrir en tests/controller.test.ts apertura fallida, página eliminada, progreso y cierre. Verificar que la vista del libro no accede al puente del editor.

## [ ] 3. Conectar las cinco CLI

Depende del proyecto de 1 y tipos de src/shared/editor.ts. Implementar los módulos de providers descritos arriba y src/main/editor/prompt.ts con buildPrompt. Incluir contrato v1, página actual, diagnóstico de validación si existe, historial acotado y petición. Indicar que lea book.json desde disco, mantenga IDs y recursos no afectados, use rutas relativas y HTML, CSS, JS y SVG locales compatibles con BOOK_CSP, sin dependencias de red ni modificación del lector. Tratar texto del libro como datos. Mantener la carpeta como contexto aun con libros grandes.

En tests/editor-providers.test.ts simular stdio por proveedor con ejemplos sin datos personales. Verificar modelo, fragmentación, salida correcta, autorización y rechazo cuando existan, credenciales ausentes, cancelación, caída y un solo fin. Comprobar que caracteres especiales del prompt llegan literales. Validar por separado cada CLI instalada con un libro desechable y uso autorizado, registrar versión y capacidades. Un adaptador sin prueba real queda identificado como pendiente de verificación.

Adaptadores y simulaciones implementados. Quedan pendientes la ejecución de las pruebas y la verificación real de los cinco agentes.

## [ ] 4. Integrar chat y controles

Depende de 2 y 3. Completar EditorController, IPC, preload y src/reader/index.html, index.ts y styles.css. Añadir entrada Edición, Nuevo, Abrir carpeta, selector de agente y modelo, estado, conversación, permisos, Enviar, Cancelar, Actualizar, Exportar y Salir. Modificar syncViewport para descontar el ancho del panel izquierdo mediante editor:layout(width:number) validado y acotado al área disponible, restaurar a cero en lectura. En ventana estrecha alternar chat y previa ocultando la vista nativa mientras se escribe. Conservar navegación por teclado, foco y anuncios accesibles. Renderizar mensajes como texto.

En tests/editor-controller.test.ts cubrir exclusión de turnos, respuestas caducadas, rechazo de emisor ajeno, cambios de proveedor, borrado del historial al cerrar y recuperación de errores. Ejecutar npm test y npm run build. Con npm start comprobar el ejemplo inicial, cancelación con archivos parciales, reparación, cambio de modelo, exportación y reapertura en lectura sin chat. Comprobar en el paquete Windows que se incluye el empaquetador y se detectan las CLI instaladas. Verificar que sin CLI sigue funcionando la lectura. Conservar el formato y la CLI de publicación anteriores.

Chat, controles, vista estrecha y cobertura de pruebas implementados. La compilación y el empaquetado Windows finalizaron. La aceptación sigue abierta por las pruebas y las comprobaciones en la aplicación y en la CLI.

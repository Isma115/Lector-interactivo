# Editor de libros por conversación

Guía de ejecución del [plan editor-ia-cli](../plan/editor-ia-cli.md). Cada tarea T0–T4 corresponde al apartado del mismo número. Aplicar también «Contratos nuevos», «Procesos y permisos» y «Flujo y recuperación» del plan. Implementar una tarea por autorización. Marcar cada paso al completarlo y cerrar el apartado de ambos documentos solo cuando cumpla su aceptación. Registrar aquí las comprobaciones pendientes.

**IMPORTANTE REVISAR** antes de publicar los cambios de IPC, permisos, procesos y acceso a disco.

## [x] T0. Hacer que «Modo edición» abra el editor

[Plan](../plan/editor-ia-cli.md) §0. Sin dependencias. Debe funcionar sin agentes instalados.

- [x] En src/main/index.ts sustituir el submenú inactivo de installApplicationMenu por el comando que llama a EditorController.enter(). Cambiar la etiqueta a «Volver a lectura» y usar el mismo cierre que Salir.
- [x] Crear el estado mínimo en src/main/editor/controller.ts y src/shared/editor.ts. Implementar closed → welcome → closed, getState, close y editor:event con validación de emisor y puente window.editor en src/preload/index.ts.
- [x] En src/reader/index.html, index.ts y styles.css mostrar de inmediato el encabezado, Nuevo, Abrir carpeta y Volver a lectura. Reservar espacio frente a la vista nativa. Conservar libro y página al salir de la bienvenida. La apertura efectiva se conecta en T2.
- [x] Cubrir entrada, salida y reentrada en tests/editor-controller.test.ts, con comprobaciones del panel y de la suscripción. Regenerar el paquete Windows en `out/editor` y conectar el lanzador a esa salida cuando falte el ejecutable de `out`.

Por el modo rápido queda pendiente ejecutar las pruebas y comprobar con un clic desde el inicio y con un .libi abierto, incluido el arranque con `ejecutar-lector.bat`.

## [x] T1. Crear, validar y empaquetar proyectos de autoría

[Plan](../plan/editor-ia-cli.md) §1. Independiente de T0 en código. Entrega la biblioteca que consume T2.

- [x] Extraer packBook, compressionFor, PackError y tipos a src/main/book/pack.ts. Mantener las reexportaciones y la entrada de tools/pack.ts. La comprobación de tipos cubre los imports de tests/pack.test.ts y tests/controller.test.ts.
- [x] Implementar createProject y openProject en src/main/editor/project.ts. Crear exclusivamente en carpeta vacía con UUID, book.json v1, página inicio e inicio.html con título escapado. Ante fallo retirar solo archivos propios. Validar manifiesto y recursos sin ejecutar contenido.
- [x] Implementar exportProject. Excluir el estado del editor. Rechazar enlaces, escapes, credenciales conocidas, .git, node_modules y destino dentro del origen. Preparar rutas y tamaños para revisión, revalidar desde disco y conservar cualquier salida existente.
- [x] Añadir cobertura en tests/editor-project.test.ts para creación, título escapado, carpeta ocupada, recursos ausentes, rutas prohibidas y salida preexistente intacta.

Por el modo rápido queda pendiente ejecutar las pruebas y verificar que la CLI anterior sigue generando libros legibles.

## [x] T2. Abrir la carpeta y mantener una vista previa recuperable

[Plan](../plan/editor-ia-cli.md) §§0–2 y «Flujo y recuperación». Requiere T0 y T1.

- [x] Conectar Nuevo y Abrir carpeta en la UI, preload y registerIpcHandlers de src/main/index.ts. Usar create(title) y open() con selectores nativos, confirmar antes de abandonar la lectura y volver a welcome al cancelar o fallar sin perder el libro anterior.
- [x] Separar en src/main/book/controller.ts la apertura interna por ruta de openFromDialog. Desde EditorController.refresh empaquetar en un temporal privado único fuera del proyecto. Validar la candidata antes de reemplazar la vista. Reutilizar createBookView y registerBookProtocol con progreso en memoria.
- [x] Conectar refresh(), export() y close(). Refrescar al abrir y a petición. Restaurar página por ID o startPage. Ante error conservar la última previa válida, marcar stale, permitir reparación y bloquear exportación hasta recuperarla. La integración de turnos llamará a refresh() cuando concluya el agente, también en caso de fallo o cancelación.
- [x] Revisar rutas y tamaños en diálogo nativo antes de publicar. Impedir aperturas y cierres de lectura concurrentes desde menú e IPC. Al salir del proyecto cerrar vistas y archivos antes de retirar temporales propios, vaciar estado y volver al lector sin libro.
- [x] Añadir cobertura en tests/controller.test.ts para el fallo de apertura, página eliminada, recuperación de la previa, progreso independiente y cierre. Comprobar en el código que la vista del libro solo carga el preload de desplazamiento aislado y carece de acceso a window.editor.

`npm run typecheck` y `npm run build` completados. El modo rápido deja pendientes la ejecución de pruebas y la comprobación de los diálogos y vistas en Electron.

## [ ] T3. Integrar Codex, Claude Code, OpenCode, Pi y Hermes Agent

[Plan](../plan/editor-ia-cli.md) §3 y «Procesos y permisos». Requiere el proyecto de T1 y los tipos compartidos iniciados en T0. Los archivos de proveedores se ubican en src/main/editor/providers/.

- [x] Completar ProviderId, ProviderInfo y EditorState en src/shared/editor.ts. Implementar registro en index.ts y transporte en process.ts con detect, start y respond. Resolver instalaciones fuera del libro, incluidos lanzadores npm de Windows, sin shell. Sondear en directorio neutro hasta 10 s por agente. Diferenciar versión, ausencia y autenticación sin bloquear los demás.
- [x] Implementar src/main/editor/prompt.ts con buildPrompt. Incluir contrato v1, página activa, diagnóstico y petición. Acotar a 32 KiB los pares completos del mismo agente y modelo. Leer el proyecto desde disco y tratar su contenido como datos. Pasar mensajes por stdin y preservar BOOK_CSP.
- [x] Implementar codex.ts con app-server por stdio, inicialización, hilo, turno, eventos, permisos e interrupción.
- [x] Implementar claude.ts con entrada y salida stream-json, deltas y solicitudes de control compatibles.
- [x] Implementar pi.ts con RPC, prompt, abort, mensajes, herramientas y selección compatible.
- [ ] Implementar acp.ts compartido por OpenCode y Hermes. Probar ambos comandos por separado con inicialización, sesión, modelo admitido, prompt, actualizaciones, permisos y cancelación. No ofrecer acceso a terminal o archivos del cliente.
- [x] Normalizar eventos fragmentados con buffers limitados, un único end por turno y descarte de eventos obsoletos. Respetar permisos configurados y denegar solicitudes incompatibles. Al cancelar, invalidar peticiones, interrumpir y tras 5 s terminar el árbol propio. Bloquear nuevos turnos hasta confirmar cierre.
- [ ] En tests/editor-providers.test.ts simular los cinco transportes, modelo, caracteres especiales, permisos, rechazo, autenticación, caída y cancelación. Registrar versión y capacidades de cada CLI probada con uso autorizado en un libro desechable. Identificar las que queden sin verificación real.

El adaptador ACP compartido y las simulaciones de los cinco agentes están escritos. Pasaron `npm run typecheck` y `npm run build`. Por el modo rápido queda pendiente ejecutar las simulaciones y verificar versiones, capacidades y funcionamiento con Codex, Claude Code, OpenCode, Pi y Hermes Agent reales. El listado de modelos y los fallos de autenticación se basan en lo que anuncia cada CLI. Algunas credenciales solo se pueden comprobar al iniciar un turno.

## [ ] T4. Completar el chat y validar el flujo de publicación

[Plan](../plan/editor-ia-cli.md) §4 y «Contratos nuevos». Requiere T2 y T3. Reutilizar la entrada de T0.

- [x] Completar EditorController, src/main/index.ts, src/preload/index.ts y src/shared/editor.ts. Integrar detect, send, respond, cancel y eventos state, delta, activity, permission y end. Validar emisor, IDs, modelo y prompt de hasta 64 KiB UTF-8. Rechazar operaciones incompatibles con BUSY y limitar a un turno por carpeta.
- [x] Antes del primer envío por carpeta mostrar ruta, escritura directa, posible envío de datos y recomendación de copia. Pedir confirmación. Ofrecer solo opciones de permiso recibidas, sin aprobación preseleccionada. Al cerrar con actividad confirmar cancelación, esperar cierre y advertir de escrituras parciales.
- [x] Completar src/reader/index.html, index.ts y styles.css con selector de agente y modelo, detección, estado, conversación, permisos, envío, cancelación, actualización, exportación y salida. Mostrar texto sin ejecutar HTML, mantener hilos en memoria por agente y modelo y vaciarlos junto con el contexto de main al cerrar.
- [ ] Ajustar syncViewport mediante editor:layout con ancho validado. En ventanas estrechas alternar chat y previa sin superposición. Restaurar ancho al salir y verificar teclado, foco y anuncios accesibles.
- [ ] Ampliar tests/editor-controller.test.ts con turnos concurrentes, respuestas caducadas, emisor ajeno, cambio de proveedor, cierre, historial y recuperación. Ejecutar npm test y npm run build.
- [ ] Con npm start reproducir el ejemplo del sistema solar del plan, cambiar modelo, cancelar, reparar archivos parciales, exportar y reabrir en lectura. Verificar en el paquete Windows la detección de agentes, el empaquetador y la lectura sin CLI. Comprobar que se conserva la publicación por línea de comandos.

El diseño estrecho alterna chat y vista previa y oculta la vista nativa mientras se escribe. También se añadieron los casos de tests/editor-controller.test.ts y pasó `npm run build`. En Windows se regeneró el paquete en `out/editor-t4`. Como la carpeta del paquete anterior rechazó el traslado, el lanzador busca la nueva entre sus rutas de paquete. Se comprobó que la nueva contiene los adaptadores, el chat y el empaquetador.

Por el modo rápido queda pendiente ejecutar `npm test`, comprobar teclado, foco y anuncios en la aplicación, y validar el flujo del sistema solar, la detección de agentes y la lectura sin CLI en Windows y la publicación por línea de comandos.

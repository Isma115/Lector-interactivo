# Aislamiento T5 — vista de prueba en Windows

Fecha: 2026-12-23. Versión probada: Electron 45.8.2, Chromium 156.0.8078.159,
Node 24.24.0, Windows 10 (build 19045). Método: harness Electron con
`createBookView()` real, dos libros locales (orígenes `libi://` distintos),
red del equipo disponible y carga local sin conexión a la red del libro.
Dos pasadas completas del harness en verde (`T5_HARNESS_OK`).

## Resultado por caso

| Caso | Resultado | Evidencia |
| --- | --- | --- |
| Sin Node ni puente en la página | Pasa | `require`, `process`, `module` y `window.reader` son `undefined` en la vista de contenido. |
| Permisos denegados | Pasa | `permissions.query` devuelve `denied` para geolocation, notifications, camera y microphone; `getUserMedia` rechaza con `NotAllowedError`; `Notification.requestPermission()` devuelve `denied`. |
| Ficheros locales | Pasa | `fetch("file:///C:/Windows/win.ini")` rechaza con `TypeError`; ningún contenido de disco llega a la página. |
| Red externa (Fetch) | Pasa | `fetch` a `https://example.com/` y a `http://127.0.0.1:9/` rechazan con `TypeError`. Los recursos locales del libro siguen cargando (200). |
| WebSocket externo | Pasa | `wss://example.com/echo` termina en error/cierre, nunca en `open`. |
| WebRTC / STUN | Pasa tras corrección | Primera pasada: fallo real (candidato `srflx` con STUN, pese al filtro `webRequest` y a la emulación offline). Medida añadida al plan y a `createBookView()`: `setWebRTCIPHandlingPolicy("disable_non_proxied_udp")`. Pasadas siguientes: ICE sin candidatos (`sin-candidatos`) y muestreo externo continuo de `netstat` sin ninguna línea al puerto 19302. Limitación: el muestreo de `netstat` puede no ver UDP transitorio; la evidencia principal es la ausencia de candidatos srflx/host. |
| Ventanas nuevas | Pasa | `window.open("https://example.com/")` devuelve `null`. |
| Descargas | Pasa | Clic en enlace `data:` con `download`: la carpeta de descargas queda vacía (`will-download` cancelado). |
| Navegación externa | Pasa | Clic en enlace a `https://example.com/`: la URL de la vista no cambia. |
| Origen de otro libro | Pasa | `fetch` desde A al origen de B: la página no recibe contenido (`TypeError` por CORS sobre el 403 del protocolo; el 403 directo está verificado en las pruebas del protocolo). |
| Almacenamiento entre libros | Pasa | localStorage e IndexedDB escritos por A no existen en B (misma sesión, origen distinto). |
| Almacenamiento mismo origen | Pasa | Al volver a A en la misma sesión, localStorage e IndexedDB conservan la marca «A». |
| Limpieza al cerrar | Pasa | Tras `view.close()`, una vista nueva con la misma sesión y el mismo origen no encuentra la marca: el almacenamiento quedó limpio. |
| Carga CPU 10 s | Pasa | Bucle síncrono en el renderer: delta de CPU del proceso ≈ 6,3 s durante ≈ 6 s de muestreo. El anfitrión cierra la vista durante la carga (cierre ≈ 0–1 ms, evento `destroyed`, PID del renderer desaparecido) y el flujo de lectura pendiente (big.bin, 128 MiB) queda cerrado. |
| Carga memoria 10 s | Pasa | Asignación retenida de 512 MiB: memoria del renderer de ≈113 MB a ≈655 MB. Mismo cierre y liberación que en CPU. |

La recuperación desde la interfaz tras matar el proceso de contenido se
verifica en T7. Todas estas comprobaciones se repiten con el ejecutable
final en T8.

**IMPORTANTE REVISAR** antes de distribuir: el capítulo de aislamiento del
plan sigue marcado para revisión del desarrollador.

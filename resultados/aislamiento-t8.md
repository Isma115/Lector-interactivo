# Aislamiento T8 — ejecutable empaquetado

Fecha: 2026-12-23. Binario probado: `LectorInteractivo.exe` (0.1.0) generado
con Electron Forge (Electron 45.8.2, Chromium 156.0.8078.159, Windows 10
build 19045). Método: driver CDP contra el ejecutable empaquetado (con el
libro abierto mediante el diálogo nativo real) y repetición de los casos de
aislamiento del plan sobre el contenido del libro.

## Libro «Inteligencia artificial desde cero»

- Archivo: `examples/inteligencia-artificial-desde-cero.libi`
  (243 429 589 bytes; intervalo exigido 225 000 000–275 000 000).
- Portada + 4 lecciones (qué es la IA, datos y aprendizaje automático,
  redes neuronales, IA generativa), cada una con ejercicio interactivo y
  vídeo local (190 s cada uno) con salto a la mitad verificado.
- Verificado en la vista de prueba y en el ejecutable: regla frente a
  umbral entrenado, memorización frente a generalización (reservados:
  100 % generalizando frente a 83 % memorizando), neurona y red 2-3-1
  (error 0,269 → 0,040 tras 1500 épocas), historias generativas distintas
  según la elección.

## Artefactos de la aplicación

- `out/make/squirrel.windows/x64/LectorInteractivo-0.1.0 Setup.exe`
- `out/make/zip/win32/x64/LectorInteractivo-win32-x64-0.1.0.zip`
- Carpeta empaquetada en el directorio temporal de compilación (`stage-proyecto/out`),
  porque el vigilante de archivos del IDE mantiene bloqueado `out/.../app.asar`
  dentro del workspace (EBUSY al reempaquetar ahí). Si al recompilar en el
  workspace aparece ese error, genera la salida fuera del workspace
  (`LIBRO_FORGE_OUT` no lo evita en Forge 8: compila en una copia externa).

## Aislamiento en el ejecutable (resumen)

| Caso | Resultado |
| --- | --- |
| Puente `window.reader` solo en la interfaz; el libro no ve Node ni el puente | Pasa |
| Permisos (geolocation, camera, microphone, notifications) denegados; `getUserMedia` rechazado | Pasa |
| Ficheros locales (`file://`) y red externa (https/loopback) bloqueados | Pasa |
| WebSocket a `wss://example.com` no abre | Pasa |
| WebRTC con STUN de prueba: sin candidatos (sin srflx) | Pasa |
| `window.open` denegado; navegación externa cancelada | Pasa |
| Descarga iniciada desde el libro cancelada (sin archivo nuevo) | Pasa |
| localStorage no sobrevive a cerrar y reabrir el libro (origen nuevo) | Pasa |
| Cierre durante bucle CPU síncrono: la interfaz responde `idle` en ≈7 ms | Pasa |
| 512 MiB retenidos (suma de procesos ≈488 → 999 MB) y cierre durante la carga en ≈5 ms | Pasa |

Limitaciones: el equipo no se desconectó físicamente de la red; con la red
disponible, todos los intentos externos quedaron bloqueados por la app y el
libro no contiene dependencias remotas. La observación de tráfico STUN se
apoya en la ausencia de candidatos ICE (misma limitación de muestreo que en
T5). Estas comprobaciones se repiten donde aplique en la medición de T9.

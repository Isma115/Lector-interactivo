# Lector Interactivo

Aplicación de Windows para leer, editar y empaquetar libros interactivos en formato `.libi` v1. El lector conserva la interfaz en HTML, CSS y JavaScript, con WebView2 para mostrar las páginas interactivas. Rust gestiona el archivo, el progreso, la navegación, el editor y las CLI de IA.

## Usar el lector

`ejecutar-lector.bat` compila y ejecuta el lector en modo release con Cargo. También admite la ruta de un archivo `.libi` como argumento.

El ejecutable requiere Windows y Microsoft Edge WebView2 Runtime. Para compilar hacen falta Rust estable con el destino MSVC y las herramientas de compilación de Visual Studio. El modo edición usa las CLI instaladas de Codex, Claude Code, OpenCode, Pi y Hermes. Cada CLI puede tener sus propios requisitos de instalación y autenticación.

El progreso se comparte con la versión anterior en `%APPDATA%\LectorInteractivo\progress`. Al editar un libro abierto se crea una copia en Documentos.

## Compilar, empaquetar y probar

```powershell
cargo run --locked --bin LectorInteractivo
cargo run --locked --bin pack -- examples/ia-desde-cero ejemplo.libi
cargo test --locked
cargo run --locked --bin LectorInteractivo -- --smoke examples/inteligencia-artificial-desde-cero.libi
powershell -File tools/package.ps1
```

El script de empaquetado crea los ejecutables en `out/rust` y un ZIP portátil en `out/LectorInteractivo-rust-win.zip`.

El generador de vídeo requiere `ffmpeg` y `ffprobe` en PATH. Para probar un segmento sin reemplazar los vídeos del ejemplo, ejecuta `cargo run --locked --example generar-videos -- --probe`. Quita `--probe` para regenerar los cuatro vídeos.

"# Lector-interactivo" 

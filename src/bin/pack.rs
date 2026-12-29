use lector_interactivo::project::Source;
fn main() {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    let [root, dest] = args.as_slice() else {
        eprintln!("Uso: pack <carpeta> <salida.libi>");
        std::process::exit(2)
    };
    let result = Source::inspect(root.as_ref()).and_then(|s| {
        let bytes = s.pack(dest.as_ref())?;
        println!(
            "Empaquetado: {} entradas, {} bytes de entrada -> {bytes} bytes en {}",
            s.entries().count(),
            s.entries().map(|e| e.1).sum::<u64>(),
            dest.to_string_lossy()
        );
        Ok(())
    });
    if let Err(e) = result {
        eprintln!("Error al empaquetar: {e:#}");
        std::process::exit(1)
    }
}

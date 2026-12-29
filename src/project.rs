use super::*;
use std::collections::BTreeMap;
use std::os::windows::fs::MetadataExt;
use zip::{ZipWriter, write::SimpleFileOptions};

fn publishable(path: &str) -> bool {
    valid_path(path)
        && path.split('/').all(|name| {
            let stem = name.split('.').next().unwrap();
            !matches!(
                name,
                ".git"
                    | "node_modules"
                    | ".ssh"
                    | ".aws"
                    | ".azure"
                    | ".gnupg"
                    | ".kube"
                    | ".codex"
                    | ".claude"
                    | ".opencode"
                    | ".pi"
                    | ".hermes"
                    | ".git-credentials"
                    | ".netrc"
                    | ".npmrc"
                    | ".pypirc"
                    | ".yarnrc"
                    | ".yarnrc.yml"
                    | "auth.json"
                    | "credentials.json"
                    | "secrets.json"
                    | "service-account.json"
                    | "id_rsa"
                    | "id_dsa"
                    | "id_ecdsa"
                    | "id_ed25519"
                    | ".env"
            ) && !name.starts_with(".env.")
                && !name.ends_with('.')
                && !matches!(
                    name.rsplit('.').next(),
                    Some("key" | "pem" | "p12" | "pfx" | "ppk" | "jks" | "keystore")
                )
                && !matches!(stem, "con" | "prn" | "aux" | "nul")
                && !(stem.len() == 4
                    && (stem.starts_with("com") || stem.starts_with("lpt"))
                    && stem.as_bytes()[3].is_ascii_digit())
        })
}

pub fn directory(path: &Path) -> Result<PathBuf> {
    let m = fs::symlink_metadata(path)?;
    ensure!(
        m.is_dir() && m.file_attributes() & 0x400 == 0,
        "El proyecto debe ser una carpeta sin enlaces"
    );
    Ok(path.canonicalize()?)
}
pub fn create(path: &Path, title: &str) -> Result<PathBuf> {
    let root = directory(path)?;
    ensure!(
        root.read_dir()?.next().is_none(),
        "La carpeta de autoría debe estar vacía"
    );
    let title = title.trim();
    let data = serde_json::to_vec_pretty(
        &json!({"format":"libi","version":1,"id":Uuid::new_v4().to_string(),"title":title,"startPage":"inicio","pages":[{"id":"inicio","title":title,"path":"inicio.html"}]}),
    )?;
    Manifest::parse(&data)?;
    let t = title
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let mut html = NamedTempFile::new_in(&root)?;
    writeln!(
        html,
        r#"<!doctype html>
<html lang="es">
<head><meta charset="utf-8"><title>{t}</title></head>
<body><h1>{t}</h1></body>
</html>"#
    )?;
    let mut manifest = NamedTempFile::new_in(&root)?;
    manifest.write_all(&data)?;
    let first = root.join("inicio.html");
    let f = html.persist_noclobber(&first)?;
    if let Err(e) = manifest.persist_noclobber(root.join("book.json")) {
        if File::open(&first)
            .ok()
            .and_then(|v| stamp(&v).ok())
            .is_some_and(|s| stamp(&f).is_ok_and(|orig| orig == s))
        {
            let _ = fs::remove_file(first);
        }
        return Err(e.into());
    }
    Ok(root)
}

pub fn editable_copy(book: &Book, documents: &Path) -> Result<PathBuf> {
    book.check()?;
    let mut files = Vec::new();
    let mut total = 0u64;
    {
        let mut zip = book.zip.lock().unwrap();
        for i in 0..zip.len() {
            let f = zip.by_index_raw(i)?;
            if f.is_dir() {
                continue;
            }
            ensure!(
                publishable(&f.name()?),
                "Entrada no publicable: {}",
                f.name()?
            );
            total = total
                .checked_add(f.size())
                .context("Tamaño fuera de rango")?;
            files.push(f.name()?.into_owned());
        }
    }
    use std::os::windows::ffi::OsStrExt;
    let path: Vec<_> = documents.as_os_str().encode_wide().chain([0]).collect();
    let mut free = 0;
    ensure!(
        unsafe {
            windows_sys::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(
                path.as_ptr(),
                &mut free,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        } != 0
            && total <= free,
        "No hay espacio suficiente en Documentos"
    );
    let dir = tempfile::Builder::new()
        .prefix("LectorInteractivo-")
        .tempdir_in(documents)?;
    let root = directory(dir.path())?;
    for name in files {
        let file = root.join(&name);
        let parent = file.parent().unwrap();
        fs::create_dir_all(parent)?;
        ensure!(directory(parent)? == parent, "Carpeta de destino no segura");
        book.copy_entry(&name, None, &mut File::create_new(file)?)?;
    }
    book.check()?;
    let _ = dir.keep();
    Ok(root)
}

#[derive(PartialEq)]
pub struct Source {
    root: PathBuf,
    files: BTreeMap<String, Stamp>,
    manifest: Vec<u8>,
}
impl Source {
    pub fn entries(&self) -> impl Iterator<Item = (&str, u64)> {
        self.files.iter().map(|(name, s)| (name.as_str(), s.size))
    }
    pub fn inspect(path: &Path) -> Result<Self> {
        let root = directory(path)?;
        let mut files = BTreeMap::new();
        let mut pending = vec![root.clone()];
        while let Some(dir) = pending.pop() {
            ensure!(directory(&dir)? == dir, "La carpeta cambió");
            for entry in dir.read_dir()? {
                let path = entry?.path();
                let name = path
                    .strip_prefix(&root)?
                    .to_str()
                    .context("Ruta inválida")?
                    .replace('\\', "/");
                let meta = fs::symlink_metadata(&path)?;
                ensure!(
                    publishable(&name) && meta.file_attributes() & 0x400 == 0,
                    "Entrada no publicable: {name}"
                );
                if meta.is_dir() {
                    pending.push(path);
                    continue;
                }
                ensure!(
                    meta.is_file() && path.canonicalize()? == path,
                    "Ruta no admitida: {name}"
                );
                let info = stamp(&File::open(&path)?)?;
                ensure!(info.links == 1, "Enlace en la carpeta fuente: {name}");
                files.insert(name, info);
                ensure!(
                    files.len() <= MAX_ENTRIES,
                    "La carpeta supera las 20 000 entradas"
                );
            }
        }
        let mut source = Self {
            root,
            files,
            manifest: Vec::new(),
        };
        source
            .open("book.json")?
            .take(MAX_MANIFEST + 1)
            .read_to_end(&mut source.manifest)?;
        let m = Manifest::parse(&source.manifest)?;
        for p in m.pages {
            ensure!(
                source.files.contains_key(&p.path),
                "Página ausente: {}",
                p.path
            )
        }
        Ok(source)
    }
    fn open(&self, name: &str) -> Result<File> {
        let path = self.root.join(name);
        let file = File::open(&path).with_context(|| format!("No se pudo leer {name}"))?;
        ensure!(
            self.files.get(name) == Some(&stamp(&file)?) && path.canonicalize()? == path,
            "La entrada cambió: {name}"
        );
        Ok(file)
    }
    pub fn pack(&self, dest: &Path) -> Result<u64> {
        let parent = directory(
            std::path::absolute(dest)?
                .parent()
                .context("Destino inválido")?,
        )?;
        let name = dest
            .file_name()
            .and_then(|n| n.to_str())
            .context("Nombre de salida no válido")?;
        ensure!(
            !parent.starts_with(&self.root)
                && name.to_ascii_lowercase().ends_with(".libi")
                && !name.contains(':'),
            "Elige un archivo .libi fuera del proyecto"
        );
        let target = parent.join(name);
        ensure!(
            !target.try_exists()?,
            "La salida ya existe y se conserva: {}",
            target.display()
        );
        ensure!(
            Self::inspect(&self.root)? == *self,
            "La lista de publicación cambió. Vuelve a revisar la exportación."
        );
        let mut tmp = NamedTempFile::new_in(&parent)?;
        let mut zip = ZipWriter::new(io::BufWriter::new(tmp.as_file_mut()));
        for (name, size) in self.entries() {
            let media = matches!(
                name.rsplit('.').next(),
                Some(
                    "mp4" | "webm" | "mov" | "mp3" | "ogg" | "oga" | "wav" | "m4a" | "aac" | "flac"
                )
            );
            let method = if media || size > MAX_DEFLATE {
                Stored
            } else {
                Deflated
            };
            zip.start_file(
                name,
                SimpleFileOptions::default()
                    .compression_method(method)
                    .large_file(size >= u32::MAX as u64),
            )?;
            if name == "book.json" {
                zip.write_all(&self.manifest)?
            } else {
                let mut file = self.open(name)?;
                ensure!(
                    io::copy(&mut (&mut file).take(size + 1), &mut zip)? == size
                        && stamp(&file)? == self.files[name],
                    "El archivo cambió: {name}"
                );
            }
        }
        zip.finish()?.flush()?;
        ensure!(
            directory(&parent)? == parent,
            "La carpeta de publicación cambió"
        );
        let result = tmp.persist_noclobber(target)?;
        Ok(result.metadata()?.len())
    }
}
pub fn preview(root: &Path) -> Result<Book> {
    ensure!(
        directory(root)? == root && !std::env::temp_dir().canonicalize()?.starts_with(root),
        "Carpeta de autoría o temporal no válida"
    );
    let dir = TempDir::new()?;
    let path = dir.path().join("previa.libi");
    Source::inspect(root)?.pack(&path)?;
    let mut book = Book::open(&path)?;
    book.preview = Some(dir);
    book.live_root = Some(root.to_path_buf());
    Ok(book)
}

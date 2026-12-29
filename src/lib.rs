use anyhow::{Context, Result, ensure};
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::{
    collections::HashSet,
    fs::{self, File},
    io::{self, BufReader, Read, Seek, Write},
    path::{Path, PathBuf},
    sync::Mutex,
};
use tempfile::{NamedTempFile, TempDir};
use uuid::Uuid;
use zip::{
    CompressionMethod::{Deflated, Stored},
    ZipArchive,
};

pub mod project;
pub mod protocol;

pub const MAX_MANIFEST: u64 = 1 << 20;
const MAX_ENTRIES: usize = 20000;
const MAX_DEFLATE: u64 = 64 << 20;

#[derive(Debug, Serialize, Deserialize)]
pub struct Page {
    pub id: String,
    pub title: String,
    pub path: String,
}

#[derive(Debug, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Manifest {
    format: String,
    #[serde(deserialize_with = "manifest_version")]
    version: u32,
    pub id: String,
    pub title: String,
    pub start_page: String,
    pub pages: Vec<Page>,
}

fn manifest_version<'de, D: serde::Deserializer<'de>>(de: D) -> std::result::Result<u32, D::Error> {
    let n = f64::deserialize(de)?;
    if n.fract() == 0. && (0. ..=u32::MAX as f64).contains(&n) {
        Ok(n as u32)
    } else {
        Err(serde::de::Error::custom(
            "El campo version debe ser un número entero válido",
        ))
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && !id.starts_with('-')
        && !id.ends_with('-')
        && id
            .bytes()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}
pub fn valid_path(path: &str) -> bool {
    path.split('/').all(|s| {
        !matches!(s, "" | "." | "..")
            && s.bytes()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || b"._-".contains(&c))
    })
}
impl Manifest {
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        ensure!(bytes.len() as u64 <= MAX_MANIFEST, "book.json supera 1 MiB");
        let m: Self = serde_json::from_slice(bytes.strip_prefix(b"\xef\xbb\xbf").unwrap_or(bytes))
            .context("book.json no es un manifiesto válido")?;
        ensure!(
            m.version == 1,
            "Versión de formato no soportada: {}",
            m.version
        );
        ensure!(
            m.format == "libi" && m.id.len() == 36 && Uuid::parse_str(&m.id).is_ok(),
            "Formato o UUID de libro inválido"
        );
        ensure!(
            !m.title.trim().is_empty() && !m.pages.is_empty(),
            "El libro necesita título y páginas"
        );
        let mut ids = HashSet::new();
        let mut paths = HashSet::new();
        for p in &m.pages {
            ensure!(
                valid_id(&p.id) && ids.insert(&p.id) && !p.title.trim().is_empty(),
                "Identificador repetido o página inválida: {}",
                p.id
            );
            ensure!(
                valid_path(&p.path) && p.path.ends_with(".html") && paths.insert(&p.path),
                "Ruta repetida o inválida: {}",
                p.path
            );
        }
        ensure!(ids.contains(&m.start_page), "Página de inicio inexistente");
        Ok(m)
    }
    pub fn index(&self, id: &str) -> Option<usize> {
        self.pages.iter().position(|p| p.id == id)
    }
    pub fn resume(&self, dir: &Path) -> usize {
        let path = dir.join(format!("{}.json", self.id));
        let saved = fs::read(path)
            .ok()
            .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
        saved
            .filter(|s| s["version"] == 1)
            .and_then(|s| self.index(s["lastPageId"].as_str()?))
            .unwrap_or_else(|| self.index(&self.start_page).unwrap())
    }
    pub fn save(&self, dir: &Path, id: &str) -> Result<()> {
        ensure!(self.index(id).is_some(), "Página desconocida");
        fs::create_dir_all(dir)?;
        let mut tmp = NamedTempFile::new_in(dir)?;
        serde_json::to_writer(&mut tmp, &json!({"version":1,"lastPageId":id}))?;
        tmp.persist(dir.join(format!("{}.json", self.id)))?;
        Ok(())
    }
}

#[derive(PartialEq, Eq, Debug)]
struct Stamp {
    volume: u32,
    index: u64,
    links: u32,
    size: u64,
    modified: std::time::SystemTime,
}
fn stamp(f: &File) -> Result<Stamp> {
    use std::os::windows::io::AsRawHandle;
    use windows_sys::Win32::Storage::FileSystem::*;
    let m = f.metadata()?;
    ensure!(m.is_file(), "Se esperaba un archivo");
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // El identificador del archivo distingue sustituciones con el mismo tamaño y fecha.
    if unsafe { GetFileInformationByHandle(f.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    Ok(Stamp {
        volume: info.dwVolumeSerialNumber,
        index: (info.nFileIndexHigh as u64) << 32 | info.nFileIndexLow as u64,
        links: info.nNumberOfLinks,
        size: m.len(),
        modified: m.modified()?,
    })
}

pub struct Book {
    pub manifest: Manifest,
    path: PathBuf,
    stamp: Stamp,
    zip: Mutex<ZipArchive<BufReader<File>>>,
    pub preview: Option<TempDir>,
    pub live_root: Option<PathBuf>,
}
impl Book {
    pub fn open(path: &Path) -> Result<Self> {
        let file = File::open(path).context("No se pudo abrir el libro")?;
        let info = stamp(&file)?;
        let mut zip =
            ZipArchive::new(BufReader::new(file)).context("El libro no es un ZIP válido")?;
        ensure!(!zip.has_duplicate_names(), "Entrada repetida en el libro");
        let mut count = 0;
        for i in 0..zip.len() {
            let f = zip.by_index_raw(i)?;
            if f.is_dir() {
                continue;
            }
            count += 1;
            ensure!(count <= MAX_ENTRIES, "El libro supera las 20 000 entradas");
            ensure!(
                valid_path(&f.name()?) && !f.is_symlink() && !f.encrypted(),
                "Entrada no admitida: {}",
                f.name()?
            );
            ensure!(
                f.data_start()
                    .and_then(|n| n.checked_add(f.compressed_size()))
                    .is_some_and(|end| end <= info.size),
                "Entrada truncada"
            );
            ensure!(
                match f.compression() {
                    Stored => f.size() == f.compressed_size(),
                    Deflated => f.size() <= MAX_DEFLATE,
                    _ => false,
                },
                "Tamaño o compresión no admitidos: {}",
                f.name()?
            );
        }
        let mut bytes = Vec::new();
        zip.by_name("book.json")
            .context("Falta book.json")?
            .take(MAX_MANIFEST + 1)
            .read_to_end(&mut bytes)?;
        let manifest = Manifest::parse(&bytes)?;
        for p in &manifest.pages {
            ensure!(
                zip.index_for_name(&p.path).is_some(),
                "Página ausente: {}",
                p.path
            )
        }
        Ok(Self {
            manifest,
            path: path.to_owned(),
            stamp: info,
            zip: Mutex::new(zip),
            preview: None,
            live_root: None,
        })
    }
    pub fn check(&self) -> Result<()> {
        ensure!(
            File::open(&self.path)
                .and_then(|f| stamp(&f).map_err(io::Error::other))
                .is_ok_and(|s| s == self.stamp),
            "El libro cambió en disco. Vuelve a abrirlo."
        );
        Ok(())
    }
    pub fn copy_entry(
        &self,
        path: &str,
        range: Option<std::ops::Range<u64>>,
        out: &mut impl Write,
    ) -> Result<()> {
        self.check()?;
        let mut zip = self.zip.lock().unwrap();
        if let Some(r) = range {
            let mut f = zip.by_name_seek(path)?;
            ensure!(r.start < r.end && r.end <= f.size(), "Rango inválido");
            f.seek(io::SeekFrom::Start(r.start))?;
            ensure!(
                io::copy(&mut f.take(r.end - r.start), out)? == r.end - r.start,
                "Entrada truncada"
            );
        } else {
            let f = zip.by_name(path)?;
            let n = f.size();
            ensure!(io::copy(&mut f.take(n + 1), out)? == n, "Tamaño incorrecto");
        }
        Ok(())
    }
}

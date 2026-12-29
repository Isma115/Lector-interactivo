use super::*;
use std::ops::Range;
use std::os::windows::fs::FileExt;
use windows::{
    Win32::{
        Foundation::{E_FAIL, E_NOTIMPL, S_FALSE, S_OK},
        System::Com::*,
        UI::Shell::SHCreateMemStream,
    },
    core::{HRESULT, Ref, Result as WinResult, implement},
};

pub const CSP: &str = "default-src 'none'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self'; font-src 'self'; connect-src 'self'; frame-src 'none'; worker-src 'none'; form-action 'none'; base-uri 'none'; frame-ancestors https://lector.localhost";

pub fn mime(name: &str) -> &'static str {
    match name.rsplit('.').next().unwrap() {
        "html" => "text/html; charset=utf-8",
        "css" => "text/css; charset=utf-8",
        "js" | "mjs" => "text/javascript; charset=utf-8",
        "json" => "application/json",
        "svg" => "image/svg+xml",
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        "avif" => "image/avif",
        "woff2" => "font/woff2",
        "mp4" => "video/mp4",
        "webm" => "video/webm",
        "mp3" => "audio/mpeg",
        "ogg" | "oga" => "audio/ogg",
        "wasm" => "application/wasm",
        _ => "application/octet-stream",
    }
}

pub fn range(header: &str, n: u64) -> Option<Range<u64>> {
    let (a, b) = header.trim().strip_prefix("bytes=")?.split_once('-')?;
    if !a.bytes().chain(b.bytes()).all(|c| c.is_ascii_digit()) {
        return None;
    }
    let start = if a.is_empty() {
        n.saturating_sub(b.parse().ok()?)
    } else {
        a.parse().ok()?
    };
    let end = if b.is_empty() || a.is_empty() {
        n
    } else {
        n.min(b.parse::<u64>().ok()?.saturating_add(1))
    };
    (start < end).then_some(start..end)
}

#[derive(Default)]
pub struct Response {
    pub status: u16,
    pub headers: String,
    pub body: Option<Body>,
}
impl Response {
    pub fn error(status: u16) -> Self {
        Self {
            status,
            ..Default::default()
        }
    }
    pub fn into_stream(self) -> Option<IStream> {
        match self.body? {
            Body::Bytes(bytes) => unsafe { SHCreateMemStream(Some(&bytes)) },
            Body::Stored { file, base, length } => Some(
                EntryStream {
                    file,
                    base,
                    length,
                    pos: Mutex::new(0),
                }
                .into(),
            ),
        }
    }
}

pub enum Body {
    Bytes(Vec<u8>),
    Stored { file: File, base: u64, length: u64 },
}
impl Book {
    pub fn serve(&self, name: &str, method: &str, requested: Option<&str>) -> Result<Response> {
        if !valid_path(name) {
            return Ok(Response::error(403));
        }
        if !matches!(method, "HEAD" | "GET") {
            return Ok(Response {
                headers: "Allow: GET, HEAD".into(),
                ..Response::error(405)
            });
        }
        self.check()?;
        let (size, stored, offset, fresh) = {
            let mut zip = self.zip.lock().unwrap();
            let Some(i) = zip.index_for_name(name) else {
                return Ok(Response::error(404));
            };
            let f = zip.by_index_raw(i)?;
            // En vista previa editable, una entrada ya empaquetada se sirve desde la
            // carpeta de autoría si sigue existiendo: así el marco destino puede
            // recargarse durante la generación sin reempaquetar el libro entero.
            let fresh = self.live_root.as_ref().and_then(|dir| {
                let file = File::open(dir.join(name)).ok()?;
                file.metadata().ok().filter(|m| m.is_file()).map(|_| file)
            });
            let stored = f.compression() == Stored || fresh.is_some();
            (
                fresh
                    .as_ref()
                    .and_then(|file| file.metadata().ok())
                    .map(|m| m.len())
                    .unwrap_or_else(|| f.size()),
                stored,
                if fresh.is_some() {
                    0
                } else {
                    f.data_start().context("Offset inválido")?
                },
                fresh,
            )
        };
        let mut res = Response {
            status: 200,
            headers: format!(
                "Content-Type: {}\r\nCache-Control: no-store\r\nX-Content-Type-Options: nosniff\r\nAccept-Ranges: bytes\r\nContent-Security-Policy: {CSP}\r\n",
                mime(name)
            ),
            body: None,
        };
        let mut bytes = 0..size;
        if stored
            && method == "GET"
            && let Some(h) = requested
        {
            let Some(r) = range(h, size) else {
                res.status = 416;
                res.headers += &format!("Content-Range: bytes */{size}\r\nContent-Length: 0");
                return Ok(res);
            };
            res.status = 206;
            res.headers += &format!("Content-Range: bytes {}-{}/{size}\r\n", r.start, r.end - 1);
            bytes = r;
        }
        let length = bytes.end - bytes.start;
        res.headers += &format!("Content-Length: {length}");
        if method == "GET" && length > 0 {
            res.body = Some(if let Some(file) = fresh {
                Body::Stored {
                    file,
                    base: offset + bytes.start,
                    length,
                }
            } else if stored {
                let file = File::open(&self.path)?;
                ensure!(stamp(&file)? == self.stamp, "El libro cambió");
                Body::Stored {
                    file,
                    base: offset + bytes.start,
                    length,
                }
            } else {
                let mut data = Vec::new();
                self.copy_entry(name, None, &mut data)?;
                Body::Bytes(data)
            });
        }
        Ok(res)
    }
}

// WebView2 lee directamente el tramo STORE del ZIP, sin cargar un vídeo entero en memoria.
// El flujo solo comparte un archivo y una posición protegida por un Mutex.
#[implement(IStream, IAgileObject)]
struct EntryStream {
    file: File,
    base: u64,
    length: u64,
    pos: Mutex<u64>,
}
impl IAgileObject_Impl for EntryStream_Impl {}

impl ISequentialStream_Impl for EntryStream_Impl {
    fn Read(&self, p: *mut std::ffi::c_void, cb: u32, count: *mut u32) -> HRESULT {
        let mut pos = self.pos.lock().unwrap();
        let size = (cb as u64).min(self.length.saturating_sub(*pos)) as usize;
        if !count.is_null() {
            unsafe { *count = 0 }
        }
        if size == 0 {
            return if cb == 0 { S_OK } else { S_FALSE };
        }
        if p.is_null() {
            return E_FAIL;
        }
        // COM entrega un búfer de cb bytes válido durante esta llamada.
        let buf = unsafe { std::slice::from_raw_parts_mut(p.cast(), size) };
        let Ok(n) = self.file.seek_read(buf, self.base + *pos) else {
            return E_FAIL;
        };
        *pos += n as u64;
        if !count.is_null() {
            unsafe { *count = n as u32 }
        }
        if n == cb as usize { S_OK } else { S_FALSE }
    }
    fn Write(&self, _: *const std::ffi::c_void, _: u32, _: *mut u32) -> HRESULT {
        E_NOTIMPL
    }
}
impl IStream_Impl for EntryStream_Impl {
    fn Seek(&self, delta: i64, origin: STREAM_SEEK, out: *mut u64) -> WinResult<()> {
        let mut pos = self.pos.lock().unwrap();
        let from = match origin {
            STREAM_SEEK_SET => 0,
            STREAM_SEEK_CUR => *pos,
            STREAM_SEEK_END => self.length,
            _ => return Err(E_FAIL.into()),
        };
        *pos = from.checked_add_signed(delta).ok_or(E_FAIL)?;
        if !out.is_null() {
            unsafe { *out = *pos }
        }
        Ok(())
    }
    fn Stat(&self, p: *mut STATSTG, _: &STATFLAG) -> WinResult<()> {
        if p.is_null() {
            return Err(E_FAIL.into());
        }
        unsafe {
            *p = STATSTG {
                cbSize: self.length,
                r#type: STGTY_STREAM.0 as u32,
                ..Default::default()
            }
        };
        Ok(())
    }
    fn SetSize(&self, _: u64) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn CopyTo(&self, _: Ref<IStream>, _: u64, _: *mut u64, _: *mut u64) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn Commit(&self, _: &STGC) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn Revert(&self) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> WinResult<()> {
        Err(E_NOTIMPL.into())
    }
    fn Clone(&self) -> WinResult<IStream> {
        Err(E_NOTIMPL.into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_book_serves_fresh_source_entry() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let root = project::create(dir.path(), "Prueba")?;
        let book = project::preview(&root)?;
        std::fs::write(root.join("inicio.html"), "<h1>En directo</h1>")?;
        let res = book.serve("inicio.html", "GET", None)?;
        assert_eq!(res.status, 200);
        let Body::Stored { file, base, length } = res.body.unwrap() else {
            panic!("Se esperaba el archivo fresco");
        };
        let mut buf = vec![0u8; length as usize];
        file.seek_read(&mut buf, base)?;
        assert_eq!(String::from_utf8_lossy(&buf), "<h1>En directo</h1>");
        let path = book.preview.as_ref().unwrap().path().join("previa.libi");
        let snapshot = Book::open(&path)?;
        assert!(snapshot.live_root.is_none());
        let res = snapshot.serve("inicio.html", "GET", None)?;
        let Body::Bytes(data) = res.body.unwrap() else {
            panic!("Se esperaba la instantánea empaquetada");
        };
        assert!(String::from_utf8_lossy(&data).contains("<h1>Prueba</h1>"));
        Ok(())
    }
}

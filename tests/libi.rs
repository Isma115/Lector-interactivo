use lector_interactivo::{
    Book, MAX_MANIFEST, Manifest,
    project::{self, Source},
    protocol::{CSP, mime, range},
    valid_path,
};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::Write,
    path::Path,
    process::Command,
};
use tempfile::tempdir;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/book.json")).unwrap()
}
fn parse(v: &Value) -> anyhow::Result<Manifest> {
    Manifest::parse(&serde_json::to_vec(v)?)
}

#[test]
fn format_v1() {
    let mut m = fixture();
    m["unknown"] = json!(true);
    let parsed = parse(&m).unwrap();
    assert_eq!(parsed.index("portada"), Some(0));
    assert!(
        serde_json::to_value(parsed)
            .unwrap()
            .get("unknown")
            .is_none()
    );
    for bytes in [
        vec![255],
        b"bad json".to_vec(),
        vec![32; MAX_MANIFEST as usize + 1],
    ] {
        assert!(Manifest::parse(&bytes).is_err())
    }
    for (field, bad) in [
        ("format", json!("otro")),
        ("version", json!(2)),
        ("id", json!("1234")),
        ("title", json!("  ")),
        ("startPage", json!("ausente")),
        ("pages", json!([])),
    ] {
        let mut v = fixture();
        v[field] = bad;
        assert!(parse(&v).is_err(), "{field}");
    }
}
#[test]
fn invalid_pages() {
    for (field, bad) in [
        ("id", "-ini"),
        ("id", "fin-"),
        ("id", "á"),
        ("id", "portada"),
        ("id", "A"),
        ("title", "  "),
        ("path", "pages/portada/index.html"),
        ("path", "a.js"),
    ] {
        let mut v = fixture();
        v["pages"][1][field] = json!(bad);
        assert!(parse(&v).is_err(), "{bad}");
    }
    for path in [
        "a//b", "../a", "a/../b", "a\\b", "/a", "A", "á", "%20", "a/.", "a\n", "",
    ] {
        assert!(!valid_path(path))
    }
}

#[test]
fn reading_progress() {
    let dir = tempdir().unwrap();
    let m = parse(&fixture()).unwrap();
    let file = dir.path().join(format!("{}.json", m.id));
    for v in [
        "invalid",
        r#"{"version":2,"lastPageId":"aprendizaje-automatico"}"#,
        r#"{"version":1,"lastPageId":"vieja"}"#,
    ] {
        fs::write(&file, v).unwrap();
        assert_eq!(m.resume(dir.path()), 0);
    }
    assert!(m.save(dir.path(), "../x").is_err());
    m.save(dir.path(), "portada").unwrap();
    m.save(dir.path(), "aprendizaje-automatico").unwrap();
    assert_eq!(m.resume(dir.path()), 1);
    assert_eq!(dir.path().read_dir().unwrap().count(), 1);
}

#[test]
fn publication_guards() {
    let d = tempdir().unwrap();
    let root = project::create(d.path(), "A < B & C").unwrap();
    assert!(
        fs::read_to_string(root.join("inicio.html"))
            .unwrap()
            .contains("A &lt; B &amp; C")
    );
    assert!(project::create(&root, "Otro").is_err());
    for name in [
        ".env",
        ".env.local",
        "auth.json",
        "secret.pem",
        ".git",
        "credentials.json",
        "id_rsa",
        "README",
    ] {
        let path = root.join(name);
        fs::write(&path, "secret").unwrap();
        assert!(Source::inspect(&root).is_err(), "{name}");
        fs::remove_file(path).unwrap();
    }
    let file = root.join("inicio.html");
    let link = root.join("linked.html");
    fs::hard_link(&file, &link).unwrap();
    assert!(Source::inspect(&root).is_err());
    fs::remove_file(link).unwrap();
    let reviewed = Source::inspect(&root).unwrap();
    assert!(reviewed.pack(&root.join("x.libi")).is_err());
    let out = tempdir().unwrap();
    let target = out.path().join("x.libi");
    fs::write(&file, "cambio").unwrap();
    assert!(reviewed.pack(&target).is_err());
    assert!(!target.exists());
    fs::remove_file(file).unwrap();
    assert!(Source::inspect(&root).is_err());
}

#[test]
fn ranges() {
    for (h, r) in [
        ("10-19", 10..20),
        ("90-", 90..100),
        ("-15", 85..100),
        ("-200", 0..100),
        ("95-999", 95..100),
    ] {
        assert_eq!(range(&format!("bytes={h}"), 100), Some(r))
    }
    for h in [
        "bytes=0-9,20-29",
        "bytes=50-40",
        "bytes=-0",
        "bytes=100-",
        "bytes=-",
        "items=0-9",
        "bytes=a-b",
        "bytes=+1-3",
    ] {
        assert!(range(h, 100).is_none())
    }
    assert!(range("bytes=0-", 0).is_none());
    assert_eq!(mime("a/b.js"), "text/javascript; charset=utf-8");
    assert_eq!(mime("a.wasm"), "application/wasm");
    assert_eq!(mime("a.bin"), "application/octet-stream");
    assert!(CSP.contains("default-src 'none'") && !CSP.contains("'unsafe-eval'"));
}

#[test]
fn archive_and_streaming() {
    let d = tempdir().unwrap();
    let out = tempdir().unwrap();
    let root = project::create(d.path(), "Prueba").unwrap();
    let data: Vec<_> = (0..100u8).collect();
    fs::write(root.join("test.mp4"), &data).unwrap();
    let target = out.path().join("out.libi");
    let source = Source::inspect(&root).unwrap();
    source.pack(&target).unwrap();
    assert!(source.pack(&target).is_err());
    assert_eq!(out.path().read_dir().unwrap().count(), 1);
    let book = Book::open(&target).unwrap();
    let mut chunk = vec![];
    book.copy_entry("test.mp4", Some(10..20), &mut chunk)
        .unwrap();
    assert_eq!(chunk, &data[10..20]);
    assert!(
        book.copy_entry("inicio.html", Some(3..7), &mut vec![])
            .is_err()
    );
    for (path, method, header, status) in [
        ("test.mp4", "GET", "bytes=10-19", 206),
        ("inicio.html", "GET", "bytes=10-19", 200),
        ("test.mp4", "GET", "bytes=100-", 416),
        ("test.mp4", "HEAD", "bytes=10-19", 200),
        ("otro", "GET", "", 404),
        ("../a", "GET", "", 403),
        ("test.mp4", "PUT", "", 405),
    ] {
        let res = book.serve(path, method, Some(header)).unwrap();
        assert_eq!(res.status, status);
        if method == "HEAD" {
            assert!(res.body.is_none() && res.headers.contains("Content-Length: 100"))
        }
        if status == 206 {
            let mut buf = [0u8; 32];
            let mut n = 0;
            let stream = res.into_stream().unwrap();
            unsafe {
                stream
                    .Read(buf.as_mut_ptr().cast(), 32, Some(&mut n))
                    .ok()
                    .unwrap()
            }
            assert_eq!(n, 10);
            assert_eq!(&buf[..10], &data[10..20]);
        }
    }
    let copy = project::editable_copy(&book, out.path()).unwrap();
    assert_eq!(fs::read(copy.join("test.mp4")).unwrap(), data);
    let preview = project::preview(&copy).unwrap();
    assert_eq!(preview.manifest.id, book.manifest.id);
    fs::write(&target, "sustituido").unwrap();
    assert!(book.check().is_err());
}
#[test]
fn corrupt_zip() {
    let d = tempdir().unwrap();
    let path = d.path().join("bad.libi");
    fs::write(&path, "not zip").unwrap();
    assert!(Book::open(&path).is_err());
    let mut zip = ZipWriter::new(File::create(&path).unwrap());
    zip.start_file(
        "book.json",
        SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
    )
    .unwrap();
    zip.write_all(fixture().to_string().as_bytes()).unwrap();
    zip.finish().unwrap();
    assert!(Book::open(&path).is_err());
}
#[test]
fn unsupported_zip_entries() {
    let d = tempdir().unwrap();
    let out = tempdir().unwrap();
    let root = project::create(d.path(), "Prueba").unwrap();
    fs::write(root.join("segunda.htm"), "").unwrap();
    let path = out.path().join("x.libi");
    Source::inspect(&root).unwrap().pack(&path).unwrap();
    let original = fs::read(&path).unwrap();
    let offset = original
        .windows(4)
        .position(|w| w == b"PK\x01\x02")
        .unwrap();
    for (at, value) in [(10, 99u32), (8, 1), (24, 67108865), (38, 0o120777 << 16)] {
        let mut bytes = original.clone();
        if at == 38 {
            bytes[offset + 5] = 3
        }
        bytes[offset + at..offset + at + 4].copy_from_slice(&value.to_le_bytes());
        fs::write(&path, bytes).unwrap();
        assert!(Book::open(&path).is_err(), "{at}");
    }
    fs::write(&path, &original[..original.len() - 12]).unwrap();
    assert!(Book::open(&path).is_err());
}
#[test]
fn pack_cli() {
    let dir = tempdir().unwrap();
    let out = tempdir().unwrap();
    project::create(dir.path(), "CLI").unwrap();
    let target = out.path().join("out.libi");
    let run = |args: &[&Path]| {
        Command::new(env!("CARGO_BIN_EXE_pack"))
            .args(args)
            .output()
            .unwrap()
            .status
            .code()
            .unwrap()
    };
    assert_eq!(run(&[]), 2);
    assert_eq!(run(&[dir.path(), &target]), 0);
    assert_eq!(run(&[dir.path(), &target]), 1);
    Book::open(&target).unwrap();
}

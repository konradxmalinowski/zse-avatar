//! Installing models from a server that breaks off, lies about content and knows or does not know ranges.

use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        Arc,
    },
};
use zse_core::catalog::Catalog;

#[derive(Clone, Copy, PartialEq)]
enum Fault {
    None,
    /// Every answer stops after 100 kB.
    Cut,
    /// Ignores Range.
    NoRange,
    /// The first answer has one flipped byte.
    CorruptOnce,
    Missing,
}

fn serve(data: Vec<u8>, fault: Fault) -> (String, Arc<AtomicUsize>) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let url = format!("http://{}/f", l.local_addr().unwrap());
    let hits = Arc::new(AtomicUsize::new(0));
    let h = hits.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let n = h.fetch_add(1, Ordering::SeqCst);
            let mut from = 0usize;
            for line in BufReader::new(s.try_clone().unwrap()).lines() {
                let line = line.unwrap();
                if let Some(r) = line.to_lowercase().strip_prefix("range: bytes=") {
                    from = r.trim_end_matches('-').parse().unwrap();
                }
                if line.is_empty() {
                    break;
                }
            }
            if fault == Fault::Missing {
                let _ = s.write_all(b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            if fault == Fault::NoRange {
                from = 0;
            }
            if from >= data.len() {
                let _ = s.write_all(b"HTTP/1.1 416 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n");
                continue;
            }
            let mut body = data[from..].to_vec();
            let status = if from > 0 { format!("206 P\r\nContent-Range: bytes {from}-{}/{}", data.len() - 1, data.len()) } else { "200 OK".into() };
            let head = format!("HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
            if fault == Fault::Cut {
                body.truncate(100_000);
            }
            if fault == Fault::CorruptOnce && n == 0 {
                body[7] ^= 1;
            }
            let _ = s.write_all(head.as_bytes()).and_then(|_| s.write_all(&body));
        }
    });
    (url, hits)
}

fn bytes(n: usize) -> Vec<u8> {
    (0..n).map(|i| (i * 31 % 251) as u8).collect()
}

fn sha(d: &[u8]) -> String {
    Sha256::digest(d).iter().map(|b| format!("{b:02x}")).collect()
}

fn catalog(dir: &Path, urls: &[&str], sha: &str, size: usize, extra: serde_json::Value) -> Catalog {
    let mut f = serde_json::json!({"urls": urls, "sha256": sha, "size": size, "path": "model.bin"});
    for (k, v) in extra.as_object().unwrap() {
        f[k] = v.clone();
    }
    zse_core::download::RETRY_MS.store(1, Ordering::Relaxed);
    let c = serde_json::json!({"format": 1, "items": [{"id": "m", "kind": "llm", "name": "M", "description": "", "license": "", "source": "",
        "version": "1", "disk_mb": 1, "required": false, "files": [f]}]});
    let p = dir.join("catalog.json");
    std::fs::write(&p, c.to_string()).unwrap();
    Catalog::load(&p, &dir.join("models")).unwrap()
}

static GO: AtomicBool = AtomicBool::new(false);

#[test]
fn download_continues_after_every_cut() {
    let d = tempfile::tempdir().unwrap();
    let data = bytes(250_000);
    let (u, hits) = serve(data.clone(), Fault::Cut);
    let c = catalog(d.path(), &[&u], &sha(&data), data.len(), serde_json::json!({}));
    c.install("m", &GO, &mut |_| {}).unwrap();
    assert_eq!(std::fs::read(c.path("m").join("model.bin")).unwrap(), data);
    assert_eq!(hits.load(Ordering::SeqCst), 3, "100 kB each time, nothing downloaded twice");
    assert!(c.installed("m"));
    // Installing again does nothing.
    c.install("m", &GO, &mut |_| {}).unwrap();
    assert_eq!(hits.load(Ordering::SeqCst), 3);
}

#[test]
fn servers_without_ranges_and_corrupted_files_are_handled() {
    for fault in [Fault::NoRange, Fault::CorruptOnce] {
        let d = tempfile::tempdir().unwrap();
        let data = bytes(60_000);
        let (u, _) = serve(data.clone(), fault);
        let c = catalog(d.path(), &[&u], &sha(&data), data.len(), serde_json::json!({}));
        let part = d.path().join(format!("models/downloads/{}.part", &sha(&data)[..16]));
        if fault == Fault::NoRange {
            std::fs::create_dir_all(part.parent().unwrap()).unwrap();
            std::fs::write(&part, &data[..20_000]).unwrap();
        }
        c.install("m", &GO, &mut |_| {}).unwrap();
        assert_eq!(std::fs::read(c.path("m").join("model.bin")).unwrap(), data);
    }
}

#[test]
fn second_address_is_used_when_the_first_is_gone() {
    let d = tempfile::tempdir().unwrap();
    let data = bytes(5000);
    let ((a, _), (b, _)) = (serve(vec![1], Fault::Missing), serve(data.clone(), Fault::None));
    catalog(d.path(), &[&a, &b], &sha(&data), data.len(), serde_json::json!({})).install("m", &GO, &mut |_| {}).unwrap();
}

#[test]
fn wrong_content_is_never_installed() {
    let d = tempfile::tempdir().unwrap();
    let (u, _) = serve(bytes(5000), Fault::None);
    let c = catalog(d.path(), &[&u], &sha(b"something else"), 5000, serde_json::json!({}));
    let e = c.install("m", &GO, &mut |_| {}).unwrap_err().to_string();
    assert!(e.contains("sumę kontrolną"), "{e}");
    assert!(!c.installed("m") && !c.path("m").exists());
}

#[test]
fn cancel_keeps_the_part_and_no_internet_is_explained() {
    let d = tempfile::tempdir().unwrap();
    let data = bytes(5000);
    let (u, _) = serve(data.clone(), Fault::None);
    let c = catalog(d.path(), &[&u], &sha(&data), data.len(), serde_json::json!({}));
    assert!(c.install("m", &AtomicBool::new(true), &mut |_| {}).unwrap_err().to_string().contains("wznowić"));
    let c = catalog(d.path(), &["http://127.0.0.1:9/x"], &sha(&data), 5, serde_json::json!({}));
    assert!(c.install("m", &GO, &mut |_| {}).unwrap_err().to_string().contains("internet"));
}

fn tar_gz(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut b = tar::Builder::new(flate2::write::GzEncoder::new(vec![], flate2::Compression::fast()));
    for (n, d) in entries {
        let mut h = tar::Header::new_gnu();
        h.as_gnu_mut().unwrap().name[..n.len()].copy_from_slice(n.as_bytes());
        h.set_size(d.len() as u64);
        h.set_mode(0o755);
        h.set_cksum();
        b.append(&h, *d).unwrap();
    }
    b.into_inner().unwrap().finish().unwrap()
}

#[test]
fn archives_are_unpacked_selectively_and_cannot_escape() {
    let d = tempfile::tempdir().unwrap();
    let a = tar_gz(&[("pkg/a.txt", b"A"), ("pkg/sub/b.txt", b"B"), ("pkg/junk.wav", b"J")]);
    let (u, _) = serve(a.clone(), Fault::None);
    let c = catalog(
        d.path(),
        &[&u],
        &sha(&a),
        a.len(),
        serde_json::json!({"path": null, "unpack": "tar.gz", "strip": 1, "keep": ["a.txt", "sub/b.txt"]}),
    );
    c.install("m", &GO, &mut |_| {}).unwrap();
    assert!(c.path("m").join("a.txt").exists() && c.path("m").join("sub/b.txt").exists() && !c.path("m").join("junk.wav").exists());
    c.remove("m").unwrap();
    assert!(!c.installed("m") && !c.path("m").exists());

    let a = tar_gz(&[("../../evil.txt", b"X")]);
    let (u, _) = serve(a.clone(), Fault::None);
    let c = catalog(d.path(), &[&u], &sha(&a), a.len(), serde_json::json!({"path": null, "unpack": "tar.gz"}));
    assert!(c.install("m", &GO, &mut |_| {}).is_err());
    assert!(!d.path().join("evil.txt").exists() && !c.installed("m"));
}

#[test]
fn shipped_catalogue_is_complete() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/catalog.json");
    let c = Catalog::load(&root, Path::new("/nonexistent")).unwrap();
    for i in &c.items {
        assert!(!i.files.is_empty() && !i.license.is_empty() && i.source.starts_with("https://"), "{}", i.id);
        for f in &i.files {
            assert!(f.sha256.len() == 64 && f.size > 0 && f.urls.iter().all(|u| u.starts_with("https://")), "{}", i.id);
            assert!(f.path.is_some() != f.unpack.is_some());
        }
    }
    for id in ["asr-parakeet", "vad-silero", "voice-mc-speech", "llm-qwen3.5-2b", "llm-qwen3.5-4b", "llm-qwen3.5-9b"] {
        c.get(id).unwrap();
    }
}

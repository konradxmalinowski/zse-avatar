//! Updating against a local copy of the GitHub interface.

use sha2::{Digest, Sha256};
use std::{
    io::{BufRead, BufReader, Write},
    net::TcpListener,
    sync::{atomic::AtomicBool, Arc, Mutex},
};
use zse_core::update::{replace_file, Outcome, Package, Updater};

type Files = Arc<Mutex<Vec<(String, Vec<u8>)>>>;

fn serve() -> (String, Files) {
    let l = TcpListener::bind("127.0.0.1:0").unwrap();
    let base = format!("http://{}", l.local_addr().unwrap());
    let files: Files = Arc::default();
    let f = files.clone();
    std::thread::spawn(move || {
        for s in l.incoming() {
            let mut s = s.unwrap();
            let mut path = String::new();
            for (i, line) in BufReader::new(s.try_clone().unwrap()).lines().map_while(Result::ok).enumerate() {
                if i == 0 {
                    path = line.split(' ').nth(1).unwrap_or("").to_string();
                }
                if line.is_empty() {
                    break;
                }
            }
            let g = f.lock().unwrap();
            let _ = match g.iter().find(|x| x.0 == path) {
                Some((_, b)) => write!(s, "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", b.len()).and_then(|_| s.write_all(b)),
                None => write!(s, "HTTP/1.1 404 X\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"),
            };
        }
    });
    (base, files)
}

fn publish(base: &str, files: &Files, versions: &[(&str, &[u8], bool)]) {
    let mut g = files.lock().unwrap();
    let mut list = vec![
        serde_json::json!({"tag_name": "assets-v2", "draft": false, "prerelease": false, "assets": []}),
        serde_json::json!({"tag_name": "v9.0.0", "draft": false, "prerelease": true, "assets": []}),
    ];
    for (v, body, honest) in versions {
        let name = format!("ZSE-Avatar_{v}_x64-setup.exe");
        let sha: String = Sha256::digest(if *honest { *body } else { &b"other"[..] }).iter().map(|b| format!("{b:02x}")).collect();
        g.push((format!("/{v}/{name}"), body.to_vec()));
        g.push((format!("/{v}/SHA256SUMS"), format!("{sha}  {name}\n").into_bytes()));
        list.push(serde_json::json!({"tag_name": format!("v{v}"), "draft": false, "prerelease": false, "body": "Zmiany", "published_at": "2026-12-25T10:00:00Z",
            "assets": [{"name": name, "size": body.len(), "browser_download_url": format!("{base}/{v}/{name}")},
                       {"name": "SHA256SUMS", "size": 1, "browser_download_url": format!("{base}/{v}/SHA256SUMS")}]}));
    }
    g.push(("/releases".into(), serde_json::to_vec(&list).unwrap()));
}

#[test]
fn update_keeps_the_way_back_and_reports_the_result() {
    zse_core::download::RETRY_MS.store(1, std::sync::atomic::Ordering::Relaxed);
    let d = tempfile::tempdir().unwrap();
    let (base, files) = serve();
    publish(&base, &files, &[("2.0.0", b"old installer", true), ("2.1.0", b"new installer", true), ("2.2.0", b"tampered", false)]);
    let u = Updater::for_tests(d.path(), "2.0.0", Package::Nsis, format!("{base}/releases"));
    let r = u.releases().unwrap();
    assert_eq!(r.iter().map(|r| (r.version.as_str(), r.newer)).collect::<Vec<_>>(), [("2.2.0", true), ("2.1.0", true), ("2.0.0", false)]);

    let go = AtomicBool::new(false);
    u.prepare("2.1.0", &go, &mut |_| {}).unwrap();
    assert!(d.path().join("2.0.0/ZSE-Avatar_2.0.0_x64-setup.exe").exists(), "installer of the running version is kept");
    assert_eq!(u.local_versions(), ["2.1.0"]);
    let e = u.prepare("2.2.0", &go, &mut |_| {}).unwrap_err().to_string();
    assert!(e.contains("sumę kontrolną"), "{e}");
    assert_eq!(u.local_versions(), ["2.1.0"], "a file with a wrong checksum is never offered");

    // After the update the previous version can be put back offline.
    let after = Updater::for_tests(d.path(), "2.1.0", Package::Nsis, "http://127.0.0.1:9/".into());
    std::fs::write(d.path().join("attempt.json"), r#"{"from":"2.0.0","to":"2.1.0"}"#).unwrap();
    assert_eq!(after.outcome(), Some(Outcome::Updated { from: "2.0.0".into(), to: "2.1.0".into() }));
    assert_eq!(after.outcome(), None);
    assert_eq!(after.local_versions(), ["2.0.0"]);
    assert!(after.releases().unwrap_err().to_string().contains("internet"));

    std::fs::write(d.path().join("attempt.json"), r#"{"from":"2.0.0","to":"2.1.0"}"#).unwrap();
    assert!(matches!(u.outcome(), Some(Outcome::Failed { .. })));
}

#[test]
fn a_program_file_is_replaced_whole() {
    let d = tempfile::tempdir().unwrap();
    let (new, old) = (d.path().join("dl"), d.path().join("app.AppImage"));
    std::fs::write(&new, "new").unwrap();
    std::fs::write(&old, "old").unwrap();
    replace_file(&new, &old).unwrap();
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "new");
    assert_eq!(std::fs::read_to_string(d.path().join("app.previous")).unwrap(), "old");
    assert!(replace_file(&d.path().join("missing"), &old).is_err());
    assert_eq!(std::fs::read_to_string(&old).unwrap(), "new");
}

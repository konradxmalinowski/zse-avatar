//! Downloads that survive a lost connection, a closed application and a corrupted file.

use crate::logs;
use anyhow::{bail, Context, Result};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{Read, Seek, Write},
    path::Path,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        OnceLock,
    },
    time::{Duration, Instant},
};

#[derive(Clone, Copy, Debug, Serialize)]
pub struct Progress {
    pub done: u64,
    pub total: u64,
    /// Bytes per second.
    pub speed: u64,
    /// download, verify or unpack
    pub phase: &'static str,
}

pub const CANCELLED: &str = "Pobieranie wstrzymane. Można je wznowić w dowolnej chwili.";

/// Pause before the second attempt, doubled each time. Tests shorten it.
#[doc(hidden)]
pub static RETRY_MS: AtomicU64 = AtomicU64::new(1500);

/// Connections for `url`. A company proxy from the environment is used for the internet, never for this computer.
pub fn agent(url: &str) -> &'static ureq::Agent {
    static OUT: OnceLock<ureq::Agent> = OnceLock::new();
    static LOCAL: OnceLock<ureq::Agent> = OnceLock::new();
    let local = url.starts_with("http://127.0.0.1:");
    (if local { &LOCAL } else { &OUT }).get_or_init(|| {
        ureq::AgentBuilder::new()
            .timeout_connect(Duration::from_secs(20))
            .timeout_read(Duration::from_secs(45))
            .redirects(8)
            .try_proxy_from_env(!local)
            .user_agent(concat!("zse-avatar/", env!("CARGO_PKG_VERSION")))
            .build()
    })
}

pub fn sha256_file(p: &Path, cancel: &AtomicBool, tick: &mut dyn FnMut(u64)) -> Result<String> {
    let mut f = fs::File::open(p)?;
    let (mut h, mut buf, mut n) = (Sha256::new(), vec![0u8; 1 << 20], 0u64);
    loop {
        if cancel.load(Ordering::Relaxed) {
            bail!(CANCELLED);
        }
        let k = f.read(&mut buf)?;
        if k == 0 {
            return Ok(h.finalize().iter().map(|b| format!("{b:02x}")).collect());
        }
        h.update(&buf[..k]);
        n += k as u64;
        tick(n);
    }
}

/// Words for people, from the errors of the network library.
fn explain(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Status(c, _) => format!("Serwer odpowiedział kodem {c}."),
        ureq::Error::Transport(t) => match t.kind() {
            ureq::ErrorKind::Dns | ureq::ErrorKind::ConnectionFailed => "Brak połączenia z internetem.".into(),
            _ => {
                logs::warn("sieć", t.to_string());
                match t.url().and_then(|u| u.host_str()) {
                    Some(h) => format!("Nie można połączyć się z serwerem {h}."),
                    None => "Połączenie przerwane.".into(),
                }
            }
        },
    }
}

/// Fetch into `part`, continuing what is already there, until its SHA-256 matches. Several addresses are tried in
/// turn; progress is kept between attempts and between runs.
pub fn fetch(urls: &[String], sha256: &str, part: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    let mut last = String::from("brak adresu");
    let size = || fs::metadata(part).map_or(0, |m| m.len());
    let (mut failed, mut n) = (0, 0);
    let first = Duration::from_millis(RETRY_MS.load(Ordering::Relaxed));
    // Attempts are counted from the last progress: a large file comes through even when the line drops every minute.
    while failed < 3.max(urls.len()) && !urls.is_empty() {
        let before = size();
        let r = once(&urls[n % urls.len()], part, cancel, progress);
        n += 1;
        match r {
            Ok(()) => {
                let total = size();
                let got = sha256_file(part, cancel, &mut |n| progress(Progress { done: n, total, speed: 0, phase: "verify" }))?;
                if got == sha256 {
                    return Ok(());
                }
                // Wrong content: nothing of it can be reused.
                fs::remove_file(part)?;
                last = "Pobrany plik ma złą sumę kontrolną.".into();
                failed += 1;
            }
            Err(e) if cancel.load(Ordering::Relaxed) => return Err(e),
            Err(e) => {
                last = format!("{e:#}");
                if size() > before {
                    // This address works, stay with it.
                    failed = 0;
                    n -= 1;
                } else {
                    failed += 1;
                }
                std::thread::sleep(first * (failed as u32 + 1));
            }
        }
    }
    bail!("Nie udało się pobrać pliku. {last}")
}

fn once(url: &str, part: &Path, cancel: &AtomicBool, progress: &mut dyn FnMut(Progress)) -> Result<()> {
    if let Some(d) = part.parent() {
        fs::create_dir_all(d)?;
    }
    let have = fs::metadata(part).map_or(0, |m| m.len());
    let mut req = agent(url).get(url);
    if have > 0 {
        req = req.set("Range", &format!("bytes={have}-"));
    }
    let r = match req.call() {
        Ok(r) => r,
        // Asked for bytes after the end: the file is already complete, the checksum decides.
        Err(ureq::Error::Status(416, _)) => return Ok(()),
        Err(e) => bail!(explain(&e)),
    };
    let resumed = r.status() == 206 && r.header("Content-Range").is_some_and(|c| c.starts_with(&format!("bytes {have}-")));
    let len: Option<u64> = r.header("Content-Length").and_then(|v| v.parse().ok());
    let start = if resumed { have } else { 0 };
    let total = len.map_or(0, |l| start + l);
    let mut f = fs::OpenOptions::new().create(true).write(true).truncate(false).open(part).with_context(|| part.display().to_string())?;
    f.set_len(start)?;
    f.seek(std::io::SeekFrom::Start(start))?;
    let mut body = r.into_reader();
    let (mut buf, mut done) = (vec![0u8; 256 << 10], start);
    let (mut shown, mut mark, mut speed) = (Instant::now(), done, 0f64);
    loop {
        if cancel.load(Ordering::Relaxed) {
            f.sync_all()?;
            bail!(CANCELLED);
        }
        let k = body.read(&mut buf).context("Połączenie przerwane")?;
        if k == 0 {
            break;
        }
        f.write_all(&buf[..k]).context("Nie można zapisać pliku, sprawdź wolne miejsce na dysku")?;
        done += k as u64;
        let dt = shown.elapsed().as_secs_f64();
        if dt > 0.25 {
            let now = (done - mark) as f64 / dt;
            speed = if speed == 0.0 { now } else { speed * 0.7 + now * 0.3 };
            (shown, mark) = (Instant::now(), done);
            progress(Progress { done, total, speed: speed as u64, phase: "download" });
        }
    }
    f.sync_all()?;
    if total > 0 && done < total {
        bail!("Połączenie przerwane.");
    }
    progress(Progress { done, total: total.max(done), speed: speed as u64, phase: "download" });
    Ok(())
}

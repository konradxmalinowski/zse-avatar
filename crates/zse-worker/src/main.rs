//! Worker processes of ZSE Avatar. One program, one role per process:
//!
//! `zse-worker asr|tts|embed|face --model DIR [--device cpu|cuda|directml] [--threads N] ...`
//!
//! Requests come on stdin, results go to stdout (see `zse-ipc`). The process ends when stdin closes.
//! `zse-worker face-pack ...` renders the motion pack used on computers without a fast GPU.

mod asr;
mod embed;
mod face;
mod mel;
mod rt;
mod tts;

use anyhow::{bail, Context, Result};
use std::{collections::HashMap, io::BufReader, path::PathBuf, sync::mpsc, time::Instant};
use zse_ipc::{bytes_to_f32, f32_to_bytes, read_msg, Device, Event, Request, PROTOCOL};

pub struct Args(HashMap<String, String>);

impl Args {
    fn parse(it: impl Iterator<Item = String>) -> Result<Self> {
        let mut m = HashMap::new();
        let mut it = it.peekable();
        while let Some(a) = it.next() {
            let Some(k) = a.strip_prefix("--") else { bail!("unexpected argument {a}") };
            m.insert(k.to_string(), it.next().with_context(|| format!("missing value for --{k}"))?);
        }
        Ok(Self(m))
    }
    pub fn get(&self, k: &str) -> Option<&str> {
        self.0.get(k).map(String::as_str)
    }
    pub fn path(&self, k: &str) -> Result<PathBuf> {
        self.get(k).map(PathBuf::from).with_context(|| format!("--{k} is required"))
    }
    pub fn num<T: std::str::FromStr>(&self, k: &str, default: T) -> Result<T> {
        match self.get(k) {
            None => Ok(default),
            Some(v) => v.parse().ok().with_context(|| format!("--{k}: bad value {v}")),
        }
    }
    pub fn device(&self) -> Result<Device> {
        Ok(match self.get("device").unwrap_or("cpu") {
            "cpu" => Device::Cpu,
            "cuda" => Device::Cuda,
            "directml" => Device::DirectMl,
            o => bail!("unknown device {o}"),
        })
    }
}

fn requests() -> mpsc::Receiver<(Request, Vec<u8>)> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut r = BufReader::with_capacity(1 << 16, std::io::stdin());
        loop {
            match read_msg::<_, Request>(&mut r) {
                Ok(Some(m)) => {
                    if tx.send(m).is_err() {
                        break;
                    }
                }
                Ok(None) => break,
                Err(e) => {
                    rt::log("error", format!("bad message: {e}"));
                    break;
                }
            }
        }
        // stdin closed: the application ended. Leave even if a model is in the middle of a long computation.
        std::thread::sleep(std::time::Duration::from_millis(300));
        std::process::exit(0);
    });
    rx
}

fn fail(id: Option<u64>, e: anyhow::Error) {
    rt::send(&Event::Error { id, msg: format!("{e:#}"), fatal: false }, &[]);
}

fn run() -> Result<()> {
    let mut argv = std::env::args().skip(1);
    let role = argv.next().context("role missing: asr, tts, embed, face or face-pack")?;
    let args = Args::parse(argv)?;
    if role == "face-pack" {
        return face::pack::build(&args);
    }
    let rx = requests();
    let t = Instant::now();
    let ready = |device: Device, model: String| {
        rt::send(&Event::Ready { protocol: PROTOCOL, device: format!("{device:?}").to_lowercase(), model,
                                 load_ms: t.elapsed().as_millis() as u64 }, &[])
    };
    match role.as_str() {
        "asr" => {
            let mut m = asr::Asr::load(&args)?;
            ready(args.device()?, m.name());
            for (req, bin) in rx {
                match req {
                    Request::Transcribe { id } => {
                        let t = Instant::now();
                        match m.transcribe(&bytes_to_f32(&bin)) {
                            Ok(text) => rt::send(&Event::Text { id, text, ms: t.elapsed().as_millis() as u64 }, &[]),
                            Err(e) => fail(Some(id), e),
                        }
                    }
                    Request::Ping { id } => rt::send(&Event::Pong { id }, &[]),
                    _ => fail(None, anyhow::anyhow!("asr: unsupported request")),
                }
            }
        }
        "vad" => {
            let mut m = asr::Vad::load(&args)?;
            ready(Device::Cpu, "silero-vad".into());
            for (req, bin) in rx {
                match req {
                    Request::Vad { id } => match m.feed(&bytes_to_f32(&bin)) {
                        Ok(probs) => rt::send(&Event::Probs { id, probs }, &[]),
                        Err(e) => fail(Some(id), e),
                    },
                    Request::VadReset => m.reset(),
                    Request::Ping { id } => rt::send(&Event::Pong { id }, &[]),
                    _ => fail(None, anyhow::anyhow!("vad: unsupported request")),
                }
            }
        }
        "tts" => {
            let mut m = tts::Tts::load(&args)?;
            ready(Device::Cpu, m.name());
            for (req, _) in rx {
                match req {
                    Request::Synth { id, text, speed } => {
                        let t = Instant::now();
                        match m.synth(&text, speed) {
                            Ok((pcm, phones)) => rt::send(
                                &Event::Audio { id, rate: m.rate, phones, ms: t.elapsed().as_millis() as u64 },
                                &f32_to_bytes(&pcm)),
                            Err(e) => fail(Some(id), e),
                        }
                    }
                    Request::Ping { id } => rt::send(&Event::Pong { id }, &[]),
                    _ => fail(None, anyhow::anyhow!("tts: unsupported request")),
                }
            }
        }
        "embed" => {
            let mut m = embed::Embedder::load(&args)?;
            ready(Device::Cpu, m.name());
            for (req, _) in rx {
                match req {
                    Request::Embed { id, texts } => {
                        let t = Instant::now();
                        match m.embed(&texts) {
                            Ok((dim, v)) => rt::send(
                                &Event::Vectors { id, n: texts.len(), dim, ms: t.elapsed().as_millis() as u64 },
                                &f32_to_bytes(&v)),
                            Err(e) => fail(Some(id), e),
                        }
                    }
                    Request::Ping { id } => rt::send(&Event::Pong { id }, &[]),
                    _ => fail(None, anyhow::anyhow!("embed: unsupported request")),
                }
            }
        }
        "face" => face::run(&args, rx, ready)?,
        o => bail!("unknown role {o}"),
    }
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        if std::env::args().nth(1).as_deref() == Some("face-pack") {
            eprintln!("{e:#}");
        } else {
            rt::send(&Event::Error { id: None, msg: format!("{e:#}"), fatal: true }, &[]);
        }
        std::process::exit(2);
    }
}

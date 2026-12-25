//! ONNX Runtime set-up shared by all roles, and message output.

use anyhow::{Context, Result};
use ort::{
    environment::Environment,
    ep,
    session::{builder::GraphOptimizationLevel, Session},
};
use std::{
    io::Write,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock},
};
use zse_ipc::{write_msg, Device, Event};

static ENV: OnceLock<Environment> = OnceLock::new();
static OUT: Mutex<()> = Mutex::new(());

/// Messages go to stdout from more than one thread; the lock keeps them whole.
pub fn send(ev: &Event, bin: &[u8]) {
    let _g = OUT.lock().unwrap_or_else(|e| e.into_inner());
    let mut w = std::io::stdout().lock();
    if write_msg(&mut w, ev, bin).is_err() {
        // The application is gone. Nothing left to do.
        std::process::exit(0);
    }
    let _ = w.flush();
}

pub fn log(level: &str, msg: impl Into<String>) {
    send(&Event::Log { level: level.into(), msg: msg.into() }, &[]);
}

/// The ONNX Runtime library lies next to this program (or in ZSE_ORT_LIB during development).
fn library() -> PathBuf {
    if let Some(p) = std::env::var_os("ZSE_ORT_LIB") {
        return p.into();
    }
    let name = if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" };
    let dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    [dir.join(name), dir.join("lib").join(name), dir.join("../lib/zse-avatar").join(name)]
        .into_iter()
        .find(|p| p.exists())
        .unwrap_or_else(|| dir.join(name))
}

pub fn env() -> Result<&'static Environment> {
    if let Some(e) = ENV.get() {
        return Ok(e);
    }
    let lib = library();
    let e = ort::init_from(&lib).map_err(|e| anyhow::anyhow!("nie można wczytać {}: {e}", lib.display()))?.with_telemetry(false).build()?;
    Ok(ENV.get_or_init(|| e))
}

pub enum Src<'a> {
    File(&'a Path),
    Bytes(&'a [u8]),
}

pub fn session(src: Src, device: Device, gpu: i32, threads: usize) -> Result<Session> {
    session_with(src, device, gpu, threads, false)
}

pub fn session_with(src: Src, device: Device, gpu: i32, threads: usize, lean: bool) -> Result<Session> {
    let mut b = Session::builder(env()?)?
        .with_optimization_level(GraphOptimizationLevel::Level3)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .with_intra_threads(threads.max(1))
        .map_err(|e| anyhow::anyhow!("{e}"))?
        .with_inter_threads(1)
        .map_err(|e| anyhow::anyhow!("{e}"))?
        // Idle threads sleep instead of spinning: the avatar waits most of the time.
        .with_intra_op_spinning(false)
        .map_err(|e| anyhow::anyhow!("{e}"))?;
    if lean {
        // Keeps one copy of the weights instead of two: a quarter less memory for a fifth more time.
        b = b.with_prepacking(false).map_err(|e| anyhow::anyhow!("{e}"))?;
    }
    // A GPU that was asked for but cannot be used is an error, not a silent fall back to a slow CPU.
    b = match device {
        Device::Cpu => b,
        Device::DirectMl => b
            .with_memory_pattern(false)
            .map_err(|e| anyhow::anyhow!("{e}"))?
            .with_execution_providers([ep::DirectML::default().with_device_id(gpu).build().error_on_failure()])
            .map_err(|e| anyhow::anyhow!("DirectML: {e}"))?,
    };
    match src {
        Src::File(p) => b.commit_from_file(p).with_context(|| format!("model {}", p.display())),
        Src::Bytes(d) => b.commit_from_memory(d).context("model"),
    }
}

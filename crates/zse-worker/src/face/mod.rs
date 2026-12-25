//! The face process: 25 pictures a second of a person who listens, thinks and talks.

mod bank;
mod life;
mod lp;
pub mod pack;

use crate::{rt, Args};
use anyhow::{Context, Result};
use life::{accent, lips, load_motion, Head, Life};
use lp::{load_character, LivePortrait, Look, SIZE};
use std::{
    collections::HashMap,
    sync::mpsc::{Receiver, RecvTimeoutError},
    time::{Duration, Instant},
};
use zse_ipc::{Device, Event, Mood, Phone, Request};

enum Renderer {
    /// Neural rendering of every frame; needs a fast GPU.
    Live { lp: Box<LivePortrait>, head: Head, life: Life },
    /// Playback of the motion pack; runs on any processor.
    Pack(Box<bank::Bank>),
}

impl Renderer {
    fn frame(&mut self, dt: f32, mood: Mood, speech: Option<(&[Phone], f32)>) -> Result<Vec<u8>> {
        let (open, wide) = speech.map_or((0.0, 0.0), |(p, t)| lips(p, t));
        match self {
            Renderer::Pack(b) => b.step(mood, open, wide),
            Renderer::Live { lp, head, life } => {
                let mut l = Look { open, wide, ..Default::default() };
                let a = speech.map_or(0.0, |(p, t)| accent(p, t));
                head.step(dt, mood == Mood::Talk, &mut l);
                life.step(dt, mood, a, &mut l);
                l.pitch += 1.3 * a;
                let k = lp.target(&l)?;
                lp.render(&k)
            }
        }
    }
}

fn shrink(rgb: Vec<u8>, size: u32) -> (Vec<u8>, usize) {
    if size as usize >= SIZE || size < 128 {
        return (rgb, SIZE);
    }
    let img = image::RgbImage::from_raw(SIZE as u32, SIZE as u32, rgb).expect("picture size");
    (image::imageops::resize(&img, size, size, image::imageops::FilterType::Triangle).into_raw(), size as usize)
}

pub fn run(a: &Args, rx: Receiver<(Request, Vec<u8>)>, ready: impl Fn(Device, String)) -> Result<()> {
    let dir = a.path("character")?;
    let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64);
    let live = a.get("mode") == Some("live");
    let mut r = if live {
        let (ch, photo) = load_character(&dir)?;
        let lp = LivePortrait::load(&a.path("model")?, &ch, &photo, a.device()?, a.num("gpu", 0)?, a.num("threads", 2)?)?;
        Renderer::Live { lp: Box::new(lp), head: Head::new(load_motion(&a.path("motion")?)?, seed), life: Life::new(seed) }
    } else {
        Renderer::Pack(Box::new(bank::Bank::load(&a.path("pack")?, seed)?))
    };
    // The first pictures allocate memory and compile shaders. Measure after that, so the application can tell
    // whether this computer keeps up.
    let warm = if live { 3 } else { 1 };
    for _ in 0..warm {
        r.frame(0.04, Mood::Idle, None)?;
    }
    let t = Instant::now();
    r.frame(0.04, Mood::Idle, None)?;
    let first = t.elapsed().as_secs_f32() * 1000.0;
    ready(if live { a.device()? } else { Device::Cpu }, if live { "liveportrait" } else { "motion-pack" }.into());
    let label = if live { "live" } else { "pack" };
    // What this computer will show, not how many it could draw.
    let most = a.num("fps", 25u32)?.clamp(5, 30) as f32;
    rt::send(&Event::FaceStats { fps: (1000.0 / first.max(0.1)).min(most), ms: first, mode: label.into() }, &[]);

    let (mut fps, mut quality, mut size) = (a.num("fps", 25u32)?.clamp(5, 30), 88u8, SIZE as u32);
    let mut speech: HashMap<u64, (Vec<Phone>, f32)> = HashMap::new();
    let mut now: Option<(u64, f32, Instant)> = None;
    let mut mood = Mood::Idle;
    let (mut n, mut next, mut last) = (0u64, Instant::now(), Instant::now());
    let (mut count, mut busy, mut since) = (0u32, 0.0f32, Instant::now());
    loop {
        // Handle messages until the next picture is due.
        loop {
            let wait = next.saturating_duration_since(Instant::now());
            match rx.recv_timeout(wait) {
                Ok((req, _)) => match req {
                    Request::Speech { utt, phones, seconds } => {
                        speech.insert(utt, (phones, seconds));
                    }
                    Request::Clock { utt, pos } => now = Some((utt, pos, Instant::now())),
                    Request::Hush => {
                        speech.clear();
                        now = None;
                    }
                    Request::Mood { mood: m } => mood = m,
                    Request::Quality { fps: f, jpeg, size: s } => (fps, quality, size) = (f.clamp(5, 30), jpeg.clamp(50, 95), s),
                    Request::Ping { id } => rt::send(&Event::Pong { id }, &[]),
                    _ => rt::log("warn", "face: unsupported request"),
                },
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => return Ok(()),
            }
            if Instant::now() >= next {
                break;
            }
        }
        let t = Instant::now();
        let dt = (t - last).as_secs_f32().min(0.2);
        last = t;
        let current = now.and_then(|(u, pos, at)| {
            let (p, sec) = speech.get(&u)?;
            let pos = pos + at.elapsed().as_secs_f32();
            (pos < sec + 0.25).then_some((u, p.as_slice(), pos))
        });
        if let Some((u, ..)) = current {
            let show = if mood == Mood::Idle { Mood::Talk } else { mood };
            let rgb = {
                let (_, p, pos) = current.unwrap();
                r.frame(dt, show, Some((p, pos))).context("render")?
            };
            speech.retain(|k, _| *k >= u);
            emit(rgb, size, quality, &mut n, t);
        } else {
            let rgb = r.frame(dt, mood, None).context("render")?;
            emit(rgb, size, quality, &mut n, t);
        }
        count += 1;
        busy += t.elapsed().as_secs_f32() * 1000.0;
        if since.elapsed() >= Duration::from_secs(1) {
            let s = since.elapsed().as_secs_f32();
            rt::send(&Event::FaceStats { fps: count as f32 / s, ms: busy / count as f32, mode: label.into() }, &[]);
            (count, busy, since) = (0, 0.0, Instant::now());
        }
        next += Duration::from_secs_f32(1.0 / fps as f32);
        // Late: continue from now instead of rushing to catch up.
        if next < Instant::now() {
            next = Instant::now();
        }
    }
}

fn emit(rgb: Vec<u8>, size: u32, quality: u8, n: &mut u64, t: Instant) {
    let (rgb, s) = shrink(rgb, size);
    let jpg = pack::encode(&rgb, s, s, quality);
    *n += 1;
    rt::send(&Event::Frame { n: *n, ms: t.elapsed().as_secs_f32() * 1000.0 }, &jpg);
}

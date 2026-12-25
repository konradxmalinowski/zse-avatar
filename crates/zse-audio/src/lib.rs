//! Microphone and speaker. Streams of the sound library must stay on the thread that made them, so each direction has
//! its own thread that also reopens the device after it was unplugged or changed.

mod resample;

use anyhow::{anyhow, Context, Result};
use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    FromSample, Sample, SampleFormat, SizedSample,
};
pub use resample::Resampler;
use serde::Serialize;
use std::{
    collections::VecDeque,
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use zse_core::{engine::Speaker, hearing::RATE, logs};

#[derive(Clone, Debug, Default, Serialize)]
pub struct Devices {
    pub inputs: Vec<String>,
    pub outputs: Vec<String>,
    pub default_input: Option<String>,
    pub default_output: Option<String>,
}

pub fn devices() -> Devices {
    let h = cpal::default_host();
    let names = |d: Result<Vec<cpal::Device>, _>| -> Vec<String> {
        let mut v: Vec<String> = d.unwrap_or_else(|_: cpal::DevicesError| vec![]).iter().filter_map(|d| d.name().ok()).collect();
        v.dedup();
        v
    };
    Devices {
        inputs: names(h.input_devices().map(|d| d.collect())),
        outputs: names(h.output_devices().map(|d| d.collect())),
        default_input: h.default_input_device().and_then(|d| d.name().ok()),
        default_output: h.default_output_device().and_then(|d| d.name().ok()),
    }
}

/// The chosen device, or the system's default when it is not connected.
fn pick(input: bool, name: Option<&str>) -> Result<cpal::Device> {
    let h = cpal::default_host();
    if let Some(n) = name {
        let found = if input {
            h.input_devices()?.find(|d| d.name().is_ok_and(|x| x == n))
        } else {
            h.output_devices()?.find(|d| d.name().is_ok_and(|x| x == n))
        };
        match found {
            Some(d) => return Ok(d),
            None => logs::warn("audio", format!("urządzenie „{n}” nie jest podłączone, używam domyślnego")),
        }
    }
    if input {
        h.default_input_device().context("Nie znaleziono mikrofonu.")
    } else {
        h.default_output_device().context("Nie znaleziono głośników.")
    }
}

struct Item {
    utt: u64,
    pcm: Vec<f32>,
    /// Next sample to play.
    at: usize,
}

#[derive(Default)]
struct Queue {
    items: VecDeque<Item>,
    /// Sentence and sample that the sound card received last, and when that will be heard.
    now: Option<(u64, usize, Instant)>,
    gain: f32,
}

struct OutShared {
    q: Mutex<Queue>,
    rate: AtomicU32,
    volume: Mutex<f32>,
    broken: AtomicBool,
}

/// Plays sentences one after another.
pub struct Output {
    s: Arc<OutShared>,
    ctl: mpsc::Sender<Option<String>>,
    pub error: Arc<Mutex<Option<String>>>,
}

fn render(s: &OutShared, frames: usize, delay: Duration, mut put: impl FnMut(f32)) {
    let vol = *s.volume.lock().unwrap();
    let mut q = s.q.lock().unwrap();
    let mut now = None;
    for i in 0..frames {
        let Some(it) = q.items.front_mut() else {
            put(0.0);
            continue;
        };
        if now.is_none() {
            now = Some((it.utt, it.at, Instant::now() + delay + Duration::from_secs_f64(i as f64 / s.rate.load(Ordering::Relaxed).max(1) as f64)));
        }
        let v = it.pcm.get(it.at).copied().unwrap_or(0.0);
        it.at += 1;
        if it.at >= it.pcm.len() {
            q.items.pop_front();
        }
        // Volume changes glide, so they never click.
        q.gain += (vol - q.gain) * 0.002;
        put((v * q.gain).clamp(-1.0, 1.0));
    }
    if now.is_some() || q.items.is_empty() && q.now.is_some_and(|n| n.2.elapsed() > Duration::from_millis(400)) {
        q.now = now;
    }
}

fn open_out(s: &Arc<OutShared>, name: Option<&str>) -> Result<cpal::Stream> {
    let d = pick(false, name)?;
    let c = d.default_output_config().context("Nie można odczytać ustawień głośników")?;
    let old = s.rate.swap(c.sample_rate().0, Ordering::SeqCst);
    if old != 0 && old != c.sample_rate().0 {
        s.q.lock().unwrap().items.clear(); // made for the previous device
    }
    fn go<T: SizedSample + FromSample<f32>>(d: &cpal::Device, c: &cpal::StreamConfig, s: Arc<OutShared>) -> Result<cpal::Stream> {
        let ch = c.channels as usize;
        let e = s.clone();
        Ok(d.build_output_stream(
            c,
            move |out: &mut [T], info: &cpal::OutputCallbackInfo| {
                let t = info.timestamp();
                let delay = t.playback.duration_since(&t.callback).unwrap_or_default().min(Duration::from_millis(400));
                let mut it = out.chunks_mut(ch);
                render(&s, it.len(), delay, |v| {
                    if let Some(f) = it.next() {
                        f.fill(T::from_sample(v))
                    }
                });
            },
            move |err| {
                logs::warn("audio", format!("głośniki: {err}"));
                e.broken.store(true, Ordering::SeqCst);
            },
            None,
        )?)
    }
    let cfg = c.config();
    let st = match c.sample_format() {
        SampleFormat::F32 => go::<f32>(&d, &cfg, s.clone()),
        SampleFormat::I16 => go::<i16>(&d, &cfg, s.clone()),
        SampleFormat::I32 => go::<i32>(&d, &cfg, s.clone()),
        SampleFormat::U16 => go::<u16>(&d, &cfg, s.clone()),
        SampleFormat::U8 => go::<u8>(&d, &cfg, s.clone()),
        f => Err(anyhow!("nieobsługiwany format dźwięku {f}")),
    }
    .context("Nie można otworzyć głośników")?;
    st.play()?;
    s.broken.store(false, Ordering::SeqCst);
    logs::info("audio", format!("głośniki: {} {} Hz", d.name().unwrap_or_default(), c.sample_rate().0));
    Ok(st)
}

/// Keep a stream open: on request with another device, and again after a failure.
fn keep(
    what: &'static str,
    rx: mpsc::Receiver<Option<String>>,
    mut name: Option<String>,
    error: Arc<Mutex<Option<String>>>,
    broken: impl Fn() -> bool,
    mut open: impl FnMut(Option<&str>) -> Result<cpal::Stream>,
) {
    let mut stream = None;
    let mut told = false;
    loop {
        if stream.is_none() {
            match open(name.as_deref()) {
                Ok(s) => {
                    stream = Some(s);
                    told = false;
                    *error.lock().unwrap() = None;
                }
                Err(e) => {
                    if !std::mem::replace(&mut told, true) {
                        logs::error("audio", format!("{what}: {e:#}"));
                    }
                    *error.lock().unwrap() = Some(format!("{e:#}"));
                }
            }
        }
        match rx.recv_timeout(Duration::from_millis(1000)) {
            Ok(n) => {
                name = n;
                stream = None;
            }
            Err(mpsc::RecvTimeoutError::Timeout) => {
                if broken() {
                    stream = None;
                }
            }
            Err(_) => return,
        }
    }
}

impl Output {
    pub fn new(name: Option<String>, volume: f32) -> Self {
        let s = Arc::new(OutShared {
            q: Mutex::new(Queue { gain: volume, ..Default::default() }),
            rate: AtomicU32::new(0),
            volume: Mutex::new(volume),
            broken: AtomicBool::new(false),
        });
        let (ctl, rx) = mpsc::channel();
        let error = Arc::new(Mutex::new(None));
        let (a, b, e) = (s.clone(), s.clone(), error.clone());
        std::thread::Builder::new()
            .name("audio-out".into())
            .spawn(move || keep("głośniki", rx, name, e, move || b.broken.load(Ordering::SeqCst), |n| open_out(&a, n)))
            .expect("thread");
        Self { s, ctl, error }
    }
    pub fn set_device(&self, name: Option<String>) {
        let _ = self.ctl.send(name);
    }
    pub fn set_volume(&self, v: f32) {
        *self.s.volume.lock().unwrap() = v.clamp(0.0, 1.0);
    }
}

impl Speaker for Output {
    fn enqueue(&self, utt: u64, pcm: Vec<f32>, rate: u32) {
        let to = match self.s.rate.load(Ordering::SeqCst) {
            0 => 48000,
            r => r,
        };
        let mut r = Resampler::new(rate, to);
        let mut out = r.push(&pcm);
        out.extend(r.finish());
        out.resize(out.len() + to as usize * 12 / 100, 0.0); // a breath between sentences
        self.s.q.lock().unwrap().items.push_back(Item { utt, pcm: out, at: 0 });
    }
    fn stop(&self) {
        let mut q = self.s.q.lock().unwrap();
        q.items.clear();
        q.now = None;
    }
    fn position(&self) -> Option<(u64, f32)> {
        let q = self.s.q.lock().unwrap();
        let rate = self.s.rate.load(Ordering::Relaxed).max(1) as f32;
        match q.now {
            Some((utt, at, when)) => {
                let t = Instant::now();
                let shift = if t >= when { (t - when).as_secs_f32().min(0.4) } else { -(when - t).as_secs_f32() };
                Some((utt, (at as f32 / rate + shift).max(0.0)))
            }
            // Queued but not yet fetched by the sound card.
            None => q.items.front().map(|i| (i.utt, 0.0)),
        }
    }
}

type OnPcm = Arc<dyn Fn(&[f32]) + Send + Sync>;

/// Delivers 16 kHz mono sound from the microphone.
pub struct Input {
    ctl: mpsc::Sender<Option<String>>,
    pub error: Arc<Mutex<Option<String>>>,
}

fn open_in(name: Option<&str>, sink: &OnPcm, broken: &Arc<AtomicBool>) -> Result<cpal::Stream> {
    let d = pick(true, name)?;
    let c = d.default_input_config().context("Nie można odczytać ustawień mikrofonu")?;
    fn go<T: SizedSample>(d: &cpal::Device, c: &cpal::StreamConfig, sink: OnPcm, broken: Arc<AtomicBool>) -> Result<cpal::Stream>
    where
        f32: FromSample<T>,
    {
        let ch = c.channels as usize;
        let mut r = Resampler::new(c.sample_rate.0, RATE as u32);
        Ok(d.build_input_stream(
            c,
            move |x: &[T], _: &_| {
                let mono: Vec<f32> = x.chunks(ch).map(|f| f.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / ch as f32).collect();
                sink(&r.push(&mono));
            },
            move |err| {
                logs::warn("audio", format!("mikrofon: {err}"));
                broken.store(true, Ordering::SeqCst);
            },
            None,
        )?)
    }
    let cfg = c.config();
    let (s, b) = (sink.clone(), broken.clone());
    let st = match c.sample_format() {
        SampleFormat::F32 => go::<f32>(&d, &cfg, s, b),
        SampleFormat::I16 => go::<i16>(&d, &cfg, s, b),
        SampleFormat::I32 => go::<i32>(&d, &cfg, s, b),
        SampleFormat::U16 => go::<u16>(&d, &cfg, s, b),
        SampleFormat::U8 => go::<u8>(&d, &cfg, s, b),
        f => Err(anyhow!("nieobsługiwany format dźwięku {f}")),
    }
    .context("Nie można otworzyć mikrofonu. Sprawdź, czy system pozwala programom z niego korzystać")?;
    st.play()?;
    broken.store(false, Ordering::SeqCst);
    logs::info("audio", format!("mikrofon: {} {} Hz", d.name().unwrap_or_default(), c.sample_rate().0));
    Ok(st)
}

impl Input {
    pub fn new(name: Option<String>, sink: impl Fn(&[f32]) + Send + Sync + 'static) -> Self {
        let (ctl, rx) = mpsc::channel();
        let error = Arc::new(Mutex::new(None));
        let (e, sink, broken): (_, OnPcm, _) = (error.clone(), Arc::new(sink), Arc::new(AtomicBool::new(false)));
        let b = broken.clone();
        std::thread::Builder::new()
            .name("audio-in".into())
            .spawn(move || keep("mikrofon", rx, name, e, move || b.load(Ordering::SeqCst), |n| open_in(n, &sink, &broken)))
            .expect("thread");
        Self { ctl, error }
    }
    pub fn set_device(&self, name: Option<String>) {
        let _ = self.ctl.send(name);
    }
}

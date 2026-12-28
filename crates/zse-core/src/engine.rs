//! The conversation: microphone, recognition, answer, voice and face as one flow that can be interrupted at any
//! moment.
//!
//! Every question gets a number. Whatever belongs to an older number (a sentence still being written, sound still
//! being made) is thrown away, so two answers never overlap.

use crate::{
    catalog::Catalog,
    config::{Dirs, FaceMode, LowMemory, Settings, TalkMode},
    dialog::{Dialog, Llm_, Source, GREETING, INVITATIONS},
    hearing::{self, Heard, Segmenter, BLOCK, RATE},
    hw::{Hardware, Load, Monitor},
    kb::Knowledge,
    llm::LlamaServer,
    logs,
    plan::{self, Measured, Plan},
    polish::{for_speech, sentences},
    proc::{self, Limits, Spec, State, Status, Worker},
    stats::Stats,
};
use anyhow::{bail, Context, Result};
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex, RwLock,
    },
    time::{Duration, Instant},
};
use zse_ipc::{f32_to_bytes, Event, Mood, Request};

/// Where speech goes. Implemented by the sound card and, in tests, by a clock.
pub trait Speaker: Send + Sync {
    fn enqueue(&self, utt: u64, pcm: Vec<f32>, rate: u32);
    /// Silence now, forget everything queued.
    fn stop(&self);
    /// Sentence that is heard at this moment and the position in it, seconds.
    fn position(&self) -> Option<(u64, f32)>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Phase {
    /// Models are loading or the conversation is not started.
    Loading,
    Idle,
    /// Somebody is speaking to the avatar.
    Hearing,
    Transcribing,
    Thinking,
    Speaking,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct Latency {
    pub asr_ms: Option<u64>,
    /// Question to first complete sentence.
    pub answer_ms: Option<u64>,
    pub tts_ms: Option<u64>,
    /// End of the question to the first sound.
    pub total_ms: Option<u64>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum UiEvent {
    Phase {
        phase: Phase,
    },
    /// The visitor's words.
    User {
        id: u64,
        text: String,
    },
    /// One more sentence of answer `id`.
    Say {
        id: u64,
        text: String,
    },
    /// Answer `id` is complete.
    Answer {
        id: u64,
        text: String,
        source: Source,
        passages: Vec<String>,
    },
    Interrupted,
    NotHeard,
    /// The conversation on the screen can be cleared.
    Reset,
    Notice {
        level: &'static str,
        text: String,
    },
    Latency {
        latency: Latency,
    },
}

#[derive(Clone, Debug, Serialize)]
pub struct FaceInfo {
    pub mode: String,
    pub fps: f32,
    pub ms: f32,
}

struct Procs {
    asr: Option<Worker>,
    vad: Option<Worker>,
    tts: Option<Worker>,
    face: Option<Worker>,
}

type Emit = Arc<dyn Fn(UiEvent) + Send + Sync>;
type FrameSink = Arc<dyn Fn(Vec<u8>) + Send + Sync>;

struct Mic {
    held: bool,
    clip: Vec<f32>,
    pre: Vec<f32>,
    seg: Segmenter,
    block: Vec<f32>,
}

pub struct Engine {
    pub dirs: Dirs,
    pub hw: Hardware,
    pub catalog: Catalog,
    pub stats: Stats,
    pub llm: LlamaServer,
    worker_exe: PathBuf,
    settings: RwLock<Settings>,
    plan: RwLock<Plan>,
    measured: Mutex<Measured>,
    dialog: Dialog,
    procs: RwLock<Procs>,
    speaker: Arc<dyn Speaker>,
    emit: Emit,
    frames: FrameSink,
    /// Number of the current question.
    turn: AtomicU64,
    utt: AtomicU64,
    phase: Mutex<Phase>,
    running: AtomicBool,
    thinking: AtomicU64,
    transcribing: AtomicBool,
    hearing: AtomicBool,
    /// Sentences handed to the voice and not yet in the speaker's queue.
    voicing: AtomicU64,
    recent: Mutex<Vec<String>>,
    latency: Mutex<Latency>,
    asked_at: Mutex<Option<(u64, Instant)>>,
    last_active: Mutex<Instant>,
    fresh: AtomicBool,
    mic_tx: Mutex<Option<mpsc::Sender<MicMsg>>>,
    face_info: Mutex<Option<FaceInfo>>,
    pub level: Mutex<f32>,
    last_load: Mutex<Load>,
    memory_strikes: Mutex<u32>,
    llm_paused: AtomicBool,
}

enum MicMsg {
    Pcm(Vec<f32>),
    Down,
    Up,
    Reset,
}

/// The sound card plays a moment after it is asked where it is; the picture needs a moment to reach the screen.
const FACE_LEAD: f32 = 0.05;

fn worker_exe() -> PathBuf {
    let name = if cfg!(windows) { "zse-worker.exe" } else { "zse-worker" };
    if let Some(p) = std::env::var_os("ZSE_WORKER") {
        return p.into();
    }
    std::env::current_exe().ok().and_then(|p| p.parent().map(|d| d.join(name))).unwrap_or_else(|| name.into())
}

impl Engine {
    pub fn new(dirs: Dirs, settings: Settings, speaker: Arc<dyn Speaker>, emit: Emit, frames: FrameSink) -> Result<Arc<Self>> {
        dirs.create()?;
        let hw = Hardware::detect();
        let catalog = Catalog::load(&dirs.resources.join("catalog.json"), &dirs.models)?;
        catalog.clean();
        let measured: Measured =
            std::fs::read(dirs.data.join("measured.json")).ok().and_then(|b| serde_json::from_slice(&b).ok()).unwrap_or_default();
        let kb = Arc::new(Knowledge::load(&dirs.resources.join("knowledge"), &dirs.knowledge())?);
        logs::info(
            "app",
            format!(
                "{} | {} ({} rdzeni) | {} MB RAM | {}",
                hw.os,
                hw.cpu,
                hw.cores,
                hw.ram_mb,
                hw.gpus.iter().map(|g| g.vram_mb.map_or(g.name.clone(), |m| format!("{} {m} MB", g.name))).collect::<Vec<_>>().join(", ")
            ),
        );
        let p = plan::make(&hw, &settings, &measured);
        let e = Arc::new(Self {
            stats: Stats::new(&dirs.data),
            worker_exe: worker_exe(),
            dialog: Dialog::new(kb, "Konrad"),
            plan: RwLock::new(p),
            settings: RwLock::new(settings),
            measured: Mutex::new(measured),
            llm: LlamaServer::default(),
            catalog,
            hw,
            dirs,
            procs: RwLock::new(Procs { asr: None, vad: None, tts: None, face: None }),
            speaker,
            emit,
            frames,
            turn: AtomicU64::new(0),
            utt: AtomicU64::new(0),
            phase: Mutex::new(Phase::Loading),
            running: AtomicBool::new(false),
            thinking: AtomicU64::new(0),
            transcribing: AtomicBool::new(false),
            hearing: AtomicBool::new(false),
            voicing: AtomicU64::new(0),
            recent: Mutex::default(),
            latency: Mutex::default(),
            asked_at: Mutex::new(None),
            last_active: Mutex::new(Instant::now()),
            fresh: AtomicBool::new(true),
            mic_tx: Mutex::new(None),
            face_info: Mutex::new(None),
            level: Mutex::new(0.0),
            last_load: Mutex::default(),
            memory_strikes: Mutex::new(0),
            llm_paused: AtomicBool::new(false),
        });
        Ok(e)
    }

    pub fn settings(&self) -> Settings {
        self.settings.read().unwrap().clone()
    }
    pub fn plan(&self) -> Plan {
        self.plan.read().unwrap().clone()
    }
    pub fn phase(&self) -> Phase {
        *self.phase.lock().unwrap()
    }
    pub fn latency(&self) -> Latency {
        *self.latency.lock().unwrap()
    }
    pub fn face_info(&self) -> Option<FaceInfo> {
        self.face_info.lock().unwrap().clone()
    }
    pub fn knowledge(&self) -> Arc<Knowledge> {
        self.dialog.knowledge()
    }
    pub fn is_running(&self) -> bool {
        self.running.load(Ordering::SeqCst)
    }

    fn notice(&self, level: &'static str, text: impl Into<String>) {
        let text = text.into();
        logs::write(level, "app", &text);
        (self.emit)(UiEvent::Notice { level, text });
    }

    fn shown(&self, t: &str) -> String {
        if self.settings.read().unwrap().log_text {
            format!("{t:?}")
        } else {
            format!("<{} zn.>", t.chars().count())
        }
    }

    /// Items that must be installed before a conversation is possible with the current plan.
    pub fn missing(&self) -> Vec<String> {
        let s = self.settings();
        let p = self.plan();
        let mut need = vec!["asr-parakeet".to_string(), "vad-silero".into(), s.voice];
        if let Some(l) = p.llm {
            need.extend(["runtime-llm".to_string(), l]);
        }
        if p.face_live {
            need.push("face-live".into());
        }
        need.retain(|i| !self.catalog.installed(i));
        need
    }

    fn limits(&self) -> Limits {
        Limits { priority: self.settings().priority, cpu_percent: self.plan().cpu_percent }
    }

    fn worker(&self, role: &str, args: &[(&str, String)], sink: impl Fn(Event, Vec<u8>) + Send + Sync + 'static) -> Worker {
        let mut a = vec![role.to_string()];
        for (k, v) in args {
            a.extend([format!("--{k}"), v.clone()]);
        }
        // The package keeps ONNX Runtime among the resources; the worker looks next to itself otherwise.
        let lib = self.dirs.resources.join(if cfg!(windows) { "onnxruntime.dll" } else { "libonnxruntime.so" });
        let envs = if lib.exists() { vec![("ZSE_ORT_LIB".to_string(), lib.to_string_lossy().to_string())] } else { vec![] };
        Worker::start(Spec { name: role.into(), program: self.worker_exe.clone(), args: a, envs, limits: self.limits() }, sink)
    }

    fn start_face(self: &Arc<Self>) {
        let (p, s) = (self.plan(), self.settings());
        let all = self.dirs.resources.join("characters");
        let known = all.join(&s.character).join("motion.zsepack").exists();
        let ch = all.join(if known { &s.character } else { crate::config::DEFAULT_CHARACTER });
        let mut a = vec![("character", ch.to_string_lossy().to_string()), ("fps", p.fps.to_string())];
        let live = p.face_live && self.catalog.installed("face-live");
        if live {
            a.extend([
                ("mode", "live".into()),
                ("device", "directml".into()),
                ("gpu", p.face_adapter.to_string()),
                ("threads", "2".into()),
                ("model", self.catalog.path("face-live").to_string_lossy().into()),
                ("motion", self.dirs.resources.join("motion.json").to_string_lossy().into()),
            ]);
        } else {
            a.push(("pack", ch.join("motion.zsepack").to_string_lossy().into()));
        }
        let me = Arc::downgrade(self);
        let slow = AtomicU64::new(0);
        let w = self.worker("face", &a, move |e, bin| {
            let Some(me) = me.upgrade() else { return };
            match e {
                Event::Frame { .. } => (me.frames)(bin),
                Event::FaceStats { fps, ms, mode } => {
                    if live {
                        // Three slow seconds in a row: this card cannot draw the face in time.
                        let n = if fps < 20.0 {
                            slow.fetch_add(1, Ordering::SeqCst) + 1
                        } else {
                            slow.store(0, Ordering::SeqCst);
                            0
                        };
                        if n == 4 {
                            let m = me.clone();
                            std::thread::spawn(move || m.live_face_failed(fps));
                        }
                    }
                    *me.face_info.lock().unwrap() = Some(FaceInfo { mode, fps, ms });
                }
                _ => {}
            }
        });
        let _ = w.send(&Request::Quality { fps: p.fps, jpeg: p.jpeg, size: p.size }, &[]);
        if live {
            // A card that cannot run the model at all fails during loading.
            let (me, probe) = (Arc::downgrade(self), w.clone());
            std::thread::spawn(move || {
                if let Err(e) = probe.wait_ready(Duration::from_secs(120)) {
                    if probe.status().state != State::Stopped {
                        logs::warn("face", format!("{e:#}"));
                        if let Some(me) = me.upgrade() {
                            me.live_face_failed(0.0);
                        }
                    }
                }
            });
        }
        self.procs.write().unwrap().face = Some(w);
    }

    /// Remember that live rendering does not work here and continue with the motion pack.
    fn live_face_failed(self: &Arc<Self>, fps: f32) {
        if !self.plan().face_live {
            return;
        }
        let m = Measured { fingerprint: self.hw.fingerprint(), live_fps: Some(fps) };
        let _ = crate::store::write_atomic(&self.dirs.data.join("measured.json"), &serde_json::to_vec(&m).unwrap_or_default());
        *self.measured.lock().unwrap() = m;
        *self.plan.write().unwrap() = plan::make(&self.hw, &self.settings(), &self.measured.lock().unwrap());
        self.notice("warn", "Ta karta nie nadąża z renderem twarzy na żywo. Przełączam na paczkę ruchu.");
        let old = self.procs.write().unwrap().face.take();
        if let Some(w) = old {
            w.stop();
        }
        self.start_face();
    }

    /// Forget the measurement and try live rendering again.
    pub fn retry_live_face(self: &Arc<Self>) -> Result<()> {
        *self.measured.lock().unwrap() = Measured::default();
        let _ = std::fs::remove_file(self.dirs.data.join("measured.json"));
        self.apply(Settings { face_mode: FaceMode::Live, ..self.settings() })
    }

    /// Start all processes. Returns when a conversation is possible; the language model may still be loading.
    pub fn start(self: &Arc<Self>) -> Result<()> {
        if self.running.swap(true, Ordering::SeqCst) {
            return Ok(());
        }
        let r = self.start_inner();
        if let Err(e) = &r {
            logs::error("app", format!("{e:#}"));
            self.stop();
        }
        r
    }

    fn start_inner(self: &Arc<Self>) -> Result<()> {
        if !self.worker_exe.exists() {
            bail!("Brak pliku {}. Zainstaluj program ponownie.", self.worker_exe.display());
        }
        let need: Vec<String> =
            self.missing().into_iter().filter(|m| m.starts_with("asr") || m.starts_with("vad") || m.starts_with("voice")).collect();
        if !need.is_empty() {
            bail!("Brakuje modeli: {}. Pobierz je w Ustawieniach, na stronie Modele AI.", need.join(", "));
        }
        let (p, s) = (self.plan(), self.settings());
        proc::set_cpu_limit(p.cpu_percent);
        *self.last_active.lock().unwrap() = Instant::now();
        self.start_face();
        let path = |id: &str| self.catalog.path(id).to_string_lossy().to_string();
        let asr = self.worker(
            "asr",
            &[("model", path("asr-parakeet")), ("threads", p.asr_threads.to_string()), ("lean", (p.asr_lean as u8).to_string())],
            |_, _| {},
        );
        let vad = self.worker("vad", &[("model", path("vad-silero"))], |_, _| {});
        let tts = self.worker("tts", &[("model", path(&s.voice)), ("threads", p.asr_threads.min(4).to_string())], |_, _| {});
        {
            let mut g = self.procs.write().unwrap();
            (g.asr, g.vad, g.tts) = (Some(asr.clone()), Some(vad.clone()), Some(tts.clone()));
        }
        self.start_mic();
        self.start_clock();
        self.ensure_llm();
        for w in [&tts, &asr, &vad] {
            w.wait_ready(Duration::from_secs(120))?;
        }
        if let Some(f) = self.procs.read().unwrap().face.clone() {
            if !p.face_live {
                f.wait_ready(Duration::from_secs(60))?;
            }
        }
        self.set_phase(Phase::Idle);
        Ok(())
    }

    pub fn stop(self: &Arc<Self>) {
        self.running.store(false, Ordering::SeqCst);
        self.turn.fetch_add(1, Ordering::SeqCst);
        self.speaker.stop();
        self.mic_tx.lock().unwrap().take();
        let old = std::mem::replace(&mut *self.procs.write().unwrap(), Procs { asr: None, vad: None, tts: None, face: None });
        let all: Vec<_> = [old.asr, old.vad, old.tts, old.face].into_iter().flatten().map(|w| std::thread::spawn(move || w.stop())).collect();
        self.llm.stop();
        for t in all {
            let _ = t.join();
        }
        *self.face_info.lock().unwrap() = None;
        self.set_phase(Phase::Loading);
    }

    /// Load the language model in the background if the plan has one and it is not loaded.
    pub fn ensure_llm(self: &Arc<Self>) {
        let p = self.plan();
        let Some(id) = p.llm.clone() else { return };
        if self.llm_paused.load(Ordering::SeqCst)
            || !self.catalog.installed(&id)
            || !self.catalog.installed("runtime-llm")
            || matches!(self.llm.status().state, State::Ready | State::Starting)
        {
            return;
        }
        let me = self.clone();
        std::thread::spawn(move || {
            let name = me.catalog.get(&id).map(|i| i.name.clone()).unwrap_or(id.clone());
            let r =
                me.llm.start(&me.catalog.path("runtime-llm"), &me.catalog.path(&id).join("model.gguf"), &name, &p, me.limits(), &me.dialog.system());
            if !me.is_running() {
                me.llm.stop();
            } else if r.is_err() {
                me.notice("warn", "Model językowy nie uruchomił się. Awatar odpowiada sprawdzonymi odpowiedziami z FAQ. Szczegóły są w Diagnostyce.");
            }
        });
    }

    /// Apply new settings: saves them and restarts only what they touch.
    pub fn apply(self: &Arc<Self>, s: Settings) -> Result<()> {
        s.save(&self.dirs.data)?;
        let old = std::mem::replace(&mut *self.settings.write().unwrap(), s.clone());
        let (before, now) = {
            let n = plan::make(&self.hw, &s, &self.measured.lock().unwrap());
            (std::mem::replace(&mut *self.plan.write().unwrap(), n.clone()), n)
        };
        if old.talk_mode != s.talk_mode {
            self.mic(MicMsg::Reset);
        }
        if !self.is_running() {
            return Ok(());
        }
        self.llm_paused.store(false, Ordering::SeqCst);
        let speech = old.voice != s.voice
            || before.asr_threads != now.asr_threads
            || before.asr_lean != now.asr_lean
            || old.priority != s.priority
            || before.cpu_percent != now.cpu_percent;
        let llm = before.llm != now.llm
            || before.llm_gpu != now.llm_gpu
            || before.ctx != now.ctx
            || before.llm_threads != now.llm_threads
            || before.llm_vram_mb != now.llm_vram_mb
            || old.priority != s.priority
            || before.cpu_percent != now.cpu_percent;
        let face = before.face_live != now.face_live || old.character != s.character;
        if speech {
            self.stop();
            return self.start();
        }
        if llm {
            self.llm.stop();
            self.ensure_llm();
        }
        if face {
            let w = self.procs.write().unwrap().face.take();
            if let Some(w) = w {
                w.stop();
            }
            self.start_face();
        } else if let Some(f) = &self.procs.read().unwrap().face {
            let _ = f.send(&Request::Quality { fps: now.fps, jpeg: now.jpeg, size: now.size }, &[]);
        }
        Ok(())
    }

    pub fn reload_knowledge(&self) -> Result<()> {
        let kb = Knowledge::load(&self.dirs.resources.join("knowledge"), &self.dirs.knowledge())?;
        logs::info("wiedza", format!("{} odpowiedzi FAQ, {} fragmentów, {} ms", kb.status.faq, kb.status.chunks, kb.status.built_ms));
        self.dialog.set_knowledge(Arc::new(kb));
        Ok(())
    }

    // ---------------------------------------------------------------- state

    fn set_phase(&self, p: Phase) {
        let mut g = self.phase.lock().unwrap();
        if *g == p {
            return;
        }
        *g = p;
        drop(g);
        let mood = match p {
            Phase::Hearing | Phase::Transcribing => Mood::Listen,
            Phase::Thinking => Mood::Think,
            Phase::Speaking => Mood::Talk,
            _ => Mood::Idle,
        };
        if let Some(f) = &self.procs.read().unwrap().face {
            let _ = f.send(&Request::Mood { mood }, &[]);
        }
        (self.emit)(UiEvent::Phase { phase: p });
    }

    fn talking(&self) -> bool {
        self.speaker.position().is_some() || self.voicing.load(Ordering::SeqCst) > 0
    }

    /// Every 25 ms: tell the face where the voice is, and derive the phase from what is really happening.
    fn start_clock(self: &Arc<Self>) {
        let me = self.clone();
        std::thread::Builder::new()
            .name("clock".into())
            .spawn(move || {
                let mut first_sound = 0;
                while me.is_running() {
                    std::thread::sleep(Duration::from_millis(25));
                    let pos = me.speaker.position();
                    if let Some((utt, t)) = pos {
                        if let Some(f) = &me.procs.read().unwrap().face {
                            let _ = f.send(&Request::Clock { utt, pos: t + FACE_LEAD }, &[]);
                        }
                        let mut a = me.asked_at.lock().unwrap();
                        if let Some((turn, at)) = *a {
                            if first_sound != turn && turn == me.turn.load(Ordering::SeqCst) {
                                first_sound = turn;
                                let mut l = me.latency.lock().unwrap();
                                l.total_ms = Some(at.elapsed().as_millis() as u64);
                                (me.emit)(UiEvent::Latency { latency: *l });
                            }
                            *a = None;
                        }
                    }
                    if me.phase() == Phase::Loading {
                        continue;
                    }
                    let p = if me.hearing.load(Ordering::SeqCst) {
                        Phase::Hearing
                    } else if pos.is_some() {
                        Phase::Speaking
                    } else if me.transcribing.load(Ordering::SeqCst) {
                        Phase::Transcribing
                    } else if me.thinking.load(Ordering::SeqCst) > 0 || me.voicing.load(Ordering::SeqCst) > 0 {
                        // Between two sentences the face stays in the talking state.
                        if me.phase() == Phase::Speaking {
                            Phase::Speaking
                        } else {
                            Phase::Thinking
                        }
                    } else {
                        Phase::Idle
                    };
                    if p != Phase::Idle {
                        *me.last_active.lock().unwrap() = Instant::now();
                    }
                    me.set_phase(p);
                }
            })
            .expect("thread");
    }

    // ---------------------------------------------------------------- microphone

    fn mic(&self, m: MicMsg) {
        if let Some(t) = &*self.mic_tx.lock().unwrap() {
            let _ = t.send(m);
        }
    }

    /// 16 kHz mono samples from the microphone.
    pub fn push_mic(&self, pcm: &[f32]) {
        let r = hearing::rms(pcm);
        {
            let mut l = self.level.lock().unwrap();
            *l = l.max(r) * 0.8 + r * 0.2;
        }
        self.mic(MicMsg::Pcm(pcm.to_vec()));
    }

    pub fn ptt_down(&self) {
        self.mic(MicMsg::Down)
    }
    pub fn ptt_up(&self) {
        self.mic(MicMsg::Up)
    }

    fn start_mic(self: &Arc<Self>) {
        let (tx, rx) = mpsc::channel();
        *self.mic_tx.lock().unwrap() = Some(tx);
        let me = self.clone();
        std::thread::Builder::new()
            .name("mic".into())
            .spawn(move || {
                let mut m = Mic { held: false, clip: vec![], pre: vec![], seg: Segmenter::default(), block: vec![] };
                for msg in rx {
                    match msg {
                        MicMsg::Down if me.settings.read().unwrap().talk_mode == TalkMode::Ptt && !m.held => {
                            me.interrupt();
                            me.wake();
                            m.held = true;
                            m.clip = std::mem::take(&mut m.pre);
                            me.hearing.store(true, Ordering::SeqCst);
                        }
                        MicMsg::Up if m.held => {
                            m.held = false;
                            me.hearing.store(false, Ordering::SeqCst);
                            let clip = std::mem::take(&mut m.clip);
                            me.utterance(clip, true);
                        }
                        MicMsg::Reset => {
                            m = Mic { held: false, clip: vec![], pre: vec![], seg: Segmenter::default(), block: vec![] };
                            me.hearing.store(false, Ordering::SeqCst);
                        }
                        MicMsg::Pcm(p) => me.samples(&mut m, &p),
                        _ => {}
                    }
                }
            })
            .expect("thread");
    }

    fn samples(self: &Arc<Self>, m: &mut Mic, p: &[f32]) {
        if self.settings.read().unwrap().talk_mode == TalkMode::Ptt {
            if m.held {
                if m.clip.len() < RATE * 20 {
                    m.clip.extend_from_slice(p);
                }
            } else {
                // People start speaking a moment before the button is down.
                m.pre.extend_from_slice(p);
                let extra = m.pre.len().saturating_sub(RATE / 4);
                m.pre.drain(..extra);
            }
            return;
        }
        m.block.extend_from_slice(p);
        let n = m.block.len() / BLOCK * BLOCK;
        if n == 0 {
            return;
        }
        let audio: Vec<f32> = m.block.drain(..n).collect();
        let Some(vad) = self.procs.read().unwrap().vad.clone() else { return };
        let probs = match vad.ask(|id| Request::Vad { id }, &f32_to_bytes(&audio), Duration::from_secs(2)) {
            Ok((Event::Probs { probs, .. }, _)) => probs,
            _ => return,
        };
        for (b, p) in audio.as_chunks::<BLOCK>().0.iter().zip(probs) {
            for h in m.seg.feed(b, p) {
                match h {
                    Heard::Start => {
                        self.wake();
                        // While the avatar talks this may be its own voice; decided in `Barge`.
                        if !self.talking() {
                            self.hearing.store(true, Ordering::SeqCst);
                        }
                    }
                    Heard::Barge(a) if self.talking() => {
                        let me = self.clone();
                        std::thread::spawn(move || {
                            let Ok(t) = me.recognise(&a) else { return };
                            if !t.is_empty() && me.talking() && !hearing::is_echo(&t, &me.recent.lock().unwrap().join(" ")) {
                                me.interrupt();
                            }
                        });
                    }
                    Heard::Barge(_) => {}
                    Heard::Noise => self.hearing.store(false, Ordering::SeqCst),
                    Heard::Utterance(a) => {
                        self.hearing.store(false, Ordering::SeqCst);
                        self.utterance(a, false);
                    }
                }
            }
        }
    }

    fn recognise(&self, a: &[f32]) -> Result<String> {
        if hearing::rms(a) < hearing::MIN_RMS {
            return Ok(String::new());
        }
        let w = self.procs.read().unwrap().asr.clone().context("rozpoznawanie mowy nie działa")?;
        match w.ask(|id| Request::Transcribe { id }, &f32_to_bytes(a), Duration::from_secs(30))? {
            (Event::Text { text, .. }, _) => Ok(hearing::clean(&text)),
            _ => bail!("nieoczekiwana odpowiedź"),
        }
    }

    fn utterance(self: &Arc<Self>, a: Vec<f32>, ptt: bool) {
        let me = self.clone();
        let end = Instant::now();
        std::thread::spawn(move || {
            if a.len() < RATE * 35 / 100 {
                if ptt {
                    me.not_heard();
                }
                return;
            }
            me.transcribing.store(true, Ordering::SeqCst);
            let r = me.recognise(&a);
            me.transcribing.store(false, Ordering::SeqCst);
            let ms = end.elapsed().as_millis() as u64;
            match r {
                Ok(t) if t.is_empty() => {
                    if ptt {
                        me.not_heard();
                    }
                }
                Ok(t) => {
                    logs::info("asr", format!("{:.1} s nagrania -> {ms} ms: {}", a.len() as f32 / RATE as f32, me.shown(&t)));
                    if !ptt && hearing::is_echo(&t, &me.recent.lock().unwrap().join(" ")) {
                        return;
                    }
                    me.question(&t, "voice", end, Some(ms));
                }
                Err(e) => {
                    logs::error("asr", format!("{e:#}"));
                    me.notice("error", "Nie udało się rozpoznać mowy. Spróbuj jeszcze raz.");
                }
            }
        });
    }

    fn not_heard(&self) {
        self.stats.count("not_heard");
        (self.emit)(UiEvent::NotHeard);
    }

    // ---------------------------------------------------------------- answers

    /// Somebody is here: load the language model again if it was unloaded.
    fn wake(self: &Arc<Self>) {
        *self.last_active.lock().unwrap() = Instant::now();
        self.ensure_llm();
    }

    pub fn ask_text(self: &Arc<Self>, text: &str) {
        let t = crate::text::head(text.trim(), 500).to_string();
        if !t.is_empty() {
            self.wake();
            self.question(&t, "text", Instant::now(), None);
        }
    }

    fn new_turn(&self) -> u64 {
        let t = self.turn.fetch_add(1, Ordering::SeqCst) + 1;
        self.speaker.stop();
        if let Some(f) = &self.procs.read().unwrap().face {
            let _ = f.send(&Request::Hush, &[]);
        }
        t
    }

    /// Silence at once. Nothing of the current answer will be heard any more.
    pub fn interrupt(&self) {
        let busy = self.talking() || self.thinking.load(Ordering::SeqCst) > 0;
        self.new_turn();
        if busy {
            (self.emit)(UiEvent::Interrupted);
        }
    }

    fn question(self: &Arc<Self>, text: &str, kind: &str, since: Instant, asr_ms: Option<u64>) {
        let turn = self.new_turn();
        if self.fresh.swap(false, Ordering::SeqCst) {
            self.stats.count("conversations");
        }
        self.stats.count(&format!("questions_{kind}"));
        (self.emit)(UiEvent::User { id: turn, text: text.into() });
        *self.latency.lock().unwrap() = Latency { asr_ms, ..Default::default() };
        *self.asked_at.lock().unwrap() = Some((turn, since));
        self.thinking.fetch_add(1, Ordering::SeqCst);
        let (me, text) = (self.clone(), text.to_string());
        std::thread::spawn(move || {
            let voice = me.voice(turn);
            let t = Instant::now();
            let mut first = true;
            // The model may still be loading after a pause; a visitor would rather wait a little than get no answer.
            if me.llm.status().state == State::Starting && me.dialog.knowledge().best_faq(&text).is_none_or(|m| !m.ready()) {
                while me.llm.status().state == State::Starting && t.elapsed() < Duration::from_secs(45) && me.current(turn) {
                    std::thread::sleep(Duration::from_millis(50));
                }
            }
            let llm: Option<&Llm_> = if me.llm.running() { Some(&me.llm) } else { None };
            let a = me.dialog.answer(&text, llm, &mut |s| {
                if !me.current(turn) {
                    return false;
                }
                if std::mem::take(&mut first) {
                    me.latency.lock().unwrap().answer_ms = Some(t.elapsed().as_millis() as u64);
                }
                (me.emit)(UiEvent::Say { id: turn, text: s.into() });
                me.voicing.fetch_add(1, Ordering::SeqCst);
                voice.send(s.to_string()).is_ok()
            });
            me.thinking.fetch_sub(1, Ordering::SeqCst);
            match &a.source {
                Source::Faq(k) => me.stats.count(&format!("faq:{k}")),
                Source::Model => me.stats.count("answers_llm"),
                Source::Refusal => me.stats.count("refusals"),
                Source::Blocked(k) => me.stats.count(&format!("blocked:{k}")),
                Source::Cancelled | Source::Error => {}
            }
            logs::info("dialog", format!("{:?} po {} ms: {}", a.source, t.elapsed().as_millis(), me.shown(&a.text)));
            if me.current(turn) {
                (me.emit)(UiEvent::Answer { id: turn, text: a.text, source: a.source, passages: a.passages });
            }
        });
    }

    fn current(&self, turn: u64) -> bool {
        self.turn.load(Ordering::SeqCst) == turn && self.is_running()
    }

    /// A thread that turns the sentences of one answer into sound, in order. The next sentence is made while the
    /// previous one is heard, so there are no gaps.
    fn voice(self: &Arc<Self>, turn: u64) -> mpsc::Sender<String> {
        let (tx, rx) = mpsc::channel::<String>();
        let me = self.clone();
        std::thread::spawn(move || {
            let mut first = true;
            for s in rx {
                if me.current(turn) {
                    let t = Instant::now();
                    if let Err(e) = me.speak(turn, &s) {
                        logs::error("tts", format!("{e:#}"));
                        me.notice("error", "Synteza mowy nie odpowiada. Odpowiedź widać na ekranie.");
                    }
                    if std::mem::take(&mut first) {
                        me.latency.lock().unwrap().tts_ms = Some(t.elapsed().as_millis() as u64);
                    }
                }
                me.voicing.fetch_sub(1, Ordering::SeqCst);
            }
        });
        tx
    }

    fn speak(&self, turn: u64, sentence: &str) -> Result<()> {
        let text = for_speech(sentence);
        if !text.chars().any(char::is_alphanumeric) {
            return Ok(());
        }
        let speed = self.settings.read().unwrap().speech_speed;
        let g = self.procs.read().unwrap();
        let (tts, face) = (g.tts.clone().context("synteza mowy nie działa")?, g.face.clone());
        drop(g);
        let (e, bin) = tts.ask(|id| Request::Synth { id, text, speed }, &[], Duration::from_secs(20))?;
        let Event::Audio { rate, phones, .. } = e else { bail!("nieoczekiwana odpowiedź") };
        let pcm = zse_ipc::bytes_to_f32(&bin);
        if !self.current(turn) {
            return Ok(());
        }
        let utt = self.utt.fetch_add(1, Ordering::SeqCst) + 1;
        if let Some(f) = face {
            let _ = f.send(&Request::Speech { utt, phones, seconds: pcm.len() as f32 / rate as f32 }, &[]);
        }
        {
            let mut r = self.recent.lock().unwrap();
            r.push(sentence.into());
            let extra = r.len().saturating_sub(3);
            r.drain(..extra);
        }
        self.speaker.enqueue(utt, pcm, rate);
        // The question may have changed between the check and the queue.
        if !self.current(turn) {
            self.speaker.stop();
        }
        Ok(())
    }

    /// Speech at the microphone's rate, for tests that talk to the avatar.
    #[doc(hidden)]
    pub fn synth_for_test(&self, text: &str) -> Result<Vec<f32>> {
        let tts = self.procs.read().unwrap().tts.clone().context("tts")?;
        let (Event::Audio { rate, .. }, bin) =
            tts.ask(|id| Request::Synth { id, text: for_speech(text), speed: 1.0 }, &[], Duration::from_secs(20))?
        else {
            bail!("tts")
        };
        let x = zse_ipc::bytes_to_f32(&bin);
        let n = x.len() * RATE / rate as usize;
        Ok((0..n).map(|i| x[(i * rate as usize / RATE).min(x.len() - 1)]).collect())
    }

    /// Say a prepared text.
    pub fn say(self: &Arc<Self>, text: &str) {
        let turn = self.new_turn();
        let voice = self.voice(turn);
        for s in sentences(text) {
            (self.emit)(UiEvent::Say { id: turn, text: s.clone() });
            self.voicing.fetch_add(1, Ordering::SeqCst);
            if voice.send(s).is_err() {
                self.voicing.fetch_sub(1, Ordering::SeqCst);
            }
        }
        (self.emit)(UiEvent::Answer { id: turn, text: text.into(), source: Source::Faq("powitanie".into()), passages: vec![] });
    }

    pub fn greet(self: &Arc<Self>) {
        self.wake();
        self.say(GREETING)
    }

    // ---------------------------------------------------------------- housekeeping

    pub fn statuses(&self) -> Vec<Status> {
        let g = self.procs.read().unwrap();
        let off = |n: &str| Status {
            name: n.into(),
            state: State::Stopped,
            pid: None,
            model: String::new(),
            device: String::new(),
            load_ms: None,
            restarts: 0,
            error: None,
            ram_mb: None,
        };
        let mut v: Vec<Status> = [("asr", &g.asr), ("vad", &g.vad), ("tts", &g.tts), ("face", &g.face)]
            .iter()
            .map(|(n, w)| w.as_ref().map_or_else(|| off(n), |w| w.status()))
            .collect();
        v.push(self.llm.status());
        v
    }

    /// Restart a component that gave up.
    pub fn restart(self: &Arc<Self>) -> Result<()> {
        self.stop();
        self.start()
    }

    pub fn load(&self) -> Load {
        self.last_load.lock().unwrap().clone()
    }

    /// Call about every two seconds. Watches memory, unloads what is not used, invites passers-by.
    pub fn tick(self: &Arc<Self>, mon: &mut Monitor) -> (Load, Vec<Status>) {
        let l = mon.sample(&self.dirs.models);
        let mut st = self.statuses();
        let pids: Vec<u32> = st.iter().filter_map(|s| s.pid).collect();
        let mem = mon.processes_mb(&pids);
        let mut it = mem.iter();
        for s in st.iter_mut().filter(|s| s.pid.is_some()) {
            s.ram_mb = it.next().copied().flatten();
        }
        *self.last_load.lock().unwrap() = l.clone();
        if self.is_running() {
            self.watch_memory(&l, mem.iter().flatten().sum());
            let s = self.settings();
            let quiet = self.last_active.lock().unwrap().elapsed();
            if self.phase() == Phase::Idle {
                if s.reset_after_s > 0 && quiet > Duration::from_secs(s.reset_after_s as u64) && !self.fresh.swap(true, Ordering::SeqCst) {
                    self.dialog.reset();
                    (self.emit)(UiEvent::Reset);
                }
                if s.unload_after_min > 0
                    && s.invite_every_s == 0
                    && quiet > Duration::from_secs(s.unload_after_min as u64 * 60)
                    && self.llm.running()
                {
                    logs::info("llm", "nikt nie rozmawia, zwalniam pamięć modelu językowego");
                    self.llm.stop();
                }
                if s.invite_every_s > 0 && quiet > Duration::from_secs(s.invite_every_s as u64) {
                    let n = self.turn.load(Ordering::SeqCst) as usize;
                    self.stats.count("invitations");
                    self.fresh.store(true, Ordering::SeqCst);
                    self.dialog.reset();
                    self.say(INVITATIONS[n % INVITATIONS.len()]);
                }
            }
        }
        (l, st)
    }

    fn watch_memory(self: &Arc<Self>, l: &Load, ours: u64) {
        let p = self.plan();
        let over = ours > p.ram_limit_mb + p.ram_limit_mb / 10 || l.ram_free_mb < 400;
        let mut n = self.memory_strikes.lock().unwrap();
        *n = if over { *n + 1 } else { 0 };
        if *n != 4 {
            return;
        }
        drop(n);
        let what = if l.ram_free_mb < 400 { "Komputerowi kończy się pamięć RAM." } else { "Program przekroczył ustawiony limit pamięci RAM." };
        match self.settings().low_memory {
            LowMemory::Warn => self.notice("warn", format!("{what} Zamknij inne programy albo wybierz niższy profil.")),
            _ if p.llm.is_none() => self.notice("warn", format!("{what} Zamknij inne programy.")),
            LowMemory::Downgrade if p.llm.as_deref() != Some(plan::LLM_SMALL) && self.catalog.installed(plan::LLM_SMALL) => {
                self.notice("warn", format!("{what} Przełączam na mniejszy model językowy."));
                self.llm.stop();
                self.plan.write().unwrap().llm = Some(plan::LLM_SMALL.into());
                self.ensure_llm();
            }
            _ => {
                self.notice("warn", format!("{what} Wyłączam model językowy, awatar odpowiada sprawdzonymi odpowiedziami z FAQ."));
                self.llm_paused.store(true, Ordering::SeqCst);
                self.llm.stop();
            }
        }
    }
}

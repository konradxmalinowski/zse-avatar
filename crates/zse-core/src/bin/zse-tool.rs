//! Console companion for development, tests and measurements. Not shipped with the application.
//!
//!   zse-tool hw                      what the application detects here and what it plans
//!   zse-tool list                    catalogue and what is installed
//!   zse-tool install ID...           download and install models
//!   zse-tool talk [QUESTION...]      whole conversation without a window: question -> speech -> recognition ->
//!                                    answer -> voice -> face, with timing
//!   zse-tool faq                     questions from stdin -> key of the ready answer or -
//!   zse-tool qa FILE                 questions (one per line) through FAQ and model, as a Markdown table

use anyhow::{bail, Result};
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use zse_core::{
    catalog::Catalog,
    config::{Dirs, Settings},
    engine::{Engine, Phase, Speaker, UiEvent},
    hw::{Hardware, Monitor},
    plan::{self, Measured},
};

/// Plays into nothing at the speed of a real sound card.
#[derive(Default)]
struct ClockSpeaker {
    queue: Mutex<Vec<(u64, f32)>>,
    since: Mutex<Option<Instant>>,
    heard: AtomicU64,
}

impl Speaker for ClockSpeaker {
    fn enqueue(&self, utt: u64, pcm: Vec<f32>, rate: u32) {
        let mut q = self.queue.lock().unwrap();
        if q.is_empty() {
            *self.since.lock().unwrap() = Some(Instant::now());
        }
        q.push((utt, pcm.len() as f32 / rate as f32));
        self.heard.fetch_add(1, Ordering::SeqCst);
    }
    fn stop(&self) {
        self.queue.lock().unwrap().clear();
    }
    fn position(&self) -> Option<(u64, f32)> {
        let mut q = self.queue.lock().unwrap();
        let mut s = self.since.lock().unwrap();
        loop {
            let (utt, len) = *q.first()?;
            let t = (*s)?.elapsed().as_secs_f32();
            if t < len {
                return Some((utt, t));
            }
            q.remove(0);
            *s = s.map(|x| x + Duration::from_secs_f32(len));
        }
    }
}

fn dirs() -> Dirs {
    let r = std::env::var_os("ZSE_RESOURCES").map(PathBuf::from).unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"));
    Dirs::new(r)
}

fn wait(e: &Engine, p: Phase, s: u64) -> Result<()> {
    let t = Instant::now();
    while e.phase() != p {
        if t.elapsed().as_secs() > s {
            bail!("phase {:?} instead of {p:?}", e.phase());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    Ok(())
}

fn main() -> Result<()> {
    let mut a = std::env::args().skip(1);
    let cmd = a.next().unwrap_or_default();
    let rest: Vec<String> = a.collect();
    let d = dirs();
    d.create()?;
    match cmd.as_str() {
        "hw" => {
            let h = Hardware::detect();
            println!("{}", serde_json::to_string_pretty(&h)?);
            println!("{}", serde_json::to_string_pretty(&plan::make(&h, &Settings::load(&d.data).0, &Measured::default()))?);
        }
        "list" => {
            for s in Catalog::load(&d.resources.join("catalog.json"), &d.models)?.status() {
                println!(
                    "{:<18} {:<24} {:>6} MB  {}",
                    s.item.id,
                    s.item.name,
                    s.download_bytes >> 20,
                    if s.installed { "zainstalowany" } else { "-" }
                );
            }
        }
        "install" => {
            let c = Catalog::load(&d.resources.join("catalog.json"), &d.models)?;
            for id in rest {
                let t = Instant::now();
                let mut shown = 0;
                c.install(&id, &AtomicBool::new(false), &mut |p| {
                    let pc = p.done * 100 / p.total.max(1);
                    if pc >= shown + 20 {
                        shown = pc;
                        eprintln!("{id}: {pc}% {}", p.phase);
                    }
                })?;
                println!("{id}: zainstalowany w {:.0} s", t.elapsed().as_secs_f32());
            }
        }
        "talk" => talk(d, rest)?,
        "faq" => {
            let k = zse_core::kb::Knowledge::load(&d.resources.join("knowledge"), &d.knowledge())?;
            for l in std::io::stdin().lines() {
                println!("{}", k.best_faq(&zse_core::hearing::clean(&l?)).filter(|m| m.ready()).map_or("-", |m| &m.entry.key));
            }
        }
        "qa" => {
            let q: Vec<String> = std::fs::read_to_string(&rest[0])?.lines().filter(|l| !l.trim().is_empty()).map(String::from).collect();
            let (e, _sp, answers, _) = engine(d)?;
            e.start()?;
            let t = Instant::now();
            while e.plan().llm.is_some() && !e.llm.running() && t.elapsed().as_secs() < 240 {
                std::thread::sleep(Duration::from_millis(100));
            }
            println!("| Pytanie | Źródło | do 1. zdania | Odpowiedź |\n|---|---|---|---|");
            for x in q {
                answers.lock().unwrap().clear();
                e.ask_text(&x);
                let t = Instant::now();
                while answers.lock().unwrap().is_empty() && t.elapsed().as_secs() < 90 {
                    std::thread::sleep(Duration::from_millis(5));
                }
                let (src, text) = answers.lock().unwrap().first().cloned().unwrap_or(("brak".into(), String::new()));
                println!("| {x} | {src} | {} ms | {} |", e.latency().answer_ms.unwrap_or(0), text.replace('|', "/"));
                e.interrupt();
            }
            e.stop();
        }
        _ => bail!("commands: hw, list, install ID..., talk [QUESTION...], qa FILE"),
    }
    Ok(())
}

type Answers = Arc<Mutex<Vec<(String, String)>>>;

#[allow(clippy::type_complexity)]
fn engine(d: Dirs) -> Result<(Arc<Engine>, Arc<ClockSpeaker>, Answers, Arc<AtomicU64>)> {
    let sp = Arc::new(ClockSpeaker::default());
    let answers: Answers = Arc::default();
    let frames = Arc::new(AtomicU64::new(0));
    let (an, fr) = (answers.clone(), frames.clone());
    let s = Settings::load(&d.data).0;
    let e = Engine::new(
        d,
        s,
        sp.clone(),
        Arc::new(move |ev| match ev {
            UiEvent::Answer { text, source, .. } => an.lock().unwrap().push((format!("{source:?}"), text)),
            UiEvent::User { text, .. } => eprintln!("  > {text}"),
            UiEvent::Notice { text, .. } => eprintln!("  ! {text}"),
            _ => {}
        }),
        Arc::new(move |_| {
            fr.fetch_add(1, Ordering::SeqCst);
        }),
    )?;
    Ok((e, sp, answers, frames))
}

/// Speaks the questions with the avatar's own voice into the microphone input.
fn talk(d: Dirs, mut qs: Vec<String>) -> Result<()> {
    if qs.is_empty() {
        qs = ["Jakie kierunki mogę wybrać?", "Kim był Stanisław Staszic?", "Czy w szkole jest internat?"].map(String::from).to_vec();
    }
    let t = Instant::now();
    let (e, sp, answers, frames) = engine(d)?;
    for n in &e.plan().notes {
        println!("- {n}");
    }
    e.start()?;
    println!("gotowy po {:.1} s", t.elapsed().as_secs_f32());
    let mut mon = Monitor::default();
    e.tick(&mut mon);
    for q in &qs {
        let pcm = e.synth_for_test(q)?;
        answers.lock().unwrap().clear();
        let said = sp.heard.load(Ordering::SeqCst);
        e.ptt_down();
        wait(&e, Phase::Hearing, 2)?;
        for c in pcm.chunks(480) {
            e.push_mic(c);
        }
        e.ptt_up();
        wait(&e, Phase::Speaking, 60)?;
        let l = e.latency();
        println!(
            "{q}\n   rozpoznanie {:?} ms, odpowiedź {:?} ms, głos {:?} ms, razem do dźwięku {:?} ms",
            l.asr_ms.unwrap_or(0),
            l.answer_ms.unwrap_or(0),
            l.tts_ms.unwrap_or(0),
            l.total_ms.unwrap_or(0)
        );
        std::thread::sleep(Duration::from_millis(1500));
        let f = frames.load(Ordering::SeqCst);
        std::thread::sleep(Duration::from_secs(2));
        println!("   twarz {:.1} kl./s", (frames.load(Ordering::SeqCst) - f) as f32 / 2.0);
        // Interrupt in the middle of the answer.
        let i = Instant::now();
        e.interrupt();
        if sp.position().is_some() {
            bail!("still audible after interruption");
        }
        println!("   przerwanie {:.1} ms; {:?}", i.elapsed().as_secs_f32() * 1000.0, answers.lock().unwrap().first());
        wait(&e, Phase::Idle, 3)?;
        if sp.heard.load(Ordering::SeqCst) == said {
            bail!("nothing was spoken");
        }
    }
    let (l, st) = e.tick(&mut mon);
    for s in &st {
        println!("{:<5} {:?} {} {} {:?} MB", s.name, s.state, s.model, s.device, s.ram_mb);
    }
    println!("RAM procesów {} MB, CPU {:?}", st.iter().filter_map(|s| s.ram_mb).sum::<u64>(), l.cpu_percent);
    let pids: Vec<u32> = st.iter().filter_map(|s| s.pid).collect();
    e.stop();
    std::thread::sleep(Duration::from_millis(100));
    if mon.processes_mb(&pids).iter().any(|p| p.is_some()) {
        bail!("processes left behind");
    }
    println!("zamknięte bez pozostałości");
    Ok(())
}

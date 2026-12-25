//! The supervisor against the real worker program: crash, restart, giving up, and no orphans.
//! Needs `ZSE_WORKER`, `ZSE_ORT_LIB` and `ZSE_MODELS` (folder with `voice-mc-speech`); skipped without them.

use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
use zse_core::proc::{Limits, Spec, State, Worker};
use zse_ipc::{Event, Request};

fn spec(model: &str) -> Option<Spec> {
    let (w, m) = (std::env::var_os("ZSE_WORKER")?, PathBuf::from(std::env::var_os("ZSE_MODELS")?));
    Some(Spec {
        name: "tts".into(),
        program: w.into(),
        args: vec!["tts".into(), "--model".into(), m.join(model).to_string_lossy().into()],
        envs: vec![],
        limits: Limits { cpu_percent: 100, ..Default::default() },
    })
}

fn until(what: &str, s: u64, f: impl Fn() -> bool) {
    let t = Instant::now();
    while !f() {
        assert!(t.elapsed().as_secs() < s, "{what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn alive(pid: u32) -> bool {
    zse_core::hw::Monitor::default().processes_mb(&[pid])[0].is_some()
}

#[test]
fn killed_worker_comes_back_and_a_hopeless_one_is_given_up() {
    let Some(s) = spec("voice-mc-speech") else { return eprintln!("skipped") };
    let w = Worker::start(s, |_, _| {});
    w.wait_ready(Duration::from_secs(30)).unwrap();
    let say = |t: &str| w.ask(|id| Request::Synth { id, text: t.into(), speed: 1.0 }, &[], Duration::from_secs(20));
    let (Event::Audio { rate, phones, .. }, pcm) = say("Dzień dobry.").unwrap() else { panic!() };
    let seconds = pcm.len() as f32 / 4.0 / rate as f32;
    assert!(seconds > 0.4 && phones.last().unwrap().t1 <= seconds + 0.02, "phonemes end with the sound");
    assert!(say("...").is_err(), "nothing to say is an error of the request, not of the worker");
    say("Nadal działa.").unwrap();

    let first = w.status().pid.unwrap();
    w.kill();
    until("restart", 20, || w.ready() && w.status().pid != Some(first));
    say("Wróciłem.").unwrap();
    assert_eq!(w.status().restarts, 1);
    let pid = w.status().pid.unwrap();
    w.stop();
    assert_eq!(w.status().state, State::Stopped);
    until("orphan", 3, || !alive(pid));

    // A model that is not there: a few attempts, then a clear end with a reason.
    let w = Worker::start(spec("nie-ma").unwrap(), |_, _| {});
    until("giving up", 40, || w.status().state == State::Failed);
    assert!(w.status().error.unwrap().contains("nie-ma"));
}

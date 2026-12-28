//! Life cycle of the real llama.cpp server. Needs `ZSE_LLAMA_DIR` (runtime) and `ZSE_TINY_GGUF` (any model, a random
//! tiny one is enough); skipped without them.

use std::{path::PathBuf, time::Instant};
use zse_core::{
    config::Settings,
    hw::Hardware,
    llm::{Finish, LlamaServer, Llm, LlmError},
    plan::{self, Measured},
    proc::State,
};

#[test]
fn real_server_starts_streams_stops_and_leaves_nothing() {
    let (Some(rt), Some(m)) = (std::env::var_os("ZSE_LLAMA_DIR").map(PathBuf::from), std::env::var_os("ZSE_TINY_GGUF").map(PathBuf::from)) else {
        eprintln!("skipped: ZSE_LLAMA_DIR and ZSE_TINY_GGUF are not set");
        return;
    };
    let mut p = plan::make(&Hardware::detect(), &Settings::default(), &Measured::default());
    p.ctx = 2048;
    let s = LlamaServer::default();
    assert!(matches!(s.chat("a", "b", 5, &mut |_| true), Err(LlmError::Other(_))), "not running yet");
    let t = Instant::now();
    s.start(&rt, &m, "tiny", &p, Default::default(), "Jesteś pomocny.").unwrap();
    println!("start {} ms", t.elapsed().as_millis());
    assert_eq!(s.status().state, State::Ready);
    let pid = s.status().pid.unwrap();

    let mut n = 0;
    let f = s
        .chat("Jesteś pomocny.", "Cześć", 24, &mut |_| {
            n += 1;
            true
        })
        .unwrap();
    assert!(n > 0 && matches!(f, Finish::Length | Finish::Stop), "{n} {f:?}");
    let mut n = 0;
    assert_eq!(
        s.chat("a", "b", 200, &mut |_| {
            n += 1;
            n < 3
        })
        .unwrap(),
        Finish::Cancelled
    );
    assert!(matches!(s.chat("a", &"bardzo długi tekst ".repeat(3000), 5, &mut |_| true), Err(LlmError::TooLong)));

    s.stop();
    #[cfg(target_os = "linux")]
    assert!(!std::path::Path::new(&format!("/proc/{pid}")).exists());
    let _ = pid;

    // A damaged file ends in an error with a reason, not in waiting.
    let bad = std::env::temp_dir().join("zse-bad.gguf");
    std::fs::write(&bad, b"GGUF nonsense").unwrap();
    let e = s.start(&rt, &bad, "bad", &p, Default::default(), "").unwrap_err().to_string();
    assert!(e.contains("nie uruchomił się"), "{e}");
    assert_eq!(s.status().state, State::Failed);
}

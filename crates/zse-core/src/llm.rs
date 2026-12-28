//! The language model: a private llama.cpp server on this computer.
//!
//! It listens on 127.0.0.1 on a random port and answers only requests that carry a key made up for this run, so other
//! programs and other users of the network cannot use it.

use crate::{
    download::agent,
    logs,
    plan::Plan,
    proc::{Daemon, Limits, Spec, State, Status},
};
use anyhow::{bail, Context, Result};
use serde_json::json;
use std::{
    io::{BufRead, BufReader},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq)]
pub enum Finish {
    Stop,
    /// Out of tokens: the last sentence is cut.
    Length,
    Cancelled,
}

#[derive(Debug)]
pub enum LlmError {
    /// The prompt does not fit; try again with less text.
    TooLong,
    Other(anyhow::Error),
}

pub trait Llm: Send + Sync {
    /// Stream the answer. `on_text` returns false to stop.
    fn chat(&self, system: &str, user: &str, max_tokens: u32, on_text: &mut dyn FnMut(&str) -> bool) -> Result<Finish, LlmError>;
}

struct Running {
    daemon: Daemon,
    url: String,
    key: String,
}

pub struct LlamaServer {
    run: Mutex<Option<Running>>,
    status: Mutex<Status>,
    starting: Mutex<()>,
}

fn secret() -> String {
    let mut b = [0u8; 24];
    getrandom::getrandom(&mut b).expect("system random numbers");
    b.iter().map(|x| format!("{x:02x}")).collect()
}

/// Graphics devices that llama.cpp itself can use, by asking it.
pub fn devices(runtime: &Path) -> Vec<String> {
    let mut c = std::process::Command::new(server_exe(runtime));
    c.arg("--list-devices").current_dir(runtime).stdin(std::process::Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        c.creation_flags(0x0800_0000);
    }
    let Ok(o) = c.output() else { return vec![] };
    let text = format!("{}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr));
    text.lines().skip_while(|l| !l.starts_with("Available devices")).skip(1).map(|l| l.trim().to_string()).filter(|l| l.contains(':')).collect()
}

fn server_exe(runtime: &Path) -> PathBuf {
    runtime.join(if cfg!(windows) { "llama-server.exe" } else { "llama-server" })
}

impl Default for LlamaServer {
    fn default() -> Self {
        Self {
            run: Mutex::new(None),
            starting: Mutex::new(()),
            status: Mutex::new(Status {
                name: "llm".into(),
                state: State::Stopped,
                pid: None,
                model: String::new(),
                device: String::new(),
                load_ms: None,
                restarts: 0,
                error: None,
                ram_mb: None,
            }),
        }
    }
}

impl LlamaServer {
    pub fn status(&self) -> Status {
        let mut s = self.status.lock().unwrap();
        let died = self.run.lock().unwrap().as_ref().and_then(|r| r.daemon.exited().map(|c| (c, last_lines(&r.daemon))));
        if let Some((code, tail)) = died {
            self.run.lock().unwrap().take();
            (s.state, s.pid, s.error) = (State::Failed, None, Some(format!("proces zakończył się ({code}) {tail}")));
            logs::error("llm", s.error.clone().unwrap());
        }
        s.clone()
    }

    pub fn running(&self) -> bool {
        self.status().state == State::Ready
    }

    /// Load `model` and let it read `system`, the beginning of every prompt. Blocks until it can answer. A second caller
    /// waits for the first.
    pub fn start(&self, runtime: &Path, model: &Path, name: &str, p: &Plan, limits: Limits, system: &str) -> Result<()> {
        let _one = self.starting.lock().unwrap();
        if self.running() {
            return Ok(());
        }
        let t = Instant::now();
        // The previous attempt may have failed because graphics memory ran out: then use the processor.
        let mut result = self.launch(runtime, model, name, p, limits, p.llm_gpu, t, system);
        if p.llm_gpu {
            if let Err(e) = &result {
                logs::warn("llm", format!("karta graficzna: {e:#}; próbuję na procesorze"));
                self.stop();
                result = self.launch(runtime, model, name, p, limits, false, t, system);
            }
        }
        if let Err(e) = &result {
            self.stop();
            let mut s = self.status.lock().unwrap();
            (s.state, s.error) = (State::Failed, Some(format!("{e:#}")));
            logs::error("llm", format!("{e:#}"));
        }
        result
    }

    #[allow(clippy::too_many_arguments)]
    fn launch(&self, runtime: &Path, model: &Path, name: &str, p: &Plan, limits: Limits, gpu: bool, t: Instant, system: &str) -> Result<()> {
        let key = secret();
        let port = std::net::TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
        let a = |s: &str| s.to_string();
        let mut args = vec![
            a("--model"),
            model.to_string_lossy().into(),
            a("--host"),
            a("127.0.0.1"),
            a("--port"),
            port.to_string(),
            a("--ctx-size"),
            p.ctx.to_string(),
            a("--parallel"),
            a("1"),
            a("--threads"),
            p.llm_threads.to_string(),
            a("--cache-ram"),
            a("0"),
            a("--no-ui"),
            a("--offline"),
            a("--jinja"),
            a("--reasoning-budget"),
            a("0"),
        ];
        if gpu {
            // Leave free whatever the plan did not give to the language model.
            let spare = crate::hw::Hardware::detect().best_gpu().and_then(|g| g.vram_mb).unwrap_or(0).saturating_sub(p.llm_vram_mb).max(300);
            args.extend([a("--fit"), a("on"), a("--fit-target"), spare.to_string()]);
        } else {
            args.extend([a("--device"), a("none"), a("--gpu-layers"), a("0")]);
        }
        {
            let mut s = self.status.lock().unwrap();
            (s.state, s.model, s.error) = (State::Starting, name.into(), None);
            s.device = if gpu { "vulkan" } else { "cpu" }.into();
        }
        let daemon =
            Daemon::start(Spec { name: "llm".into(), program: server_exe(runtime), args, limits, envs: vec![(a("LLAMA_API_KEY"), key.clone())] })?;
        let url = format!("http://127.0.0.1:{port}");
        self.status.lock().unwrap().pid = Some(daemon.pid);
        loop {
            if let Some(code) = daemon.exited() {
                std::thread::sleep(Duration::from_millis(50));
                bail!("model językowy nie uruchomił się ({code}) {}", last_lines(&daemon));
            }
            let h = format!("{url}/health");
            if agent(&h).get(&h).timeout(Duration::from_secs(2)).call().is_ok() {
                break;
            }
            if t.elapsed() > Duration::from_secs(240) {
                bail!("ładowanie modelu językowego trwa zbyt długo");
            }
            std::thread::sleep(Duration::from_millis(80));
        }
        *self.run.lock().unwrap() = Some(Running { daemon, url: url.clone(), key: key.clone() });
        // The first request ever compiles shaders, which took 21 s on an RTX 5060. Better now than after a question.
        let warm = Instant::now();
        let first = stream_chat(&url, &key, system, "Cześć", 2, &mut |_| true);
        let now = self.status(); // notices a process that died
        match now.state {
            State::Starting => {}
            State::Failed => bail!("{}", now.error.unwrap_or_default()),
            _ => {
                // Stopped by somebody else in the meantime, perhaps before there was a process to stop.
                self.run.lock().unwrap().take();
                return Ok(());
            }
        }
        // `stop` takes the process first and changes the state after it has ended.
        if self.run.lock().unwrap().is_none() {
            return Ok(());
        }
        if let Err(e) = first {
            // A quick error on the card means it cannot compute: use the processor. A slow answer is still an answer.
            if gpu && warm.elapsed() < Duration::from_secs(40) {
                bail!("rozgrzewka: {e:?}");
            }
            logs::warn("llm", format!("rozgrzewka: {e:?}"));
        }
        let ms = t.elapsed().as_millis() as u64;
        let mut s = self.status.lock().unwrap();
        if s.state != State::Starting || self.run.lock().unwrap().is_none() {
            return Ok(());
        }
        (s.state, s.load_ms) = (State::Ready, Some(ms));
        logs::info("llm", format!("rozgrzewka {} ms", warm.elapsed().as_millis()));
        logs::info("llm", format!("gotowy: {name} ({}), ładowanie {ms} ms", s.device));
        Ok(())
    }

    pub fn stop(&self) {
        self.run.lock().unwrap().take();
        let mut s = self.status.lock().unwrap();
        (s.state, s.pid) = (State::Stopped, None);
    }
}

fn last_lines(d: &Daemon) -> String {
    d.tail.lock().unwrap().iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" | ")
}

impl Llm for LlamaServer {
    fn chat(&self, system: &str, user: &str, max_tokens: u32, on_text: &mut dyn FnMut(&str) -> bool) -> Result<Finish, LlmError> {
        let (url, key) = match &*self.run.lock().unwrap() {
            Some(r) => (r.url.clone(), r.key.clone()),
            None => return Err(LlmError::Other(anyhow::anyhow!("model językowy nie działa"))),
        };
        stream_chat(&url, &key, system, user, max_tokens, on_text)
    }
}

/// One streamed request to an OpenAI-compatible server.
pub fn stream_chat(
    url: &str,
    key: &str,
    system: &str,
    user: &str,
    max_tokens: u32,
    on_text: &mut dyn FnMut(&str) -> bool,
) -> Result<Finish, LlmError> {
    let other = |e: anyhow::Error| LlmError::Other(e);
    let body = json!({
        "messages": [{"role": "system", "content": system}, {"role": "user", "content": user}],
        "stream": true, "temperature": 0.1, "max_tokens": max_tokens,
        "chat_template_kwargs": {"enable_thinking": false}
    });
    let u = format!("{url}/v1/chat/completions");
    let r = match agent(&u)
        .post(&u)
        .set("Authorization", &format!("Bearer {key}"))
        .set("Content-Type", "application/json")
        .send_string(&body.to_string())
    {
        Ok(r) => r,
        Err(ureq::Error::Status(c, r)) => {
            let t = r.into_string().unwrap_or_default();
            if c == 400 && (t.contains("exceed") || t.contains("context")) {
                return Err(LlmError::TooLong);
            }
            return Err(other(anyhow::anyhow!("model językowy: kod {c}: {}", crate::text::head(&t, 300))));
        }
        Err(e) => return Err(other(anyhow::anyhow!("model językowy nie odpowiada: {e}"))),
    };
    let mut finish = Finish::Stop;
    for l in BufReader::new(r.into_reader()).lines() {
        let l = l.context("model językowy przerwał odpowiedź").map_err(other)?;
        let Some(d) = l.strip_prefix("data: ") else { continue };
        if d.trim() == "[DONE]" {
            break;
        }
        let v: serde_json::Value = serde_json::from_str(d).context("odpowiedź modelu").map_err(other)?;
        if let Some(e) = v.get("error") {
            return Err(other(anyhow::anyhow!("model językowy: {e}")));
        }
        let c = &v["choices"][0];
        if let Some(t) = c["delta"]["content"].as_str().filter(|t| !t.is_empty()) {
            if !on_text(t) {
                return Ok(Finish::Cancelled); // closing the connection stops the generation
            }
        }
        if c["finish_reason"].as_str() == Some("length") {
            finish = Finish::Length;
        }
    }
    Ok(finish)
}

pub type SharedLlm = Arc<LlamaServer>;

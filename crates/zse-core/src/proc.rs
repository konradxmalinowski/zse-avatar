//! Child processes: started without a console window, restarted after a crash, limited in processor use, and never
//! left behind.
//!
//! Three independent nets catch orphans. Workers leave when their stdin closes. On Windows every child belongs to a
//! job object that the system kills together with the application. On Linux the kernel sends SIGKILL to children when
//! the thread that started them ends (`PR_SET_PDEATHSIG`); that thread lives exactly as long as the child.

use crate::{config::Priority, logs};
use anyhow::{anyhow, bail, Context, Result};
use serde::Serialize;
use std::{
    collections::{HashMap, VecDeque},
    io::{BufRead, BufReader},
    path::PathBuf,
    process::{Child, ChildStdin, Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        mpsc, Arc, Mutex,
    },
    time::{Duration, Instant},
};
use zse_ipc::{read_msg, write_msg, Event, Request, PROTOCOL};

#[derive(Clone, Copy, Debug, Default)]
pub struct Limits {
    pub priority: Priority,
    /// Share of the processor for all children together.
    pub cpu_percent: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Starting,
    Ready,
    Stopped,
    /// Crashed too often; needs the user.
    Failed,
}

#[derive(Clone, Debug, Serialize)]
pub struct Status {
    pub name: String,
    pub state: State,
    pub pid: Option<u32>,
    pub model: String,
    pub device: String,
    pub load_ms: Option<u64>,
    pub restarts: u32,
    pub error: Option<String>,
    pub ram_mb: Option<u64>,
}

#[derive(Clone, Debug)]
pub struct Spec {
    pub name: String,
    pub program: PathBuf,
    pub args: Vec<String>,
    pub envs: Vec<(String, String)>,
    pub limits: Limits,
}

#[cfg(windows)]
mod job {
    use std::{os::windows::io::AsRawHandle, process::Child, sync::OnceLock};
    use windows_sys::Win32::{Foundation::HANDLE, System::JobObjects::*};

    struct Job(HANDLE);
    // SAFETY: a job handle may be used from any thread.
    unsafe impl Send for Job {}
    unsafe impl Sync for Job {}
    static JOB: OnceLock<Job> = OnceLock::new();

    fn job() -> HANDLE {
        // SAFETY: documented calls with correctly sized structures; the handle lives as long as the process, which is
        // what makes the system end the children with it.
        JOB.get_or_init(|| unsafe {
            let h = CreateJobObjectW(std::ptr::null(), std::ptr::null());
            let mut i: JOBOBJECT_EXTENDED_LIMIT_INFORMATION = std::mem::zeroed();
            i.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
            SetInformationJobObject(h, JobObjectExtendedLimitInformation, &i as *const _ as _, std::mem::size_of_val(&i) as u32);
            Job(h)
        })
        .0
    }

    pub fn adopt(c: &Child) {
        // SAFETY: both handles are valid here.
        unsafe { AssignProcessToJobObject(job(), c.as_raw_handle() as HANDLE) };
    }

    pub fn cap_cpu(percent: u8) {
        // SAFETY: see `job`.
        unsafe {
            let mut i: JOBOBJECT_CPU_RATE_CONTROL_INFORMATION = std::mem::zeroed();
            if percent < 100 {
                i.ControlFlags = JOB_OBJECT_CPU_RATE_CONTROL_ENABLE | JOB_OBJECT_CPU_RATE_CONTROL_HARD_CAP;
                i.Anonymous.CpuRate = percent.max(5) as u32 * 100;
            }
            SetInformationJobObject(job(), JobObjectCpuRateControlInformation, &i as *const _ as _, std::mem::size_of_val(&i) as u32);
        }
    }
}

/// Apply a changed processor limit. On Linux it counts for processes started afterwards.
pub fn set_cpu_limit(_percent: u8) {
    #[cfg(windows)]
    job::cap_cpu(_percent);
}

fn spawn(s: &Spec, piped_in: bool) -> Result<Child> {
    let mut c = Command::new(&s.program);
    c.args(&s.args)
        .envs(s.envs.iter().cloned())
        .stdin(if piped_in { Stdio::piped() } else { Stdio::null() })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(d) = s.program.parent() {
        c.current_dir(d);
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let class = match s.limits.priority {
            Priority::Low => 0x4000,
            Priority::Normal => 0x20,
            Priority::High => 0x8000,
        };
        c.creation_flags(0x0800_0000 | class); // CREATE_NO_WINDOW
        job::cap_cpu(s.limits.cpu_percent);
    }
    #[cfg(target_os = "linux")]
    {
        use std::os::unix::process::CommandExt;
        let cores = std::thread::available_parallelism().map_or(1, |n| n.get());
        let use_cores = (cores * s.limits.cpu_percent.clamp(1, 100) as usize).div_ceil(100).max(1);
        let nice = match s.limits.priority {
            Priority::Low => 10,
            Priority::Normal => 0,
            Priority::High => -5,
        };
        // SAFETY: only async-signal-safe system calls between fork and exec.
        unsafe {
            c.pre_exec(move || {
                libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
                if use_cores < cores {
                    let mut set: libc::cpu_set_t = std::mem::zeroed();
                    (0..use_cores).for_each(|i| libc::CPU_SET(i, &mut set));
                    libc::sched_setaffinity(0, std::mem::size_of_val(&set), &set);
                }
                // Raising the priority needs rights an ordinary user does not have; then it stays normal.
                libc::setpriority(libc::PRIO_PROCESS, 0, nice);
                Ok(())
            });
        }
    }
    let child = c.spawn().with_context(|| format!("nie można uruchomić {}", s.program.display()))?;
    #[cfg(windows)]
    job::adopt(&child);
    Ok(child)
}

fn drain(name: String, out: impl std::io::Read + Send + 'static, keep: Arc<Mutex<VecDeque<String>>>) {
    std::thread::spawn(move || {
        for l in BufReader::new(out).split(b'\n').map_while(Result::ok) {
            let l = String::from_utf8_lossy(&l).trim_end().to_string();
            if l.is_empty() {
                continue;
            }
            let low = l.to_lowercase();
            if low.contains("error") || low.contains("failed") {
                logs::warn(&name, &l);
            }
            let mut k = keep.lock().unwrap();
            if k.len() >= 30 {
                k.pop_front();
            }
            k.push_back(l);
        }
    });
}

type Reply = Result<(Event, Vec<u8>), String>;
type Sink = Box<dyn Fn(Event, Vec<u8>) + Send + Sync>;

struct Inner {
    spec: Spec,
    status: Mutex<Status>,
    stdin: Mutex<Option<ChildStdin>>,
    child: Mutex<Option<Child>>,
    pending: Mutex<HashMap<u64, mpsc::Sender<Reply>>>,
    next: AtomicU64,
    stopping: AtomicBool,
    sink: Sink,
}

/// A worker process that speaks `zse-ipc`.
#[derive(Clone)]
pub struct Worker(Arc<Inner>);

fn event_id(e: &Event) -> Option<u64> {
    match e {
        Event::Pong { id } | Event::Text { id, .. } | Event::Probs { id, .. } | Event::Audio { id, .. } => Some(*id),
        Event::Error { id, .. } => *id,
        _ => None,
    }
}

impl Worker {
    /// Start and keep running. `sink` gets every message that is not an answer to a request.
    pub fn start(spec: Spec, sink: impl Fn(Event, Vec<u8>) + Send + Sync + 'static) -> Self {
        let status = Status {
            name: spec.name.clone(),
            state: State::Starting,
            pid: None,
            model: String::new(),
            device: String::new(),
            load_ms: None,
            restarts: 0,
            error: None,
            ram_mb: None,
        };
        let w = Self(Arc::new(Inner {
            spec,
            status: Mutex::new(status),
            stdin: Mutex::new(None),
            child: Mutex::new(None),
            pending: Mutex::default(),
            next: AtomicU64::new(1),
            stopping: AtomicBool::new(false),
            sink: Box::new(sink),
        }));
        let i = w.0.clone();
        std::thread::Builder::new().name(format!("proc-{}", i.spec.name)).spawn(move || supervise(&i)).expect("thread");
        w
    }

    pub fn status(&self) -> Status {
        self.0.status.lock().unwrap().clone()
    }

    pub fn ready(&self) -> bool {
        self.0.status.lock().unwrap().state == State::Ready
    }

    /// Wait until the models are loaded.
    pub fn wait_ready(&self, limit: Duration) -> Result<()> {
        let t = Instant::now();
        loop {
            let s = self.status();
            match s.state {
                State::Ready => return Ok(()),
                State::Failed | State::Stopped => bail!("{}: {}", s.name, s.error.unwrap_or_else(|| "zatrzymany".into())),
                State::Starting if t.elapsed() > limit => bail!("{}: ładowanie trwa zbyt długo", s.name),
                State::Starting => std::thread::sleep(Duration::from_millis(15)),
            }
        }
    }

    pub fn send(&self, r: &Request, bin: &[u8]) -> Result<()> {
        let mut g = self.0.stdin.lock().unwrap();
        let w = g.as_mut().ok_or_else(|| anyhow!("{} nie działa", self.0.spec.name))?;
        write_msg(w, r, bin)
    }

    /// Send a request built with a fresh id and wait for its answer.
    pub fn ask(&self, make: impl FnOnce(u64) -> Request, bin: &[u8], limit: Duration) -> Result<(Event, Vec<u8>)> {
        let id = self.0.next.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = mpsc::channel();
        self.0.pending.lock().unwrap().insert(id, tx);
        let r = self.send(&make(id), bin).and_then(|_| match rx.recv_timeout(limit) {
            Ok(Ok(m)) => Ok(m),
            Ok(Err(e)) => Err(anyhow!("{}: {e}", self.0.spec.name)),
            Err(_) => Err(anyhow!("{} nie odpowiedział na czas", self.0.spec.name)),
        });
        self.0.pending.lock().unwrap().remove(&id);
        r
    }

    /// Kill a process that hangs. The supervisor starts it again.
    pub fn kill(&self) {
        if let Some(c) = self.0.child.lock().unwrap().as_mut() {
            let _ = c.kill();
        }
    }

    pub fn stop(&self) {
        self.0.stopping.store(true, Ordering::SeqCst);
        self.0.stdin.lock().unwrap().take(); // the worker leaves on its own when its stdin closes
        let t = Instant::now();
        while t.elapsed() < Duration::from_millis(1200) {
            if self.0.child.lock().unwrap().is_none() {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        self.kill();
        self.0.status.lock().unwrap().state = State::Stopped;
    }
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
        }
    }
}

/// Pause before restart number `n`, or `None` to give up: five crashes within two minutes are not bad luck.
fn backoff(crashes: &mut VecDeque<Instant>) -> Option<Duration> {
    let now = Instant::now();
    crashes.push_back(now);
    while crashes.front().is_some_and(|t| now - *t > Duration::from_secs(120)) {
        crashes.pop_front();
    }
    (crashes.len() < 5).then(|| Duration::from_millis(200 * (1 << crashes.len()) as u64))
}

fn supervise(i: &Arc<Inner>) {
    let mut crashes = VecDeque::new();
    loop {
        let tail = Arc::new(Mutex::new(VecDeque::new()));
        let mut fatal: Option<String> = None;
        match spawn(&i.spec, true) {
            Ok(mut c) => {
                let out = c.stdout.take().unwrap();
                drain(i.spec.name.clone(), c.stderr.take().unwrap(), tail.clone());
                *i.stdin.lock().unwrap() = c.stdin.take();
                {
                    let mut s = i.status.lock().unwrap();
                    s.pid = Some(c.id());
                    s.state = State::Starting;
                }
                *i.child.lock().unwrap() = Some(c);
                let mut r = BufReader::with_capacity(1 << 16, out);
                loop {
                    match read_msg::<_, Event>(&mut r) {
                        Ok(Some((e, bin))) => match e {
                            Event::Ready { protocol, device, model, load_ms } => {
                                if protocol != PROTOCOL {
                                    fatal = Some("wersja procesu nie pasuje do programu, zainstaluj program ponownie".into());
                                    break;
                                }
                                logs::info(&i.spec.name, format!("gotowy: {model} ({device}), ładowanie {load_ms} ms"));
                                let mut s = i.status.lock().unwrap();
                                (s.state, s.model, s.device, s.load_ms, s.error) = (State::Ready, model, device, Some(load_ms), None);
                            }
                            Event::Log { level, msg } => logs::write(if level == "error" { "error" } else { "warn" }, &i.spec.name, msg),
                            Event::Error { id, msg, fatal: f } => {
                                if f {
                                    fatal = Some(msg);
                                } else if let Some(tx) = id.and_then(|id| i.pending.lock().unwrap().remove(&id)) {
                                    let _ = tx.send(Err(msg));
                                } else {
                                    logs::error(&i.spec.name, msg);
                                }
                            }
                            e => match event_id(&e).and_then(|id| i.pending.lock().unwrap().remove(&id)) {
                                Some(tx) => {
                                    let _ = tx.send(Ok((e, bin)));
                                }
                                None if event_id(&e).is_none() => (i.sink)(e, bin),
                                None => {} // answer to a request that timed out
                            },
                        },
                        Ok(None) => break,
                        Err(e) => {
                            logs::error(&i.spec.name, format!("błąd komunikacji: {e:#}"));
                            break;
                        }
                    }
                }
                i.stdin.lock().unwrap().take();
                let c = i.child.lock().unwrap().take();
                if let Some(mut c) = c {
                    let t = Instant::now();
                    let code = loop {
                        match c.try_wait() {
                            Ok(Some(s)) => break s.to_string(),
                            _ if t.elapsed() > Duration::from_millis(800) => {
                                let _ = c.kill();
                                break c.wait().map(|s| s.to_string()).unwrap_or_default();
                            }
                            _ => std::thread::sleep(Duration::from_millis(10)),
                        }
                    };
                    if fatal.is_none() && !i.stopping.load(Ordering::SeqCst) {
                        std::thread::sleep(Duration::from_millis(30)); // let the last lines of stderr arrive
                        let t = tail.lock().unwrap().iter().rev().take(3).rev().cloned().collect::<Vec<_>>().join(" | ");
                        fatal = Some(format!("proces zakończył się ({code}) {t}"));
                    }
                }
            }
            Err(e) => fatal = Some(format!("{e:#}")),
        }
        for (_, tx) in i.pending.lock().unwrap().drain() {
            let _ = tx.send(Err("proces zakończył się w trakcie pracy".into()));
        }
        let mut s = i.status.lock().unwrap();
        s.pid = None;
        if i.stopping.load(Ordering::SeqCst) {
            s.state = State::Stopped;
            return;
        }
        let msg = fatal.unwrap_or_default();
        logs::error(&i.spec.name, &msg);
        s.error = Some(msg);
        s.restarts += 1;
        s.state = State::Starting;
        match backoff(&mut crashes) {
            Some(d) => {
                drop(s);
                std::thread::sleep(d);
                if i.stopping.load(Ordering::SeqCst) {
                    i.status.lock().unwrap().state = State::Stopped;
                    return;
                }
            }
            None => {
                s.state = State::Failed;
                return;
            }
        }
    }
}

/// A foreign server process (llama.cpp) watched through its own interface instead of pipes.
pub struct Daemon {
    child: Arc<Mutex<Option<Child>>>,
    pub tail: Arc<Mutex<VecDeque<String>>>,
    pub pid: u32,
    quit: mpsc::Sender<()>,
}

impl Daemon {
    pub fn start(spec: Spec) -> Result<Self> {
        let (tx, rx) = mpsc::channel();
        let (quit, stay) = mpsc::channel::<()>();
        std::thread::Builder::new().name(format!("proc-{}", spec.name)).spawn(move || {
            let r = spawn(&spec, false);
            let started = r.is_ok();
            let _ = tx.send(r);
            if started {
                let _ = stay.recv(); // keep the parent thread alive for PR_SET_PDEATHSIG
            }
        })?;
        let mut c = rx.recv()??;
        let tail = Arc::new(Mutex::new(VecDeque::new()));
        drain("llama".into(), c.stdout.take().unwrap(), tail.clone());
        drain("llama".into(), c.stderr.take().unwrap(), tail.clone());
        Ok(Self { pid: c.id(), child: Arc::new(Mutex::new(Some(c))), tail, quit })
    }
    pub fn exited(&self) -> Option<String> {
        let mut g = self.child.lock().unwrap();
        match g.as_mut()?.try_wait() {
            Ok(Some(s)) => Some(s.to_string()),
            _ => None,
        }
    }
    pub fn stop(&self) {
        if let Some(mut c) = self.child.lock().unwrap().take() {
            let _ = c.kill();
            let _ = c.wait();
        }
        let _ = self.quit.send(());
    }
}

impl Drop for Daemon {
    fn drop(&mut self) {
        self.stop();
    }
}

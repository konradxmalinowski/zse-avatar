//! The window: connects the interface with the engine in `zse-core`.

use anyhow::Context;
use serde::Serialize;
use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc, Mutex,
    },
    time::Duration,
};
use tauri::{ipc::Response, AppHandle, Emitter, Manager, RunEvent, State, WindowEvent};
use zse_audio::{Devices, Input, Output};
use zse_core::{
    catalog::ItemStatus,
    config::{Dirs, Settings},
    engine::{Engine, FaceInfo, Latency, Phase},
    hw::{Hardware, Load, Monitor},
    kb::{self, FaqEntry, KbStatus},
    logs,
    plan::Plan,
    proc::Status,
    stats::Summary,
    update::{Outcome, Package, Release, Updater},
};

type Reply<T> = Result<T, String>;

fn say<T>(r: anyhow::Result<T>) -> Reply<T> {
    r.map_err(|e| {
        logs::warn("okno", format!("{e:#}"));
        format!("{e:#}")
    })
}

struct App {
    engine: Arc<Engine>,
    out: Arc<Output>,
    mic: Input,
    updater: Updater,
    frames: tokio::sync::Mutex<tokio::sync::watch::Receiver<Vec<u8>>>,
    cancel: Arc<AtomicBool>,
    installing: Arc<Mutex<()>>,
    /// Said once, after the window is ready.
    greetings: Mutex<Vec<String>>,
    outcome: Option<Outcome>,
}

#[derive(Serialize)]
struct Snapshot {
    version: String,
    package: Package,
    hw: Hardware,
    plan: Plan,
    settings: Settings,
    missing: Vec<String>,
    running: bool,
    phase: Phase,
    catalog: Vec<ItemStatus>,
    kb: KbStatus,
    kiosk: bool,
    folders: Vec<(String, String)>,
}

#[derive(Clone, Serialize)]
struct Tick {
    load: Load,
    parts: Vec<Status>,
    face: Option<FaceInfo>,
    latency: Latency,
    mic_error: Option<String>,
    speaker_error: Option<String>,
}

fn kiosk(app: &AppHandle) -> bool {
    app.get_webview_window("main").and_then(|w| w.is_fullscreen().ok()).unwrap_or(false)
}

#[tauri::command(async)]
fn snapshot(app: AppHandle, s: State<App>) -> Snapshot {
    let e = &s.engine;
    let p = |x: &std::path::Path| x.display().to_string();
    Snapshot {
        version: env!("CARGO_PKG_VERSION").into(),
        package: s.updater.package,
        hw: e.hw.clone(),
        plan: e.plan(),
        settings: e.settings(),
        missing: e.missing(),
        running: e.is_running(),
        phase: e.phase(),
        catalog: e.catalog.status(),
        kb: e.knowledge().status.clone(),
        kiosk: kiosk(&app),
        folders: vec![("Modele".into(), p(&e.dirs.models)), ("Ustawienia i wiedza".into(), p(&e.dirs.data)), ("Logi".into(), p(&e.dirs.logs))],
    }
}

#[tauri::command(async)]
fn start_engine(s: State<App>) -> Reply<()> {
    say(s.engine.start())
}

#[tauri::command(async)]
fn restart_engine(s: State<App>) -> Reply<()> {
    say(s.engine.restart())
}

#[tauri::command(async)]
fn save_settings(s: State<App>, settings: Settings) -> Reply<()> {
    let old = s.engine.settings();
    s.out.set_volume(settings.volume);
    if old.speaker != settings.speaker {
        s.out.set_device(settings.speaker.clone());
    }
    if old.microphone != settings.microphone {
        s.mic.set_device(settings.microphone.clone());
    }
    say(s.engine.apply(settings))
}

/// The next picture of the face. The window asks for each one, so a slow window skips pictures instead of falling
/// behind, and nothing piles up in a program that runs all day.
#[tauri::command]
async fn frame(s: State<'_, App>) -> Result<Response, String> {
    let mut f = s.frames.lock().await;
    f.changed().await.map_err(|e| e.to_string())?;
    let jpeg = f.borrow_and_update().clone();
    Ok(Response::new(jpeg))
}

#[tauri::command]
fn ptt(s: State<App>, down: bool) {
    if down {
        s.engine.ptt_down()
    } else {
        s.engine.ptt_up()
    }
}

#[tauri::command(async)]
fn ask(s: State<App>, text: String) {
    s.engine.ask_text(&text)
}

#[tauri::command(async)]
fn interrupt(s: State<App>) {
    s.engine.interrupt()
}

#[tauri::command(async)]
fn greet(s: State<App>) {
    s.engine.greet()
}

#[tauri::command(async)]
fn devices() -> Devices {
    zse_audio::devices()
}

#[derive(Clone, Serialize)]
struct Install<'a> {
    id: &'a str,
    done: u64,
    total: u64,
    speed: u64,
    phase: &'a str,
}

#[tauri::command(async)]
fn install(app: AppHandle, s: State<App>, ids: Vec<String>) -> Reply<()> {
    let _one = s.installing.try_lock().map_err(|_| "Inne pobieranie już trwa.".to_string())?;
    s.cancel.store(false, Ordering::SeqCst);
    for id in &ids {
        say(s.engine.catalog.install(id, &s.cancel, &mut |p| {
            let _ = app.emit("install", Install { id, done: p.done, total: p.total, speed: p.speed, phase: p.phase });
        }))?;
        logs::info("modele", format!("zainstalowano {id}"));
    }
    s.engine.ensure_llm();
    Ok(())
}

#[tauri::command]
fn cancel_install(s: State<App>) {
    s.cancel.store(true, Ordering::SeqCst)
}

#[tauri::command(async)]
fn remove_model(s: State<App>, id: String) -> Reply<()> {
    let e = &s.engine;
    let kind = say(e.catalog.get(&id))?.kind;
    use zse_core::catalog::Kind;
    let set = e.settings();
    let in_use = e.is_running()
        && match kind {
            Kind::Asr | Kind::Vad => true,
            Kind::Voice => set.voice == id,
            Kind::Face => e.plan().face_live,
            Kind::Llm | Kind::Runtime => {
                e.llm.stop();
                false
            }
        };
    if in_use {
        return Err("Ten element jest teraz używany. Wybierz inny w ustawieniach, a potem go usuń.".into());
    }
    say(e.catalog.remove(&id))
}

#[tauri::command(async)]
fn faq(s: State<App>) -> Vec<FaqEntry> {
    s.engine.knowledge().faq.clone()
}

#[tauri::command(async)]
fn faq_save(s: State<App>, entry: FaqEntry) -> Reply<()> {
    say(kb::save_faq(&s.engine.dirs.knowledge(), entry).and_then(|_| s.engine.reload_knowledge()))
}

#[tauri::command(async)]
fn faq_delete(s: State<App>, key: String) -> Reply<()> {
    say(kb::delete_faq(&s.engine.dirs.knowledge(), &key).and_then(|_| s.engine.reload_knowledge()))
}

#[tauri::command(async)]
fn kb_add(s: State<App>, paths: Vec<PathBuf>) -> Reply<Vec<String>> {
    let own = s.engine.dirs.knowledge();
    let bad = paths
        .iter()
        .filter_map(|p| kb::add_document(&own, p).err().map(|e| format!("{}: {e:#}", p.file_name().unwrap_or_default().to_string_lossy())))
        .collect();
    say(s.engine.reload_knowledge())?;
    Ok(bad)
}

#[tauri::command(async)]
fn kb_remove(s: State<App>, name: String) -> Reply<()> {
    say(kb::remove_document(&s.engine.dirs.knowledge(), &name).and_then(|_| s.engine.reload_knowledge()))
}

#[tauri::command(async)]
fn kb_reload(s: State<App>) -> Reply<()> {
    say(s.engine.reload_knowledge())
}

#[derive(Serialize)]
struct Probe {
    blocked: Option<String>,
    ready: bool,
    score: f32,
    entry: Option<FaqEntry>,
    passages: Vec<String>,
}

/// Where an answer to this question would come from.
#[tauri::command(async)]
fn kb_test(s: State<App>, question: String) -> Probe {
    let k = s.engine.knowledge();
    let m = k.best_faq(&question);
    Probe {
        blocked: zse_core::safety::check_question(&question).map(|x| x.0.to_string()),
        ready: m.as_ref().is_some_and(|m| m.ready()),
        score: m.as_ref().map_or(0.0, |m| m.score),
        entry: m.map(|m| m.entry.clone()),
        passages: k.context(&question, None, 3600).sources,
    }
}

#[tauri::command(async)]
fn log_lines(count: usize) -> Vec<logs::Line> {
    logs::recent(count.min(2000))
}

fn report_text(s: &App) -> String {
    let e = &s.engine;
    let mut st = Monitor::default();
    let (load, parts) = e.tick(&mut st);
    let json = |v: serde_json::Value| serde_json::to_string_pretty(&v).unwrap_or_default();
    let mut set = serde_json::to_value(e.settings()).unwrap_or_default();
    set["log_text"] = e.settings().log_text.into();
    let rt = e.catalog.path("runtime-llm");
    let gpu = if e.catalog.installed("runtime-llm") { zse_core::llm::devices(&rt) } else { vec![] };
    let home = std::env::var(if cfg!(windows) { "USERPROFILE" } else { "HOME" }).unwrap_or_default();
    let mut t = format!("ZSE Avatar {} ({:?})\n\nSPRZĘT\n{}\n\nURZĄDZENIA VULKAN\n{}\n\nPLAN\n{}\n\nUSTAWIENIA\n{}\n\nOBCIĄŻENIE\n{}\n\nPROCESY\n{}\n\nMODELE\n{}\n\nDŹWIĘK\n{}\n\nOSTATNIE WPISY LOGU\n",
        env!("CARGO_PKG_VERSION"), s.updater.package, json(serde_json::json!(e.hw)), if gpu.is_empty() { "brak".into() } else { gpu.join("\n") },
        json(serde_json::json!(e.plan())), json(set), json(serde_json::json!(load)), json(serde_json::json!(parts)),
        e.catalog.status().iter().map(|i| format!("{} {} {}", i.item.id, i.item.version, if i.installed { "zainstalowany" } else { "-" })).collect::<Vec<_>>().join("\n"),
        json(serde_json::json!(zse_audio::devices())));
    for l in logs::recent(400) {
        t += &format!("{} {:<5} {}: {}\n", l.time, l.level, l.part, l.text);
    }
    // The user name is part of most paths and is nobody's business.
    if home.len() > 3 {
        t.replace(&home, "~").replace(&home.replace('\\', "\\\\"), "~")
    } else {
        t
    }
}

#[tauri::command(async)]
fn report(s: State<App>) -> String {
    report_text(&s)
}

#[tauri::command(async)]
fn save_report(s: State<App>, path: PathBuf) -> Reply<()> {
    say(std::fs::write(&path, report_text(&s)).with_context(|| format!("nie można zapisać {}", path.display())))
}

#[derive(Serialize)]
struct Updates {
    current: String,
    package: Package,
    releases: Vec<Release>,
    stored: Vec<String>,
    outcome: Option<Outcome>,
    error: Option<String>,
}

#[tauri::command(async)]
fn updates(s: State<App>, online: bool) -> Updates {
    let (releases, error) = match online.then(|| s.updater.releases()) {
        Some(Ok(r)) => (r, None),
        Some(Err(e)) => (vec![], Some(format!("{e:#}"))),
        None => (vec![], None),
    };
    Updates {
        current: s.updater.current.to_string(),
        package: s.updater.package,
        releases,
        stored: s.updater.local_versions(),
        outcome: s.outcome.clone(),
        error,
    }
}

#[tauri::command(async)]
fn update_download(app: AppHandle, s: State<App>, version: String) -> Reply<()> {
    let _one = s.installing.try_lock().map_err(|_| "Inne pobieranie już trwa.".to_string())?;
    s.cancel.store(false, Ordering::SeqCst);
    say(s.updater.prepare(&version, &s.cancel, &mut |p| {
        let _ = app.emit("install", Install { id: "update", done: p.done, total: p.total, speed: p.speed, phase: p.phase });
    }))
}

#[tauri::command(async)]
fn update_apply(app: AppHandle, s: State<App>, version: String) -> Reply<()> {
    s.engine.stop();
    match s.updater.apply(&version) {
        Ok(true) => {
            app.exit(0);
            Ok(())
        }
        r => {
            let _ = s.engine.start(); // the running version carries on
            say(r.map(|_| ()))
        }
    }
}

#[tauri::command(async)]
fn stats(s: State<App>) -> Summary {
    s.engine.stats.summary()
}

#[tauri::command(async)]
fn stats_clear(s: State<App>) {
    s.engine.stats.clear()
}

#[tauri::command(async)]
fn retry_live_face(s: State<App>) -> Reply<()> {
    say(s.engine.retry_live_face())
}

#[tauri::command]
fn set_kiosk(app: AppHandle, on: bool) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.set_fullscreen(on);
        let _ = w.set_always_on_top(on);
    }
}

#[tauri::command(async)]
fn open_folder(s: State<App>, index: usize) -> Reply<()> {
    let d = &s.engine.dirs;
    let p = [&d.models, &d.data, &d.logs].get(index).copied().ok_or("nieznany folder")?;
    let exe = if cfg!(windows) { "explorer" } else { "xdg-open" };
    say(std::process::Command::new(exe).arg(p).spawn().map(|_| ()).context("nie można otworzyć folderu"))
}

#[tauri::command]
fn messages(s: State<App>) -> Vec<String> {
    std::mem::take(&mut *s.greetings.lock().unwrap())
}

fn setup(app: &mut tauri::App) -> anyhow::Result<()> {
    let res = match std::env::var_os("ZSE_RESOURCES") {
        Some(r) => PathBuf::from(r),
        None if cfg!(debug_assertions) => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../assets"),
        None => app.path().resource_dir()?,
    };
    let dirs = Dirs::new(res);
    dirs.create()?;
    logs::init(&dirs.logs);
    logs::info("app", format!("ZSE Avatar {}", env!("CARGO_PKG_VERSION")));
    let (settings, note) = Settings::load(&dirs.data);
    let updater = Updater::new(&dirs.updates);
    let outcome = updater.outcome();
    let h = app.handle().clone();
    let (send_frame, frames) = tokio::sync::watch::channel(vec![]);
    let out = Arc::new(Output::new(settings.speaker.clone(), settings.volume));
    let h2 = h.clone();
    let engine = Engine::new(
        dirs,
        settings.clone(),
        out.clone(),
        Arc::new(move |e| {
            let _ = h2.emit("engine", e);
        }),
        Arc::new(move |jpg| {
            let _ = send_frame.send(jpg);
        }),
    )?;
    let e2 = engine.clone();
    let mic = Input::new(settings.microphone.clone(), move |pcm| e2.push_mic(pcm));
    app.manage(App {
        engine: engine.clone(),
        out,
        mic,
        updater,
        frames: tokio::sync::Mutex::new(frames),
        cancel: Arc::default(),
        installing: Arc::default(),
        greetings: Mutex::new(note.into_iter().collect()),
        outcome,
    });

    if std::env::args().any(|a| a == "--kiosk") {
        set_kiosk(h.clone(), true);
    }
    // Load and process list every two seconds, microphone level ten times a second.
    let (h1, e1) = (h.clone(), engine.clone());
    std::thread::Builder::new().name("monitor".into()).spawn(move || {
        let mut m = Monitor::default();
        loop {
            let (load, parts) = e1.tick(&mut m);
            let s = h1.state::<App>();
            let _ = h1.emit(
                "tick",
                Tick {
                    load,
                    parts,
                    face: e1.face_info(),
                    latency: e1.latency(),
                    mic_error: s.mic.error.lock().unwrap().clone(),
                    speaker_error: s.out.error.lock().unwrap().clone(),
                },
            );
            for _ in 0..20 {
                std::thread::sleep(Duration::from_millis(100));
                let _ = h1.emit("level", *e1.level.lock().unwrap());
            }
        }
    })?;
    Ok(())
}

pub fn run() {
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.unminimize();
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            setup(app).map_err(|e| {
                eprintln!("{e:#}");
                e.into()
            })
        })
        .invoke_handler(tauri::generate_handler![
            snapshot,
            start_engine,
            restart_engine,
            save_settings,
            frame,
            ptt,
            ask,
            interrupt,
            greet,
            devices,
            install,
            cancel_install,
            remove_model,
            faq,
            faq_save,
            faq_delete,
            kb_add,
            kb_remove,
            kb_reload,
            kb_test,
            log_lines,
            report,
            save_report,
            updates,
            update_download,
            update_apply,
            stats,
            stats_clear,
            retry_live_face,
            set_kiosk,
            open_folder,
            messages
        ])
        .build(tauri::generate_context!())
        .expect("okno programu");
    app.run(|h, e| {
        let stop = || {
            if let Some(s) = h.try_state::<App>() {
                s.cancel.store(true, Ordering::SeqCst);
                s.engine.stop();
            }
        };
        match e {
            RunEvent::WindowEvent { event: WindowEvent::Destroyed, .. } | RunEvent::Exit => stop(),
            _ => {}
        }
    });
}

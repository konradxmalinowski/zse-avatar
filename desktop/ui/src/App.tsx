import { useCallback, useEffect, useRef, useState } from "react";
import { call, on, type EngineEvent, type Install, type Latency, type Phase, type Settings, type Snapshot, type Tick, type Updates } from "./api";
import { Knowledge, Models } from "./Library";
import logo from "./logo.png";
import { Preferences, Resources } from "./Options";
import { Diagnostics, UpdatesView } from "./Service";
import { Setup } from "./Setup";
import { Talk, type Turn } from "./Talk";

const VIEWS = ["Rozmowa", "Baza wiedzy", "Ustawienia", "Modele", "Zasoby", "Diagnostyka", "Aktualizacje"] as const;
type View = (typeof VIEWS)[number];

/** Conversation on the screen, built from the engine's messages. */
export function advance(turns: Turn[], e: EngineEvent): Turn[] {
  const change = (id: number, f: (t: Turn) => Turn) =>
    (turns.some((t) => t.id === id) ? turns : [...turns, { id, said: [] }]).map((t) => (t.id === id ? f(t) : t));
  switch (e.type) {
    case "user": return change(e.id, (t) => ({ ...t, question: e.text })).slice(-30);
    case "say": return change(e.id, (t) => ({ ...t, said: [...t.said, e.text] }));
    case "answer": return change(e.id, (t) => ({ ...t, source: e.source, passages: e.passages, said: t.said.length ? t.said : [e.text] }));
    case "interrupted": return turns.map((t, i) => (i === turns.length - 1 && !t.source ? { ...t, interrupted: true } : t));
    case "reset": return [];
    default: return turns;
  }
}

export function App() {
  const [snap, setSnap] = useState<Snapshot | null>(null);
  const [view, setView] = useState<View>("Rozmowa");
  const [phase, setPhase] = useState<Phase>("loading");
  const [turns, setTurns] = useState<Turn[]>([]);
  const [tick, setTick] = useState<Tick | null>(null);
  const [level, setLevel] = useState(0);
  const [latency, setLatency] = useState<Latency | null>(null);
  const [install, setInstall] = useState<Install | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [update, setUpdate] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const timer = useRef<number>(undefined);

  const tell = useCallback((t: string) => {
    setNote(t);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setNote(null), 9000);
  }, []);
  const refresh = useCallback(async () => {
    const s = await call<Snapshot>("snapshot");
    setSnap(s);
    setPhase(s.phase);
  }, []);
  const start = useCallback(async () => {
    setFailed(null);
    try { await call("start_engine"); } catch (e) { setFailed(String(e)); }
    await refresh();
  }, [refresh]);

  useEffect(() => {
    const off = [
      on<EngineEvent>("engine", (e) => {
        if (e.type === "phase") setPhase(e.phase);
        else if (e.type === "latency") setLatency(e.latency);
        else if (e.type === "not_heard") tell("Nic nie usłyszałem. Przytrzymaj przycisk przez całe pytanie.");
        else if (e.type === "notice") { tell(e.text); void refresh(); }
        setTurns((t) => advance(t, e));
      }),
      on<Tick>("tick", setTick), on<number>("level", setLevel), on<Install>("install", setInstall),
    ];
    void (async () => {
      const s = await call<Snapshot>("snapshot");
      setSnap(s);
      for (const m of await call<string[]>("messages")) tell(m);
      if (s.settings.setup_done) void start();
      if (s.settings.check_updates) {
        const u = await call<Updates>("updates", { online: true });
        if (u.outcome?.result === "failed") tell(`Aktualizacja do ${u.outcome.to} nie powiodła się. Działa nadal wersja ${u.outcome.from}.`);
        setUpdate(u.releases.find((r) => r.newer)?.version ?? null);
      }
    })();
    return () => off.forEach((f) => f());
  }, [refresh, start, tell]);

  const kiosk = useCallback(async () => {
    await call("set_kiosk", { on: !snap?.kiosk });
    setView("Rozmowa");
    await refresh();
  }, [snap?.kiosk, refresh]);
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === "F11") { e.preventDefault(); void kiosk(); } };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [kiosk]);

  // Sliders change quickly; the engine gets the last value.
  const pending = useRef<number>(undefined);
  const save = useCallback((settings: Settings) => {
    setSnap((s) => s && { ...s, settings });
    window.clearTimeout(pending.current);
    pending.current = window.setTimeout(() => {
      call("save_settings", { settings }).catch((e) => tell(String(e))).finally(() => void refresh());
    }, 350);
  }, [refresh, tell]);

  if (!snap) return null;
  if (!snap.settings.setup_done) return <Setup snap={snap} install={install} refresh={refresh} onDone={start} />;
  const page = { snap, refresh, tell };
  return (
    <div className={snap.kiosk ? "app kiosk" : "app"}>
      {!snap.kiosk && (
        <nav>
          <img src={logo} alt="Zespół Szkół Elektronicznych w Zduńskiej Woli" />
          {VIEWS.map((v) => (
            <button key={v} aria-current={v === view ? "page" : undefined} onClick={() => setView(v)}>
              {v}{v === "Aktualizacje" && update && <i title={`Dostępna wersja ${update}`}>{update}</i>}
              {v === "Diagnostyka" && tick?.parts.some((p) => p.state === "failed") && <i>błąd</i>}
            </button>
          ))}
        </nav>
      )}
      {/* The conversation stays mounted, so the face keeps its picture while another page is open. */}
      <div hidden={view !== "Rozmowa"} className="view">
        <Talk snap={snap} phase={phase} turns={turns} level={level} latency={latency} note={failed ?? note} micError={tick?.mic_error ?? null}
          onClear={() => setTurns([])} onKiosk={() => void kiosk()} />
      </div>
      {view === "Baza wiedzy" && <Knowledge {...page} />}
      {view === "Ustawienia" && <Preferences snap={snap} save={save} />}
      {view === "Modele" && <Models {...page} install={install} />}
      {view === "Zasoby" && <Resources snap={snap} tick={tick} save={save} />}
      {view === "Diagnostyka" && <Diagnostics {...page} tick={tick} />}
      {view === "Aktualizacje" && <UpdatesView install={install} tell={tell} />}
      {view !== "Rozmowa" && note && <p className="toast" role="alert">{note}</p>}
    </div>
  );
}

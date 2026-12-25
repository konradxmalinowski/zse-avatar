import { useCallback, useEffect, useRef, useState } from "react";
import { call, on, type EngineEvent, type Install, type Phase, type Settings, type Snapshot, type Tick, type Updates } from "./api";
import { useLook } from "./look";
import type { Reading } from "./Performance";
import { Settings as SettingsView, type PageName } from "./Settings";
import { Setup } from "./Setup";
import { Talk, type Turn } from "./Talk";

const NOTE_MS = 9000;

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
  /** Open settings page; null: the conversation. */
  const [page, setPage] = useState<PageName | null>(null);
  const [look, setLook] = useLook();
  const [phase, setPhase] = useState<Phase>("loading");
  const [turns, setTurns] = useState<Turn[]>([]);
  const [tick, setTick] = useState<Tick | null>(null);
  const [past, setPast] = useState<Reading[]>([]);
  const [install, setInstall] = useState<Install | null>(null);
  const [note, setNote] = useState<string | null>(null);
  const [update, setUpdate] = useState<string | null>(null);
  const [failed, setFailed] = useState<string | null>(null);
  const timer = useRef<number>(undefined);

  const tell = useCallback((t: string) => {
    setNote(t);
    window.clearTimeout(timer.current);
    timer.current = window.setTimeout(() => setNote(null), NOTE_MS);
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
        else if (e.type === "not_heard") tell("Nic nie usłyszałem. Przytrzymaj przycisk przez całe pytanie.");
        else if (e.type === "notice") { tell(e.text); void refresh(); }
        setTurns((t) => advance(t, e));
      }),
      on<Tick>("tick", (t) => { setTick(t); setPast((p) => [...p.slice(-59), t.load]); }), on<Install>("install", setInstall),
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
    setPage(null);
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

  const back = useCallback(() => setPage(null), []);

  if (!snap) return null;
  if (!snap.settings.setup_done) return <Setup snap={snap} tick={tick} install={install} refresh={refresh} onDone={start} />;
  const problem = failed
    ? snap.missing.some((m) => !m.startsWith("llm-") && m !== "runtime-llm" && m !== "face-live")
      ? { text: "Brakuje plików potrzebnych do rozmowy.", action: "Pobierz modele", run: () => setPage("Modele AI") }
      : { text: failed, action: "Spróbuj ponownie", run: () => void start() }
    : tick?.mic_error ? { text: tick.mic_error, action: "Wybierz mikrofon", run: () => setPage("Głos") } : null;
  return (
    <div className={snap.kiosk ? "app kiosk" : "app"}>
      {/* The conversation stays mounted, so the face keeps its picture while settings are open. */}
      <div hidden={page !== null} className="view">
        <Talk shown={page === null} snap={snap} phase={phase} turns={turns} note={note} problem={problem} look={look} setLook={setLook}
          onClear={() => setTurns([])} onKiosk={() => void kiosk()} onSettings={() => setPage("Ogólne")} />
      </div>
      {page && <SettingsView page={page} go={setPage} back={back} snap={snap} tick={tick} past={past} install={install} update={update} look={look} setLook={setLook}
        save={save} refresh={refresh} tell={tell} kiosk={() => void kiosk()} />}
      {page && note && <p className="toast" role="alert">{note}</p>}
    </div>
  );
}

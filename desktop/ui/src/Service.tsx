import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { bytes, call, mb, ms, type Install, type LogLine, type Snapshot, type Tick, type Updates } from "./api";
import type { Edit } from "./Options";
import { Group, Page, Progress, Row, Switch } from "./ui";

export const PART: Record<string, string> = { asr: "Rozpoznawanie mowy", vad: "Wykrywanie głosu", tts: "Głos", face: "Twarz", llm: "Model językowy" };
const STATE = { starting: "uruchamia się", ready: "działa", stopped: "zatrzymany", failed: "błąd" };

export function Diagnostics({ snap, tick, refresh, tell }: { snap: Snapshot; tick: Tick | null; refresh: () => Promise<void>; tell: (t: string) => void }) {
  const [log, setLog] = useState<LogLine[]>([]);
  const [only, setOnly] = useState(false);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const get = () => { void call<LogLine[]>("log_lines", { count: 400 }).then(setLog); };
    get();
    const t = setInterval(get, 2000);
    return () => clearInterval(t);
  }, []);
  const store = async () => {
    const p = await save({ defaultPath: "zse-avatar-raport.txt", filters: [{ name: "Tekst", extensions: ["txt"] }] });
    if (p) await call("save_report", { path: p }).then(() => tell("Raport zapisany."), (e) => tell(String(e)));
  };
  const rows = only ? log.filter((l) => l.level !== "info") : log;
  return (
    <Page title="Diagnostyka">
      <Group title="Składniki">
        {!tick && <p className="hint">Czekam na pierwszy odczyt.</p>}
        {tick?.parts.map((p) => (
          <div className="part" key={p.name} data-state={p.state}>
            <b>{PART[p.name] ?? p.name}</b>
            <span className="state">{p.name === "llm" && p.state === "stopped" ? (!snap.plan.llm ? "wyłączony" : snap.catalog.find((c) => c.id === snap.plan.llm)?.installed ? "poza pamięcią" : "niepobrany") : STATE[p.state]}</span>
            <span className="more">{p.error ?? [p.model, p.device, p.pid ? mb(p.ram_mb) : "", p.load_ms != null ? `start ${ms(p.load_ms)}` : ""].filter(Boolean).join(", ")}{p.restarts > 0 && ` Ponowne uruchomienia: ${p.restarts}.`}</span>
          </div>
        ))}
        {tick?.speaker_error && <p className="warn">{tick.speaker_error}</p>}
        {tick?.mic_error && <p className="warn">{tick.mic_error}</p>}
        <p className="do">
          <button disabled={busy} onClick={() => { setBusy(true); void call("restart_engine").catch((e) => tell(String(e))).finally(() => { setBusy(false); void refresh(); }); }}>
            {busy ? "Uruchamiam ponownie" : "Uruchom ponownie"}
          </button>
          <button onClick={() => void store()}>Zapisz raport</button>
        </p>
      </Group>
      <Group title="Komputer">
        <dl className="facts">
          <div><dt>System</dt><dd>{snap.hw.os}</dd></div>
          <div><dt>Procesor</dt><dd>{snap.hw.cpu}, {snap.hw.cores} rdzeni, {snap.hw.threads} wątków</dd></div>
          <div><dt>RAM</dt><dd>{mb(snap.hw.ram_mb)}</dd></div>
          {snap.hw.gpus.map((g) => <div key={g.name}><dt>{g.integrated ? "Grafika zintegrowana" : "Karta graficzna"}</dt><dd>{g.name}{g.vram_mb ? `, ${mb(g.vram_mb)}` : ""}{g.driver ? `, sterownik ${g.driver}` : ""}</dd></div>)}
          <div><dt>Vulkan</dt><dd>{snap.hw.vulkan ? "dostępny" : "brak"}</dd></div>
          <div><dt>DirectX 12</dt><dd>{snap.hw.directx12 ? "dostępny" : "brak"}</dd></div>
          <div><dt>AVX2</dt><dd>{snap.hw.avx2 ? "tak" : "nie"}</dd></div>
        </dl>
      </Group>
      <Group title="Dziennik">
        <Row label="Tylko ostrzeżenia i błędy">{(id) => <Switch id={id} on={only} onChange={setOnly} />}</Row>
        <pre className="lines" tabIndex={0}>{rows.length ? rows.slice(-300).map((l, i) => <span key={i} data-level={l.level}>{`${l.time.slice(11, 19)}  ${l.part}: ${l.text}\n`}</span>) : "Brak wpisów."}</pre>
      </Group>
    </Page>
  );
}

export function About({ snap, set, install, tell }: Edit & { install: Install | null; tell: (t: string) => void }) {
  const [u, setU] = useState<Updates | null>(null);
  const [busy, setBusy] = useState<string | null>("check");
  const check = async (online: boolean) => { setBusy("check"); setU(await call<Updates>("updates", { online })); setBusy(null); };
  useEffect(() => void check(true), []);
  const run = async (v: string, f: () => Promise<void>) => { setBusy(v); try { await f(); } catch (e) { tell(String(e)); } await check(true); };
  const next = u?.releases.find((r) => r.newer);
  const dev = u?.package === "none";
  return (
    <Page title="O programie" lead={<>ZSE Avatar {u?.current ?? snap.version}. {busy === "check" ? "Sprawdzam, czy jest nowsza wersja." : u?.error ?? (next ? `Dostępna jest wersja ${next.version} z ${next.date}.` : u?.releases.length ? "To najnowsza wersja." : "Nie ma jeszcze żadnego wydania.")}</>}>
      {u?.outcome?.result === "updated" && <p>Aktualizacja z {u.outcome.from} do {u.outcome.to} powiodła się.</p>}
      {u?.outcome?.result === "failed" && <p className="warn">Aktualizacja do {u.outcome.to} nie powiodła się. Działa nadal wersja {u.outcome.from}.</p>}
      {dev && <p>Program uruchomiono z folderu projektu, dlatego nie zaktualizuje się sam.</p>}
      {next && (
        <Group title={`Wersja ${next.version}`}>
          <pre className="text">{next.notes || "Bez opisu zmian."}</pre>
          {busy === next.version && install?.id === "update" && <Progress done={install.done} total={install.total} />}
          <p className="do">
            {u?.stored.includes(next.version)
              ? <button className="main" disabled={busy !== null || dev} onClick={() => void run(next.version, () => call("update_apply", { version: next.version }))}>Zainstaluj i uruchom ponownie</button>
              : <button className="main" disabled={busy !== null || !next.installable || dev} onClick={() => void run(next.version, () => call("update_download", { version: next.version }))}>Pobierz {bytes(next.bytes)}</button>}
          </p>
          <p className="hint">Ustawienia, baza wiedzy i modele zostają. Instalator obecnej wersji jest zachowywany, żeby można było do niej wrócić.</p>
        </Group>
      )}
      {u && u.stored.some((v) => v !== next?.version) && (
        <Group title="Powrót do innej wersji">
          {u.stored.filter((v) => v !== next?.version).map((v) => (
            <p key={v} className="do"><button disabled={busy !== null || dev} onClick={() => void run(v, () => call("update_apply", { version: v }))}>Przywróć wersję {v}</button></p>
          ))}
        </Group>
      )}
      <Group title="Historia zmian">
        {u?.releases.length ? u.releases.map((r) => (
          <details key={r.version}><summary>{r.version}, {r.date}</summary><pre className="text">{r.notes || "Bez opisu zmian."}</pre></details>
        )) : <p>{busy ? "" : u?.error ? "Lista wydań będzie widoczna po połączeniu z internetem." : "Pojawi się po pierwszym wydaniu."}</p>}
      </Group>
      <Group title="Aktualizacje">
        <Row label="Sprawdzaj przy starcie" hint="Program pyta GitHuba o nowe wersje. Nic nie instaluje bez Twojej zgody.">
          {(id) => <Switch id={id} on={snap.settings.check_updates} onChange={(v) => set({ check_updates: v })} />}
        </Row>
        <p className="do"><button disabled={busy !== null} onClick={() => void check(true)}>Sprawdź teraz</button></p>
      </Group>
      <Group title="Licencje">
        <p className="hint">Program ma licencję MIT, a proces pomocniczy zse-worker licencję GPL-3.0. Licencje modeli są przy każdym z nich na stronie Modele AI. Konrad jest postacią fikcyjną o wygenerowanym wyglądzie.</p>
      </Group>
    </Page>
  );
}

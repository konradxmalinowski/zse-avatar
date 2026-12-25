import { save } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { bytes, call, mb, ms, type Install, type LogLine, type Snapshot, type Stats, type Tick, type Updates } from "./api";
import { Progress } from "./ui";

const PART: Record<string, string> = { asr: "Rozpoznawanie mowy", vad: "Wykrywanie głosu", tts: "Głos", face: "Twarz", llm: "Model językowy" };
const STATE = { starting: "uruchamia się", ready: "działa", stopped: "zatrzymany", failed: "błąd" };

export function Diagnostics({ snap, tick, refresh, tell }: { snap: Snapshot; tick: Tick | null; refresh: () => Promise<void>; tell: (t: string) => void }) {
  const [log, setLog] = useState<LogLine[]>([]);
  const [only, setOnly] = useState(false);
  const [stats, setStats] = useState<Stats | null>(null);
  const [busy, setBusy] = useState(false);
  useEffect(() => {
    const get = () => { void call<LogLine[]>("log_lines", { count: 400 }).then(setLog); void call<Stats>("stats").then(setStats); };
    get();
    const t = setInterval(get, 2000);
    return () => clearInterval(t);
  }, []);
  const store = async () => {
    const p = await save({ defaultPath: "zse-avatar-raport.txt", filters: [{ name: "Tekst", extensions: ["txt"] }] });
    if (p) await call("save_report", { path: p }).then(() => tell("Raport zapisany."), (e) => tell(String(e)));
  };
  const rows = only ? log.filter((l) => l.level !== "info") : log;
  const n = (k: string) => [stats?.today[k] ?? 0, stats?.total[k] ?? 0];
  const sum = (p: string) => [stats?.today, stats?.total].map((d) => Object.entries(d ?? {}).filter(([k]) => k.startsWith(p)).reduce((a, [, v]) => a + v, 0));
  const top = Object.entries(stats?.total ?? {}).filter(([k]) => k.startsWith("faq:")).sort((a, b) => b[1] - a[1]).slice(0, 5);
  return (
    <main className="page">
      <h1>Diagnostyka</h1>
      <section>
        <h2>Składniki</h2>
        <table className="parts">
          <tbody>
            {tick?.parts.map((p) => (
              <tr key={p.name} data-state={p.state}>
                <th>{PART[p.name] ?? p.name}</th>
                <td className="state">{p.name === "llm" && p.state === "stopped" ? (!snap.plan.llm ? "wyłączony" : snap.catalog.find((c) => c.id === snap.plan.llm)?.installed ? "poza pamięcią" : "niepobrany") : STATE[p.state]}</td>
                <td>{p.error ?? [p.model, p.device].filter(Boolean).join(", ")}{p.restarts > 0 && ` Ponowne uruchomienia: ${p.restarts}.`}</td>
                <td>{p.pid ? mb(p.ram_mb) : ""}</td>
                <td>{p.load_ms != null ? `start ${ms(p.load_ms)}` : ""}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {tick?.speaker_error && <p className="warn">{tick.speaker_error}</p>}
        {tick?.mic_error && <p className="warn">{tick.mic_error}</p>}
        <p className="do">
          <button disabled={busy} onClick={() => { setBusy(true); void call("restart_engine").catch((e) => tell(String(e))).finally(() => { setBusy(false); void refresh(); }); }}>
            {busy ? "Uruchamiam ponownie" : "Uruchom składniki ponownie"}
          </button>
          <button onClick={() => void store()}>Zapisz raport</button>
        </p>
      </section>
      <section>
        <h2>Komputer</h2>
        <dl className="facts">
          <div><dt>System</dt><dd>{snap.hw.os}</dd></div>
          <div><dt>Procesor</dt><dd>{snap.hw.cpu}, {snap.hw.cores} rdzeni, {snap.hw.threads} wątków</dd></div>
          <div><dt>RAM</dt><dd>{mb(snap.hw.ram_mb)}</dd></div>
          {snap.hw.gpus.map((g) => <div key={g.name}><dt>{g.integrated ? "Grafika zintegrowana" : "Karta graficzna"}</dt><dd>{g.name}{g.vram_mb ? `, ${mb(g.vram_mb)}` : ""}{g.driver ? `, sterownik ${g.driver}` : ""}</dd></div>)}
          <div><dt>Vulkan</dt><dd>{snap.hw.vulkan ? "dostępny" : "brak"}</dd></div>
          <div><dt>DirectX 12</dt><dd>{snap.hw.directx12 ? "dostępny" : "brak"}</dd></div>
          <div><dt>AVX2</dt><dd>{snap.hw.avx2 ? "tak" : "nie"}</dd></div>
        </dl>
      </section>
      <section>
        <h2>Statystyki stoiska</h2>
        <p>Zapisywane są tylko liczniki, nigdy treść pytań.</p>
        <table className="stats">
          <thead><tr><td /><th>Dziś</th><th>Łącznie</th></tr></thead>
          <tbody>
            {([["Rozmowy", n("conversations")], ["Pytania głosem", n("questions_voice")], ["Pytania pisane", n("questions_text")], ["Gotowe odpowiedzi", sum("faq:")],
              ["Odpowiedzi modelu", n("answers_llm")], ["Brak informacji", n("refusals")], ["Tematy zablokowane", sum("blocked:")], ["Nie usłyszano", n("not_heard")]] as [string, number[]][])
              .map(([l, v]) => <tr key={l}><th>{l}</th><td>{v[0]}</td><td>{v[1]}</td></tr>)}
          </tbody>
        </table>
        {top.length > 0 && <p>Najczęstsze tematy: {top.map(([k, v]) => `${k.slice(4)} (${v})`).join(", ")}</p>}
        <p className="do"><button onClick={() => void call("stats_clear").then(() => call<Stats>("stats")).then(setStats)}>Wyzeruj liczniki</button></p>
      </section>
      <section>
        <h2>Log</h2>
        <label className="check"><input type="checkbox" checked={only} onChange={(e) => setOnly(e.target.checked)} /> Tylko ostrzeżenia i błędy</label>
        <pre className="lines" tabIndex={0}>{rows.length ? rows.slice(-300).map((l, i) => <span key={i} data-level={l.level}>{`${l.time.slice(11, 19)}  ${l.part}: ${l.text}\n`}</span>) : "Brak wpisów."}</pre>
      </section>
    </main>
  );
}

export function UpdatesView({ install, tell }: { install: Install | null; tell: (t: string) => void }) {
  const [u, setU] = useState<Updates | null>(null);
  const [busy, setBusy] = useState<string | null>("check");
  const check = async (online: boolean) => { setBusy("check"); setU(await call<Updates>("updates", { online })); setBusy(null); };
  useEffect(() => void check(true), []);
  const run = async (v: string, f: () => Promise<void>) => { setBusy(v); try { await f(); } catch (e) { tell(String(e)); } await check(true); };
  const next = u?.releases.find((r) => r.newer);
  const dev = u?.package === "none";
  return (
    <main className="page">
      <h1>Aktualizacje</h1>
      <p className="lead">Masz wersję {u?.current ?? "…"}. {busy === "check" ? "Sprawdzam wydania." : u?.error ?? (next ? `Dostępna jest ${next.version} z ${next.date}.` : u?.releases.length ? "To najnowsze wydanie." : "Na GitHubie nie ma jeszcze żadnego wydania.")}</p>
      {u?.outcome?.result === "updated" && <p>Aktualizacja z {u.outcome.from} do {u.outcome.to} powiodła się.</p>}
      {u?.outcome?.result === "failed" && <p className="warn">Aktualizacja do {u.outcome.to} nie powiodła się. Działa nadal wersja {u.outcome.from}.</p>}
      {dev && <p>Program uruchomiono z folderu projektu, dlatego nie zaktualizuje się sam.</p>}
      {next && (
        <section>
          <h2>Wersja {next.version}</h2>
          <pre className="text">{next.notes || "Bez opisu zmian."}</pre>
          {busy === next.version && install?.id === "update" && <Progress done={install.done} total={install.total} />}
          <p className="do">
            {u?.stored.includes(next.version)
              ? <button className="main" disabled={busy !== null || dev} onClick={() => void run(next.version, () => call("update_apply", { version: next.version }))}>Zainstaluj i uruchom ponownie</button>
              : <button className="main" disabled={busy !== null || !next.installable || dev} onClick={() => void run(next.version, () => call("update_download", { version: next.version }))}>Pobierz {bytes(next.bytes)}</button>}
          </p>
          <p className="hint">Ustawienia, baza wiedzy i modele zostają. Instalator obecnej wersji jest zachowywany, żeby można było do niej wrócić.</p>
        </section>
      )}
      {u && u.stored.some((v) => v !== next?.version) && (
        <section>
          <h2>Powrót do innej wersji</h2>
          {u.stored.filter((v) => v !== next?.version).map((v) => (
            <p key={v} className="do"><button disabled={busy !== null || dev} onClick={() => void run(v, () => call("update_apply", { version: v }))}>Przywróć wersję {v}</button></p>
          ))}
        </section>
      )}
      <section>
        <h2>Historia zmian</h2>
        {u?.releases.length ? u.releases.map((r) => (
          <details key={r.version}><summary>{r.version}, {r.date}</summary><pre className="text">{r.notes || "Bez opisu zmian."}</pre></details>
        )) : <p>{busy ? "" : u?.error ? "Lista wydań będzie widoczna po połączeniu z internetem." : "Pusta."}</p>}
        <p className="do"><button disabled={busy !== null} onClick={() => void check(true)}>Sprawdź teraz</button></p>
      </section>
    </main>
  );
}

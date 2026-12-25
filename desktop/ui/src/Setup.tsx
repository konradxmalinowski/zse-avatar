import { useMemo, useState } from "react";
import { bytes, call, mb, type Install, type Snapshot } from "./api";
import { Progress } from "./ui";

/** First start: what this computer can do, what has to be fetched, and one button. */
export function Setup({ snap, install, onDone }: { snap: Snapshot; install: Install | null; onDone: () => Promise<void> }) {
  const [state, setState] = useState<"ask" | "work" | "error">("ask");
  const [error, setError] = useState("");
  const [llm, setLlm] = useState<string>(snap.plan.llm ?? "none");
  const items = useMemo(() => {
    const need = new Set(snap.missing.filter((m) => !m.startsWith("llm-") && m !== "runtime-llm"));
    if (llm !== "none") { need.add("runtime-llm"); need.add(llm); }
    return snap.catalog.filter((c) => need.has(c.id) && !c.installed);
  }, [snap, llm]);
  const left = items.reduce((s, i) => s + i.download_bytes - i.partial_bytes, 0);
  const at = items.findIndex((i) => i.id === install?.id);
  const gpu = snap.hw.gpus.map((g) => `${g.name}${g.vram_mb ? `, ${mb(g.vram_mb)}` : ""}`).join("; ") || "brak osobnej karty";

  const go = async () => {
    setState("work");
    try {
      await call("save_settings", { settings: { ...snap.settings, llm: llm === snap.plan.llm ? snap.settings.llm : llm } });
      await call("install", { ids: items.map((i) => i.id) });
      await call("save_settings", { settings: { ...snap.settings, llm: llm === snap.plan.llm ? snap.settings.llm : llm, setup_done: true } });
      await onDone();
    } catch (e) {
      setError(String(e));
      setState("error");
    }
  };
  return (
    <main className="setup">
      <div>
        <h1>Zanim Konrad zacznie mówić</h1>
        <p>Rozpoznawanie mowy, głos i model językowy działają na tym komputerze, dlatego trzeba je raz pobrać. Później internet nie jest potrzebny.</p>
        <table>
          <tbody>
            <tr><th>Procesor</th><td>{snap.hw.cpu}, {snap.hw.cores} rdzeni</td></tr>
            <tr><th>Pamięć</th><td>{mb(snap.hw.ram_mb)}</td></tr>
            <tr><th>Grafika</th><td>{gpu}</td></tr>
          </tbody>
        </table>
        <ul className="notes">{snap.plan.notes.map((n) => <li key={n}>{n}</li>)}</ul>

        <label className="pick">Model językowy
          <select value={llm} disabled={state === "work"} onChange={(e) => setLlm(e.target.value)}>
            {snap.catalog.filter((c) => c.kind === "llm").map((c) => (
              <option key={c.id} value={c.id}>{c.name}, {bytes(c.download_bytes)}{c.id === snap.plan.llm ? " (dobrany do komputera)" : ""}</option>
            ))}
            <option value="none">Bez modelu, tylko sprawdzone odpowiedzi szkoły</option>
          </select>
        </label>

        <table className="files">
          <tbody>
            {items.map((i, n) => (
              <tr key={i.id} className={at > n ? "done" : at === n ? "now" : ""}>
                <th>{i.name}</th>
                <td>{at === n && install ? <Progress done={install.done} total={install.total} /> : at > n ? "gotowe" : i.partial_bytes ? `zostało ${bytes(i.download_bytes - i.partial_bytes)}` : bytes(i.download_bytes)}</td>
              </tr>
            ))}
          </tbody>
        </table>
        {state === "error" && <p className="warn" role="alert">{error}</p>}
        <p className="do">
          {state === "work" ? (
            <>
              <button onClick={() => void call("cancel_install")}>Wstrzymaj</button>
              <span>{install ? (install.phase === "download" ? `${bytes(install.speed)}/s` : install.phase === "verify" ? "Sprawdzam plik" : "Rozpakowuję") : "Zaczynam"}</span>
            </>
          ) : (
            <button className="main" onClick={() => void go()}>
              {items.length === 0 ? "Uruchom" : state === "error" ? "Wznów pobieranie" : `Pobierz ${bytes(left)} i uruchom`}
            </button>
          )}
        </p>
      </div>
    </main>
  );
}

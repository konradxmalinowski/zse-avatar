import { useEffect, useRef, useState } from "react";
import { call, ms, type Latency, type Phase, type Snapshot, type Source } from "./api";
import { Face } from "./Face";

export interface Turn { id: number; question?: string; said: string[]; source?: Source; passages?: string[]; interrupted?: boolean }

const HINTS = ["Jakie kierunki mogę wybrać?", "Jak wygląda rekrutacja?", "Czym zajmuje się technik programista?", "Czy są wyjazdy na praktyki za granicę?",
  "Kim był Stanisław Staszic?", "Ile zarabia technik programista?"];

const PHASE: Record<Phase, string> = {
  loading: "Przygotowuję się", idle: "Możesz pytać", hearing: "Słucham", transcribing: "Rozpoznaję słowa", thinking: "Zastanawiam się", speaking: "Odpowiadam",
};

function origin(t: Turn): string | null {
  switch (t.source?.kind) {
    case "faq": return t.source.key === "powitanie" ? null : "Sprawdzona odpowiedź szkoły";
    case "model": return t.passages?.length ? `Na podstawie: ${t.passages.slice(0, 2).join("; ")}` : "Wiedza ogólna";
    case "refusal": return "Brak pewnej informacji w bazie wiedzy";
    default: return null;
  }
}

export function Talk({ snap, phase, turns, level, latency, note, micError, onClear, onKiosk }: {
  snap: Snapshot; phase: Phase; turns: Turn[]; level: number; latency: Latency | null; note: string | null; micError: string | null;
  onClear: () => void; onKiosk: () => void;
}) {
  const [text, setText] = useState("");
  const held = useRef(false);
  const end = useRef<HTMLDivElement>(null);
  const ptt = snap.settings.talk_mode === "ptt";
  const ready = phase !== "loading";

  const press = (down: boolean) => {
    if (held.current === down || (down && !ready)) return;
    held.current = down;
    void call("ptt", { down });
  };
  useEffect(() => {
    if (!ptt) return;
    const typing = (e: KeyboardEvent) => (e.target as HTMLElement).closest?.("input, textarea, select, button");
    const down = (e: KeyboardEvent) => { if (e.code === "Space" && !typing(e)) { e.preventDefault(); press(true); } };
    const up = (e: KeyboardEvent) => { if (e.code === "Space") press(false); };
    const lost = () => press(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", lost);
    window.addEventListener("pointerup", lost);
    return () => {
      lost();
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", lost);
      window.removeEventListener("pointerup", lost);
    };
  }, [ptt, ready]);
  useEffect(() => { end.current?.scrollIntoView?.({ block: "end" }); }, [turns]);

  const ask = (q: string) => { if (q.trim() && ready) { void call("ask", { text: q }); setText(""); } };
  const busy = phase === "speaking" || phase === "thinking";
  return (
    <div className="talk" data-phase={phase}>
      <section className="stage" aria-label="Awatar">
        <Face key={snap.settings.character} who={snap.settings.character} />
        <div className="foot">
          <p className="phase" role="status">{PHASE[phase]}</p>
          {ptt ? (
            <button className="speak" disabled={!ready} onPointerDown={(e) => { e.preventDefault(); press(true); }}
              onKeyDown={(e) => { if (e.key === "Enter" && !e.repeat) press(true); }} onKeyUp={(e) => { if (e.key === "Enter") press(false); }}>
              <span className="fill" style={{ transform: `scaleX(${phase === "hearing" ? Math.min(1, level * 9) : 0})` }} />
              <b>{phase === "hearing" ? "Puść, gdy skończysz" : "Przytrzymaj i mów"}</b>
              <small>albo spacja</small>
            </button>
          ) : (
            <div className="speak open" aria-hidden>
              <span className="fill" style={{ transform: `scaleX(${Math.min(1, level * 9)})` }} />
              <b>Mów swobodnie</b>
            </div>
          )}
          <button className="stop" disabled={!busy} onClick={() => void call("interrupt")}>Przerwij</button>
        </div>
      </section>

      <section className="log" aria-label="Rozmowa">
        <header>
          <h2>Rozmowa</h2>
          <button className="link" onClick={onClear} disabled={!turns.length}>Wyczyść</button>
          <button className="link" onClick={onKiosk}>{snap.kiosk ? "Zamknij pełny ekran" : "Pełny ekran"}</button>
        </header>
        <div className="turns">
          {!turns.length && (
            <div className="hints">
              <p>Zapytaj o szkołę, na przykład:</p>
              {HINTS.map((h) => <button key={h} disabled={!ready} onClick={() => ask(h)}>{h}</button>)}
            </div>
          )}
          {turns.map((t) => (
            <article key={t.id}>
              {t.question && <p className="q">{t.question}</p>}
              {t.said.length > 0 ? <p className="a">{t.said.join(" ")}</p> : !t.source && <p className="a wait">…</p>}
              {t.interrupted && !t.source && <p className="from">Przerwane</p>}
              {origin(t) && <p className="from">{origin(t)}</p>}
            </article>
          ))}
          <div ref={end} />
        </div>
        {(micError || note) && <p className="warn" role="alert">{micError ?? note}</p>}
        <form onSubmit={(e) => { e.preventDefault(); ask(text); }}>
          <input value={text} onChange={(e) => setText(e.target.value)} maxLength={500} placeholder="Napisz pytanie" aria-label="Napisz pytanie" />
          <button disabled={!ready || !text.trim()}>Zapytaj</button>
        </form>
        {latency?.total_ms != null && !snap.kiosk && <p className="lat">Od pytania do głosu: {ms(latency.total_ms)}</p>}
      </section>
    </div>
  );
}

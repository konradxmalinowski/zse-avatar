import { useEffect, useRef, useState } from "react";
import { call, type Phase, type Snapshot, type Source } from "./api";
import { Face } from "./Face";
import type { Look } from "./look";
import { Icon, Wave } from "./ui";

export interface Turn { id: number; question?: string; said: string[]; source?: Source; passages?: string[]; interrupted?: boolean }

const HINTS = ["Jakie kierunki mogę wybrać?", "Jak wygląda rekrutacja?", "Czy są wyjazdy na praktyki za granicę?", "Czym zajmuje się technik programista?",
  "Kim był Stanisław Staszic?", "Ile zarabia technik programista?"];

const PHASE: Record<Phase, string> = {
  loading: "Przygotowuję się", idle: "Możesz pytać", hearing: "Słucham", transcribing: "Rozpoznaję słowa", thinking: "Zastanawiam się", speaking: "Odpowiadam",
};

function origin(t: Turn): string | null {
  if (t.interrupted && !t.source) return "Przerwane";
  switch (t.source?.kind) {
    case "faq": return t.source.key === "powitanie" ? null : "Sprawdzona odpowiedź szkoły";
    case "model": return t.passages?.length ? `Na podstawie: ${t.passages.slice(0, 2).join("; ")}` : "Wiedza ogólna";
    case "refusal": return "Brak pewnej informacji w bazie wiedzy";
    default: return null;
  }
}

/** True for a moment after the mouse, the keyboard or a finger did something. */
function useAwake(sleepy: boolean): boolean {
  const [awake, setAwake] = useState(true);
  useEffect(() => {
    if (!sleepy) { setAwake(true); return; }
    let t = window.setTimeout(() => setAwake(false), 3000);
    const wake = () => { setAwake(true); window.clearTimeout(t); t = window.setTimeout(() => setAwake(false), 3000); };
    const events = ["pointermove", "pointerdown", "keydown"] as const;
    events.forEach((e) => window.addEventListener(e, wake));
    return () => { window.clearTimeout(t); events.forEach((e) => window.removeEventListener(e, wake)); };
  }, [sleepy]);
  return awake;
}

export function Talk({ shown, snap, phase, turns, note, problem, look, setLook, onClear, onKiosk, onSettings }: {
  shown: boolean; snap: Snapshot; phase: Phase; turns: Turn[]; note: string | null; problem: { text: string; action: string; run: () => void } | null;
  look: Look; setLook: (p: Partial<Look>) => void; onClear: () => void; onKiosk: () => void; onSettings: () => void;
}) {
  const [text, setText] = useState("");
  const [bare, setBare] = useState(false);
  const held = useRef(false);
  const list = useRef<HTMLDivElement>(null);
  const ptt = snap.settings.talk_mode === "ptt";
  const ready = phase !== "loading";
  const awake = useAwake(shown && (bare || look.autohide));

  const press = (down: boolean) => {
    if (held.current === down || (down && !ready)) return;
    held.current = down;
    void call("ptt", { down });
  };
  useEffect(() => {
    if (!ptt || !shown) return;
    const typing = (e: KeyboardEvent) => (e.target as HTMLElement).closest?.("input, textarea, select, button");
    const down = (e: KeyboardEvent) => { if (e.code === "Space" && !typing(e)) { e.preventDefault(); press(true); } };
    const up = (e: KeyboardEvent) => { if (e.code === "Space") press(false); };
    const lost = () => press(false);
    window.addEventListener("keydown", down);
    window.addEventListener("keyup", up);
    window.addEventListener("blur", lost);
    window.addEventListener("pointerup", lost);
    window.addEventListener("pointercancel", lost);
    return () => {
      lost();
      window.removeEventListener("keydown", down);
      window.removeEventListener("keyup", up);
      window.removeEventListener("blur", lost);
      window.removeEventListener("pointerup", lost);
      window.removeEventListener("pointercancel", lost);
    };
  }, [ptt, ready, shown]);
  useEffect(() => {
    if (!shown) return;
    const k = (e: KeyboardEvent) => {
      if (e.key === "F9") { e.preventDefault(); setBare((b) => !b); } else if (e.key === "Escape") setBare(false);
    };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [shown]);
  const side = look.transcript && !bare;
  useEffect(() => { if (list.current) list.current.scrollTop = list.current.scrollHeight; }, [turns, side]);

  const ask = (q: string) => { if (q.trim() && ready) { void call("ask", { text: q }); setText(""); } };
  const busy = phase === "speaking" || phase === "thinking";
  const last = turns.at(-1);
  const kiosk = snap.kiosk;
  const tools = awake || !(bare || look.autohide);

  return (
    <div className={`talk${side ? " side" : ""}${bare ? " bare" : ""}`} data-phase={phase} data-asleep={!tools || undefined}>
      <section className="stage" aria-label="Awatar">
        <Face key={snap.settings.character} who={snap.settings.character} />

        <div className="tools" role="toolbar" aria-label="Widok" inert={!tools}>
          {bare ? <button className="tool wide" onClick={() => setBare(false)}><Icon name="close" />Pokaż interfejs</button> : <>
            <button className="tool" aria-pressed={look.transcript} aria-label="Zapis rozmowy" title="Zapis rozmowy" onClick={() => setLook({ transcript: !look.transcript })}><Icon name="text" /></button>
            <button className="tool" aria-label="Ukryj interfejs" title="Ukryj interfejs (F9)" onClick={() => setBare(true)}><Icon name="hide" /></button>
            <button className="tool" aria-label={kiosk ? "Zamknij pełny ekran" : "Pełny ekran"} title={`${kiosk ? "Zamknij pełny ekran" : "Pełny ekran"} (F11)`} onClick={onKiosk}><Icon name={kiosk ? "shrink" : "expand"} /></button>
            {!kiosk && <button className="tool" aria-label="Ustawienia" title="Ustawienia" onClick={onSettings}><Icon name="gear" /></button>}
          </>}
        </div>

        <div className="foot">
          {!side && look.captions && last && (
            <div className="caption">
              <p className="top"><span>{last.question}</span><span className="from">{origin(last)}</span></p>
              {last.said.length > 0 && <p className="a">{last.said.join(" ")}</p>}
            </div>
          )}
          {!bare && !side && !turns.length && phase === "idle" && !problem && (
            <div className="hints" aria-label="Przykładowe pytania">{HINTS.slice(0, 3).map((h) => <button key={h} onClick={() => ask(h)}>{h}</button>)}</div>
          )}
          {problem && !bare ? (
            <p className="say" role="alert">{problem.text}<button onClick={problem.run}>{problem.action}</button></p>
          ) : note ? <p className="say" role="alert">{note}</p> : null}
          <p className="phase" role="status"><i />{PHASE[phase]}</p>
          {!bare && (
            <form className="dock" onSubmit={(e) => { e.preventDefault(); ask(text); }}>
              {phase === "hearing" ? <Wave bars={40} /> : (
                <input value={text} onChange={(e) => setText(e.target.value)} maxLength={500} placeholder="Zapytaj Konrada o szkołę" aria-label="Napisz pytanie" />
              )}
              {busy && <button type="button" className="quiet" onClick={() => void call("interrupt")}>Przerwij</button>}
              {text.trim() ? <button className="main" disabled={!ready}>Zapytaj</button> : ptt ? (
                <button type="button" className="main speak" disabled={!ready} onPointerDown={(e) => { e.preventDefault(); press(true); }}
                  onKeyDown={(e) => { if (e.key === "Enter") { e.preventDefault(); if (!e.repeat) press(true); } }} onKeyUp={(e) => { if (e.key === "Enter") press(false); }}>
                  <Icon name="mic" />{phase === "hearing" ? "Puść, gdy skończysz" : "Przytrzymaj i mów"}
                </button>
              ) : <span className="free"><Icon name="mic" />Mów swobodnie</span>}
            </form>
          )}
        </div>
      </section>

      {side && <aside className="log" aria-label="Zapis rozmowy">
        <header>
          <h2>Rozmowa</h2>
          <button className="quiet" onClick={onClear} disabled={!turns.length}>Wyczyść</button>
          <button className="quiet square" aria-label="Zamknij zapis rozmowy" onClick={() => setLook({ transcript: false })}><Icon name="close" /></button>
        </header>
        <div className="turns" ref={list}>
          {!turns.length && (
            <div className="ideas">
              <p>Zapytaj na przykład:</p>
              {HINTS.map((h) => <button key={h} disabled={!ready} onClick={() => ask(h)}>{h}</button>)}
            </div>
          )}
          {turns.map((t) => (
            <article key={t.id}>
              {t.question && <p className="q">{t.question}</p>}
              {t.said.length > 0 ? <p className="a">{t.said.join(" ")}</p> : !t.source && !t.interrupted && <p className="a wait">Zastanawiam się</p>}
              {origin(t) && <p className="from">{origin(t)}</p>}
            </article>
          ))}
        </div>
      </aside>}
    </div>
  );
}

import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { bytes, call, mb, type Install, type Item, type LogLine, type Part, type Snapshot, type Tick } from "./api";
import logo from "./logo.png";
import { Icon, Progress } from "./ui";

const STEPS = ["Start", "Komputer", "Model", "Pobieranie", "Sprawdzenie", "Gotowe"] as const;
type Step = 0 | 1 | 2 | 3 | 4 | 5;

const WHAT: Record<Item["kind"], [string, string]> = {
  asr: ["Rozpoznawanie mowy", "Zamienia Twoje pytanie na tekst"], vad: ["Wykrywanie głosu", "Wie, kiedy ktoś mówi"], voice: ["Głos Konrada", "Czyta odpowiedzi"],
  runtime: ["Silnik modelu językowego", "Uruchamia model na tym komputerze"], llm: ["Model językowy", "Układa odpowiedzi na nietypowe pytania"], face: ["Twarz na żywo", "Rysuje mimikę na karcie graficznej"],
};
const DOING: Record<string, string> = { connect: "Łączę się z serwerem", download: "Pobieram", verify: "Sprawdzam plik", unpack: "Rozpakowuję" };
const SIZES: Record<string, [string, string]> = {
  "llm-qwen3.5-2b": ["Lekki", "Szybki, krótsze i prostsze odpowiedzi."],
  "llm-qwen3.5-4b": ["Średni", "Dobre odpowiedzi, rozsądne wymagania."],
  "llm-qwen3.5-9b": ["Duży", "Najdokładniejszy, dla mocnych kart graficznych."],
};
const extra = (id: string) => id.startsWith("llm-") || id === "runtime-llm" || id === "face-live";

/** Whether this computer can run the model, in words. The engine makes the real decision; this only explains it. */
function fit(i: Item, { hw, plan }: Snapshot): [boolean, string] {
  const need = i.disk_mb * 1.25 + 350;
  const card = Math.max(0, ...hw.gpus.filter((g) => !g.integrated).map((g) => g.vram_mb ?? 0)) - 1200 - (plan.face_live ? 1900 : 0);
  if (hw.vulkan && card >= need) return [true, "Zmieści się w karcie graficznej, odpowie od razu."];
  if (plan.ram_limit_mb - 1800 >= need || i.id === plan.llm) return [true, "Zadziała na procesorze, odpowiedź zajmie kilka sekund."];
  return [false, "Za duży dla tego komputera."];
}

const left = (s: number) => (s < 60 ? "mniej niż minuta" : s < 3600 ? `około ${Math.round(s / 60)} min` : `około ${(s / 3600).toFixed(1).replace(".", ",")} godz.`);

function Check({ name, state, text }: { name: string; state: "ok" | "wait" | "bad" | "later"; text: string }) {
  return <li data-state={state}><span className="mark">{state === "ok" ? <Icon name="check" /> : state === "bad" ? <Icon name="close" /> : null}</span><b>{name}</b><span>{text}</span></li>;
}

/** First start: what this computer can do, which model fits, one download, and a real trial before the first question. */
export function Setup({ snap, tick, install, refresh, onDone }: { snap: Snapshot; tick: Tick | null; install: Install | null; refresh: () => Promise<void>; onDone: () => Promise<void> }) {
  const [step, setStep] = useState<Step>(0);
  const [llm, setLlm] = useState<string>(snap.plan.llm ?? "none");
  const [work, setWork] = useState<"run" | "pausing" | "paused" | "error">("run");
  const [error, setError] = useState("");
  const [ready, setReady] = useState<"wait" | "ok" | "bad">("wait");
  const [details, setDetails] = useState(false);
  const [log, setLog] = useState<LogLine[]>([]);
  /** What this download consists of; fixed when it starts, so the total does not jump. */
  const [queue, setQueue] = useState<Item[]>([]);
  const paused = useRef(false);
  const title = useRef<HTMLHeadingElement>(null);
  useEffect(() => { title.current?.focus(); }, [step]);
  useEffect(() => {
    if (!details || step !== 3) return;
    const get = () => void call<LogLine[]>("log_lines", { count: 60 }).then(setLog);
    get();
    const t = setInterval(get, 2000);
    return () => clearInterval(t);
  }, [details, step]);

  const items = useMemo(() => {
    const need = new Set(snap.missing.filter((m) => !m.startsWith("llm-") && m !== "runtime-llm"));
    if (llm !== "none") { need.add("runtime-llm"); need.add(llm); }
    return snap.catalog.filter((c) => need.has(c.id) && !c.installed);
  }, [snap, llm]);
  const fetchBytes = items.reduce((s, i) => s + i.download_bytes - i.partial_bytes, 0);
  const room = items.reduce((s, i) => s + i.disk_mb, 0);
  const free = tick?.load.disk_free_mb ?? null;
  const { hw, plan } = snap;
  const cards = hw.gpus.filter((g) => !g.integrated);
  const vram = Math.max(0, ...cards.map((g) => g.vram_mb ?? 0));

  const settings = () => ({ ...snap.settings, llm: llm === snap.plan.llm ? snap.settings.llm : llm });
  const verify = async () => {
    setStep(4);
    setReady("wait");
    try { await call("start_engine"); setReady("ok"); } catch (e) { setError(String(e)); setReady("bad"); }
    await refresh();
  };
  const download = async () => {
    setStep(3);
    setWork("run");
    setError("");
    paused.current = false;
    setQueue((q) => (q.length ? q : items));
    try {
      await call("save_settings", { settings: settings() });
      if (items.length) await call("install", { ids: items.map((i) => i.id) });
      await refresh();
      await verify();
    } catch (e) {
      await refresh();
      setError(String(e));
      setWork(paused.current ? "paused" : "error");
    }
  };
  const pause = () => { paused.current = true; setWork("pausing"); void call("cancel_install"); };
  const finish = async () => {
    await call("save_settings", { settings: { ...settings(), setup_done: true } });
    await onDone();
  };

  const at = queue.findIndex((i) => i.id === install?.id);
  const now = at >= 0 ? queue[at]! : queue.find((i) => !snap.catalog.find((c) => c.id === i.id)?.installed) ?? null;
  const total = queue.reduce((s, i) => s + i.download_bytes, 0);
  const done = at < 0 || !install ? 0 : queue.slice(0, at).reduce((s, i) => s + i.download_bytes, 0) + install.done;
  // Speech and voice are here, only something optional is missing: the avatar can already answer from the FAQ.
  const enough = work === "error" && !snap.missing.some((m) => !extra(m));

  const part = (n: string): Part | undefined => tick?.parts.find((p) => p.name === n);
  const check = (name: string, n: string, good: string) => {
    const p = part(n);
    const ok = ready === "ok" || p?.state === "ready";
    return <Check key={n} name={name} state={p?.state === "failed" ? "bad" : ok ? "ok" : "wait"} text={p?.state === "failed" ? p.error ?? "Nie uruchomiło się" : ok ? good : "Uruchamiam"} />;
  };
  const model = part("llm");

  const pages: Record<Step, { title: string; body: ReactNode; foot: ReactNode }> = {
    0: {
      title: "Poznaj Konrada",
      body: <p className="big">Konrad odpowiada głosem na pytania o Zespół Szkół Elektronicznych. Mówi, słucha i myśli na tym komputerze, więc nic z rozmowy nie trafia do internetu.</p>,
      foot: <><button className="main" onClick={() => setStep(1)}>Rozpocznij konfigurację</button><span className="hint">Kilka minut, zależnie od łącza</span></>,
    },
    1: {
      title: "Twój komputer",
      body: <>
        <dl className="specs">
          <div><dt>Procesor</dt><dd>{hw.cpu}</dd></div>
          <div><dt>Pamięć</dt><dd>{mb(hw.ram_mb)}</dd></div>
          <div><dt>Grafika</dt><dd>{cards.map((g) => g.name).join(", ") || "Bez osobnej karty"}</dd></div>
          {vram > 0 && <div><dt>Pamięć karty</dt><dd>{mb(vram)}</dd></div>}
          <div><dt>Wolne na dysku</dt><dd>{free == null ? "Sprawdzam" : mb(free)}</dd></div>
        </dl>
        <ul className="notes">{plan.notes.map((n) => <li key={n}>{n}</li>)}</ul>
        <details>
          <summary>Szczegóły techniczne</summary>
          <dl className="facts">
            <div><dt>System</dt><dd>{hw.os}</dd></div>
            <div><dt>Rdzenie i wątki</dt><dd>{hw.cores} i {hw.threads}</dd></div>
            {hw.gpus.filter((g) => g.driver || g.integrated).map((g) => <div key={g.name}><dt>{g.integrated ? "Grafika zintegrowana" : "Sterownik karty"}</dt><dd>{g.integrated ? g.name : g.driver}</dd></div>)}
            <div><dt>AVX2, Vulkan, DirectX 12</dt><dd>{[hw.avx2, hw.vulkan, hw.directx12].map((x) => (x ? "tak" : "nie")).join(", ")}</dd></div>
          </dl>
        </details>
      </>,
      foot: <><button className="main" onClick={() => setStep(2)}>Dalej</button><button className="quiet" onClick={() => setStep(0)}>Wstecz</button></>,
    },
    2: {
      title: "Jak Konrad ma odpowiadać?",
      body: <>
        <p>Na najczęstsze pytania szkoła przygotowała gotowe odpowiedzi. Na pozostałe odpowiada model językowy. Możesz go później zmienić.</p>
        <div className="options models" role="radiogroup" aria-label="Model językowy">
          {snap.catalog.filter((c) => c.kind === "llm").map((c) => {
            const [ok, why] = fit(c, snap);
            const [name, about] = SIZES[c.id] ?? [c.name, c.description];
            return (
              <label key={c.id}>
                <input type="radio" name="llm" checked={llm === c.id} disabled={!ok} onChange={() => setLlm(c.id)} />
                <b>{name}{c.id === plan.llm && <em>Polecany</em>}</b>
                <span>{about} {why}</span>
                <small>{c.installed ? "pobrany" : bytes(c.download_bytes)}</small>
              </label>
            );
          })}
          <label>
            <input type="radio" name="llm" checked={llm === "none"} onChange={() => setLlm("none")} />
            <b>Bez modelu</b><span>Tylko {snap.kb.faq} gotowych odpowiedzi szkoły. Wystarczy na słabszy komputer.</span><small />
          </label>
        </div>
        {items.length > 0 && (
          <details>
            <summary>Do pobrania {bytes(fetchBytes)}, na dysku zajmie {mb(room)}</summary>
            <dl className="facts">{items.map((i) => <div key={i.id}><dt>{WHAT[i.kind][0]}<span className="hint">{WHAT[i.kind][1]}. {i.name}</span></dt><dd>{bytes(i.download_bytes - i.partial_bytes)}</dd></div>)}</dl>
          </details>
        )}
        {free != null && free < room && <p className="warn" role="alert">Brakuje miejsca: potrzeba {mb(room)}, wolne jest {mb(free)}.</p>}
      </>,
      foot: <><button className="main" disabled={free != null && free < room} onClick={() => void download()}>{items.length ? `Pobierz ${bytes(fetchBytes)}` : "Uruchom"}</button><button className="quiet" onClick={() => setStep(1)}>Wstecz</button></>,
    },
    3: {
      title: work === "paused" ? "Pobieranie wstrzymane" : work === "error" ? "Pobieranie przerwane" : "Pobieram",
      body: <>
        <div className="loading">
          <p><b>{now ? WHAT[now.kind][0] : "Przygotowuję pobieranie"}</b><span>{total ? `${Math.floor((100 * done) / total)}%` : ""}</span></p>
          <Progress done={done} total={total} label="Pobieranie" />
          <p className="hint">
            <span>{work === "paused" ? "Postęp jest zapisany, możesz zamknąć program." : work === "error" ? "Postęp jest zapisany." : work === "pausing" ? "Wstrzymuję"
              : install ? `${DOING[install.phase] ?? install.phase}${install.phase === "download" && install.speed ? `, ${bytes(install.speed)}/s` : ""}` : "Zaczynam"}</span>
            <span>{total ? `Zostało ${bytes(total - done)}${work === "run" && install?.speed ? `, ${left((total - done) / install.speed)}` : ""}` : ""}</span>
          </p>
        </div>
        {work === "error" && <p className="warn" role="alert">{error}</p>}
        <details onToggle={(e) => setDetails(e.currentTarget.open)}>
          <summary>Szczegóły</summary>
          <dl className="facts">{queue.map((i, n) => <div key={i.id}><dt>{WHAT[i.kind][0]}</dt><dd>{at > n || snap.catalog.find((c) => c.id === i.id)?.installed ? "gotowe" : at === n && install ? `${bytes(install.done)} z ${bytes(install.total)}` : bytes(i.download_bytes)}</dd></div>)}</dl>
          <pre className="lines" tabIndex={0}>{log.map((l) => `${l.time.slice(11, 19)}  ${l.part}: ${l.text}`).join("\n") || "Brak wpisów."}</pre>
        </details>
      </>,
      foot: work === "run" || work === "pausing"
        ? <button disabled={work === "pausing"} onClick={pause}>Wstrzymaj</button>
        : <><button className="main" onClick={() => void download()}>Wznów</button>{enough && <button onClick={() => void verify()}>Pomiń model językowy</button>}</>,
    },
    4: {
      title: ready === "ok" ? (tick?.mic_error || tick?.speaker_error ? "Prawie wszystko działa" : "Wszystko działa") : ready === "bad" ? "Coś się nie uruchomiło" : "Sprawdzam, czy wszystko działa",
      body: <>
        <ul className="checks">
          {check("Rozpoznawanie mowy", "asr", "Działa")}
          {check("Głos", "tts", "Działa")}
          {check("Twarz", "face", tick?.face ? `Działa, ${Math.round(tick.face.fps)} klatek na sekundę` : "Działa")}
          <Check name="Mikrofon" state={!tick ? "wait" : tick.mic_error ? "bad" : "ok"} text={!tick ? "Sprawdzam" : tick.mic_error ?? "Podłączony"} />
          <Check name="Głośniki" state={!tick ? "wait" : tick.speaker_error ? "bad" : "ok"} text={!tick ? "Sprawdzam" : tick.speaker_error ?? "Podłączone"} />
          <Check name="Model językowy" state={model?.state === "ready" ? "ok" : model?.state === "failed" ? "bad" : "later"}
            text={model?.state === "ready" ? "Działa" : model?.state === "failed" ? model.error ?? "Nie uruchomił się" : model?.state === "starting" ? "Wczytuje się w tle" : llm === "none" || snap.missing.includes(llm) ? "Pominięty" : "Wczyta się przy pierwszym pytaniu"} />
        </ul>
        {ready === "bad" && <p className="warn" role="alert">{error}</p>}
        {ready === "ok" && (tick?.mic_error || tick?.speaker_error) && <p className="hint">Dźwięk możesz ustawić później w Ustawieniach, na stronie Głos. Pytania można też pisać.</p>}
      </>,
      foot: ready === "bad" ? <><button className="main" onClick={() => void verify()}>Spróbuj ponownie</button><button onClick={() => void finish()}>Przejdź dalej mimo to</button></>
        : <button className="main" disabled={ready !== "ok"} onClick={() => setStep(5)}>Dalej</button>,
    },
    5: {
      title: "Konrad jest gotowy",
      body: <p className="big">{snap.settings.talk_mode === "ptt" ? "Przytrzymaj spację i zapytaj, na przykład: jakie kierunki mogę wybrać? Puść, gdy skończysz mówić." : "Zapytaj na przykład: jakie kierunki mogę wybrać?"}</p>,
      foot: <button className="main" onClick={() => void finish()}>Rozpocznij rozmowę</button>,
    },
  };
  const p = pages[step];
  return (
    <main className="setup">
      <header>
        <img src={logo} alt="Zespół Szkół Elektronicznych w Zduńskiej Woli" />
        {step > 0 && <ol aria-label="Etapy">{STEPS.slice(1).map((s, i) => <li key={s} aria-current={i + 1 === step ? "step" : undefined} className={i + 1 < step ? "past" : ""}>{s}</li>)}</ol>}
      </header>
      <div className="stage-body" key={step}>
        <h1 ref={title} tabIndex={-1}>{p.title}</h1>
        {p.body}
        <div className="do">{p.foot}</div>
      </div>
    </main>
  );
}

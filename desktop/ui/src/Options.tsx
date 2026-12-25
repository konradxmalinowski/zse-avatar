import { useEffect, useState } from "react";
import { CHARACTERS } from "./characters";
import { call, mb, ms, type Devices, type Profile, type Settings, type Snapshot, type Tick } from "./api";
import { Meter, Range, Row, Select } from "./ui";

type Save = (s: Settings) => void;

export function Preferences({ snap, save }: { snap: Snapshot; save: Save }) {
  const s = snap.settings;
  const set = (p: Partial<Settings>) => save({ ...s, ...p });
  const [dev, setDev] = useState<Devices | null>(null);
  useEffect(() => void call<Devices>("devices").then(setDev), []);
  const list = (names: string[] | undefined, def: string | null | undefined, cur: string | null): [string, string][] => [
    ["", `Domyślne systemu${def ? ` (${def})` : ""}`],
    ...(names ?? []).map((n): [string, string] => [n, n]),
    ...(cur && names && !names.includes(cur) ? [[cur, `${cur} (niepodłączone)`] as [string, string]] : []),
  ];
  const voices = snap.catalog.filter((c) => c.kind === "voice");
  const llms = snap.catalog.filter((c) => c.kind === "llm");
  return (
    <main className="page">
      <h1>Ustawienia</h1>
      <section>
        <h2>Rozmowa</h2>
        <Row label="Sposób mówienia" hint="W gwarze przycisk jest pewniejszy: awatar nie reaguje na rozmowy obok.">
          {(id) => <Select id={id} value={s.talk_mode} onChange={(v) => set({ talk_mode: v })} options={[["ptt", "Z przyciskiem"], ["auto", "Swobodnie, bez przycisku"]]} />}
        </Row>
        <Row label="Zapraszanie przechodzących" hint="Konrad odzywa się sam, gdy nikt nie rozmawia. Na stoisko.">
          {(id) => <Select id={id} value={String(s.invite_every_s)} onChange={(v) => set({ invite_every_s: Number(v) })}
            options={[["0", "Wyłączone"], ["60", "Co minutę"], ["90", "Co półtorej minuty"], ["180", "Co 3 minuty"]]} />}
        </Row>
        <Row label="Czyszczenie rozmowy" hint="Po takiej ciszy ekran wraca do początku, a awatar zapomina poprzednie pytanie.">
          {(id) => <Select id={id} value={String(s.reset_after_s)} onChange={(v) => set({ reset_after_s: Number(v) })}
            options={[["60", "Po minucie"], ["120", "Po 2 minutach"], ["300", "Po 5 minutach"], ["0", "Nigdy"]]} />}
        </Row>
      </section>
      <section>
        <h2>Dźwięk i wygląd</h2>
        <Row label="Mikrofon">{(id) => <Select id={id} value={s.microphone ?? ""} options={list(dev?.inputs, dev?.default_input, s.microphone)} onChange={(v) => set({ microphone: v || null })} />}</Row>
        <Row label="Głośniki">{(id) => <Select id={id} value={s.speaker ?? ""} options={list(dev?.outputs, dev?.default_output, s.speaker)} onChange={(v) => set({ speaker: v || null })} />}</Row>
        <Row label="Głośność">{(id) => <Range id={id} value={s.volume} min={0} max={1} step={0.05} show={(v) => `${Math.round(v * 100)}%`} onChange={(v) => set({ volume: v })} />}</Row>
        <Row label="Głos">
          {(id) => <Select id={id} value={s.voice} onChange={(v) => set({ voice: v })}
            options={voices.map((v) => [v.id, `${v.description.replace(/\.$/, "")}${v.installed ? "" : " (niepobrany)"}`])} />}
        </Row>
        <Row label="Wygląd Konrada">{(id) => <Select id={id} value={s.character} options={CHARACTERS} onChange={(v) => set({ character: v })} />}</Row>
        <Row label="Tempo mówienia">{(id) => <Range id={id} value={s.speech_speed} min={0.7} max={1.4} step={0.05} show={(v) => `${v.toFixed(2).replace(".", ",")}×`} onChange={(v) => set({ speech_speed: v })} />}</Row>
        <p className="do"><button disabled={!snap.running} onClick={() => void call("greet")}>Odtwórz powitanie</button></p>
      </section>
      <section>
        <h2>Model językowy</h2>
        <Row label="Model" hint="Odpowiada na pytania, na które szkoła nie przygotowała gotowej odpowiedzi.">
          {(id) => <Select id={id} value={s.llm ?? ""} onChange={(v) => set({ llm: v || null })}
            options={[["", "Dobrany do komputera"], ...llms.map((l): [string, string] => [l.id, `${l.name}${l.installed ? "" : " (niepobrany)"}`]), ["none", "Wyłączony, tylko sprawdzone odpowiedzi"]]} />}
        </Row>
        <Row label="Zwalnianie pamięci" hint="Po tym czasie bez rozmowy model opuszcza pamięć. Wraca przy następnym pytaniu.">
          {(id) => <Select id={id} value={String(s.unload_after_min)} onChange={(v) => set({ unload_after_min: Number(v) })}
            options={[["5", "Po 5 minutach"], ["20", "Po 20 minutach"], ["60", "Po godzinie"], ["0", "Nigdy"]]} />}
        </Row>
      </section>
      <section>
        <h2>Prywatność i aktualizacje</h2>
        <Row label="Zapisuj treść pytań w logu" hint="Wyłączone: log zawiera tylko długość pytań. Włączaj na czas szukania błędu.">
          {(id) => <input id={id} type="checkbox" checked={s.log_text} onChange={(e) => set({ log_text: e.target.checked })} />}
        </Row>
        <Row label="Sprawdzaj aktualizacje przy starcie" hint="Program pyta o nowe wydania tylko GitHuba i nic nie instaluje bez zgody.">
          {(id) => <input id={id} type="checkbox" checked={s.check_updates} onChange={(e) => set({ check_updates: e.target.checked })} />}
        </Row>
      </section>
    </main>
  );
}

const PROFILES: [Profile, string, string][] = [
  ["auto", "Automatyczny", "Dobiera wszystko do wykrytego sprzętu."],
  ["low", "Oszczędny", "Mały model, twarz z paczki, 20 klatek, najwyżej połowa pamięci RAM."],
  ["balanced", "Zrównoważony", "Średni model, zostawia zapas dla innych programów."],
  ["high", "Wysoki", "Największy model, który się zmieści, i render twarzy na żywo."],
  ["custom", "Własny", "Limity ustawiasz poniżej."],
];

export function Resources({ snap, tick, save }: { snap: Snapshot; tick: Tick | null; save: Save }) {
  const { settings: s, hw, plan } = snap;
  const l = tick?.load;
  const set = (p: Partial<Settings>) => save({ ...s, ...p });
  const lim = (p: Partial<Settings["limits"]>) => set({ limits: { ...s.limits, ...p } });
  const ours = tick?.parts.reduce((a, p) => a + (p.ram_mb ?? 0), 0) ?? 0;
  const vram = Math.max(0, ...hw.gpus.filter((g) => !g.integrated).map((g) => g.vram_mb ?? 0));
  const pct = (v: number | null | undefined) => (v == null ? "niedostępne" : `${Math.round(v)}%`);
  const deg = (v: number | null | undefined) => (v == null ? "niedostępne" : `${Math.round(v)} °C`);
  return (
    <main className="page">
      <h1>Zasoby</h1>
      <section>
        <h2>Teraz</h2>
        <table className="gauges">
          <tbody>
            <tr><th>Procesor</th><td><Meter value={l?.cpu_percent ?? null} max={100} /></td><td>{pct(l?.cpu_percent)}</td></tr>
            <tr><th>RAM</th><td><Meter value={l?.ram_used_mb ?? null} max={l?.ram_total_mb || 1} /></td><td>{l ? `${mb(l.ram_used_mb)} z ${mb(l.ram_total_mb)}` : "czekam na pomiar"}</td></tr>
            <tr><th>W tym awatar</th><td><Meter value={ours} max={plan.ram_limit_mb} /></td><td>{mb(ours)}, limit {mb(plan.ram_limit_mb)}</td></tr>
            <tr><th>Karta graficzna</th><td><Meter value={l?.gpu_percent ?? null} max={100} warn={2} /></td><td>{pct(l?.gpu_percent)}</td></tr>
            <tr><th>Pamięć karty</th><td><Meter value={l?.vram_used_mb ?? null} max={l?.vram_total_mb || 1} /></td><td>{l?.vram_used_mb == null ? "niedostępne" : `${mb(l.vram_used_mb)} z ${mb(l.vram_total_mb)}`}</td></tr>
          </tbody>
        </table>
        <dl className="facts">
          <div><dt>Temperatura procesora</dt><dd>{deg(l?.cpu_temp)}</dd></div>
          <div><dt>Temperatura karty</dt><dd>{deg(l?.gpu_temp)}</dd></div>
          <div><dt>Wolne na dysku</dt><dd>{mb(l?.disk_free_mb)}</dd></div>
          <div><dt>Obraz twarzy</dt><dd>{tick?.face ? `${Math.round(tick.face.fps)} kl./s` : "zatrzymany"}</dd></div>
          <div><dt>Rozpoznanie mowy</dt><dd>{ms(tick?.latency.asr_ms)}</dd></div>
          <div><dt>Odpowiedź, pierwsze zdanie</dt><dd>{ms(tick?.latency.answer_ms)}</dd></div>
          <div><dt>Synteza głosu</dt><dd>{ms(tick?.latency.tts_ms)}</dd></div>
          <div><dt>Od pytania do głosu</dt><dd>{ms(tick?.latency.total_ms)}</dd></div>
        </dl>
      </section>
      <section>
        <h2>Profil</h2>
        <fieldset className="profiles">
          <legend className="sr">Profil wydajności</legend>
          {PROFILES.map(([v, n, d]) => (
            <label key={v} className={s.profile === v ? "on" : ""}>
              <input type="radio" name="profile" checked={s.profile === v} onChange={() => set({ profile: v })} />
              <b>{n}</b><span>{d}</span>
            </label>
          ))}
        </fieldset>
        <ul className="notes">{plan.notes.map((n) => <li key={n}>{n}</li>)}</ul>
      </section>
      {s.profile === "custom" && (
        <section>
          <h2>Własne limity</h2>
          <Row label="RAM" hint="Dla wszystkich procesów awatara razem. Po przekroczeniu działa ustawienie „Brak pamięci”.">
            {(id) => <Range id={id} value={s.limits.ram_mb ?? plan.ram_limit_mb} min={2048} max={Math.max(3072, hw.ram_mb - 1024)} step={256} show={mb} onChange={(v) => lim({ ram_mb: v })} />}
          </Row>
          {vram > 0 && (
            <Row label="Pamięć karty graficznej">
              {(id) => <Range id={id} value={s.limits.vram_mb ?? vram} min={0} max={vram} step={256} show={mb} onChange={(v) => lim({ vram_mb: v })} />}
            </Row>
          )}
          <Row label="Procesor" hint={hw.os.startsWith("Windows") ? "Windows pilnuje tego limitu." : "Działa przez liczbę rdzeni, od następnego uruchomienia rozmowy."}>
            {(id) => <Range id={id} value={s.limits.cpu_percent ?? 85} min={20} max={100} step={5} show={(v) => `${v}%`} onChange={(v) => lim({ cpu_percent: v })} />}
          </Row>
          <Row label="Wątki obliczeń">
            {(id) => <Range id={id} value={s.limits.threads ?? plan.asr_threads} min={1} max={hw.threads} step={1} show={String} onChange={(v) => lim({ threads: v })} />}
          </Row>
        </section>
      )}
      <section>
        <h2>Twarz</h2>
        <Row label="Sposób rysowania" hint="Render na żywo liczy każdą klatkę siecią neuronową na karcie graficznej. Paczka ruchu odtwarza obrazy policzone wcześniej tym samym modelem.">
          {(id) => <Select id={id} value={s.face_mode} onChange={(v) => set({ face_mode: v })} options={[["auto", "Automatycznie"], ["live", "Render na żywo"], ["pack", "Paczka ruchu"]]} />}
        </Row>
        <Row label="Klatki na sekundę">
          {(id) => <Select id={id} value={String(s.face_fps ?? "")} onChange={(v) => set({ face_fps: v ? Number(v) : null })} options={[["", `Z profilu (${plan.fps})`], ["15", "15"], ["20", "20"], ["25", "25"], ["30", "30"]]} />}
        </Row>
        <Row label="Rozdzielczość twarzy">
          {(id) => <Select id={id} value={String(s.face_size ?? "")} onChange={(v) => set({ face_size: v ? Number(v) : null })} options={[["", `Z profilu (${plan.size} px)`], ["256", "256 px"], ["384", "384 px"], ["512", "512 px"]]} />}
        </Row>
        {hw.directx12 && !plan.face_live && s.face_mode !== "pack" && (
          <p className="do"><button onClick={() => void call("retry_live_face")}>Sprawdź render na żywo jeszcze raz</button></p>
        )}
      </section>
      <section>
        <h2>Procesy</h2>
        <Row label="Priorytet">{(id) => <Select id={id} value={s.priority} onChange={(v) => set({ priority: v })} options={[["low", "Niski"], ["normal", "Zwykły"], ["high", "Podwyższony"]]} />}</Row>
        <Row label="Brak pamięci" hint="Co zrobić, gdy awatar przekroczy limit albo komputerowi kończy się RAM.">
          {(id) => <Select id={id} value={s.low_memory} onChange={(v) => set({ low_memory: v })} options={[["downgrade", "Przejdź na mniejszy model"], ["stop", "Wyłącz model językowy"], ["warn", "Tylko ostrzeż"]]} />}
        </Row>
      </section>
    </main>
  );
}

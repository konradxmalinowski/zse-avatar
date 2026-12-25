import { mb, ms, type Load, type Profile, type Settings, type Snapshot, type Tick } from "./api";
import type { Edit } from "./Options";
import { Group, Page, Range, Row, Select, Spark } from "./ui";

export type Reading = Load;

const PROFILES: [Profile, string, string][] = [
  ["auto", "Automatyczny", "Dobiera wszystko do tego komputera."],
  ["low", "Oszczędny", "Mały model, 20 klatek na sekundę, najwyżej połowa pamięci."],
  ["balanced", "Zrównoważony", "Średni model, zostawia zapas dla innych programów."],
  ["high", "Wysoki", "Największy model, który się zmieści, i twarz liczona na żywo."],
  ["custom", "Własny", "Limity ustawiasz sam."],
];

const pct = (v: number | null | undefined) => (v == null ? "brak odczytu" : `${Math.round(v)}%`);
const deg = (v: number | null | undefined) => (v == null ? "temperatura niedostępna" : `${Math.round(v)} °C`);

function Gauge({ name, sub, value, past, max }: { name: string; sub: string; value: string; past: (number | null)[]; max: number }) {
  return <div className="gauge"><div><b>{name}</b><span>{sub}</span></div><Spark values={past} max={max} /><output>{value}</output></div>;
}

/** The way from the end of a question to the first sound of the answer. */
function Timing({ tick }: { tick: Tick | null }) {
  const l = tick?.latency;
  const parts: [string, number | null | undefined][] = [["Rozpoznanie mowy", l?.asr_ms], ["Odpowiedź", l?.answer_ms], ["Synteza głosu", l?.tts_ms]];
  const known = parts.filter(([, v]) => v != null);
  return known.length === 0 ? <p className="hint">Zmierzę przy najbliższym pytaniu.</p> : (
    <>
      <div className="timing" aria-hidden>{known.map(([n, v]) => <i key={n} style={{ flexGrow: Math.max(v!, 1) }} />)}</div>
      <dl className="facts">
        {parts.map(([n, v]) => <div key={n}><dt>{n}</dt><dd>{ms(v)}</dd></div>)}
        <div><dt>Razem do pierwszego słowa</dt><dd>{ms(l?.total_ms)}</dd></div>
      </dl>
    </>
  );
}

export function Performance({ snap, set, tick, past }: Edit & { tick: Tick | null; past: Reading[] }) {
  const { settings: s, hw, plan } = snap as Snapshot;
  const l = tick?.load;
  const lim = (p: Partial<Settings["limits"]>) => set({ limits: { ...s.limits, ...p } });
  const ours = tick?.parts.reduce((a, p) => a + (p.ram_mb ?? 0), 0) ?? 0;
  const card = hw.gpus.find((g) => !g.integrated);
  const vram = Math.max(0, ...hw.gpus.filter((g) => !g.integrated).map((g) => g.vram_mb ?? 0));
  return (
    <Page title="Wydajność">
      <Group title="Teraz">
        <Gauge name="Procesor" sub={deg(l?.cpu_temp)} value={pct(l?.cpu_percent)} past={past.map((x) => x.cpu_percent)} max={100} />
        <Gauge name="Pamięć" sub={`Konrad ${mb(ours)}, limit ${mb(plan.ram_limit_mb)}`} value={l ? `${mb(l.ram_used_mb)} z ${mb(l.ram_total_mb)}` : "brak odczytu"} past={past.map((x) => x.ram_used_mb)} max={l?.ram_total_mb || 1} />
        {card || l?.gpu_percent != null ? <>
          <Gauge name="Karta graficzna" sub={deg(l?.gpu_temp)} value={pct(l?.gpu_percent)} past={past.map((x) => x.gpu_percent)} max={100} />
          <Gauge name="Pamięć karty" sub={card?.name ?? ""} value={l?.vram_used_mb == null ? "brak odczytu" : `${mb(l.vram_used_mb)} z ${mb(l.vram_total_mb)}`} past={past.map((x) => x.vram_used_mb)} max={l?.vram_total_mb || 1} />
        </> : <p className="hint">Ten komputer nie ma osobnej karty graficznej. Konrad jej nie potrzebuje.</p>}
        <p className="hint">Wykresy pokazują ostatnie dwie minuty. Obraz twarzy: {tick?.face ? `${Math.round(tick.face.fps)} klatek na sekundę` : "zatrzymany"}. Wolne na dysku: {mb(l?.disk_free_mb)}.</p>
      </Group>
      <Group title="Czas odpowiedzi"><Timing tick={tick} /></Group>
      <Group title="Profil">
        <div className="options" role="radiogroup" aria-label="Profil wydajności">
          {PROFILES.map(([v, n, d]) => (
            <label key={v}><input type="radio" name="profile" checked={s.profile === v} onChange={() => set({ profile: v })} /><b>{n}</b><span>{d}</span></label>
          ))}
        </div>
        <ul className="notes">{plan.notes.map((n) => <li key={n}>{n}</li>)}</ul>
      </Group>
      {s.profile === "custom" && (
        <Group title="Własne limity">
          <Row label="Pamięć RAM" hint="Dla wszystkich procesów Konrada razem.">
            {(id) => <Range id={id} value={s.limits.ram_mb ?? plan.ram_limit_mb} min={2048} max={Math.max(3072, hw.ram_mb - 1024)} step={256} show={mb} onChange={(v) => lim({ ram_mb: v })} />}
          </Row>
          {vram > 0 && <Row label="Pamięć karty">{(id) => <Range id={id} value={s.limits.vram_mb ?? vram} min={0} max={vram} step={256} show={mb} onChange={(v) => lim({ vram_mb: v })} />}</Row>}
          <Row label="Procesor" hint={hw.os.startsWith("Windows") ? "Limitu pilnuje Windows." : "Działa przez liczbę rdzeni, od następnego uruchomienia."}>
            {(id) => <Range id={id} value={s.limits.cpu_percent ?? 85} min={20} max={100} step={5} show={(v) => `${v}%`} onChange={(v) => lim({ cpu_percent: v })} />}
          </Row>
          <Row label="Wątki obliczeń">{(id) => <Range id={id} value={s.limits.threads ?? plan.asr_threads} min={1} max={hw.threads} step={1} show={String} onChange={(v) => lim({ threads: v })} />}</Row>
        </Group>
      )}
      <Group title="Zachowanie">
        <Row label="Priorytet procesów">{(id) => <Select id={id} value={s.priority} onChange={(v) => set({ priority: v })} options={[["low", "Niski"], ["normal", "Zwykły"], ["high", "Podwyższony"]]} />}</Row>
        <Row label="Gdy brakuje pamięci" hint="Po przekroczeniu limitu albo gdy komputerowi kończy się RAM.">
          {(id) => <Select id={id} value={s.low_memory} onChange={(v) => set({ low_memory: v })} options={[["downgrade", "Przejdź na mniejszy model"], ["stop", "Wyłącz model językowy"], ["warn", "Tylko ostrzeż"]]} />}
        </Row>
      </Group>
    </Page>
  );
}

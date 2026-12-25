import { useEffect, useId, useState, type ReactNode } from "react";
import { on } from "./api";

const PATHS = {
  gear: "M4 7h9M17 7h3M4 17h3M11 17h9M15 4.5v5M9 14.5v5",
  text: "M5 6h14M5 11h14M5 16h8",
  expand: "M9 4H4v5M15 4h5v5M9 20H4v-5M15 20h5v-5",
  shrink: "M4 9h5V4M20 9h-5V4M4 15h5v5M20 15h-5v5",
  hide: "M4 4l16 16M9.5 5.6A9 9 0 0 1 12 5.200c5 0 8 4.300 9 6.800a13 13 0 0 1-2.600 3.700M6.300 7.700A13 13 0 0 0 3 12c1 2.500 4 6.800 9 6.800a9 9 0 0 0 4-.9M10 10.200a2.700 2.700 0 0 0 3.800 3.800",
  back: "M14.500 6l-6 6 6 6",
  mic: "M12 4a2.500 2.500 0 0 0-2.500 2.500v5a2.500 2.500 0 0 0 5 0v-5A2.500 2.500 0 0 0 12 4zM6 11.500a6 6 0 0 0 12 0M12 17.500V20",
  check: "M5 12.500l4.500 4.500L19 7.500",
  close: "M6 6l12 12M18 6L6 18",
};
export function Icon({ name }: { name: keyof typeof PATHS }) {
  return <svg className="icon" viewBox="0 0 24 24" aria-hidden><path d={PATHS[name]} /></svg>;
}

/** Settings page: title, what it is about, content. */
export function Page({ title, lead, children }: { title: string; lead?: ReactNode; children: ReactNode }) {
  return <main className="page"><div className="column"><h1>{title}</h1>{lead && <p className="lead">{lead}</p>}{children}</div></main>;
}

export function Group({ title, children }: { title: string; children: ReactNode }) {
  return <section className="group"><h2>{title}</h2>{children}</section>;
}

/** One setting: name and explanation on the left, control on the right. */
export function Row({ label, hint, children }: { label: string; hint?: ReactNode; children: (id: string) => ReactNode }) {
  const id = useId();
  return (
    <div className="row">
      <div>
        <label htmlFor={id}>{label}</label>
        {hint && <p className="hint">{hint}</p>}
      </div>
      <div className="control">{children(id)}</div>
    </div>
  );
}

export function Select<T extends string>({ id, value, options, onChange }: { id: string; value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <span className="select">
      <select id={id} value={value} onChange={(e) => onChange(e.target.value as T)}>
        {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
      </select>
    </span>
  );
}

export function Switch({ id, on: value, onChange }: { id: string; on: boolean; onChange: (v: boolean) => void }) {
  return <input id={id} type="checkbox" role="switch" className="switch" checked={value} onChange={(e) => onChange(e.target.checked)} />;
}

/** A few choices, all visible. */
export function Choice<T extends string>({ id, label, value, options, onChange }: { id: string; label: string; value: T; options: [T, string][]; onChange: (v: T) => void }) {
  return (
    <span className="choice" role="radiogroup" aria-label={label} id={id}>
      {options.map(([v, l]) => (
        <label key={v}><input type="radio" name={id} checked={v === value} onChange={() => onChange(v)} /><span>{l}</span></label>
      ))}
    </span>
  );
}

export function Range({ id, value, min, max, step, show, onChange }:
  { id: string; value: number; min: number; max: number; step: number; show: (v: number) => string; onChange: (v: number) => void }) {
  const p = max > min ? (100 * (value - min)) / (max - min) : 0;
  return (
    <span className="range">
      <input id={id} type="range" min={min} max={max} step={step} value={value} style={{ "--p": `${p}%` } as React.CSSProperties} onChange={(e) => onChange(Number(e.target.value))} />
      <output htmlFor={id}>{show(value)}</output>
    </span>
  );
}

export function Progress({ done, total, label }: { done: number; total: number; label?: string }) {
  return <progress aria-label={label ?? "Postęp"} value={total ? done : undefined} max={total || 1} />;
}

/** Last two minutes of one reading, drawn on a fixed scale; gaps stay gaps. */
export function Spark({ values, max }: { values: (number | null)[]; max: number }) {
  const n = 60, w = 240, h = 32;
  const at = values.slice(-n).map((v, i, a) => [w - (a.length - 1 - i) * (w / (n - 1)), v == null ? null : h - 1 - (h - 2) * Math.min(1, v / max)] as const);
  let d = "", first: number | null = null, last = 0;
  for (const [x, y] of at) {
    if (y == null) continue;
    d += `${d ? "L" : "M"}${x.toFixed(1)} ${y.toFixed(1)}`;
    first ??= x;
    last = x;
  }
  return (
    <svg className="spark" viewBox={`0 0 ${w} ${h}`} preserveAspectRatio="none" aria-hidden>
      <path className="floor" d={`M0 ${h - 0.5}H${w}`} />
      {first != null && <><path className="under" d={`${d}L${last} ${h}L${first} ${h}Z`} /><path className="line" d={d} /></>}
    </svg>
  );
}

/** What the microphone hears right now. */
export function Wave({ bars = 32 }: { bars?: number }) {
  const [heard, setHeard] = useState<number[]>([]);
  useEffect(() => on<number>("level", (v) => setHeard((h) => (v === 0 && h.every((x) => x === 0) && h.length === bars ? h : [...h, v].slice(-bars)))), [bars]);
  return (
    <span className="wave" aria-hidden>
      {Array.from({ length: bars }, (_, i) => <i key={i} style={{ transform: `scaleY(${Math.min(1, 0.08 + (heard[heard.length - bars + i] ?? 0) * 7)})` }} />)}
    </span>
  );
}

import { useId, type ReactNode } from "react";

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
    <select id={id} value={value} onChange={(e) => onChange(e.target.value as T)}>
      {options.map(([v, l]) => <option key={v} value={v}>{l}</option>)}
    </select>
  );
}

export function Range({ id, value, min, max, step, show, onChange }:
  { id: string; value: number; min: number; max: number; step: number; show: (v: number) => string; onChange: (v: number) => void }) {
  return (
    <span className="range">
      <input id={id} type="range" min={min} max={max} step={step} value={value} onChange={(e) => onChange(Number(e.target.value))} />
      <output htmlFor={id}>{show(value)}</output>
    </span>
  );
}

export function Meter({ value, max, warn = 0.9 }: { value: number | null; max: number; warn?: number }) {
  if (value == null) return <span className="meter none" />;
  const p = Math.min(1, Math.max(0, value / max));
  return <span className={p > warn ? "meter hot" : "meter"}><i style={{ width: `${p * 100}%` }} /></span>;
}

export function Progress({ done, total }: { done: number; total: number }) {
  return <progress value={total ? done : undefined} max={total || 1} />;
}

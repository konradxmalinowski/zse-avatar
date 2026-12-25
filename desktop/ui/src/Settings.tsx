import { useEffect, type ReactNode } from "react";
import type { Install, Settings as Values, Snapshot, Tick } from "./api";
import { Knowledge, Models } from "./Library";
import type { Look } from "./look";
import { Appearance, AvatarPage, General, Privacy, Voice } from "./Options";
import { Performance, type Reading } from "./Performance";
import { About, Diagnostics } from "./Service";
import { Icon } from "./ui";

export const PAGES = ["Ogólne", "Awatar", "Głos", "Modele AI", "Wydajność", "Wygląd", "Baza wiedzy", "Prywatność", "Diagnostyka", "O programie"] as const;
export type PageName = (typeof PAGES)[number];

export function Settings({ page, go, back, snap, tick, past, install, update, look, setLook, save, refresh, tell, kiosk }: {
  page: PageName; go: (p: PageName) => void; back: () => void; snap: Snapshot; tick: Tick | null; past: Reading[]; install: Install | null; update: string | null;
  look: Look; setLook: (p: Partial<Look>) => void; save: (s: Values) => void; refresh: () => Promise<void>; tell: (t: string) => void; kiosk: () => void;
}) {
  useEffect(() => {
    const k = (e: KeyboardEvent) => { if (e.key === "Escape" && !(e.target as HTMLElement).closest?.("input, textarea, select")) back(); };
    window.addEventListener("keydown", k);
    return () => window.removeEventListener("keydown", k);
  }, [back]);
  const set = (p: Partial<Values>) => save({ ...snap.settings, ...p });
  const views: Record<PageName, () => ReactNode> = {
    "Ogólne": () => <General snap={snap} set={set} kiosk={kiosk} />,
    "Awatar": () => <AvatarPage snap={snap} set={set} />,
    "Głos": () => <Voice snap={snap} set={set} tick={tick} />,
    "Modele AI": () => <Models snap={snap} set={set} install={install} refresh={refresh} tell={tell} />,
    "Wydajność": () => <Performance snap={snap} set={set} tick={tick} past={past} />,
    "Wygląd": () => <Appearance look={look} set={setLook} />,
    "Baza wiedzy": () => <Knowledge snap={snap} refresh={refresh} tell={tell} />,
    "Prywatność": () => <Privacy snap={snap} set={set} />,
    "Diagnostyka": () => <Diagnostics snap={snap} tick={tick} refresh={refresh} tell={tell} />,
    "O programie": () => <About snap={snap} set={set} install={install} tell={tell} />,
  };
  return (
    <div className="settings">
      <nav aria-label="Ustawienia">
        <button className="back" onClick={back}><Icon name="back" />Rozmowa</button>
        {PAGES.map((p) => (
          <button key={p} aria-current={p === page ? "page" : undefined} onClick={() => go(p)}>
            {p}
            {p === "O programie" && update && <i>{update}</i>}
            {p === "Diagnostyka" && tick?.parts.some((x) => x.state === "failed") && <i className="bad">błąd</i>}
          </button>
        ))}
      </nav>
      <div className="content" key={page}>{views[page]()}</div>
    </div>
  );
}

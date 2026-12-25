// How the window looks. Kept by the window itself: the engine has no use for it.
import { getCurrentWindow } from "@tauri-apps/api/window";
import { useCallback, useState } from "react";

export interface Look {
  theme: "system" | "light" | "dark";
  size: "normal" | "large";
  /** Answer written over the picture. */
  captions: boolean;
  /** Whole conversation next to the avatar. */
  transcript: boolean;
  /** Toolbar disappears when the mouse rests. */
  autohide: boolean;
}
const KEY = "look";
const DEFAULT: Look = { theme: "system", size: "normal", captions: true, transcript: false, autohide: true };

export function readLook(): Look {
  try { return { ...DEFAULT, ...(JSON.parse(localStorage.getItem(KEY) ?? "{}") as Partial<Look>) }; } catch { return DEFAULT; }
}

export function applyLook(l: Look) {
  const root = document.documentElement.dataset;
  root.theme = l.theme;
  root.size = l.size;
  // The title bar belongs to the system and has to be told separately.
  void (async () => getCurrentWindow().setTheme(l.theme === "system" ? null : l.theme))().catch(() => undefined);
}

export function useLook(): [Look, (p: Partial<Look>) => void] {
  const [look, set] = useState(readLook);
  const change = useCallback((p: Partial<Look>) => set((old) => {
    const l = { ...old, ...p };
    try { localStorage.setItem(KEY, JSON.stringify(l)); } catch { /* the choice lasts until the window closes */ }
    applyLook(l);
    return l;
  }), []);
  return [look, change];
}

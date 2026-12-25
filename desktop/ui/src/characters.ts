import type { CSSProperties } from "react";

/** `box`: place of the moving head on the portrait. `headroom`: empty pixels above the head. */
type Info = { box: [number, number, number]; headroom?: number };
const info = import.meta.glob<Info>("../../../assets/characters/*/character.json", { eager: true, import: "default" });
const photos = import.meta.glob<string>("../../../assets/characters/*/portrait.jpg", { eager: true, import: "default", query: "?url" });
const scenes = import.meta.glob<string>("../../../assets/characters/*/wide.jpg", { eager: true, import: "default", query: "?url" });

export const CHARACTERS: [string, string, string][] = [
  ["android", "Android", "Ludzka twarz, pancerz robota"], ["konrad", "Uczeń", "Marynarka szkolna"],
];

const W = 832, H = 1064, WIDE = 3 * W; // tools/characters/widen.py
const pc = (v: number, of: number) => `${(100 * v) / of}%`;
const of = (c: string) => `../../../assets/characters/${c}`;
const at = (id: string) => of(info[`${of(id)}/character.json`] ? id : CHARACTERS[0]![0]);

export const portrait = (id: string) => photos[`${at(id)}/portrait.jpg`]!;

/** Scene of a character and the place of the moving head on it. */
export function character(id: string): { scene: string; shift: CSSProperties; head: CSSProperties } {
  const { box: [x, y, size], headroom = 0 } = info[`${at(id)}/character.json`]!;
  return {
    scene: scenes[`${at(id)}/wide.jpg`]!,
    shift: { top: headroom ? "-4%" : 0 },
    head: { left: pc(x + W, WIDE), top: pc(y, H), width: pc(size, WIDE), height: pc(size, H) },
  };
}

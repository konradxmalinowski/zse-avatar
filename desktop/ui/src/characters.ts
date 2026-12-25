import type { CSSProperties } from "react";

/** `headroom`: empty pixels above the head that the window may cut off to show more of the body. */
type Info = { box: [number, number, number]; headroom?: number };
const info = import.meta.glob<Info>("../../../assets/characters/*/character.json", { eager: true, import: "default" });
const photos = import.meta.glob<string>("../../../assets/characters/*/portrait.jpg", { eager: true, import: "default", query: "?url" });

export const CHARACTERS: [string, string][] = [["android", "Android: ludzka twarz, pancerz robota"], ["konrad", "Uczeń w marynarce"]];

const pc = (v: number, of: number) => `${(100 * v) / of}%`;

/** Photo of a character and the place of the moving head on it. */
export function character(id: string): { photo: string; frame: CSSProperties; head: CSSProperties } {
  const of = (c: string) => `../../../assets/characters/${c}`;
  const at = of(info[`${of(id)}/character.json`] ? id : CHARACTERS[0]![0]);
  const { box: [x, y, size], headroom = 0 } = info[`${at}/character.json`]!;
  return { photo: photos[`${at}/portrait.jpg`]!, frame: { marginTop: pc(-headroom, 832) }, head: { left: pc(x, 832), top: pc(y, 1064), width: pc(size, 832), height: pc(size, 1064) } };
}

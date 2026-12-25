import type { CSSProperties } from "react";

type Info = { box: [number, number, number] };
const info = import.meta.glob<Info>("../../../assets/characters/*/character.json", { eager: true, import: "default" });
const photos = import.meta.glob<string>("../../../assets/characters/*/portrait.jpg", { eager: true, import: "default", query: "?url" });

export const CHARACTERS: [string, string][] = [["android", "Android: ludzka twarz, pancerz robota"], ["konrad", "Uczeń w marynarce"]];

const pc = (v: number, of: number) => `${(100 * v) / of}%`;

/** Photo of a character and the place of the moving head on it. */
export function character(id: string): { photo: string; head: CSSProperties } {
  const of = (c: string) => `../../../assets/characters/${c}`;
  const at = of(info[`${of(id)}/character.json`] ? id : CHARACTERS[0]![0]);
  const [x, y, size] = info[`${at}/character.json`]!.box;
  return { photo: photos[`${at}/portrait.jpg`]!, head: { left: pc(x, 832), top: pc(y, 1064), width: pc(size, 832), height: pc(size, 1064) } };
}

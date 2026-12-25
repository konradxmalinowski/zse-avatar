import { useEffect, useState } from "react";
import { call, type Devices, type Settings, type Snapshot, type Stats, type Tick } from "./api";
import { CHARACTERS, portrait } from "./characters";
import type { Look } from "./look";
import { Choice, Group, Page, Range, Row, Select, Switch, Wave } from "./ui";

export interface Edit { snap: Snapshot; set: (p: Partial<Settings>) => void }

export function General({ snap, set, kiosk }: Edit & { kiosk: () => void }) {
  const s = snap.settings;
  return (
    <Page title="Ogólne">
      <Group title="Rozmowa">
        <Row label="Sposób mówienia" hint="W gwarze przycisk jest pewniejszy, bo Konrad nie reaguje na rozmowy obok.">
          {(id) => <Choice id={id} label="Sposób mówienia" value={s.talk_mode} onChange={(v) => set({ talk_mode: v })} options={[["ptt", "Z przyciskiem"], ["auto", "Swobodnie"]]} />}
        </Row>
        <Row label="Nowa rozmowa" hint="Po takiej ciszy ekran wraca do początku, a Konrad zapomina poprzednie pytania.">
          {(id) => <Select id={id} value={String(s.reset_after_s)} onChange={(v) => set({ reset_after_s: Number(v) })}
            options={[["60", "Po minucie"], ["120", "Po 2 minutach"], ["300", "Po 5 minutach"], ["0", "Nigdy"]]} />}
        </Row>
      </Group>
      <Group title="Stoisko">
        <Row label="Zapraszanie przechodzących" hint="Konrad odzywa się sam, gdy nikt nie rozmawia.">
          {(id) => <Select id={id} value={String(s.invite_every_s)} onChange={(v) => set({ invite_every_s: Number(v) })}
            options={[["0", "Wyłączone"], ["60", "Co minutę"], ["90", "Co półtorej minuty"], ["180", "Co 3 minuty"]]} />}
        </Row>
        <Row label="Pełny ekran" hint="Zostaje sam awatar i przycisk rozmowy. Wyjście: F11.">
          {(id) => <button id={id} onClick={kiosk}>Włącz</button>}
        </Row>
      </Group>
    </Page>
  );
}

export function AvatarPage({ snap, set }: Edit) {
  const { settings: s, plan, hw } = snap;
  return (
    <Page title="Awatar">
      <Group title="Postać">
        <div className="people" role="radiogroup" aria-label="Postać">
          {CHARACTERS.map(([id, name, about]) => (
            <label key={id}>
              <input type="radio" name="character" checked={s.character === id} onChange={() => set({ character: id })} />
              <img src={portrait(id)} alt="" draggable={false} />
              <b>{name}</b><span>{about}</span>
            </label>
          ))}
        </div>
      </Group>
      <Group title="Obraz">
        <Row label="Rysowanie twarzy" hint="Na żywo liczy każdą klatkę na karcie graficznej. Paczka ruchu odtwarza obrazy policzone wcześniej i działa na każdym komputerze.">
          {(id) => <Select id={id} value={s.face_mode} onChange={(v) => set({ face_mode: v })} options={[["auto", "Automatycznie"], ["live", "Na żywo"], ["pack", "Paczka ruchu"]]} />}
        </Row>
        <Row label="Płynność">
          {(id) => <Select id={id} value={String(s.face_fps ?? "")} onChange={(v) => set({ face_fps: v ? Number(v) : null })}
            options={[["", `Z profilu, ${plan.fps} kl./s`], ["15", "15 kl./s"], ["20", "20 kl./s"], ["25", "25 kl./s"], ["30", "30 kl./s"]]} />}
        </Row>
        <Row label="Szczegółowość">
          {(id) => <Select id={id} value={String(s.face_size ?? "")} onChange={(v) => set({ face_size: v ? Number(v) : null })}
            options={[["", `Z profilu, ${plan.size} px`], ["256", "Niska, 256 px"], ["384", "Średnia, 384 px"], ["512", "Pełna, 512 px"]]} />}
        </Row>
        {hw.directx12 && !plan.face_live && s.face_mode !== "pack" && (
          <Row label="Karta graficzna" hint="Program uznał, że karta nie nadąża z rysowaniem na żywo.">
            {(id) => <button id={id} onClick={() => void call("retry_live_face")}>Sprawdź jeszcze raz</button>}
          </Row>
        )}
      </Group>
    </Page>
  );
}

export function Voice({ snap, set, tick }: Edit & { tick: Tick | null }) {
  const s = snap.settings;
  const [dev, setDev] = useState<Devices | null>(null);
  useEffect(() => void call<Devices>("devices").then(setDev), []);
  const list = (names: string[] | undefined, def: string | null | undefined, cur: string | null): [string, string][] => [
    ["", def ? `Domyślny: ${def}` : "Domyślny systemu"],
    ...(names ?? []).map((n): [string, string] => [n, n]),
    ...(cur && names && !names.includes(cur) ? [[cur, `${cur} (niepodłączony)`] as [string, string]] : []),
  ];
  return (
    <Page title="Głos">
      <Group title="Słuchanie">
        <Row label="Mikrofon">{(id) => <Select id={id} value={s.microphone ?? ""} options={list(dev?.inputs, dev?.default_input, s.microphone)} onChange={(v) => set({ microphone: v || null })} />}</Row>
        <Row label="Poziom" hint={tick?.mic_error ?? "Powiedz coś. Jeśli linie stoją w miejscu, wybierz inny mikrofon."}>{() => <Wave bars={44} />}</Row>
      </Group>
      <Group title="Mówienie">
        <Row label="Głos">
          {(id) => <Select id={id} value={s.voice} onChange={(v) => set({ voice: v })}
            options={snap.catalog.filter((c) => c.kind === "voice").map((v) => [v.id, `${v.description.replace(/\.$/, "")}${v.installed ? "" : " (niepobrany)"}`])} />}
        </Row>
        <Row label="Tempo">{(id) => <Range id={id} value={s.speech_speed} min={0.7} max={1.4} step={0.05} show={(v) => `${v.toFixed(2).replace(".", ",")}×`} onChange={(v) => set({ speech_speed: v })} />}</Row>
        <Row label="Głośniki" hint={tick?.speaker_error}>{(id) => <Select id={id} value={s.speaker ?? ""} options={list(dev?.outputs, dev?.default_output, s.speaker)} onChange={(v) => set({ speaker: v || null })} />}</Row>
        <Row label="Głośność">{(id) => <Range id={id} value={s.volume} min={0} max={1} step={0.05} show={(v) => `${Math.round(v * 100)}%`} onChange={(v) => set({ volume: v })} />}</Row>
        <Row label="Próba" hint="Konrad powie swoje powitanie.">{(id) => <button id={id} disabled={!snap.running} onClick={() => void call("greet")}>Odtwórz powitanie</button>}</Row>
      </Group>
    </Page>
  );
}

export function Appearance({ look, set }: { look: Look; set: (p: Partial<Look>) => void }) {
  return (
    <Page title="Wygląd">
      <Group title="Okno">
        <Row label="Motyw">
          {(id) => <Choice id={id} label="Motyw" value={look.theme} onChange={(v) => set({ theme: v })} options={[["system", "Jak system"], ["light", "Jasny"], ["dark", "Ciemny"]]} />}
        </Row>
        <Row label="Wielkość tekstu">
          {(id) => <Choice id={id} label="Wielkość tekstu" value={look.size} onChange={(v) => set({ size: v })} options={[["normal", "Zwykła"], ["large", "Większa"]]} />}
        </Row>
      </Group>
      <Group title="Rozmowa">
        <Row label="Napisy" hint="Pytanie i odpowiedź pod awatarem.">{(id) => <Switch id={id} on={look.captions} onChange={(v) => set({ captions: v })} />}</Row>
        <Row label="Zapis rozmowy" hint="Cała rozmowa w kolumnie obok awatara, zamiast napisów.">{(id) => <Switch id={id} on={look.transcript} onChange={(v) => set({ transcript: v })} />}</Row>
        <Row label="Chowaj pasek narzędzi" hint="Znika po trzech sekundach bez ruchu myszą. F9 chowa cały interfejs.">{(id) => <Switch id={id} on={look.autohide} onChange={(v) => set({ autohide: v })} />}</Row>
      </Group>
    </Page>
  );
}

export function Privacy({ snap, set }: Edit) {
  const [stats, setStats] = useState<Stats | null>(null);
  const load = () => call<Stats>("stats").then(setStats);
  useEffect(() => void load(), []);
  const n = (k: string) => [stats?.today[k] ?? 0, stats?.total[k] ?? 0];
  const sum = (p: string) => [stats?.today, stats?.total].map((d) => Object.entries(d ?? {}).filter(([k]) => k.startsWith(p)).reduce((a, [, v]) => a + v, 0));
  const top = Object.entries(stats?.total ?? {}).filter(([k]) => k.startsWith("faq:")).sort((a, b) => b[1] - a[1]).slice(0, 5);
  const rows: [string, number[]][] = [["Rozmowy", n("conversations")], ["Pytania głosem", n("questions_voice")], ["Pytania pisane", n("questions_text")], ["Gotowe odpowiedzi", sum("faq:")],
    ["Odpowiedzi modelu", n("answers_llm")], ["Brak informacji", n("refusals")], ["Tematy zablokowane", sum("blocked:")], ["Nie usłyszano", n("not_heard")]];
  return (
    <Page title="Prywatność" lead="Rozmowa zostaje na tym komputerze. Program łączy się z internetem tylko po modele i nowe wersje.">
      <Group title="Dziennik">
        <Row label="Zapisuj treść pytań" hint="Wyłączone: w dzienniku jest tylko długość pytania. Włączaj na czas szukania błędu.">
          {(id) => <Switch id={id} on={snap.settings.log_text} onChange={(v) => set({ log_text: v })} />}
        </Row>
      </Group>
      <Group title="Statystyki stoiska">
        <p className="hint">Same liczniki, nigdy treść pytań.</p>
        <table className="stats">
          <thead><tr><td /><th>Dziś</th><th>Łącznie</th></tr></thead>
          <tbody>{rows.map(([l, v]) => <tr key={l}><th>{l}</th><td>{v[0]}</td><td>{v[1]}</td></tr>)}</tbody>
        </table>
        {top.length > 0 && <p className="hint">Najczęstsze tematy: {top.map(([k, v]) => `${k.slice(4)} (${v})`).join(", ")}</p>}
        <p className="do"><button onClick={() => void call("stats_clear").then(load)}>Wyzeruj liczniki</button></p>
      </Group>
    </Page>
  );
}

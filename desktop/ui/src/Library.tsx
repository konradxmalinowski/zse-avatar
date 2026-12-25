import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { bytes, call, type Faq, type Install, type Item, type Probe, type Snapshot } from "./api";
import type { Edit } from "./Options";
import { Group, Page, Progress, Row, Select } from "./ui";

const KINDS: [Item["kind"][], string][] = [
  [["llm", "runtime"], "Odpowiadanie na pytania"], [["asr", "vad"], "Rozpoznawanie mowy"], [["voice"], "Głosy"], [["face"], "Twarz na żywo"],
];

export function Models({ snap, set, install, refresh, tell }: Edit & { install: Install | null; refresh: () => Promise<void>; tell: (t: string) => void }) {
  const s = snap.settings;
  const [busy, setBusy] = useState<string | null>(null);
  const get = async (i: Item) => {
    setBusy(i.id);
    const extra = i.kind === "llm" && !snap.catalog.find((c) => c.id === "runtime-llm")?.installed ? ["runtime-llm"] : [];
    try { await call("install", { ids: [...extra, i.id] }); } catch (e) { tell(String(e)); }
    setBusy(null);
    await refresh();
  };
  const drop = async (i: Item) => {
    try { await call("remove_model", { id: i.id }); } catch (e) { tell(String(e)); }
    await refresh();
  };
  const used = snap.catalog.reduce((a, i) => a + i.bytes_on_disk + i.partial_bytes, 0);
  const llms = snap.catalog.filter((c) => c.kind === "llm");
  return (
    <Page title="Modele AI" lead={`Zajmują ${bytes(used)}. Pobrane działają bez internetu.`}>
      <Group title="Model językowy">
        <Row label="Używany model" hint="Odpowiada na pytania, na które szkoła nie przygotowała gotowej odpowiedzi.">
          {(id) => <Select id={id} value={s.llm ?? ""} onChange={(v) => set({ llm: v || null })}
            options={[["", "Dobrany do komputera"], ...llms.map((l): [string, string] => [l.id, `${l.name}${l.installed ? "" : " (niepobrany)"}`]), ["none", "Wyłączony"]]} />}
        </Row>
        <Row label="Zwalnianie pamięci" hint="Po takim czasie bez rozmowy model opuszcza pamięć. Wraca przy następnym pytaniu.">
          {(id) => <Select id={id} value={String(s.unload_after_min)} onChange={(v) => set({ unload_after_min: Number(v) })}
            options={[["5", "Po 5 minutach"], ["20", "Po 20 minutach"], ["60", "Po godzinie"], ["0", "Nigdy"]]} />}
        </Row>
      </Group>
      {KINDS.map(([kinds, title]) => {
        const items = snap.catalog.filter((c) => kinds.includes(c.kind));
        return items.length > 0 && (
          <Group key={title} title={title}>
            {items.map((i) => {
              const now = busy !== null && install?.id === i.id;
              return (
                <div className="model" key={i.id}>
                  <div><b>{i.name}</b><span>{i.description} Licencja {i.license}, wersja {i.version}.</span></div>
                  <span className="size">{now ? `${bytes(install.done)} z ${bytes(install.total)}` : bytes(i.installed ? i.bytes_on_disk : i.download_bytes)}</span>
                  <div className="act">
                    {now ? <button onClick={() => void call("cancel_install")}>Wstrzymaj</button>
                      : i.installed && !i.outdated ? (i.required ? <span className="hint">Potrzebny</span> : <button className="quiet" onClick={() => void drop(i)} disabled={busy !== null}>Usuń</button>)
                      : <button disabled={busy !== null} onClick={() => void get(i)}>{i.outdated ? "Zaktualizuj" : i.partial_bytes ? "Wznów" : "Pobierz"}</button>}
                  </div>
                  {now && <Progress done={install.done} total={install.total} label={i.name} />}
                </div>
              );
            })}
          </Group>
        );
      })}
      <Group title="Foldery na dysku">
        {snap.folders.map(([n, p], i) => <Row key={n} label={n} hint={<span className="path">{p}</span>}>{(id) => <button id={id} onClick={() => void call("open_folder", { index: i })}>Otwórz</button>}</Row>)}
      </Group>
    </Page>
  );
}

export function Knowledge({ snap, refresh, tell }: { snap: Snapshot; refresh: () => Promise<void>; tell: (t: string) => void }) {
  const [faq, setFaq] = useState<Faq[]>([]);
  const [find, setFind] = useState("");
  const [edit, setEdit] = useState<Faq | null>(null);
  const [q, setQ] = useState("");
  const [probe, setProbe] = useState<Probe | null>(null);
  const load = async () => { setFaq(await call<Faq[]>("faq")); await refresh(); };
  useEffect(() => void load(), []);
  const run = async (f: () => Promise<unknown>) => { try { await f(); } catch (e) { tell(String(e)); } await load(); };

  const add = () => run(async () => {
    const p = await open({ multiple: true, filters: [{ name: "Dokumenty", extensions: ["pdf", "docx", "odt", "txt", "md"] }] });
    if (!p) return;
    const bad = await call<string[]>("kb_add", { paths: Array.isArray(p) ? p : [p] });
    if (bad.length) tell(bad.join(" "));
  });
  const shown = faq.filter((e) => `${e.key} ${e.questions.join(" ")} ${e.answer}`.toLowerCase().includes(find.toLowerCase()));
  return (
    <Page title="Baza wiedzy" lead={`${snap.kb.faq} sprawdzonych odpowiedzi i ${snap.kb.chunks} fragmentów ze strony i dokumentów szkoły.`}>
      <Group title="Sprawdź pytanie">
        <form className="inline" onSubmit={(e) => { e.preventDefault(); if (q.trim()) void call<Probe>("kb_test", { question: q }).then(setProbe); }}>
          <input value={q} onChange={(e) => setQ(e.target.value)} placeholder="Na przykład: ile trwa nauka?" aria-label="Pytanie do sprawdzenia" />
          <button>Sprawdź</button>
        </form>
        {probe && (
          <div className="probe">
            {probe.blocked ? <p>Temat zablokowany. Pytanie nie trafi do modelu językowego.</p>
              : probe.ready && probe.entry ? <p>Gotowa odpowiedź „{probe.entry.key}”, zgodność {Math.round(probe.score * 100)}%: {probe.entry.answer}</p>
              : <>
                  <p>Odpowie model językowy{probe.passages.length ? " na podstawie:" : ", bo baza nie ma pasujących fragmentów."}</p>
                  <ul>{probe.passages.map((p) => <li key={p}>{p}</li>)}</ul>
                </>}
          </div>
        )}
      </Group>
      <Group title="Własne dokumenty">
        {snap.kb.docs.length === 0 && <p className="hint">Dodaj regulamin, plan dnia otwartego albo ofertę. Konrad zacznie z nich korzystać od razu. Listy osób są pomijane.</p>}
        {snap.kb.docs.map((d) => (
          <Row key={d.name} label={d.name} hint={d.error ?? `${d.chunks} fragmentów, ${bytes(d.bytes)}`}>
            {(id) => <button id={id} className="quiet" onClick={() => void run(() => call("kb_remove", { name: d.name }))}>Usuń</button>}
          </Row>
        ))}
        <p className="do"><button onClick={() => void add()}>Dodaj dokumenty</button><button className="quiet" onClick={() => void run(() => call("kb_reload"))}>Odśwież indeks</button></p>
      </Group>
      <Group title="Sprawdzone odpowiedzi">
        {edit ? (
          <form className="editor" onSubmit={(e) => { e.preventDefault(); void run(async () => { await call("faq_save", { entry: edit }); setEdit(null); }); }}>
            <label>Pytania, każde w osobnym wierszu
              <textarea rows={5} value={edit.questions.join("\n")} onChange={(e) => setEdit({ ...edit, questions: e.target.value.split("\n") })} />
            </label>
            <label>Odpowiedź, czytana na głos
              <textarea rows={5} value={edit.answer} onChange={(e) => setEdit({ ...edit, answer: e.target.value })} />
            </label>
            <p className="do"><button className="main">Zapisz odpowiedź</button><button type="button" className="quiet" onClick={() => setEdit(null)}>Anuluj</button></p>
          </form>
        ) : (
          <>
            <p className="inline">
              <input value={find} onChange={(e) => setFind(e.target.value)} placeholder="Szukaj" aria-label="Szukaj w odpowiedziach" />
              <button onClick={() => setEdit({ key: "", questions: [""], answer: "", own: true })}>Dodaj odpowiedź</button>
            </p>
            {shown.map((e) => (
              <details key={e.key}>
                <summary>{e.questions[0]}{e.own && <i>własna</i>}</summary>
                <p>{e.answer}</p>
                <p className="hint">Inne pytania: {e.questions.slice(1).join(" ") || "brak"}</p>
                <p className="do">
                  <button onClick={() => setEdit(e)}>Zmień</button>
                  {e.own && <button className="quiet" onClick={() => void run(() => call("faq_delete", { key: e.key }))}>Usuń własną wersję</button>}
                </p>
              </details>
            ))}
          </>
        )}
      </Group>
    </Page>
  );
}


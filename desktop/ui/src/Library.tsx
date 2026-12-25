import { open } from "@tauri-apps/plugin-dialog";
import { useEffect, useState } from "react";
import { bytes, call, type Faq, type Install, type Item, type Probe, type Snapshot } from "./api";
import { Progress } from "./ui";

const KINDS: [Item["kind"][], string][] = [
  [["asr", "vad"], "Rozpoznawanie mowy"], [["voice"], "Głosy"], [["llm", "runtime"], "Model językowy"], [["face"], "Twarz"],
];

export function Models({ snap, install, refresh, tell }: { snap: Snapshot; install: Install | null; refresh: () => Promise<void>; tell: (t: string) => void }) {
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
  const used = snap.catalog.reduce((s, i) => s + i.bytes_on_disk + i.partial_bytes, 0);
  return (
    <main className="page">
      <h1>Modele</h1>
      <p className="lead">Zajmują {bytes(used)}. Program działa bez internetu, gdy są już pobrane.</p>
      {KINDS.map(([kinds, title]) => {
        const items = snap.catalog.filter((c) => kinds.includes(c.kind));
        return items.length > 0 && (
          <section key={title}>
            <h2>{title}</h2>
            <table className="models">
              <tbody>
                {items.map((i) => {
                  const now = busy !== null && install?.id === i.id;
                  return (
                    <tr key={i.id}>
                      <th><b>{i.name}</b><span>{i.description}</span></th>
                      <td><span>{i.version}</span><span>{i.license}</span></td>
                      <td>{i.installed ? bytes(i.bytes_on_disk) : bytes(i.download_bytes)}</td>
                      <td className="act">
                        {now ? <><Progress done={install.done} total={install.total} /><button onClick={() => void call("cancel_install")}>Wstrzymaj</button></>
                          : i.installed && !i.outdated ? <button onClick={() => void drop(i)} disabled={busy !== null || i.required}>Usuń</button>
                          : <button className="main" disabled={busy !== null} onClick={() => void get(i)}>{i.outdated ? "Zaktualizuj" : i.partial_bytes ? "Wznów" : "Pobierz"}</button>}
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </section>
        );
      })}
      <section>
        <h2>Miejsce na dysku</h2>
        <table>
          <tbody>
            {snap.folders.map(([n, p], i) => (
              <tr key={n}><th>{n}</th><td className="path">{p}</td><td className="act"><button onClick={() => void call("open_folder", { index: i })}>Otwórz</button></td></tr>
            ))}
          </tbody>
        </table>
      </section>
    </main>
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
    <main className="page">
      <h1>Baza wiedzy</h1>
      <p className="lead">{snap.kb.faq} sprawdzonych odpowiedzi i {snap.kb.chunks} fragmentów ze strony i dokumentów szkoły. Indeks zbudowany w {snap.kb.built_ms} ms.</p>
      <section>
        <h2>Sprawdź pytanie</h2>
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
      </section>
      <section>
        <h2>Własne dokumenty</h2>
        {snap.kb.docs.length === 0 && <p>Dodaj regulamin, plan dnia otwartego albo ofertę. Awatar zacznie z nich korzystać od razu. Listy osób są pomijane.</p>}
        <table>
          <tbody>
            {snap.kb.docs.map((d) => (
              <tr key={d.name}>
                <th>{d.name}</th><td>{d.error ?? `${d.chunks} fragmentów, ${bytes(d.bytes)}`}</td>
                <td className="act"><button onClick={() => void run(() => call("kb_remove", { name: d.name }))}>Usuń</button></td>
              </tr>
            ))}
          </tbody>
        </table>
        <p className="do"><button className="main" onClick={() => void add()}>Dodaj dokumenty</button><button onClick={() => void run(() => call("kb_reload"))}>Odśwież indeks</button></p>
      </section>
      <section>
        <h2>Sprawdzone odpowiedzi</h2>
        {edit ? (
          <form className="editor" onSubmit={(e) => { e.preventDefault(); void run(async () => { await call("faq_save", { entry: edit }); setEdit(null); }); }}>
            <label>Pytania, każde w osobnym wierszu
              <textarea rows={5} value={edit.questions.join("\n")} onChange={(e) => setEdit({ ...edit, questions: e.target.value.split("\n") })} />
            </label>
            <label>Odpowiedź, czytana na głos
              <textarea rows={5} value={edit.answer} onChange={(e) => setEdit({ ...edit, answer: e.target.value })} />
            </label>
            <p className="do"><button className="main">Zapisz odpowiedź</button><button type="button" onClick={() => setEdit(null)}>Anuluj</button></p>
          </form>
        ) : (
          <>
            <p className="do">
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
                  {e.own && <button onClick={() => void run(() => call("faq_delete", { key: e.key }))}>Usuń własną wersję</button>}
                </p>
              </details>
            ))}
          </>
        )}
      </section>
    </main>
  );
}


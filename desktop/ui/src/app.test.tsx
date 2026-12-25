import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import type { EngineEvent, Snapshot } from "./api";

// The Rust side, reduced to what the interface asks for.
const calls: [string, Record<string, unknown> | undefined][] = [];
const listeners = new Map<string, (e: { payload: unknown }) => void>();
let snap: Snapshot;
let fail: Record<string, string> = {};

vi.mock("@tauri-apps/api/core", () => ({
  invoke: (cmd: string, args?: Record<string, unknown>) => {
    calls.push([cmd, args]);
    if (fail[cmd]) return Promise.reject(fail[cmd]);
    if (cmd === "save_settings") snap = { ...snap, settings: args!.settings as Snapshot["settings"] };
    const answers: Record<string, unknown> = {
      snapshot: snap, messages: [], devices: { inputs: ["Mikrofon USB"], outputs: [], default_input: null, default_output: null },
      updates: { current: "2.0.0", package: "nsis", releases: [{ version: "2.1.0", notes: "Nowości", date: "2027-01-02", newer: true, installable: true, bytes: 9e7 }], stored: ["1.9.0"], outcome: null, error: null },
      faq: [{ key: "staszic", questions: ["Kim był Staszic?"], answer: "Patronem.", own: false }], log_lines: [], stats: { today: {}, total: {}, days: 0 },
    };
    return Promise.resolve(answers[cmd]);
  },
}));
vi.mock("@tauri-apps/api/event", () => ({ listen: (n: string, f: (e: { payload: unknown }) => void) => { listeners.set(n, f); return Promise.resolve(() => undefined); } }));
vi.mock("@tauri-apps/plugin-dialog", () => ({ open: vi.fn(), save: vi.fn() }));

const { App, advance } = await import("./App");
const send = (e: EngineEvent) => listeners.get("engine")!({ payload: e });
const sent = (c: string) => calls.filter(([n]) => n === c).map(([, a]) => a);

beforeEach(() => {
  cleanup();
  localStorage.clear();
  calls.length = 0;
  fail = {};
  const item = (id: string, kind: "asr" | "llm" | "runtime" | "voice", installed: boolean) => ({ id, kind, name: id, description: `${id}.`, license: "MIT", source: "", version: "1", disk_mb: 1,
    required: kind === "asr", installed, outdated: false, bytes_on_disk: 0, partial_bytes: 0, download_bytes: 1048576 * 100 });
  snap = {
    version: "2.0.0", package: "nsis", running: true, phase: "idle", missing: [], kiosk: false, folders: [],
    hw: { os: "Windows 11", cpu: "Procesor", cores: 8, threads: 16, ram_mb: 16384, avx2: true, gpus: [{ name: "RTX 5060", vendor: "nvidia", vram_mb: 8192, integrated: false, driver: "580" }], vulkan: true, directx12: true },
    plan: { profile: "auto", llm: "llm-qwen3.5-4b", llm_gpu: true, llm_vram_mb: 5000, ctx: 4096, llm_threads: 7, asr_threads: 8, face_live: true, fps: 25, size: 512, ram_limit_mb: 9000, cpu_percent: 85, notes: ["Opis planu."] },
    settings: { version: 1, setup_done: true, profile: "auto", limits: { ram_mb: null, vram_mb: null, cpu_percent: null, threads: null }, priority: "normal", low_memory: "downgrade", face_mode: "auto", face_fps: null,
      face_size: null, llm: null, voice: "voice-a", character: "konrad", speech_speed: 1, volume: 1, microphone: null, speaker: null, talk_mode: "ptt", unload_after_min: 20, invite_every_s: 0, reset_after_s: 120, check_updates: true, log_text: false },
    catalog: [item("asr-x", "asr", true), item("runtime-llm", "runtime", false), item("llm-qwen3.5-4b", "llm", false), item("voice-a", "voice", true)],
    kb: { faq: 45, faq_own: 0, chunks: 1800, docs: [], built_ms: 200 },
  };
});

test("an answer grows sentence by sentence and names its source", () => {
  let t = advance([], { type: "user", id: 1, text: "Jakie kierunki?" });
  t = advance(t, { type: "say", id: 1, text: "Pierwsze." });
  t = advance(t, { type: "say", id: 1, text: "Drugie." });
  expect(t[0]).toMatchObject({ question: "Jakie kierunki?", said: ["Pierwsze.", "Drugie."] });
  t = advance(t, { type: "interrupted" });
  expect(t[0].interrupted).toBe(true);
  expect(advance(t, { type: "reset" })).toEqual([]);
});

test("push to talk works with the button and with space, but not while typing", async () => {
  render(<App />);
  const b = await screen.findByRole("button", { name: /Przytrzymaj i mów/ });
  fireEvent.pointerDown(b);
  fireEvent.pointerUp(window);
  expect(sent("ptt")).toEqual([{ down: true }, { down: false }]);
  fireEvent.keyDown(document.body, { code: "Space" });
  fireEvent.keyDown(document.body, { code: "Space" }); // key repeat
  fireEvent.keyUp(document.body, { code: "Space" });
  expect(sent("ptt")).toHaveLength(4);
  fireEvent.keyDown(screen.getByLabelText("Napisz pytanie"), { code: "Space" });
  expect(sent("ptt")).toHaveLength(4);
  // Losing the window while holding must not leave the microphone open.
  fireEvent.pointerDown(b);
  fireEvent.blur(window);
  expect(sent("ptt").at(-1)).toEqual({ down: false });
});

test("conversation, interruption and engine notices reach the screen", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  send({ type: "user", id: 3, text: "Czy jest internat?" });
  send({ type: "phase", phase: "speaking" });
  send({ type: "answer", id: 3, text: "Nie ma internatu.", source: { kind: "faq", key: "internat" }, passages: [] });
  await screen.findByText("Nie ma internatu.");
  screen.getByText("Sprawdzona odpowiedź szkoły");
  fireEvent.click(screen.getByRole("button", { name: "Przerwij" }));
  expect(sent("interrupt")).toHaveLength(1);
  send({ type: "notice", level: "warn", text: "Komputerowi kończy się pamięć RAM." });
  await screen.findByText(/kończy się pamięć/);
});

test("every settings page opens and shows its content", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  fireEvent.click(screen.getByRole("button", { name: "Ustawienia" }));
  for (const [page, text] of [["Ogólne", "Sposób mówienia"], ["Awatar", "Szczegółowość"], ["Głos", "Mikrofon"], ["Modele AI", "Foldery na dysku"], ["Wydajność", "Opis planu."],
    ["Wygląd", "Motyw"], ["Baza wiedzy", "Kim był Staszic?"], ["Prywatność", "Statystyki stoiska"], ["Diagnostyka", "Dziennik"], ["O programie", "Wersja 2.1.0"]] as const) {
    fireEvent.click(screen.getByRole("button", { name: new RegExp(`^${page}`) }));
    await screen.findByText(text);
  }
  await screen.findByRole("button", { name: "Przywróć wersję 1.9.0" });
  fireEvent.keyDown(document.body, { key: "Escape" });
  await waitFor(() => expect(screen.queryByText("Wersja 2.1.0")).toBeNull());
});

test("the custom profile opens limits and saves the last value only", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  fireEvent.click(screen.getByRole("button", { name: "Ustawienia" }));
  fireEvent.click(screen.getByRole("button", { name: "Wydajność" }));
  fireEvent.click(screen.getByRole("radio", { name: /Własny/ }));
  const ram = await screen.findByLabelText("Pamięć RAM");
  for (const v of ["4096", "5120", "6144"]) fireEvent.change(ram, { target: { value: v } });
  await waitFor(() => expect(sent("save_settings")).toHaveLength(1));
  expect(sent("save_settings")[0]).toMatchObject({ settings: { profile: "custom", limits: { ram_mb: 6144 } } });
});

test("the theme is applied and remembered", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  fireEvent.click(screen.getByRole("button", { name: "Ustawienia" }));
  fireEvent.click(screen.getByRole("button", { name: "Wygląd" }));
  fireEvent.click(screen.getByRole("radio", { name: "Ciemny" }));
  expect(document.documentElement.dataset.theme).toBe("dark");
  expect(JSON.parse(localStorage.getItem("look")!)).toMatchObject({ theme: "dark" });
});

test("the interface can be hidden, and space still opens the microphone", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  fireEvent.click(screen.getByRole("button", { name: "Ukryj interfejs" }));
  expect(screen.queryByLabelText("Napisz pytanie")).toBeNull();
  fireEvent.keyDown(document.body, { code: "Space" });
  fireEvent.keyUp(document.body, { code: "Space" });
  expect(sent("ptt")).toHaveLength(2);
  fireEvent.keyDown(document.body, { key: "Escape" });
  screen.getByLabelText("Napisz pytanie");
});

const begin = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Rozpocznij konfigurację" }));
  fireEvent.click(screen.getByRole("button", { name: "Dalej" }));
};

test("first start: the trial must pass before the conversation opens", async () => {
  snap = { ...snap, running: false, phase: "loading", missing: ["runtime-llm", "llm-qwen3.5-4b"], settings: { ...snap.settings, setup_done: false } };
  render(<App />);
  await begin();
  fireEvent.click(screen.getByRole("button", { name: /^Pobierz/ }));
  await screen.findByText("Wszystko działa");
  expect(sent("install")[0]).toEqual({ ids: ["runtime-llm", "llm-qwen3.5-4b"] });
  expect(sent("start_engine")).toHaveLength(1);
  expect(sent("save_settings").at(-1)).toMatchObject({ settings: { setup_done: false } });
  fireEvent.click(screen.getByRole("button", { name: "Dalej" }));
  fireEvent.click(screen.getByRole("button", { name: "Rozpocznij rozmowę" }));
  await screen.findByLabelText("Napisz pytanie");
  expect(sent("save_settings").at(-1)).toMatchObject({ settings: { setup_done: true } });
});

test("first start works without the language model when its server is down", async () => {
  snap = { ...snap, running: false, phase: "loading", missing: ["runtime-llm", "llm-qwen3.5-4b"], settings: { ...snap.settings, setup_done: false } };
  fail = { install: "Nie można połączyć się z serwerem huggingface.co." };
  render(<App />);
  await begin();
  fireEvent.click(screen.getByRole("button", { name: /^Pobierz/ }));
  await screen.findByText(/huggingface/);
  screen.getByRole("button", { name: "Wznów" });
  fireEvent.click(screen.getByRole("button", { name: "Pomiń model językowy" }));
  await screen.findByText("Wszystko działa");
});

test("first start: a failed trial can be repeated", async () => {
  snap = { ...snap, running: false, phase: "loading", missing: ["asr-x"], settings: { ...snap.settings, llm: "none", setup_done: false }, plan: { ...snap.plan, llm: null } };
  fail = { start_engine: "Brak pliku zse-worker." };
  render(<App />);
  await begin();
  fireEvent.click(screen.getByRole("button", { name: "Uruchom" }));
  await screen.findByText("Coś się nie uruchomiło");
  fail = {};
  fireEvent.click(screen.getByRole("button", { name: "Spróbuj ponownie" }));
  await screen.findByText("Wszystko działa");
});

import { cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { beforeEach, expect, test, vi } from "vitest";
import type { EngineEvent, Snapshot } from "./api";

// The Rust side, reduced to what the interface asks for.
const calls: [string, Record<string, unknown> | undefined][] = [];
const listeners = new Map<string, (e: { payload: unknown }) => void>();
let snap: Snapshot;
let fail: Record<string, string> = {};

vi.mock("@tauri-apps/api/core", () => ({
  Channel: class { onmessage = () => undefined; },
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

test("every page opens and shows its content", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  for (const [page, text] of [["Baza wiedzy", "Kim był Staszic?"], ["Ustawienia", "Sposób mówienia"], ["Modele", "Miejsce na dysku"], ["Zasoby", "Opis planu."],
    ["Diagnostyka", "Statystyki stoiska"], ["Aktualizacje", "Wersja 2.1.0"]] as const) {
    fireEvent.click(screen.getByRole("button", { name: new RegExp(`^${page}`) }));
    await screen.findByText(text);
  }
  screen.getByRole("button", { name: "Przywróć wersję 1.9.0" });
});

test("the custom profile opens limits and saves the last value only", async () => {
  render(<App />);
  await screen.findByText("Możesz pytać");
  fireEvent.click(screen.getByRole("button", { name: "Zasoby" }));
  fireEvent.click(screen.getByRole("radio", { name: /Własny/ }));
  const ram = await screen.findByLabelText("RAM");
  for (const v of ["4096", "5120", "6144"]) fireEvent.change(ram, { target: { value: v } });
  await waitFor(() => expect(sent("save_settings")).toHaveLength(1));
  expect(sent("save_settings")[0]).toMatchObject({ settings: { profile: "custom", limits: { ram_mb: 6144 } } });
});

test("first start: downloads what is missing, and works without the language model when its server is down", async () => {
  snap = { ...snap, running: false, phase: "loading", missing: ["runtime-llm", "llm-qwen3.5-4b"], settings: { ...snap.settings, setup_done: false } };
  fail = { install: "Nie można połączyć się z serwerem huggingface.co." };
  render(<App />);
  fireEvent.click(await screen.findByRole("button", { name: /Pobierz .* i uruchom/ }));
  await screen.findByText(/huggingface/);
  expect(sent("install")[0]).toEqual({ ids: ["runtime-llm", "llm-qwen3.5-4b"] });
  fireEvent.click(screen.getByRole("button", { name: /Uruchom teraz/ }));
  await waitFor(() => expect(sent("start_engine")).toHaveLength(1));
  expect(sent("save_settings").at(-1)).toMatchObject({ settings: { setup_done: true } });
});

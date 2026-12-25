// Types of the Rust side and the calls to it.
import { invoke } from "@tauri-apps/api/core";
import { listen } from "@tauri-apps/api/event";

export type Phase = "loading" | "idle" | "hearing" | "transcribing" | "thinking" | "speaking";
export type Profile = "auto" | "low" | "balanced" | "high" | "custom";
export type FaceMode = "auto" | "live" | "pack";

export interface Limits { ram_mb: number | null; vram_mb: number | null; cpu_percent: number | null; threads: number | null }
export interface Settings {
  version: number; setup_done: boolean; profile: Profile; limits: Limits; priority: "low" | "normal" | "high";
  low_memory: "downgrade" | "stop" | "warn"; face_mode: FaceMode; face_fps: number | null; face_size: number | null;
  llm: string | null; voice: string; character: string; speech_speed: number; volume: number; microphone: string | null;
  speaker: string | null; talk_mode: "ptt" | "auto"; unload_after_min: number; invite_every_s: number; reset_after_s: number;
  check_updates: boolean; log_text: boolean;
}
export interface Gpu { name: string; vendor: string; vram_mb: number | null; integrated: boolean; driver: string | null }
export interface Hardware { os: string; cpu: string; cores: number; threads: number; ram_mb: number; avx2: boolean; gpus: Gpu[]; vulkan: boolean; directx12: boolean }
export interface Plan {
  profile: Profile; llm: string | null; llm_gpu: boolean; llm_vram_mb: number; ctx: number; llm_threads: number; asr_threads: number;
  face_live: boolean; fps: number; size: number; ram_limit_mb: number; cpu_percent: number; notes: string[];
}
export interface Item {
  id: string; kind: "runtime" | "llm" | "asr" | "vad" | "voice" | "face"; name: string; description: string; license: string; source: string; version: string;
  disk_mb: number; required: boolean; installed: boolean; outdated: boolean; bytes_on_disk: number; partial_bytes: number; download_bytes: number;
}
export interface DocInfo { name: string; bytes: number; chunks: number; error: string | null }
export interface KbStatus { faq: number; faq_own: number; chunks: number; docs: DocInfo[]; built_ms: number }
export interface Snapshot {
  version: string; package: string; hw: Hardware; plan: Plan; settings: Settings; missing: string[]; running: boolean; phase: Phase; catalog: Item[];
  kb: KbStatus; kiosk: boolean; folders: [string, string][];
}
export interface Part {
  name: string; state: "starting" | "ready" | "stopped" | "failed"; pid: number | null; model: string; device: string; load_ms: number | null;
  restarts: number; error: string | null; ram_mb: number | null;
}
export interface Load {
  cpu_percent: number | null; ram_used_mb: number; ram_total_mb: number; ram_free_mb: number; gpu_percent: number | null; vram_used_mb: number | null;
  vram_total_mb: number | null; cpu_temp: number | null; gpu_temp: number | null; disk_free_mb: number | null;
}
export interface Latency { asr_ms: number | null; answer_ms: number | null; tts_ms: number | null; total_ms: number | null }
export interface Tick {
  load: Load; parts: Part[]; face: { mode: string; fps: number; ms: number } | null; latency: Latency; mic_error: string | null; speaker_error: string | null;
}
export interface Source { kind: "faq" | "model" | "refusal" | "blocked" | "cancelled" | "error"; key?: string }
export type EngineEvent =
  | { type: "phase"; phase: Phase } | { type: "user"; id: number; text: string } | { type: "say"; id: number; text: string }
  | { type: "answer"; id: number; text: string; source: Source; passages: string[] } | { type: "interrupted" } | { type: "not_heard" }
  | { type: "reset" } | { type: "notice"; level: string; text: string } | { type: "latency"; latency: Latency };
export interface Install { id: string; done: number; total: number; speed: number; phase: string }
export interface Faq { key: string; questions: string[]; answer: string; own: boolean }
export interface Probe { blocked: string | null; ready: boolean; score: number; entry: Faq | null; passages: string[] }
export interface LogLine { time: string; level: string; part: string; text: string }
export interface Release { version: string; notes: string; date: string; newer: boolean; installable: boolean; bytes: number }
export interface Updates {
  current: string; package: string; releases: Release[]; stored: string[]; outcome: { result: "updated" | "failed"; from: string; to: string } | null; error: string | null;
}
export interface Devices { inputs: string[]; outputs: string[]; default_input: string | null; default_output: string | null }
export interface Stats { today: Record<string, number>; total: Record<string, number>; days: number }

export const call = <T = void>(cmd: string, args?: Record<string, unknown>) => invoke<T>(cmd, args);

export function on<T>(event: string, f: (x: T) => void): () => void {
  const off = listen<T>(event, (e) => f(e.payload));
  return () => void off.then((u) => u());
}

/** Pictures of the face as they are drawn. */
/** Calls `f` with every picture of the face until it says stop; waits for one to be drawn before taking the next. */
export async function frames(f: (jpeg: ArrayBuffer) => Promise<void>, stopped: () => boolean) {
  while (!stopped()) {
    try {
      const jpeg = await invoke<ArrayBuffer>("frame");
      if (!(jpeg instanceof ArrayBuffer)) throw new Error("no picture");
      if (!stopped()) await f(jpeg);
    } catch {
      await new Promise((r) => setTimeout(r, 500));
    }
  }
}

export const mb = (v: number | null | undefined) =>
  v == null ? "niedostępne" : v >= 1024 ? `${(v / 1024).toFixed(1).replace(".", ",")} GB` : `${Math.round(v)} MB`;
export const bytes = (v: number) => mb(v / 1048576);
export const ms = (v: number | null | undefined) => (v == null ? "brak pomiaru" : v < 1000 ? `${Math.round(v)} ms` : `${(v / 1000).toFixed(1).replace(".", ",")} s`);

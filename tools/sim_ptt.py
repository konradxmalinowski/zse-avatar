"""End-to-end test of push-to-talk over /zse/ws with synthetic Polish speech (Piper 'gosia' as the visitor).
Usage: python sim_ptt.py SESSIONID"""
import asyncio, json, sys, time
from pathlib import Path
import numpy as np
from scipy.signal import resample_poly
import aiohttp
from piper import PiperVoice

SID = sys.argv[1]
voice = PiperVoice.load(str(Path.home() / "zse-avatar/models/piper/pl_PL-gosia-medium.onnx"))
RESULTS = []


def speech(text):
    a = np.concatenate([c.audio_float_array for c in voice.synthesize(text)])
    return resample_poly(a, 320, 441).astype(np.float32)


async def stream(ws, audio):
    pcm = (np.clip(audio, -1, 1) * 32767).astype(np.int16)
    t0 = time.perf_counter()
    for i in range(0, len(pcm), 640):
        await ws.send_bytes(pcm[i:i + 640].tobytes())
        await asyncio.sleep(max(0, t0 + (i + 640) / 16000 - time.perf_counter()))


async def silence(ws, s):
    await stream(ws, np.zeros(int(16000 * s), np.float32))


async def main():
    async with aiohttp.ClientSession() as s, s.ws_connect(f"http://localhost:8010/zse/ws?sessionid={SID}") as ws:
        mark = {"t": None}
        log = []

        async def reader():
            async for m in ws:
                ev = json.loads(m.data)
                rel = time.perf_counter() - mark["t"] if mark["t"] else -1
                log.append((rel, ev))
                if ev["type"] == "avatar" and ev.get("status") == "start":
                    print(f"   +{rel:5.2f}s AVATAR: {ev['text']}")
                elif ev["type"] in ("user", "interrupted", "not_heard", "error"):
                    print(f"   +{rel:5.2f}s {ev['type'].upper()} {ev.get('text', '')}")
        rt = asyncio.create_task(reader())
        await ws.send_str(json.dumps({"type": "mode", "mode": "ptt"}))
        await ws.send_str(json.dumps({"type": "mic", "on": True}))

        async def ask(text, wait=8.0, label=""):
            print(f"\n== {label}: {text!r}")
            log.clear()
            await ws.send_str(json.dumps({"type": "ptt_down"}))
            mark["t"] = time.perf_counter()
            await stream(ws, speech(text))
            await silence(ws, 0.25)
            await ws.send_str(json.dumps({"type": "ptt_up"}))
            mark["t"] = time.perf_counter()
            await silence(ws, wait)
            first = next((r for r, e in log if e["type"] == "avatar" and e.get("status") == "start"), None)
            heard = next((e["text"] for r, e in log if e["type"] == "user"), None)
            RESULTS.append((label, heard, first))

        await ask("Jakie kierunki mogę wybrać w waszej szkole?", label="T1 FAQ")
        await ask("Czy w technikum uczycie języka niemieckiego?", label="T2 LLM+RAG")
        # T3: press while the avatar is talking -> must interrupt immediately
        print("\n== T3 interrupt by pressing")
        await ws.send_str(json.dumps({"type": "text", "text": "Opowiedz dokładnie o patronie szkoły."}))
        mark["t"] = time.perf_counter()
        await silence(ws, 4.0)
        log.clear()
        await ws.send_str(json.dumps({"type": "ptt_down"}))
        mark["t"] = time.perf_counter()
        await silence(ws, 0.6)
        intr = next((r for r, e in log if e["type"] == "interrupted"), None)
        print(f"   interrupted after {intr if intr is None else round(intr, 2)} s")
        await stream(ws, speech("Kto jest dyrektorem szkoły?"))
        await ws.send_str(json.dumps({"type": "ptt_up"}))
        mark["t"] = time.perf_counter()
        await silence(ws, 7)
        RESULTS.append(("T3 interrupt", intr, next((r for r, e in log if e["type"] == "avatar" and e.get("status") == "start"), None)))
        # T4: too short press
        print("\n== T4 too short press")
        log.clear()
        await ws.send_str(json.dumps({"type": "ptt_down"})); await silence(ws, 0.15)
        await ws.send_str(json.dumps({"type": "ptt_up"})); mark["t"] = time.perf_counter(); await silence(ws, 1.5)
        RESULTS.append(("T4 short", any(e["type"] == "not_heard" for _, e in log), None))
        # T5: only background noise (crowd-like pink-ish noise) while holding
        print("\n== T5 noise only")
        log.clear()
        noise = np.convolve(np.random.randn(16000 * 2), np.ones(20) / 20, "same").astype(np.float32) * 0.05
        await ws.send_str(json.dumps({"type": "ptt_down"})); await stream(ws, noise)
        await ws.send_str(json.dumps({"type": "ptt_up"})); mark["t"] = time.perf_counter(); await silence(ws, 4)
        RESULTS.append(("T5 noise", [e.get("text") for _, e in log if e["type"] == "user"], None))
        rt.cancel()
    print("\n==== SUMMARY")
    for r in RESULTS:
        print("  ", r)

asyncio.run(main())

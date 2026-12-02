"""WebSocket /zse/ws?sessionid=... — mic audio up (int16 PCM 16 kHz mono), events down (JSON)."""
import asyncio
import collections
import json
import queue
import time

import numpy as np
from aiohttp import web, WSMsgType

from server.session_manager import session_manager
from utils.logger import logger
from . import asr
from . import config as C
from .dialog import Dialog


def _free_cuda_cache():
    try:
        import torch
        torch.cuda.empty_cache()
    except Exception:
        pass


async def zse_ws(request):
    sessionid = request.query.get("sessionid", "")
    avatar = session_manager.get_session(sessionid)
    ws = web.WebSocketResponse(heartbeat=20, max_msg_size=4 * 1024 * 1024)
    await ws.prepare(request)
    if avatar is None:
        await ws.send_json({"type": "error", "text": "Nie znaleziono sesji awatara."})
        await ws.close()
        return ws

    loop = asyncio.get_running_loop()
    out_q: asyncio.Queue = asyncio.Queue()

    def emit(ev: dict):  # thread-safe
        loop.call_soon_threadsafe(out_q.put_nowait, ev)

    dialog = Dialog(avatar, emit)
    vad = asr.StreamingVAD()
    avatar_q = queue.Queue()
    avatar.add_msgqueue(avatar_q)
    mic_on = True
    hearing = False
    recent_spoken = collections.deque(maxlen=3)   # avatar sentences just played (for echo detection)
    mode = {"ptt": False, "held": False, "buf": [], "pre": np.zeros(0, np.float32)}
    barge_state = {"done": False}
    logger.info(f"[zse-ws] connected session {sessionid}")

    def recent_text():
        return " ".join(recent_spoken)

    async def verify_barge(audio):
        """Interrupt only if the user really said words that are not the avatar's own voice (echo)."""
        if barge_state["done"] or not dialog.is_active():
            return
        text = await loop.run_in_executor(None, asr.transcribe, audio)
        if not text:
            return
        if asr.is_echo(text, recent_text()):
            logger.info(f"[zse-ws] barge ignored (echo): {text!r}")
            return
        if not barge_state["done"] and dialog.is_active():
            barge_state["done"] = True
            logger.info(f"[zse-ws] barge-in -> interrupt avatar ({text!r})")
            dialog.cancel()
            emit({"type": "interrupted"})

    async def sender():
        last_state = None
        while not ws.closed:
            # forward avatar subtitle events
            while True:
                try:
                    ev = json.loads(avatar_q.get_nowait())
                    if ev.get("status") == "start" and ev.get("text"):
                        recent_spoken.append(ev["text"])
                    await ws.send_json({"type": "avatar", **ev})
                except queue.Empty:
                    break
                except Exception:
                    pass
            while not out_q.empty():
                await ws.send_json(out_q.get_nowait())
            # derived state
            if hearing:
                state = "hearing"
            elif avatar.is_speaking() or (not avatar.tts.msgqueue.empty()) or getattr(avatar.tts, "busy", False):
                state = "speaking"
            elif dialog.busy:
                state = "thinking"
            else:
                state = "listening" if mic_on else "idle"
            if state != last_state and state in ("listening", "idle") and last_state == "speaking":
                # avatar finished talking: return cached CUDA memory (8 GB card shared with Ollama + Windows)
                loop.run_in_executor(None, _free_cuda_cache)
            if state != last_state:
                await ws.send_json({"type": "state", "state": state})
                last_state = state
            await asyncio.sleep(0.05)

    async def handle_utterance(audio, ptt=False):
        emit({"type": "state", "state": "transcribing"})
        dialog.busy = True
        try:
            text = await loop.run_in_executor(None, asr.transcribe, audio)
        finally:
            dialog.busy = False
        if not text:
            if ptt:
                emit({"type": "not_heard"})
            return
        if not ptt and asr.is_echo(text, recent_text()):
            logger.info(f"[zse-ws] utterance ignored (echo of avatar): {text!r}")
            return
        if dialog.is_active():      # user spoke over the avatar and barge-in was not confirmed earlier
            dialog.cancel()
            emit({"type": "interrupted"})
        emit({"type": "user", "text": text})
        await loop.run_in_executor(None, dialog.respond, text)

    send_task = asyncio.create_task(sender())
    try:
        async for msg in ws:
            if msg.type == WSMsgType.BINARY:
                if not mic_on:
                    continue
                audio = np.frombuffer(msg.data, dtype=np.int16).astype(np.float32) / 32768.0
                if mode["ptt"]:
                    # push-to-talk: record exactly while the button is held (+ short pre-roll), no VAD
                    if mode["held"]:
                        mode["buf"].append(audio)
                    else:
                        mode["pre"] = np.concatenate([mode["pre"], audio])[-int(asr.SR * 0.25):]
                    continue
                for ev in vad.feed(audio):
                    kind = ev[0]
                    if kind == "start":
                        hearing = True
                        barge_state["done"] = False
                    elif kind == "barge":
                        if dialog.is_active() and not barge_state["done"]:
                            asyncio.create_task(verify_barge(vad.current_audio()))
                    elif kind == "noise":
                        hearing = False
                    elif kind == "utterance":
                        hearing = False
                        asyncio.create_task(handle_utterance(ev[1]))
            elif msg.type == WSMsgType.TEXT:
                data = json.loads(msg.data)
                t = data.get("type")
                if t == "text" and data.get("text", "").strip():
                    dialog.cancel()
                    emit({"type": "user", "text": data["text"].strip()})
                    loop.run_in_executor(None, dialog.respond, data["text"].strip())
                elif t == "interrupt":
                    dialog.cancel()
                    emit({"type": "interrupted"})
                elif t == "mic":
                    mic_on = bool(data.get("on"))
                    vad.reset()
                    hearing = False
                elif t == "mode":
                    mode["ptt"] = data.get("mode") == "ptt"
                    mode["held"], mode["buf"] = False, []
                    vad.reset()
                    hearing = False
                    logger.info(f"[zse-ws] input mode: {'push-to-talk' if mode['ptt'] else 'auto (VAD)'}")
                elif t == "ptt_down":
                    if dialog.is_active():
                        dialog.cancel()
                        emit({"type": "interrupted"})
                    mode["held"], mode["buf"] = True, [mode["pre"]]
                    hearing = True
                elif t == "ptt_up":
                    hearing = False
                    if mode["held"]:
                        mode["held"] = False
                        clip = np.concatenate(mode["buf"]) if mode["buf"] else np.zeros(0, np.float32)
                        mode["buf"] = []
                        if len(clip) >= asr.SR * 0.35:
                            asyncio.create_task(handle_utterance(clip, ptt=True))
                        else:
                            emit({"type": "not_heard"})
                elif t == "greet":
                    loop.run_in_executor(None, dialog.say, C.GREETING)
            elif msg.type in (WSMsgType.ERROR, WSMsgType.CLOSE):
                break
    finally:
        dialog.cancel()
        send_task.cancel()
        if avatar_q in avatar.msgqueues:
            avatar.msgqueues.remove(avatar_q)
        logger.info(f"[zse-ws] closed session {sessionid}")
    return ws


def _start_loop_watchdog(app):
    """Diagnostics: if the asyncio loop (which feeds WebRTC) is blocked > 0.5 s, log the blocking stack."""
    import sys, threading, traceback

    async def on_startup(_app):
        loop = asyncio.get_running_loop()
        state = {"beat": time.perf_counter(), "tid": threading.get_ident(), "reported": 0.0}

        async def heartbeat():
            while True:
                state["beat"] = time.perf_counter()
                await asyncio.sleep(0.05)
        _app["_zse_hb"] = loop.create_task(heartbeat())

        def watch():
            while True:
                time.sleep(0.1)
                lag = time.perf_counter() - state["beat"]
                if lag > 0.5 and time.perf_counter() - state["reported"] > 1.0:
                    state["reported"] = time.perf_counter()
                    frame = sys._current_frames().get(state["tid"])
                    stack = "".join(traceback.format_stack(frame)[-8:]) if frame else "?"
                    logger.warning(f"[loop-block] event loop blocked {lag*1000:.0f} ms, stack:\n{stack}")
        threading.Thread(target=watch, daemon=True, name="zse-loop-watchdog").start()
    app.on_startup.append(on_startup)


def setup_zse(app: web.Application):
    _start_loop_watchdog(app)
    t = time.perf_counter()
    asr.get_vad_model()
    asr.get_whisper()
    from . import rag
    if hasattr(rag, "warm_up"):
        rag.warm_up()
    from . import faq
    faq.load()
    # POST /human {"type":"chat"} -> local Ollama + RAG instead of the cloud provider in llm.py
    def local_llm_response(message, avatar_session, datainfo={}):
        dlg = getattr(avatar_session, "_zse_dialog", None)
        if dlg is None:
            dlg = avatar_session._zse_dialog = Dialog(avatar_session, lambda ev: None)
        dlg.respond(message)
    app["llm_response"] = local_llm_response

    import torch
    if torch.cuda.is_available():
        before = torch.cuda.memory_reserved() / 2**20
        torch.cuda.empty_cache()      # give warm-up scratch memory back (8 GB card is shared with Ollama + Windows)
        logger.info(f"[zse] torch CUDA reserved {before:.0f} -> {torch.cuda.memory_reserved()/2**20:.0f} MiB, "
                    f"allocated {torch.cuda.memory_allocated()/2**20:.0f} MiB")

    app.router.add_get("/zse/ws", zse_ws)
    for path in ("/", "/zse", "/zse/"):
        app.router.add_get(path, lambda r: web.HTTPFound("/zse/index.html" + (("?" + r.query_string) if r.query_string else "")))
    logger.info(f"[zse] ready in {time.perf_counter()-t:.1f}s")

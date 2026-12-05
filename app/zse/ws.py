"""WebSocket /zse/ws?sessionid=...: mic audio up (int16 PCM 16 kHz mono), events down (JSON)."""
import asyncio
import collections
import json
import queue
import random
import sys
import threading
import time
import traceback

import numpy as np
import torch
from aiohttp import web, WSMsgType

from server.session_manager import session_manager
from utils.logger import logger
from . import access
from . import asr
from . import caching
from . import chat
from . import config as C
from . import faq
from . import health
from . import logtext
from . import poster
from . import rag
from . import stats
from .dialog import Dialog


def _free_cuda_cache():
    try:
        torch.cuda.empty_cache()
    except Exception:
        logger.debug("[zse-ws] cuda empty_cache failed", exc_info=True)


async def zse_ws(request):
    sessionid = request.query.get("sessionid", "")
    avatar = session_manager.get_session(sessionid)
    ws = web.WebSocketResponse(heartbeat=20, max_msg_size=4 * 1024 * 1024)
    await ws.prepare(request)
    if avatar is None:
        await ws.send_json({"type": "error", "text": "Nie znaleziono sesji awatara."})
        await ws.close()
        return ws

    health.track_frames(avatar)
    loop = asyncio.get_running_loop()
    out_q: asyncio.Queue = asyncio.Queue()

    def emit(ev: dict):  # callable from worker threads
        loop.call_soon_threadsafe(out_q.put_nowait, ev)

    dialog = Dialog(avatar, emit)
    vad = asr.StreamingVAD()
    avatar_q = queue.Queue()
    avatar.add_msgqueue(avatar_q)
    mic_on = True
    hearing = False
    recent_spoken = collections.deque(maxlen=3)   # avatar sentences just played (for echo detection)
    mode = {"ptt": False, "held": False, "buf": [], "samples": 0, "pre": np.zeros(0, np.float32)}
    barge_state = {"done": False}
    tasks = set()   # strong references: the loop keeps only weak ones to running tasks
    logger.info(f"[zse-ws] connected session {sessionid}")

    def recent_text():
        return " ".join(recent_spoken)

    attract_order = []
    conv = {"fresh": True}   # next question starts a new visitor conversation (booth statistics)

    def question(kind):
        if conv["fresh"]:
            stats.count("conversations")
            conv["fresh"] = False
        stats.count(f"questions_{kind}")

    def attract_line():
        """Next invitation: every line once in random order, then a new shuffle (never the same line twice in a row)."""
        if not attract_order:
            last = attract_line.last if hasattr(attract_line, "last") else None
            attract_order.extend(random.sample(C.ATTRACT_LINES, len(C.ATTRACT_LINES)))
            if len(attract_order) > 1 and attract_order[-1] == last:
                attract_order[0], attract_order[-1] = attract_order[-1], attract_order[0]
        attract_line.last = attract_order.pop()
        return attract_line.last

    def spawn(awaitable):
        task = asyncio.ensure_future(awaitable)
        tasks.add(task)
        task.add_done_callback(_task_done)
        return task

    def _task_done(task):
        tasks.discard(task)
        if not task.cancelled() and task.exception() is not None:
            logger.error(f"[zse-ws] background task failed: {task.exception()!r}", exc_info=task.exception())

    async def verify_barge(audio):
        """Interrupt only if the user really said words that are not the avatar's own voice (echo)."""
        if barge_state["done"] or not dialog.is_active():
            return
        try:
            text = await loop.run_in_executor(None, asr.transcribe, audio)
        except Exception:
            logger.exception("[zse-ws] barge-in transcription failed")
            return
        if not text:
            return
        if asr.is_echo(text, recent_text()):
            logger.info(f"[zse-ws] barge ignored (echo): {logtext.shown(text)}")
            return
        if not barge_state["done"] and dialog.is_active():
            barge_state["done"] = True
            logger.info(f"[zse-ws] barge-in -> interrupt avatar ({logtext.shown(text)})")
            dialog.cancel()
            emit({"type": "interrupted"})

    async def sender():
        last_state = None
        while not ws.closed:
            try:
                while True:
                    try:
                        raw = avatar_q.get_nowait()
                    except queue.Empty:
                        break
                    try:
                        ev = json.loads(raw)
                        if ev.get("status") == "start" and ev.get("text"):
                            recent_spoken.append(ev["text"])
                        await ws.send_json({"type": "avatar", **ev})
                    except (ValueError, AttributeError, TypeError):
                        logger.warning(f"[zse-ws] dropped malformed avatar event ({len(raw)} zn.)")
                while not out_q.empty():
                    await ws.send_json(out_q.get_nowait())
                if hearing:
                    state = "hearing"
                elif avatar.is_speaking() or (not avatar.tts.msgqueue.empty()) or getattr(avatar.tts, "busy", False):
                    state = "speaking"
                elif dialog.busy:
                    state = "thinking"
                else:
                    state = "listening" if mic_on else "idle"
                if state != last_state and state in ("listening", "idle") and last_state == "speaking":
                    # 8 GB card is shared with Ollama and Windows: give cached CUDA memory back after speaking
                    spawn(loop.run_in_executor(None, _free_cuda_cache))
                if state != last_state:
                    await ws.send_json({"type": "state", "state": state})
                    last_state = state
            except Exception:
                # A failed send means the socket is gone; a live socket with a dead sender would be a zombie session.
                logger.exception("[zse-ws] sender failed, closing socket")
                await ws.close()
                return
            await asyncio.sleep(0.05)

    async def handle_utterance(audio, ptt=False):
        emit({"type": "state", "state": "transcribing"})
        dialog.busy = True
        try:
            text = await loop.run_in_executor(None, asr.transcribe, audio)
        except Exception:
            logger.exception("[zse-ws] transcription failed")
            emit({"type": "error", "text": "Nie udało się rozpoznać mowy. Spróbuj jeszcze raz."})
            # The sender only reports state changes, so a failure faster than its 50 ms tick would leave "transcribing".
            emit({"type": "state", "state": "hearing" if hearing else ("listening" if mic_on else "idle")})
            return
        finally:
            dialog.busy = False
        if not text:
            if ptt:
                stats.count("not_heard")
                emit({"type": "not_heard"})
            return
        if not ptt and asr.is_echo(text, recent_text()):
            logger.info(f"[zse-ws] utterance ignored (echo of avatar): {logtext.shown(text)}")
            return
        if dialog.is_active():      # user spoke over the avatar and barge-in was not confirmed earlier
            dialog.cancel()
            emit({"type": "interrupted"})
        question("voice")
        emit({"type": "user", "text": text})
        await loop.run_in_executor(None, dialog.respond, text)

    spawn(sender())
    try:
        async for msg in ws:
            if msg.type == WSMsgType.BINARY:
                if not mic_on:
                    continue
                pcm = msg.data[: len(msg.data) // 2 * 2]   # a stray odd byte would make frombuffer raise
                audio = np.frombuffer(pcm, dtype=np.int16).astype(np.float32) / 32768.0
                if mode["ptt"]:
                    # push-to-talk: exactly while the button is held, plus a short pre-roll, no VAD
                    if mode["held"]:
                        if mode["samples"] < asr.SR * C.MAX_UTTERANCE_S:
                            mode["buf"].append(audio)
                            mode["samples"] += len(audio)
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
                            spawn(verify_barge(vad.current_audio()))
                    elif kind == "noise":
                        hearing = False
                    elif kind == "utterance":
                        hearing = False
                        spawn(handle_utterance(ev[1]))
            elif msg.type == WSMsgType.TEXT:
                try:
                    data = json.loads(msg.data)
                except ValueError:
                    logger.warning("[zse-ws] ignored text message: invalid JSON")
                    continue
                if not isinstance(data, dict):
                    logger.warning("[zse-ws] ignored text message: not a JSON object")
                    continue
                t = data.get("type")
                text = data.get("text") if t == "text" else None
                if isinstance(text, str) and text.strip():
                    text = text.strip()[: C.MAX_TEXT_CHARS].strip()
                    dialog.cancel()
                    question("text")
                    emit({"type": "user", "text": text})
                    spawn(loop.run_in_executor(None, dialog.respond, text))
                elif t == "interrupt":
                    dialog.cancel()
                    emit({"type": "interrupted"})
                elif t == "mic":
                    mic_on = bool(data.get("on"))
                    vad.reset()
                    hearing = False
                elif t == "mode":
                    mode["ptt"] = data.get("mode") == "ptt"
                    mode["held"], mode["buf"], mode["samples"] = False, [], 0
                    vad.reset()
                    hearing = False
                    logger.info(f"[zse-ws] input mode: {'push-to-talk' if mode['ptt'] else 'auto (VAD)'}")
                elif t == "ptt_down":
                    if dialog.is_active():
                        dialog.cancel()
                        emit({"type": "interrupted"})
                    mode["held"], mode["buf"], mode["samples"] = True, [mode["pre"]], len(mode["pre"])
                    hearing = True
                elif t == "ptt_up":
                    hearing = False
                    if mode["held"]:
                        mode["held"] = False
                        clip = np.concatenate(mode["buf"]) if mode["buf"] else np.zeros(0, np.float32)
                        mode["buf"] = []
                        if len(clip) >= asr.SR * 0.35:
                            spawn(handle_utterance(clip, ptt=True))
                        else:
                            stats.count("not_heard")
                            emit({"type": "not_heard"})
                elif t == "greet":
                    spawn(loop.run_in_executor(None, dialog.say, C.GREETING))
                elif t == "attract":
                    # kiosk invitation while nobody talks; never over the avatar's own speech or a visitor
                    if C.ATTRACT_LINES and not dialog.is_active() and not mode["held"] and not hearing:
                        line = attract_line()
                        logger.info(f"[zse-ws] attract: {line!r}")
                        stats.count("attract")
                        conv["fresh"] = True
                        spawn(loop.run_in_executor(None, dialog.say, line))
            elif msg.type in (WSMsgType.ERROR, WSMsgType.CLOSE):
                break
    finally:
        dialog.cancel()
        pending = list(tasks)
        for task in pending:
            task.cancel()
        await asyncio.gather(*pending, return_exceptions=True)
        if avatar_q in avatar.msgqueues:
            avatar.msgqueues.remove(avatar_q)
        logger.info(f"[zse-ws] closed session {sessionid}")
    return ws


def _start_loop_watchdog(app):
    """Log the blocking stack when the asyncio loop (which feeds WebRTC) stalls for more than 0.5 s."""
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
    access.install(app)
    _start_loop_watchdog(app)
    t = time.perf_counter()
    asr.get_vad_model()
    asr.get_whisper()
    rag.warm_up()
    faq.load()

    # POST /human {"type": "chat"} goes to local Ollama + RAG instead of the cloud provider in llm.py
    def local_llm_response(message, avatar_session, datainfo=None):
        dlg = getattr(avatar_session, "_zse_dialog", None)
        if dlg is None:
            dlg = avatar_session._zse_dialog = Dialog(avatar_session, lambda ev: None)
        dlg.respond(message)
    app["llm_response"] = local_llm_response

    if torch.cuda.is_available():
        before = torch.cuda.memory_reserved() / 2**20
        torch.cuda.empty_cache()      # return warm-up scratch memory (8 GB card shared with Ollama)
        logger.info(f"[zse] torch CUDA reserved {before:.0f} -> {torch.cuda.memory_reserved()/2**20:.0f} MiB, "
                    f"allocated {torch.cuda.memory_allocated()/2**20:.0f} MiB")

    app.router.add_get("/zse/ws", zse_ws)
    app.router.add_get("/zse/health", health.zse_health)
    caching.install(app)
    app.router.add_get("/zse/poster.jpg", poster.zse_poster)   # before the static "/" route that setup_routes adds later
    app.router.add_get("/zse/stats", stats.zse_stats)
    app.router.add_post("/zse/chat", chat.zse_chat)
    app.router.add_get("/zse/czat", lambda r: web.HTTPFound("/zse/czat.html"))
    for path in ("/", "/zse", "/zse/"):
        app.router.add_get(path, lambda r: web.HTTPFound("/zse/index.html" + (("?" + r.query_string) if r.query_string else "")))
    logger.info(f"[zse] ready in {time.perf_counter()-t:.1f}s")

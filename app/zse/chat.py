"""Text-only chat: POST /zse/chat {"text": "...", "prev": "...", "first": true} -> {"answer", "source"}.

Same answering pipeline as the talking avatar (FAQ, knowledge base, LLM with grounding checks), but nothing is
spoken: the answer comes back as text. Used by the chat page (/zse/czat.html) on phones or embedded on the school
website. `prev` is the visitor's previous question (for follow-ups such as "a ile to trwa?").
"""
import asyncio
import json
import time

from utils.logger import logger
from . import access
from . import config as C
from . import logtext
from . import stats
from .dialog import Dialog, _REFUSAL

_slots = asyncio.Semaphore(2)     # the GPU answers one LLM request at a time anyway; no queue behind these two
_limiter = access.SlidingWindow(C.CHAT_RATE_PER_MIN)
_BUSY_RETRY_S = 5


class _Silent:
    """Stands in for the avatar session: collects nothing, never speaks."""
    tts = None

    def put_msg_txt(self, text, datainfo=None):
        pass

    def flush_talk(self):
        pass

    def is_speaking(self):
        return False


def answer(text, prev=""):
    """Blocking: run the dialog pipeline and return (answer_text, source)."""
    events = []
    dlg = Dialog(_Silent(), events.append)
    if prev:
        dlg.history.append({"role": "user", "content": prev})
    dlg.respond(text)
    reply = next((e for e in reversed(events) if e.get("type") == "assistant"), None)
    if reply is None:
        err = next((e for e in events if e.get("type") == "error"), None)
        return (err or {}).get("text", "Przepraszam, nie udało się odpowiedzieć."), "error"
    src = reply.get("sources") or []
    if src and str(src[0]).startswith("FAQ: "):
        return reply["text"], "faq:" + src[0][5:]
    return reply["text"], "refusal" if reply["text"] == _REFUSAL else "llm"


def body_too_large(content_length, limit):
    return content_length is not None and content_length > limit


async def read_capped(stream, limit):
    """Read at most `limit` bytes; None if the body is longer (never buffers more than limit + 1)."""
    chunks, total = [], 0
    while True:
        chunk = await stream.read(limit + 1 - total)
        if not chunk:
            return b"".join(chunks)
        chunks.append(chunk)
        total += len(chunk)
        if total > limit:
            return None


def _refuse(status, message, retry_after=None):
    from aiohttp import web
    headers = {"Retry-After": str(retry_after)} if retry_after else {}
    return web.json_response({"error": message}, status=status, headers=headers)


async def zse_chat(request):
    from aiohttp import web
    ok, wait = _limiter.hit(access.client_key(request.remote, request.headers, C.ZSE_TRUST_PROXY))
    if not ok:
        return _refuse(429, "Za dużo pytań. Spróbuj ponownie za chwilę.", wait)
    if body_too_large(request.content_length, C.CHAT_MAX_BODY_BYTES):
        return _refuse(413, "too long")
    raw = await read_capped(request.content, C.CHAT_MAX_BODY_BYTES)
    if raw is None:
        return _refuse(413, "too long")
    try:
        data = json.loads(raw)
    except ValueError:      # includes UnicodeDecodeError
        return web.json_response({"error": "invalid JSON"}, status=400)
    if not isinstance(data, dict):
        return web.json_response({"error": "invalid request"}, status=400)
    text = data.get("text")
    prev = data.get("prev") if isinstance(data.get("prev"), str) else ""
    if not isinstance(text, str) or not text.strip():
        return web.json_response({"error": "empty question"}, status=400)
    text = text.strip()[: C.MAX_TEXT_CHARS].strip()
    prev = prev.strip()[: C.MAX_TEXT_CHARS]
    if _slots.locked():     # both slots busy: tell the client to retry instead of queueing without bound
        return _refuse(503, "Za dużo pytań naraz, spróbuj za chwilę.", _BUSY_RETRY_S)
    if data.get("first"):
        stats.count("conversations")
    stats.count("questions_chat")
    t0 = time.perf_counter()
    async with _slots:
        loop = asyncio.get_running_loop()
        try:
            reply, source = await loop.run_in_executor(None, answer, text, prev)
        except Exception:
            logger.exception("[zse-chat] failed")
            return web.json_response({"error": "Model językowy chwilowo nie odpowiada. Spróbuj ponownie."}, status=503)
    logger.info(f"[zse-chat] {source} in {time.perf_counter()-t0:.2f}s, q={logtext.shown(text)}, answer {len(reply)} zn.")
    return web.json_response({"answer": reply, "source": source}, headers={"Cache-Control": "no-store"},
                             dumps=lambda o: json.dumps(o, ensure_ascii=False))

"""Text-only chat: POST /zse/chat {"text": "...", "prev": "...", "first": true} -> {"answer", "source"}.

Same answering pipeline as the talking avatar (FAQ, knowledge base, LLM with grounding checks), but nothing is
spoken: the answer comes back as text. Used by the chat page (/zse/czat.html) on phones or embedded on the school
website. `prev` is the visitor's previous question (for follow-ups such as "a ile to trwa?").
"""
import asyncio
import json

from utils.logger import logger
from . import config as C
from . import stats
from .dialog import Dialog, _REFUSAL

_slots = asyncio.Semaphore(2)     # the GPU answers one LLM request at a time anyway; keep the queue short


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


async def zse_chat(request):
    from aiohttp import web
    try:
        data = await request.json()
    except (ValueError, UnicodeDecodeError):
        return web.json_response({"error": "invalid JSON"}, status=400)
    if not isinstance(data, dict):
        return web.json_response({"error": "invalid request"}, status=400)
    text = data.get("text")
    prev = data.get("prev") if isinstance(data.get("prev"), str) else ""
    if not isinstance(text, str) or not text.strip():
        return web.json_response({"error": "empty question"}, status=400)
    text = text.strip()[: C.MAX_TEXT_CHARS].strip()
    prev = prev.strip()[: C.MAX_TEXT_CHARS]
    if data.get("first"):
        stats.count("conversations")
    stats.count("questions_chat")
    async with _slots:
        loop = asyncio.get_running_loop()
        try:
            reply, source = await loop.run_in_executor(None, answer, text, prev)
        except Exception:
            logger.exception("[zse-chat] failed")
            return web.json_response({"error": "Model językowy chwilowo nie odpowiada. Spróbuj ponownie."}, status=503)
    logger.info(f"[zse-chat] {source}: {text!r}")
    return web.json_response({"answer": reply, "source": source}, headers={"Cache-Control": "no-store"},
                             dumps=lambda o: json.dumps(o, ensure_ascii=False))

"""Anonymous booth statistics: how many visitors talked to the avatar and what they asked about.

Only counters are stored (sessions, questions by input type, FAQ topic keys, LLM answers, refusals, "not heard").
Question texts are never saved, so the files hold no personal data. One JSON file per day in eval/stats/.
GET /zse/stats returns today's counters and the totals of all days.
A "conversation" is a run of questions from one visitor: it starts with the first question of a new session or
after a kiosk invitation (attract mode keeps one session open all day). Delete eval/stats/ to start from zero.
"""
import json
import os
import threading
import time
from collections import Counter
from pathlib import Path

from utils.logger import logger
from . import config as C

STATS_DIR = Path(os.environ.get("ZSE_STATS_DIR", C.ROOT / "eval" / "stats"))
_lock = threading.Lock()
_day = None
_c = Counter()
_last_save = 0.0


def _file(day):
    return STATS_DIR / f"{day}.json"


def _load(day):
    try:
        return Counter(json.loads(_file(day).read_text(encoding="utf-8")))
    except (OSError, ValueError):
        return Counter()


def _save_locked():
    global _last_save
    try:
        STATS_DIR.mkdir(parents=True, exist_ok=True)
        tmp = _file(_day).with_suffix(".tmp")
        tmp.write_text(json.dumps(dict(sorted(_c.items())), ensure_ascii=False, indent=1), encoding="utf-8")
        tmp.replace(_file(_day))
        _last_save = time.monotonic()
    except OSError:
        logger.warning("[zse-stats] could not save statistics", exc_info=True)


def count(name, n=1):
    """Add n to counter `name` (e.g. "conversations", "faq:kierunki") and save (events are a few per minute)."""
    global _day, _c
    today = time.strftime("%Y-%m-%d")
    with _lock:
        if today != _day:
            if _day is not None:
                _save_locked()
            _day, _c = today, _load(today)
        _c[name] += n
        _save_locked()


def flush():
    with _lock:
        if _day is not None:
            _save_locked()


def summary():
    """Today's counters and totals over all saved days, with FAQ topics sorted by popularity."""
    flush()
    total = Counter()
    days = sorted(p.stem for p in STATS_DIR.glob("*.json")) if STATS_DIR.exists() else []
    for d in days:
        total += _load(d)

    def shape(c):
        topics = sorted(((k[4:], v) for k, v in c.items() if k.startswith("faq:")), key=lambda kv: -kv[1])
        return {"conversations": c["conversations"], "questions": c["questions_voice"] + c["questions_text"] + c["questions_chat"],
                "questions_voice": c["questions_voice"], "questions_text": c["questions_text"],
                "questions_chat": c["questions_chat"],
                "answers_faq": sum(v for _, v in topics), "answers_llm": c["answers_llm"],
                "refusals": c["refusals"], "not_heard": c["not_heard"], "attract": c["attract"],
                "faq_topics": dict(topics)}

    today = time.strftime("%Y-%m-%d")
    return {"today": today, "day": shape(_load(today)), "total": shape(total), "days": days}


async def zse_stats(request):
    from aiohttp import web
    return web.json_response(summary(), headers={"Cache-Control": "no-store"},
                             dumps=lambda o: json.dumps(o, ensure_ascii=False, indent=1))

"""Retrieval over the school knowledge base (built by zse.kb_build). CPU only — no VRAM used."""
import json
import re
import threading
import time

import numpy as np

from utils.logger import logger
from . import config as C

INDEX = C.KB_DIR / "index"
MIN_SCORE = float(__import__("os").environ.get("RAG_MIN_SCORE", "0.80"))  # mmlw scores: relevant ~0.85+, unrelated ~0.70
MAX_CONTEXT_CHARS = 3600

_lock = threading.Lock()
_model = None
_emb = None
_chunks = None
_tokens = None
_bias = None

_STOP = set("""a aby ale albo bo by być czy dla do gdzie i ich im jak jaka jakie jaki jest kiedy kto która które który
ktora ktore ktory mi mnie może na nad nie o od po pod przez się sie są ta tak te tego to tu w we z za ze że czym co ile
jestem jesteś proszę powiedz chciałbym chciałabym możesz moge mogę szkoła szkole szkoły szkołę waszej waszym wasza""".split())


_YEAR = re.compile(r"\b(19[6-9]\d|20[0-4]\d)\b")


def _stems(text):
    return {w[:5] for w in re.findall(r"\w+", text.lower()) if len(w) > 2 and w not in _STOP}


def warm_up():
    global _model, _emb, _chunks, _tokens
    with _lock:
        if _model is not None:
            return
        if not (INDEX / "emb.npy").exists():
            logger.warning(f"[zse-rag] no index in {INDEX} — run: python -m zse.kb_build all")
            _model = False
            return
        from sentence_transformers import SentenceTransformer
        t = time.perf_counter()
        _emb = np.load(INDEX / "emb.npy")
        _chunks = [json.loads(l) for l in open(INDEX / "chunks.jsonl")]
        _tokens = [_stems(c["title"] + " " + c["text"]) for c in _chunks]
        # blank form templates ("……… / ......") are useless as answers
        global _bias
        # old EU-project regulations talk about "rekrutacja" too, but are not about joining the school
        old_project = re.compile(r"W-PROJEKCIE|Regulamin_Projektu|REGULAMIN-STAZY|Instrukcja_rekrutacyjna|"
                                 r"Regulamin%20rekrutacji|Regulamin rekrutacji uczni", re.I)
        # archive: page dates are unreliable (old pages get edited), so look at the years the text itself mentions.
        # A chunk whose newest year is > 3 years ago (e.g. a 2019 EU project) describes the past, not today's offer.
        # Years are collected per page (URL): the chunk listing a project's courses may not mention the year itself.
        this_year = int(time.strftime("%Y"))
        newest = {}
        for c in _chunks:
            yrs = [int(y) for y in _YEAR.findall(c["text"])]
            if yrs:
                newest[c["url"]] = max(newest.get(c["url"], 0), *yrs)
        for c in _chunks:
            y = newest.get(c["url"])
            c["archive"] = (not c.get("pinned")) and y is not None and y < this_year - 3
            c["newest_year"] = y
        logger.info(f"[zse-rag] archive chunks (newest year < {this_year - 3}): {sum(c['archive'] for c in _chunks)}")
        _bias = np.array([(-1.0 if (c["text"].count("…") + c["text"].count(".....") * 5) > 20 else 0.0)
                          + (0.03 if c.get("pinned") else 0.0)
                          + (-0.03 if c["archive"] else 0.0)
                          + (-0.04 if old_project.search(c["url"]) else 0.0) for c in _chunks], dtype=np.float32)
        import torch
        _model = SentenceTransformer(C.RAG_EMBED_MODEL, device="cpu", model_kwargs={"dtype": torch.float32})
        _model.encode(["zapytanie: test"], normalize_embeddings=True)
        logger.info(f"[zse-rag] {len(_chunks)} chunks loaded in {time.perf_counter()-t:.1f}s")


def search(query: str, k: int = None):
    k = k or C.RAG_TOP_K
    warm_up()
    if not _model:
        return []
    q = _model.encode([f"zapytanie: {query}"], normalize_embeddings=True)[0]
    sem = _emb @ q
    qs = _stems(query)
    if qs:
        lex = np.array([len(qs & t) / len(qs) for t in _tokens], dtype=np.float32)
        score = sem + 0.15 * lex + _bias
    else:
        score = sem + _bias
    order = np.argsort(-score)
    out, per_url = [], {}
    for i in order[: k * 5]:
        c = _chunks[i]
        key = c["url"] + "|" + c["title"]
        if per_url.get(key, 0) >= 2:
            continue
        per_url[key] = per_url.get(key, 0) + 1
        out.append((float(score[i]), c))
        if len(out) >= k:
            break
    return out


_FOLLOW_START = re.compile(r"^\s*(a|i|oraz|to|no|a co|a jak|a ile|a kiedy|a gdzie)\b", re.I)
_FOLLOW_PRON = re.compile(r"\b(tego|tym|tam|tej|ten|ta|tę|tych|nim|niej|nich|go|jego|jej|ich|tamt\w*)\b", re.I)


def _is_followup(q: str) -> bool:
    return len(q.split()) <= 7 and bool(_FOLLOW_START.search(q) or _FOLLOW_PRON.search(q))


def retrieve(query: str, prev_query: str = "", max_chars: int = MAX_CONTEXT_CHARS):
    """Returns (context_text, sources). Short follow-ups are expanded with the previous question."""
    t = time.perf_counter()
    q = query
    hits = search(query)
    if prev_query and _is_followup(query):      # follow-up ("a ile to trwa?") – add, don't replace
        q = prev_query + " | " + query
        seen = {id(c) for _, c in hits}
        hits += [(s - 0.02, c) for s, c in search(q) if id(c) not in seen]
        hits = sorted(hits, key=lambda h: -h[0])[: C.RAG_TOP_K]
    hits = [(s, c) for s, c in hits if s >= MIN_SCORE]
    hits.sort(key=lambda h: (not h[1].get("pinned"), -h[0]))   # curated facts first
    parts, sources, total = [], [], 0
    for i, (s, c) in enumerate(hits, 1):
        head = f"[{i}] {c['title']}" + (f" ({c['date']})" if c.get("date") and not c.get("archive") else "")
        if c.get("archive"):
            head += f" [ARCHIWUM – dotyczy roku {c['newest_year']} lub wcześniej]"
        block = f"{head}\n{c['text']}"
        if total + len(block) > max_chars:
            break
        parts.append(block)
        total += len(block)
        if c["title"] not in sources:
            sources.append(c["title"])
    logger.info(f"[zse-rag] {time.perf_counter()-t:.2f}s q={q!r} -> "
                + ", ".join(f"{s:.2f}:{c['title'][:30]}" for s, c in hits))
    return "\n\n".join(parts), sources

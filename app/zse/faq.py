"""Verified answers (knowledge/faq.md): if a question means the same as a FAQ entry, speak the curated answer
instead of letting the small LLM improvise. Matching uses the same Polish embedding model as RAG (CPU)."""
import re
import time

import numpy as np

from utils.logger import logger
from . import config as C
from . import rag

FAQ_FILE = C.KB_DIR / "faq.md"
MIN_SIM = float(__import__("os").environ.get("FAQ_MIN_SIM", "0.90"))

_entries = []      # [(key, answer)]
_qemb = None       # (n_questions, dim)
_qidx = []         # question -> entry index


def load():
    global _entries, _qemb, _qidx
    if not FAQ_FILE.exists():
        logger.warning(f"[zse-faq] {FAQ_FILE} not found")
        return
    t = time.perf_counter()
    _entries, questions, _qidx = [], [], []
    for block in re.split(r"\n(?=## )", FAQ_FILE.read_text()):
        if not block.startswith("## "):
            continue
        lines = block.strip().splitlines()
        key = lines[0][3:].strip()
        qs = [l[2:].strip() for l in lines[1:] if l.startswith("? ")]
        answer = " ".join(l.strip() for l in lines[1:] if l.strip() and not l.startswith(("? ", "#")))
        if qs and answer:
            for q in qs:
                questions.append(q)
                _qidx.append(len(_entries))
            _entries.append((key, answer))
    rag.warm_up()
    if rag._model and questions:
        _qemb = rag._model.encode([f"zapytanie: {q}" for q in questions], normalize_embeddings=True)
    logger.info(f"[zse-faq] {len(_entries)} answers / {len(questions)} questions in {time.perf_counter()-t:.1f}s")


def match(question: str):
    """Returns (key, answer, score) or None."""
    if _qemb is None or not question.strip():
        return None
    q = rag._model.encode([f"zapytanie: {question}"], normalize_embeddings=True)[0]
    sims = _qemb @ q
    i = int(np.argmax(sims))
    key, answer = _entries[_qidx[i]]
    logger.info(f"[zse-faq] best {key} {sims[i]:.3f} for {question!r}")
    return (key, answer, float(sims[i])) if sims[i] >= MIN_SIM else None

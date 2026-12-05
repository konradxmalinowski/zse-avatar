"""Curated answers from knowledge/faq.md: a question that means the same as an FAQ entry gets the written answer
instead of an LLM improvisation. Matching uses the RAG embedding model (CPU)."""
import re
import time

import numpy as np

from utils.logger import logger
from . import config as C
from . import logtext
from . import rag

FAQ_FILE = C.KB_DIR / "faq.md"
MIN_SIM = C.FAQ_MIN_SIM

_entries = []      # [(key, answer)]
_qemb = None       # (n_questions, dim)
_qidx = []         # question -> entry index


def parse_faq(text):
    """Parse faq.md into [(key, [questions], answer)]. Blocks start with "## key", questions with "? "."""
    out = []
    for block in re.split(r"\n(?=## )", text):
        if not block.startswith("## "):
            continue
        lines = block.strip().splitlines()
        key = lines[0][3:].strip()
        qs = [l[2:].strip() for l in lines[1:] if l.startswith("? ")]
        answer = " ".join(l.strip() for l in lines[1:] if l.strip() and not l.startswith(("? ", "#")))
        if qs and answer:
            out.append((key, qs, answer))
    return out


def load():
    global _entries, _qemb, _qidx
    if not FAQ_FILE.exists():
        logger.warning(f"[zse-faq] {FAQ_FILE} not found")
        return
    t = time.perf_counter()
    _entries, questions, _qidx = [], [], []
    for key, qs, answer in parse_faq(FAQ_FILE.read_text(encoding="utf-8")):
        for q in qs:
            questions.append(q)
            _qidx.append(len(_entries))
        _entries.append((key, answer))
    rag.warm_up()
    if rag._model and questions:
        _qemb = rag._model.encode([f"zapytanie: {q}" for q in questions], normalize_embeddings=True)
    logger.info(f"[zse-faq] {len(_entries)} answers / {len(questions)} questions in {time.perf_counter()-t:.1f}s")


def match(question: str):
    """Return (key, answer, score) for the closest FAQ question above MIN_SIM, else None."""
    if _qemb is None or not question.strip():
        return None
    q = rag._model.encode([f"zapytanie: {question}"], normalize_embeddings=True)[0]
    sims = _qemb @ q
    i = int(np.argmax(sims))
    key, answer = _entries[_qidx[i]]
    logger.info(f"[zse-faq] best {key} {sims[i]:.3f} for {logtext.shown(question)}")
    return (key, answer, float(sims[i])) if sims[i] >= MIN_SIM else None

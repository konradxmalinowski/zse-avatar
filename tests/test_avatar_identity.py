import os
import re
from pathlib import Path

import pytest

from zse import config as C
from zse.faq import parse_faq

FAQ_FILE = Path(__file__).resolve().parents[1] / "knowledge" / "faq.md"


@pytest.fixture(autouse=True)
def _default_identity():
    if any(v in os.environ for v in ("AVATAR_NAME", "GREETING", "ATTRACT_LINES")):
        pytest.skip("identity overridden by the environment")


def test_should_name_the_avatar_konrad_by_default():
    assert C.AVATAR_NAME == "Konrad"


def test_greeting_should_introduce_konrad_and_not_kuba():
    assert "Jestem Konrad" in C.GREETING
    assert "Kuba" not in C.GREETING


def test_system_prompt_should_use_the_name_and_admit_being_an_ai():
    assert "Jesteś Konrad," in C.SYSTEM_PROMPT
    assert "Kuba" not in C.SYSTEM_PROMPT
    assert "sztuczną inteligencją" in C.SYSTEM_PROMPT
    assert "android" not in C.SYSTEM_PROMPT.lower()


def test_attract_lines_should_not_mention_the_old_name():
    assert C.ATTRACT_LINES
    assert any("Konrad" in line for line in C.ATTRACT_LINES)
    assert not any("Kuba" in line for line in C.ATTRACT_LINES)


def test_faq_should_never_name_the_old_avatar():
    assert "Kuba" not in FAQ_FILE.read_text(encoding="utf-8")


def test_who_are_you_entry_should_answer_as_konrad_and_say_it_is_an_ai():
    entries = {key: (qs, answer) for key, qs, answer in parse_faq(FAQ_FILE.read_text(encoding="utf-8"))}
    questions, answer = entries["kim_jestes"]
    assert answer.startswith("Jestem Konrad")
    assert "sztuczną inteligencją" in answer
    assert "Czy jesteś androidem?" in questions and "Czy jesteś robotem?" in questions
    assert "wygenerowany" in answer
    assert not re.search(r"wyglądam|android|robot", answer, re.I)


def test_who_are_you_answer_should_be_short_sentences_for_reading_aloud():
    answer = parse_faq(FAQ_FILE.read_text(encoding="utf-8"))
    text = next(a for k, _, a in answer if k == "kim_jestes")
    sentences = [s for s in re.split(r"(?<=[.!?])\s+", text) if s]
    assert max(len(s.split()) for s in sentences) <= 20

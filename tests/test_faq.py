import re
from pathlib import Path

import pytest

from zse.faq import parse_faq

FAQ_FILE = Path(__file__).resolve().parents[1] / "knowledge" / "faq.md"
DASHES = ("\u2013", "\u2014")

SAMPLE = """# Header comment
# Format: ...

## kierunki
? Jakie macie kierunki?
? Czego można się uczyć?
Mamy sześć zawodów.
Druga linia odpowiedzi.

## staszic
<!-- note -->
? Kim był Staszic?
Patron szkoły.

## bez_pytan
Odpowiedź bez pytań.

## bez_odpowiedzi
? Pytanie bez odpowiedzi?
"""


class TestParseFaqSample:
    def test_should_parse_keys_questions_and_joined_answer(self):
        entries = parse_faq(SAMPLE)
        key, questions, answer = entries[0]
        assert key == "kierunki"
        assert questions == ["Jakie macie kierunki?", "Czego można się uczyć?"]
        assert answer == "Mamy sześć zawodów. Druga linia odpowiedzi."

    def test_should_skip_entries_without_questions_or_answer(self):
        assert [e[0] for e in parse_faq(SAMPLE)] == ["kierunki", "staszic"]

    def test_should_ignore_header_comments_before_first_entry(self):
        assert all("Header" not in e[2] and "Format" not in e[2] for e in parse_faq(SAMPLE))

    def test_should_return_empty_list_for_text_without_entries(self):
        assert parse_faq("just text\nno entries") == []


def _faq_headings(text):
    return re.findall(r"^## (.+)$", text, flags=re.M)


@pytest.fixture(scope="module")
def faq_text():
    return FAQ_FILE.read_text(encoding="utf-8")


@pytest.fixture(scope="module")
def entries(faq_text):
    return parse_faq(faq_text)


class TestRealFaq:
    def test_should_parse_every_heading_into_an_entry(self, faq_text, entries):
        headings = [h.strip() for h in _faq_headings(faq_text)]
        assert [e[0] for e in entries] == headings

    def test_should_have_unique_keys(self, entries):
        keys = [e[0] for e in entries]
        assert len(keys) == len(set(keys))

    def test_every_entry_should_have_key_question_and_answer(self, entries):
        assert entries
        for key, questions, answer in entries:
            assert key, "empty key"
            assert questions, f"{key}: no questions"
            assert all(q.strip() for q in questions), f"{key}: blank question"
            assert answer.strip(), f"{key}: empty answer"

    def test_questions_should_be_unique_across_entries(self, entries):
        seen = {}
        for key, questions, _ in entries:
            for q in questions:
                norm = q.strip().lower()
                assert norm not in seen or seen[norm] == key, f"{q!r} in both {seen[norm]} and {key}"
                seen[norm] = key

    def test_answers_should_not_contain_en_or_em_dash(self, entries):
        offenders = [key for key, _, answer in entries if any(d in answer for d in DASHES)]
        assert not offenders

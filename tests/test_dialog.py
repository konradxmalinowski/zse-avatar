import pytest

from zse import config as C
from zse import dialog
from zse.dialog import MAX_HISTORY, Dialog, _ground_numbers, _polish_answer

REFUSAL = dialog._REFUSAL
EN_DASH = "\u2013"
EM_DASH = "\u2014"


class FakeAvatar:
    def __init__(self):
        self.spoken = []
        self.flushed = 0

    def put_msg_txt(self, text, _event):
        self.spoken.append(text)

    def flush_talk(self):
        self.flushed += 1

    def is_speaking(self):
        return False


@pytest.fixture
def avatar():
    return FakeAvatar()


@pytest.fixture
def events():
    return []


@pytest.fixture
def dlg(avatar, events):
    return Dialog(avatar, events.append)


class TestPolishAnswerOpeners:
    @pytest.mark.parametrize("raw", [
        "Cześć! Mamy sześć kierunków.",
        "Hej, mamy sześć kierunków.",
        "Witaj! Mamy sześć kierunków.",
        "Dzień dobry! Mamy sześć kierunków.",
    ])
    def test_should_strip_greeting_opener(self, raw):
        assert _polish_answer(raw) == "Mamy sześć kierunków."

    def test_should_capitalise_first_letter_after_stripping_greeting(self):
        assert _polish_answer("Hej, mamy sześć kierunków.") == "Mamy sześć kierunków."

    def test_should_capitalise_lowercase_answer(self):
        assert _polish_answer("tak, mamy internat.") == "Tak, mamy internat."

    def test_should_not_strip_greeting_word_inside_sentence(self):
        assert _polish_answer("Uczniowie mówią hej na korytarzu.") == "Uczniowie mówią hej na korytarzu."

    @pytest.mark.parametrize("raw", ["Hejnał szkoły gra codziennie.", "Witamy w szkole.", "Cześćmy się zdziwili."])
    def test_should_not_cut_greeting_prefix_from_longer_word(self, raw):
        assert _polish_answer(raw) == raw

    def test_should_strip_witam_serdecznie_opener(self):
        assert _polish_answer("Witam serdecznie. Mamy kierunki.") == "Mamy kierunki."

    def test_should_return_empty_string_for_empty_answer(self):
        assert _polish_answer("") == ""


class TestPolishAnswerMetaTalk:
    @pytest.mark.parametrize("raw", [
        "Na podstawie kontekstu nie znam odpowiedzi.",
        "W dostarczonych materiałach nie ma tej informacji.",
        "Nie mam tego w mojej bazie.",
        "Informacji nie ma w dostępnych danych.",
        "Odpowiedź jest w nazwy plików z archiwum.",
    ])
    def test_should_replace_meta_talk_with_refusal(self, raw):
        assert _polish_answer(raw) == REFUSAL

    def test_should_keep_normal_answer(self):
        answer = "Mamy sześć zawodów w technikum."
        assert _polish_answer(answer) == answer


class TestPolishAnswerDashes:
    @pytest.mark.parametrize("raw, expected", [
        ("Mamy kierunki " + EN_DASH + " informatyk i elektronik.", "Mamy kierunki, informatyk i elektronik."),
        ("Mamy kierunki " + EM_DASH + " informatyk i elektronik.", "Mamy kierunki, informatyk i elektronik."),
        ("Mamy kierunki - informatyk i elektronik.", "Mamy kierunki, informatyk i elektronik."),
    ])
    def test_should_turn_spaced_dashes_into_comma(self, raw, expected):
        assert _polish_answer(raw) == expected

    @pytest.mark.parametrize("raw, expected", [
        ("Lekcje trwają 1" + EN_DASH + "3 godziny.", "Lekcje trwają 1-3 godziny."),
        ("Lekcje trwają 1" + EM_DASH + "3 godziny.", "Lekcje trwają 1-3 godziny."),
        ("Lekcje trwają 1 " + EN_DASH + " 3 godziny.", "Lekcje trwają 1-3 godziny."),
        ("Lekcje trwają 1 - 3 godziny.", "Lekcje trwają 1-3 godziny."),
    ])
    def test_should_turn_digit_ranges_into_plain_hyphen(self, raw, expected):
        assert _polish_answer(raw) == expected

    @pytest.mark.parametrize("word", ["e-mail", "Dolno-śląski", "biało-czerwony"])
    def test_should_leave_hyphenated_words_untouched(self, word):
        answer = f"To jest {word} przykład."
        assert _polish_answer(answer) == answer

    @pytest.mark.parametrize("raw", [
        "Tak " + EN_DASH + " " + EM_DASH + " nie.",
        EM_DASH + " Mamy kierunki.",
        "Mamy 5" + EN_DASH + "6 klas " + EM_DASH + " i internat " + EN_DASH + " bez opłat.",
    ])
    def test_should_never_emit_en_or_em_dash(self, raw):
        out = _polish_answer(raw)
        assert EN_DASH not in out
        assert EM_DASH not in out

    def test_should_not_leave_stray_comma_before_punctuation(self):
        assert _polish_answer("Mamy kierunki " + EN_DASH + ".") == "Mamy kierunki."


class TestGroundNumbers:
    def test_should_return_refusal_when_number_missing_from_source(self):
        assert _ground_numbers("Mamy 12 klas.", "W szkole jest 10 klas.") == REFUSAL

    def test_should_keep_answer_when_all_numbers_in_source(self):
        answer = "Mamy 10 klas i 3 pracownie."
        assert _ground_numbers(answer, "10 klas, 3 pracownie") == answer

    @pytest.mark.parametrize("answer, source", [
        ("Średnia to 8,5.", "wymagana średnia 8.5"),
        ("Średnia to 8.5.", "wymagana średnia 8,5"),
    ])
    def test_should_treat_comma_and_dot_decimals_as_equal(self, answer, source):
        assert _ground_numbers(answer, source) == answer

    def test_should_keep_answer_without_numbers(self):
        answer = "Zapraszamy do szkoły."
        assert _ground_numbers(answer, "") == answer

    def test_should_not_accept_number_that_is_only_a_prefix_of_source_number(self):
        assert _ground_numbers("Mamy 1 klasę.", "Mamy 10 klas.") == REFUSAL

    def test_should_accept_times_present_in_source(self):
        assert _ground_numbers("Lekcje od 7:45.", "Lekcje zaczynają się o 7:45") == "Lekcje od 7:45."

    def test_should_refuse_when_one_of_several_numbers_is_invented(self):
        assert _ground_numbers("Mamy 10 klas i 99 uczniów.", "10 klas") == REFUSAL


class TestSentenceEnd:
    @staticmethod
    def first(buf):
        m = Dialog._sentence_end(buf)
        return buf[:m.end()].strip() if m else None

    @pytest.mark.parametrize("buf", [
        "Mamy np. informatyka i elektronika.",
        "Szkoła jest przy ul. Wojska Polskiego w Zduńskiej Woli.",
        "Dyrektorem jest mgr Jan Kowalski i nikt inny.",
        "Pracuje tu dr hab. Anna Nowak od lat.",
    ])
    def test_should_not_end_sentence_on_abbreviation(self, buf):
        assert self.first(buf) is None

    def test_should_end_after_abbreviation_followed_by_real_sentence_end(self):
        assert self.first("Mamy np. informatyka. Dalej mówimy o czymś innym") == "Mamy np. informatyka."

    def test_should_not_split_decimal_number(self):
        assert self.first("Wersja 4.0 jest nowa") is None

    def test_should_not_split_date(self):
        assert self.first("Rekrutacja trwa do 21.05 włącznie") is None

    @pytest.mark.parametrize("buf, expected", [
        ("Mamy sześć kierunków. Drugie zdanie", "Mamy sześć kierunków."),
        ("Naprawdę świetnie! Dalej", "Naprawdę świetnie!"),
        ("Czy to prawda? Tak", "Czy to prawda?"),
        ("Koniec zdania!", "Koniec zdania!"),
        ("Czy to prawda?", "Czy to prawda?"),
    ])
    def test_should_find_real_sentence_end(self, buf, expected):
        assert self.first(buf) == expected

    def test_should_wait_for_more_text_when_buffer_ends_with_bare_period(self):
        assert self.first("Koniec zdania.") is None

    def test_should_return_none_for_text_without_terminator(self):
        assert self.first("zdanie bez końca") is None


class TestHistoryCap:
    def test_should_keep_all_messages_below_cap(self, dlg):
        dlg._remember({"role": "user", "content": "a"}, {"role": "assistant", "content": "b"})
        assert len(dlg.history) == 2

    def test_should_trim_oldest_messages_above_cap(self, dlg):
        for i in range(MAX_HISTORY):
            dlg._remember({"role": "user", "content": f"q{i}"}, {"role": "assistant", "content": f"a{i}"})
        assert len(dlg.history) == MAX_HISTORY
        assert dlg.history[-1] == {"role": "assistant", "content": f"a{MAX_HISTORY - 1}"}
        assert dlg.history[0]["content"] == f"q{MAX_HISTORY // 2}"

    def test_should_keep_exactly_cap_when_single_batch_exceeds_it(self, dlg):
        batch = [{"role": "user", "content": str(i)} for i in range(MAX_HISTORY + 5)]
        dlg._remember(*batch)
        assert [m["content"] for m in dlg.history] == [str(i) for i in range(5, MAX_HISTORY + 5)]


class TestSay:
    def test_should_speak_text_remember_it_and_emit_event(self, dlg, avatar, events):
        text = "Witaj w naszej szkole, zapytaj mnie o kierunki."
        dlg.say(text)
        assert " ".join(avatar.spoken) == text
        assert dlg.history == [{"role": "assistant", "content": text}]
        assert events == [{"type": "assistant", "text": text, "sources": []}]

    def test_should_split_several_sentences_into_separate_utterances(self, dlg, avatar):
        dlg.say("Mamy sześć kierunków. Zapraszamy na dzień otwarty.")
        assert avatar.spoken == ["Mamy sześć kierunków.", "Zapraszamy na dzień otwarty."]


class TestCancel:
    def test_should_invalidate_running_generation_and_flush_avatar(self, dlg, avatar):
        before = dlg.gen_id
        dlg.cancel()
        assert dlg.gen_id == before + 1
        assert avatar.flushed == 1

    def test_should_drop_speech_from_cancelled_generation(self, dlg, avatar):
        stale = dlg.gen_id
        dlg.cancel()
        dlg._say("To już nieaktualne.", stale)
        assert avatar.spoken == []


def test_refusal_mentions_configured_secretariat_phone():
    assert C.SECRETARIAT_PHONE_SPOKEN in REFUSAL


class FakeResponse:
    status_code = 200
    text = ""

    def raise_for_status(self):
        pass

    def json(self):
        return {"message": {"content": "Szkoła ma internat."}, "done_reason": "stop"}


def test_should_post_to_ollama_with_configured_timeout(dlg, events, monkeypatch):
    seen = {}

    def fake_post(url, json, timeout):
        seen["timeout"] = timeout
        return FakeResponse()

    monkeypatch.setattr(dialog.requests, "post", fake_post)
    monkeypatch.setattr(C, "LLM_TIMEOUT_S", 7.0)

    dlg.respond("Czy jest internat?", use_rag=False)

    assert seen["timeout"] == 7.0
    assert events[-1]["type"] == "assistant"


def test_should_apologise_without_leaking_error_when_ollama_times_out(dlg, avatar, events, monkeypatch):
    def fake_post(url, json, timeout):
        raise dialog.requests.exceptions.ReadTimeout("read timed out after 20s")

    monkeypatch.setattr(dialog.requests, "post", fake_post)

    dlg.respond("Czy jest internat?", use_rag=False)

    assert events[-1]["type"] == "error"
    assert "timed out" not in events[-1]["text"]
    assert any("problem techniczny" in s for s in avatar.spoken)

import pytest

from tts.piper import clean_for_speech

EN_DASH = "\u2013"
EM_DASH = "\u2014"


def test_should_replace_url_with_spoken_phrase():
    assert clean_for_speech("Wejdź na https://zse.zdunskawola.pl/rekrutacja teraz") == "Wejdź na stronę internetową teraz"


def test_should_replace_www_address_with_spoken_phrase():
    assert clean_for_speech("Zobacz www.zse.pl po szczegóły") == "Zobacz stronę internetową po szczegóły"


@pytest.mark.parametrize("raw, expected", [
    ("Jesteśmy ZSE.", "Jesteśmy zet es e."),
    ("Praktyki w UE.", "Praktyki w u e."),
    ("Kurs PLC i CNC.", "Kurs pe el ce i ce en ce."),
])
def test_should_spell_out_acronyms(raw, expected):
    assert clean_for_speech(raw) == expected


def test_should_not_touch_acronym_inside_longer_word():
    assert clean_for_speech("ZSEX") == "ZSEX"


@pytest.mark.parametrize("raw, expected", [
    ("w 2019r. zaczęliśmy", "w 2019 roku zaczęliśmy"),
    ("w 2019 r. zaczęliśmy", "w 2019 roku zaczęliśmy"),
])
def test_should_expand_year_abbreviation(raw, expected):
    assert clean_for_speech(raw) == expected


def test_should_drop_godz_abbreviation():
    assert clean_for_speech("od godz. 8 rano") == "od 8 rano"


def test_should_drop_zero_minutes_from_full_hour():
    assert clean_for_speech("o 8:00 rano") == "o 8 rano"


def test_should_split_hours_and_minutes_with_space():
    assert clean_for_speech("o 7:45 rano") == "o 7 45 rano"


@pytest.mark.parametrize("dash", [EN_DASH, EM_DASH])
def test_should_replace_long_dashes_with_commas(dash):
    out = clean_for_speech(f"Mamy kierunki{dash}informatyk")
    assert dash not in out
    assert out == "Mamy kierunki,informatyk"


def test_should_strip_markdown_characters():
    assert clean_for_speech("**Ważne** _uwaga_ # nagłówek `kod` > cytat | tabela") == "Ważne uwaga nagłówek kod cytat tabela"


def test_should_remove_emoji():
    assert clean_for_speech("Cześć \U0001F600 witaj") == "Cześć witaj"


def test_should_collapse_whitespace_and_trim():
    assert clean_for_speech("  a \n\n  b\t c  ") == "a b c"


def test_should_return_empty_string_for_markup_only_input():
    assert clean_for_speech("** __ ##") == ""


def test_should_leave_plain_polish_sentence_unchanged():
    sentence = "Technikum trwa pięć lat i kończy się maturą."
    assert clean_for_speech(sentence) == sentence

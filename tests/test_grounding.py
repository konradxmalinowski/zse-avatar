import pytest

from zse.dialog import _REFUSAL, _ground_numbers
from zse.grounding import number_words


class TestNumberWords:
    @pytest.mark.parametrize("text, expected", [
        ("dwadzieścia pięć", {"25"}),
        ("sto pięćdziesiąt punktów", {"150"}),
        ("dwa tysiące pięćset złotych", {"2500"}),
        ("tysiąc", {"1000"}),
        ("czterysta osiemdziesiąt", {"480"}),
        ("pięć procent", {"5"}),
        ("o dwudziestu pięciu uczniach", {"25"}),
        ("na czwartym piętrze", {"4"}),
        ("o ósmej rano", {"8"}),
        ("sto", {"100"}),
        ("trzydzieści", {"30"}),
        ("siedemnaście", {"17"}),
        ("dziewięćdziesiąt dziewięć", {"99"}),
    ])
    def test_should_read_number_words(self, text, expected):
        assert number_words(text) == expected

    @pytest.mark.parametrize("text", [
        "Jeden z kierunków to informatyka.",
        "To jedna z najlepszych szkół.",
        "W pierwszej kolejności zapraszamy.",
        "Drugi dzień otwarty.",
        "Mamy piec w pracowni.",
        "W piątek jest dzień otwarty.",
        "Czwartek to dobry dzień.",
        "Mamy trzeciego marca spotkanie.",
        "Tak, to prawda.",
    ])
    def test_should_ignore_ordinary_words(self, text):
        assert number_words(text) == set()


class TestGroundNumbersFromContextOnly:
    def test_should_not_confirm_threshold_typed_by_the_visitor(self):
        assert _ground_numbers("Tak, próg to 150 punktów.", "Rekrutacja trwa do czerwca.") == _REFUSAL

    def test_should_catch_threshold_written_in_words(self):
        assert _ground_numbers("Próg wynosi sto pięćdziesiąt punktów.", "Rekrutacja trwa do czerwca.") == _REFUSAL

    def test_should_accept_figure_that_is_in_the_context(self):
        answer = "Próg wynosi 150 punktów."
        assert _ground_numbers(answer, "Próg: 150 punktów") == answer

    def test_should_accept_words_matching_digits_in_context(self):
        answer = "Próg wynosi sto pięćdziesiąt punktów."
        assert _ground_numbers(answer, "Próg: 150 punktów") == answer

    def test_should_accept_digits_matching_words_in_context(self):
        answer = "Próg wynosi 150 punktów."
        assert _ground_numbers(answer, "Próg to sto pięćdziesiąt punktów") == answer

    def test_should_refuse_wrong_number_in_words(self):
        assert _ground_numbers("Mamy dwadzieścia pięć klas.", "Mamy 24 klasy.") == _REFUSAL

    def test_should_accept_percent_in_words(self):
        answer = "Pięć procent uczniów jedzie na Erasmusa."
        assert _ground_numbers(answer, "5% uczniów wyjeżdża") == answer

    def test_should_accept_hour_spoken_as_ordinal_word(self):
        answer = "Lekcje zaczynają się o ósmej."
        assert _ground_numbers(answer, "Lekcje: 8:00 - 8:45") == answer

    def test_should_refuse_ordinal_word_not_in_context(self):
        assert _ground_numbers("Spotkanie jest na piątym piętrze.", "Dzień otwarty w maju.") == _REFUSAL

    def test_should_read_thousands_with_space(self):
        assert _ground_numbers("Kurs kosztuje 1 500 zł.", "Cena kursu: 1500 zł") == "Kurs kosztuje 1 500 zł."

    def test_should_keep_phone_numbers_written_in_groups(self):
        answer = "Zadzwoń pod 43 823 31 59."
        assert _ground_numbers(answer, "Telefon: 43 823 31 59") == answer

    def test_should_keep_spoken_phone_when_context_has_digits(self):
        answer = "Zadzwoń: czterdzieści trzy, osiemset dwadzieścia trzy, trzydzieści jeden, pięćdziesiąt dziewięć."
        assert _ground_numbers(answer, "Telefon: 43 823 31 59") == answer

    def test_should_leave_lone_jeden_alone(self):
        answer = "To jeden z naszych kierunków."
        assert _ground_numbers(answer, "") == answer

    def test_should_still_refuse_number_word_with_empty_context(self):
        assert _ground_numbers("Mamy osiem pracowni.", "") == _REFUSAL

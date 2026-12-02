import pytest

from zse import rag


class TestIsFollowup:
    @pytest.mark.parametrize("question", [
        "a ile to trwa?",
        "A kiedy?",
        "i co dalej",
        "Co on tam robi?",
        "Ile kosztuje tam dojazd",
    ])
    def test_should_detect_short_dependent_question(self, question):
        assert rag._is_followup(question) is True

    @pytest.mark.parametrize("question", [
        "Jakie macie kierunki w szkole?",
        "Kiedy jest Dzień Patrona?",
        "Czy jest internat?",
    ])
    def test_should_not_flag_standalone_question(self, question):
        assert rag._is_followup(question) is False

    def test_should_not_flag_long_question_even_with_pronoun(self):
        assert rag._is_followup("a czy mógłbyś mi dokładnie opowiedzieć o tym wszystkim") is False

    def test_should_accept_exactly_seven_words(self):
        assert rag._is_followup("a ile trwa nauka w technikum tutaj") is True

    def test_should_reject_eight_words(self):
        assert rag._is_followup("a ile trwa nauka w technikum tutaj naprawdę") is False


class TestStems:
    def test_should_truncate_words_to_five_chars_and_lowercase(self):
        assert rag._stems("Kierunki Informatyka") == {"kieru", "infor"}

    def test_should_drop_stop_words(self):
        assert rag._stems("jakie macie kierunki w szkole") == {"macie", "kieru"}

    def test_should_drop_words_of_two_chars_or_less(self):
        assert rag._stems("ab cd xyz") == {"xyz"}

    def test_should_treat_inflections_with_common_prefix_as_one_stem(self):
        assert rag._stems("informatyk") == rag._stems("informatyka") == rag._stems("informatykiem")

    def test_should_return_empty_set_for_empty_text(self):
        assert rag._stems("") == set()

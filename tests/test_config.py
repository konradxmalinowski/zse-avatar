import pytest

from zse.config import _env

VAR = "ZSE_TEST_SETTING"


@pytest.fixture(autouse=True)
def _clean_env(monkeypatch):
    monkeypatch.delenv(VAR, raising=False)


def test_should_return_default_when_variable_is_unset():
    default = ["same", "object"]
    assert _env(VAR, default) is default


def test_should_pass_string_through_unchanged(monkeypatch):
    monkeypatch.setenv(VAR, "qwen3.5:4b")
    assert _env(VAR, "other") == "qwen3.5:4b"


def test_should_convert_to_int_when_default_is_int(monkeypatch):
    monkeypatch.setenv(VAR, "4096")
    result = _env(VAR, 1)
    assert result == 4096
    assert isinstance(result, int)


def test_should_convert_to_float_when_default_is_float(monkeypatch):
    monkeypatch.setenv(VAR, "0.25")
    result = _env(VAR, 0.1)
    assert result == 0.25
    assert isinstance(result, float)


@pytest.mark.parametrize("raw", ["1", "true", "yes", "TRUE", "Yes", "  true  "])
def test_should_parse_truthy_bool_values(monkeypatch, raw):
    monkeypatch.setenv(VAR, raw)
    assert _env(VAR, False) is True


@pytest.mark.parametrize("raw", ["0", "false", "no", "off", "", "2", "enabled"])
def test_should_treat_everything_else_as_false(monkeypatch, raw):
    monkeypatch.setenv(VAR, raw)
    assert _env(VAR, True) is False


@pytest.mark.parametrize("default, raw", [(1, "abc"), (1, "7.5"), (1, ""), (0.5, "fast")])
def test_should_raise_value_error_naming_variable_on_bad_value(monkeypatch, default, raw):
    monkeypatch.setenv(VAR, raw)
    with pytest.raises(ValueError) as exc:
        _env(VAR, default)
    message = str(exc.value)
    assert VAR in message
    assert repr(raw) in message
    assert type(default).__name__ in message


def test_should_have_kiosk_timeouts_as_floats():
    from zse import config as C
    assert C.LLM_TIMEOUT_S == 20.0
    assert C.HEALTH_MAX_FRAME_AGE_S == 10.0


def test_should_parse_new_timeouts_from_environment(monkeypatch):
    monkeypatch.setenv("LLM_TIMEOUT_S", "7")
    assert _env("LLM_TIMEOUT_S", 20.0) == 7.0
    monkeypatch.setenv("HEALTH_MAX_FRAME_AGE_S", "soon")
    with pytest.raises(ValueError, match="HEALTH_MAX_FRAME_AGE_S"):
        _env("HEALTH_MAX_FRAME_AGE_S", 10.0)


def test_attract_lines_should_be_short_spoken_sentences():
    from zse.config import ATTRACT_LINES
    assert len(ATTRACT_LINES) >= 3
    for line in ATTRACT_LINES:
        assert 20 <= len(line) <= 160, line
        assert line[-1] in ".!?", line

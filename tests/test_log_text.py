import logging

import pytest

from zse import config as C
from zse import logtext


def test_should_log_only_the_length_by_default(monkeypatch):
    monkeypatch.setattr(C, "LOG_TEXT", False)
    assert logtext.shown("Ile kosztuje internat?") == "<22 zn.>"
    assert "internat" not in logtext.shown("Ile kosztuje internat?")


def test_should_show_the_text_like_before_when_enabled(monkeypatch):
    monkeypatch.setattr(C, "LOG_TEXT", True)
    assert logtext.shown("Cześć") == "'Cześć'"


def test_should_not_fail_on_non_strings(monkeypatch):
    monkeypatch.setattr(C, "LOG_TEXT", False)
    assert logtext.shown(None) == "<0 zn.>"


def test_log_text_should_be_off_unless_the_environment_says_so(monkeypatch):
    assert C._env("ZSE_TEST_LOG_TEXT", False) is False
    monkeypatch.setenv("ZSE_TEST_LOG_TEXT", "1")
    assert C._env("ZSE_TEST_LOG_TEXT", False) is True


@pytest.fixture
def log(caplog):
    caplog.set_level(logging.DEBUG, logger="zse-test")
    return caplog


def _chat_log(monkeypatch, log, flag):
    import asyncio

    from zse import chat
    pytest.importorskip("aiohttp")
    from aiohttp import web
    from aiohttp.test_utils import TestClient, TestServer

    monkeypatch.setattr(C, "LOG_TEXT", flag)
    monkeypatch.setattr(chat, "_limiter", chat.access.SlidingWindow(0))
    monkeypatch.setattr(chat, "answer", lambda text, prev="": ("Odpowiedź tajna", "llm"))

    async def main():
        app = web.Application()
        app.router.add_post("/zse/chat", chat.zse_chat)
        async with TestClient(TestServer(app)) as client:
            await client.post("/zse/chat", json={"text": "Jestem Ania z klasy 2b"})
    asyncio.run(main())
    return "\n".join(r.getMessage() for r in log.records if "[zse-chat]" in r.getMessage())


def test_chat_should_not_log_the_question_or_answer_by_default(monkeypatch, log):
    text = _chat_log(monkeypatch, log, False)
    assert "[zse-chat] llm" in text
    assert "Ania" not in text and "tajna" not in text


def test_chat_should_log_the_question_when_enabled(monkeypatch, log):
    assert "Ania z klasy 2b" in _chat_log(monkeypatch, log, True)

import asyncio
import json

import pytest

from zse import chat, stats
from zse.access import SlidingWindow

aiohttp = pytest.importorskip("aiohttp", reason="handler tests need aiohttp")


@pytest.fixture
def client_for(monkeypatch, tmp_path):
    from aiohttp import web
    from aiohttp.test_utils import TestClient, TestServer

    monkeypatch.setattr(stats, "STATS_DIR", tmp_path)
    monkeypatch.setattr(chat, "_limiter", SlidingWindow(3, 60))
    monkeypatch.setattr(chat, "_slots", asyncio.Semaphore(2))
    monkeypatch.setattr(chat, "answer", lambda text, prev="": (f"echo {len(text)}", "llm"))

    def run(scenario):
        async def main():
            app = web.Application()
            app.router.add_post("/zse/chat", chat.zse_chat)
            async with TestClient(TestServer(app)) as client:
                return await scenario(client)
        return asyncio.run(main())
    return run


def test_should_answer_a_normal_question(client_for):
    async def scenario(c):
        r = await c.post("/zse/chat", json={"text": "Jakie kierunki?"})
        return r.status, await r.json()
    assert client_for(scenario) == (200, {"answer": "echo 15", "source": "llm"})


def test_should_return_413_for_a_body_over_the_cap(client_for, monkeypatch):
    monkeypatch.setattr(chat.C, "CHAT_MAX_BODY_BYTES", 200)

    async def scenario(c):
        big = await c.post("/zse/chat", json={"text": "a" * 300})
        async def parts():
            for part in (b'{"text": "', b"a" * 300, b'"}'):
                yield part
        chunked = await c.post("/zse/chat", data=parts(), headers={"Content-Type": "application/json"})
        return big.status, chunked.status
    assert client_for(scenario) == (413, 413)


def test_should_cut_the_question_to_the_text_limit(client_for, monkeypatch):
    monkeypatch.setattr(chat.C, "MAX_TEXT_CHARS", 20)

    async def scenario(c):
        r = await c.post("/zse/chat", json={"text": "a" * 100})
        return (await r.json())["answer"]
    assert client_for(scenario) == "echo 20"


def test_should_return_429_with_retry_after_over_the_rate_limit(client_for):
    async def scenario(c):
        statuses = [(await c.post("/zse/chat", json={"text": "x"})).status for _ in range(3)]
        r = await c.post("/zse/chat", json={"text": "x"})
        return statuses, r.status, int(r.headers["Retry-After"]), (await r.json())["error"]
    statuses, status, retry, error = client_for(scenario)
    assert statuses == [200, 200, 200]
    assert status == 429 and 1 <= retry <= 61 and error


def test_should_return_503_with_retry_after_when_both_slots_are_busy(client_for, monkeypatch):
    async def scenario(c):
        await chat._slots.acquire()
        await chat._slots.acquire()
        r = await c.post("/zse/chat", json={"text": "x"})
        return r.status, r.headers.get("Retry-After")
    assert client_for(scenario) == (503, "5")


def test_should_not_queue_behind_busy_slots_or_count_the_rejected_question(client_for, tmp_path):
    async def scenario(c):
        await chat._slots.acquire()
        await chat._slots.acquire()
        await c.post("/zse/chat", json={"text": "x"})
    client_for(scenario)
    assert not list(tmp_path.glob("*.json"))


@pytest.mark.parametrize("body", [b"not json", b"[1]", b'{"text": ""}', b'{"text": 5}'])
def test_should_keep_returning_400_for_bad_requests(client_for, body):
    async def scenario(c):
        return (await c.post("/zse/chat", data=body, headers={"Content-Type": "application/json"})).status
    assert client_for(scenario) == 400


def test_should_respond_in_utf8_json(client_for):
    async def scenario(c):
        r = await c.post("/zse/chat", json={"text": "zażółć"})
        return json.loads(await r.read())["answer"]
    assert client_for(scenario) == "echo 6"

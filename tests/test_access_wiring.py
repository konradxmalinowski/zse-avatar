import asyncio

import pytest

from zse import access
from zse.access import Policy

aiohttp = pytest.importorskip("aiohttp", reason="wiring tests need aiohttp")
aiohttp_cors = pytest.importorskip("aiohttp_cors", reason="wiring tests need aiohttp_cors")

POLICY = Policy()
AVATAR = Policy(allow_remote_avatar=True)
SITE = Policy(chat_origins=frozenset({"https://www.zse.example"}))


def _run(policy, scenario, peer="10.0.0.5", own="192.168.1.2"):
    """Start an app shaped like LiveTalking (guard first, then routes, then aiohttp_cors on everything)."""
    from aiohttp import web
    from aiohttp.test_utils import TestClient, TestServer

    async def ok(request):
        return web.json_response({"ok": True})

    async def main():
        app = web.Application()
        access.install(app, policy)
        for method, path in (("POST", "/human"), ("DELETE", "/api/avatar/x"), ("GET", "/api/admin/sessions"),
                             ("POST", "/offer"), ("GET", "/zse/index.html"), ("GET", "/zse/health"),
                             ("POST", "/zse/chat"), ("GET", "/zse/stats")):
            app.router.add_route(method, path, ok)
        cors = aiohttp_cors.setup(app, defaults={"*": aiohttp_cors.ResourceOptions(
            allow_credentials=True, expose_headers="*", allow_headers="*")})
        for route in list(app.router.routes()):
            cors.add(route)
        async with TestClient(TestServer(app)) as client:
            return await scenario(client)

    real = access._peer
    access._peer = lambda request: (peer, own)
    try:
        return asyncio.run(main())
    finally:
        access._peer = real


class TestWiring:
    def test_should_refuse_control_routes_from_a_remote_address(self):
        async def scenario(c):
            out = {}
            for method, path in (("POST", "/human"), ("DELETE", "/api/avatar/x"), ("GET", "/api/admin/sessions"),
                                 ("POST", "/offer"), ("GET", "/zse/stats"), ("GET", "/nope")):
                r = await c.request(method, path, headers={"Origin": "https://evil.example"})
                out[(method, path)] = (r.status, await r.read(), r.headers.get("Access-Control-Allow-Origin"))
            return out
        for key, (status, body, cors) in _run(POLICY, scenario).items():
            assert (status, body, cors) == (403, b"", None), key

    def test_should_serve_chat_pages_and_health_to_a_remote_address(self):
        async def scenario(c):
            return [(await c.get("/zse/index.html")).status, (await c.get("/zse/health")).status,
                    (await c.post("/zse/chat", json={"text": "x"})).status]
        assert _run(POLICY, scenario) == [200, 200, 200]

    def test_should_open_the_avatar_route_only_when_enabled(self):
        async def scenario(c):
            return (await c.post("/offer", json={})).status
        assert _run(POLICY, scenario) == 403
        assert _run(AVATAR, scenario) == 200

    def test_should_leave_local_behaviour_untouched(self):
        async def scenario(c):
            r = await c.post("/human", json={}, headers={"Origin": "http://localhost:3000"})
            return r.status, r.headers.get("Access-Control-Allow-Origin")
        status, cors = _run(POLICY, scenario, peer="127.0.0.1")
        assert status == 200
        assert cors == "http://localhost:3000"

    def test_should_treat_loopback_behind_a_proxy_as_remote(self):
        async def scenario(c):
            return (await c.post("/human", json={}, headers={"X-Forwarded-For": "203.0.113.9"})).status
        assert _run(POLICY, scenario, peer="127.0.0.1") == 403

    def test_should_never_send_wildcard_cors_to_remote_clients(self):
        async def scenario(c):
            r = await c.post("/zse/chat", json={}, headers={"Origin": "https://evil.example"})
            h = await c.get("/zse/index.html", headers={"Origin": "https://evil.example"})
            return r.status, dict(r.headers), dict(h.headers)
        status, chat_headers, page_headers = _run(POLICY, scenario)
        assert status == 403
        assert not [k for k in {**chat_headers, **page_headers} if k.lower().startswith("access-control-")]

    def test_should_allow_the_configured_site_to_call_the_chat_without_credentials(self):
        async def scenario(c):
            origin = {"Origin": "https://www.zse.example"}
            pre = await c.options("/zse/chat", headers={**origin, "Access-Control-Request-Method": "POST"})
            post = await c.post("/zse/chat", json={"text": "x"}, headers=origin)
            return pre.status, dict(pre.headers), post.status, dict(post.headers)
        pre_status, pre_h, post_status, post_h = _run(SITE, scenario)
        assert pre_status == 204 and post_status == 200
        for h in (pre_h, post_h):
            assert h["Access-Control-Allow-Origin"] == "https://www.zse.example"
            assert "Access-Control-Allow-Credentials" not in h
        assert pre_h["Access-Control-Allow-Methods"] == "POST, OPTIONS"

    def test_should_refuse_a_cross_site_chat_post_from_an_unlisted_site(self):
        async def scenario(c):
            return (await c.post("/zse/chat", json={"text": "x"}, headers={"Origin": "https://evil.example"})).status
        assert _run(SITE, scenario) == 403

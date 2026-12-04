import asyncio
from pathlib import Path

import pytest

from zse import caching
from zse.caching import cache_control_for


@pytest.mark.parametrize("path, content_type", [
    ("/zse/index.html", "text/html"),
    ("/zse/czat.html", "text/html; charset=utf-8"),
    ("/zse/app.js", "text/javascript"),
    ("/zse/app.js", "application/javascript"),
    ("/zse/style.css", "text/css"),
    ("/zse/sub/page.html", "TEXT/HTML"),
])
def test_should_revalidate_html_js_css_under_zse(path, content_type):
    assert cache_control_for(path, content_type) == "no-cache"


@pytest.mark.parametrize("path, content_type", [
    ("/zse/logo.png", "image/png"),
    ("/zse/avatar.webp", "image/webp"),
    ("/zse/font.woff2", "font/woff2"),
    ("/zse/health", "application/json"),
    ("/zse/anything", None),
])
def test_should_leave_other_content_types_alone(path, content_type):
    assert cache_control_for(path, content_type) is None


@pytest.mark.parametrize("path", ["/api/admin/config", "/zsex/app.js", "/other.html", "/webrtcapi.js"])
def test_should_ignore_paths_outside_zse(path):
    assert cache_control_for(path, "text/html") is None


def test_should_not_override_existing_cache_control():
    assert cache_control_for("/zse/health", "text/html", current="no-store") is None


@pytest.mark.parametrize("path", ["/", "/zse", "/zse/"])
def test_should_revalidate_entry_redirects(path):
    assert cache_control_for(path, "text/plain", status=302) == "no-cache"


def test_should_not_touch_non_redirect_responses_on_entry_path():
    assert cache_control_for("/", "application/json", status=200) is None


def test_should_set_headers_through_aiohttp_app(tmp_path: Path):
    web = pytest.importorskip("aiohttp.web")
    from aiohttp.test_utils import TestClient, TestServer

    (tmp_path / "index.html").write_text("<p>hi</p>", encoding="utf-8")
    (tmp_path / "app.js").write_text("1;", encoding="utf-8")
    (tmp_path / "logo.png").write_bytes(b"\x89PNG\r\n")

    async def health(_request):
        return web.json_response({"ok": True}, headers={"Cache-Control": "no-store"})

    async def to_client(_request):
        raise web.HTTPFound("/zse/index.html")

    async def go():
        app = web.Application()
        app.router.add_get("/", to_client)
        app.router.add_get("/zse/health", health)
        app.router.add_static("/zse", tmp_path)
        caching.install(app)
        async with TestClient(TestServer(app)) as client:
            html = await client.get("/zse/index.html")
            js = await client.get("/zse/app.js")
            png = await client.get("/zse/logo.png")
            api = await client.get("/zse/health")
            root = await client.get("/", allow_redirects=False)
            etag = html.headers["ETag"]
            cached = await client.get("/zse/index.html", headers={"If-None-Match": etag})
            return html, js, png, api, root, cached

    html, js, png, api, root, cached = asyncio.run(go())

    assert html.headers["Cache-Control"] == "no-cache"
    assert js.headers["Cache-Control"] == "no-cache"
    assert "Cache-Control" not in png.headers
    assert api.headers["Cache-Control"] == "no-store"
    assert root.status == 302 and root.headers["Cache-Control"] == "no-cache"
    assert "ETag" in html.headers and "Last-Modified" in html.headers
    assert cached.status == 304

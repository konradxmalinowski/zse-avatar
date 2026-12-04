import asyncio
import types

import pytest

from zse import poster


@pytest.fixture
def bundled(tmp_path):
    f = tmp_path / "bundled.jpg"
    f.write_bytes(b"bundled")
    return f


@pytest.fixture
def avatars(tmp_path):
    d = tmp_path / "avatars"
    (d / "zse_android1").mkdir(parents=True)
    (d / "zse_android1" / "poster.jpg").write_bytes(b"android")
    (d / "zse_kuba3").mkdir()
    return d


class TestPickPoster:
    def test_should_serve_the_poster_of_the_active_avatar(self, avatars, bundled):
        assert poster.pick_poster("zse_android1", avatars, bundled) == avatars / "zse_android1" / "poster.jpg"

    def test_should_fall_back_when_the_avatar_has_no_poster(self, avatars, bundled):
        assert poster.pick_poster("zse_kuba3", avatars, bundled) == bundled

    def test_should_fall_back_for_an_unknown_or_empty_avatar(self, avatars, bundled):
        assert poster.pick_poster("nope", avatars, bundled) == bundled
        assert poster.pick_poster("", avatars, bundled) == bundled
        assert poster.pick_poster(None, avatars, bundled) == bundled

    @pytest.mark.parametrize("avatar_id", ["../zse_android1", "zse_android1/../zse_android1", "/etc", ".."])
    def test_should_not_follow_ids_that_leave_the_avatar_directory(self, avatars, bundled, avatar_id):
        assert poster.pick_poster(avatar_id, avatars, bundled) == bundled


class TestActiveAvatarId:
    def test_should_prefer_the_id_the_server_was_started_with(self):
        opt = types.SimpleNamespace(avatar_id="zse_android1")
        assert poster.active_avatar_id(opt, {"AVATAR_ID": "zse_kuba3"}) == "zse_android1"

    def test_should_fall_back_to_the_environment(self):
        assert poster.active_avatar_id(None, {"AVATAR_ID": "zse_kuba3"}) == "zse_kuba3"
        assert poster.active_avatar_id(types.SimpleNamespace(avatar_id=""), {"AVATAR_ID": "x"}) == "x"

    def test_should_return_empty_without_any_source(self):
        assert poster.active_avatar_id(None, {}) == ""


def test_bundled_poster_should_exist_in_the_repo():
    assert poster.BUNDLED.is_file()


def test_explicit_route_should_win_over_the_static_route_added_later(tmp_path):
    web = pytest.importorskip("aiohttp.web")
    from aiohttp.test_utils import make_mocked_request

    app = web.Application()
    app.router.add_get("/zse/poster.jpg", poster.zse_poster)
    app.router.add_static("/", path=str(tmp_path))
    request = make_mocked_request("GET", "/zse/poster.jpg?v=2", app=app)
    match = asyncio.run(app.router.resolve(request))
    assert match.handler is poster.zse_poster


def test_handler_should_serve_the_file_with_no_cache(tmp_path, monkeypatch, bundled):
    web = pytest.importorskip("aiohttp.web")
    monkeypatch.setattr(poster, "BUNDLED", bundled)
    monkeypatch.setattr(poster, "AVATARS_DIR", tmp_path / "none")
    request = types.SimpleNamespace(app={"opt": types.SimpleNamespace(avatar_id="x")})
    response = asyncio.run(poster.zse_poster(request))
    assert isinstance(response, web.FileResponse)
    assert response.headers["Cache-Control"] == "no-cache"

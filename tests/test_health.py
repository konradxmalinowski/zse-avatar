import asyncio
import json
import types

import pytest

from zse import config as C
from zse import health


class FakeOutput:
    def __init__(self):
        self.frames = []

    def push_video_frame(self, frame):
        self.frames.append(frame)


def make_avatar():
    return types.SimpleNamespace(output=FakeOutput())


@pytest.fixture
def clock(monkeypatch):
    now = [1000.0]
    monkeypatch.setattr(health.time, "monotonic", lambda: now[0])
    return now


def test_should_default_to_ten_seconds_frame_age_limit():
    assert C.HEALTH_MAX_FRAME_AGE_S == 10.0


def test_should_be_healthy_without_sessions():
    status, body = health.build_report([], uptime_s=42.7, max_age_s=10)
    assert status == 200
    assert body == {"status": "ok", "uptime_s": 42, "sessions": 0, "last_frame_age_s": None}


def test_should_be_healthy_when_frames_are_fresh():
    status, body = health.build_report([0.04, 1.2], uptime_s=5, max_age_s=10)
    assert status == 200
    assert body["status"] == "ok"
    assert body["sessions"] == 2
    assert body["last_frame_age_s"] == 1.2


def test_should_return_503_when_any_session_is_stalled():
    status, body = health.build_report([0.1, 12.34], uptime_s=5, max_age_s=10)
    assert status == 503
    assert body["status"] == "stalled"
    assert body["last_frame_age_s"] == 12.3


def test_should_treat_age_equal_to_limit_as_healthy():
    status, _ = health.build_report([10.0], uptime_s=5, max_age_s=10)
    assert status == 200


def test_should_ignore_untracked_sessions_but_count_them():
    status, body = health.build_report([None, 0.5], uptime_s=5, max_age_s=10)
    assert status == 200
    assert body["sessions"] == 2
    assert body["last_frame_age_s"] == 0.5


def test_should_have_no_age_when_no_session_is_measurable():
    status, body = health.build_report([None], uptime_s=5, max_age_s=10)
    assert status == 200
    assert body["last_frame_age_s"] is None


def test_should_stamp_frames_and_forward_them(clock):
    avatar = make_avatar()
    output = avatar.output
    health.track_frames(avatar)
    clock[0] += 3
    assert health.frame_age(avatar, clock[0]) == 3
    avatar.output.push_video_frame("frame-1")
    assert output.frames == ["frame-1"]
    assert health.frame_age(avatar, clock[0]) == 0


def test_should_age_when_no_frames_arrive(clock):
    avatar = make_avatar()
    health.track_frames(avatar)
    clock[0] += 25
    assert health.frame_age(avatar, clock[0]) == 25


def test_should_wrap_output_only_once(clock):
    avatar = make_avatar()
    health.track_frames(avatar)
    first = avatar.output.push_video_frame
    clock[0] += 5
    health.track_frames(avatar)
    assert avatar.output.push_video_frame is first
    assert health.frame_age(avatar, clock[0]) == 5


def test_should_skip_sessions_without_video_output():
    avatar = types.SimpleNamespace(output=None)
    health.track_frames(avatar)
    assert health.frame_age(avatar, 1.0) is None


def test_should_serve_503_json_for_stalled_session(monkeypatch, clock):
    pytest.importorskip("aiohttp")
    stalled = make_avatar()
    health.track_frames(stalled)
    clock[0] += 30
    monkeypatch.setattr(health, "session_manager", types.SimpleNamespace(sessions={"a": stalled, "b": None}))

    response = asyncio.run(health.zse_health(None))

    assert response.status == 503
    body = json.loads(response.text)
    assert body["status"] == "stalled"
    assert body["sessions"] == 1
    assert response.headers["Cache-Control"] == "no-store"

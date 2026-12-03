"""GET /zse/health for the start.sh watchdog and the Docker HEALTHCHECK.

Measures the age of the last video frame the render loop pushed (silent frames included), so a hung inference
or encoder thread shows up even though the process and port stay alive.
"""
import time

from server.session_manager import session_manager
from . import config as C

_STARTED = time.monotonic()
_ATTR = "_zse_last_frame"


def track_frames(avatar):
    """Stamp the time of every video frame on `avatar`. Safe to call repeatedly."""
    if getattr(avatar, _ATTR, None) is not None:
        return
    output = getattr(avatar, "output", None)
    push = getattr(output, "push_video_frame", None)
    if push is None:
        return

    def push_and_stamp(frame):
        setattr(avatar, _ATTR, time.monotonic())
        return push(frame)

    # Starting the clock now gives a new session max_age_s to deliver its first frame.
    setattr(avatar, _ATTR, time.monotonic())
    output.push_video_frame = push_and_stamp


def frame_age(avatar, now):
    """Seconds since the last frame, or None when the session is not tracked."""
    stamp = getattr(avatar, _ATTR, None)
    return None if stamp is None else max(0.0, now - stamp)


def build_report(frame_ages, uptime_s, max_age_s):
    """Return (http_status, body). `frame_ages` holds one entry per active session (None = unknown).

    Unhealthy only when some session's last frame is older than `max_age_s`; no sessions counts as healthy.
    """
    known = [a for a in frame_ages if a is not None]
    worst = max(known) if known else None
    healthy = worst is None or worst <= max_age_s
    body = {
        "status": "ok" if healthy else "stalled",
        "uptime_s": int(uptime_s),
        "sessions": len(frame_ages),
        "last_frame_age_s": None if worst is None else round(worst, 1),
    }
    return (200 if healthy else 503), body


async def zse_health(request):
    from aiohttp import web   # imported here so the pure helpers above load without aiohttp (tests)

    now = time.monotonic()
    ages = []
    for avatar in list(session_manager.sessions.values()):
        if avatar is None:   # still being built
            continue
        track_frames(avatar)
        ages.append(frame_age(avatar, now))
    status, body = build_report(ages, now - _STARTED, C.HEALTH_MAX_FRAME_AGE_S)
    return web.json_response(body, status=status, headers={"Cache-Control": "no-store"})

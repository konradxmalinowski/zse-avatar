"""GET /zse/poster.jpg: start-screen poster of the avatar the server runs, else the poster bundled with the web client.

scripts/build-avatar.sh writes data/avatars/<id>/poster.jpg (untracked), so switching avatars never edits a tracked file.
"""
import os
import re
from pathlib import Path

from . import config as C

AVATARS_DIR = Path(os.environ.get("LT_DATA", C.ROOT / "LiveTalking")) / "data" / "avatars"
BUNDLED = Path(__file__).resolve().parents[1] / "web" / "zse" / "poster.jpg"
_SAFE_ID = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.-]*")


def active_avatar_id(opt, environ=None):
    """Avatar id of the running server: LiveTalking's opt.avatar_id, else $AVATAR_ID."""
    value = getattr(opt, "avatar_id", None)
    if not value:
        value = (os.environ if environ is None else environ).get("AVATAR_ID", "")
    return value or ""


def pick_poster(avatar_id, avatars_dir=AVATARS_DIR, bundled=BUNDLED):
    """Poster of the avatar when its file exists, otherwise the bundled one."""
    if _SAFE_ID.fullmatch(avatar_id or ""):
        candidate = Path(avatars_dir) / avatar_id / "poster.jpg"
        if candidate.is_file():
            return candidate
    return Path(bundled)


async def zse_poster(request):
    from aiohttp import web   # imported here so the pure helpers above load without aiohttp (tests)

    path = pick_poster(active_avatar_id(request.app.get("opt")))
    if not path.is_file():
        raise web.HTTPNotFound()
    # no-cache: the file changes with the avatar, ETag keeps an unchanged poster at a 304
    return web.FileResponse(path, headers={"Cache-Control": "no-cache"})

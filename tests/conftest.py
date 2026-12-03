"""Test bootstrap: app/ on sys.path and stand-ins for modules that only exist inside a LiveTalking checkout."""
import logging
import os
import sys
import tempfile
import types
from pathlib import Path

REPO = Path(__file__).resolve().parents[1]
# booth statistics written by code under test go to a temp dir, never into the repo's eval/stats
os.environ.setdefault("ZSE_STATS_DIR", tempfile.mkdtemp(prefix="zse-stats-test-"))
APP = REPO / "app"
if str(APP) not in sys.path:
    sys.path.insert(0, str(APP))


def _module(name, **attrs):
    mod = types.ModuleType(name)
    mod.__dict__.update(attrs)
    sys.modules[name] = mod
    return mod


def _install_stubs():
    if "utils.logger" not in sys.modules:
        utils = sys.modules.get("utils") or _module("utils")
        utils.logger = _module("utils.logger", logger=logging.getLogger("zse-test"))

    if "registry" not in sys.modules:
        def register(*_args, **_kwargs):
            return lambda cls: cls
        _module("registry", register=register)

    if "server.session_manager" not in sys.modules:
        server = sys.modules.get("server") or _module("server")
        server.session_manager = _module("server.session_manager", session_manager=object())

    if "tts.base_tts" not in sys.modules:
        class State:
            INIT = 0
            RUNNING = 1
            PAUSE = 2

        class BaseTTS:
            def __init__(self, opt=None, parent=None):
                self.opt = opt
                self.parent = parent
                self.state = State.INIT

        _module("tts.base_tts", BaseTTS=BaseTTS, State=State)


_install_stubs()

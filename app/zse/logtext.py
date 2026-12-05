"""Keep visitors' words and the avatar's answers out of server.log unless LOG_TEXT=1."""
from . import config as C


def shown(text):
    """repr(text) when LOG_TEXT is on, otherwise only the length: use instead of {text!r} in log lines."""
    if C.LOG_TEXT:
        return repr(text)
    return f"<{len(text) if isinstance(text, str) else 0} zn.>"

"""Network access guard for the LiveTalking server, which listens on 0.0.0.0 with open CORS and no login.

Loopback clients (the kiosk browser) keep full access. Everyone else may only reach the text chat, the static
pages it needs and /zse/health; the avatar itself (/offer, /zse/ws) only with ZSE_ALLOW_REMOTE_AVATAR=1.
The decision functions are pure so they can be tested without a server; install() wires them into aiohttp.
"""
import ipaddress
import re
import time
from collections import deque
from dataclasses import dataclass
from urllib.parse import urlsplit

from utils.logger import logger
from . import config as C

_READ = ("GET", "HEAD")
_STATIC = re.compile(r"^/zse/[A-Za-z0-9_.-]+\.(?:html|js|css|png|jpg|jpeg|svg|ico|webp)$")
_PAGES = {"/", "/zse", "/zse/", "/zse/czat"}
_PROXY_HEADERS = ("X-Forwarded-For", "Forwarded", "X-Real-IP")


@dataclass(frozen=True)
class Policy:
    allow_remote_avatar: bool = False
    chat_origins: frozenset = frozenset()
    trust_proxy: bool = False
    local_nets: tuple = ()


def _origin_key(origin):
    return origin.strip().rstrip("/").lower()


def policy_from_config():
    nets = []
    for part in str(C.ZSE_LOCAL_NETS).split(","):
        if part.strip():
            nets.append(ipaddress.ip_network(part.strip(), strict=False))
    origins = frozenset(_origin_key(o) for o in str(C.ZSE_CHAT_ORIGINS).split(",") if o.strip())
    return Policy(bool(C.ZSE_ALLOW_REMOTE_AVATAR), origins, bool(C.ZSE_TRUST_PROXY), tuple(nets))


def _ip(value):
    try:
        ip = ipaddress.ip_address(str(value).strip().split("%")[0])
    except ValueError:
        return None
    return ip.ipv4_mapped if ip.version == 6 and ip.ipv4_mapped else ip


def _forwarded_client(headers):
    """Last X-Forwarded-For entry: the one our own proxy appended, not what the visitor claimed."""
    value = headers.get("X-Forwarded-For")
    return _ip(value.split(",")[-1]) if value else None


def is_local(addr, headers, trust_proxy=False, local_addr=None, local_nets=()):
    """True for the machine itself. A proxy header on a loopback peer means a proxy fronts us, so not local."""
    peer = _ip(addr) if addr else None
    if peer is None:
        return False
    own = _ip(local_addr) if local_addr else None
    if not (peer.is_loopback or peer == own or any(peer in n for n in local_nets)):
        return False
    if not any(headers.get(h) for h in _PROXY_HEADERS):
        return True
    if not trust_proxy:
        return False
    client = _forwarded_client(headers)
    return client is not None and (client.is_loopback or any(client in n for n in local_nets))


def client_key(addr, headers, trust_proxy=False):
    """Address to rate-limit by: the forwarded client behind a trusted loopback proxy, else the peer."""
    peer = _ip(addr) if addr else None
    if trust_proxy and peer is not None and peer.is_loopback:
        client = _forwarded_client(headers)
        if client is not None:
            return str(client)
    return str(peer) if peer is not None else "unknown"


def allowed(path, method, policy):
    """Allow-list for non-local clients."""
    method = method.upper()
    if ".." in path or "//" in path or "\\" in path or "\x00" in path:
        return False
    if path == "/zse/chat":
        return method in ("POST", "OPTIONS")
    if path == "/zse/health" or path in _PAGES or _STATIC.match(path):
        return method in _READ
    if policy.allow_remote_avatar:
        if path == "/offer":
            return method in ("POST", "OPTIONS")
        if path == "/zse/ws":
            return method == "GET"
    return False


def _same_origin(origin, host):
    return bool(host) and urlsplit(origin).netloc.lower() == host.strip().lower()


def chat_origin_ok(origin, host, policy):
    return bool(origin) and (_same_origin(origin, host) or _origin_key(origin) in policy.chat_origins)


def origin_allowed(origin, host, path, method, policy):
    """Cross-site writes and WebSockets are refused; only /zse/chat may be opened to configured sites."""
    if not origin or _same_origin(origin, host):
        return True
    if path == "/zse/chat":
        return chat_origin_ok(origin, host, policy)
    return method.upper() in _READ and path != "/zse/ws"


class SlidingWindow:
    """At most `limit` hits per `window_s` per key; memory bounded by `max_keys`."""

    def __init__(self, limit, window_s=60.0, max_keys=1024, clock=time.monotonic):
        self.limit, self.window_s, self.max_keys, self.clock = limit, window_s, max_keys, clock
        self._hits = {}

    def hit(self, key):
        """Record an attempt. Returns (True, 0) or (False, seconds to wait)."""
        if self.limit <= 0:
            return True, 0
        now = self.clock()
        q = self._hits.get(key)
        if q is None:
            if len(self._hits) >= self.max_keys:
                self._prune(now)
            q = self._hits[key] = deque()
        while q and now - q[0] >= self.window_s:
            q.popleft()
        if len(q) >= self.limit:
            return False, max(1, int(q[0] + self.window_s - now) + 1)
        q.append(now)
        return True, 0

    def _prune(self, now):
        for k in [k for k, q in self._hits.items() if not q or now - q[-1] >= self.window_s]:
            del self._hits[k]
        while len(self._hits) >= self.max_keys:
            del self._hits[next(iter(self._hits))]   # oldest key first


def _peer(request):
    sock = request.transport.get_extra_info("sockname") if request.transport else None
    return request.remote, (sock[0] if sock else None)


def request_is_local(request, policy):
    addr, own = _peer(request)
    return is_local(addr, request.headers, policy.trust_proxy, own, policy.local_nets)


def request_client_key(request, policy):
    return client_key(_peer(request)[0], request.headers, policy.trust_proxy)


def install(app, policy=None):
    from aiohttp import web
    policy = policy or policy_from_config()
    blocked_log = SlidingWindow(3, 60.0, 256)

    @web.middleware
    async def guard(request, handler):
        if request_is_local(request, policy):
            return await handler(request)
        origin, host = request.headers.get("Origin"), request.headers.get("Host", "")
        ok = allowed(request.path, request.method, policy) and origin_allowed(origin, host, request.path, request.method, policy)
        if ok and request.method == "OPTIONS" and not chat_origin_ok(origin, host, policy):
            ok = False
        if not ok:
            if blocked_log.hit(request_client_key(request, policy))[0]:
                logger.warning(f"[zse-access] refused {request.method} {request.path[:60]} "
                               f"from {request_client_key(request, policy)}")
            return web.Response(status=403)
        if request.method == "OPTIONS":
            return web.Response(status=204)
        return await handler(request)

    async def cors_override(request, response):
        """Runs after aiohttp_cors: remote clients never get its `*`/echoed origin."""
        if request_is_local(request, policy):
            return
        for name in {h for h in response.headers if h.lower().startswith("access-control-")}:
            response.headers.popall(name, None)
        origin = request.headers.get("Origin")
        if request.path == "/zse/chat" and origin and not _same_origin(origin, request.headers.get("Host", "")) \
                and _origin_key(origin) in policy.chat_origins:
            response.headers["Access-Control-Allow-Origin"] = origin
            response.headers["Vary"] = "Origin"
            if request.method == "OPTIONS":
                response.headers["Access-Control-Allow-Methods"] = "POST, OPTIONS"
                response.headers["Access-Control-Allow-Headers"] = "Content-Type"
                response.headers["Access-Control-Max-Age"] = "600"

    async def late_hook(app_):
        # The upstream app registers aiohttp_cors after setup_zse; on_startup still runs before the signals freeze.
        try:
            app_.on_response_prepare.append(cors_override)
        except RuntimeError:
            logger.error("[zse-access] could not install the CORS override; remote requests stay limited by the allow-list")

    app.middlewares.insert(0, guard)
    app.on_startup.append(late_hook)
    logger.info(f"[zse-access] guard on: remote clients limited to chat"
                f"{' and avatar' if policy.allow_remote_avatar else ''}, "
                f"chat origins {sorted(policy.chat_origins) or 'same-origin only'}, trust_proxy={policy.trust_proxy}")

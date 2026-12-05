import pytest

from zse.access import Policy, SlidingWindow, allowed, client_key, is_local, origin_allowed

POLICY = Policy()
AVATAR = Policy(allow_remote_avatar=True)
SITE = Policy(chat_origins=frozenset({"https://www.zse.example"}))


class TestIsLocal:
    @pytest.mark.parametrize("addr", ["127.0.0.1", "127.8.9.10", "::1", "::ffff:127.0.0.1"])
    def test_should_treat_loopback_without_proxy_headers_as_local(self, addr):
        assert is_local(addr, {}) is True

    @pytest.mark.parametrize("addr", ["10.0.0.5", "192.168.1.20", "8.8.8.8", "2001:db8::1", "", None, "garbage"])
    def test_should_treat_other_addresses_as_remote(self, addr):
        assert is_local(addr, {}) is False

    def test_should_treat_loopback_behind_a_proxy_as_remote_by_default(self):
        assert is_local("127.0.0.1", {"X-Forwarded-For": "203.0.113.9"}) is False
        assert is_local("127.0.0.1", {"Forwarded": "for=203.0.113.9"}) is False
        assert is_local("127.0.0.1", {"X-Real-IP": "203.0.113.9"}) is False

    def test_should_ignore_a_spoofed_header_from_a_remote_peer_even_when_trusted(self):
        assert is_local("10.0.0.5", {"X-Forwarded-For": "127.0.0.1"}, trust_proxy=True) is False

    def test_should_use_the_last_forwarded_address_when_the_proxy_is_trusted(self):
        assert is_local("127.0.0.1", {"X-Forwarded-For": "203.0.113.9"}, trust_proxy=True) is False
        assert is_local("127.0.0.1", {"X-Forwarded-For": "127.0.0.1"}, trust_proxy=True) is True
        # the visitor claims to be local, the proxy appended the real address last
        assert is_local("127.0.0.1", {"X-Forwarded-For": "127.0.0.1, 203.0.113.9"}, trust_proxy=True) is False

    def test_should_fail_closed_on_unreadable_forwarded_address(self):
        assert is_local("127.0.0.1", {"X-Forwarded-For": "not-an-ip"}, trust_proxy=True) is False
        assert is_local("127.0.0.1", {"Forwarded": "for=1.2.3.4"}, trust_proxy=True) is False

    def test_should_treat_a_request_to_the_own_address_as_local(self):
        assert is_local("192.168.1.20", {}, local_addr="192.168.1.20") is True
        assert is_local("192.168.1.21", {}, local_addr="192.168.1.20") is False

    def test_should_honour_configured_local_networks(self):
        import ipaddress
        nets = (ipaddress.ip_network("172.17.0.0/16"),)
        assert is_local("172.17.0.1", {}, local_nets=nets) is True
        assert is_local("172.18.0.1", {}, local_nets=nets) is False


class TestClientKey:
    def test_should_use_the_peer_address_by_default(self):
        assert client_key("10.0.0.5", {"X-Forwarded-For": "1.2.3.4"}) == "10.0.0.5"

    def test_should_use_the_forwarded_client_behind_a_trusted_local_proxy(self):
        assert client_key("127.0.0.1", {"X-Forwarded-For": "9.9.9.9, 1.2.3.4"}, trust_proxy=True) == "1.2.3.4"

    def test_should_not_follow_forwarded_headers_from_a_remote_peer(self):
        assert client_key("10.0.0.5", {"X-Forwarded-For": "1.2.3.4"}, trust_proxy=True) == "10.0.0.5"


class TestAllowed:
    @pytest.mark.parametrize("path", ["/", "/zse", "/zse/", "/zse/czat", "/zse/czat.html", "/zse/index.html",
                                      "/zse/app.js", "/zse/czat.js", "/zse/logo.png", "/zse/poster.jpg",
                                      "/zse/mic-worklet.js", "/zse/health"])
    def test_should_let_remote_clients_read_pages_assets_and_health(self, path):
        assert allowed(path, "GET", POLICY) is True
        assert allowed(path, "HEAD", POLICY) is True

    def test_should_let_remote_clients_post_to_the_chat(self):
        assert allowed("/zse/chat", "POST", POLICY) is True
        assert allowed("/zse/chat", "OPTIONS", POLICY) is True
        assert allowed("/zse/chat", "GET", POLICY) is False
        assert allowed("/zse/chat", "DELETE", POLICY) is False

    @pytest.mark.parametrize("path,method", [
        ("/human", "POST"), ("/humanaudio", "POST"), ("/interrupt_talk", "POST"), ("/set_audiotype", "POST"),
        ("/record", "POST"), ("/record/abc", "GET"), ("/sse", "GET"), ("/api/asr", "GET"),
        ("/api/admin/sessions", "GET"), ("/api/admin/config", "GET"),
        ("/api/avatar", "GET"), ("/api/avatar", "POST"), ("/api/avatar/zse_kuba3", "DELETE"),
        ("/api/avatar/zse_kuba3", "PUT"), ("/api/avatar/task", "POST"),
        ("/zse/stats", "GET"), ("/whep", "POST"), ("/dashboard.html", "GET"), ("/webrtcapi.html", "GET"),
        ("/zse/health", "POST"), ("/zse/index.html", "POST"),
    ])
    def test_should_refuse_control_routes_from_remote_clients(self, path, method):
        assert allowed(path, method, POLICY) is False
        assert allowed(path, method, AVATAR) is False

    @pytest.mark.parametrize("path", ["/zse/../etc/passwd", "/zse/..%2f", "/zse//app.js", "/zse/x/../app.js",
                                      "/zse/sub/app.js", "/zse/app.js\x00.png", "/zse/app.py", "/zse/.env",
                                      "/zse/data.json", "/zse/..\\app.js"])
    def test_should_refuse_traversal_and_odd_paths(self, path):
        assert allowed(path, "GET", AVATAR) is False

    def test_should_open_the_avatar_only_when_enabled(self):
        assert allowed("/offer", "POST", POLICY) is False
        assert allowed("/zse/ws", "GET", POLICY) is False
        assert allowed("/offer", "POST", AVATAR) is True
        assert allowed("/zse/ws", "GET", AVATAR) is True
        assert allowed("/offer", "GET", AVATAR) is False
        assert allowed("/zse/ws", "POST", AVATAR) is False

    def test_should_not_depend_on_method_case(self):
        assert allowed("/zse/chat", "post", POLICY) is True


class TestOriginAllowed:
    def test_should_allow_requests_without_origin_and_same_origin(self):
        assert origin_allowed(None, "zse.example", "/zse/chat", "POST", POLICY) is True
        assert origin_allowed("https://zse.example", "zse.example", "/zse/chat", "POST", POLICY) is True
        assert origin_allowed("https://ZSE.example", "zse.example", "/offer", "POST", AVATAR) is True

    def test_should_refuse_cross_site_chat_unless_listed(self):
        assert origin_allowed("https://evil.example", "zse.example", "/zse/chat", "POST", SITE) is False
        assert origin_allowed("null", "zse.example", "/zse/chat", "POST", SITE) is False
        assert origin_allowed("https://www.zse.example", "zse.example", "/zse/chat", "POST", SITE) is True
        assert origin_allowed("https://www.zse.example/", "zse.example", "/zse/chat", "POST", SITE) is True
        assert origin_allowed("https://www.zse.example", "zse.example", "/zse/chat", "POST", POLICY) is False

    def test_should_refuse_cross_site_avatar_writes_and_websockets(self):
        assert origin_allowed("https://evil.example", "zse.example", "/offer", "POST", SITE) is False
        assert origin_allowed("https://evil.example", "zse.example", "/zse/ws", "GET", SITE) is False

    def test_should_not_block_cross_site_page_loads(self):
        assert origin_allowed("https://evil.example", "zse.example", "/zse/czat.html", "GET", POLICY) is True


class FakeClock:
    def __init__(self):
        self.now = 1000.0

    def __call__(self):
        return self.now


class TestSlidingWindow:
    def test_should_allow_up_to_the_limit_then_report_the_wait(self):
        clock = FakeClock()
        w = SlidingWindow(3, 60, clock=clock)
        assert [w.hit("a")[0] for _ in range(3)] == [True, True, True]
        ok, wait = w.hit("a")
        assert ok is False and wait == 61

    def test_should_free_a_slot_when_the_oldest_hit_leaves_the_window(self):
        clock = FakeClock()
        w = SlidingWindow(2, 60, clock=clock)
        w.hit("a")
        clock.now += 30
        w.hit("a")
        assert w.hit("a")[0] is False
        clock.now += 31
        assert w.hit("a")[0] is True
        assert w.hit("a")[0] is False

    def test_should_keep_clients_apart(self):
        w = SlidingWindow(1, 60, clock=FakeClock())
        assert w.hit("a")[0] is True
        assert w.hit("b")[0] is True
        assert w.hit("a")[0] is False

    def test_should_not_limit_when_the_limit_is_zero(self):
        w = SlidingWindow(0, 60, clock=FakeClock())
        assert all(w.hit("a")[0] for _ in range(100))

    def test_should_bound_the_number_of_tracked_clients(self):
        clock = FakeClock()
        w = SlidingWindow(1, 60, max_keys=10, clock=clock)
        for i in range(500):
            w.hit(f"ip{i}")
        assert len(w._hits) <= 10

    def test_should_drop_expired_clients_before_evicting_live_ones(self):
        clock = FakeClock()
        w = SlidingWindow(1, 60, max_keys=3, clock=clock)
        w.hit("old1")
        w.hit("old2")
        clock.now += 61
        w.hit("live")
        w.hit("new")
        assert "live" in w._hits and "new" in w._hits
        assert w.hit("live")[0] is False

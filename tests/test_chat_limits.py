import asyncio

from zse import chat


class FakeStream:
    def __init__(self, data, step=None):
        self.data, self.step, self.pos = data, step, 0

    async def read(self, n=-1):
        n = len(self.data) if n < 0 else n
        n = min(n, self.step) if self.step else n
        chunk = self.data[self.pos:self.pos + n]
        self.pos += len(chunk)
        return chunk


class TestBodyCap:
    def test_should_reject_a_declared_length_over_the_cap(self):
        assert chat.body_too_large(4097, 4096) is True
        assert chat.body_too_large(4096, 4096) is False
        assert chat.body_too_large(None, 4096) is False   # chunked: read_capped decides

    def test_should_return_the_body_when_it_fits(self):
        assert asyncio.run(chat.read_capped(FakeStream(b"x" * 4096, step=1000), 4096)) == b"x" * 4096
        assert asyncio.run(chat.read_capped(FakeStream(b""), 4096)) == b""

    def test_should_return_none_when_the_body_is_longer_than_the_cap(self):
        assert asyncio.run(chat.read_capped(FakeStream(b"x" * 4097, step=1000), 4096)) is None

    def test_should_stop_reading_just_past_the_cap(self):
        stream = FakeStream(b"x" * 10_000_000)
        assert asyncio.run(chat.read_capped(stream, 4096)) is None
        assert stream.pos == 4097

"""隔离测试用原生 TCP 客户端。仅允许连接本机。"""
import asyncio
import contextlib
import io
import struct

ACCOUNT, GAME, SNAPSHOT, RESULT, ADMIN, HEALTH = 1, 2, 3, 4, 100, 101
HEADER = struct.Struct(">IHHQ")


def varint(n):
    if n < 0 or n >= 1 << 64:
        raise ValueError(n)
    b = bytearray()
    while n > 127:
        b.append(128 | n & 127)
        n >>= 7
    return bytes(b) + bytes([n])


def encode(v):
    if v is None:
        return b"\0"
    if isinstance(v, bool):
        return bytes([1, v])
    if isinstance(v, int):
        return b"\2" + varint(v) if v >= 0 else b"\3" + varint(-2*v-1)
    if isinstance(v, float):
        return b"\4" + struct.pack("<d", v)
    if isinstance(v, str):
        b = v.encode()
        return b"\5" + varint(len(b)) + b
    if isinstance(v, (list, tuple)):
        return b"\6" + varint(len(v)) + b"".join(map(encode, v))
    if isinstance(v, dict):
        return b"\7" + varint(len(v)) + b"".join(encode(k) + encode(x) for k, x in v.items())
    raise TypeError(type(v))


def decode(data):
    stream = io.BytesIO(data)

    def number():
        n = 0
        for bit in range(0, 64, 7):
            b = stream.read(1)[0]
            n |= (b & 127) << bit
            if b < 128:
                return n
        raise ValueError("无效变长整数")

    def read():
        t = stream.read(1)[0]
        if t == 0:
            return None
        if t == 1:
            return bool(stream.read(1)[0])
        if t == 2:
            return number()
        if t == 3:
            n = number()
            return (n >> 1) ^ -(n & 1)
        if t == 4:
            return struct.unpack("<d", stream.read(8))[0]
        if t == 5:
            return stream.read(number()).decode()
        if t == 6:
            return [read() for _ in range(number())]
        if t == 7:
            return {read(): read() for _ in range(number())}
        raise ValueError(t)

    value = read()
    assert not stream.read()
    return value


class Client:
    def __init__(self, reader, writer):
        self.reader, self.writer = reader, writer
        self.seq = 0

    @property
    def closed(self):
        return self.writer.is_closing()

    async def close(self):
        self.writer.close()
        with contextlib.suppress(ConnectionError):
            await self.writer.wait_closed()

    async def send(self, value, kind=GAME):
        self.seq += 1
        data = encode(value)
        self.writer.write(HEADER.pack(len(data), 1, kind, self.seq) + data)
        await self.writer.drain()

    async def frame(self):
        n, ver, kind, seq = HEADER.unpack(await self.reader.readexactly(HEADER.size))
        assert 0 < n <= 16*1024*1024 and ver == 1
        data = await self.reader.readexactly(n)
        return kind, seq, data if kind == SNAPSHOT else decode(data), n + HEADER.size

    async def request(self, op, data=None, kind=ACCOUNT, fail=False, **fields):
        await self.send(dict(op=op, data=data or {}, **fields), kind)
        k, seq, result, _ = await asyncio.wait_for(self.frame(), 10)
        assert k == RESULT and seq == self.seq
        assert (isinstance(result, dict) and "error" in result) == fail, (op, result)
        return result

    async def receive(self, timeout=10):
        return (await asyncio.wait_for(self.frame(), timeout))[2]

    async def __aiter__(self):
        try:
            while True:
                kind, _, data, size = await self.frame()
                assert kind in (GAME, SNAPSHOT)
                yield data, size
        except asyncio.IncompleteReadError:
            return


class Pool(contextlib.AsyncExitStack):
    def __init__(self, port):
        super().__init__()
        self.port = port

    async def connect(self, session=None):
        client = Client(*await asyncio.open_connection("127.0.0.1", self.port))
        self.push_async_callback(client.close)
        if session:
            await client.request("resume", {"session": session})
        return client

    async def call(self, op, data=None, session=None, fail=False):
        c = await self.connect(session)
        try:
            return await c.request(op, data, fail=fail)
        finally:
            await c.close()

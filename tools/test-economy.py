"""隔离 MySQL 8.0 空库上的交易、慢写可见性和重启回归。仅连接本机。"""
import asyncio
import json
import os
import secrets
import subprocess
import tempfile
from urllib.parse import quote

import aiohttp

DB = "swordman_economy_test"
BASE = "http://127.0.0.1:18097"


def mysql():
    if os.getenv("MYSQL_HOST", "127.0.0.1") != "127.0.0.1":
        raise ValueError("仅允许本机 MySQL 临时库")
    return ["mysql", "--no-defaults", "--protocol=TCP", "--host=127.0.0.1",
            f"--port={int(os.getenv('MYSQL_TCP_PORT', '3306'))}",
            "--user=" + os.environ["MYSQL_USER"], "--default-character-set=utf8mb4",
            "--batch", "--skip-column-names", "--unbuffered", DB]


def sql(query):
    return subprocess.check_output(mysql(), input=query, text=True, timeout=10).strip()


async def start(http, log):
    user = quote(os.environ["MYSQL_USER"], safe="")
    password = quote(os.getenv("MYSQL_PWD", ""), safe="")
    port = int(os.getenv("MYSQL_TCP_PORT", "3306"))
    server = subprocess.Popen([os.environ.get("SERVER_BIN", "target/release/server")], stderr=log, env={
        **os.environ, "SWORDMAN_BIND": "127.0.0.1:18097",
        "DATABASE_URL": f"mysql://{user}:{password}@127.0.0.1:{port}/{DB}?ssl-mode=DISABLED"})
    for _ in range(100):
        await asyncio.sleep(.1)
        assert server.poll() is None
        try:
            async with http.get(BASE+"/healthz") as res:
                if res.status == 200:
                    return server
        except aiohttp.ClientError:
            pass
    server.kill()
    server.wait()
    raise TimeoutError("healthz")


class Player:
    def __init__(self, http):
        self.http = http
        self.name = secrets.token_hex(4)
        self.headers = {"x-swordman":"1"}

    async def post(self, path, payload):
        async with self.http.post(BASE+"/api/"+path, headers=self.headers, json=payload) as res:
            res.raise_for_status()
            if res.cookies:
                self.headers["Cookie"] = res.cookies.output(header='',attrs=[]).strip().split(';')[0]
            return await res.json()

    async def register(self):
        await self.post("register", dict(username=self.name, password=secrets.token_hex(16)))
        self.actor = int((await self.post("characters", dict(name=self.name,slot=1)))["id"])

    async def enter(self):
        play = await self.post("play", dict(id=str(self.actor)))
        if "confirm" in play:
            play = await self.post("play", dict(id=str(self.actor), confirm=play["confirm"]))
        self.ws = await self.http.ws_connect(BASE+"/ws",headers=self.headers)
        await self.ws.send_json(dict(kind="Join", version=3, ticket=play["ticket"]))
        self.epoch = (await self.ws.receive_json())["epoch"]
        self.seq = 0
        await self.ws.send_json(dict(kind="Enter"))
        await self.frame()

    async def frame(self):
        while True:
            f = await asyncio.wait_for(self.ws.receive_json(),10)
            if f["ack"] == self.seq:
                self.state = json.loads(f["data"])
                return self.state[6]

    async def action(self, op):
        self.seq += 1
        await self.ws.send_json(dict(kind="Operation",epoch=self.epoch,sequence=self.seq,
                                      data=json.dumps({"Social":op})))
        return await self.frame()

    async def trade(self, nonce, cmd):
        return await self.action({"Market":[nonce,cmd]})


async def assert_online_only(player):
    # Walk through the south gate with normal inputs. No test-only server APIs.
    for _ in range(180):
        if player.state[1]["scene"] == {"Field":"Chama"}:
            break
        z = player.state[2]["center"][2]
        player.seq += 1
        await player.ws.send_json(dict(kind="Intent", version=2, epoch=player.epoch,
            sequence=player.seq, axis=[0, int(z < 54)], travel="Interact" if z >= 54 else None,
            pressed=0, held=0, jump=False, medicine=False))
        await player.frame()
    assert player.state[1]["scene"] == {"Field":"Chama"}
    assert (await player.action({"Host":True}))["hosting"]
    await player.ws.close()
    row = f"FROM characters WHERE id={player.actor}"
    for _ in range(100):
        if sql(f"SELECT controller IS NULL AND hosted_until IS NULL {row}") == "1":
            break
        await asyncio.sleep(.05)
    else:
        raise AssertionError("disconnect did not release the online pilot")
    saved = sql(f"SELECT revision,world_state,gold {row}")
    await asyncio.sleep(1.2)
    assert sql(f"SELECT revision,world_state,gold {row}") == saved
    await player.enter()
    assert not player.state[6]["hosting"]
    assert "连接断开" in player.state[6]["report"]
    assert sql("SELECT sum(gold) FROM characters") == "300"
    print("PASS online auto stops, releases lease and preserves assets after reconnect")


async def assert_delayed_offer(seller, reader, other, offer):
    # 只锁住一次性库的账本行。先确认服务端确实正在更新账本，再让另一位玩家刷新。
    db = await asyncio.create_subprocess_exec(*mysql(), stdin=asyncio.subprocess.PIPE,
                                              stdout=asyncio.subprocess.PIPE)
    tasks = []
    try:
        db.stdin.write(b"START TRANSACTION; SELECT shard FROM economy WHERE shard=1 FOR UPDATE;\n")
        assert await asyncio.wait_for(db.stdout.readline(), 5) == b"1\n"
        sale = asyncio.create_task(seller.trade(1, offer))
        tasks.append(sale)
        for _ in range(30):
            await asyncio.sleep(.03)
            if await asyncio.to_thread(sql, """SELECT COUNT(*) FROM information_schema.PROCESSLIST
                    WHERE DB=DATABASE() AND INFO LIKE 'UPDATE economy SET ledger%'""") == "1":
                break
        else:
            raise AssertionError("未捕获等待中的账本更新")
        browse = asyncio.create_task(reader.action({"Browse": 0}))
        tasks.append(browse)
        # 无关角色连续收到新的确认，但挂单和读到这笔挂单的浏览结果必须等到解锁后。
        for _ in range(3):
            await asyncio.wait_for(other.action({"Say": ["World", "回归测试"]}), 2)
        await asyncio.sleep(.15)
        assert not sale.done() and not browse.done(), "未提交的交易已发布"
    finally:
        db.stdin.close()  # 断开测试连接，回滚无写入的持锁事务
        await asyncio.wait_for(db.wait(), 5)
        await asyncio.gather(*tasks, return_exceptions=True)
    assert sale.result()["nonce"] == 2 and "#1 " in browse.result()["market"]
    print("通过　慢写期间无关玩家继续收帧，卖家和交易行读者在提交后收到确认")


async def assert_failed_audit(player, offer, log):
    assets = f"""SELECT c.gold, JSON_EXTRACT(c.world_state,'$.profile.bag'),
                 e.revision, e.ledger, (SELECT count(*) FROM economy_events)
                 FROM characters c CROSS JOIN economy e WHERE c.id={player.actor}"""
    before = sql(assets)
    # 已成交的是第一单，只拒绝下一单的流水。以服务端错误确认确实命中约束。
    sql("""ALTER TABLE economy_events ADD CONSTRAINT reject_offer
           CHECK (detail NOT LIKE '挂单 #2 %') ENFORCED""")
    await player.ws.send_json(dict(kind="Operation", epoch=player.epoch, sequence=player.seq + 1,
        data=json.dumps({"Social":{"Market":[player.state[6]["nonce"],offer]}})))
    async with asyncio.timeout(10):
        async for msg in player.ws:
            assert msg.type == aiohttp.WSMsgType.TEXT
            frame = msg.json()
            if frame["kind"] == "Frame":
                assert frame["ack"] <= player.seq, "published a failed settlement"
    assert b"reject_offer" in os.pread(log.fileno(), os.fstat(log.fileno()).st_size, 0)
    assert sql(assets) == before
    print("PASS failed audit rolls back bag, wallet, ledger and journal before publication")


async def main():
    if not __debug__:
        raise RuntimeError("请在启用断言的环境下运行")
    if sql("SELECT COUNT(*) FROM information_schema.TABLES WHERE TABLE_SCHEMA=DATABASE()") != "0":
        raise ValueError("需要全新空库")
    with tempfile.TemporaryFile() as log:
        await exercise(log)


async def exercise(log):
    async with aiohttp.ClientSession(cookie_jar=aiohttp.DummyCookieJar()) as http:
        server = await start(http, log)
        a,b,c = players = [Player(http) for _ in range(3)]
        try:
            for p in players:
                await p.register()
                await p.enter()
                await p.ws.close()
            for _ in range(100):
                if sql("SELECT count(*) FROM characters WHERE controller IS NOT NULL")=="0":
                    break
                await asyncio.sleep(.1)
            assert sql("SELECT count(*) FROM characters WHERE world_state IS NOT NULL AND controller IS NULL")=="3"
            sql("""UPDATE characters SET gold=100,world_state=JSON_SET(
              world_state,'$.profile.bag.gold',100,'$.profile.bag.slots',
              JSON_ARRAY(JSON_OBJECT('item','Sand','count',4)))""")
            for p in players:
                await p.enter()
            offer={"Offer":dict(item="淬锋砂",quantity=2,price=10,buyout=30,to="")}
            await assert_delayed_offer(a, b, c, offer)
            assert (await a.trade(1,offer))["nonce"]==2
            assert (await b.trade(1,{"Bid":[1,11]}))["nonce"]==2
            assert (await c.trade(1,{"Bid":[1,12]}))["nonce"]==2
            both=await asyncio.gather(b.trade(2,{"Buy":1}),c.trade(2,{"Buy":1}))
            assert sorted(s["nonce"] for s in both)==[2,3]
            server.kill()
            server.wait()
            for p in players:
                await p.ws.close()
            server = await start(http, log)
            for p in players:
                await p.enter()
                for _ in range(3):
                    await p.trade(p.state[6]["nonce"],"Claim")
            assert sql("SELECT sum(gold) FROM characters")=="300"
            assert sql("""SELECT SUM(s.n) FROM characters c, JSON_TABLE(c.world_state,
                '$.profile.bag.slots[*]' COLUMNS (item VARCHAR(32) PATH '$.item', n INT PATH '$.count'))
                AS s WHERE s.item='Sand'""") == "12"
            assert sql("SELECT count(*) FROM economy_events WHERE detail LIKE '成交%'")=="1"
            assert sql("SELECT JSON_EXTRACT(ledger,'$.pending') FROM economy")=="{}"
            await assert_online_only(a)
            await assert_failed_audit(b, offer, log)
            print("PASS duplicate offer, outbid, concurrent buyout, restart, gold and item conservation")
        finally:
            for p in players:
                if hasattr(p,"ws"):
                    await p.ws.close()
            server.terminate()
            server.wait()


if __name__ == "__main__":
    asyncio.run(main())

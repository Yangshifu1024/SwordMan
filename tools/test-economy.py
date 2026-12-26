"""Loopback-only restart test. Requires a fresh empty PostgreSQL test database
named swordman_economy_test (configured via PGHOST/PGPORT/PGUSER), aiohttp,
the matching release server. Do not run on a live shard.
"""
import asyncio
import json
import os
import secrets
import subprocess

import aiohttp

DB = "swordman_economy_test"
BASE = "http://127.0.0.1:18097"


def sql(query):
    return subprocess.check_output(["psql", "-XAtq", "-d", DB, "-v", "ON_ERROR_STOP=1"],
                                   input=query, text=True).strip()


async def start(http):
    server = subprocess.Popen([os.environ.get("SERVER_BIN","target/release/server")], env={
        **os.environ, "SWORDMAN_BIND": "127.0.0.1:18097",
        "DATABASE_URL": f"postgresql://{os.environ.get('PGUSER',os.environ['USER'])}@127.0.0.1:{int(os.getenv('PGPORT','5432'))}/{DB}?host={os.environ['PGHOST']}"})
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
        if sql(f"SELECT controller IS NULL AND hosted_until IS NULL {row}") == "t":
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


async def assert_failed_audit(player, offer):
    # A sequence survives rollback, proving the trigger ran. This database
    # is disposable and the failing trade is the final action of the test.
    assets = f"""SELECT c.gold, c.world_state::jsonb#>'{{profile,bag}}',
                 e.revision, e.ledger, (SELECT count(*) FROM economy_events)
                 FROM characters c CROSS JOIN economy e WHERE c.id={player.actor}"""
    before = sql(assets)
    sql("""CREATE SEQUENCE audit_attempt;
           CREATE FUNCTION reject_event() RETURNS trigger LANGUAGE plpgsql AS $$
           BEGIN
             PERFORM nextval('audit_attempt');
             RAISE EXCEPTION 'deliberate audit failure';
           END $$;
           CREATE TRIGGER reject_event BEFORE INSERT ON economy_events
           FOR EACH ROW EXECUTE FUNCTION reject_event();""")
    await player.ws.send_json(dict(kind="Operation", epoch=player.epoch, sequence=player.seq + 1,
        data=json.dumps({"Social":{"Market":[player.state[6]["nonce"],offer]}})))
    async with asyncio.timeout(10):
        async for msg in player.ws:
            assert msg.type == aiohttp.WSMsgType.TEXT
            frame = msg.json()
            if frame["kind"] == "Frame":
                assert frame["ack"] <= player.seq, "published a failed settlement"
    assert sql("SELECT is_called FROM audit_attempt") == "t"
    assert sql(assets) == before
    print("PASS failed audit rolls back bag, wallet, ledger and journal before publication")


async def main():
    host = os.getenv("PGHOST", "")
    if not (host.startswith("/") or host == "127.0.0.1") or any(c in host for c in "?&,#%") or os.getenv("PGHOSTADDR"):
        raise ValueError("use a local PostgreSQL socket or 127.0.0.1")
    assert sql("SELECT to_regclass('public.characters') IS NULL") == "t", "use a fresh test database"
    async with aiohttp.ClientSession(cookie_jar=aiohttp.DummyCookieJar()) as http:
        server = await start(http)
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
            sql("""UPDATE characters SET gold=100,world_state=jsonb_set(jsonb_set(world_state::jsonb,
              '{profile,bag,gold}','100'),'{profile,bag,slots}','[{"item":"Sand","count":4}]')::text""")
            for p in players:
                await p.enter()
            offer={"Offer":dict(item="淬锋砂",quantity=2,price=10,buyout=30,to="")}
            assert (await a.trade(1,offer))["nonce"]==2
            assert (await a.trade(1,offer))["nonce"]==2
            assert (await b.trade(1,{"Bid":[1,11]}))["nonce"]==2
            assert (await c.trade(1,{"Bid":[1,12]}))["nonce"]==2
            both=await asyncio.gather(b.trade(2,{"Buy":1}),c.trade(2,{"Buy":1}))
            assert sorted(s["nonce"] for s in both)==[2,3]
            server.kill()
            server.wait()
            for p in players:
                await p.ws.close()
            server = await start(http)
            for p in players:
                await p.enter()
                for _ in range(3):
                    await p.trade(p.state[6]["nonce"],"Claim")
            assert sql("SELECT sum(gold) FROM characters")=="300"
            assert sql("SELECT sum((s->>'count')::int) FROM characters,jsonb_array_elements(world_state::jsonb#>'{profile,bag,slots}') s WHERE s->>'item'='Sand'")=="12"
            assert sql("SELECT count(*) FROM economy_events WHERE detail LIKE '成交%'")=="1"
            assert sql("SELECT ledger::jsonb->'pending' FROM economy")=="{}"
            await assert_online_only(a)
            await assert_failed_audit(b, offer)
            print("PASS duplicate offer, outbid, concurrent buyout, restart, gold and item conservation")
        finally:
            for p in players:
                if hasattr(p,"ws"):
                    await p.ws.close()
            server.terminate()
            server.wait()


if __name__ == "__main__":
    asyncio.run(main())

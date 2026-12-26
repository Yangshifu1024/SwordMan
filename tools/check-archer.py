"""For 千丝引 use --embroiderer with defaults, then SWORDMAN_EMBROIDERER=0 and --closed.
For 听雨 use --umbrella in both runs and leave SWORDMAN_UMBRELLA unset, then set it to 0.
Disposable loopback smoke test. Start the server with its default settings,
then restart with SWORDMAN_ARCHER=0 and rerun with --closed in the same folder."""
import asyncio
import json
from pathlib import Path
import secrets
import sys

import aiohttp

root = f"http://127.0.0.1:{int(sys.argv[1])}"
closed = "--closed" in sys.argv
umbrella = "--umbrella" in sys.argv
embroidery = "--embroiderer" in sys.argv
school = "Embroiderer" if embroidery else "Umbrella" if umbrella else "Archer"
state = Path(f"target/{school.lower()}-test.json")


async def run(http):
    async def post(route, headers, bad=False, **body):
        async with http.post(root + "/api/" + route, headers=headers, json=body) as response:
            if bad:
                assert 400 <= response.status < 500, response.status
                return
            response.raise_for_status()
            return await response.json()

    async def register():
        async with http.post(root + "/api/register", headers={"x-swordman": "1"}, json={
            "username": secrets.token_hex(6), "password": secrets.token_hex(16)
        }) as res:
            res.raise_for_status()
            return {"Cookie": res.cookies.output(header="", attrs=[]).strip().split(";")[0],
                    "x-swordman": "1"}

    async def roster(headers):
        async with http.get(root + "/api/characters", headers=headers) as res:
            res.raise_for_status()
            return await res.json()

    async def join(headers, actor, old=False):
        ticket = await post("play", headers, id=actor)
        if "confirm" in ticket:
            ticket = await post("play", headers, id=actor, confirm=ticket["confirm"])
        ws = await http.ws_connect(root + "/ws", headers=headers)
        await ws.send_json(dict(kind="Join", version=(3 if embroidery else 2 if umbrella else 1) if old else 4, ticket=ticket["ticket"]))
        reply = await ws.receive_json(timeout=5)
        if old:
            assert reply["code"] == "Version", reply
            await ws.close()
            return
        assert reply["kind"] == "Welcome", reply
        await ws.send_json(dict(kind="Enter"))
        return ws, reply["epoch"]

    if closed:
        first, second = json.loads(state.read_text())
        empty = await register()
        await post("characters", empty, True, school=school, name=secrets.token_hex(4), slot=1)
        assert not await roster(empty)
    else:
        first, second = await register(), await register()
        state.write_text(json.dumps([first, second]))
        await post("characters", first, True, school="Unknown", name="无名", slot=1)
        for slot in range(1, 7):
            await post("characters", first, slot=slot, name=secrets.token_hex(4),
                       school=school if slot % 2 == 0 else "Swordsman")
        await post("characters", first, True, slot=2, school=school, name=secrets.token_hex(4))
        await post("characters", second, slot=1, name=secrets.token_hex(4))
        if umbrella or embroidery:
            duplicate = (await roster(first))[1]["name"]
            await post("characters", second, True, slot=2, school=school, name=duplicate)

            async def compete(name):
                async with http.post(root + "/api/characters", headers=second, json={
                    "slot": 2, "school": school, "name": name
                }) as response:
                    return response.status

            names = [secrets.token_hex(4) for _ in range(2)]
            ok, conflict = sorted(await asyncio.gather(*(compete(name) for name in names)))
            assert ok == 200 and 400 <= conflict < 500, (ok, conflict)
            created = await roster(second)
            assert len(created) == 2 and created[1]["name"] in names
            print("PASS duplicate name rejected and one winner for concurrent slot")
    rows = await roster(first)
    assert [r["school"] for r in rows] == ["Swordsman", school] * 3
    await join(first, rows[0]["id"], True)
    for row in rows + rows[:2]:
        ws, epoch = await join(first, row["id"])
        frame = await ws.receive_json(timeout=5)
        p = json.loads(frame["data"])[0]
        assert p["school"] == row["school"] and str(p["id"]) == row["id"]
        assert p["life"] == (80 if p["school"] == "Archer" else 90 if p["school"] == "Umbrella" else 86 if p["school"] == "Embroiderer" else 100)
        await ws.close()
    print("PASS six slots, reentry, mixed version, creation switch", closed)
    watcher, _ = await join(second, (await roster(second))[0]["id"])
    shooter, epoch = await join(first, rows[1]["id"])

    await asyncio.gather(shooter.receive_json(timeout=5), watcher.receive_json(timeout=5))

    async def collect(ws):
        found = {}
        for _ in range(55):
            msg = await ws.receive_json(timeout=4)
            data = json.loads(msg["data"])
            if umbrella or embroidery:
                hero = data[2] if ws is shooter else next((obj[2] for obj in data[4] if str(obj[0]) == rows[1]["id"]), {})
                visual = hero.get("combat", {}).get("rain", {}).get("flight")
                if embroidery:
                    visual = hero.get("combat", {}).get("silk", {}).get("action")
            else:
                visual = data[6].get("flights", [])
            if visual:
                found[msg["tick"]] = visual
            if found and not visual:
                return found
        raise AssertionError("no flight or no cleanup")

    async def shoot():
        for seq in range(1, 14):
            await shooter.send_json(dict(kind="Intent", version=2, epoch=epoch, sequence=seq,
                                         pressed=2 if seq == 1 else 0, held=2 if seq < 13 else 0,
                                         released=2 if seq == 13 else 0, axis=[1, 0],
                                         jump=False, medicine=False))
            await asyncio.sleep(.065)

    a, b, _ = await asyncio.gather(collect(shooter), collect(watcher), shoot())
    shared = a.keys() & b.keys()
    assert shared and all(a[t] == b[t] for t in shared)
    print("received",len(a),len(b),a[min(shared)])
    if embroidery:
        assert all(frame["slot"] == 1 for frame in a.values())
    elif umbrella:
        assert len({frame["start"] for frame in a.values()}) == 1
        assert any(frame["age"] >= 94 for frame in a.values())
    else:
        assert all(len(frame) == 1 and frame[0][-1] for frame in list(a.values()) + list(b.values()))
    print("PASS two sockets, common ticks", len(shared), "first", a[min(shared)])
    await shooter.close()
    await watcher.close()


async def main():
    async with aiohttp.ClientSession(cookie_jar=aiohttp.DummyCookieJar()) as http:
        await run(http)


if __name__ == "__main__":
    asyncio.run(main())

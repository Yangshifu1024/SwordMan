"""在临时 MySQL 库运行，验证玩家与管理协议、按角色投递、接管和撤销。"""
import asyncio
import os
import secrets
from swordman_tcp import Pool, ADMIN, HEALTH


async def run():
    async with Pool(int(os.getenv("PLAYER_PORT", 12306))) as pool, Pool(
            int(os.getenv("SWORDMAN_ADMIN_PORT", 12345))) as control:
        admin = await control.connect()
        assert (await admin.request("health", kind=HEALTH))["healthy"]

        async def manage(op, **params):
            return await admin.request(op, kind=ADMIN, **params)

        async def change(action, target, data=None):
            v = await manage("preview", action=action, target=target, reason="隔离回归", data=data)
            args = dict(key=v["key"], server=v["server"])
            result = await manage("confirm", **args)
            assert result == await manage("confirm", **args)
            assert result == await manage("result", key=v["key"])
            return result

        assert (await manage("hello"))["protocol"] == 1
        player = await pool.connect()
        assert (await player.request("mode"))["persistent"]
        credentials = dict(username=secrets.token_hex(6), password=secrets.token_hex(16))
        session = (await player.request("register", credentials))["session"]
        peer = await pool.connect()
        await peer.request("list", fail=True)
        await peer.request("login", credentials)
        assert not await peer.request("list")
        await peer.request("logout")
        await peer.request("list", fail=True)
        ids = []
        for slot in (1, 2):
            role = await player.request("create", dict(slot=slot, name=secrets.token_hex(4)))
            ids.append(int(role["id"]))
        initial = await player.request("list")
        overview = await manage("overview", data=dict(tab=0, q=credentials["username"]))
        account = int(overview["players"][0]["id"])
        for tab in range(1, 5):
            await manage("overview", data=dict(tab=tab))
        reward = dict(kind="reward", title="回归奖励", reward={"gold":50}, audience=dict(account=account))
        preview = await manage("preview", action="send", data=reward, reason="二次确认")
        await manage("confirm", key=preview["key"], server="", fail=True)
        outcome = await change("send", 0, reward)
        assert outcome["result"]["recipients"] == 2
        task = outcome["result"]["task"]
        stale = await manage("preview", action="send", data=reward, reason="名单变更")
        third = await player.request("create", dict(slot=3, name=secrets.token_hex(4)))
        await manage("confirm", key=stale["key"], server=stale["server"], fail=True)
        await manage("result", key=stale["key"], fail=True)
        for _ in range(20):
            await asyncio.sleep(.2)
            if await player.request("inbox", dict(actor=ids[0])):
                break
        assert not await player.request("inbox", dict(actor=int(third["id"])))
        for actor in ids:
            msg = dict(actor=actor, task=task)
            await player.request("discard", msg, fail=True)
            await player.request("read", msg)
            await player.request("claim", msg)
            await player.request("claim", msg)
        after = await player.request("list")
        for i in range(2):
            assert int(after[i]["gold"]) == int(initial[i]["gold"]) + 50
        await player.request("delete", dict(id=after[1]["id"], revision=after[1]["revision"]))
        assert len(await player.request("list")) == 2
        await change("restore", ids[1])
        await player.request("claim", dict(actor=ids[1], task=task))
        assert (await player.request("list"))[1]["gold"] == after[1]["gold"]
        delta = await change("adjust", ids[1], {"gold": -10})
        await change("undo", 0, {"key": delta["key"]})
        assert (await player.request("list"))[1]["gold"] == after[1]["gold"]
        daily = await change("send", 0, dict(kind="daily", title="签到", reward={"gold":2}, audience=dict(actor=ids[1])))
        for _ in range(25):
            await asyncio.sleep(.25)
            letters = await player.request("inbox", dict(actor=ids[1]))
            if len(letters) == 2:
                break
        assert len(letters) == 2 and daily["result"]["recipients"] == 1
        await player.request("claim_all", dict(actor=ids[1]))
        await player.request("inbox", dict(actor=ids[1]))
        await player.request("claim_all", dict(actor=ids[1]))
        assert int((await player.request("list"))[1]["gold"]) == int(after[1]["gold"]) + 2
        # 同一批次已领取的资产不回滚，另一个角色尚未领取的附件可撤回。
        last = int(third["id"])
        batch = await change("send", 0, dict(reward, audience={"actors":[ids[1], last, last]}))
        assert batch["result"]["recipients"] == 2
        reward_id = batch["result"]["task"]
        for _ in range(30):
            if any(r["id"] == reward_id for r in await player.request("inbox", dict(actor=last))):
                break
            await asyncio.sleep(.2)
        await player.request("claim", dict(actor=last, task=reward_id))
        revoked = await change("revoke", reward_id)
        assert revoked["result"]["affected"] == 1
        await player.request("claim", dict(actor=ids[1], task=reward_id), fail=True)
        await player.request("claim", dict(actor=last, task=reward_id))
        assert int((await player.request("list"))[2]["gold"]) == int(initial[0]["gold"]) + 50
        await change("send", 0, dict(kind="activity", title="活动", audience=dict(actor=ids[1]), rates=[2,3,1], duration=10))
        await manage("preview", action="adjust", target=ids[1], data=dict(gold=-1), fail=True)
        await manage("preview", action="send", data=dict(reward, reward={"gold":-5}), reason="禁止负奖励", fail=True)
        for op in ("world", "audit", "recycle", "settings", "punishments", "metrics", "tasks", "connections"):
            await manage(op)
        for minutes in (60, 1440, 10080, 43200):
            assert "历史" in await manage("metrics", minutes=minutes)
        await change("setting", 0, dict(key="xp", value=2))
        await change("setting", 0, dict(key="xp", value=1))
        await change("punish", account, dict(kind="mute_world", seconds=90, actor=ids[1]))
        entry = next(row for row in await manage("punishments") if row["角色"] == ids[1])
        await change("lift", entry["ID"])
        activity = dict(kind="activity", title="周期", scope="trial", rates=[3,1,2],
                        audience=dict(actor=ids[0]), duration=3600, period=30, active=15, delay=120)
        await manage("preview", action="send", data=dict(activity, active=31), reason="错误周期", fail=True)
        campaign = (await change("send", 0, activity))["result"]["task"]
        for action in ("pause", "continue", "cancel"):
            await change(action, campaign)
        v = await manage("preview", action="password", target=account, data=credentials, reason="验证脱敏")
        assert credentials["password"] not in str(v)
        await manage("preview", action="password", target=account, data=dict(credentials,username="wrong"),
                     reason="错配保护", fail=True)

        async def join(ticket):
            game = await pool.connect(session)
            await game.send(dict(kind="Join", version=4, ticket=ticket))
            return game, await game.receive()

        select = dict(id=str(ids[0]))
        ticket = (await player.request("play", select))["ticket"]
        game, welcome = await join(ticket)
        assert welcome["kind"] == "Welcome", welcome
        assert (await join(ticket))[1]["kind"] == "Error"
        await game.send(dict(kind="Enter"))
        assert (await game.receive())["kind"] == "Frame"
        # 名册和游戏共享登录令牌。不能在游戏持有租约时通过注销清空控制权。
        await player.request("logout", fail=True)
        applied = await change("adjust", ids[0], {"gold": 11})
        assert applied["result"]["online"] is True
        row = (await player.request("list"))[0]
        assert row["online"] and int(row["gold"]) == int(after[0]["gold"]) + 11
        for _ in range(20):
            rows = await manage("world", line=1)
            if any(str(r["ID"]) == str(ids[0]) and r["类型"] == "玩家" for r in rows):
                break
            await asyncio.sleep(.2)
        else:
            raise AssertionError("地图缺少在线角色")
        confirm = (await player.request("play", select))["confirm"]
        second = await player.request("play", dict(**select, confirm=confirm))
        new, welcome = await join(second["ticket"])
        assert welcome["kind"] == "Welcome", welcome
        await player.request("play", dict(**select, confirm=confirm), fail=True)
        await change("disable", account)
        await player.request("list", fail=True)
        await peer.request("login", credentials, fail=True)
        await change("enable", account)
        await change("punish", account, dict(kind="ban", seconds=60))
        failed=await peer.request("login", credentials, fail=True)
        assert "隔离回归" in failed["error"]
        entry = next(row for row in await manage("punishments") if row["账号"] == account and row["类型"]=="ban")
        await change("lift", entry["ID"])
        await peer.request("login", credentials)
        await new.close()
        print("TCP 双端口、会话、角色接管、奖励去重、回收恢复与审计通过")


if __name__ == "__main__":
    asyncio.run(run())

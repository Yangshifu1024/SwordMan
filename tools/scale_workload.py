"""Authenticated mixed / raid workloads for test-scale.py. Use one fresh DB per run."""
import asyncio
import json
import os
import re
import subprocess


class Workload:
    def __init__(self, scenario, database):
        if os.getenv("MYSQL_HOST") not in (None, "127.0.0.1"):
            raise ValueError("use a disposable local MySQL server")
        self.port = int(os.environ.get("MYSQL_TCP_PORT", "3306"))
        if not re.fullmatch(r"[a-z0-9_]+_test", database or ""):
            raise ValueError("use --fixture-db NAME_test with a fresh local shard")
        self.database = database
        self.raid = scenario == "raid"
        self.hunters = {}
        self.traders = {}
        self.hosts = set()
        self.contributors = set()
        self.pickups = set()
        self.chat = set()
        if self.sql("SELECT count(*) FROM characters") != "0":
            raise ValueError("requires a fresh, empty shard")

    def sql(self, query):
        return subprocess.check_output([
            "mysql", "--no-defaults", "--protocol=TCP", "--host=127.0.0.1",
            f"--port={self.port}", "--user=" + os.environ["MYSQL_USER"],
            "--default-character-set=utf8mb4", "--batch", "--skip-column-names", self.database,
        ], input=query, text=True).strip()

    async def seed(self, users, run):
        # Only the newly registered, disconnected characters, before timing.
        ids = ",".join(str(int(actor)) for _, actor in users)
        if not re.fullmatch(r"[0-9a-f]{4}",run):
            raise ValueError("invalid fixture prefix")
        condition = f"id IN ({ids}) AND name LIKE '{run}%' AND controller IS NULL AND world_state IS NOT NULL"
        for _ in range(100):
            if self.sql(f"SELECT count(*) FROM characters WHERE {condition}") == "100":
                break
            await asyncio.sleep(.1)
        else:
            raise RuntimeError("check fixture database and player leases")
        count = self.sql(f"""START TRANSACTION;
            UPDATE characters SET level=200, gold=100, world_state=JSON_SET(
                world_state, '$.profile.progress.level', 200, '$.profile.bag.gold', 100,
                '$.profile.bag.slots', JSON_ARRAY(JSON_OBJECT('item','Sand','count',4)))
            WHERE {condition} AND (SELECT n FROM (SELECT COUNT(*) n FROM characters) totals)=100;
            SELECT ROW_COUNT();
            COMMIT;""")
        assert count == "100"

    def observe(self, i, state):
        # 下一轮只需角色坐标、存活目标或交易字段。不要让百条连接各自
        # 保留整张 JSON 对象树，导致事件循环在回收时长时间停顿。
        social = state[6]
        if self.raid or i < 80:
            targets = [m["pos"] for m in state[5] if m["hp"] > 0]
            self.hunters[i] = (state[2]["center"], targets)
        elif i >= 90:
            self.traders[i] = (social["name"], social["nonce"], state[0]["bag"])
        if social["hosting"]:
            self.hosts.add(i)
        if social.get("run", {}).get("contribution", 0):
            self.contributors.add(i)
        if i < 90 and state[0]["bag"]["gold"] > 100:
            self.pickups.add(i)
        if i == 0:
            self.chat.update(m for m in social["messages"] if "百人压测" in m)

    @staticmethod
    def operation(epoch, seq, action):
        return dict(kind="Operation", epoch=epoch, sequence=seq, data=json.dumps({"Social":action}))

    def message(self, i, seq, step, intent):
        if self.raid or i < 80:
            (x, _, z), targets = self.hunters[i]
            def distance(pos):
                return (pos[0]-x)**2 + (pos[2]-z)**2
            tx, _, tz = min(targets, key=distance, default=(-20, 0, 146))
            attack = int(bool(targets) and (tx-x)**2+(tz-z)**2 < 9)
            intent.update(axis=[int(d > .65)-int(d < -.65) for d in (tx-x, tz-z)],
                          pressed=attack, held=attack)
            if not self.raid and step % 4 == i % 4:
                intent["travel"] = "Practice"
            return intent
        intent.update(axis=[0, 0])
        if i < 90:
            if step == 0:
                return self.operation(intent["epoch"], seq, {"Host":True})
            return intent
        # Five pairs sell directly, buy and claim staggered over 20 input rounds.
        pair, buyer = divmod(i-90, 2)
        turn = step - pair*4
        if turn == 0 and not buyer:
            action = {"Offer":dict(item="淬锋砂",quantity=2,price=10,buyout=10,
                                   to=self.traders[i+1][0])}
        elif turn == 1 and buyer:
            action = {"Buy":pair+1}
        elif turn == 2:
            action = "Claim"
        elif step % 10 == i-90:
            return self.operation(intent["epoch"], seq, {"Say":["World",f"百人压测{step}"]})
        else:
            return intent
        return self.operation(intent["epoch"], seq, {"Market":[self.traders[i][1],action]})

    def verify(self):
        if self.raid:
            print("raid contributors", len(self.contributors))
            assert len(self.contributors) >= 90
            return
        trades = self.sql("SELECT count(*) FROM economy_events WHERE detail LIKE '成交%'")
        print("mixed trades", trades, "hosts", len(self.hosts), "world messages", len(self.chat),
              "field gold recipients", len(self.pickups))
        assert trades == "5" and self.hosts == set(range(80,90)) and self.chat and self.pickups
        for i in range(90,100):
            bag = self.traders[i][2]
            assert bag["gold"] == (90 if i%2 else 110), bag
            assert sum(s["count"] for s in bag["slots"] if s["item"]=="Sand") == (6 if i%2 else 2)

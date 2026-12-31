"""用隔离 MySQL 库启动独立进程，验证维护与关服后重新启动。"""
import asyncio
import os
import socket
import sys
from contextlib import asynccontextmanager
from urllib.parse import urlsplit

from swordman_tcp import Pool, ADMIN, HEALTH


def local_port():
    with socket.socket() as s:
        s.bind(("127.0.0.1", 0))
        return s.getsockname()[1]


@asynccontextmanager
async def server(path):
    player_port = local_port()
    admin_port = local_port()
    while player_port == admin_port:
        admin_port = local_port()
    env = dict(os.environ, SWORDMAN_BIND=f"127.0.0.1:{player_port}", SWORDMAN_ADMIN_PORT=str(admin_port),
               SWORDMAN_TLS_KEY="", SWORDMAN_TLS_CERT="")
    process = await asyncio.create_subprocess_exec(path, env=env, stdout=asyncio.subprocess.PIPE)
    try:
        first = await asyncio.wait_for(process.stdout.readline(), 30)
        assert f"127.0.0.1:{admin_port}" in first.decode(), first
        async with Pool(admin_port) as admin, Pool(player_port) as player:
            control = await admin.connect()
            assert (await control.request("health", kind=HEALTH))["healthy"]

            async def change(action, delay=0):
                preview = await control.request("preview", {"delay": delay}, kind=ADMIN,
                                                action=action, reason="隔离进程重启演练")
                assert preview["risk"] == 3
                await control.request("confirm", kind=ADMIN, key=preview["key"], server=preview["server"])

            async def maintenance(expected):
                for _ in range(50):
                    rows = await control.request("settings", kind=ADMIN)
                    settings = {x["设置"]: x["当前值"] for x in rows}
                    if "stop" not in settings and settings.get("maintenance", False) == expected:
                        break
                    await asyncio.sleep(.1)
                else:
                    raise AssertionError(settings)
                # 空参数不会实际创建账号。维护锁必须在参数校验之前挡住注册。
                reply = await player.call("register", {}, fail=True)
                assert ("维护" in reply["error"]) == expected, reply

            yield change, maintenance, process
    finally:
        if process.returncode is None:
            process.terminate()
            await asyncio.wait_for(process.wait(), 30)


async def run(path):
    db = urlsplit(os.environ["DATABASE_URL"])
    if db.hostname != "127.0.0.1" or not db.path.endswith(("_ci", "_test")):
        raise ValueError("仅允许本机隔离测试库")
    async with server(path) as (change, maintenance, process):
        await change("maintenance", 30)
        await change("open")
        await maintenance(False)
        await change("maintenance")
        await maintenance(True)
        await change("restart")
        assert await asyncio.wait_for(process.wait(), 30) == 75
    async with server(path) as (change, maintenance, process):
        await maintenance(True)
        await change("open")
        await maintenance(False)
        await change("shutdown")
        assert await asyncio.wait_for(process.wait(), 30) == 0
    async with server(path) as (change, maintenance, _):
        await maintenance(True)
        await change("open")
        await maintenance(False)
    print("维护倒计时取消、维护跨重启、关服和开放服务通过")


if __name__ == "__main__":
    asyncio.run(run(sys.argv[1]))

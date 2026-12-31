"""验证生产服务版本、域名、TLS 1.3 与本机管理协议，不向日志输出响应正文。"""
import asyncio
import ssl
import sys
from swordman_tcp import ADMIN, Client

HOST = "game.swordman.io"


async def check(local, version):
    ctx = ssl.create_default_context()
    ctx.minimum_version = ssl.TLSVersion.TLSv1_3
    player = Client(*await asyncio.open_connection("127.0.0.1" if local else HOST, 12306,
                                                   ssl=ctx, server_hostname=HOST))
    try:
        mode = await player.request("mode")
        if not mode["persistent"] or mode["server_version"] != version:
            raise ValueError("version")
    finally:
        await player.close()
    if local:
        admin = Client(*await asyncio.open_connection("127.0.0.1", 12345))
        try:
            if (await admin.request("hello", kind=ADMIN))["protocol"] != 1:
                raise ValueError("admin")
        finally:
            await admin.close()


if __name__ == "__main__":
    try:
        asyncio.run(asyncio.wait_for(check(sys.argv[1] == "local", sys.argv[2]), 20))
    except Exception as error:
        sys.exit("协议检查失败 " + type(error).__name__)
    print("TLS 1.3、域名、游戏版本及持久化模式通过")

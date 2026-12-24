"""Staged, loopback-only acceptance test on a disposable migrated database.
One authenticated native protocol connection per character. Run without other players.
"""
import asyncio
import base64
import json
import secrets
import statistics
import sys
import time
import zlib
from collections import Counter
import aiohttp


def decode(data, prev):
    def inflate(raw):
        return zlib.decompress(base64.b64decode(raw[1:]), -15) if raw.startswith('~') else raw.encode()
    if not data.startswith('+'):
        return inflate(data)
    a, b, body = data[1:].split(':', 2)
    changed = inflate(body)
    assert changed[:1] == b'='
    return prev[:int(a)] + changed[1:] + prev[len(prev)-int(b):]


async def main(port, hold):
    root = f'http://127.0.0.1:{port}'
    run = secrets.token_hex(2)
    users, sockets, lines, timings, sent = [], [], {}, {}, {}
    errors = []
    seq = 0
    total = 0
    ticks = {}
    async with aiohttp.ClientSession(cookie_jar=aiohttp.DummyCookieJar(),
                                     connector=aiohttp.TCPConnector(limit=2100)) as http:
        async def create(i):
            name = f'{run}{i:04}'
            async with http.post(root+'/api/register', headers={'x-swordman':'1'},
                                 json=dict(username='bench'+name,password=secrets.token_hex(16))) as res:
                res.raise_for_status()
                h = {'Cookie':res.cookies.output(header='',attrs=[]).strip().split(';')[0],
                     'x-swordman':'1'}
            async with http.post(root+'/api/characters',headers=h,json=dict(slot=1,name=name)) as res:
                res.raise_for_status()
                return h,(await res.json())['id']

        async def read(i,ws):
            nonlocal total
            prev = b''
            try:
                async for msg in ws:
                    total += len(msg.data.encode())
                    frame = msg.json()
                    if frame['kind']=='Pong':
                        continue
                    assert frame['kind']=='Frame',frame.get('code')
                    ticks[i]=int(frame["tick"])
                    prev=decode(frame['data'],prev)
                    if i not in lines:
                        lines[i]=json.loads(prev)[6]['line']
                    if i in sent and frame['ack']==seq and i not in timings:
                        timings[i]=time.monotonic()-sent[i]
                errors.append('closed')
            except Exception as exc:
                errors.append(str(exc))

        async def connect(i, overflow=False):
            h,actor=users[i]
            async with http.post(root+'/api/play',headers=h,json=dict(id=actor)) as res:
                ticket=(await res.json())['ticket']
            ws=await http.ws_connect(root+'/ws',headers=h)
            await ws.send_json(dict(kind='Join',version=1,ticket=ticket))
            welcome=await ws.receive_json()
            assert welcome['kind']=='Welcome',welcome
            await ws.send_json(dict(kind='EnterDelta'))
            if overflow:
                reply = await asyncio.wait_for(ws.receive_json(), 10)
                assert reply["kind"] == "Error", reply["kind"]
                await ws.close()
                return
            return ws,welcome['epoch'],asyncio.create_task(read(i,ws))

        async def heartbeat():
            while True:
                await asyncio.sleep(4)
                for ws,_,_ in sockets:
                    if not ws.closed:
                        await ws.send_json(dict(kind='Ping',nonce=1))

        async def wait(values,n):
            for _ in range(300):
                if errors:
                    raise RuntimeError((len(errors),errors[:3]))
                if len(values)==n:
                    return
                await asyncio.sleep(.05)
            raise TimeoutError((n,len(values)))

        for start in range(0,2000,2):
            users.extend(await asyncio.gather(create(start),create(start+1)))
            if len(users)%500==0:
                print('registered',len(users),flush=True)
        users.append(await create(2000))
        ping=asyncio.create_task(heartbeat())
        try:
            for n in (100,500,1000,2000):
                for start in range(len(sockets),n,25):
                    sockets.extend(await asyncio.gather(*(connect(i) for i in range(start,start+25))))
                await wait(lines,n)
                assert max(Counter(lines.values()).values())<=100
                print('joined',n,'lines',len(set(lines.values())),flush=True)
                started=time.monotonic()
                first=total
                start_tick=ticks[0]
                samples=[]
                while time.monotonic()-started<hold or len(samples)<4*n:
                    seq+=1
                    timings.clear()
                    sent.clear()
                    for i,(ws,epoch,_) in enumerate(sockets):
                        sent[i]=time.monotonic()
                        await ws.send_json(dict(kind='Intent',version=1,epoch=epoch,sequence=seq,
                                                axis=[(1,0,-1,0)[(seq-1)%4],0],pressed=0,held=0,
                                                jump=False,medicine=False))
                    await wait(timings,n)
                    samples.extend(timings.values())
                    await asyncio.sleep(.2)
                samples.sort()
                elapsed=time.monotonic()-started
                print(n,'acks',len(samples),'p50/p95/max ms',
                      *(round(1000*v,1) for v in [statistics.median(samples),samples[int(.95*len(samples))],max(samples)]),
                      'Hz',round((ticks[0]-start_tick)/elapsed,1),'bytes/s/player',round((total-first)/elapsed/n),'elapsed',round(elapsed,1),flush=True)
            await connect(2000, overflow=True)
            assert not errors, errors[:3]
            print("PASS 2001st admission refused")
        finally:
            ping.cancel()
            await asyncio.gather(*(ws.close() for ws,_,_ in sockets),return_exceptions=True)
            await asyncio.gather(*(task for _,_,task in sockets),return_exceptions=True)


if __name__=='__main__':
    asyncio.run(main(int(sys.argv[1]),float(sys.argv[2])))

"""Local-only disposable PostgreSQL test. Requires aiohttp. Creates 101 players."""
import asyncio
import base64
from collections import Counter
import json
import secrets
import statistics
import sys
import time
import zlib

import aiohttp


async def run(port, compact):
    root = f'http://127.0.0.1:{port}'
    token = secrets.token_hex(4)
    slots = asyncio.Semaphore(2)
    async with aiohttp.ClientSession(cookie_jar=aiohttp.DummyCookieJar(),
                                     connector=aiohttp.TCPConnector(limit=140)) as http:
        async def create(i):
            name = f'p{token}{i}'
            async with slots:
                async with http.post(root+'/api/register', headers={'x-swordman':'1'},
                                     json=dict(username=name, password=secrets.token_hex(16))) as res:
                    res.raise_for_status()
                    headers = {'Cookie': res.cookies.output(header='', attrs=[]).strip().split(';')[0],
                               'x-swordman':'1'}
                async with http.post(root+'/api/characters', headers=headers,
                                     json=dict(slot=1, name=f'{token[:5]}{i:03d}')) as res:
                    res.raise_for_status()
                async with http.get(root+'/api/characters', headers=headers) as res:
                    return headers, (await res.json())[0]['id']

        users = await asyncio.gather(*(create(i) for i in range(101)))
        print('created', len(users), flush=True)
        sockets = {}
        states = {}
        counts = Counter()
        samples = {}
        sizes = []
        watch_sequence = 0
        errors = []

        async def play(i):
            headers, actor = users[i]
            async with http.post(root+'/api/play', headers=headers, json=dict(id=actor)) as res:
                ticket = (await res.json())['ticket']
            async with http.ws_connect(root+'/ws', headers=headers) as ws:
                await ws.send_json(dict(kind='Join',version=4,ticket=ticket))
                welcome = await ws.receive_json()
                assert welcome['kind']=='Welcome', welcome
                sockets[i] = ws, welcome['epoch']
                await ws.send_json(dict(kind='EnterCompact' if compact else 'Enter'))
                async for message in ws:
                    frame = message.json()
                    assert frame['kind']=='Frame',frame['kind']
                    counts[i] += 1
                    payload = frame['data']
                    if payload.startswith('~'):
                        payload = zlib.decompress(base64.b64decode(payload[1:]), -15)
                    states[i] = json.loads(payload)
                    if watch_sequence and frame['ack'] == watch_sequence and i not in samples:
                        samples[i] = time.monotonic()
                        sizes.append(len(message.data.encode()))

        async def ready(predicate):
            for _ in range(300):
                if errors:
                    raise errors[0]
                if predicate():
                    return
                await asyncio.sleep(.05)
            raise AssertionError((len(states), len(samples), counts.most_common(2)))

        async def watch(i):
            try:
                await play(i)
            except Exception as error:
                errors.append(error)

        tasks = [asyncio.create_task(watch(i)) for i in range(101)]
        await ready(lambda:len(states)==101)
        await asyncio.sleep(1)
        assert Counter(s[6]['line'] for s in states.values()) == {1:100,2:1}
        main = [i for i,s in states.items() if s[6]['line']==1]
        other = next(i for i in states if i not in main)
        peers = json.loads(zlib.decompress(base64.b64decode(states[main[0]][4]), -15))
        assert len(peers)==100 and states[other][4]==[]
        latency = []
        # Alternate walking and standing. Measure each socket from its own
        # send time and avoid locking the test to a single frame phase.
        for seq in range(1, 13):
            await asyncio.sleep(.075 + .009 * (seq % 5))
            samples.clear()
            sent = {}
            watch_sequence = seq
            for i, (ws, epoch) in sockets.items():
                sent[i] = time.monotonic()
                await ws.send_json(dict(kind='Intent', version=2, epoch=epoch, sequence=seq,
                                        axis=[(1, 0, -1, 0)[(seq-1) % 4], 0], pressed=0,
                                        held=0, jump=False, medicine=False))
            await ready(lambda: len(samples) == 101)
            latency.extend(1000 * (samples[i] - sent[i]) for i in samples)
        latency.sort()
        print('compact', compact, 'samples', len(latency), 'ack median/p95/max ms',
              *(round(v, 1) for v in [statistics.median(latency), latency[int(.95 * len(latency))], max(latency)]),
              'mean frame bytes', round(statistics.mean(sizes)))
        a,b = main[:2]
        ws,epoch=sockets[a]
        await ws.send_json(dict(kind='Operation',epoch=epoch,sequence=13,
                                data=json.dumps({'Social':{'Say':['Nearby','hello']}})))
        await ready(lambda:bool(states[b][6]['messages']))
        assert not states[other][6]['messages']
        await ws.close()
        await tasks[a]
        await asyncio.sleep(1)
        del states[a]
        tasks.append(asyncio.create_task(watch(a)))
        await ready(lambda:a in states)
        assert states[a][6]['line']==1 and sockets[a][1]>epoch
        await asyncio.gather(*(ws.close() for ws,_ in sockets.values()))
        await asyncio.gather(*tasks)
        assert not errors,errors
        print('PASS capacity, compressed peers, isolation, movement and reconnect')


if __name__ == '__main__':
    asyncio.run(run(int(sys.argv[1]), "--plain" not in sys.argv))

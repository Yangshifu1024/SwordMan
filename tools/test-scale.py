"""Staged, loopback-only acceptance test on a disposable migrated database.
One authenticated native protocol connection per character. Run without other players.
"""
import argparse
import asyncio
import base64
import csv
import json
import os
import secrets
import random
import statistics
import struct
import time
import zlib
from collections import Counter
import aiohttp
from scale_workload import Workload


def decode(data, prev):
    def inflate(raw):
        return zlib.decompress(base64.b64decode(raw[1:]), -15) if raw.startswith('~') else raw.encode()
    if not data.startswith('+'):
        return inflate(data)
    a, b, body = data[1:].split(':', 2)
    changed = inflate(body)
    assert changed[:1] == b'='
    return prev[:int(a)] + changed[1:] + prev[len(prev)-int(b):]


def relative(previous, patch, fields=False):
    cursor = j = 0
    out = bytearray()

    def number():
        nonlocal j
        value = patch[j]
        j += 1
        if value == 255:
            value, = struct.unpack_from("<I", patch, j)
            j += 4
        return value

    while j < len(patch):
        start = cursor + number()
        if fields:
            tag = patch[j]
            j += 1
            assert start <= len(previous)
            if tag == 128:
                remove, size = number(), number()
                offset, = struct.unpack_from("<H", patch, j)
                j += 2
                assert offset + size <= len(previous) and start + remove <= len(previous)
                out.extend(previous[cursor:start])
                out.extend(previous[offset:offset+size])
                cursor = start + remove
                continue
            if tag > 128:
                out.extend(previous[cursor:start])
                cursor = start
                while cursor < len(previous) and 48 <= previous[cursor] <= 57:
                    cursor += 1
                value = int(previous[start:cursor]) + tag - 192
                assert value >= 0
                out.extend(str(value).encode())
                continue
            remove = tag if tag < 127 else number()
        else:
            remove = number()
        size = number()
        assert start + remove <= len(previous) and j + size <= len(patch)
        out.extend(previous[cursor:start])
        out.extend(patch[j:j+size])
        cursor = start + remove
        j += size
    out.extend(previous[cursor:])
    return bytes(out)


def personal(previous, body):
    if body[:1] == b"\x01":
        return relative(previous, body[1:])
    if body[:1] == b"\x02":
        return relative(previous, zlib.decompress(body[1:], -15))
    return decode(body.decode(), previous)


def motion(previous, mode, body):
    data = zlib.decompress(body, -15)
    count = data[0]
    assert 1 <= count <= 100
    if mode == 5:
        end = 1 + 68 * count
        return data[end:], list(struct.iter_unpack("<17I", data[1:end]))
    text, prior = previous
    size, = struct.unpack_from("<I", data, 1)
    text = relative(text, data[5:5+size], True)
    cursor = 5 + size
    rows = [[0] * 17 for _ in range(count)]
    for c in range(17):
        for r, row in enumerate(rows):
            n = 0
            for shift in range(0, 29, 7):
                b = data[cursor]
                cursor += 1
                assert shift < 28 or b <= 15
                n |= (b & 127) << shift
                if b < 128:
                    break
            old = prior[r][c] if r < len(prior) else 0
            row[c] = (old + ((n >> 1) ^ -(n & 1))) & 0xffffffff
    assert cursor == len(data)
    return text, rows


def crowd(previous):
    if isinstance(previous, bytes):
        return json.loads(previous)
    text, rows = previous
    pieces = iter(text.split(b"\x01"))
    out = bytearray(next(pieces))
    for row in rows:
        for c, n in enumerate(row):
            if c in (9, 10) and n == 0xffffffff:
                continue
            if 3 <= c <= 5:
                n = (n + row[c-3]) & 0xffffffff
            if not 9 <= c <= 14:
                n, = struct.unpack("<f", struct.pack("<I", n))
            out.extend(str(n).encode())
            out.extend(next(pieces))
    assert next(pieces, None) is None
    return json.loads(out)


def reconstruct(previous,mode,body):
    if mode in (5, 6):
        return motion(previous, mode, body)
    if mode == 0:
        return b""
    if mode == 1:
        return zlib.decompress(body,-15)
    assert mode in (2,3,4) and previous
    if not body:
        return previous
    patch = zlib.decompress(body,-15)
    if mode in (3,4):
        return relative(previous, patch, mode == 4)
    cursor = j = 0
    out = bytearray()
    while j<len(patch):
        start,remove,size = struct.unpack_from("<III",patch,j)
        j += 12
        assert cursor<=start<=start+remove<=len(previous)
        out.extend(previous[cursor:start])
        out.extend(patch[j:j+size])
        j += size
        cursor = start+remove
    out.extend(previous[cursor:])
    return bytes(out)


async def delayed_frames(ws, delay):
    # Schedule arrival independently of consumption. Sleeping once per frame
    # would incorrectly cap the simulated packet rate at 1 / delay.
    queue = asyncio.Queue(maxsize=32)

    async def produce():
        async for frame in ws:
            await queue.put((time.monotonic() + delay(), frame))
        await queue.put((0, None))

    async with asyncio.TaskGroup() as group:
        task = group.create_task(produce())
        try:
            while True:
                deadline, frame = await queue.get()
                if frame is None:
                    break
                await asyncio.sleep(max(0, deadline - time.monotonic()))
                yield frame
        finally:
            task.cancel()


async def delayed_send(ws, message, delay):
    await asyncio.sleep(delay)
    await ws.send_json(message)


async def main(port, hold, limit, scenario, fixture_db, legacy, stream_v1, stream_v2, stream_v3, rtt_ms, jitter_ms, archers, umbrellas, embroiderers, synchronized, ack_trace=None):
    workload = Workload(scenario, fixture_db) if scenario in ("mixed","raid") else None
    randomizer = random.Random(186)

    def delay():
        return (rtt_ms/2 + randomizer.uniform(-jitter_ms, jitter_ms)) / 1000

    if rtt_ms:
        print("artificial RTT ms", rtt_ms, "one-way jitter +/- ms", jitter_ms)
    root = f'http://127.0.0.1:{port}'
    run = secrets.token_hex(2)
    users, sockets, lines, timings, sent = [], [], {}, {}, {}
    errors = []
    seq = 0
    total = 0
    traffic = Counter()
    ticks = {}
    placement = {}
    positions = {}
    spawn = {}
    visible = 0
    arrivals = []
    counts = []
    preparing = True
    peak = None
    # 使用单调时钟计算耗时。仅同机诊断时，按固定偏移与服务端的微秒时间对齐。
    trace = csv.writer(ack_trace) if ack_trace else None
    if trace:
        origin_us = time.time_ns() // 1000 - time.monotonic_ns() // 1000
        trace.writerow(("actor", "epoch", "sequence", "tick", "sent_us", "received_us", "ack_us", "processed_us"))
    async with aiohttp.ClientSession(cookie_jar=aiohttp.DummyCookieJar(),
                                     connector=aiohttp.TCPConnector(limit=2100)) as http:
        async def create(i):
            name = f'{run}{i:04}'
            async with http.post(root+'/api/register', headers={'x-swordman':'1'},
                                 json=dict(username='bench'+name,password=secrets.token_hex(16))) as res:
                res.raise_for_status()
                h = {'Cookie':res.cookies.output(header='',attrs=[]).strip().split(';')[0],
                     'x-swordman':'1'}
            school = ("Archer" if i < archers else "Umbrella" if i < archers + umbrellas
                      else "Embroiderer" if i < archers + umbrellas + embroiderers else "Swordsman")
            async with http.post(root+'/api/characters',headers=h,json=dict(slot=1,name=name,school=school)) as res:
                res.raise_for_status()
                return h,(await res.json())['id']

        async def read(i,ws):
            nonlocal total,visible,peak
            peers=b''
            prev = b''
            # The first connection is replaced when seeding a field. Start from the
            # new full baseline and only record binary frame data, never tickets.
            path = os.environ.get("SWORDMAN_RECORD_STREAM") if i == 0 else None
            capture = open(path, "wb") if path else None
            try:
                stream = delayed_frames(ws, delay) if rtt_ms else ws
                async for msg in stream:
                    received = time.monotonic()
                    if msg.type==aiohttp.WSMsgType.BINARY:
                        total+=len(msg.data)
                        magic,epoch,tick,ack,pos,size,mode=struct.unpack_from("<4sIQIIIB",msg.data)
                        assert magic==(b'SM01' if stream_v1 else b'SM02' if stream_v2 else b'SM03' if stream_v3 else b'SM04') and tick>ticks.get(i,0)
                        if not preparing:
                            traffic["personal"] += size
                            traffic["peers"] += len(msg.data)-29-size
                            traffic["header"] += 29
                            traffic["full"] += int(mode in (1,5))
                            traffic["frames"] += 1
                        ticks[i]=tick
                        prev=personal(prev,msg.data[29:29+size])
                        # Validate an entire representative crowd stream. Avoid
                        # decoding the same cell 100 times on the load generator.
                        if i==0:
                            if capture:
                                capture.write(struct.pack("<I", len(msg.data)))
                                capture.write(msg.data)
                            peers=reconstruct(peers,mode,msg.data[29+size:])
                            if peers:
                                assert prev[pos:pos+2]==b"[]"
                                if not preparing and len(arrivals) % 20 == 0:
                                    visible = len(crowd(peers))
                                    counts.append(visible)
                    else:
                        total += len(msg.data.encode())
                        frame = msg.json()
                        if frame['kind']=='Pong':
                            continue
                        assert frame['kind']=='Frame',frame.get('code')
                        ticks[i]=int(frame["tick"])
                        prev=decode(frame['data'],prev)
                        ack=frame['ack']
                    if i == 0 and not preparing:
                        arrivals.append(time.monotonic())
                        if embroiderers and peers and len(arrivals) % 3 == 0:
                            poses = [row[2]["combat"].get("silk", {}).get("action") for row in crowd(peers)]
                            traffic["peak_silk"] = max(traffic["peak_silk"], sum(map(bool, poses)))
                            traffic["peak_cinch"] = max(traffic["peak_cinch"], sum(
                                1 for a in poses if a and a["slot"] == 2))
                        if umbrellas and peers and len(arrivals) % 3 == 0:
                            live = sum(bool(row[2]["combat"].get("rain", {}).get("flight")) for row in crowd(peers))
                            traffic["peak_umbrellas"] = max(traffic["peak_umbrellas"], live)
                        if archers:
                            flights = json.loads(prev)[6].get("flights", [])
                            traffic["peak_arrows"] = max(traffic["peak_arrows"], len(flights))
                            traffic["arrow_frames"] += int(bool(flights))
                    # Every personal delta advances its baseline. Parse game
                    # objects once per acknowledged input on the load generator.
                    acknowledged = i in sent and ack == seq and i not in timings
                    if acknowledged:
                        acknowledged_at = time.monotonic()
                        timings[i] = acknowledged_at - sent[i]
                        # 关闭逐条追踪时也保留最慢确认的身份与帧号，整场结束后只输出一次。
                        if peak is None or timings[i] > peak[0]:
                            peak = (timings[i], i, seq, ticks[i], received - sent[i])
                    if ((workload or scenario == "field") and acknowledged
                            or i not in lines or (preparing and scenario != "town") or scenario == "crowd"):
                        state=json.loads(prev)
                        if workload:
                            if not preparing and scenario == "mixed":
                                expected = {"Field":"Chama"} if i < 90 else "Town"
                                assert state[1]["scene"] == expected, (i,state[1]["scene"])
                            workload.observe(i,state)
                        lines[i]=state[6]['line']
                        positions[i] = state[2]["center"][::2]
                        spawn.setdefault(i, positions[i])
                        placement[i]=(state[1]['scene'],state[2]['center'][2])
                        del state
                    if acknowledged and trace:
                        trace.writerow((users[i][1], sockets[i][1], seq, ticks[i],
                                        origin_us + round(sent[i] * 1e6),
                                        origin_us + round(received * 1e6),
                                        origin_us + round(acknowledged_at * 1e6),
                                        origin_us + time.monotonic_ns() // 1000))
                errors.append('closed')
            except Exception as exc:
                errors.append(repr(exc))
            finally:
                if capture:
                    capture.close()

        async def connect(i, overflow=False):
            h,actor=users[i]
            async with http.post(root+'/api/play',headers=h,json=dict(id=actor)) as res:
                ticket=(await res.json())['ticket']
            ws=await http.ws_connect(root+'/ws',headers=h)
            await ws.send_json(dict(kind='Join',version=4,ticket=ticket))
            welcome=await ws.receive_json()
            assert welcome['kind']=='Welcome',welcome
            await ws.send_json(dict(kind='EnterDelta' if legacy else 'EnterStream' if stream_v1 else 'EnterSparse' if stream_v2 else 'EnterFields' if stream_v3 else 'EnterMotion'))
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

        for start in range(0,limit,2):
            users.extend(await asyncio.gather(*(create(i) for i in range(start,min(start+2,limit)))))
            if len(users)%500==0:
                print('registered',len(users),flush=True)
        if limit == 2000:
            users.append(await create(2000))
        ping=asyncio.create_task(heartbeat())
        try:
            for n in (min(100,limit),500,1000,2000):
                if n>limit: break
                for start in range(len(sockets),n,25):
                    sockets.extend(await asyncio.gather(*(connect(i) for i in range(start,min(start+25,n)))))
                await wait(lines,n)
                if workload:
                    await asyncio.gather(*(ws.close() for ws,_,_ in sockets))
                    await asyncio.gather(*(task for _,_,task in sockets))
                    assert errors.count("closed")==100,errors[:3]
                    sockets.clear()
                    errors.clear()
                    lines.clear()
                    ticks.clear()
                    await workload.seed(users,run)
                    for start in range(0,n,25):
                        sockets.extend(await asyncio.gather(*(connect(i) for i in range(start,start+25))))
                    await wait(lines,n)
                assert max(Counter(lines.values()).values())<=100
                print('joined',n,'lines',len(set(lines.values())),flush=True)
                await asyncio.sleep(2)
                if scenario == "spread":
                    seq += 1
                    for i,(ws,epoch,_) in enumerate(sockets):
                        await ws.send_json(dict(kind="Operation",epoch=epoch,sequence=seq,
                                                data=json.dumps({"Social":{"Line":1+i%4}})))
                    for _ in range(100):
                        if all(lines[i]==1+i%4 for i in range(n)): break
                        await asyncio.sleep(.1)
                    assert all(lines[i]==1+i%4 for i in range(n)), Counter(lines.values())
                    print("balanced", Counter(lines.values()))
                if scenario == "raid":
                    # The authority clears the boss at UTC quarter hours, even mid-run.
                    remaining = 900 - time.time() % 900
                    if remaining <= hold + 2:
                        print("warning: raid rotates in", round(remaining, 1),
                              "seconds; exclude inactive windows and retest", flush=True)
                    seq += 1
                    for ws,epoch,_ in sockets:
                        await ws.send_json(workload.operation(epoch,seq,"Raid"))
                    for _ in range(100):
                        if all("Trial" in scene for scene,_ in placement.values()): break
                        await asyncio.sleep(.05)
                    assert len({str(scene) for scene,_ in placement.values()})==1 and "Trial" in placement[0][0], placement[0]
                    print("entered raid",n,placement[0][0])
                if scenario in ("field","mixed"):
                    fighters = 90 if workload else n
                    # Walk from the inn to the south gate using ordinary validated input.
                    for _ in range(100):
                        seq += 1
                        for i,(ws,epoch,_) in enumerate(sockets[:fighters]):
                            scene,z=placement[i]
                            if scene!="Town": continue
                            await ws.send_json(dict(kind="Intent",version=2,epoch=epoch,sequence=seq,
                                axis=[0,int(z<54)],travel="Interact" if z>=54 else None,
                                pressed=0,held=0,jump=False,medicine=False))
                        if all(scene=={"Field":"Chama"} for scene,_ in (placement[i] for i in range(fighters))): break
                        await asyncio.sleep(.1)
                    assert all(scene=={"Field":"Chama"} for scene,_ in (placement[i] for i in range(fighters))),list(placement.values())[:3]
                    print("entered field",fighters)
                arrivals.clear()
                counts.clear()
                traffic.clear()
                preparing=False
                started=time.monotonic()
                first=total
                start_tick=ticks[0]
                samples=[]
                peak = None
                window_start, window_tick, window_bytes, offset = started, start_tick, first, 0
                raid_active = raid_total = 0
                first_input = seq + 1
                room = placement[0][0] if scenario == "raid" else None
                while time.monotonic()-started<hold or len(samples)<4*n:
                    seq+=1
                    round_start = time.monotonic()
                    timings.clear()
                    sent.clear()
                    scheduled = []
                    for i,(ws,epoch,_) in enumerate(sockets):
                        axis = [(1,0,-1,0)[(seq-1)%4],
                                int(scenario in ("mixed","field") and time.monotonic()-started<3)]
                        # Attack movement slows alternating strides unequally.
                        # Steer back before crossing the 48 m visibility cells,
                        # preserving pauses, combat and the full-crowd assertion.
                        if scenario == "field" and axis[0]:
                            x = positions[i][0]
                            if abs(x) > 14:
                                axis[0] = -1 if x > 0 else 1
                        if scenario == "crowd":
                            # Walk to staggered positions around the inn. The native
                            # observer stays at spawn. Use ordinary inputs only.
                            x,z = positions[i]
                            home_x,home_z = spawn[i]
                            dx = home_x + (i%11-5)*1.35 + (1 if (seq//6+i)%2 else -1) - x
                            dz = home_z + (i//11-4)*1.0 - z
                            axis = [int(d>.8)-int(d<-.8) for d in (dx,dz)]
                        sent[i]=time.monotonic()
                        message = dict(kind="Intent",version=2,epoch=epoch,sequence=seq,
                                       axis=axis,pressed=int(scenario=="field"),held=int(scenario=="field"),
                                       jump=False,medicine=False)
                        if archers and i < archers:
                            frame = (seq + i) % 12
                            message.update(held=2 if frame < 7 else 1,
                                           pressed=2 if frame == 0 else int(frame == 7),
                                           released=2 if frame == 7 else int(frame == 0))
                        if workload:
                            message=workload.message(i,seq,len(samples)//n,message)
                        if (archers + umbrellas <= i < archers + umbrellas + embroiderers
                                and message["kind"] == "Intent" and (scenario != "mixed" or i < 80)):
                            phase = (seq - first_input + (0 if synchronized else i)) % 6
                            message.update(held=int(phase < 3), pressed=2 if phase == 3 else 4 if phase == 4 else 0)
                        if (archers <= i < archers + umbrellas and message["kind"] == "Intent"
                                and (scenario != "mixed" or i < 80)):
                            # Start with K. Release J a round before each subsequent
                            # throw, so the 45-step combo cannot phase-lock all bots.
                            phase = (seq - first_input + (0 if synchronized else i)) % 8
                            message.update(held=int(0 < phase < 7), pressed=2 if phase == 0 else 0)
                        if rtt_ms:
                            scheduled.append(delayed_send(ws,message,delay()))
                        else:
                            await ws.send_json(message)
                    if scheduled:
                        await asyncio.gather(*scheduled)
                    await wait(timings,n)
                    samples.extend(timings.values())
                    if scenario == "field":
                        assert all(placement[i][0] == {"Field": "Chama"} for i in range(n)), "left the field"
                    if scenario == "raid":
                        assert all(placement[i][0] == room for i in range(n)), "left the raid"
                        alive = bool(workload.hunters[0][1])
                        raid_active += int(alive)
                        raid_total += int(alive)
                    # At least 0.2 s idle and a 0.28 s round, so bot behaviour
                    # (and the raid contributor count) does not speed up when
                    # the server acknowledges sooner.
                    await asyncio.sleep(max(.2, .28 - (time.monotonic() - round_start)))
                    now = time.monotonic()
                    span = now - window_start
                    if hold >= 60 and (span >= 30 or now - started >= hold):
                        part = sorted(samples[offset:])
                        print("window", json.dumps(dict(
                            elapsed=round(now-started, 2), n=len(part),
                            p95=round(part[int(.95*len(part))]*1000, 1),
                            p99=round(part[int(.99*len(part))]*1000, 1),
                            hz=round((ticks[0]-window_tick)/span, 2),
                            down=round((total-window_bytes)/span/n),
                            active_rounds=raid_active if scenario == "raid" else None)), flush=True)
                        window_start, window_tick, window_bytes, offset = now, ticks[0], total, len(samples)
                        raid_active = 0
                assert not errors,errors[:3]
                preparing=True
                gaps = sorted(1000*(b-a) for a,b in zip(arrivals,arrivals[1:]))
                if gaps:
                    print("first socket frame gap p95/p99/max ms",
                          *(round(gaps[int(p*(len(gaps)-1))],1) for p in (.95,.99,1)))
                if counts:
                    print("first socket crowd samples/min/max",len(counts),min(counts),max(counts))
                if scenario=="crowd":
                    print("distinct positions",len({(round(x,1),round(z,1)) for x,z in positions.values()}))
                if not legacy and scenario in ("town","crowd","field","raid") and limit==100:
                    assert len(set(lines.values())) == 1, Counter(lines.values())
                    assert counts and min(counts)==100 and max(counts)==100, counts
                    print("verified full crowd",visible)
                if workload:
                    assert len(set(lines.values()))==1
                    if scenario == "mixed" and not legacy:
                        # Hunters may cross cell boundaries while hosts remain
                        # near the gate. Scene membership is checked per seat.
                        assert counts and min(counts)>0 and max(counts)==90, counts
                samples.sort()
                elapsed=time.monotonic()-started
                if traffic:
                    print("B/s/player", {k:round(traffic[k]/elapsed/n) for k in ("personal","peers","header")},
                          "full peer blocks",traffic["full"], "of", traffic["frames"])
                if embroiderers:
                    print("first socket peak silk", traffic["peak_silk"], "cinch", traffic["peak_cinch"])
                    if not legacy and scenario in ("field","crowd","raid"):
                        assert traffic["peak_silk"] > 0, "no embroidery observed"
                if umbrellas:
                    print("first socket peak umbrellas", traffic["peak_umbrellas"])
                    if not legacy and scenario in ("field","crowd","raid"):
                        assert traffic["peak_umbrellas"] > 0, "no umbrellas observed"
                if archers and scenario in ("crowd", "field"):
                    print("first socket peak arrows / frames with arrows", traffic["peak_arrows"], traffic["arrow_frames"])
                    assert traffic["peak_arrows"] > 0, "no arrows observed"
                duration, player, sequence, tick, to_read = peak
                print("peak_ack", json.dumps(dict(actor=users[player][1], epoch=sockets[player][1],
                      sequence=sequence, tick=tick, total_us=round(duration*1e6),
                      send_to_read_us=round(to_read*1e6), over_150ms=sum(t > .15 for t in samples))))
                print(n,'acks',len(samples),'p50/p95/p99/max ms',
                      *(round(1000*v,1) for v in [statistics.median(samples),samples[int(.95*len(samples))],samples[int(.99*len(samples))],max(samples)]),
                      'Hz',round((ticks[0]-start_tick)/elapsed,1),'bytes/s/player',round((total-first)/elapsed/n),'elapsed',round(elapsed,1),flush=True)
                if workload:
                    if scenario == "raid" and umbrellas:
                        print("umbrella contributors", sum(i < umbrellas for i in workload.contributors),
                              "of", umbrellas)
                    if scenario == "raid":
                        print("live raid rounds", raid_total, "of", len(samples) // n)
                    workload.verify()
            if limit < 2000: return
            await connect(2000, overflow=True)
            assert not errors, errors[:3]
            print("PASS 2001st admission refused")
        finally:
            ping.cancel()
            await asyncio.gather(*(ws.close() for ws,_,_ in sockets),return_exceptions=True)
            await asyncio.gather(*(task for _,_,task in sockets),return_exceptions=True)


if __name__=='__main__':
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port",type=int)
    parser.add_argument("hold",type=float)
    parser.add_argument("limit",type=int,choices=(20,99,100,500,1000,2000),nargs="?",default=100)
    parser.add_argument("--scenario",choices=("town","spread","field","crowd","mixed","raid"),default="town")
    parser.add_argument("--ack-trace", type=argparse.FileType("x", encoding="utf-8"),
                        help="将每次输入确认的时间戳写入新的 CSV 文件")
    parser.add_argument("--fixture-db", help="fresh local NAME_test database for mixed or raid")
    parser.add_argument("--stream-v3", action="store_true", help="use EnterFields")
    parser.add_argument("--stream-v2", action="store_true", help="use EnterSparse")
    parser.add_argument("--stream-v1", action="store_true", help="use original EnterStream")
    parser.add_argument("--legacy", action="store_true", help="use EnterDelta instead of binary")
    parser.add_argument("--rtt-ms", type=int, default=0, help="extra round trip for measured inputs and frames")
    parser.add_argument("--jitter-ms", type=int, default=0, help="one-way uniform jitter amplitude")
    parser.add_argument("--archers",type=int,default=0,help="first N characters use longbows and alternate K/J")
    parser.add_argument("--umbrellas",type=int,default=0,help="umbrella characters after archers")
    parser.add_argument("--embroiderers",type=int,default=0,help="needle users after umbrella users")
    parser.add_argument("--synchronized",action="store_true",help="cast skills on the same round")
    args=parser.parse_args()
    if not 0 <= args.embroiderers <= args.limit - args.archers - args.umbrellas:
        parser.error("invalid embroiderer count")
    if not 0 <= args.umbrellas <= args.limit - args.archers:
        parser.error("invalid umbrella count")
    if not 0<=args.archers<=args.limit or args.archers and args.scenario in ("mixed","raid"):
        parser.error("use --archers with town, crowd, spread or field and a valid participant count")
    if not 0 <= args.jitter_ms <= args.rtt_ms / 2:
        parser.error("jitter must be between zero and half the RTT")
    if args.scenario=="crowd" and args.limit not in (99,100):
        parser.error("crowd requires 99 or 100 connections")
    if args.limit!=100 and args.scenario in ("field","spread"):
        parser.error("field and spread require the 100-player benchmark")
    if sum((args.stream_v1, args.stream_v2, args.stream_v3, args.legacy)) > 1:
        parser.error("choose only one protocol")
    if args.scenario in ("mixed","raid") and (args.limit!=100 or args.hold<10 or not args.fixture_db):
        parser.error("mixed and raid require 100 users, >=10 seconds and --fixture-db")
    asyncio.run(main(**vars(args)))

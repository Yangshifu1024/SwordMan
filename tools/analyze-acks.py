"""对齐同机 test-scale 的确认记录和 SWORDMAN_TRACE_ACK=1 的服务端日志。"""
import argparse
import csv
from bisect import bisect_right
from statistics import median
from collections import defaultdict


class Timeline:
    """按输入关联首次发布和实际送达的快照。各存档任务由单个大区顺序执行。"""
    def __init__(self, stream):
        self.writer = csv.writer(stream)
        self.writer.writerow((
            "actor", "epoch", "sequence", "input_tick", "publish_tick", "sent_tick",
            "total_us", "server_us", "to_server_us", "to_step_us", "step_to_publish_us",
            "publish_to_encode_us", "encode_us", "socket_us", "to_read_us", "decode_us",
            "publish_step_lag_us", "simulation_us", "snapshot_us", "movement_us",
            "frames", "ready_to_publish_us", "gated_overlap_us", "store_starts_us"))
        self.ticks = {}
        self.first = {}
        self.work = {}
        self.frames = {}
        self.gates = {}

    def record(self, key, origin, received, ack, times, begin, steps, writes, ends):
        actor, epoch, seq, sent_tick = key
        incoming, encoding, writing, end = times
        first_tick, at = self.first.get(key[:3], (None, None))
        if at is None or first_tick not in steps or at > encoding:
            return
        ready = steps[first_tick][1]
        work = self.work.get(first_tick)
        # 阶段只覆盖最终首次发布那张快照就绪后的等待。排队合并可能跨越更早的步。
        # 旧版日志没有角色范围，不能将恰好重叠的任务记为该角色的依赖。
        overlap, jobs = 0, []
        known = work is not None
        for i in range(bisect_right(ends, ready), len(writes)):
            start, stop, all_held, count = writes[i]
            if start >= at:
                break
            actors = self.gates.get(start, ())
            if not all_held and len(actors) != count:
                known = False
            if all_held or actor in actors:
                jobs.append(str(start))
                overlap += min(stop, at) - max(start, ready)
        self.writer.writerow((
            actor, epoch, seq, self.ticks[key[:3]], first_tick, sent_tick,
            ack-origin, end-incoming, incoming-origin, begin-incoming, at-begin,
            encoding-at, writing-encoding, end-writing, received-end, ack-received,
            *([work[i] for i in (0, 2, 3, 6)] if work else [None]*4),
            self.frames[first_tick], at-ready, overlap if known else None, " ".join(jobs)))


def read_log(lines, timeline=None):
    inputs, steps, published, sent = {}, {}, {}, {}
    writes = []
    for line in lines:
        if not line.startswith("ack_"):
            continue
        event, *args = line.split()
        if event == "ack_input":
            for key in args[2:]:
                identity = tuple(map(int, key.split(":")))
                inputs[identity] = int(args[0])
                if timeline:
                    timeline.ticks[identity] = int(args[1])
        elif event == "ack_step":
            tick, start, ready, *_ = map(int, args)
            steps[tick] = start, ready
            if timeline:
                timeline.frames[tick] = int(args[4])
        elif timeline and event == "ack_work":
            timeline.work[int(args[0])] = tuple(map(int, args[1:]))
        elif timeline and event == "ack_gate":
            timeline.gates[int(args[0])] = set(map(int, args[1:]))
        elif event == "ack_store":
            writes.append(tuple(map(int, args)))
        elif event == "ack_publish":
            actor, epoch, seq, tick, at = map(int, args)
            published[actor, epoch, seq, tick] = at
            if timeline:
                timeline.first.setdefault((actor, epoch, seq), (tick, at))
        elif event == "ack_send":
            actor, epoch, seq, tick, *times = map(int, args)
            sent[actor, epoch, seq, tick] = times
    return inputs, steps, published, sent, writes


def summarize(client, server, details=None):
    timeline = Timeline(details) if details else None
    inputs, steps, published, sent, writes = read_log(server, timeline)
    ends = [stop for _, stop, _, _ in writes]
    samples = defaultdict(list)
    work = defaultdict(list)
    peak, count = None, 0
    for row in csv.DictReader(client):
        count += 1
        actor, epoch, seq, tick, origin, received, ack, processed = (
            int(row[k]) for k in ("actor", "epoch", "sequence", "tick", "sent_us",
                                  "received_us", "ack_us", "processed_us")
        )
        work[seq].append((ack, processed))
        samples["端到端"].append(ack - origin)
        key = actor, epoch, seq, tick
        if peak is None or ack - origin > peak[0]:
            peak = ack - origin, key, received
        if key not in sent or key[:3] not in inputs or tick not in steps:
            continue
        incoming, encoding, writing, end = sent[key]
        begin = inputs[key[:3]]
        start, ready = steps[tick]
        if timeline:
            timeline.record(key, origin, received, ack, sent[key], begin, steps, writes, ends)
        samples["服务端合计"].append(end - incoming)
        samples["构造请求至服务端接收"].append(incoming - origin)
        samples["等待模拟接收"].append(begin - incoming)
        samples["接收步至发帧步开始"].append(start - begin)
        samples["发帧步模拟与快照"].append(ready - start)
        if key in published:
            samples["快照完成至发布"].append(published[key] - ready)
            samples["发布至开始编码"].append(encoding - published[key])
        samples["编码排队及处理"].append(writing - encoding)
        samples["套接字发送"].append(end - writing)
        samples["发送完成至客户端读帧"].append(received - end)
        samples["客户端增量重建等"].append(ack - received)
        samples["计时后场景处理"].append(processed - ack)
    if not count or not samples["服务端合计"]:
        raise ValueError("未找到匹配的确认记录，请检查是否使用同一次压测的 CSV 和服务端日志")
    print("阶段\t样本数\tP50\tP95\tP99\tP99.9\t最大值（毫秒）")
    for label, values in samples.items():
        values.sort()
        tail = (values[int(q * len(values))] for q in (.95, .99, .999))
        print(label, len(values), *(f"{v/1000:.2f}" for v in (median(values), *tail, values[-1])),
              sep="\t")
    duration, key, received = peak
    print("超过 150 毫秒", sum(x > 150000 for x in samples["端到端"]), "/", count)
    print("最慢确认的角色、代次、序号、逻辑帧", *key)
    if key in sent:
        incoming, _, _, end = sent[key]
        busy = sum(max(0, min(b, received) - max(a, end)) for a, b in work[key[2]])
        print(f"端到端 {duration/1000:.2f} ms，服务端 {(end-incoming)/1000:.2f} ms，"
              f"发出至读帧 {(received-end)/1000:.2f} ms，其中同轮其他连接处理占 {busy/1000:.2f} ms")
        if key in published and key[3] in steps:
            ready = steps[key[3]][1]
            wait = published[key] - ready
            overlap = sum(max(0, min(stop, published[key]) - max(start, ready))
                          for start, stop, _, _ in writes)
            print(f"快照等待发布 {wait/1000:.2f} ms，与存档任务重叠 {overlap/1000:.2f} ms")
    if len(samples["服务端合计"]) != count or len(samples["快照完成至发布"]) != count:
        print("部分记录缺少同帧追踪，缺失的阶段已从对应分位数中排除。")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("client", type=argparse.FileType("r", encoding="utf-8"))
    parser.add_argument("server", type=argparse.FileType("r", encoding="utf-8"))
    parser.add_argument("--details", type=argparse.FileType("x", encoding="utf-8"),
                        help="逐条导出首次发布、实际发送和存档等待，新建 CSV")
    summarize(**vars(parser.parse_args()))

"""对齐同机 test-scale 的确认记录和 SWORDMAN_TRACE_ACK=1 的服务端日志。"""
import argparse
import csv
from statistics import median
from collections import defaultdict


def read_log(lines):
    inputs, steps, published, sent = {}, {}, {}, {}
    writes = []
    for line in lines:
        if not line.startswith("ack_"):
            continue
        event, *args = line.split()
        if event == "ack_input":
            for key in args[2:]:
                inputs[tuple(map(int, key.split(":")))] = int(args[0])
        elif event == "ack_step":
            tick, start, ready, *_ = map(int, args)
            steps[tick] = start, ready
        elif event == "ack_store":
            writes.append(tuple(map(int, args)))
        elif event == "ack_publish":
            actor, epoch, seq, tick, at = map(int, args)
            published[actor, epoch, seq, tick] = at
        elif event == "ack_send":
            actor, epoch, seq, tick, *times = map(int, args)
            sent[actor, epoch, seq, tick] = times
    return inputs, steps, published, sent, writes


def summarize(client, server):
    inputs, steps, published, sent, writes = read_log(server)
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
    summarize(**vars(parser.parse_args()))

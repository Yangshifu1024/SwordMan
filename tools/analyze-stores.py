"""按存档任务聚合 SWORDMAN_TRACE_ACK=1 日志。只分析已完成的成功任务。"""
import argparse
import csv
from collections import Counter


PHASES = {
    "run": "任务调度", "acquire": "获取连接", "begin": "开启事务",
    "build_select": "构造锁定查询", "select": "锁定查询往返",
    "build_update": "构造角色更新", "update": "角色更新往返",
    "audit": "金币流水处理", "ledger": "账本更新", "journal": "结算流水处理",
    "commit": "提交往返（含自动提交的更新）", "verify": "部分命中核对", "directory": "独立目录写入", "done": "任务收尾",
    "notify": "返回模拟线程", "total": "存档总耗时",
}


def window(records):
    rows = csv.DictReader(records)
    first = last = None
    for row in rows:
        sent, ack = int(row["sent_us"]), int(row["ack_us"])
        first = min(first, sent) if first is not None else sent
        last = max(last, ack) if last is not None else ack
    if first is None:
        raise ValueError("确认记录为空")
    return first, last


def parse(lines, bounds=None):
    jobs, finished = {}, {}
    for line in lines:
        if line.startswith("ack_store "):
            _, start, end, barrier, held = line.split()
            finished[int(start)] = int(end), int(barrier), int(held)
        elif line.startswith("tx_trace "):
            _, start, kind, size, ok, *marks = line.split()
            if int(start) in jobs:
                raise ValueError("存档任务时间重复，请逐进程分析日志")
            jobs[int(start)] = kind, int(size), int(ok), marks
    skipped = Counter()
    found = []
    for start in sorted(jobs.keys() | finished.keys()):
        if bounds and not bounds[0] <= start <= bounds[1]:
            continue
        if start not in finished or start not in jobs:
            skipped["缺失配对"] += 1
            continue
        end, barrier, held = finished[start]
        kind, size, ok, marks = jobs[start]
        if not ok or any(m.startswith("retry=") for m in marks):
            skipped["重试" if ok else "失败"] += 1
            continue
        row = dict(start_us=start, end_us=end, kind=kind, rows=size, global_wait=barrier,
                   dirty=held, total=end-start)
        prior = start
        for mark in marks:
            name, raw = mark.split("=")
            at = int(raw)
            if name not in PHASES or name in row or not prior <= at <= end:
                raise ValueError(f"任务 {start} 的阶段或时序异常 {name}")
            row[name] = at - prior
            prior = at
        if "run" not in row or "done" not in row or (kind != "directory" and "commit" not in row):
            raise ValueError(f"任务 {start} 的阶段不完整")
        row["notify"] = end - prior
        found.append(row)
    return found, skipped


def report(rows):
    print("阶段\t次数\tP50\tP95\tP99\t最大值（毫秒）")
    for key, label in PHASES.items():
        values = sorted(row[key] for row in rows if key in row)
        if values:
            print(label, len(values), *(f"{values[int(q*len(values))]/1000:.3f}"
                                       for q in (.5, .95, .99)), f"{values[-1]/1000:.3f}", sep="\t")
    worst = max(rows, key=lambda r: r["total"])
    print("最慢任务", worst["start_us"], worst["kind"], "计划行数", worst["rows"])
    print(" ".join(f"{label}={worst[k]/1000:.3f}" for k, label in PHASES.items() if k in worst))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("server", type=argparse.FileType("r", encoding="utf-8"))
    parser.add_argument("--ack-trace", type=argparse.FileType("r", encoding="utf-8"),
                        help="仅统计首条输入发出至末条确认期间启动的任务")
    parser.add_argument("--csv", type=argparse.FileType("x", encoding="utf-8"),
                        help="逐任务写入新文件，时间单位为微秒")
    args = parser.parse_args()
    samples, excluded = parse(args.server, window(args.ack_trace) if args.ack_trace else None)
    print("排除记录", dict(excluded))
    if not samples:
        parser.error("没有匹配的存档任务，请检查追踪开关及日志时间范围")
    print("任务类型", dict(Counter(row["kind"] for row in samples)))
    report(samples)
    if args.csv:
        writer = csv.DictWriter(args.csv, fieldnames=["start_us", "end_us", "kind", "rows",
                                                     "global_wait", "dirty", *PHASES])
        writer.writeheader()
        writer.writerows(samples)

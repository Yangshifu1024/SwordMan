"""Summarize completed 100-player test-scale logs. Fail closed on missing runs."""
import json
from pathlib import Path
import re
import sys


def summarize(root, label, count, raid, who="umbrellas"):
    log = (root / f"{label}.run").read_text()
    if "Traceback" in log or "verified full crowd 100" not in log:
        raise ValueError("incomplete crowd")
    line = next(line for line in log.splitlines() if line.startswith("100 acks "))
    fields = line.split()
    p95, p99, hz, down, elapsed = map(float, (fields[i] for i in (6, 7, 10, 12, 14)))
    peak = int(re.search(rf"first socket peak {who} (\d+)", log)[1]) if count else 0
    if elapsed < 300 or (count and not peak):
        raise ValueError(line)
    passed = hz >= 59 and p95 <= 100 and p99 <= 150
    if raid:
        active, total = map(int, re.search(r"live raid rounds (\d+) of (\d+)", log).groups())
        passed &= down <= 29000
        if (active != total or active * 100 != int(fields[2])
                or int(re.search(r"^raid contributors (\d+)", log, re.M)[1]) < 90):
            raise ValueError("raid duration, traffic or contribution")
    samples = [line.split() for line in (root / "resources.log").read_text().splitlines()
               if line.startswith(label + " ")]
    if len({s[1] for s in samples}) != 1:
        raise ValueError("missing or ambiguous resource samples")
    cpu = 100 * (float(samples[-1][4]) - float(samples[0][4])) / (int(samples[-1][2]) - int(samples[0][2]))
    rss = max(int(s[3]) for s in samples) / 1024
    step = max(p["p99"] for line in (root / f"{label}.host").read_text().splitlines()
               if line.startswith("perf ") for p in json.loads(line[5:]) if p["name"] == "整区单步 μs")
    return passed, f"{peak} | {hz:.1f} | {p95}/{p99} | {down:.0f} | {step/1000:.2f} | {cpu:.1f} | {rss:.0f}"


if __name__ == "__main__":
    failed = False
    silk = sys.argv[2:] == ["embroiderer"]
    who, active = ("绣娘", "动作") if silk else ("伞客", "活伞")
    print(f"| 场景 | {who} | 轮 | {active}峰值 | Hz | P95/P99 ms | B/s/人 | 单步 P99 峰值 ms | CPU % | RSS MiB | 通过 |")
    print("|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|---:|")
    for scene in ("crowd", "field", "raid"):
        for count in (0, 20, 50, 100):
            for run in (1, 2, 3):
                label = f"{scene}{count}_{run}"
                try:
                    passed, row = summarize(Path(sys.argv[1]), label, count, scene == "raid",
                                            "silk" if silk else "umbrellas")
                except (OSError, ValueError, TypeError, StopIteration, ZeroDivisionError) as error:
                    failed = True
                    print(label, "FAIL", error, file=sys.stderr)
                    continue
                if not passed:
                    failed = True
                    print(label, "FAIL", row, file=sys.stderr)
                print(f"| {scene} | {count} | {run} | {row} | {'是' if passed else '否'} |")
    sys.exit(int(failed))

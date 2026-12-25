"""Summarize SwordMan server stderr. No database access or operator login needed."""
import argparse
import json


def report(path, top):
    windows = 0
    peaks = {}
    stalls = []
    with open(path, encoding="utf-8") as log:
        for line in log:
            if line.startswith("slow_step "):
                stalls.append(json.loads(line[10:]))
            elif line.startswith("perf "):
                windows += 1
                for row in json.loads(line[5:]):
                    name = row["name"]
                    peaks[name] = max(peaks.get(name, 0), row["p99"])
    print(path, "windows", windows, "maximum window p99", json.dumps(peaks, ensure_ascii=False))
    if not stalls:
        print("No slow_step records")
        return
    # Startup and reconnect batches are included. The cumulative scheduler
    # counters and wall-clock stages overlap, so don't add them together.
    budget = 1_000_000 // 60
    print("over budget", sum(r["work_us"] > budget for r in stalls),
          "database alone over budget", sum(r["db_us"] > budget for r in stalls),
          "worst logged start lag (us)", max(r["lag_us"] for r in stalls))
    for row in sorted(stalls, key=lambda r: r["work_us"], reverse=True)[:top]:
        print("slow_step", json.dumps(row, sort_keys=True))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("logs", nargs="+")
    parser.add_argument("--top", type=int, default=3, help="number of slowest steps per log")
    args = parser.parse_args()
    for log in args.logs:
        report(log, max(0, args.top))

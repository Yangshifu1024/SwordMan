#!/usr/bin/env python3
"""Validate a window run, then extract intervals between actual Metal presents."""
import argparse
import csv
import json
import math
from pathlib import Path
import re
import tempfile


def require(condition, message):
    if not condition:
        raise ValueError(message)


def records(path):
    with path.open(newline='') as file:
        rows = list(csv.DictReader(file))
    require(rows, f'empty file {path.name}')
    return rows


def read_screen(run):
    """Read the log and both CSVs before the runner writes metadata.json."""
    folder = Path(run)
    if folder.is_file():
        folder = folder.parent
    path = folder / 'metal-present.csv'
    rows = records(path)
    frames = records(folder / 'frames.csv')
    log = (folder / 'game.log').read_text(errors='replace')
    captures = re.findall(r'(?m)^Metal presentation PID (\d+), (\d+) submissions, (.+)$', log)
    require(len(captures) == 1, 'expected exactly one Metal capture in game.log')
    pid, count, recorded_path = captures[0]
    require(int(pid) > 0 and int(count) == len(rows), 'incomplete Metal trace')
    require(Path(recorded_path).resolve() == path.resolve(), 'trace path differs from game.log')
    require({r['pid'] for r in rows} == {pid}, 'Metal capture PID differs from game.log')
    require({r['surface'] for r in rows} == {'0'}, 'missing or multiple presentation surfaces')
    bounds = {(r['start_s'], r['end_s']) for r in rows}
    require(len(bounds) == 1, 'multiple sampling intervals')
    start, end = map(float, bounds.pop())
    require(0 < start < end and math.isfinite(end), 'invalid host time bounds')
    require(all(r['warm'] in ('0', '1') for r in frames), 'invalid warmup markers')
    sample = [r for r in frames if r['warm'] == '0']
    require(sample and sample == frames[-len(sample):], 'missing or fragmented sample')
    elapsed = sum(int(r['interval_us']) for r in sample)
    # Every interval is truncated to whole microseconds by capacity.rs.
    # Allow an additional 2 ms for the two adjacent clock reads.
    delta = (end - start) * 1e6 - elapsed
    require(-2000 <= delta <= 2000 + len(sample), 'First and Metal sample durations differ')
    times, ids = [], set()
    submitted, dropped, missing, invalid = 0, 0, 0, 0
    previous = 0.
    for r in rows:
        obj = int(r['drawable_id'])
        t, p = float(r['submitted_s']), float(r['presented_s'])
        require(obj >= 0 and obj not in ids, f'invalid or repeated drawable ID {obj}')
        ids.add(obj)
        require(math.isfinite(t) and 0 < t >= previous, 'non-monotonic submission times')
        previous = t
        inside = start <= t < end
        submitted += int(inside)
        if r['status'] == 'displayed':
            require(math.isfinite(p) and p >= t, 'invalid presentedTime')
            # Include a frame submitted just before the boundary if Metal
            # actually displayed it inside. Ignore late post-sample displays.
            if start <= p < end:
                times.append(p)
        else:
            require(p == 0., 'unexpected presentation time for skipped or unknown drawable')
            if r['status'] == 'dropped':
                dropped += int(inside)
            elif r['status'] == 'missing':
                missing += int(t < end)
            elif r['status'] == 'invalid':
                invalid += int(t < end)
            else:
                raise ValueError(f'unknown Metal callback status {r["status"]!r}')
    require(not missing and not invalid, f'incomplete callbacks: missing={missing}, invalid={invalid}')
    times.sort()
    require(submitted and len(times) >= 2, 'too few Metal presentations')
    intervals = [round((b - a) * 1e6, 3) for a, b in zip(times, times[1:])]
    require(min(intervals) > 0, 'duplicate display timestamps')
    return dict(screen_us=intervals, screen_source='MTLDrawable.presentedTime',
                metal=dict(pid=int(pid), sample_s=round(end - start, 9),
                           submissions=submitted, dropped_submissions=dropped,
                           displayed=len(times), missing=missing, invalid=invalid,
                           first_offset_us=round((times[0] - start) * 1e6, 3),
                           tail_us=round((end - times[-1]) * 1e6, 3),
                           unfocused_frames=sum(r['focused'] != '1' for r in frames)))


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('run', type=Path, help='run folder containing log, frames and Metal CSV')
    parser.add_argument('--attach', action='store_true', help='merge into this run’s metadata.json')
    args = parser.parse_args()
    folder = args.run.parent if args.run.is_file() else args.run
    result = read_screen(folder)
    if args.attach:
        path = folder / 'metadata.json'
        meta = json.loads(path.read_text())
        require(meta.get('surface', 'window') == 'window', 'window data only')
        require(not set(meta.get('flags', [])) &
                {'--capacity-sync', '--capacity-texture', '--capacity-proof'}, 'wrong target')
        for key in result:
            require(key not in meta or meta[key] == result[key], f'existing {key} differs')
        meta.update(result)
        with tempfile.NamedTemporaryFile(mode='w', dir=folder, delete=False) as file:
            json.dump(meta, file, ensure_ascii=False, indent=2, allow_nan=False)
            file.write('\n')
        Path(file.name).replace(path)
    print(json.dumps(result, allow_nan=False))


if __name__ == '__main__':
    main()

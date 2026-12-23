#!/usr/bin/env python3
"""Validate actual Metal presents and summarize optional drawable GPU timings."""
import argparse
from collections import Counter
import csv
from dataclasses import dataclass
import json
import math
from pathlib import Path
import re
import tempfile

GPU_COLUMNS = {
    'gpu_submit_s', 'gpu_start_s', 'gpu_end_s', 'gpu_submits',
    'gpu_buffers', 'gpu_callbacks', 'gpu_timed', 'gpu_status',
}
GPU_STATES = ('complete', 'untracked', 'missing', 'invalid')
BUDGET_US = 16667


def require(condition, message):
    if not condition:
        raise ValueError(message)


def records(path):
    with path.open(newline='') as file:
        reader = csv.DictReader(file)
        fields = reader.fieldnames or []
        require(len(fields) == len(set(fields)), f'duplicate column in {path.name}')
        rows = list(reader)
    require(rows, f'empty file {path.name}')
    require(all(None not in r and None not in r.values() for r in rows),
            f'wrong column count in {path.name}')
    return rows


def us(seconds):
    return round(seconds * 1e6, 3)


def percentiles(values):
    """Nearest ranks, matching capacity-report.py. No observations is not zero."""
    ordered = sorted(values)
    if not ordered:
        return None
    return {f'p{q}': ordered[(q * len(ordered) - 1) // 100] for q in (50, 95, 99)}


@dataclass(frozen=True)
class Drawing:
    status: str
    submit: float  # first real command buffer commit
    start: float
    end: float
    request: float  # CPU enters HAL present, possibly after GPU completion
    display: float


@dataclass(frozen=True)
class SharedDisplay:
    """An observed screen time without an identifiable GPU timeline."""
    display: float
    status: str = 'coalesced'


def drawing(row):
    state = row['gpu_status']
    require(state in GPU_STATES, f'unknown GPU status {state!r}')
    submits, buffers, callbacks, timed = (int(row['gpu_' + key]) for key in
                                          ('submits', 'buffers', 'callbacks', 'timed'))
    submit, start, end = (float(row['gpu_' + key + '_s']) for key in ('submit', 'start', 'end'))
    request, display = float(row['submitted_s']), float(row['presented_s'])
    require(all(math.isfinite(t) and t >= 0 for t in (submit, start, end)), 'invalid GPU time')
    require(0 <= timed <= callbacks <= buffers, 'inconsistent GPU callbacks')
    if not buffers:
        require(submits == submit == start == end == 0, 'inconsistent untracked GPU row')
        expected = 'untracked'
    else:
        require(0 < submits <= buffers and submit > 0, 'inconsistent GPU submission counts')
        require((submit <= start <= end if timed else start == end == 0), 'invalid GPU time range')
        expected = 'missing' if callbacks < buffers else 'invalid' if timed < buffers else 'complete'
    require(state == expected, 'inconsistent GPU status')
    # Reject the attribution, not the independent display sample, when valid
    # GPU timestamps contradict the drawable chronology.
    if state == 'complete' and (submit > request or (display and end > display)):
        state = 'clock_conflict'
    return Drawing(state, submit, start, end, request, display)


def gpu_stats(rows, displayed=False):
    """Only fully timed drawables contribute to timing percentiles."""
    out = dict(count=len(rows))
    out.update({key: sum(r.status == key for r in rows) for key in GPU_STATES + ('clock_conflict',)})
    if shared := sum(r.status == 'coalesced' for r in rows):
        out['coalesced'] = shared
    valid = [r for r in rows if r.status == 'complete']
    out['submit_to_start_us'] = percentiles(us(r.start - r.submit) for r in valid)
    # First start to last end can include gaps between command buffers.
    out['span_us'] = percentiles(us(r.end - r.start) for r in valid)
    if displayed:
        out['end_to_display_us'] = percentiles(us(r.display - r.end) for r in valid)
        out['ready_to_display_us'] = percentiles(
            us(r.display - max(r.end, r.request)) for r in valid)
    return out


def deadline_stats(gaps):
    """Compare this drawable's milestones to the previous actual display.

    The budget is a diagnostic cutoff, not a compositor latch deadline. Both
    milestones being early does not prove which part of presentation waited.
    """
    stats = gpu_stats([row for _, row in gaps], displayed=True)
    counts = dict(gpu_only_late=0, request_only_late=0, both_late=0, both_in_time=0, unknown=0)
    pending = dict(not_submitted=0, not_started=0, within_span=0)
    for previous, row in gaps:
        if row.status != 'complete':
            key = 'unknown'
        else:
            gpu_late = us(row.end - previous) > BUDGET_US
            request_late = us(row.request - previous) > BUDGET_US
            if gpu_late:
                if us(row.submit - previous) > BUDGET_US:
                    pending['not_submitted'] += 1
                elif us(row.start - previous) > BUDGET_US:
                    pending['not_started'] += 1
                else:
                    pending['within_span'] += 1
            if gpu_late and request_late:
                key = 'both_late'
            elif gpu_late:
                key = 'gpu_only_late'
            elif request_late:
                key = 'request_only_late'
            else:
                key = 'both_in_time'
        counts[key] += 1
    stats['deadline'] = counts
    stats['gpu_pending'] = pending
    return stats


def gpu_report(rows, start, end, intervals, shared):
    # Validate every row, including every member of a shared timestamp.
    draws = [drawing(r) for r in rows]
    submitted = [r for r in draws if start <= r.request < end]
    dropped = [r for r in submitted if not r.display]
    displayed = [r for r in draws if start <= r.display < end]
    if shared:
        # Never select a winner among callbacks. Keep the shared timestamp as
        # the boundary of both neighbouring gaps, with no GPU attribution for
        # the gap ending there. Preserve any contradictory clock reading.
        conflicts = {r.display for r in displayed if r.status == 'clock_conflict'}
        displayed = [r for r in displayed if r.display not in shared]
        displayed.extend(SharedDisplay(t, 'clock_conflict' if t in conflicts else 'coalesced')
                         for t in shared)
        # Count every submission but exclude ambiguous timings here as well.
        submitted = [SharedDisplay(r.display) if r.status == 'complete' and r.display in shared
                     else r for r in submitted]
    displayed.sort(key=lambda r: r.display)
    # A dropped drawable must never serve as either endpoint of a screen gap.
    gaps = [(a.display, b) for a, b in zip(displayed, displayed[1:])]
    require(len(gaps) == len(intervals), 'GPU and display window mismatch')
    p95 = percentiles(intervals)['p95']
    return dict(
        budget_us=BUDGET_US, screen_p95_us=p95,
        submitted=gpu_stats(submitted), dropped=gpu_stats(dropped),
        displayed=gpu_stats(displayed, displayed=True),
        over_budget=deadline_stats([g for g, d in zip(gaps, intervals) if d > BUDGET_US]),
        p95_tail=deadline_stats([g for g, d in zip(gaps, intervals) if d >= p95]),
    )


def read_screen(run, *, coalesced=False):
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
    callbacks = len(times)
    shared = set()
    if coalesced:
        # Collapse only exact matches within the actual presentation window.
        counts = Counter(times)
        shared = {t for t, n in counts.items() if n > 1}
        times = list(counts)
    times.sort()
    require(submitted and len(times) >= 2, 'too few Metal presentations')
    intervals = [us(b - a) for a, b in zip(times, times[1:])]
    require(min(intervals) > 0, 'duplicate display timestamps')
    result = dict(screen_us=intervals, screen_source='MTLDrawable.presentedTime',
                  metal=dict(pid=int(pid), sample_s=round(end - start, 9),
                             submissions=submitted, dropped_submissions=dropped,
                             displayed=len(times), missing=missing, invalid=invalid,
                             first_offset_us=us(times[0] - start),
                             tail_us=us(end - times[-1]),
                             unfocused_frames=sum(r['focused'] != '1' for r in frames)))
    if coalesced:
        result['metal'].update(coalesced=True, display_callbacks=callbacks,
                               duplicate_callbacks=callbacks - len(times),
                               coalesced_timestamps=len(shared))
    if GPU_COLUMNS.intersection(rows[0]):
        require(GPU_COLUMNS.issubset(rows[0]), 'partial GPU schema')
        result['gpu'] = gpu_report(rows, start, end, intervals, shared)
    return result


def main():
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument('run', type=Path, help='run folder containing log, frames and Metal CSV')
    parser.add_argument('--attach', action='store_true', help='merge into this run’s metadata.json')
    parser.add_argument('--coalesced', action='store_true',
                        help='count simultaneous display callbacks once without GPU attribution')
    args = parser.parse_args()
    folder = args.run.parent if args.run.is_file() else args.run
    result = read_screen(folder, coalesced=args.coalesced)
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

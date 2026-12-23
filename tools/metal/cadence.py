#!/usr/bin/env python3
"""Audit missed refreshes in a previously validated Metal capture.

Read raw rows so the report also works after unpacking an archive without
game.log. Never infer GPU readiness from a shared presentation timestamp.
"""
import argparse
from collections import Counter
import json
import math
from pathlib import Path

from screen import BUDGET_US, drawing, percentiles, records, require, us


def cadence(draws, start, end, hz, intervals):
    require(0 < start < end and math.isfinite(end), 'invalid window')
    require(hz and math.isfinite(hz) and hz > 0, 'unknown display frequency')
    period = 1_000_000 / hz
    slots = math.floor(BUDGET_US / period)
    require(slots >= 1, 'refresh period exceeds the budget')
    shown = [d for d in draws if start <= d.display < end]
    counts = Counter(d.display for d in shown)
    by_time = {d.display: d for d in shown if counts[d.display] == 1}
    times = sorted(counts)
    gaps = [us(b - a) for a, b in zip(times, times[1:])]
    require(gaps and gaps == intervals, 'metadata and presentation gaps disagree')
    long = [i for i, dt in enumerate(gaps) if dt > BUDGET_US]
    followed = 0
    slack = []
    for i in long:
        # A single refresh after a long interval can mask uneven pacing
        # in the average FPS. It never cancels the missed interval.
        if i + 1 < len(gaps) and abs(gaps[i + 1] - period) < 0.1 * period:
            followed += 1
        row = by_time.get(times[i + 1])
        if row is not None and row.status == 'complete':
            # This is the last nominal refresh within budget, not a known
            # compositor deadline. The observed slack is not proof of cause.
            ready = max(row.request, row.end)
            slack.append(round(slots * period - us(ready - times[i]), 3))
    return dict(intervals=len(gaps), late=len(long), followed_by_one=followed,
                refreshes_in_budget=slots, unknown=len(long) - len(slack),
                ready_by_refresh=sum(t >= 0 for t in slack), slack_us=percentiles(slack))


def audit(path):
    meta = json.loads((path / 'metadata.json').read_text())
    require(meta['screen_source'] == 'MTLDrawable.presentedTime', 'missing Metal trace')
    require(meta['metal']['unfocused_frames'] == 0, 'game lost focus')
    rows = records(path / 'metal-present.csv')
    require({int(r['pid']) for r in rows} == {meta['metal']['pid']}, 'mixed process')
    bounds = {(r['start_s'], r['end_s']) for r in rows}
    require(len(bounds) == 1, 'mixed clocks')
    start, end = map(float, bounds.pop())
    return cadence([drawing(row) for row in rows], start, end, meta['display_hz'], meta['screen_us'])


if __name__ == '__main__':
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('folders', nargs='+', type=Path)
    for folder in parser.parse_args().folders:
        print(folder.name, json.dumps(audit(folder)))

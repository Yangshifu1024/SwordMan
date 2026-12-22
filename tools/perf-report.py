#!/usr/bin/env python3
"""Summarize SwordMan --profile CSV files or macOS Metal HUD logs."""
import csv
import json
import sys
from collections import defaultdict
from math import ceil, sqrt
from statistics import mean


def percentile(values, fraction):
    return sorted(values)[ceil(fraction * len(values)) - 1]


def timings(name, values):
    p50, p95, p99 = (percentile(values, n) for n in (.50, .95, .99))
    slow = sum(d > 20 for d in values) / len(values)
    very_slow = sum(d > 100 / 3 for d in values) / len(values)
    return (f'{name:7} {len(values):5} {mean(values):6.2f} {p50:6.2f} {p95:6.2f} '
            f'{p99:6.2f} {max(values):7.2f} {slow:7.1%} {very_slow:7.2%}')


HEADER = 'sample      N   mean    p50    p95    p99     max   >20ms   >33ms'


def metal(paths):
    # Apple logs a frame counter, two memory counters, then present/GPU pairs.
    present, gpu = [], []
    for path in paths:
        with open(path) as f:
            for line in f:
                if 'metal-HUD: ' in line:
                    fields = line.split('metal-HUD: ', 1)[1].strip().split(',')
                    present.extend(map(float, fields[3::2]))
                    gpu.extend(map(float, fields[4::2]))
    if not present or len(present) != len(gpu):
        raise SystemExit('Missing or incomplete Metal HUD timing pairs')
    print(HEADER)
    print(timings('present', present))
    print(timings('GPU', gpu))


def layer(paths):
    """Report displayed intervals, keeping first-bucket startup effects separate."""
    if not paths:
        raise SystemExit('Supply one or more layer-*.json paths from metal-profile.py')
    for path in paths:
        with open(path) as f:
            records = json.load(f)
        for record in records:
            for surface in record['Layers']:
                session = surface['Total Session Stats']
                rendered = session['Presented Frame Stats']
                frames = rendered['Frame Count']
                if not frames:
                    continue
                buffers = rendered['Command Buffer Count'] / frames
                gpu = rendered['On-GPU Walltime Stats']['Average (ms)']
                wait = rendered['Next Drawable Wait Walltime Stats']['Average (ms)']
                print(f'{path} PID {record["PID"]}   {frames} presented frames   '
                      f'{buffers:.2f} buffers/frame   GPU {gpu:.2f} ms   wait {wait:.2f} ms')
                buckets = [b['Frame-On-Glass Interval Stats'] for b in surface['Stats Timeline']
                           if b['Frame-On-Glass Interval Stats']['Count']]
                for label, rows in [('all', buckets), ('after first bucket', buckets[1:])]:
                    if not rows:
                        continue
                    n = sum(b['Count'] for b in rows)
                    avg = sum(b['Total (ms)'] for b in rows) / n
                    variance = sum(b['Count'] * (b['StdDev (ms)'] ** 2 +
                                   (b['Average (ms)'] - avg) ** 2) for b in rows) / n
                    print(f'  on-glass {label}: n={n}, mean {avg:.3f} ms, '
                          f'stddev {sqrt(variance):.3f} ms, max {max(b["Max (ms)"] for b in rows):.2f} ms')


def profile(paths):
    groups = defaultdict(list)
    warmup = defaultdict(list)
    unfocused = 0
    for path in paths:
        with open(path, newline='') as f:
            for row in csv.DictReader(f):
                unfocused += row.get('focused') == '0'
                scene = row.get('scene') or row['stage']
                group = warmup if int(row['warm']) else groups
                sample = {k: int(row[k]) for k in ('interval_us', 'main_us', 'render_us',
                                                    'surface_us', 'meshes', 'triangles')}
                group[scene].append(sample)
                group['all'].append(sample)

    if unfocused:
        print(f'Warning: {unfocused} frames without focus. Repeat before comparing timings.',
              file=sys.stderr)
    print(HEADER + '    FPS main95 render95 surface95 meshes    tris warmMax')
    for name in sorted(groups, key=lambda k: k == "all"):
        rows = groups[name]
        ms = [r['interval_us'] / 1000 for r in rows]
        stages = [percentile([r[key] / 1000 for r in rows], .95)
                  for key in ('main_us', 'render_us', 'surface_us')]
        warm = max(r['interval_us'] for r in warmup[name]) / 1000
        print(f'{timings(name, ms)} {1000 / mean(ms):6.1f} {stages[0]:6.2f} '
              f'{stages[1]:8.2f} {stages[2]:9.2f} {mean(r["meshes"] for r in rows):6.0f} '
              f'{mean(r["triangles"] for r in rows):7.0f} {warm:7.2f}')


if __name__ == '__main__':
    if sys.argv[1:2] == ['--layer']:
        layer(sys.argv[2:])
    elif sys.argv[1:2] == ['--metal']:
        metal(sys.argv[2:] or ['target/perf/metal.log'])
    else:
        profile(sys.argv[1:] or ['target/perf/frames.csv'])

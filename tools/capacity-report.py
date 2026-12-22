#!/usr/bin/env python3
"""Report SwordMan foreground capacity. Run with a directory of run folders.

Each folder contains frames.csv and metadata.json. Required JSON keys are
revision, device, os, power, quality, camera, map, enemy, density, seed, replay
and rss_bytes (peak game-process RSS). Optional keys: mode (default manual),
display_hz, warm_frames, sample_frames, role (baseline/candidate for ratios),
screen_us (actual displayed intervals in microseconds, filtered to the game
and measurement window, never CPU present times or histogram estimates).
"""
import argparse
import csv
import json
import math
import sys
from collections import defaultdict
from dataclasses import dataclass
from pathlib import Path
from statistics import median
from typing import Optional

FIXTURE = 'device os power quality camera map enemy density seed replay'.split()
WINDOW = 'width height fps vsync aa shadows'.split()
TEXT = {'vsync', 'aa', 'shadows'}
DRAWS = 'render_us pipeline_us surface_us graph_us present_us'.split()
COUNTERS = 'hero_hits enemy_hits out_damage in_damage deaths'.split()
REQUIRED = (WINDOW + DRAWS + COUNTERS +
            'frame warm focused requested alive engaged visible attacking steps '
            'meshes triangles main_us render_seq interval_us'.split())
REPEATS = 3


@dataclass
class Run:
    config: tuple
    revision: str
    role: str
    count: int
    focused: bool
    passed: bool
    p95: int
    main95: int
    render95: Optional[int]
    surface95: Optional[int]


def read_frames(path):
    rows = []
    with path.open(newline='') as source:
        reader = csv.DictReader(source)
        missing = set(REQUIRED).difference(reader.fieldnames or ())
        if missing:
            raise ValueError(f'missing CSV columns {sorted(missing)}')
        for r in reader:
            for key in REQUIRED:
                if not r[key]:
                    raise ValueError(f'line {reader.line_num}: empty {key}')
                if key not in TEXT:
                    r[key] = int(r[key])
                    if r[key] < 0 or (key in ('warm', 'focused') and r[key] > 1):
                        raise ValueError(f'line {reader.line_num}: invalid {key}')
            if rows and r['frame'] != rows[-1]['frame'] + 1:
                raise ValueError(f'line {reader.line_num}: frame gap')
            if rows and r['warm'] > rows[-1]['warm']:
                raise ValueError('warmup repeated during measurement')
            rows.append(r)
    if not rows or rows[-1]['warm']:
        raise ValueError('no measurement frames')
    return rows


def percentiles(values):
    ordered = sorted(values)
    return tuple(ordered[(len(ordered) * p - 1) // 100] for p in (50, 95, 99))


def timings(values):
    return '/'.join(f'{t/1000:.3f}' for t in percentiles(values))


def fixed_delta(rows, warm):
    # First(n+1) closes interval_us(n). The steps consuming that elapsed time
    # belong to n+1. Count cumulative drift, not isolated frames with 0/2 steps.
    elapsed = steps = peak = diff = 0
    for i in range(max(warm, 1), len(rows)):
        elapsed += rows[i-1]['interval_us']
        steps += rows[i]['steps']
        diff = (elapsed * 60 + 500_000) // 1_000_000 - steps
        peak = max(peak, abs(diff))
    return peak, diff


def inspect(folder):
    meta = json.loads((folder / 'metadata.json').read_text())
    if not isinstance(meta, dict):
        raise ValueError('metadata.json must be an object')
    for key in FIXTURE + ['revision', 'rss_bytes']:
        if key not in meta or meta[key] in (None, ''):
            raise ValueError(f'missing metadata {key}')
    rss = int(meta['rss_bytes'])
    if rss <= 0:
        raise ValueError('rss_bytes must be positive')
    screen = meta.get('screen_us', [])
    if not isinstance(screen, list) or any(not math.isfinite(t) or t <= 0 for t in screen):
        raise ValueError('invalid screen_us')
    rows = read_frames(folder / 'frames.csv')
    warm = sum(r['warm'] for r in rows)
    sample = rows[warm:]
    count = sample[0]['requested']
    window = tuple(sample[0][k] for k in WINDOW)
    if any(tuple(r[k] for k in WINDOW) != window or r['requested'] != count for r in rows):
        raise ValueError('window settings or requested count changed')
    if (warm != int(meta.get('warm_frames', warm)) or
            len(sample) != int(meta.get('sample_frames', len(sample)))):
        raise ValueError('incomplete warmup or measurement')
    intervals = [r['interval_us'] for r in sample]
    if not min(intervals):
        raise ValueError('missing application interval')
    lost = sum(not r['focused'] for r in rows)
    peak, end = fixed_delta(rows, warm)
    _, p95, p99 = percentiles(intervals)
    reasons = []
    if p95 > 16667:
        reasons.append(f'P95={p95}µs>16667')
    if p99 > 33333:
        reasons.append(f'P99={p99}µs>33333')
    if peak > 2:
        reasons.append(f'固定步最大偏差={peak}>2')
    for key in ('alive', 'visible', 'engaged'):
        bad = sum(r[key] != count for r in sample)
        if bad:
            reasons.append(f'{key}≠{count} 共{bad}帧')
    if count and any(sum(r[k] for r in sample) == 0 for k in COUNTERS[:-1]):
        reasons.append('未观测到双方有效命中与伤害')
    if any(r['deaths'] for r in sample):
        reasons.append('测量期间出现死亡')
    surface = meta.get('surface','window')
    if surface != 'window':
        reasons.insert(0, '离屏渲染，排除')
    diagnostic = bool(lost) or surface != 'window'
    if lost:
        reasons.insert(0, f'失焦{lost}帧含预热，排除')
    # Render timings are last-completed snapshots. Do not re-count stale
    # samples from warmup or give slow render submissions extra weight.
    last = rows[warm-1]['render_seq'] if warm else 0
    draws, skipped = [], 0
    for r in sample:
        seq = r['render_seq']
        if seq > last:
            skipped += seq - last - 1 if last else 0
            draws.append(r)
            last = seq
    stages = {k: percentiles([r[k] for r in draws])[1] for k in DRAWS} if draws else {}
    stage = '/'.join(f'{v/1000:.3f}' for v in stages.values()) or '未采集'
    label = '诊断' if diagnostic else '失败' if reasons else '通过'
    revision = str(meta['revision'])
    role = meta.get('role', '')
    mode = meta.get('mode', 'manual')
    print(f'[{label}] {folder.name} {revision} {mode} N={count} 预热={warm} 采样={len(sample)} '
          f'应用={timings(intervals)}ms >33.33ms={sum(t > 33333 for t in intervals)} '
          f'步差峰/末={peak}/{end:+d} RSS={rss/2**20:.1f}MiB')
    if reasons:
        print('  ' + '，'.join(reasons))
    print('  最少存活/可见/交战=' + '/'.join(str(min(r[k] for r in sample))
          for k in ('alive', 'visible', 'engaged')) +
          f' 预警峰={max(r["attacking"] for r in sample)} ' +
          ' '.join(f'{k}={sum(r[k] for r in sample)}' for k in COUNTERS))
    main = percentiles([r['main_us'] for r in sample])[1]
    print(f'  主线程P95={main/1000:.3f}ms 渲染/管线/表面/图/提交P95(ms)={stage} '
          f'渲染样本={len(draws)} 重复或缺失={len(sample)-len(draws)} 跳号={skipped} '
          f'网格峰={max(r["meshes"] for r in sample)} 三角形峰={max(r["triangles"] for r in sample)} '
          f'实际呈现={timings(screen)+"ms" if screen else "未采集"}')
    config = tuple(json.dumps(meta[k], ensure_ascii=False, sort_keys=True) for k in FIXTURE)
    duration = ('frames', warm, len(sample))
    if 'sample_ticks' in meta:
        counts = (sum(r['steps'] for r in rows[:warm]), sum(r['steps'] for r in sample))
        duration = ('ticks', int(meta['warm_ticks']), int(meta['sample_ticks']))
        if any(abs(a-b) > 2 for a,b in zip(counts, duration[1:])):
            raise ValueError('fixed-step window differs from replay')
    config += (mode, surface, meta.get('pace','window'), meta.get('display_hz'), *window, *duration)
    return Run(config, revision, role, count, not diagnostic, not reasons, p95, main,
               stages.get('render_us'), stages.get('surface_us'))


def contrast(groups, label):
    if not groups:
        return
    print(f'  {label} 各次P95中位数(ms)    应用     较空场     主线程    渲染     表面')
    base = median(r.p95 for r in groups[0]) if 0 in groups else None
    for n, group in sorted(groups.items()):
        app = median(r.p95 for r in group)
        delta = f'{(app-base)/1000:+.3f}' if base is not None else '—'
        verdict = f'通过={sum(r.passed for r in group)}/{len(group)}' if group[0].focused else '不计入'
        line = f'  N={n} {verdict}'
        stages = []
        for key in ('main95', 'render95', 'surface95'):
            times = [getattr(r, key) for r in group if getattr(r, key) is not None]
            stages.append(f'{median(times)/1000:8.3f}' if times else '       —')
        print(f'{line:<23} {app/1000:8.3f} {delta:>9} ' + ' '.join(stages))


def capacity(runs):
    groups, unfocused = defaultdict(list), defaultdict(list)
    for run in runs:
        (groups if run.focused else unfocused)[run.count].append(run)
    contrast(unfocused, '独立诊断')
    contrast(groups, '前台')
    if len(groups[0]) < REPEATS or not all(r.passed for r in groups[0]):
        print('  基线不可计算，缺少前台空场或空场未稳定达标')
        return
    failed = [n for n, group in groups.items() if not all(r.passed for r in group)]
    first = min(failed, default=None)
    stable = [n for n, group in groups.items()
              if len(group) >= REPEATS and all(r.passed for r in group)]
    best = max(stable, default=0)
    print(f'  最大稳定通过={best or "无正数档"} 首次失败={first or "尚未测到"}')
    if not best or first != best + 1 or len(groups[first]) < REPEATS:
        print('  容量不可计算，需相邻通过和失败档各至少三次且结果有序')
        return
    print(f'  前台应用容量={best}')
    return best


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('directory', type=Path)
    root = parser.parse_args().directory
    if not root.is_dir():
        parser.error('expected a directory')
    print('应用及实际呈现分列 P50/P95/P99。判定采用应用间隔，CPU 提交耗时不代表上屏。')
    groups = defaultdict(lambda: defaultdict(list))
    invalid = 0
    for folder in sorted(root.iterdir()):
        if not any((folder / f).is_file() for f in ('frames.csv', 'metadata.json')):
            continue
        try:
            run = inspect(folder)
            groups[run.config][(run.revision, run.role)].append(run)
        except (OSError, ValueError, TypeError, csv.Error) as e:
            invalid += 1
            print(f'[无效] {folder.name} {e}', file=sys.stderr)
    if invalid or not groups:
        print('数据缺失或损坏，无法汇总', file=sys.stderr)
        return 2
    for config, variants in groups.items():
        keys = FIXTURE + ['mode', 'surface', 'pace', 'display_hz'] + WINDOW + ['unit', 'warm', 'sample']
        print('\n同条件 ' + ' '.join(f'{k}={v}' for k, v in zip(keys, config)))
        values = defaultdict(list)
        for (revision, role), runs in variants.items():
            label = '失焦诊断' if config[len(FIXTURE)+1] == 'window' else '离屏诊断'
            print(f'{revision} {role} {label}={sum(not r.focused for r in runs)}')
            values[role].append(capacity(runs))
        if 'baseline' in values or 'candidate' in values:
            a, b = values['baseline'], values['candidate']
            if len(a) == len(b) == 1 and a[0] and b[0]:
                print(f'容量倍率={b[0]}/{a[0]}={b[0]/a[0]:.3f}×')
            else:
                print('容量倍率不可计算，需同条件且唯一的有效 baseline 和 candidate')


if __name__ == '__main__':
    sys.exit(main())

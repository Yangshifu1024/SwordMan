#!/usr/bin/env python3
"""Report SwordMan foreground capacity. Run with a directory of run folders.

Each folder contains frames.csv and metadata.json. Required JSON keys are
revision, device, os, power, quality, camera, map, enemy, density, seed, replay
and rss_bytes (peak game-process RSS). Optional keys: mode (default scripted-replay),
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
            'meshes triangles main_us render_seq interval_us tick full_ai hit_stop life'.split())
REPEATS = 3
DIAGNOSTIC_FLAGS = ('--capacity-unpaced', '--capacity-no-vsync')
METAL_SOURCE = 'MTLDrawable.presentedTime'
EDGE_US = 33_333
GAP_US = 100_000


@dataclass
class Run:
    config: tuple
    revision: str
    role: str
    count: int
    eligible: bool
    passed: bool
    p95: int
    main95: int
    render95: Optional[int]
    surface95: Optional[int]
    screen95: Optional[float]
    screen_over: Optional[float]
    screen_incomplete: bool
    screen_fps: Optional[float]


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
            if r['frame'] != len(rows):
                raise ValueError(f'line {reader.line_num}: frame gap')
            previous = rows[-1]['tick'] if rows else 0
            if r['tick'] != previous + r['steps']:
                raise ValueError(f'line {reader.line_num}: tick does not match steps')
            if r['hit_stop'] > r['steps']:
                raise ValueError(f'line {reader.line_num}: hit_stop exceeds steps')
            if r['full_ai'] > r['requested']:
                raise ValueError(f'line {reader.line_num}: full_ai exceeds requested count')
            if rows and r['render_seq'] < rows[-1]['render_seq']:
                raise ValueError(f'line {reader.line_num}: render_seq went backwards')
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


def replay_window(rows, warm, meta):
    if (warm != int(meta.get('warm_frames', warm)) or
            len(rows) - warm != int(meta.get('sample_frames', len(rows) - warm))):
        raise ValueError('incomplete warmup or measurement')
    if 'sample_ticks' not in meta and 'warm_ticks' not in meta:
        return ('frames', warm, len(rows) - warm)
    start = int(meta.get('warm_ticks', -1))
    size = int(meta.get('sample_ticks', -1))
    if start < 0 or size <= 0:
        raise ValueError('invalid warm_ticks or sample_ticks')
    # capacity.rs assigns an entire application frame to the phase in which
    # its first tick began. A 121 + 359 split of a 120 + 360 replay is valid.
    if any(r['warm'] != (r['tick'] - r['steps'] < start) for r in rows):
        raise ValueError('warmup marker differs from fixed-step replay')
    boundary = rows[warm-1]['tick'] if warm else 0
    end = rows[-1]['tick']
    if (not end - rows[-1]['steps'] < start + size <= end or
            abs(boundary - start) > 2 or abs(end - boundary - size) > 2):
        raise ValueError('fixed-step window differs from replay')
    return ('ticks', start, size)


def validate_coalescing(metal, is_metal):
    fields = ('display_callbacks', 'duplicate_callbacks', 'coalesced_timestamps')
    unique = metal.get('coalesced', False)
    if type(unique) is not bool or (not unique and any(k in metal for k in fields)):
        raise ValueError('inconsistent coalesced Metal display counts')
    if not unique:
        return 0
    callbacks, duplicates, shared = (metal.get(k) for k in fields)
    if (not is_metal or any(type(n) is not int or n < 0 for n in (callbacks, duplicates, shared))
            or callbacks != metal['displayed'] + duplicates
            or shared > min(metal['displayed'], duplicates)
            or bool(duplicates) != bool(shared)):
        raise ValueError('inconsistent coalesced Metal display counts')
    # One shared timestamp can have more than two callbacks, and a drawable
    # submitted just before warmup ended can display inside the sample.
    return shared


def display_gaps(screen, metal, intervals):
    """Keep the application verdict independent of display coverage."""
    if not screen:
        return []
    issues = []
    longest = max(screen)
    if longest > GAP_US:
        issues.append(f'内部最大间隔={longest/1000:.6f}ms>100ms')
    if metal is None:
        return issues
    fields = ('first_offset_us', 'tail_us', 'sample_s')
    if any(k not in metal for k in fields):
        return issues + ['缺少首尾边界或采样时长']
    first, tail, seconds = (metal[k] for k in fields)
    if (any(type(t) not in (float, int) or not math.isfinite(t) or t < 0
            for t in (first, tail, seconds)) or not seconds):
        raise ValueError('invalid Metal display bounds')
    for label, offset in [('首部', first), ('尾部', tail)]:
        if offset > EDGE_US:
            issues.append(f'{label}空缺={offset/1000:.6f}ms>33.333ms')
    # screen.py rounds each display span to ns. Match its First/Metal
    # tolerance for the two clock reads and integer application intervals.
    duration = seconds * 1e6
    if abs(first + math.fsum(screen) + tail - duration) > 1 + .001 * len(screen):
        issues.append('首尾及上屏间隔总和与采样时长不符')
    if not -2000 <= duration - sum(intervals) <= 2000 + len(intervals):
        issues.append('上屏与应用采样时长不符')
    return issues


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
    if not isinstance(screen, list) or any(type(t) not in (int, float)
                                           or not math.isfinite(t) or t <= 0 for t in screen):
        raise ValueError('invalid screen_us')
    metal = meta.get('metal', {})
    if not isinstance(metal, dict):
        raise ValueError('invalid Metal summary')
    is_metal = meta.get('screen_source') == METAL_SOURCE
    if is_metal and (not screen or type(metal.get('displayed')) is not int
                     or len(screen) + 1 != metal['displayed']):
        raise ValueError('missing or incomplete Metal display intervals')
    shared = validate_coalescing(metal, is_metal)
    gpu = meta.get('gpu')
    if gpu is not None:
        if (not isinstance(gpu, dict) or not is_metal
                or not isinstance(gpu.get('displayed'), dict)
                or gpu['displayed'].get('count') != len(screen) + 1
                or type(gpu['displayed'].get('complete')) is not int
                or not 0 <= gpu['displayed']['complete'] <= len(screen) + 1 - shared
                or not isinstance(gpu.get('over_budget'), dict)
                or gpu['over_budget'].get('count') != sum(t > 16667 for t in screen)):
            raise ValueError('GPU summary differs from Metal display intervals')
        # A contradictory timestamp inside a shared display takes precedence
        # over the coalesced label, but can never supply a valid GPU timeline.
        shown = gpu['displayed']
        ambiguous = shown.get('coalesced', 0)
        conflicts = shown.get('clock_conflict', 0)
        if (any(type(n) is not int or n < 0 for n in (ambiguous, conflicts))
                or not ambiguous <= shared <= ambiguous + conflicts
                or ambiguous + conflicts + shown['complete'] > shown['count']):
            raise ValueError('inconsistent GPU coalesced display counts')
    rows = read_frames(folder / 'frames.csv')
    warm = sum(r['warm'] for r in rows)
    sample = rows[warm:]
    count = sample[0]['requested']
    dense = meta['density'] == 'hex+midpoints 0.78m'
    if (count > 246 or dense) and not (dense and 247 <= count <= 926):
        raise ValueError('count incompatible with station layout')
    window = tuple(sample[0][k] for k in WINDOW)
    if any(tuple(r[k] for k in WINDOW) != window or r['requested'] != count for r in rows):
        raise ValueError('window settings or requested count changed')
    duration = replay_window(rows, warm, meta)
    flags = meta.get('flags', [])
    if not isinstance(flags, list) or any(not isinstance(f, str) for f in flags):
        raise ValueError('invalid launch flags')
    if any(int(f.split('=', 1)[1]) != count for f in flags if f.startswith('--capacity=')):
        raise ValueError('requested count differs from launch flags')
    surface = 'texture' if '--capacity-texture' in flags else meta.get('surface', 'window')
    pace = meta.get('pace', 'window')
    if pace == 'game' and '--continuous' in flags:
        raise ValueError('continuous launch does not use game pacing')
    if '--capacity-sync' in flags:
        pace = 'gpu-sync'
    if pace == 'gpu-sync' and surface != 'texture':
        raise ValueError('gpu-sync requires a texture target')
    diagnostics = ' '.join(f for f in DIAGNOSTIC_FLAGS if f in flags)
    intervals = [r['interval_us'] for r in sample]
    if not min(intervals):
        raise ValueError('missing application interval')
    gaps = display_gaps(screen, metal if is_metal else None, intervals)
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
    # full_ai is the last population snapshot, not a per-step sum. A frame
    # with no update or only hit-stop ticks has no new population sample.
    advancing = [r for r in sample if r['steps'] > r['hit_stop']]
    if not advancing:
        reasons.append('采样期间没有推进战斗的固定步')
    bad = sum(r['full_ai'] != count for r in advancing)
    if bad:
        reasons.append(f'full_ai≠{count} 共{bad}帧')
    if any(r['life'] == 0 for r in rows):
        reasons.append('角色气血归零')
    if count and any(sum(r[k] for r in sample) == 0 for k in COUNTERS[:-1]):
        reasons.append('未观测到双方有效命中与伤害')
    if any(r['deaths'] for r in sample):
        reasons.append('测量期间出现死亡')
    if surface != 'window':
        reasons.insert(0, '离屏渲染，排除')
    if diagnostics:
        reasons.insert(0, f'专项参数 {diagnostics}，排除')
    if dense:
        reasons.insert(0, '加密站位，仅作诊断')
    checks = meta.get('display_checks')
    unstable = checks is not None and (
        len(checks) != 2 or checks[0] != checks[1] or not checks[0]
        or checks[0].get('asleep') or not checks[0].get('active')
        or checks[0].get('hz') != meta.get('display_hz'))
    if unstable:
        reasons.insert(0, '显示器休眠、切换或状态不明确，排除')
    diagnostic = bool(lost or diagnostics or unstable or dense or surface != 'window')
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
    if last <= sample[0]['render_seq'] or not any(r['render_us'] for r in draws):
        reasons.append('采样段未观察到有效渲染进度')
    stages = {k: percentiles([r[k] for r in draws])[1] for k in DRAWS} if draws else {}
    stage = '/'.join(f'{v/1000:.3f}' for v in stages.values()) or '未采集'
    label = '诊断' if diagnostic else '失败' if reasons else '通过'
    revision = str(meta['revision'])
    role = meta.get('role', '')
    mode = meta.get('mode', 'scripted-replay')
    warning = '[上屏覆盖不足]' if gaps else ''
    print(f'[{label}]{warning} {folder.name} {revision} {mode} N={count} 预热={warm} 采样={len(sample)} '
          f'应用={timings(intervals)}ms >33.33ms={sum(t > 33333 for t in intervals)} '
          f'步差峰/末={peak}/{end:+d} RSS={rss/2**20:.1f}MiB')
    if reasons:
        print('  ' + '，'.join(reasons))
    if gaps:
        print('  警告 ' + '，'.join(gaps) + '。仅保留应用判定，排除本轮上屏分位数及超时占比。')
        screen = []
    print('  最少存活/可见/交战=' + '/'.join(str(min(r[k] for r in sample))
          for k in ('alive', 'visible', 'engaged')) +
          f' 预警峰={max(r["attacking"] for r in sample)} ' +
          ' '.join(f'{k}={sum(r[k] for r in sample)}' for k in COUNTERS))
    print(f'  采样固定步={sum(r["steps"] for r in sample)} 停顿步={sum(r["hit_stop"] for r in sample)} '
          f'推进帧最少full_ai={min((r["full_ai"] for r in advancing), default=0)} '
          f'最低气血={min(r["life"] for r in sample)}')
    main = percentiles([r['main_us'] for r in sample])[1]
    print(f'  主线程P95={main/1000:.3f}ms 渲染/管线/表面/图/提交P95(ms)={stage} '
          f'渲染样本={len(draws)} 重复或缺失={len(sample)-len(draws)} 跳号={skipped} '
          f'网格峰={max(r["meshes"] for r in sample)} 三角形峰={max(r["triangles"] for r in sample)} '
          f'实际呈现={timings(screen)+"ms" if screen else "覆盖不足" if gaps else "未采集"}')
    config = tuple(json.dumps(meta[k], ensure_ascii=False, sort_keys=True) for k in FIXTURE)
    if metal.get('coalesced'):
        print(f'  唯一上屏时刻={metal["displayed"]} 正值回调={metal["display_callbacks"]} '
              f'重复回调={metal["duplicate_callbacks"]} 共同时刻={metal["coalesced_timestamps"]} '
              f'按提交计跳过={metal.get("dropped_submissions", "—")}/{metal.get("submissions", "—")}')
    if gpu is not None:
        displayed, over = gpu['displayed'], gpu['over_budget']
        if not isinstance(over.get('deadline'), dict) or 'both_in_time' not in over['deadline']:
            raise ValueError('missing GPU deadline breakdown')
        def p95_us(key):
            v = displayed.get(key)
            if v is None and displayed.get('complete') == 0:
                return '—'
            if not isinstance(v, dict) or 'p95' not in v:
                raise ValueError(f'missing {key} percentiles')
            return f'{v["p95"]}us'
        print(f'  {"局部诊断 " if gaps else ""}GPU时间齐全={displayed["complete"]}/{displayed["count"]} '
              f'绘制跨度P95={p95_us("span_us")} '
              f'就绪到上屏P95={p95_us("ready_to_display_us")} '
              f'上屏超时={over["count"]} 其中GPU完成且已请求呈现={over["deadline"]["both_in_time"]}')
    config += (mode, surface, pace, meta.get('screen_source', 'untracked'),
               'unique' if metal.get('coalesced') else 'strict',
               'MTLCommandBuffer' if gpu is not None else 'untracked',
               diagnostics or 'none', meta.get('display_hz'), *window, *duration)
    # Measure over the full wall-clock window, including both partial edges.
    # Do not credit multiple callbacks for a single refresh or infer FPS from
    # submissions. Coverage gaps above have already invalidated those runs.
    rate = metal['displayed'] / metal['sample_s'] if is_metal and screen else None
    return Run(config, revision, role, count, not diagnostic, not reasons, p95, main,
               stages.get('render_us'), stages.get('surface_us'),
               percentiles(screen)[1] if screen else None,
               100 * sum(t > 16667 for t in screen) / len(screen) if screen else None, bool(gaps), rate)


def contrast(groups, label):
    if not groups:
        return
    print(f'  {label} 各次P95中位数(ms)    应用     较空场     主线程    渲染     表面     上屏     上屏超16.667ms占比  上屏有效/采集')
    base = median(r.p95 for r in groups[0]) if 0 in groups else None
    for n, group in sorted(groups.items()):
        app = median(r.p95 for r in group)
        delta = f'{(app-base)/1000:+.3f}' if base is not None else '—'
        verdict = f'通过={sum(r.passed for r in group)}/{len(group)}' if group[0].eligible else '不计入'
        line = f'  N={n} {verdict}'
        stages = []
        for key in ('main95', 'render95', 'surface95', 'screen95'):
            times = [getattr(r, key) for r in group if getattr(r, key) is not None]
            stages.append(f'{median(times)/1000:8.3f}' if times else '       —')
        ratios = [r.screen_over for r in group if r.screen_over is not None]
        stages.append(f'{median(ratios):8.2f}%' if ratios else '       —')
        incomplete = sum(r.screen_incomplete for r in group)
        measured = len(ratios) + incomplete
        coverage = f'{len(ratios)}/{measured}' if measured else '—'
        print(f'{line:<23} {app/1000:8.3f} {delta:>9} ' + ' '.join(stages) + f'  {coverage}')
        displayed = [r for r in group if r.screen_fps is not None]
        if displayed:
            fps = median(r.screen_fps for r in displayed)
            within = sum(r.screen95 <= 16667 for r in displayed)
            print(f'    N={n} 整段上屏帧率中位数={fps:.2f} '
                  f'上屏P95≤16.667ms轮次={within}/{len(displayed)}')
        if incomplete:
            print(f'    N={n} 上屏覆盖不足={incomplete}轮，已从上屏统计排除')


def capacity(runs):
    groups, unfocused = defaultdict(list), defaultdict(list)
    for run in runs:
        (groups if run.eligible else unfocused)[run.count].append(run)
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
    if best == 246 and first is None:
        print('  已通过常规场地全部246个站位，未测得性能上限，不计算容量倍率')
        return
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
        keys = FIXTURE + ['mode', 'surface', 'pace', 'screen_source', 'display_times', 'gpu_source',
                          'diagnostic_flags', 'display_hz'] + WINDOW + ['unit', 'warm', 'sample']
        conditions = dict(zip(keys, config))
        print('\n同条件 ' + ' '.join(f'{k}={v}' for k, v in zip(keys, config)))
        values = defaultdict(list)
        for (revision, role), runs in variants.items():
            if conditions['density'] == json.dumps('hex+midpoints 0.78m'):
                label = '加密站位诊断'
            elif conditions['surface'] != 'window':
                label = '离屏诊断'
            elif conditions['diagnostic_flags'] != 'none':
                label = '专项窗口诊断'
            else:
                label = '失焦诊断'
            print(f'{revision} {role} {label}={sum(not r.eligible for r in runs)}')
            values[role].append(capacity(runs))
        if 'baseline' in values or 'candidate' in values:
            a, b = values['baseline'], values['candidate']
            if len(a) == len(b) == 1 and a[0] and b[0]:
                print(f'容量倍率={b[0]}/{a[0]}={b[0]/a[0]:.3f}×')
            else:
                print('容量倍率不可计算，需同条件且唯一的有效 baseline 和 candidate')


if __name__ == '__main__':
    sys.exit(main())

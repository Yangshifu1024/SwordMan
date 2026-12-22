#!/usr/bin/env python3
"""Run one real-window SwordMan trace at a time on macOS. The executable
must have been built from the indicated revision. Does not change settings."""
import argparse
import csv
import hashlib
import json
from pathlib import Path
import re
import shutil
import subprocess
import time

ROOT = Path(__file__).resolve().parents[1]


def read(*cmd):
    return subprocess.check_output(cmd, cwd=ROOT, text=True).strip()


def main():
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument('counts', type=int, nargs='+')
    p.add_argument('--role', required=True, choices=['baseline', 'candidate'])
    p.add_argument('--revision', required=True)
    p.add_argument('--repeat', type=int, default=1)
    p.add_argument('--bin', type=Path, default=ROOT / 'target/release/swordman')
    p.add_argument('--output', type=Path, default=ROOT / 'target/capacity')
    p.add_argument('--no-vsync', action='store_true')
    p.add_argument('--unpaced', action='store_true')
    p.add_argument('--texture', action='store_true')
    p.add_argument('--sync', action='store_true', help='Drain the GPU queue every frame (texture only)')
    args = p.parse_args()
    if args.sync and not args.texture:
        p.error('--sync requires --texture')
    with args.bin.open('rb') as binary:
        digest = hashlib.sha256()
        for block in iter(lambda: binary.read(1024 * 1024), b''):
            digest.update(block)
    pace = 'gpu-sync' if args.sync else ('continuous' if args.unpaced or args.texture else 'window')
    device = read('sysctl', '-n', 'machdep.cpu.brand_string')
    version = read('sw_vers', '-productVersion')
    for _ in range(args.repeat):
        for count in args.counts:
            output = args.output / f'{args.role}-{count:03d}-{time.time_ns()}'
            output.mkdir(parents=True)
            power = read('pmset', '-g', 'batt').splitlines()[0]
            trace = ROOT / 'target/perf/capacity.csv'
            log = output / 'game.log'
            flags = ['--continuous', '--mute-output', f'--capacity={count}']
            if args.texture:
                flags.append('--capacity-texture')
            if args.sync:
                flags.append('--capacity-sync')
            if args.unpaced:
                flags.append('--capacity-unpaced')
            if args.no_vsync:
                flags.append('--capacity-no-vsync')
            start = time.time_ns()
            with log.open('w') as f:
                subprocess.run(['/usr/bin/time', '-l', args.bin.resolve(), *flags], cwd=ROOT,
                               stdout=f, stderr=subprocess.STDOUT, check=True, timeout=100)
            if trace.stat().st_mtime_ns < start:
                raise SystemExit('No fresh trace')
            rss = int(re.search(r'(\d+)\s+maximum resident set size', log.read_text())[1])
            shutil.copyfile(trace, output / 'frames.csv')
            with trace.open() as f:
                rows = list(csv.DictReader(f))
            sample = [row for row in rows if row['warm'] == '0']
            if not rows or any(int(row['requested']) != count for row in rows):
                raise SystemExit('Encounter does not match requested count')
            if int(rows[-1]['tick']) < 480 or not sample:
                raise SystemExit('Replay incomplete')
            meta = dict(device=device, os='macOS ' + version, power=power, quality='default',
                        camera='47deg', map='Chama station', enemy='Bandit Lv13 HP1000000',
                        density='hex 1.56m', seed=0x7942351d, replay='sword-100+50-v1',
                        surface='texture' if args.texture else 'window',
                        mode='scripted-replay', pace=pace, binary_sha256=digest.hexdigest(),
                        warm_ticks=120, sample_ticks=360, role=args.role, revision=args.revision,
                        rss_bytes=rss, flags=flags)
            (output / 'metadata.json').write_text(json.dumps(meta, indent=2)+'\n')
            print(output.name, 'frames', len(sample), 'focused', sum(int(r['focused']) for r in sample),
                  'min engaged', min(int(r['engaged']) for r in sample),
                  'hits', sum(int(r['hero_hits']) for r in sample), 'hurt',
                  sum(int(r['enemy_hits']) for r in sample), flush=True)


if __name__ == '__main__':
    main()

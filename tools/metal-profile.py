#!/usr/bin/env python3
"""Run SwordMan in Instruments or export Metal timelines for the game's PID."""
import argparse
import csv
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import time

ROOT = Path(__file__).resolve().parents[1]


def run_instruments(command, out):
    developer = Path('/Applications/Xcode.app/Contents/Developer')
    if developer.is_dir() and 'CommandLineTools' in subprocess.getoutput('xcode-select -p'):
        os.environ.setdefault('DEVELOPER_DIR', str(developer))
    templates = subprocess.run(['xcrun', 'xctrace', 'list', 'templates'],
                               text=True, stdout=subprocess.PIPE)
    if templates.returncode or 'Metal System Trace' not in templates.stdout:
        raise SystemExit('Metal System Trace requires full Xcode with the Instruments template.')
    subprocess.run(['xcrun', 'xctrace', 'record', '--template', 'Metal System Trace',
                    '--output', str(out / 'SwordMan.trace'), '--launch', '--', *command],
                   cwd=ROOT, check=True)


def run_metal(command, out):
    if not shutil.which('metalperftrace'):
        raise SystemExit('metalperftrace unavailable. Try --instruments with full Xcode.')
    with (out / 'game.log').open('w') as log:
        start = int(time.time())
        game = subprocess.Popen(command, cwd=ROOT, stdout=log, stderr=subprocess.STDOUT)
        print('SwordMan PID', game.pid, flush=True)
        result = game.wait()
        end = int(time.time())
        if result:
            raise SystemExit(f'Game exited {result}. See {log.name}')
    # Raw system traces can contain data for other apps. Discard them after export.
    with tempfile.TemporaryDirectory(prefix='swordman-metal-') as tmp:
        time.sleep(1.1)
        subprocess.run(['metalperftrace', 'collect', '--start', f'@{start}',
                        '--end', f'@{end+1}', tmp], check=True, stdout=subprocess.DEVNULL)
        count = 0
        for trace in sorted(Path(tmp).rglob('*.atrc')):
            data = subprocess.check_output(['metalperftrace', 'overview', '--predicate',
                                            f'pid == {game.pid}', '--json-include-timeline', str(trace)])
            # Some versions include empty layer records from unrelated processes.
            records = [r for r in json.loads(data or b'[]')
                       if r.get('PID') == game.pid and r.get('Layers')]
            if records:
                (out / f'layer-{count}.json').write_text(json.dumps(records, indent=2))
                count += 1
    print(f'{count} filtered trace exports in {out}')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--instruments', action='store_true', help='Use Xcode Metal System Trace')
    parser.add_argument('--bin', type=Path, default=ROOT / 'target/release/swordman')
    parser.add_argument('--output', type=Path)
    parser.add_argument('args', nargs=argparse.REMAINDER)
    args = parser.parse_args()
    binary = args.bin.resolve()
    out = (args.output or ROOT / 'target/perf' / time.strftime('metal-%Y%m%d-%H%M%S')).resolve()
    command = [str(binary), '--profile', *[v for v in args.args if v != '--']]
    source_name = 'frames.csv'
    if '--field-profile' in command:
        source_name = 'field-frames.csv'
    elif '--ui-profile' in command and '--startup' not in command:
        source_name = 'ui-frames.csv'
    frames = ROOT / 'target/perf' / source_name
    if not binary.is_file():
        raise SystemExit('Build first with cargo build --release --locked')
    out.mkdir(parents=True, exist_ok=False)
    previous = frames.stat().st_mtime_ns if frames.exists() else None
    if args.instruments:
        run_instruments(command, out)
    else:
        run_metal(command, out)
    if not frames.exists() or frames.stat().st_mtime_ns == previous:
        raise SystemExit('No new CSV. Verify the game finished its benchmark.')
    shutil.copyfile(frames, out / 'frames.csv')
    with frames.open(newline='') as source:
        rows = list(csv.DictReader(source))
    unfocused = sum(row.get('focused') == '0' for row in rows)
    if unfocused:
        print(f'Warning: {unfocused} frames without focus. Repeat before comparing timings.')


if __name__ == '__main__':
    main()

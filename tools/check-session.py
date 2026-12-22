"""Exercise an isolated save across three actual application processes."""
import argparse
import json
from pathlib import Path
import subprocess

root = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument('--bin', type=Path, default=root / 'target/release/swordman')
args = parser.parse_args()


def run(*flags):
    with subprocess.Popen([args.bin.resolve(), '--offscreen', *flags], cwd=root) as proc:
        try:
            if proc.wait(timeout=90) != 0:
                raise SystemExit(f'Preview failed {flags}')
        except subprocess.TimeoutExpired:
            proc.kill()
            raise
        return proc.pid


slot = run('--service-preview')
path = root / 'target/services' / str(slot) / 'character-1.json'
original = json.loads(path.read_text())['data']
if original['progress']['enhancement'] != 15 or original['bag']['gold'] != 11692:
    raise SystemExit('Service session incomplete')
for _ in range(2):
    run('--login-preview', f'--resume-test={slot}')
    current = json.loads(path.read_text())['data']
    for key in original:
        if key == 'safe':
            if any(abs(a-b) > 0.001 for a, b in zip(current[key], original[key])):
                raise SystemExit(f'Unexpected movement on restart {current[key]}')
        elif original[key] != current[key]:
            raise SystemExit(f'Unexpected change on restart in {key}')
print(f'Two keyboard exits and restarts passed for preview {slot}')

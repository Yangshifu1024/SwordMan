#!/usr/bin/env python3
"""Reconstruct the M14 diagnostic in target, with v0.2.0's station layout."""
import io
from pathlib import Path
import subprocess
import tarfile
import tempfile

ROOT = Path(__file__).resolve().parents[1]


def git(*args):
    return subprocess.check_output(['git', *args], cwd=ROOT)


def main():
    target = ROOT / 'target'
    target.mkdir(exist_ok=True)
    stage = Path(tempfile.mkdtemp(prefix='dense-m14-', dir=target))
    archive = git('archive', 'dc2ae55', 'Cargo.toml', 'Cargo.lock', 'src', 'assets',
                  'docs/ui/qingmo-dawn.png')
    with tarfile.open(fileobj=io.BytesIO(archive)) as tree:
        for entry in tree:
            if entry.isfile() and '..' not in Path(entry.name).parts and not Path(entry.name).is_absolute():
                dst = stage / entry.name
                dst.parent.mkdir(parents=True, exist_ok=True)
                dst.write_bytes(tree.extractfile(entry).read())
    for module in ('src/capacity.rs', 'src/capture.rs'):
        (stage / module).write_bytes(git('show', 'd9e4a05:' + module))
    path = stage / 'src/wild.rs'
    old = path.read_text()
    new = git('show', '6ee324c:src/wild.rs').decode()
    head = 'pub(crate) const CAPACITY_LIMIT:'
    end = '    let sites = pairs'
    start = '    let region = Region::Chama;'
    # The two revisions must retain the same ordinary arrangement and the
    # same monster creation loop. Only add the optional midpoint extension.
    assert old.split(head)[1].split(start)[1].split(end)[0] == new.split(head)[1].split(start)[1].split('    if count > CAPACITY_LIMIT')[0]
    assert old.split(end)[1].split('impl Region')[0] == new.split(end)[1].split('impl Region')[0]
    path.write_text(old[:old.index(head)] + new[new.index(head):new.index(end)] + old[old.index(end):])
    # The original render/HUD pool independently checks the old limit.
    # Lift only its diagnostic guard so the extra lives get complete models.
    pool = stage / 'src/demon.rs'
    source = pool.read_text()
    guard = 'count <= crate::wild::CAPACITY_LIMIT'
    assert source.count(guard) == 1
    pool.write_text(source.replace(guard, 'count <= crate::wild::PRESSURE_LIMIT'))
    print(stage)


if __name__ == '__main__':
    main()

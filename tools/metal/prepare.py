#!/usr/bin/env python3
"""Prepare a standalone macOS capacity build. Only --build invokes Cargo."""
import argparse
import ctypes
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile


SOURCES = Path(__file__).resolve().parent
ROOT = SOURCES.parent.parent
HERE = ROOT / 'target/metal-probe'
TARGET = HERE / 'objects'
HAL = 'wgpu-hal-30.0.2'
CHECKSUM = 'a57452fe453658e141aafdb09de1028afa498805fab518238ddf372a518813ff'
BASE_FILES = ['Cargo.toml', 'Cargo.lock', 'assets', 'docs/ui/qingmo-dawn.png']
FILES = BASE_FILES + ['apps/client/Cargo.toml', 'apps/client/src', 'apps/server/Cargo.toml',
                      'apps/server/src', 'crates']


def replace_one(text, before, after):
    if text.count(before) != 1:
        raise ValueError(f'expected exactly one occurrence of {before!r}')
    return text.replace(before, after)


def tree_hash(folder):
    digest = hashlib.sha256()
    for path in sorted(folder.rglob('*')):
        if path.is_symlink():
            raise ValueError(f'unexpected link in isolated source {path}')
        if path.is_file():
            digest.update(str(path.relative_to(folder)).encode() + b'\0')
            digest.update(hashlib.sha256(path.read_bytes()).digest())
    return digest.hexdigest()


def publish(folder, prefix):
    # Stable source paths allow Cargo to reuse all identical inputs.
    result = HERE / (prefix + '-' + tree_hash(folder)[:16])
    if result.exists():
        if result.is_symlink() or tree_hash(result) != tree_hash(folder):
            raise ValueError(f'edited snapshot at {result}; keep it separate')
    else:
        folder.rename(result)
    return result


def hal_source(explicit):
    if explicit is not None:
        return explicit.resolve()
    cargo = Path(os.environ.get('CARGO_HOME', Path.home() / '.cargo'))
    candidates = list((cargo / 'registry/src').glob('index.crates.io-*/' + HAL))
    if len(candidates) != 1:
        raise ValueError('specify the cached wgpu-hal-30.0.2 directory with --hal-source')
    return candidates[0]


def prepare_backend(stage, source):
    # Always edit a fresh private copy, never a link or an in-place registry file.
    folder = stage / 'backend'
    shutil.copytree(source, folder, symlinks=True)
    tree_hash(folder)
    manifest = (folder / 'Cargo.toml').read_text()
    if not re.search(r'(?m)^name = "wgpu-hal"\nversion = "30\.0\.2"$', manifest):
        raise ValueError(f'unexpected HAL manifest in {source}')
    metal = folder / 'src/metal'
    path = metal / 'mod.rs'
    text = replace_one(path.read_text(), 'mod surface;', 'mod surface;\n'
                       '#[cfg(target_os = "macos")]\nmod swordman_probe;')
    commit = '            for cmd_buffer in command_buffers {\n                cmd_buffer.raw.commit();'
    text = replace_one(text, commit, '            #[cfg(target_os = "macos")]\n'
                       '            swordman_probe::track(command_buffers, _surface_textures);\n'
                       + commit)
    label = '            command_buffer.setLabel(Some(ns_string!("(wgpu internal) Present")));'
    text = replace_one(text, label, label + '\n            #[cfg(target_os = "macos")]\n'
                       '            swordman_probe::register(_surface, &texture.drawable);')
    path.write_text(text)
    shutil.copyfile(SOURCES / 'drawable.rs', metal / 'swordman_probe.rs')
    return publish(folder, HAL)


def snapshot(stage, revision):
    app = stage / 'app'
    app.mkdir()
    if revision is None:
        for name in FILES:
            src, dst = ROOT / name, app / name
            dst.parent.mkdir(parents=True, exist_ok=True)
            if src.is_dir():
                shutil.copytree(src, dst, symlinks=True)
            else:
                shutil.copyfile(src, dst)
        tree_hash(app)
        return app, 'working'
    rev = subprocess.check_output(
        ['git', 'rev-parse', '--verify', '--end-of-options', revision + '^{commit}'],
        cwd=ROOT, text=True).strip()
    workspace = subprocess.check_output(
        ['git', 'ls-tree', '--name-only', rev, 'apps/client/Cargo.toml'], cwd=ROOT)
    files = FILES if workspace else BASE_FILES + ['src']
    archive = stage / 'source.tar'
    subprocess.run(['git', 'archive', '--format=tar', '--output', archive, rev, '--', *files],
                   cwd=ROOT, check=True)
    with tarfile.open(archive) as src:
        for member in src:
            if member.isdir():
                continue
            path = Path(member.name)
            if not member.isfile() or path.is_absolute() or '..' in path.parts:
                raise ValueError(f'unexpected archive member: {member.name}')
            dst = app / path
            dst.parent.mkdir(parents=True, exist_ok=True)
            with src.extractfile(member) as data, dst.open('xb') as out:
                shutil.copyfileobj(data, out)
    return app, rev


def prepare_app(app, backend):
    manifest = app / 'Cargo.toml'
    client = app / 'apps/client' if (app / 'apps/client').exists() else app
    if re.search(r'(?m)^\[patch\.crates-io\]', manifest.read_text()):
        raise ValueError('check existing workspace or path patches before proceeding')
    with manifest.open('a') as file:
        if client == app:
            file.write('\n[workspace]\n')
        file.write('\n[patch.crates-io]\nwgpu-hal = { path = "../'
                   + backend.name + '" }\n')
    lock = app / 'Cargo.lock'
    header = '[[package]]\nname = "wgpu-hal"\nversion = "30.0.2"\n'
    registry = ('source = "registry+https://github.com/rust-lang/crates.io-index"\n'
                f'checksum = "{CHECKSUM}"\n')
    lock.write_text(replace_one(lock.read_text(), header + registry, header))
    capacity = client / 'src/capacity.rs'
    text = capacity.read_text()
    if 'mod metal_probe;' not in text:
        pattern = r'fn\s+start\s*\([^{}]*\)\s*\{\s*let\s+now\s*=\s*Instant::now\(\);'
        opening, = re.findall(pattern, text)
        cfg = '#[cfg(target_os = "macos")]'
        text = replace_one(text, opening, f'{cfg}\nmod metal_probe;\n\n{opening}\n'
                           f'    {cfg}\n    metal_probe::boundary(r.tick, WARM, END);\n')
        capacity.write_text(text)
    elif 'metal_probe::boundary(r.tick, WARM, END);' not in text:
        raise ValueError('unrecognized capacity probe hooks')
    helper = client / 'src/capacity/metal_probe.rs'
    helper.parent.mkdir(exist_ok=True)
    shutil.copyfile(SOURCES / 'metal_probe.rs', helper)
    return publish(app, 'swordman')


def seed_release(stage):
    # APFS copy-on-write. Never share writable inodes, symlinks or lock files.
    if (TARGET / 'release').exists():
        return
    clone = ctypes.CDLL(None, use_errno=True).clonefile
    clone.argtypes = [ctypes.c_char_p, ctypes.c_char_p, ctypes.c_uint32]
    clone.restype = ctypes.c_int

    def copy(src, dst):
        if clone(os.fsencode(src), os.fsencode(dst), 0):
            err = ctypes.get_errno()
            raise OSError(err, os.strerror(err), src)
        return dst

    def ignore(folder, names):
        return [n for n in names if (Path(folder) / n).is_symlink()
                or n == '.cargo-lock' or n.startswith('swordman')]

    shutil.copytree(ROOT / 'target/release', stage / 'release',
                    copy_function=copy, ignore=ignore)
    TARGET.mkdir(exist_ok=True)
    (stage / 'release').rename(TARGET / 'release')


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--revision', help='git commit, default to current working tree')
    parser.add_argument('--hal-source', type=Path)
    parser.add_argument('--seed-release', action='store_true',
                        help='first build only, APFS clone of an idle target/release')
    parser.add_argument('--build', action='store_true')
    parser.add_argument('--jobs', type=int)
    args = parser.parse_args()
    if sys.platform != 'darwin':
        parser.error('macOS only')
    if TARGET.is_symlink() or (TARGET / 'release').is_symlink():
        parser.error('isolated build output cannot be a symlink')
    HERE.mkdir(exist_ok=True, parents=True)
    with tempfile.TemporaryDirectory(dir=HERE) as tmp:
        stage = Path(tmp)
        backend = prepare_backend(stage, hal_source(args.hal_source))
        app, rev = snapshot(stage, args.revision)
        project = prepare_app(app, backend)
        if args.seed_release:
            seed_release(stage)
        binary = HERE / (project.name + '.bin')
        print(f'project={project}\nbackend={backend}\nrevision={rev}', flush=True)
        if args.build:
            cmd = ['cargo', 'build', '--release', '--locked', '--offline',
                   '--manifest-path', project / 'Cargo.toml', '--target-dir', TARGET]
            if args.jobs:
                cmd += ['--jobs', str(args.jobs)]
            subprocess.run(cmd, cwd=project, check=True)
            shutil.copy2(TARGET / 'release/swordman', stage / 'binary')
            (stage / 'binary').replace(binary)
            info = dict(revision=rev, project=project.name, backend=backend.name,
                        binary_sha256=hashlib.sha256(binary.read_bytes()).hexdigest())
            binary.with_suffix('.json').write_text(json.dumps(info, indent=2) + '\n')
            print(binary)


if __name__ == '__main__':
    main()

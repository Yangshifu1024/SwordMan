"""Cache only dependencies. Versioning a workspace package is not a dependency update."""
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import time
import tomllib


def read(path):
    with path.open("rb") as f:
        return tomllib.load(f)


def fingerprint(root, env):
    manifest = read(root / "Cargo.toml")
    workspace = manifest["workspace"]
    workspace.get("package", {}).pop("version", None)
    inputs = {"Cargo.toml": manifest}
    members = set()
    for pattern in workspace["members"]:
        for path in sorted(root.glob(f"{pattern}/Cargo.toml")):
            package = read(path)
            members.add(package["package"]["name"])
            package["package"].pop("version", None)
            inputs[path.relative_to(root).as_posix()] = package
    lock = read(root / "Cargo.lock")
    for package in lock["package"]:
        if "source" not in package and package["name"] in members:
            package.pop("version", None)
    inputs["Cargo.lock"] = lock
    for name in (".cargo/config", ".cargo/config.toml", "rust-toolchain", "rust-toolchain.toml"):
        path = root / name
        if path.is_file():
            inputs[name] = path.read_text(encoding="utf-8")
    inputs["flags"] = {k: env.get(k, "") for k in (
        "CARGO_BUILD_TARGET", "RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS", "CARGO_INCREMENTAL",
    )}
    data = json.dumps(inputs, sort_keys=True, separators=(",", ":")).encode()
    return hashlib.sha256(data).hexdigest()[:40]


def cache_info(root, env, rustc):
    os_name, arch, profile = env["RUNNER_OS"], env["RUNNER_ARCH"], env["PROFILE"]
    levels = {"server": ["debug", "release"], "client-test": ["debug"],
              "client-check": ["debug"], "client-release": ["release"]}[profile]
    paths = ["~/.cargo/registry/index/", "~/.cargo/registry/cache/", "~/.cargo/git/db/"]
    paths += [f"target/{level}/{d}" for level in levels for d in ("deps", "build", ".fingerprint")]
    paths.append("target/.rustc_info.json")
    _, version, rev, *_ = rustc.split()
    prefix = f"rust-v2-{os_name}-{arch}-{profile}-{version}_{rev.lstrip('(')}-"
    legacy = re.sub(r"[^A-Za-z0-9._-]", "_", rustc.strip())
    fallback = [prefix]
    # Legacy keys had no architecture field. They were built on exactly these runners.
    if (os_name, arch) in {("Linux", "X64"), ("Windows", "X64"), ("macOS", "ARM64")}:
        fallback.append(f"{os_name.lower()}-{profile}-{legacy}-")
    return prefix + fingerprint(root, env), fallback, paths


if __name__ == "__main__":
    rustc = subprocess.check_output(["rustc", "+stable", "--version"], text=True)
    key, prefixes, paths = cache_info(Path.cwd(), os.environ, rustc)
    print(f"Cargo dependency cache: {key}")
    with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as f:
        print(f"key={key}", file=f)
        for name, values in [("paths", paths), ("prefixes", prefixes)]:
            print(name + "<<END", *values, "END", sep="\n", file=f)
        print(f"start={int(time.time()*1000)}", file=f)

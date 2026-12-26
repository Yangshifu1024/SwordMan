"""Plan SwordMan Rust cache eviction with gh. No writes without --apply."""

import argparse
from dataclasses import dataclass
from functools import cache
import json
import os
from pathlib import Path
import re
import runpy
import subprocess
from typing import NamedTuple

GIB = 1 << 30
LIMIT = 8 * GIB
MAIN = "refs/heads/main"
PULL = re.compile(r"refs/pull/([1-9]\d*)/merge")
# The cache API has returned both forms for tag builds.
TAG = re.compile(r"refs/(?:heads/refs/)?tags/v(\d+\.\d+\.\d+)(?:[-+][a-zA-Z0-9.+-]+)?")
LEGACY = re.compile(
    r"(linux-client-test|linux-server|(?:windows|macos)-client-check|(?:windows|macos|linux)-client-release)"
    r"-rustc_(\d+\.\d+\.\d+)__[0-9a-f]{7,40}_\d{4}-\d{2}-\d{2}_-[0-9a-f]{64}"
)
CURRENT = re.compile(
    r"rust-v2-((?:Linux|Windows|macOS)-(?:X64|ARM64)-(?:client-(?:test|check|release)|server))"
    r"-(\d+\.\d+\.\d+)(?:_[0-9a-f]{7,40})?-[0-9a-f]{40}"
)
PLATFORMS = {"linux": "Linux-X64", "macos": "macOS-ARM64", "windows": "Windows-X64"}


def version(number):
    return tuple(map(int, number.split(".")))


@dataclass(frozen=True)
class Key:
    family: str
    schema: int
    compiler: tuple


class Rank(NamedTuple):
    compiler: tuple
    schema: int
    current_dependencies: bool
    created: str
    cache_id: int


def current_fingerprint():
    # Use the trusted main checkout and the same build flags as CI and warm-up.
    scripts = Path(__file__).resolve().parent
    fingerprint = runpy.run_path(str(scripts / "cache-key.py"))["fingerprint"]
    return fingerprint(scripts.parent.parent, {"CARGO_INCREMENTAL": "0"})


def parse_key(value):
    if match := CURRENT.fullmatch(value):
        return Key(match[1], 2, version(match[2]))
    if match := LEGACY.fullmatch(value):
        os_name, profile = match[1].split("-", 1)
        return Key(f"{PLATFORMS[os_name]}-{profile}", 1, version(match[2]))
    return None


def size(rows):
    return sum(row["size_in_bytes"] for row in rows)


def eviction_plan(rows, latest_release, closed, deps):
    """Count all bytes against quota, but only manage exact SwordMan cache keys."""
    if size(rows) <= LIMIT:
        return []
    known = [(row, key) for row in rows if (key := parse_key(row["key"]))]
    # Restore prefixes include rustc. Prefer the latest compiler, then the v2 key.
    main = {}
    for row, key in known:
        if row["ref"] == MAIN:
            current = key.schema == 2 and row["key"].endswith("-" + deps)
            rank = Rank(key.compiler, key.schema, current, row["created_at"], row["id"])
            main[key.family] = max(rank, main.get(key.family, rank))

    plan = []
    for row, key in known:
        ref = row["ref"]
        best = main.get(key.family)
        if ref == MAIN and row["id"] != best.cache_id:
            plan.append((row, "历史工具链" if key.compiler < best.compiler else "旧键副本"))
        elif pr := PULL.fullmatch(ref):
            if closed(pr[1]):
                plan.append((row, "已关闭 PR"))
        elif tag := TAG.fullmatch(ref):
            release = version(tag[1])
            if release < latest_release:
                plan.append((row, "历史版本"))
            elif (release == latest_release and best and best.schema == 2
                  and best.compiler >= key.compiler):
                plan.append((row, "主分支已有对应 v2 缓存"))
    return plan


def api(repo, path, *options):
    return subprocess.check_output(
        ["gh", "api", f"repos/{repo}/{path}", *options], text=True
    ).strip()


def run(repo, apply=False):
    raw = api(repo, "actions/caches?per_page=100&sort=created_at&direction=asc",
              "--paginate", "--jq", ".actions_caches[]")
    # Newly inserted caches should not shift older pages. Deduplicate by immutable ID.
    rows = list({row["id"]: row for row in map(json.loads, raw.splitlines())}.values())
    if any(type(row["id"]) is not int or row["id"] < 1 for row in rows):
        raise ValueError("Invalid GitHub cache ID")
    total = size(rows)
    latest = ()
    if total > LIMIT and any(TAG.fullmatch(row["ref"]) for row in rows):
        tags = api(repo, "releases?per_page=100", "--paginate", "--jq",
                   ".[] | select(.draft == false and .prerelease == false) | .tag_name")
        latest = max((version(t[1:]) for t in tags.splitlines()
                      if re.fullmatch(r"v\d+\.\d+\.\d+", t)), default=())

    def closed(number):
        return api(repo, f"pulls/{number}", "--jq", ".state") == "closed"

    deps = current_fingerprint() if total > LIMIT else ""
    plan = eviction_plan(rows, latest, cache(closed), deps)
    lines = [
        f"### Rust 缓存清理（{'执行' if apply else '预览'}）",
        f"清理前 {len(rows)} 条，共 {total / GIB:.3f} GiB，超过 8 GiB 才清理。",
    ]
    freed = 0
    for row, reason in plan:
        if apply:
            # A previously closed PR may have reopened since the initial inventory.
            pr = PULL.fullmatch(row["ref"])
            if pr and not closed(pr[1]):
                continue
            api(repo, f"actions/caches/{row['id']}", "--method", "DELETE")
        freed += row["size_in_bytes"]
        lines.append(f"- {reason} · {row['id']} · {row['size_in_bytes'] / GIB:.3f} GiB"
                     f" · `{row['ref']}` · `{row['key']}`")
    lines.append(f"\n{'已' if apply else '预计'}释放 {freed / GIB:.3f} GiB，"
                 f"按清单计算剩余 {(total - freed) / GIB:.3f} GiB。")
    report = "\n".join(lines)
    print(report)
    if summary := os.getenv("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as output:
            print(report, file=output)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument("--repo", default=os.getenv("GITHUB_REPOSITORY", "Yangshifu1024/SwordMan"))
    parser.add_argument("--apply", action="store_true", help="Delete eligible caches by ID")
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", args.repo):
        parser.error("Expected --repo OWNER/REPO")
    run(args.repo, args.apply)

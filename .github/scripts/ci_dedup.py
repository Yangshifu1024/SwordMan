"""合并和打标签指向同一提交时，只保留相应工作流的发布构建。"""

import json
import os
import re
import subprocess

VERSION = re.compile(r"v[0-9]+\.[0-9]+\.[0-9]+(?:[-+][0-9A-Za-z.+-]+)?")


def output(*args):
    return subprocess.check_output(args, text=True, timeout=30)


def release_tag(repo, sha):
    refs = output("git", "ls-remote", "--tags", f"https://github.com/{repo}.git", "refs/tags/v*.*.*")
    for line in refs.splitlines():
        commit, ref = line.split()
        # 带注释标签解引用后的记录以 ^{} 结尾。
        tag = ref.removeprefix("refs/tags/").removesuffix("^{}")
        if commit == sha and not any(marker in tag for marker in ("-preflight.", "-ops.")) and VERSION.fullmatch(tag):
            return tag
    return None


def matching_runs(repo, sha, run_id):
    # run-name 会随分支和标签改变。用稳定的 workflow_id 限定同一工作流。
    base = f"repos/{repo}/actions"
    current = json.loads(output("gh", "api", f"{base}/runs/{run_id}"))
    workflow_id = current["workflow_id"]
    path = (f"{base}/workflows/{workflow_id}/runs"
            f"?event=push&branch=main&head_sha={sha}&per_page=100")
    fields = ".workflow_runs[] | {id,workflow_id,event,head_branch,head_sha,status} | @json"
    rows = output("gh", "api", "--paginate", path, "--jq", fields)
    for line in rows.splitlines():
        run = json.loads(line)
        if (run["workflow_id"] == workflow_id and run["id"] != run_id
                and run["event"] == "push" and run["head_branch"] == "main"
                and run["head_sha"] == sha and run["status"] != "completed"):
            yield run["id"]


def should_run(event, ref, repo, sha, run_id):
    if ref.startswith("refs/tags/") and any(marker in ref for marker in ("-preflight.", "-ops.")):
        return False
    if event != "push":
        return True
    if ref == "refs/heads/main":
        tag = release_tag(repo, sha)
        if tag:
            print(f"提交 {sha} 已有发布标签 {tag}，跳过重复的主干构建。")
            return False
    elif ref.startswith("refs/tags/") and VERSION.fullmatch(ref.removeprefix("refs/tags/")):
        for target in matching_runs(repo, sha, run_id):
            print(f"取消同提交的重复主干构建 {target}。")
            try:
                output("gh", "run", "cancel", str(target), "--repo", repo)
            except subprocess.SubprocessError:
                print(f"::warning::未能取消主干构建 {target}，继续发布。")
    return True


def main():
    env = os.environ
    try:
        run = should_run(env["GITHUB_EVENT_NAME"], env["GITHUB_REF"], env["GITHUB_REPOSITORY"],
                         env["GITHUB_SHA"], int(env["GITHUB_RUN_ID"]))
    except (subprocess.SubprocessError, ValueError, KeyError, TypeError):
        # API 故障时宁可重复检查，也不能漏检或阻止发版。
        print("::warning::未能核实重复构建，保留当前工作流。")
        run = True
    with open(env["GITHUB_OUTPUT"], "a", encoding="utf-8") as stream:
        print(f"run={str(run).lower()}", file=stream)


if __name__ == "__main__":
    main()

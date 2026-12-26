"""Retry unstarted GitHub Actions jobs cancelled during hosted runner acquisition."""

import argparse
import json
import os
import re
import subprocess
import urllib.parse

MAX_ATTEMPTS = 5
ACQUISITION_MARKER = "was not acquired by runner of type hosted"
EXPLICIT_CANCEL_MARKERS = (
    "canceled by",
    "cancelled by",
    "higher priority waiting request",
)
BLOCKING_CONCLUSIONS = frozenset({"failure", "timed_out", "action_required"})


def decide_rerun(
    run,
    jobs,
    annotations_by_job,
    *,
    repo,
    max_attempts=MAX_ATTEMPTS,
    latest_run_id=None,
    open_pr_heads=None,
    ref_sha=None,
):
    """Return (should_rerun, reason, unstarted_jobs) without performing writes."""
    head_repo = (run.get("head_repository") or {}).get("full_name")
    if head_repo != repo:
        return False, f"跳过：提交来自外部仓库 `{head_repo or 'unknown'}`", []
    if run.get("status") != "completed" or run.get("conclusion") not in ("failure", "cancelled"):
        return False, f"跳过：运行状态为 `{run.get('status')}` / `{run.get('conclusion')}`", []
    attempt = int(run.get("run_attempt") or 1)
    if attempt >= max_attempts:
        return False, f"跳过：已达最大尝试次数上限（第 {attempt} / {max_attempts} 次）", []
    if latest_run_id is not None and latest_run_id != run["id"]:
        return False, f"跳过：已有更新的同工作流运行 `{latest_run_id}`", []
    head_sha = run.get("head_sha")
    if open_pr_heads is not None and not any(sha == head_sha for sha in open_pr_heads.values()):
        return False, "跳过：关联 PR 已关闭或已推送新提交", []
    if ref_sha is not None and ref_sha != head_sha:
        return False, "跳过：目标分支或标签已移动或已删除", []

    blocking = [j["name"] for j in jobs if j.get("conclusion") in BLOCKING_CONCLUSIONS]
    if blocking:
        return False, f"跳过：存在真实失败作业（{', '.join(blocking)}）", []

    unstarted = []
    for job in jobs:
        if job.get("conclusion") != "cancelled":
            continue
        messages = [
            (item.get("message") or "").lower()
            for item in annotations_by_job.get(job["id"], [])
        ]
        if any(marker in msg for msg in messages for marker in EXPLICIT_CANCEL_MARKERS):
            return False, f"跳过：作业 `{job['name']}` 为手动或并发取代取消", []
        steps = job.get("steps") or []
        if steps or job.get("runner_id") or job.get("runner_name"):
            return False, f"跳过：作业 `{job['name']}` 已分配运行器或已执行步骤", []
        if not any(ACQUISITION_MARKER in msg for msg in messages):
            return False, f"跳过：作业 `{job['name']}` 缺少托管运行器分配超时注释", []
        unstarted.append(job)

    if not unstarted:
        return False, "跳过：当前尝试未发现 0 步分配超时取消的作业", []

    names = ", ".join(job["name"] for job in unstarted)
    return (
        True,
        f"检测到 {len(unstarted)} 个 0 步分配超时取消的作业（{names}），第 {attempt} 次尝试后准备仅重跑失败作业",
        unstarted,
    )


def api(repo, path, *options):
    return subprocess.check_output(
        ["gh", "api", f"repos/{repo}/{path}", *options], text=True
    ).strip()


def rerun_failed(repo, run_id):
    subprocess.check_call(
        ["gh", "run", "rerun", str(run_id), "--repo", repo, "--failed"]
    )


def parse_json_lines(raw):
    return [json.loads(line) for line in raw.splitlines() if line.strip()]


def load_freshness(repo, run):
    event = run.get("event")
    head_branch = run.get("head_branch") or ""
    workflow_id = run.get("workflow_id")
    latest_run_id = None
    open_pr_heads = None
    ref_sha = None

    if event in ("pull_request", "push") and workflow_id and head_branch:
        quoted = urllib.parse.quote(head_branch, safe="")
        raw_latest = api(
            repo,
            f"actions/workflows/{workflow_id}/runs?event={event}&branch={quoted}&per_page=1",
            "--jq",
            ".workflow_runs[0].id // empty",
        )
        if raw_latest:
            latest_run_id = int(raw_latest)

    if event == "pull_request":
        prs = run.get("pull_requests") or []
        if prs:
            open_pr_heads = {}
            for pr in prs:
                number = pr["number"]
                try:
                    detail = json.loads(api(repo, f"pulls/{number}"))
                except subprocess.CalledProcessError:
                    continue
                if detail.get("state") == "open":
                    open_pr_heads[number] = (detail.get("head") or {}).get("sha")
    elif event == "push" and head_branch:
        quoted = urllib.parse.quote(head_branch, safe="")
        try:
            ref_sha = api(repo, f"commits/{quoted}", "--jq", ".sha")
        except subprocess.CalledProcessError:
            ref_sha = ""

    return latest_run_id, open_pr_heads, ref_sha


def run_check(repo, run_id, *, max_attempts=MAX_ATTEMPTS, apply=False):
    run = json.loads(api(repo, f"actions/runs/{run_id}"))
    attempt = int(run.get("run_attempt") or 1)
    raw_jobs = api(
        repo,
        f"actions/runs/{run_id}/attempts/{attempt}/jobs?per_page=100",
        "--paginate",
        "--jq",
        ".jobs[]",
    )
    jobs = list({job["id"]: job for job in parse_json_lines(raw_jobs)}.values())
    annotations_by_job = {}
    for job in jobs:
        if job.get("conclusion") == "cancelled":
            raw_notes = api(
                repo,
                f"check-runs/{job['id']}/annotations?per_page=100",
                "--paginate",
                "--jq",
                ".[]",
            )
            annotations_by_job[job["id"]] = parse_json_lines(raw_notes)

    latest_run_id, open_pr_heads, ref_sha = load_freshness(repo, run)
    should_rerun, reason, _ = decide_rerun(
        run,
        jobs,
        annotations_by_job,
        repo=repo,
        max_attempts=max_attempts,
        latest_run_id=latest_run_id,
        open_pr_heads=open_pr_heads,
        ref_sha=ref_sha,
    )
    mode = "执行" if apply else "预览"
    action = "已触发 `gh run rerun --failed`" if (should_rerun and apply) else "未触发重跑"
    if should_rerun and apply:
        rerun_failed(repo, run_id)

    report = "\n".join(
        [
            f"### 0 步超时作业自动重跑检查（{mode}）",
            f"- 运行：`{run_id}`（第 {attempt} 次尝试，结论 `{run.get('conclusion')}`）",
            f"- 判定：{reason}",
            f"- 动作：{action}",
        ]
    )
    print(report)
    if summary := os.getenv("GITHUB_STEP_SUMMARY"):
        with open(summary, "a", encoding="utf-8") as output:
            print(report, file=output)
    return should_rerun


def positive_int(value):
    number = int(value)
    if number < 1:
        raise argparse.ArgumentTypeError("must be a positive integer")
    return number


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__, allow_abbrev=False)
    parser.add_argument(
        "--repo",
        default=os.getenv("GITHUB_REPOSITORY", "Yangshifu1024/SwordMan"),
    )
    parser.add_argument("--run-id", type=positive_int, required=True)
    parser.add_argument("--max-attempts", type=positive_int, default=MAX_ATTEMPTS)
    parser.add_argument(
        "--apply",
        action="store_true",
        help="Trigger gh run rerun --failed when eligible",
    )
    args = parser.parse_args()
    if not re.fullmatch(r"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+", args.repo):
        parser.error("Expected --repo OWNER/REPO")
    run_check(args.repo, args.run_id, max_attempts=args.max_attempts, apply=args.apply)

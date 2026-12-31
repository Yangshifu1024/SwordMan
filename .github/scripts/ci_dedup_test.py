"""CI 的取消范围与故障回退。测试不调用 GitHub。"""

import contextlib
import io
import json
import os
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import ci_dedup


REPO = "owner/repo"
SHA = "a" * 40
TAG = "refs/tags/v0.9.0"
MAIN = "refs/heads/main"


class DedupTests(unittest.TestCase):
    def setUp(self):
        # 模拟超时的日志不能产生真实的 Actions 警告。
        self.enterContext(contextlib.redirect_stdout(io.StringIO()))
        mock = patch.object(ci_dedup, "output")
        self.output = mock.start()
        self.addCleanup(mock.stop)

    def test_pr_manual_and_other_refs_do_not_use_actions_token(self):
        for event, ref in (("pull_request", "refs/pull/47/merge"),
                           ("workflow_dispatch", MAIN), ("workflow_dispatch", TAG),
                           ("push", "refs/heads/dev"), ("push", "refs/tags/v1.x.x")):
            self.assertTrue(ci_dedup.should_run(event, ref, REPO, SHA, 50))
        self.output.assert_not_called()

    def test_ops_tag_is_not_a_release(self):
        tag = f"{TAG}-ops.1"
        self.assertFalse(ci_dedup.should_run("push", tag, REPO, SHA, 50))
        self.output.return_value = f"{SHA}\t{tag}\n"
        self.assertTrue(ci_dedup.should_run("push", MAIN, REPO, SHA, 50))

    def test_preflight_does_not_package_or_supersede_main(self):
        tag = f"{TAG}-preflight.1"
        for event in ("push", "workflow_dispatch"):
            self.assertFalse(ci_dedup.should_run(event, tag, REPO, SHA, 50))
        self.output.assert_not_called()
        self.output.return_value = f"{SHA}\t{tag}^{{}}\n"
        self.assertTrue(ci_dedup.should_run("push", MAIN, REPO, SHA, 50))
        self.output.return_value += f"{SHA}\t{TAG}\n"
        self.assertFalse(ci_dedup.should_run("push", MAIN, REPO, SHA, 50))

    def test_main_skips_matching_lightweight_and_annotated_release_tags(self):
        for tag in ("v0.9.0", "v0.9.0-rc.1^{}", "v0.9.0+build.1^{}"):
            self.output.return_value = f"{SHA}\trefs/tags/{tag}\n"
            self.assertFalse(ci_dedup.should_run("push", MAIN, REPO, SHA, 50))
        self.output.return_value = f"{'b' * 40}\t{TAG}\n{SHA}\trefs/tags/v0.9.0-preview/other\n"
        self.assertTrue(ci_dedup.should_run("push", MAIN, REPO, SHA, 50))

    def test_only_same_workflow_main_push_and_commit_is_cancelled(self):
        # 两条同工作流记录的 run-name 不同，其他工作流可以有相同的 run-name。
        main = dict(id=1, workflow_id=10, head_branch="main", head_sha=SHA,
                    event="push", name="Build SwordMan client main", status="in_progress")
        rows = [
            main, dict(main, id=2, status="queued"),
            dict(main, id=3, workflow_id=11), dict(main, id=4, head_sha="b" * 40),
            dict(main, id=5, head_branch="v0.9.0"), dict(main, id=6, status="completed"),
            dict(main, id=7, event="pull_request"), dict(main, id=8, event="workflow_dispatch"),
            dict(main, id=9, head_branch="dev"), dict(main, id=50),
        ]
        self.output.side_effect = [
            json.dumps(dict(workflow_id=10, name="Build SwordMan client v0.9.0")),
            "\n".join(map(json.dumps, rows)),
            subprocess.CalledProcessError(1, "gh"), "",
        ]
        self.assertTrue(ci_dedup.should_run("push", TAG, REPO, SHA, 50))
        calls = [c.args for c in self.output.call_args_list]
        self.assertEqual(calls[0], ("gh", "api", f"repos/{REPO}/actions/runs/50"))
        self.assertIn(f"repos/{REPO}/actions/workflows/10/runs?event=push&branch=main&head_sha={SHA}&per_page=100", calls[1])
        self.assertIn("--paginate", calls[1])
        self.assertEqual(calls[2:], [("gh", "run", "cancel", str(i), "--repo", REPO) for i in (1, 2)])

    def test_query_failure_keeps_build_enabled(self):
        for ref in (MAIN, TAG):
            self.output.side_effect = subprocess.TimeoutExpired("gh", 30)
            with tempfile.TemporaryDirectory() as folder:
                path = Path(folder) / "out"
                with patch.dict(os.environ, GITHUB_EVENT_NAME="push", GITHUB_REF=ref,
                                GITHUB_REPOSITORY=REPO, GITHUB_SHA=SHA, GITHUB_RUN_ID="50",
                                GITHUB_OUTPUT=str(path)):
                    ci_dedup.main()
                self.assertEqual(path.read_text(), "run=true\n")


if __name__ == "__main__":
    unittest.main()

import contextlib
import io
import json
import os
import subprocess
import unittest
from unittest.mock import patch

import rerun_unstarted as rerun

REPO = "Yangshifu1024/SwordMan"
TIMEOUT_NOTE = [
    {
        "annotation_level": "failure",
        "message": "The job was not acquired by Runner of type hosted even after multiple attempts",
    },
    {
        "annotation_level": "notice",
        "message": "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.",
    },
]
MANUAL_CANCEL_NOTE = [
    {
        "annotation_level": "failure",
        "message": "The run was canceled by @Yangshifu1024.",
    },
    {
        "annotation_level": "notice",
        "message": "Due to capacity constraints, jobs targeting macOS arm64 runners may experience longer queue times.",
    },
]
SUPERSEDED_NOTE = [
    {
        "annotation_level": "failure",
        "message": "Canceling since a higher priority waiting request for 'Build SwordMan client-1' exists",
    }
]


def make_run(
    *,
    run_id=100,
    repo=REPO,
    status="completed",
    conclusion="failure",
    attempt=1,
    event="pull_request",
    head_branch="feat/demo",
    head_sha="abc123",
    workflow_id=42,
    pull_requests=None,
):
    return {
        "id": run_id,
        "status": status,
        "conclusion": conclusion,
        "run_attempt": attempt,
        "event": event,
        "head_branch": head_branch,
        "head_sha": head_sha,
        "workflow_id": workflow_id,
        "head_repository": {"full_name": repo},
        "pull_requests": pull_requests if pull_requests is not None else [],
    }


def make_job(job_id, name="Check macOS arm64 build", conclusion="cancelled", runner_id=0, runner_name="", steps=()):
    return {
        "id": job_id,
        "name": name,
        "conclusion": conclusion,
        "runner_id": runner_id,
        "runner_name": runner_name,
        "steps": list(steps),
    }


class DecideRerunTests(unittest.TestCase):
    def test_retries_zero_step_acquisition_timeout_for_failure_and_cancelled(self):
        for run_conclusion in ("failure", "cancelled"):
            jobs = [
                make_job(1, "Test client", conclusion="success", runner_id=9, runner_name="r1", steps=[{"name": "test"}]),
                make_job(2, "Check macOS arm64 build", conclusion="cancelled"),
            ]
            ok, reason, target = rerun.decide_rerun(
                make_run(conclusion=run_conclusion),
                jobs,
                {2: TIMEOUT_NOTE},
                repo=REPO,
                latest_run_id=100,
                open_pr_heads={7: "abc123"},
            )
            self.assertTrue(ok, reason)
            self.assertEqual([j["id"] for j in target], [2])

    def test_rejects_manual_cancel_and_concurrency_cancel(self):
        for notes in (MANUAL_CANCEL_NOTE, SUPERSEDED_NOTE):
            jobs = [make_job(2)]
            ok, _, target = rerun.decide_rerun(make_run(conclusion="cancelled"), jobs, {2: notes}, repo=REPO)
            self.assertFalse(ok)
            self.assertEqual(target, [])

    def test_rejects_when_another_job_genuinely_failed(self):
        jobs = [
            make_job(1, "Test client", conclusion="failure", runner_id=9, runner_name="r1", steps=[{"name": "test"}]),
            make_job(2, "Check macOS arm64 build", conclusion="cancelled"),
        ]
        ok, reason, _ = rerun.decide_rerun(make_run(), jobs, {2: TIMEOUT_NOTE}, repo=REPO)
        self.assertFalse(ok)
        self.assertIn("Test client", reason)

    def test_rejects_cancelled_job_with_runner_or_steps_or_missing_marker(self):
        cases = [
            make_job(2, runner_id=123),
            make_job(2, runner_name="GitHub Actions 1"),
            make_job(2, steps=[{"name": "Set up job"}]),
        ]
        for job in cases:
            ok, _, _ = rerun.decide_rerun(make_run(), [job], {2: TIMEOUT_NOTE}, repo=REPO)
            self.assertFalse(ok)
        ok, _, _ = rerun.decide_rerun(
            make_run(),
            [make_job(2)],
            {2: [{"message": "Due to capacity constraints"}]},
            repo=REPO,
        )
        self.assertFalse(ok)

    def test_rejects_attempt_limit_fork_and_stale_refs(self):
        jobs = [make_job(2)]
        notes = {2: TIMEOUT_NOTE}
        self.assertFalse(rerun.decide_rerun(make_run(attempt=5), jobs, notes, repo=REPO)[0])
        self.assertFalse(rerun.decide_rerun(make_run(repo="someone/SwordMan"), jobs, notes, repo=REPO)[0])
        self.assertFalse(rerun.decide_rerun(make_run(run_id=100), jobs, notes, repo=REPO, latest_run_id=101)[0])
        self.assertFalse(rerun.decide_rerun(make_run(head_sha="abc"), jobs, notes, repo=REPO, open_pr_heads={})[0])
        self.assertFalse(rerun.decide_rerun(make_run(head_sha="abc"), jobs, notes, repo=REPO, open_pr_heads={7: "def"})[0])
        self.assertFalse(rerun.decide_rerun(make_run(event="push", head_sha="abc"), jobs, notes, repo=REPO, ref_sha="def")[0])
        self.assertFalse(rerun.decide_rerun(make_run(event="push", head_sha="abc"), jobs, notes, repo=REPO, ref_sha="")[0])


class RunCheckTests(unittest.TestCase):
    def _mock_api(self, repo, path, *options):
        if path == "actions/runs/500":
            return json.dumps(make_run(run_id=500, pull_requests=[{"number": 24}]))
        if path == "actions/runs/500/attempts/1/jobs?per_page=100":
            return json.dumps(make_job(99))
        if path == "check-runs/99/annotations?per_page=100":
            return "\n".join(json.dumps(item) for item in TIMEOUT_NOTE)
        if path.startswith("actions/workflows/42/runs?event=pull_request&branch=feat%2Fdemo"):
            return "500"
        if path == "pulls/24":
            return json.dumps({"state": "open", "head": {"sha": "abc123"}})
        raise AssertionError(f"unexpected api call: {path} {options}")

    def test_preview_does_not_rerun_and_apply_triggers_rerun_failed(self):
        with (
            patch.object(rerun, "api", side_effect=self._mock_api),
            patch.object(rerun, "rerun_failed") as trigger,
            patch.dict(os.environ, {}, clear=False),
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertTrue(rerun.run_check(REPO, 500, apply=False))
            trigger.assert_not_called()
            self.assertTrue(rerun.run_check(REPO, 500, apply=True))
            trigger.assert_called_once_with(REPO, 500)

    def test_deleted_push_branch_fails_closed(self):
        def fake_api(repo, path, *options):
            if path == "actions/runs/501":
                return json.dumps(make_run(run_id=501, event="push", head_branch="gone"))
            if path == "actions/runs/501/attempts/1/jobs?per_page=100":
                return json.dumps(make_job(99))
            if path == "check-runs/99/annotations?per_page=100":
                return "\n".join(json.dumps(item) for item in TIMEOUT_NOTE)
            if path.startswith("actions/workflows/42/runs?event=push&branch=gone"):
                return "501"
            if path == "commits/gone":
                raise subprocess.CalledProcessError(1, ["gh", "api"])
            raise AssertionError(f"unexpected api call: {path}")

        with (
            patch.object(rerun, "api", side_effect=fake_api),
            patch.object(rerun, "rerun_failed") as trigger,
            contextlib.redirect_stdout(io.StringIO()),
        ):
            self.assertFalse(rerun.run_check(REPO, 501, apply=True))
            trigger.assert_not_called()


if __name__ == "__main__":
    unittest.main()

import contextlib
import io
import json
import os
import unittest
from unittest.mock import patch

import cache_cleanup as cleanup


def legacy(family="linux-client-test", compiler="1.101.0", deps="a"):
    return f"{family}-rustc_{compiler}__4fe83d837_2026-12-22_-{deps * 64}"


def current(family="Linux-X64-client-test", compiler="1.101.0", deps="a"):
    return f"rust-v2-{family}-{compiler}_4fe83d837-{deps * 40}"


def row(cache_id, key, ref=cleanup.MAIN, size=cleanup.LIMIT + 1):
    return dict(id=cache_id, key=key, ref=ref, size_in_bytes=size,
                created_at=f"2026-12-{cache_id:02}T00:00:00Z")


def candidates(*rows):
    plan = cleanup.eviction_plan(rows, (0, 10, 0), lambda n: n == "7", "a" * 40)
    return {item["id"] for item, _ in plan}


class PolicyTests(unittest.TestCase):
    def test_all_usage_counts_but_boundary_is_strict(self):
        closed = row(1, current(), "refs/pull/7/merge", 1)
        self.assertFalse(candidates(closed, row(2, "other", size=cleanup.LIMIT - 1)))
        self.assertEqual(candidates(closed, row(2, "other", size=cleanup.LIMIT)), {1})

    def test_keep_current_main_dependencies_and_other_profiles(self):
        self.assertEqual(candidates(
            row(1, current()),
            row(2, current(deps="b")),  # A later build, but main reverted the dependency.
            row(3, current(compiler="1.99.0")),
            row(4, legacy()),
            row(5, current("Linux-X64-server")),
            row(6, current("Linux-X64-client-release")),
            row(7, current("Linux-ARM64-client-test")),
            row(8, current("macOS-ARM64-client-check")),
            row(9, current("Windows-X64-client-check")),
        ), {2, 3, 4})

    def test_keep_one_legacy_fallback_in_each_family_until_warmed(self):
        self.assertEqual(candidates(
            row(1, legacy("macos-client-check")),
            row(2, legacy("macos-client-check", deps="b")),
            row(3, legacy("macos-client-check", compiler="1.99.0")),
            row(4, legacy("linux-server")),
            row(5, legacy("windows-client-release")),
            row(6, current("Windows-X64-client-release")),
            row(7, current("Linux-X64-server", compiler="1.99.0")),
        ), {1, 3, 5, 7})

    def test_tag_variants_and_in_progress_release(self):
        windows = legacy("windows-client-release")
        self.assertEqual(candidates(
            row(1, windows, "refs/tags/v0.9.0"),
            row(2, windows, "refs/heads/refs/tags/v0.10.0"),
            row(3, legacy("linux-client-release"), "refs/tags/v0.10.0"),
            row(4, current("Linux-X64-client-release")),
            row(5, current("Linux-X64-client-release"), "refs/tags/v0.11.0"),
            row(6, legacy("windows-client-release")),
        ), {1, 3})

    def test_only_closed_pr_and_exact_keys_are_eligible(self):
        closed = "refs/pull/7/merge"
        self.assertEqual(candidates(
            row(1, current(), closed),
            row(2, current(), "refs/pull/8/merge"),
            row(3, current(), "refs/heads/my-feature"),
            row(4, legacy() + "-extra", closed),
            row(5, "trial-123-" + current(), closed),
            row(6, current() + "-extra", closed),
            row(7, "npm-Linux-foo", "refs/tags/v0.5.3"),
        ), {1})


@patch.dict(os.environ, {"GITHUB_STEP_SUMMARY": ""})
@patch("cache_cleanup.subprocess.check_output")
class CommandTests(unittest.TestCase):
    @staticmethod
    def invoke(gh, **options):
        # Mock the gh process for all commands, including destructive paths.
        gh.side_effect = [
            "\n".join(json.dumps(item) for item in [
                row(1, current(), "refs/pull/7/merge"),
                row(2, legacy(), "refs/tags/v0.5.3"),
                row(2, legacy(), "refs/tags/v0.5.3"),  # Same ID across pages.
            ]),
            "v0.6.0\nv0.5.3", "closed", "open", "",
        ]
        with contextlib.redirect_stdout(io.StringIO()):
            cleanup.run("owner/repo", **options)
        return [call.args[0] for call in gh.call_args_list]

    def test_defaults_to_preview_and_paginates(self, gh):
        commands = self.invoke(gh)
        self.assertIn("--paginate", commands[0])
        self.assertIn("--paginate", commands[1])
        self.assertFalse(any("DELETE" in args for args in commands))

    def test_apply_rechecks_reopened_pr_and_only_deletes_by_id(self, gh):
        commands = self.invoke(gh, apply=True)
        self.assertEqual([args for args in commands if "DELETE" in args], [
            ["gh", "api", "repos/owner/repo/actions/caches/2", "--method", "DELETE"]
        ])


if __name__ == "__main__":
    unittest.main()

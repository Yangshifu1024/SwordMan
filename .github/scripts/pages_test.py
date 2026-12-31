import json
import subprocess
import tempfile
import unittest
from pathlib import Path
from unittest.mock import patch

import pages


TAG = "v0.10.0"


def release():
    assets = [
        {"name": url.rsplit("/", 1)[-1], "size": 42, "state": "uploaded", "browser_download_url": url}
        for url in sorted(pages.downloads(TAG))
    ]
    return {"tag_name": TAG, "draft": False, "prerelease": False, "assets": assets}


class ReleaseTests(unittest.TestCase):
    def test_latest_published_stable_version_only(self):
        pages.check_release(TAG, release(), [TAG, "v0.9.9", "v0.11.0-rc.1"])
        for tag in ("v0.10.0-rc.1", "0.10.0", "v00.10.0", "v0.9.9"):
            with self.subTest(tag=tag), self.assertRaises(ValueError):
                pages.check_release(tag, release(), [TAG])
        for field in ("draft", "prerelease"):
            with self.subTest(field=field), self.assertRaises(ValueError):
                pages.check_release(TAG, release() | {field: True}, [TAG])
        with self.assertRaisesRegex(ValueError, "rollback"):
            pages.check_release(TAG, release(), ["v0.11.0", TAG])

    def test_all_three_packages_must_be_uploaded(self):
        self.assertEqual(len(pages.downloads(TAG)), 3)
        for field, value in (("size", 0), ("state", "new"), ("browser_download_url", "wrong")):
            item = release()
            item["assets"][0][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                pages.check_release(TAG, item, [TAG])
        with self.assertRaises(ValueError):
            pages.check_release(TAG, release() | {"assets": release()["assets"][:-1]}, [TAG])

    def test_admin_is_release_only(self):
        item = release()
        admin = [
            {k: v.replace("SwordMan-", "SwordManAdmin-") if isinstance(v, str) else v
             for k, v in asset.items()}
            for asset in item["assets"]
        ]
        pages.check_release(TAG, item | {"assets": item["assets"] + admin}, [TAG])
        self.assertTrue(pages.downloads(TAG).isdisjoint(a["browser_download_url"] for a in admin))
        with self.assertRaisesRegex(ValueError, "Missing"):
            pages.check_release(TAG, item | {"assets": admin}, [TAG])

    def test_unreachable_installer_blocks_deployment(self):
        with patch.object(pages, "api", side_effect=[json.dumps(release()), TAG, "a" * 40]), \
             patch.object(subprocess, "run", side_effect=subprocess.CalledProcessError(22, "curl")), \
             self.assertRaises(subprocess.CalledProcessError):
            pages.select(TAG, "a" * 40, verify_downloads=True)

    def test_reject_moved_tag(self):
        with patch.object(pages, "api", side_effect=[json.dumps(release()), TAG, "a" * 40]):
            with self.assertRaisesRegex(ValueError, "moved"):
                pages.select(TAG, "b" * 40)


class SiteTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        self.out = self.root / "output"
        self.site = self.root / "website"
        self.site.mkdir()
        (self.root / "Cargo.toml").write_text('[workspace.package]\nversion = "0.10.0"\n')
        (self.site / "CNAME").write_text("swordman.io\n")
        (self.site / ".nojekyll").touch()
        (self.site / "style.css").write_text("body{background:url('docs/header.png')}")
        (self.root / "docs" / "releases").mkdir(parents=True)
        (self.root / "docs" / "releases" / f"{TAG}.md").write_text(
            f"# 青墨行 · 新章 {TAG}\n\n新增启动器与 [自动更新](https://swordman.io/)。\n",
            encoding="utf-8",
        )
        for name in ("header.png", "icon.png", "private.png"):
            (self.root / "docs" / name).write_bytes(b"image")
        links = [pages.HOME, *pages.downloads(TAG), f"{pages.GITHUB}/releases/tag/{TAG}",
                 f"{pages.GITHUB}/blob/{TAG}/docs/releases/{TAG}.md"]
        self.index = self.site / "index.html"
        self.index.write_text(
            '<link href="style.css"><img src="docs/icon.png">' +
            "".join(f'<a href="{url}">{TAG}</a>' for url in links)
        )

    def test_html_and_css_assets_only(self):
        pages.assemble(self.root, self.out, TAG)
        self.assertEqual(
            {str(f.relative_to(self.out)) for f in self.out.rglob("*") if f.is_file()},
            {
                "CNAME",
                ".nojekyll",
                "style.css",
                "index.html",
                "version.json",
                "docs/icon.png",
                "docs/header.png",
            },
        )
        manifest = json.loads((self.out / "version.json").read_text(encoding="utf-8"))
        self.assertEqual(manifest["version"], "0.10.0")
        self.assertEqual(manifest["tag"], TAG)
        self.assertEqual(manifest["title"], f"青墨行 · 新章 {TAG}")
        self.assertEqual(manifest["summary"], "新增启动器与 自动更新。")
        self.assertEqual(set(manifest["downloads"].values()), pages.downloads(TAG))

    def test_wrong_version_or_installer_link(self):
        with self.assertRaises(ValueError):
            pages.assemble(self.root, self.out, "v0.9.0")
        self.index.write_text(self.index.read_text().replace("x86_64.AppImage", "bad.AppImage"))
        with self.assertRaises(ValueError):
            pages.assemble(self.root, self.out)

    def test_previous_version_still_advertised(self):
        self.index.write_text(self.index.read_text() + "<p>v0.9.0</p>")
        with self.assertRaisesRegex(ValueError, "Stale website"):
            pages.assemble(self.root, self.out)

    def test_missing_asset(self):
        (self.root / "docs/header.png").unlink()
        with self.assertRaises(ValueError):
            pages.assemble(self.root, self.out)

    def test_reject_escaping_path_and_symlink(self):
        (self.site / "style.css").write_text("body{background:url(../docs/private.png)}")
        with self.assertRaises(ValueError):
            pages.assemble(self.root, self.out)
        (self.site / "secrets").symlink_to(self.root / "Cargo.toml")
        with self.assertRaisesRegex(ValueError, "symlink"):
            pages.assemble(self.root, self.root / "other")


if __name__ == "__main__":
    unittest.main()

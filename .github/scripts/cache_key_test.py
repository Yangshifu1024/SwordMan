from pathlib import Path
import runpy
import tempfile
import unittest

import cache_cleanup


cache_info = runpy.run_path(str(Path(__file__).with_name("cache-key.py")))["cache_info"]
RUSTC = "rustc 1.101.0 (4fe83d837 2026-12-22)\n"


class CacheKeyTests(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "apps/client").mkdir(parents=True)
        (self.root / "Cargo.toml").write_text(
            '[workspace]\nmembers = ["apps/*"]\n[workspace.package]\nversion = "0.5.3"\n')
        (self.root / "apps/client/Cargo.toml").write_text(
            '[package]\nname = "client"\nversion.workspace = true\n[dependencies]\ndep = "1"\n')
        (self.root / "Cargo.lock").write_text(
            '[[package]]\nname = "client"\nversion = "0.5.3"\n'
            '[[package]]\nname = "dep"\nversion = "1.0.0"\nsource = "registry+example"\nchecksum = "abc"\n')

    def info(self, rustc=RUSTC, **changes):
        env = dict(RUNNER_OS="Linux", RUNNER_ARCH="X64", PROFILE="client-release", CARGO_INCREMENTAL="0")
        return cache_info(self.root, env | changes, rustc)

    def test_release_bump_and_checkout_line_endings_do_not_change_the_key(self):
        before = self.info()
        for name in ("Cargo.toml", "Cargo.lock"):
            path = self.root / name
            text = "# new release\n" + path.read_text().replace("0.5.3", "0.6.0")
            path.write_bytes(text.replace("\n", "\r\n").encode())
        self.assertEqual(self.info(), before)

    def test_lock_changes_are_not_hidden_by_version_normalization(self):
        path = self.root / "Cargo.lock"
        original = path.read_text()
        key, prefixes, _ = self.info()
        for old, new in (("1.0.0", "1.0.1"), ("abc", "def"), ("registry+example", "git+example")):
            with self.subTest(old=old):
                path.write_text(original.replace(old, new))
                changed, fallback, _ = self.info()
                self.assertNotEqual(changed, key)
                self.assertEqual(fallback, prefixes)

    def test_build_configuration_and_features_change_the_key(self):
        for name, extra in (
            ("apps/client/Cargo.toml", '[features]\ndefault = ["demo"]\ndemo = []\n'),
            ("Cargo.toml", '[profile.release]\nlto = true\n'),
            (".cargo/config.toml", '[build]\njobs = 4\n'),
            ("rust-toolchain.toml", '[toolchain]\nchannel = "stable"\n'),
        ):
            with self.subTest(path=name):
                before = self.info()[0]
                path = self.root / name
                path.parent.mkdir(exist_ok=True)
                with path.open("a") as f:
                    f.write(extra)
                self.assertNotEqual(before, self.info()[0])
        self.assertNotEqual(self.info()[0], self.info(RUSTFLAGS="-C target-cpu=native")[0])

    def test_compatible_restore_and_cleanup_families(self):
        key, prefixes, paths = self.info()
        self.assertTrue(key.startswith(prefixes[0]))
        self.assertEqual(prefixes[1], "linux-client-release-rustc_1.101.0__4fe83d837_2026-12-22_-")
        self.assertEqual(len(self.info(RUNNER_ARCH="ARM64")[1]), 1)
        self.assertIn("target/release/deps", paths)
        self.assertNotIn("target/debug/deps", paths)
        self.assertNotIn("target/release/swordman", paths)
        for changes in (dict(RUNNER_OS="Windows"), dict(RUNNER_OS="macOS", RUNNER_ARCH="ARM64"),
                        dict(RUNNER_ARCH="ARM64"), dict(PROFILE="client-check"), dict(PROFILE="client-test"),
                        dict(PROFILE="server"), dict(rustc=RUSTC.replace("1.101", "1.102"))):
            with self.subTest(**changes):
                other, fallback, _ = self.info(**changes)
                self.assertIsNotNone(cache_cleanup.parse_key(other))
                self.assertFalse(any(key.startswith(p) for p in fallback))
                self.assertFalse(any(other.startswith(p) for p in prefixes))
        self.assertIn("target/debug/deps", self.info(PROFILE="server")[2])
        self.assertIn("target/release/deps", self.info(PROFILE="server")[2])


if __name__ == "__main__":
    unittest.main()

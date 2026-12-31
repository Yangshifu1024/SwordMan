"""用隔离的打包工具替身核对输入与最终发布目录。"""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest


class AdminRelease(unittest.TestCase):
    def test_only_the_admin_program_enters_its_installer(self):
        script = Path(__file__).resolve().parents[2] / "packaging/admin.sh"
        for runner, executable, suffix in [
            ("Windows", "swordman-admin.exe", "windows-x86_64-setup.exe"),
            ("Linux", "swordman-admin", "linux-x86_64.AppImage"),
        ]:
            with self.subTest(runner=runner), tempfile.TemporaryDirectory() as directory:
                root = Path(directory)
                binary = root / "target/release"
                binary.mkdir(parents=True)
                for name in (executable, "swordman", "servers.json", "identity", "id-cert.pub"):
                    (binary / name).write_text(name)
                output = root / "target/dist"
                output.mkdir()
                feed = output / "releases.win-x64.json"
                feed.write_text("player")
                command = root / "vpk"
                command.write_text("""#!/usr/bin/env python3
from pathlib import Path
import sys
args=sys.argv
def option(key):
    return args[args.index(key)+1]
assert option("--packId")=="SwordManAdmin"
assert option("--packVersion")=="1.0.0"
if option("--channel")=="linux-x64":
    assert option("--categories")=="Utility;"
exe=option("--mainExe")
assert [file.name for file in Path(option("--packDir")).iterdir()]==[exe]
out=Path(option("--outputDir"))
out.mkdir()
for name in ("app-Setup.exe" if exe.endswith(".exe") else "app.AppImage", "app.nupkg", "releases.win-x64.json"):
    (out / name).write_text("admin")
""")
                command.chmod(0o755)
                subprocess.run(["bash", script], cwd=root, check=True, env={
                    **os.environ, "PATH": f"{root}:{os.environ['PATH']}", "HOME": directory,
                    "RUNNER_OS": runner, "GITHUB_REF_NAME": "v1.0.0",
                })
                self.assertEqual(feed.read_text(), "player")
                self.assertEqual(sorted(f.name for f in output.iterdir()),
                                 [f"SwordManAdmin-v1.0.0-{suffix}", feed.name])

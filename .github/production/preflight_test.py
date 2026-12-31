"""预检仅用临时配置与本地命令替身，验证不会泄露主机信息或更改部署目录。"""
import os
from pathlib import Path
import subprocess
import tempfile
import unittest

HERE = Path(__file__).resolve().parent


class PreflightTest(unittest.TestCase):
    def setUp(self):
        self.root = Path(self.enterContext(tempfile.TemporaryDirectory()))
        self.deploy = self.root / "deploy"
        self.deploy.mkdir()
        self.env = dict(os.environ, PATH=f"{self.root}:{os.environ['PATH']}")
        self.stub("ss", "echo sensitive-socket")
        self.stub("docker", '[[ "$1" == ps && "$2" == -q ]] || exit 1; echo sensitive-id')
        self.stub("id", "echo 1000")
        (self.deploy / ".env").write_text("DATABASE_URL=mysql://sensitive-password@db/test\n")

    def stub(self, name, body):
        path = self.root / name
        path.write_text("#!/bin/bash\n" + body + "\n")
        path.chmod(0o700)

    def snapshot(self):
        return {p: (p.stat().st_mode, p.stat().st_mtime_ns, p.read_bytes() if p.is_file() else None)
                for p in self.deploy.rglob("*")}

    def inspect(self):
        before = self.snapshot()
        output = subprocess.check_output(["bash", HERE / "preflight.sh", self.deploy], env=self.env,
                                         text=True, timeout=10)
        self.assertEqual(before, self.snapshot())
        self.assertNotIn("sensitive", output)
        return output

    def test_legacy_host(self):
        output = self.inspect()
        for row in ("DATABASE_URL=ok", "SWORDMAN_BIND=missing_or_mismatch",
                    "TLS_KEY_FILE=missing_or_mismatch", "PORT_443=occupied",
                    "LEGACY_PROXY_443=yes", "SERVER_HEALTHY=yes", "MYSQL_BACKUP=unverified"):
            self.assertIn(row, output)

    def test_tls_host_and_missing_observations(self):
        with (self.deploy / ".env").open("a") as f:
            f.write("SWORDMAN_BIND=0.0.0.0:12306\nSWORDMAN_ADMIN_PORT=12345\nSWORDMAN_TLS_CERT=/run/swordman/tls/fullchain.pem\n"
                    "SWORDMAN_TLS_KEY=/run/swordman/tls/privkey.pem\n")
        (self.deploy / "tls").mkdir()
        for name in ("privkey.pem", "fullchain.pem"):
            (self.deploy / "tls" / name).write_text("sensitive")
        self.stub("ss", "exit 0")
        self.stub("docker", "exit 1")
        output = self.inspect()
        for row in ("SWORDMAN_ADMIN_PORT=ok", "SWORDMAN_TLS_CERT=ok", "SWORDMAN_TLS_KEY=ok", "TLS_KEY_FILE=ok",
                    "TLS_SERVICE_READ=unverified", "PORT_443=free", "SERVER_RUNNING=unverified"):
            self.assertIn(row, output)

    def test_only_known_checks_and_results_are_public(self):
        report = subprocess.check_output(["bash", HERE / "report.sh"], text=True, timeout=10,
            input="SENSITIVE=yes\n::warning::sensitive\nDATABASE_URL=sensitive\nSERVER_HEALTHY=yes\n")
        self.assertNotIn("sensitive", report.lower())
        self.assertIn("| DATABASE_URL | unverified |", report)
        self.assertIn("| SERVER_HEALTHY | yes |", report)


if __name__ == "__main__":
    unittest.main()

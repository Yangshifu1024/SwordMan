"""将部署库逻辑备份到主机私有目录，不向日志或 Docker 参数传递数据库凭据。"""
import gzip
import json
import os
from pathlib import Path
import subprocess
import sys
from urllib.parse import urlsplit, unquote, parse_qs


def options(url):
    db = urlsplit(url)
    assert db.scheme == "mysql" and db.hostname and db.username and db.path[1:]
    params = parse_qs(db.query)
    mode = params.get("ssl-mode", ["PREFERRED"])[0].upper().replace("_", "-")
    assert mode in {"PREFERRED", "REQUIRED", "VERIFY-CA", "VERIFY-IDENTITY", "DISABLED"}
    conf = dict(host=db.hostname, user=unquote(db.username), password=unquote(db.password or ""),
                port=db.port or 3306, **{"ssl-mode": mode})
    if mode.startswith("VERIFY"):
        conf["ssl-ca"] = "/etc/pki/tls/certs/ca-bundle.crt"
    return "[client]\n" + "".join(f"{k}={json.dumps(v,ensure_ascii=False)}\n" for k,v in conf.items()), unquote(db.path[1:])


def backup(folder):
    config = json.loads(subprocess.check_output(["docker","compose","config","--format","json"]))
    cnf, db = options(config["services"]["server"]["environment"]["DATABASE_URL"])
    cmd = ["docker","run","--rm","-i","--network","host","--tmpfs","/secret:mode=0700",
           "--entrypoint","sh","mysql:8.0","-ec",
           'umask 077; cat > /secret/client.cnf; exec mysqldump --defaults-file=/secret/client.cnf '
           '--single-transaction --quick --no-tablespaces --set-gtid-purged=OFF --hex-blob '
           '--skip-lock-tables --column-statistics=0 -- "$1"', "dump", db]
    target = folder / "mysql.sql.gz"
    with gzip.open(target, "xb") as stream, subprocess.Popen(cmd,stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,stderr=subprocess.DEVNULL) as proc:
        proc.stdin.write(cnf.encode())
        proc.stdin.close()
        for chunk in iter(lambda: proc.stdout.read(65536), b""):
            stream.write(chunk)
        if proc.wait():
            raise RuntimeError("dump")
    with gzip.open(target,"rb") as stream:
        found = False
        for line in stream:
            found |= line.startswith(b"CREATE TABLE `characters`")
        if not found:
            raise RuntimeError("verify")


if __name__ == "__main__":
    try:
        os.umask(0o077)
        backup(Path(sys.argv[1]))
    except Exception:
        sys.exit("MySQL 备份或解压校验失败，停止迁移")
    print("MySQL 逻辑备份及解压校验通过")

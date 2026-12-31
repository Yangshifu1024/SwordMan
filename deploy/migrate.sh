#!/usr/bin/env bash
# 仅在受保护的运维任务中运行，旧代理通过 Compose 项目与服务标签定位。
set -euo pipefail
umask 077
cd "$(dirname "$0")/.."
image=$1
fail() { echo "::error::$*" >&2; exit 1; }
acme() { docker compose -p swordman-acme -f deploy/acme.yaml "$@"; }
service_ids() {
    docker ps -aq --filter "label=com.docker.compose.project.working_dir=$PWD" \
        --filter "label=com.docker.compose.service=$1"
}
for cmd in docker ss python3 openssl flock; do command -v "$cmd" >/dev/null || fail "缺少 $cmd"; done
exec 9>.migration.lock
flock -n 9 || fail "已有迁移进行中"
python3 -c 'import ssl, sys; sys.exit(not ssl.HAS_TLSv1_3)' || fail "主机 Python 不支持 TLS 1.3"
grep -Eq '^DATABASE_URL=mysql://.+$' .env || fail "MySQL 地址不匹配"
chmod 600 .env
proxy=$(service_ids proxy)
server=$(service_ids server)
[[ "$proxy" != *$'\n'* && "$server" != *$'\n'* ]] || fail "服务实例不唯一"
finish() {
    if [[ -n "$proxy" ]]; then docker rm "$proxy" >/dev/null; fi
    if [[ -f deploy/Caddyfile ]]; then mv deploy/Caddyfile "$snapshot/Caddyfile"; fi
    test -n "$(acme ps -q --status running renewal)" || fail "证书续期服务异常"
    touch .migrated-090
    echo "Caddy 容器已移除，证书续期演练通过"
}
if [[ -f .migrated-090 ]]; then
    [[ -z "$proxy" ]] || fail "存在意外的代理实例"
    docker compose exec -T server server healthcheck
    PYTHONPATH=. python3 deploy/probe.py local 0.9.0
    acme up -d renewal
    exit 0
fi
[[ -n "$server" ]] || fail "找不到待升级的服务"
if [[ -n "$proxy" ]]; then
    [[ $(docker inspect -f '{{.Config.Image}}' "$proxy") == caddy:* ]] || fail "旧代理类型不匹配"
fi
if [[ -f .native-snapshot ]]; then
    snapshot=$(cat .native-snapshot)
    [[ $snapshot =~ ^backups/native\.[a-zA-Z0-9]+$ && -s "$snapshot/mysql.sql.gz" ]] || fail "找不到先前的备份"
    acme up -d renewal
    bash deploy/rollout.sh "$image" v0.9.0
    finish
    exit 0
fi
for port in 12306 12345; do
    used=$(ss -H -lnt "sport = :$port")
    [[ -z "$used" ]] || fail "端口 $port 已占用"
done
docker image inspect "$image" >/dev/null || fail "缺少已验证的服务镜像"
mkdir -p backups tls
chmod 700 backups
snapshot=$(mktemp -d backups/native.XXXXXXXX)
cp .env "$snapshot/old.env"
# 停止代理后，证书申请或备份失败时恢复原服务。迁移开始后禁止自动回滚数据库。
stage=before
restore() {
    if [[ $stage == before ]]; then
        echo "::warning::迁移尚未开始，恢复旧配置与服务"
        cp "$snapshot/old.env" .env
        acme stop renewal || true
        docker start "$server" >/dev/null || true
        if [[ -n "$proxy" ]]; then docker start "$proxy" >/dev/null || true; fi
    fi
}
trap restore EXIT
if [[ -n "$proxy" ]]; then docker stop "$proxy" >/dev/null; fi
docker stop -t 45 "$server" >/dev/null
python3 deploy/backup.py "$snapshot"
echo "申请或检查 TLS 证书"
acme run --rm --no-deps --service-ports -T renewal issue || fail "证书签发失败，请核对 DNS 和 TCP 80"
acme run --rm --no-deps --service-ports -T renewal verify || fail "证书续期演练失败"
acme up -d renewal
tmp=$(mktemp .env.XXXXXXXX)
grep -Ev '^(ADMIN_PATH|ADMIN_ALLOW|ADMIN_GUARD_PATH|PORT|GAME_HOST|SWORDMAN_BIND|SWORDMAN_ADMIN_PORT|SWORDMAN_TLS_CERT|SWORDMAN_TLS_KEY)=' .env > "$tmp"
cat >> "$tmp" <<'CONFIG'
SWORDMAN_BIND=0.0.0.0:12306
SWORDMAN_ADMIN_PORT=12345
SWORDMAN_TLS_CERT=/run/swordman/tls/fullchain.pem
SWORDMAN_TLS_KEY=/run/swordman/tls/privkey.pem
CONFIG
mv "$tmp" .env
bash deploy/rollout.sh "$image" v0.9.0 check
echo "$snapshot" > .native-snapshot
stage=migrate
bash deploy/rollout.sh "$image" v0.9.0 ready
finish

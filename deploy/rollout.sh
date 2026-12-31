#!/usr/bin/env bash
set -euo pipefail
umask 077
image=${1:?image}
tag=${2:?tag}
fail() { echo "::error::$*" >&2; exit 1; }
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || fail "版本号不合法"
cd "$(dirname "$0")/.."
[[ -r .env ]] || fail "部署配置不可读"
chmod 600 .env
grep -Eq '^DATABASE_URL=mysql://.+$' .env || fail "MySQL 地址未配置"
for expected in SWORDMAN_BIND=0.0.0.0:12306 SWORDMAN_ADMIN_PORT=12345 \
    SWORDMAN_TLS_CERT=/run/swordman/tls/fullchain.pem SWORDMAN_TLS_KEY=/run/swordman/tls/privkey.pem; do
    grep -Fxq "$expected" .env || fail "配置缺失或不符 ${expected%%=*}"
done
export SERVER_IMAGE="$image"
if [[ ${3:-} != ready ]]; then
    if [[ ${3:-} != check ]]; then docker image inspect "$image" >/dev/null || fail "拉取镜像失败，保留原服"; fi
    docker compose run -T --rm --no-deps --entrypoint /bin/sh server -ec \
      'test -s "$SWORDMAN_TLS_CERT" && test -r "$SWORDMAN_TLS_CERT" && test -s "$SWORDMAN_TLS_KEY" && test -r "$SWORDMAN_TLS_KEY"' \
      || fail "服务账号无法读取证书或私钥"
    openssl x509 -in <(docker compose run -T --rm --no-deps --entrypoint cat server /run/swordman/tls/fullchain.pem) \
        -noout -checkend 3600 || fail "证书无效或即将到期"
    if [[ ${3:-} == check ]]; then exit 0; fi
fi
tmp_env=$(mktemp .env.XXXXXX)
grep -Ev '^(SERVER_IMAGE|ADMIN_PATH|ADMIN_ALLOW|ADMIN_GUARD_PATH)=' .env > "$tmp_env"
printf 'SERVER_IMAGE=%s\n' "$image" >> "$tmp_env"
docker compose stop server
mv "$tmp_env" .env
docker compose up -d --no-deps --no-build --pull never server
for _ in $(seq 1 45); do
    if docker compose exec -T server server healthcheck >/dev/null 2>&1; then
        [[ $(ss -H -lnt 'sport = :12345' | awk '{print $4}') == 127.0.0.1:12345 ]] || fail "管理监听地址不符"
        [[ $(ss -H -lnt 'sport = :12306' | awk '{print $4}') == 0.0.0.0:12306 ]] || fail "玩家监听地址不符"
        PYTHONPATH=. python3 deploy/probe.py local "${tag#v}" || fail "本机协议验收失败"
        echo "服务健康，TLS 与管理端口验证通过"
        exit 0
    fi
    sleep 1
done
fail "服务健康检查超时。请在主机核对迁移与服务日志"

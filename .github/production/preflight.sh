#!/usr/bin/env bash
# 通过 SSH 标准输入执行。只读取部署前置条件，不加载 .env、不连接数据库。
set -eu
export LC_ALL=C
cd -- "$1" || exit 1

check() {
    local key=$1
    shift
    if "$@"; then
        printf '%s=ok\n' "$key"
    else
        printf '%s=missing_or_mismatch\n' "$key"
    fi
}

# 与 deploy/rollout.sh 的检查保持一致。只报告匹配结果，不输出任何配置值。
check ENV_READABLE test -r .env
check DATABASE_URL grep -Eq '^DATABASE_URL=mysql://.+$' .env
check SWORDMAN_BIND grep -Fxq 'SWORDMAN_BIND=0.0.0.0:12306' .env
check SWORDMAN_ADMIN_PORT grep -Fxq 'SWORDMAN_ADMIN_PORT=12345' .env
check SWORDMAN_TLS_CERT grep -Fxq 'SWORDMAN_TLS_CERT=/run/swordman/tls/fullchain.pem' .env
check SWORDMAN_TLS_KEY grep -Fxq 'SWORDMAN_TLS_KEY=/run/swordman/tls/privkey.pem' .env
check TLS_CHAIN_FILE test -f tls/fullchain.pem
check TLS_KEY_FILE test -f tls/privkey.pem

# 不提权，不新建容器。SSH 账号可读不代表容器内的服务用户可读。
if [[ $(id -u) == 65532 && $(id -g) == 65532 ]]; then
    if [[ -r tls/fullchain.pem && -r tls/privkey.pem ]]; then
        echo TLS_SERVICE_READ=ok
    else
        echo TLS_SERVICE_READ=missing_or_mismatch
    fi
else
    echo TLS_SERVICE_READ=unverified
fi
echo MYSQL_BACKUP=unverified

if sockets=$(ss -H -lnt 'sport = :443'); then
    if [[ -n $sockets ]]; then echo PORT_443=occupied; else echo PORT_443=free; fi
else
    echo PORT_443=unverified
fi

# 仅查看该 Compose 项目的运行状态，不读取容器环境变量或日志。
state() {
    local key=$1 service=$2 ids
    shift 2
    if ids=$(docker ps -q --filter "label=com.docker.compose.project.working_dir=$PWD" \
            --filter "label=com.docker.compose.service=$service" "$@"); then
        if [[ -n $ids ]]; then printf '%s=yes\n' "$key"; else printf '%s=no\n' "$key"; fi
    else
        printf '%s=unverified\n' "$key"
    fi
}
state SERVER_RUNNING server
state SERVER_HEALTHY server --filter health=healthy
state LEGACY_PROXY_443 proxy --filter publish=443

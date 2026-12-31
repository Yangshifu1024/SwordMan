#!/usr/bin/env bash
set -euo pipefail
declare -A results=()
while IFS='=' read -r name status; do
    [[ "$name" =~ ^[A-Z_0-9]+$ ]] || continue
    case "$status" in
        ok|missing_or_mismatch|unverified|occupied|free|yes|no) results[$name]=$status ;;
    esac
done
echo '### 生产只读预检'
echo '仅列匹配结果。未核实的项目不能视为已通过。'
echo
echo '| 检查项 | 结果 |'
echo '| --- | --- |'
for key in ENV_READABLE DATABASE_URL SWORDMAN_BIND SWORDMAN_ADMIN_PORT SWORDMAN_TLS_CERT SWORDMAN_TLS_KEY \
           TLS_CHAIN_FILE TLS_KEY_FILE TLS_SERVICE_READ MYSQL_BACKUP PORT_443 \
           SERVER_RUNNING SERVER_HEALTHY LEGACY_PROXY_443; do
    printf '| %s | %s |\n' "$key" "${results[$key]:-unverified}"
done

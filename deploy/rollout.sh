#!/usr/bin/env bash
# Usage: deploy/rollout.sh <server-image> <version-tag>
set -euo pipefail
umask 077

image=${1:?Specify the target server image}
tag=${2:?Specify the release version tag}
if [[ ! "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+([-+][[:alnum:].+-]+)?$ ]]; then
  echo "Invalid version tag: $tag" >&2
  exit 1
fi

cd "$(dirname "$0")/.."
chmod 600 .env
grep -Eq '^DATABASE_URL=mysql://.+$' .env
grep -Fxq 'SWORDMAN_BIND=0.0.0.0:443' .env
grep -Fxq 'SWORDMAN_TLS_CERT=/run/swordman/tls/fullchain.pem' .env
grep -Fxq 'SWORDMAN_TLS_KEY=/run/swordman/tls/privkey.pem' .env
export SERVER_IMAGE="$image"
docker compose pull server
# 使用发布镜像的运行身份验证证书，失败时保留原服。
docker compose run --rm --no-deps --entrypoint /bin/sh server -ec \
  'test -r "$SWORDMAN_TLS_CERT" && test -r "$SWORDMAN_TLS_KEY"'
docker compose stop server
tmp_env=$(mktemp .env.XXXXXX)
grep -Ev '^(SERVER_IMAGE|ADMIN_PATH|ADMIN_ALLOW|ADMIN_GUARD_PATH)=' .env > "$tmp_env"
printf 'SERVER_IMAGE=%s\n' "$image" >> "$tmp_env"
mv "$tmp_env" .env
docker compose up -d --no-build --remove-orphans server

echo "Waiting for server healthcheck..."
healthy=false
for _ in $(seq 1 30); do
  if docker compose exec -T server /usr/local/bin/server healthcheck >/dev/null 2>&1; then
    healthy=true
    break
  fi
  sleep 1
done
if [[ "$healthy" != true ]]; then
  echo "Server failed healthcheck after rollout:" >&2
  docker compose ps >&2 || true
  docker compose logs --tail=80 server >&2 || true
  exit 1
fi

docker compose ps
echo "Rollout of $image ($tag) succeeded."

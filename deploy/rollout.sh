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
safe_tag=${tag//[^A-Za-z0-9._+-]/_}

cd "$(dirname "$0")/.."

if [[ ! -f .env ]]; then
  echo "Missing $PWD/.env; create it with POSTGRES_PASSWORD and GAME_HOST first." >&2
  exit 1
fi
chmod 600 .env
if ! grep -Eq '^POSTGRES_PASSWORD=.+$' .env || ! grep -Eq '^GAME_HOST=.+$' .env; then
  echo "$PWD/.env must define non-empty POSTGRES_PASSWORD and GAME_HOST." >&2
  exit 1
fi

tmp_env=""
dump_tmp=""
cleanup() {
  if [[ -n "$tmp_env" ]]; then rm -f "$tmp_env"; fi
  if [[ -n "$dump_tmp" ]]; then rm -f "$dump_tmp"; fi
}
trap cleanup EXIT

echo "Pulling images for $image while current server stays online..."
SERVER_IMAGE="$image" docker compose --profile production pull

echo "Ensuring PostgreSQL is running and healthy..."
SERVER_IMAGE="$image" docker compose --profile production up -d --no-build db
db_ready=false
for _ in $(seq 1 30); do
  if SERVER_IMAGE="$image" docker compose --profile production exec -T db pg_isready -U swordman -d swordman >/dev/null 2>&1; then
    db_ready=true
    break
  fi
  sleep 1
done
if [[ "$db_ready" != true ]]; then
  echo "PostgreSQL did not become healthy in time." >&2
  exit 1
fi

echo "Gracefully stopping server (SIGTERM checkpoint drain and lease release)..."
SERVER_IMAGE="$image" docker compose --profile production stop server >/dev/null 2>&1 || true

initialized=$(SERVER_IMAGE="$image" docker compose --profile production exec -T db \
  psql -U swordman -d swordman -tAc "SELECT to_regclass('public.accounts') IS NOT NULL" | tr -d '[:space:]')
if [[ "$initialized" == "t" ]]; then
  mkdir -p backups
  chmod 700 backups
  dump_file="backups/before-${safe_tag}-$(date -u +%Y%m%dT%H%M%SZ).dump"
  dump_tmp="${dump_file}.tmp"
  echo "Backing up PostgreSQL to $dump_file before migration..."
  SERVER_IMAGE="$image" docker compose --profile production exec -T db \
    pg_dump -U swordman -Fc swordman > "$dump_tmp"
  if [[ ! -s "$dump_tmp" ]]; then
    echo "Backup file is empty; aborting rollout before starting new server." >&2
    exit 1
  fi
  chmod 600 "$dump_tmp"
  mv "$dump_tmp" "$dump_file"
  dump_tmp=""
else
  echo "Fresh database detected; skipping pre-migration backup."
fi

tmp_env=$(mktemp .env.XXXXXX)
grep -Ev '^SERVER_IMAGE=' .env > "$tmp_env" || true
printf 'SERVER_IMAGE=%s\n' "$image" >> "$tmp_env"
chmod 600 "$tmp_env"
mv "$tmp_env" .env
tmp_env=""

echo "Starting updated stack..."
docker compose --profile production up -d --no-build --remove-orphans

echo "Reloading Caddy configuration..."
docker compose --profile production exec -T proxy caddy reload --config /etc/caddy/Caddyfile >/dev/null 2>&1 || true

echo "Waiting for server healthcheck..."
healthy=false
for _ in $(seq 1 30); do
  if docker compose --profile production exec -T server /usr/local/bin/server healthcheck >/dev/null 2>&1; then
    healthy=true
    break
  fi
  sleep 1
done
if [[ "$healthy" != true ]]; then
  echo "Server failed healthcheck after rollout:" >&2
  docker compose --profile production ps >&2 || true
  docker compose --profile production logs --tail=80 server >&2 || true
  exit 1
fi

docker compose --profile production ps
echo "Rollout of $image ($tag) succeeded."

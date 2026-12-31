#!/usr/bin/env bash
# GitHub 受保护的 production 环境。仅允许固定迁移任务或正式版本部署。
set -euo pipefail
umask 077
[[ "$DEPLOY_HOST" =~ ^[A-Za-z0-9][A-Za-z0-9._:-]*$ ]]
[[ "$DEPLOY_PORT" =~ ^[1-9][0-9]{0,4}$ ]] && (( DEPLOY_PORT <= 65535 )) || exit 1
[[ "$DEPLOY_USER" =~ ^[a-z_][a-z0-9_-]{0,31}$ ]]
[[ "$DEPLOY_PATH" =~ ^/[A-Za-z0-9._/-]+$ && "$DEPLOY_PATH" != *..* ]]
[[ -n "$DEPLOY_SSH_KEY" && -n "$DEPLOY_KNOWN_HOSTS" ]]
[[ $(gh api "repos/$GITHUB_REPOSITORY/commits/refs/tags/$GITHUB_REF_NAME" --jq .sha) == "$GITHUB_SHA" ]]
repo="ghcr.io/${GITHUB_REPOSITORY,,}/server"
if [[ $GITHUB_REF_NAME == v0.9.0-ops.1 && $GITHUB_EVENT_NAME == workflow_dispatch ]]; then
    [[ $(gh api "repos/$GITHUB_REPOSITORY/commits/main" --jq .sha) == "$GITHUB_SHA" ]]
    image="$repo@sha256:7b7d210683d40c94658a06584d76b940bccd2ad5b9fc42192ef758a06acd372c"
    version=0.9.0
    migrate=true
else
    [[ "$GITHUB_REF_NAME" != v0.9.1 ]]
    [[ "$GITHUB_REF_NAME" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ && $GITHUB_EVENT_NAME == push ]]
    image="$repo:$GITHUB_REF_NAME"
    version=${GITHUB_REF_NAME#v}
    migrate=false
fi
scratch=$(mktemp -d "$RUNNER_TEMP/ssh.XXXXXXXX")
trap 'rm -f -- "$scratch/id" "$scratch/hosts"; rmdir "$scratch"' EXIT
printf '%s\n' "$DEPLOY_SSH_KEY" > "$scratch/id"
printf '%s\n' "$DEPLOY_KNOWN_HOSTS" > "$scratch/hosts"
unset DEPLOY_SSH_KEY DEPLOY_KNOWN_HOSTS
opts=(-i "$scratch/id" -p "$DEPLOY_PORT" -o IdentitiesOnly=yes -o StrictHostKeyChecking=yes
      -o BatchMode=yes -o "UserKnownHostsFile=$scratch/hosts" -o ConnectTimeout=15
      -o ServerAliveInterval=30 -o ForwardAgent=no)
target="$DEPLOY_USER@$DEPLOY_HOST"
remote() { ssh -T "${opts[@]}" "$target" "cd '$DEPLOY_PATH' && $1"; }
# 临时 Docker 配置不影响主机上已有的凭据。
printf '%s\n' "$GH_TOKEN" | remote "set -eu; export DOCKER_CONFIG=\$(mktemp -d)
trap 'rm -f -- \"\$DOCKER_CONFIG/config.json\"; rmdir \"\$DOCKER_CONFIG\" || true' EXIT
docker login ghcr.io -u '$GITHUB_ACTOR' --password-stdin >/dev/null
docker pull '$image'"
if $migrate; then
    certbot=$(docker compose -f deploy/acme.yaml config --images)
    [[ $certbot =~ ^certbot/certbot@sha256:[a-f0-9]{64}$ ]]
    for dep in "$certbot" mysql:8.0; do
        if ! remote "docker image inspect '$dep' >/dev/null 2>&1 || timeout 120 docker pull '$dep'"; then
            docker pull "$dep"
            alias=$dep
            if [[ $dep == "$certbot" ]]; then
                alias=swordman-certbot:413b8d8eecba
                docker tag "$dep" "$alias"
                sed -i "s|$dep|$alias|" deploy/acme.yaml
            fi
            docker save "$alias" | gzip -1 | remote 'docker load'
        fi
    done
fi
files=(compose.yaml deploy/rollout.sh deploy/probe.py)
if $migrate; then files+=(deploy/{migrate.sh,certbot.sh,acme.yaml,backup.py}); fi
tar -cf - "${files[@]}" \
    -C tools swordman_tcp.py | remote 'tar -xf -'
if $migrate; then
    remote "bash deploy/migrate.sh '$image'"
else
    remote "bash deploy/rollout.sh '$image' '$GITHUB_REF_NAME'"
fi
PYTHONPATH=tools python3 deploy/probe.py public "$version"

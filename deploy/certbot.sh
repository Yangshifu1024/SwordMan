#!/bin/sh
# 在 Certbot 容器内运行。仅将当前证书与私钥提供给服务账号。
set -eu
umask 077
publish() {
    src="/etc/letsencrypt/live/$GAME_HOST"
    test -s "$src/fullchain.pem" && test -s "$src/privkey.pem" || exit 1
    for file in fullchain.pem privkey.pem; do
        cp -L "$src/$file" "/export/.$file.new"
        chown 65532:65532 "/export/.$file.new"
        chmod 400 "/export/.$file.new"
        mv -f "/export/.$file.new" "/export/$file"
    done
    chown 65532:65532 /export
    chmod 700 /export
}
case "$1" in
    issue)
        certbot certonly --non-interactive --standalone --agree-tos \
          --register-unsafely-without-email --keep-until-expiring \
          --cert-name "$GAME_HOST" -d "$GAME_HOST"
        publish ;;
    verify)
        certbot renew --non-interactive --no-random-sleep-on-renew --dry-run --cert-name "$GAME_HOST" ;;
    loop)
        while :; do
            if certbot renew --non-interactive --cert-name "$GAME_HOST"; then
                publish
                sleep 43200
            else
                echo '证书续期失败，保留旧证书，一小时后重试' >&2
                sleep 3600
            fi
        done ;;
    *) exit 2 ;;
esac

#!/usr/bin/env bash
# Linux, disposable local MySQL cluster only. Run from the repository root.
set -euo pipefail
: "${MYSQL_TCP_PORT:?set MYSQL_TCP_PORT to the disposable MySQL port}"
: "${MYSQL_USER:?set MYSQL_USER for the disposable MySQL cluster}"
[[ $MYSQL_USER =~ ^[a-zA-Z0-9_]+$ && $MYSQL_TCP_PORT =~ ^[0-9]+$ ]]
[[ ${MYSQL_PWD:-} =~ ^[a-zA-Z0-9_]+$ ]] || { echo "set MYSQL_PWD to an alphanumeric test password"; exit 1; }
mysql_local() {
    mysql --no-defaults --protocol=TCP --host=127.0.0.1 --port="$MYSQL_TCP_PORT" --user="$MYSQL_USER" "$@"
}
export MYSQL_HOST=127.0.0.1 SWORDMAN_UMBRELLA=1
school=${1:-umbrella}
[[ $school == umbrella || $school == embroiderer ]]
if [[ $school == embroiderer ]]; then export SWORDMAN_EMBROIDERER=1; fi
root="$PWD/target/$school-soak"
mkdir -p "$root"
out=$(mktemp -d "$root/run.XXXXXXXX")
echo "$out"
mkdir "$out/src"
cp -R Cargo.toml Cargo.lock crates apps "$out/src/"
boss="$out/src/crates/simulation/src/authority/challenges.rs"
[[ $(grep -c '180_000,' "$boss") == 1 ]]
sed -i 's/180_000,/18_000_000,/' "$boss"
# Keep the long-lived boss out of every normal build, including target/release.
(cd "$out/src" && cargo build --workspace --exclude client --locked --release --target-dir "$root/build")

trial() (
    scene=$1 count=$2 label="$1$2_$3"
    args=()
    if [[ $school == embroiderer && $count == 100 ]]; then args+=(--synchronized); fi
    if [[ $scene == raid ]]; then
        while (( $(date +%s) % 900 > 560 )); do sleep 2; done
    elif [[ $school == umbrella && $count == 100 ]]; then
        args+=(--synchronized)
    elif [[ $scene == field && $count == 50 ]]; then
        if [[ $school == embroiderer ]]; then
            args+=(--archers 25 --umbrellas 25)
        else
            args+=(--archers 50)
        fi
    fi
    db="soak_${BASHPID}_${label}_test"
    mysql_local -e "CREATE DATABASE $db CHARACTER SET utf8mb4"
    export DATABASE_URL="mysql://$MYSQL_USER:$MYSQL_PWD@127.0.0.1:$MYSQL_TCP_PORT/$db?ssl-mode=DISABLED"
    export SWORDMAN_BIND=127.0.0.1:18110
    "$root/build/release/server" >"$out/$label.host" 2>&1 &
    server=$!
    trap 'kill -TERM "$server" 2>/dev/null || true; wait "$server" || true; mysql_local -e "DROP DATABASE $db"' EXIT
    sleep 1
    kill -0 "$server"
    (
        while [[ -e /proc/$server/stat ]]; do
            awk -v name="$label" -v hz="$(getconf CLK_TCK)" -v pages="$(getconf PAGESIZE)" \
                '{print name,$1,systime(),$24*pages/1024,($14+$15)/hz}' "/proc/$server/stat"
            sleep 2
        done
    ) >>"$out/resources.log" &
    monitor=$!
    if [[ ${SWORDMAN_KEEP_STREAMS:-0} == 1 ]]; then
        export SWORDMAN_RECORD_STREAM="$out/$label.stream"
    fi
    python3 -u tools/test-scale.py 18110 300 100 --scenario "$scene" "--${school}s" "$count" \
        --fixture-db "$db" "${args[@]}" >"$out/$label.run" 2>&1
    kill "$monitor" || true
    grep '100 acks' "$out/$label.run"
)
# 每档轮换三个场景，首领战间隔至少 15 分钟，避免连续等待刷新。
for run in 1 2 3; do
    for count in 0 20 50 100; do
        for scene in raid field crowd; do
            echo "$(date -u +%FT%TZ) $scene${count}_$run"
            trial "$scene" "$count" "$run"
        done
    done
done
python3 tools/umbrella-results.py "$out" "$school"

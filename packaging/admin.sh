#!/usr/bin/env bash
# 构建目录单独创建，仅复制程序本身。官网和玩家更新源不收录管理端。
set -euo pipefail
export PATH="$HOME/.dotnet/tools:$PATH"
tag=${ADMIN_TAG:-$GITHUB_REF_NAME}
mkdir -p target/dist
stage=$(mktemp -d target/admin.XXXXXXXX)
flags=()
case "$RUNNER_OS" in
  Windows) exe=swordman-admin.exe; icon=packaging/windows/SwordMan.ico; channel=win-x64; suffix=windows-x86_64-setup.exe ;;
  Linux) flags=(--categories "Utility;"); exe=swordman-admin; icon=packaging/linux/swordman.png; channel=linux-x64; suffix=linux-x86_64.AppImage ;;
  *) exit 2 ;;
esac
mkdir "$stage/bin"
cp "target/release/$exe" "$stage/bin/"
vpk pack --packId SwordManAdmin --packVersion "${tag#v}" --packDir "$stage/bin" \
  --mainExe "$exe" --channel "$channel" --outputDir "$stage/out" --packTitle "SwordMan Admin" --icon "$icon" "${flags[@]}"
shopt -s nullglob
assets=("$stage"/out/*Setup.exe "$stage"/out/*.AppImage)
[[ ${#assets[@]} == 1 ]]
cp "${assets[0]}" "target/dist/SwordManAdmin-$tag-$suffix"

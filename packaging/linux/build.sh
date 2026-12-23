#!/bin/bash
set -euo pipefail

root=$(mktemp -d)
trap 'rm -rf "$root"' EXIT
chmod 755 "$root"
mkdir -p "$root/DEBIAN" "$root/usr/bin" "$root/usr/share/applications" \
  "$root/usr/share/icons/hicolor/512x512/apps"
install -m 755 target/release/swordman "$root/usr/bin/swordman"
install -m 644 packaging/linux/swordman.desktop "$root/usr/share/applications/"
install -m 644 packaging/linux/swordman.png "$root/usr/share/icons/hicolor/512x512/apps/"

cat > "$root/DEBIAN/control" <<CONTROL
Package: swordman
Version: $PACKAGE_VERSION-${GITHUB_RUN_NUMBER:-1}
Section: games
Priority: optional
Architecture: amd64
Maintainer: SwordMan <Yangshifu1024@users.noreply.github.com>
Homepage: https://github.com/Yangshifu1024/SwordMan
Depends: libc6 (>= 2.39), libgcc-s1, libasound2t64, libudev1, libx11-6, libxkbcommon-x11-0, libwayland-client0, libxcursor1, libxi6, libxrandr2, libvulkan1, fonts-noto-cjk
Description: SwordMan, a 2.5D wuxia action game
CONTROL

dpkg-deb --root-owner-group --build "$root" "$1"

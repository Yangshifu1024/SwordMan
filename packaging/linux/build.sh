#!/bin/bash
set -euo pipefail
umask 022

output=${1:?Specify a .deb or .rpm output path}
release=${GITHUB_RUN_NUMBER:-1}
if [[ ! "${PACKAGE_VERSION:-}" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ || ! "$release" =~ ^[0-9]+$ ]]; then
  echo 'Expected a numeric PACKAGE_VERSION (e.g. 0.2.0) and GITHUB_RUN_NUMBER.' >&2
  exit 1
fi
if [[ "$output" != *.deb && "$output" != *.rpm ]]; then
  echo 'Expected a .deb or .rpm output path.' >&2
  exit 1
fi
if ! LC_ALL=C readelf -h target/release/swordman | grep -Eq 'Machine: +Advanced Micro Devices X86-64$'; then
  echo 'Expected an x86_64 Linux executable at target/release/swordman.' >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
root="$work/SOURCES"
mkdir -p "$root/usr/bin" "$root/usr/share/applications" \
  "$root/usr/share/icons/hicolor/512x512/apps"
install -m 755 target/release/swordman "$root/usr/bin/swordman"
install -m 644 packaging/linux/swordman.desktop "$root/usr/share/applications/"
install -m 644 packaging/linux/swordman.png "$root/usr/share/icons/hicolor/512x512/apps/"

if [[ "$output" == *.deb ]]; then
  mkdir "$root/DEBIAN"
  cat > "$root/DEBIAN/control" <<CONTROL
Package: swordman
Version: $PACKAGE_VERSION-$release
Section: games
Priority: optional
Architecture: amd64
Maintainer: SwordMan <Yangshifu1024@users.noreply.github.com>
Homepage: https://github.com/Yangshifu1024/SwordMan
Depends: libc6 (>= 2.39), libgcc-s1, libasound2t64, libudev1, libx11-6, libx11-xcb1, libxkbcommon-x11-0, libwayland-client0, libxcursor1, libxi6, libxrandr2, libvulkan1, fonts-noto-cjk
Description: SwordMan, a 2.5D wuxia action game
CONTROL

  package="$work/swordman.deb"
  dpkg-deb --root-owner-group --build "$root" "$package"
  dpkg-deb --extract "$package" "$work/extracted"
else
  rpmbuild -bb --target x86_64 --define "_topdir $work" \
    --define "swordman_version $PACKAGE_VERSION" --define "swordman_release $release" \
    packaging/linux/swordman.spec
  package="$work/RPMS/x86_64/swordman-$PACKAGE_VERSION-$release.x86_64.rpm"
  rpm --checksig "$package"
  mkdir "$work/extracted"
  rpm2cpio "$package" | (cd "$work/extracted" && cpio --quiet -idm --no-absolute-filenames)
fi

# Both formats must preserve the original executable, desktop entry and icon.
test -x "$work/extracted/usr/bin/swordman"
diff -r "$root/usr" "$work/extracted/usr"
mv "$package" "$output"

#!/bin/bash
set -euo pipefail
umask 022

output=${1:?Specify a .AppImage output path}
channel=${VELOPACK_CHANNEL:-linux-x64}
version=${PACK_VERSION:-${PACKAGE_VERSION:-}}
velopack_dir=${VELOPACK_DIR:-target/velopack}

if [[ ! "$version" =~ ^[0-9]+\.[0-9]+\.[0-9]+(-[0-9A-Za-z.+-]+)?$ ]]; then
  echo 'Expected a SemVer PACK_VERSION or PACKAGE_VERSION (e.g. 0.8.0 or 0.9.0-rc.1).' >&2
  exit 1
fi
if [[ "$output" != *.AppImage ]]; then
  echo 'Expected an .AppImage output path.' >&2
  exit 1
fi
if ! LC_ALL=C readelf -h target/release/swordman | grep -Eq 'Machine: +Advanced Micro Devices X86-64$'; then
  echo 'Expected an x86_64 Linux executable at target/release/swordman.' >&2
  exit 1
fi
if ! command -v vpk >/dev/null 2>&1; then
  echo 'Missing vpk CLI. Install with: dotnet tool install -g vpk --version 1.2.161' >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
pack_dir="$work/app"
mkdir -p "$pack_dir" "$velopack_dir" "$(dirname "$output")"
install -m 755 target/release/swordman "$pack_dir/swordman"

# Remove any previously downloaded AppImage so the single-output assertion below
# only inspects the newly built package while keeping prior nupkgs for deltas.
rm -f "$velopack_dir"/*.AppImage

# Do not bundle CJK fonts into the AppImage; the client resolves system fonts
# dynamically (including fc-match zh-cn fallback) to keep package size small.
vpk pack \
  --packId SwordMan \
  --packVersion "$version" \
  --packDir "$pack_dir" \
  --mainExe swordman \
  --channel "$channel" \
  --outputDir "$velopack_dir" \
  --packTitle "SwordMan" \
  --icon packaging/linux/swordman.png \
  --categories "Game;"

shopt -s nullglob
appimages=("$velopack_dir"/*.AppImage)
if (( ${#appimages[@]} != 1 )); then
  echo "Expected one generated AppImage in $velopack_dir, found ${#appimages[@]}" >&2
  exit 1
fi
install -m 755 "${appimages[0]}" "$output"
if [[ "${appimages[0]}" != "$output" ]]; then
  rm -f "${appimages[0]}"
fi

#!/bin/bash
set -euo pipefail

app_only=0
if [[ "${1:-}" == "--app-only" ]]; then
  app_only=1
  shift
fi

target_path=${1:?Specify the output DMG path (or .app path with --app-only)}
identity=${2:-}
if [[ $app_only -eq 0 && -n "${GITHUB_ACTIONS:-}" && -z "$identity" ]]; then
  echo 'A Developer ID Application signing identity is required on GitHub Actions.' >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
stage="$work/volume"
name=SwordMan
exe=swordman
bundle=com.github.yangshifu1024.swordman
category=action-games
icon=assets/icon.png
if [[ "${ADMIN_BUILD:-}" == 1 ]]; then
  name="SwordMan Admin"
  exe=swordman-admin
  bundle=$bundle.admin
  category=utilities
  icon=apps/admin/assets/admin.png
fi
app="$stage/$name.app"
icons="$work/SwordMan.iconset"
mkdir -p "$icons" "$app/Contents/MacOS" "$app/Contents/Resources"
install -m 755 "target/release/$exe" "$app/Contents/MacOS/$exe"

for size in 16 32 128 256 512; do
  sips -Z "$size" "$icon" --out "$icons/icon_${size}x${size}.png" >/dev/null
  sips -Z "$((size * 2))" "$icon" --out "$icons/icon_${size}x${size}@2x.png" >/dev/null
done
iconutil -c icns "$icons" -o "$app/Contents/Resources/SwordMan.icns"

plist="$app/Contents/Info.plist"
plutil -create xml1 "$plist"
plutil -insert CFBundleIdentifier -string "$bundle" "$plist"
plutil -insert CFBundleName -string "$name" "$plist"
plutil -insert CFBundlePackageType -string APPL "$plist"
plutil -insert CFBundleExecutable -string "$exe" "$plist"
plutil -insert CFBundleIconFile -string SwordMan.icns "$plist"
plutil -insert CFBundleShortVersionString -string "${PACKAGE_VERSION:?Specify PACKAGE_VERSION}" "$plist"
plutil -insert CFBundleVersion -string "${GITHUB_RUN_NUMBER:-1}" "$plist"
plutil -insert LSApplicationCategoryType -string "public.app-category.$category" "$plist"
plutil -lint "$plist"

binary="$app/Contents/MacOS/$exe"
lipo "$binary" -verify_arch arm64

if [[ $app_only -eq 1 ]]; then
  rm -rf "$target_path"
  mkdir -p "$(dirname "$target_path")"
  mv "$app" "$target_path"
  exit 0
fi

if [[ -n "$identity" ]]; then
  codesign --force --sign "$identity" --options runtime --timestamp "$app"
else
  codesign --force --sign - --timestamp=none "$app"
fi
codesign --verify --strict "$app"
ln -s /Applications "$stage/Applications"

image="$work/SwordMan.dmg"
if diskutil image create from --help >/dev/null 2>&1; then
  diskutil image create from --format UDZO --volumeName "$name" "$stage" "$image"
else
  # Older macOS runners only provide hdiutil for image creation.
  hdiutil create -volname "$name" -srcfolder "$stage" -fs HFS+ -format UDZO "$image"
fi
if [[ -n "$identity" ]]; then
  codesign --sign "$identity" --timestamp --identifier "$bundle.dmg" "$image"
  codesign --verify --strict "$image"
fi
hdiutil verify "$image"
mv "$image" "$target_path"

#!/bin/bash
# GitHub-hosted macOS runner. Secrets are scoped to this one step.
set +x
set -euo pipefail
umask 077

for name in MACOS_CERTIFICATE_P12_BASE64 MACOS_CERTIFICATE_PASSWORD APPLE_ID \
            APPLE_TEAM_ID APPLE_APP_SPECIFIC_PASSWORD PACKAGE_VERSION; do
  if [[ -z "${!name:-}" ]]; then
    echo "::error::Missing $name in macos-release"
    exit 1
  fi
done
if [[ ! "$APPLE_TEAM_ID" =~ ^[A-Z0-9]{10}$ ]]; then
  echo '::error::Check the 10-character APPLE_TEAM_ID'
  exit 1
fi

pack_version=${PACK_VERSION:-$PACKAGE_VERSION}
channel=${VELOPACK_CHANNEL:-osx-arm64}
velopack_dir=${VELOPACK_DIR:-target/velopack}
dist_dir=${DIST_DIR:-target/dist}
mkdir -p "$velopack_dir" "$dist_dir"

existing=$(security list-keychains -d user)
search=()
while IFS= read -r path; do
  if [[ -n "$path" ]]; then search+=("$path"); fi
done < <(sed -E 's/^[[:space:]]*"//;s/"$//' <<< "$existing")

work=$(mktemp -d "${RUNNER_TEMP:?}/swordman.XXXXXXXX")
keychain="$work/signing.keychain-db"
cleanup() {
  if (( ${#search[@]} )); then security list-keychains -d user -s "${search[@]}" || true; fi
  security delete-keychain "$keychain" >/dev/null 2>&1 || true
  rm -r "$work"
}
trap cleanup EXIT

keychain_password=$(openssl rand -hex 32)
security create-keychain -p "$keychain_password" "$keychain"
# Bash 3.2 with nounset also treats an empty array as an unset variable.
security list-keychains -d user -s "$keychain" ${search[@]+"${search[@]}"}
security set-keychain-settings -lut 21600 "$keychain"
security unlock-keychain -p "$keychain_password" "$keychain"
printf '%s' "$MACOS_CERTIFICATE_P12_BASE64" | base64 -D > "$work/identity.p12"
security import "$work/identity.p12" -k "$keychain" -f pkcs12 \
  -P "$MACOS_CERTIFICATE_PASSWORD" -T /usr/bin/codesign
unset MACOS_CERTIFICATE_PASSWORD MACOS_CERTIFICATE_P12_BASE64
rm "$work/identity.p12"
security set-key-partition-list -S apple-tool:,apple:,codesign: -s \
  -k "$keychain_password" "$keychain" >/dev/null
unset keychain_password

identity=$(security find-identity -v -p codesigning "$keychain" |
  awk -v team="($APPLE_TEAM_ID)" '/"Developer ID Application: / && index($0, team) {print $2}')
if [[ ! "$identity" =~ ^[0-9A-Fa-f]{40}$ ]]; then
  echo '::error::Expected one valid Developer ID Application identity for APPLE_TEAM_ID with a private key'
  exit 1
fi

auth=(--keychain-profile SwordMan --keychain "$keychain")
xcrun notarytool store-credentials SwordMan --keychain "$keychain" \
  --apple-id "$APPLE_ID" --team-id "$APPLE_TEAM_ID" --password "$APPLE_APP_SPECIFIC_PASSWORD"
unset APPLE_ID APPLE_TEAM_ID APPLE_APP_SPECIFIC_PASSWORD
umask 022

notarize_and_wait() {
  local target=$1
  local label=$2
  local id status
  id=$(xcrun notarytool submit "$target" "${auth[@]}" --no-wait --output-format json |
    jq -er '.id | select(type == "string" and length > 0)')
  echo "$label submission $id"
  if ! status=$(xcrun notarytool wait "$id" "${auth[@]}" --timeout 2h --output-format json |
    jq -er '.status') || [[ "$status" != Accepted ]]; then
    echo "::error::Notarization $id ($label) did not succeed"
    xcrun notarytool log "$id" "${auth[@]}" | jq '.issues' || true
    exit 1
  fi
  xcrun notarytool log "$id" "${auth[@]}" | jq '{status,issues}'
}

# Allow time for an accepted ticket to reach Apple's lookup service.
staple_image() {
  local delay
  for delay in 0 10 30 60; do
    sleep "$delay"
    if xcrun stapler staple "$image"; then return 0; fi
  done
  return 1
}

publish_admin() {
  # 独立签名、公证和发布，不生成玩家更新源。
  image="$work/SwordManAdmin-${ADMIN_TAG:-$GITHUB_REF_NAME}-macos-arm64.dmg"
  ADMIN_BUILD=1 bash packaging/macos/build.sh "$image" "$identity"
  notarize_and_wait "$image" "管理中心 DMG"
  staple_image
  xcrun stapler validate "$image"
  codesign --verify --strict "$image"
  hdiutil verify "$image"
  mv "$image" "$dist_dir/"
}

if [[ "${ADMIN_ONLY:-}" == 1 ]]; then
  publish_admin
  exit 0
fi

app_dir="$work/SwordMan.app"
bash packaging/macos/build.sh --app-only "$app_dir"

# Remove any previously downloaded Portable.zip while keeping prior nupkgs for deltas.
rm -f "$velopack_dir"/*-Portable.zip

# Inject UpdateMac and sq.version, sign inside-out, notarize, and generate full/delta nupkgs.
vpk pack \
  --packId SwordMan \
  --packVersion "$pack_version" \
  --packDir "$app_dir" \
  --mainExe swordman \
  --channel "$channel" \
  --outputDir "$velopack_dir" \
  --packTitle "SwordMan" \
  --noInst \
  --signAppIdentity "$identity" \
  --notaryProfile SwordMan \
  --keychain "$keychain"

shopt -s nullglob
portables=("$velopack_dir"/*-Portable.zip)
if (( ${#portables[@]} != 1 )); then
  echo "::error::Expected one Portable.zip in $velopack_dir, found ${#portables[@]}"
  exit 1
fi
portable="${portables[0]}"

stage="$work/volume"
mkdir -p "$stage"
ditto -x -k "$portable" "$stage"
if [[ ! -d "$stage/SwordMan.app" ]]; then
  echo "::error::Missing SwordMan.app inside $portable"
  exit 1
fi
codesign --verify --deep --strict "$stage/SwordMan.app"
if ! xcrun stapler validate "$stage/SwordMan.app"; then
  notarize_and_wait "$portable" "Portable.zip"
fi
ln -s /Applications "$stage/Applications"

image="$work/${MACOS_PACKAGE:-SwordMan-v$PACKAGE_VERSION-macos-arm64.dmg}"
if diskutil image create from --help >/dev/null 2>&1; then
  diskutil image create from --format UDZO --volumeName SwordMan "$stage" "$image"
else
  hdiutil create -volname SwordMan -srcfolder "$stage" -fs HFS+ -format UDZO "$image"
fi
codesign --sign "$identity" --timestamp --identifier com.github.yangshifu1024.swordman.dmg "$image"
codesign --verify --strict "$image"

notarize_and_wait "$image" "DMG"

staple_image
xcrun stapler validate "$image"
codesign --verify --strict "$image"
hdiutil verify "$image"
spctl --assess --type open --context context:primary-signature -vv "$image"

mv "$image" "$dist_dir/"
if [[ ! -s "$velopack_dir/releases.${channel}.json" ]]; then
  echo "::error::Missing Velopack feed $velopack_dir/releases.${channel}.json"
  exit 1
fi
jq --arg ver "$pack_version" '.Assets |= map(select(.Version == $ver))' \
  "$velopack_dir/releases.${channel}.json" > "$dist_dir/releases.${channel}.json"
if [[ -f "$velopack_dir/assets.${channel}.json" ]]; then
  cp "$velopack_dir/assets.${channel}.json" "$dist_dir/"
fi
current_pkgs=("$velopack_dir"/SwordMan-"$pack_version"-*.nupkg)
full_pkgs=("$velopack_dir"/SwordMan-"$pack_version"-*-full.nupkg)
if (( ${#full_pkgs[@]} != 1 )); then
  echo "::error::Expected one full nupkg for $pack_version in $velopack_dir, found ${#full_pkgs[@]}"
  exit 1
fi
for pkg in "${current_pkgs[@]}"; do
  cp "$pkg" "$dist_dir/"
done

publish_admin

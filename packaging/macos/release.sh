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

# The standalone binary needs its own signature, independent of the app bundle.
image="$work/SwordMan-macos-arm64.dmg"
portable="$work/swordman"
bash packaging/macos/build.sh "$image" "$identity"
install -m 755 target/release/swordman "$portable"
codesign --force --sign "$identity" --options runtime --timestamp \
  --identifier com.github.yangshifu1024.swordman.portable "$portable"
codesign --verify --strict "$portable"
zip -qj "$work/portable.zip" "$portable"

submit() {
  xcrun notarytool submit "$1" "${auth[@]}" --no-wait --output-format json |
    jq -er '.id | select(type == "string" and length > 0)'
}

await_notarization() {
  local id=$1 status
  if ! status=$(xcrun notarytool wait "$id" "${auth[@]}" --timeout 2h --output-format json |
    jq -er '.status') || [[ "$status" != Accepted ]]; then
    echo "::error::Notarization $id did not succeed"
    xcrun notarytool log "$id" "${auth[@]}" | jq '.issues' || true
    return 1
  fi
  xcrun notarytool log "$id" "${auth[@]}" | jq '{status,issues}'
}

image_id=$(submit "$image")
echo "DMG submission $image_id"
portable_id=$(submit "$work/portable.zip")
echo "Portable submission $portable_id"
await_notarization "$image_id"
await_notarization "$portable_id"

verify_ticket() {
  # Allow time for an accepted ticket to reach Apple's lookup service.
  local delay
  for delay in 0 10 30 60; do
    sleep "$delay"
    if "$@"; then return 0; fi
  done
  return 1
}

verify_ticket xcrun stapler staple "$image"
xcrun stapler validate "$image"
codesign --verify --strict "$image"
hdiutil verify "$image"
spctl --assess --type open --context context:primary-signature -vv "$image"
# A standalone Mach-O has an online ticket. Only the DMG supports stapling.
verify_ticket codesign --verify --strict --check-notarization -R='notarized' "$portable"
tar -czf "$work/SwordMan-macos-arm64.tar.gz" -C "$work" swordman
mv "$image" "$work/SwordMan-macos-arm64.tar.gz" target/

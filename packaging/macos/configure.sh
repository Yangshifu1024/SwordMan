#!/bin/bash
# Run interactively on the certificate owner's Mac. Never pass passwords as arguments.
set +x
set -euo pipefail
repo=Yangshifu1024/SwordMan
environment=macos-release
p12=${1:-"$HOME/SwordMan.p12"}

if [[ ! -t 0 || ! -s "$p12" || "$p12" != *.p12 ]]; then
  echo '请在终端运行 bash packaging/macos/configure.sh "$HOME/SwordMan.p12"，指定含私钥的 .p12 文件。' >&2
  exit 1
fi

endpoint="repos/$repo/environments/$environment"
gh api "$endpoint" | jq -e '.deployment_branch_policy.custom_branch_policies == true' >/dev/null
gh api "$endpoint/deployment-branch-policies" |
  jq -e '.total_count == 1 and .branch_policies[0].type == "tag" and .branch_policies[0].name == "v*.*.*"' >/dev/null

echo "将写入 GitHub $repo 的 $environment 环境。密码输入时不会回显。"
echo '请输入导出 .p12 时设置的密码。'
IFS= read -rs password
echo
[[ -n "$password" ]]
/usr/bin/openssl pkcs12 -in "$p12" -passin fd:3 -noout 3<<<"$password"
destination=(--repo "$repo" --env "$environment")
printf '%s' "$password" | gh secret set MACOS_CERTIFICATE_PASSWORD "${destination[@]}"
unset password
base64 -i "$p12" | gh secret set MACOS_CERTIFICATE_P12_BASE64 "${destination[@]}"
echo '接下来依次输入开发者 Apple 账户邮箱、10 位 Team ID、Apple 生成的 App 专用密码。'
for name in APPLE_ID APPLE_TEAM_ID APPLE_APP_SPECIFIC_PASSWORD; do
  gh secret set "$name" "${destination[@]}"
done
gh secret list "${destination[@]}" --json name --jq '.[].name'

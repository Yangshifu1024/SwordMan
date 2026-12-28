#!/usr/bin/env bash
# Run from main after pushing the website changes. Only the listed art is published.
set -euo pipefail
cd "$(git rev-parse --show-toplevel)"
git fetch origin main
source_commit=$(git rev-parse FETCH_HEAD)
tmp=$(mktemp -d)
trap 'rm -f "$tmp/index"; rmdir "$tmp"' EXIT
export GIT_INDEX_FILE="$tmp/index"
git read-tree "$source_commit:website"
for asset in assets/icon.png assets/portraits/archer.png assets/portraits/umbrella.png assets/portraits/embroiderer.png docs/ui/qingmo-dawn.png docs/ui/compact.png docs/world/chama-slope.png docs/art/air-chain.png docs/world/m17/sky-town.png; do
  blob=$(git rev-parse "$source_commit:$asset")
  git update-index --add --cacheinfo "100644,$blob,$asset"
done
tree=$(git write-tree)
parent=()
if [[ -n "$(git ls-remote origin refs/heads/gh-pages)" ]]; then
  git fetch origin gh-pages
  prev=$(git rev-parse FETCH_HEAD)
  if [[ "$tree" == "$(git rev-parse "$prev^{tree}")" ]]; then
    echo "Already published"
    exit 0
  fi
  parent=(-p "$prev")
fi
commit=$(git commit-tree "$tree" "${parent[@]}" -m "Publish swordman.io from $source_commit")
git push origin "$commit:refs/heads/gh-pages"

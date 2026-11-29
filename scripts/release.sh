#!/usr/bin/env bash
#
# Run the release gates for the version in src-tauri/tauri.conf.json.
#
#   1. verify a clean main checkout and an unused tag
#   2. run the signed build without publishing (dry run) and wait for it
#   3. create and push the tag, which publishes
#   4. wait for the publish run and print the release assets
#
# Anything that fails stops the script before the tag exists.

set -euo pipefail

cd "$(dirname "$0")/.."

version=$(python3 -c "import json; print(json.load(open('src-tauri/tauri.conf.json'))['version'])")
tag="v${version}"

if [ -n "$(git status --porcelain)" ]; then
  echo "error: working tree is not clean" >&2
  exit 1
fi

if [ "$(git rev-parse --abbrev-ref HEAD)" != "main" ]; then
  echo "error: release from main, not $(git rev-parse --abbrev-ref HEAD)" >&2
  exit 1
fi

if git rev-parse --verify --quiet "$tag" >/dev/null; then
  echo "error: tag $tag already exists; bump the version instead" >&2
  exit 1
fi

latest=$(git describe --tags --abbrev=0 2>/dev/null || true)
echo "releasing ${version} (previous tag: ${latest:-none})"

echo "== dry run: build and sign without publishing"
gh workflow run Release --ref main
sleep 5
run=$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$run" --exit-status

echo "== tag and publish"
git tag -a "$tag" -m "Nodlith ${version}"
git push origin "$tag"

sleep 5
run=$(gh run list --workflow release.yml --limit 1 --json databaseId --jq '.[0].databaseId')
gh run watch "$run" --exit-status

gh release view "$tag" --json isPrerelease,assets \
  --jq '{prerelease: .isPrerelease, assets: [.assets[].name]}'

#!/usr/bin/env bash
# Publish the Homebrew cask of a GitHub release in the tap marmotz/homebrew-tap.
#
# Usage: scripts/publish-cask.sh <tag>
#   tag: the published release (`vX.Y.Z`).
#
# Renders packaging/homebrew/graphene-term.rb.in with the sums of the two `.dmg` listed in
# the SHA256SUMS of the release, clones the tap, compares the versions, then:
#   - no cask yet: publishes;
#   - same cask: succeeds, nothing to push;
#   - same or older version with another cask: publishes;
#   - newer version in the tap: fails, never goes back.
# Publishing commits `Update graphene-term to X.Y.Z` and pushes the default branch. Only
# Casks/graphene-term.rb is written. SSH options (key, known hosts) come from
# $GIT_SSH_COMMAND.
#
# Requires: git, curl.
# Overrides, meant for tests: $GRAPHENE_TAP_URL (the tap repository URL),
# $GRAPHENE_DOWNLOAD_URL (base URL of the release assets).
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <tag>" >&2
  exit 1
fi

tag=$1
if [[ ! $tag =~ ^v([0-9]+\.[0-9]+\.[0-9]+)$ ]]; then
  echo "unexpected tag: '$tag' (expected vX.Y.Z)" >&2
  exit 1
fi
version=${BASH_REMATCH[1]}

root=$(cd "$(dirname "$0")/.." && pwd)
url=${GRAPHENE_TAP_URL:-git@github.com:marmotz/homebrew-tap.git}
download=${GRAPHENE_DOWNLOAD_URL:-https://github.com/marmotz/graphene-term/releases/download}

sums=$(curl -sSfL "${download}/${tag}/SHA256SUMS") || {
  echo "cannot download SHA256SUMS of release $tag" >&2
  exit 1
}

# Prints the SHA-256 of the `.dmg` of the target $1, listed in SHA256SUMS.
sum_of() {
  local name="graphene-${tag}-$1.dmg" sum
  sum=$(awk -v f="$name" '$2 == f || $2 == "*" f { print $1; exit }' <<< "$sums")
  if [[ ! $sum =~ ^[0-9a-f]{64}$ ]]; then
    echo "$name has no SHA-256 in the SHA256SUMS of release $tag" >&2
    return 1
  fi
  echo "$sum"
}

sha256_arm=$(sum_of aarch64-apple-darwin)
sha256_intel=$(sum_of x86_64-apple-darwin)

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
repo="$work/repo"

echo "cloning $url" >&2
git clone --quiet "$url" "$repo" 2> "$work/clone.log" || {
  cat "$work/clone.log" >&2
  echo "cannot clone $url" >&2
  exit 1
}

cask="$repo/Casks/graphene-term.rb"
published=
if [[ -f $cask ]]; then
  published=$(sed -n 's/^  version "\(.*\)"$/\1/p' "$cask")
  if [[ -z $published ]]; then
    echo "cannot read the version of the tap's cask" >&2
    exit 1
  fi
  newest=$(printf '%s\n%s\n' "$published" "$version" | sort -V | tail -n 1)
  if [[ $published != "$version" && $newest == "$published" ]]; then
    echo "the tap has graphene-term $published, newer than $version: not publishing" >&2
    exit 1
  fi
fi

mkdir -p "$repo/Casks"
sed -e "s|@VERSION@|${version}|g" \
  -e "s|@SHA256_ARM@|${sha256_arm}|g" \
  -e "s|@SHA256_INTEL@|${sha256_intel}|g" \
  "$root/packaging/homebrew/graphene-term.rb.in" > "$cask"
git -C "$repo" add Casks/graphene-term.rb

if git -C "$repo" diff --cached --quiet; then
  echo "graphene-term $version is already published in the tap, nothing to push" >&2
  exit 0
fi

git -C "$repo" \
  -c user.name=Marmotz -c user.email=contact@marmotz.dev -c commit.gpgsign=false \
  commit --quiet -m "Update graphene-term to $version"
git -C "$repo" push --quiet origin HEAD
echo "published graphene-term $version in the tap" >&2

#!/usr/bin/env bash
# Build the signed package repositories published on GitHub Pages beside the site:
# indexes only, the packages stay on the GitHub releases.
#
#   dist/pages/graphene-term.asc   public key of the repository
#   dist/pages/apt/                mirrors.txt, Packages, Release, InRelease, Release.gpg
#
# The apt indexes list the .deb files of the last 5 releases, checked against their
# SHA256SUMS. mirrors.txt sends apt to the site for the indexes and to the releases for
# the packages, whose Filename is <tag>/<file>.
#
# Usage: REPO_GPG_PRIVATE_KEY=<armored private key> scripts/build-repos.sh
# Output: dist/pages/ (or $GRAPHENE_PAGES_DIR)
#
# Requires: gh (signed in, or GH_TOKEN), apt-ftparchive and gpg.
# $GITHUB_REPOSITORY overrides the repository of the releases, $GRAPHENE_SITE_URL the
# address of the site, and $GRAPHENE_REPO_PUBLIC_KEY the public key, meant for tests.
set -euo pipefail

if [[ $# -ne 0 ]]; then
  echo "usage: $0" >&2
  exit 1
fi

root=$(cd "$(dirname "$0")/.." && pwd)
public_key=${GRAPHENE_REPO_PUBLIC_KEY:-$root/packaging/repo/graphene-term.asc}
# shellcheck source=scripts/repo-key.sh
source "$root/scripts/repo-key.sh"
pages=${GRAPHENE_PAGES_DIR:-$root/dist/pages}
repository=${GITHUB_REPOSITORY:-marmotz/graphene-term}
site_url=${GRAPHENE_SITE_URL:-https://graphene.marmotz.dev}
releases=5

# The private key only lives in this folder, removed on exit.
work=$(mktemp -d)
cleanup() {
  stop_repository_agent
  rm -rf "$work"
}
trap cleanup EXIT
# First: the commands run below must not inherit the key.
import_repository_key "$work" "$public_key"

# Download the .deb files of the last releases into <work>/packages/<tag>/.
packages=$work/packages
mkdir "$packages"
tags=$(gh release list --repo "$repository" --exclude-drafts --exclude-pre-releases \
  --limit "$releases" --json tagName --jq '.[].tagName')
found=0
for tag in $tags; do
  assets=$(gh release view "$tag" --repo "$repository" --json assets --jq '.assets[].name')
  if ! grep -q '\.deb$' <<<"$assets" || ! grep -qx 'SHA256SUMS' <<<"$assets"; then
    echo "$tag has no .deb or no SHA256SUMS: left out" >&2
    continue
  fi
  folder=$packages/$tag
  mkdir "$folder"
  gh release download "$tag" --repo "$repository" --dir "$folder" \
    --pattern '*.deb' --pattern SHA256SUMS
  for package in "$folder"/*.deb; do
    name=${package##*/}
    # Exactly the line of this file: --ignore-missing would accept an unlisted one.
    sum=$(awk -v name="$name" '$2 == name || $2 == "*" name' "$folder/SHA256SUMS")
    if [[ -z $sum ]]; then
      echo "$name is not listed in the SHA256SUMS of $tag" >&2
      exit 1
    fi
    (cd "$folder" && sha256sum --check --strict --quiet <<<"$sum")
    found=$((found + 1))
  done
  rm "$folder/SHA256SUMS"
done
if [[ $found -eq 0 ]]; then
  echo "no .deb in the last $releases releases of $repository" >&2
  exit 1
fi

rm -rf "$pages"
apt=$pages/apt
mkdir -p "$apt"
cp "$public_key" "$pages/graphene-term.asc"

# apt tries for each file the mirrors of its type only.
printf '%s\t%s\n' \
  "$site_url/apt/" 'type:index' \
  "https://github.com/$repository/releases/download/" 'type:deb' >"$apt/mirrors.txt"

# Filename is relative to the download address of the releases: <tag>/<file>.
(cd "$packages" && apt-ftparchive packages .) |
  sed 's|^Filename: \./|Filename: |' >"$apt/Packages"

# Written outside the folder it describes, so that it does not list itself.
apt-ftparchive \
  -o 'APT::FTPArchive::Release::Origin=Graphene Term' \
  -o 'APT::FTPArchive::Release::Label=Graphene Term' \
  -o 'APT::FTPArchive::Release::Architectures=amd64 arm64' \
  release "$apt" >"$work/Release"
mv "$work/Release" "$apt/Release"

gpg --batch --quiet --local-user "$fingerprint" --digest-algo SHA512 \
  --output "$apt/InRelease" --clearsign "$apt/Release"
gpg --batch --quiet --local-user "$fingerprint" --digest-algo SHA512 \
  --armor --output "$apt/Release.gpg" --detach-sign "$apt/Release"

echo "apt: $found packages in $apt"

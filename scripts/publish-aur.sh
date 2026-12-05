#!/usr/bin/env bash
# Publish the AUR package graphene-term-bin from the files rendered by
# scripts/build-arch-package.sh.
#
# Usage: scripts/publish-aur.sh <directory>
#   directory: the files to publish (`dist/arch/aur/`): PKGBUILD, .SRCINFO and LICENSE.
#
# Clones the AUR repository, compares the version-revision (`pkgver-pkgrel`) of the
# .SRCINFO files, then:
#   - empty repository (the first push creates the package): publishes;
#   - same files: succeeds, nothing to push;
#   - older version on the AUR: publishes;
#   - same version-revision with other files: fails, the revision must be raised;
#   - newer version on the AUR: fails, never goes back.
# Publishing commits `Update to X.Y.Z-N` and pushes it to `master`, the only branch the
# AUR accepts. SSH options (key, known hosts) come from $GIT_SSH_COMMAND.
#
# Requires: git.
# Overrides, meant for tests: $GRAPHENE_AUR_URL (the AUR repository URL).
set -euo pipefail

if [[ $# -ne 1 ]]; then
  echo "usage: $0 <directory>" >&2
  exit 1
fi

files=$1
url=${GRAPHENE_AUR_URL:-ssh://aur@aur.archlinux.org/graphene-term-bin.git}

for name in PKGBUILD .SRCINFO; do
  if [[ ! -f $files/$name ]]; then
    echo "$files/$name is missing" >&2
    exit 1
  fi
done

# Prints `pkgver-pkgrel` read from the .SRCINFO file $1.
srcinfo_version() {
  awk -F ' = ' '
    $1 ~ /^[ \t]*pkgver$/ && pkgver == "" { pkgver = $2 }
    $1 ~ /^[ \t]*pkgrel$/ && pkgrel == "" { pkgrel = $2 }
    END { if (pkgver != "" && pkgrel != "") print pkgver "-" pkgrel }
  ' "$1"
}

version=$(srcinfo_version "$files/.SRCINFO")
if [[ ! $version =~ ^[0-9]+\.[0-9]+\.[0-9]+-[1-9][0-9]*$ ]]; then
  echo "unexpected version in $files/.SRCINFO: '$version' (expected X.Y.Z-N)" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
repo="$work/repo"

echo "cloning $url" >&2
git clone --quiet "$url" "$repo" 2> "$work/clone.log" || {
  cat "$work/clone.log" >&2
  echo "cannot clone $url" >&2
  exit 1
}

if git -C "$repo" rev-parse --quiet --verify HEAD > /dev/null; then
  if [[ ! -f $repo/.SRCINFO ]]; then
    echo "the AUR repository has no .SRCINFO" >&2
    exit 1
  fi
  published=$(srcinfo_version "$repo/.SRCINFO")
  if [[ -z $published ]]; then
    echo "cannot read the version of the AUR repository's .SRCINFO" >&2
    exit 1
  fi
else
  published=
fi

# The AUR repository holds exactly the files to publish.
git -C "$repo" rm -r --quiet --ignore-unmatch -- .
cp -a "$files"/. "$repo"/
git -C "$repo" add --all

if [[ -n $published ]]; then
  if git -C "$repo" diff --cached --quiet; then
    echo "graphene-term-bin $version is already published on the AUR, nothing to push" >&2
    exit 0
  fi
  if [[ $published == "$version" ]]; then
    echo "graphene-term-bin $version is already published on the AUR with other files:" \
      "raise the revision" >&2
    exit 1
  fi
  newest=$(printf '%s\n%s\n' "$published" "$version" | sort -V | tail -n 1)
  if [[ $newest == "$published" ]]; then
    echo "the AUR has graphene-term-bin $published, newer than $version: not publishing" >&2
    exit 1
  fi
  echo "updating graphene-term-bin from $published to $version" >&2
else
  echo "creating graphene-term-bin $version on the AUR" >&2
fi

git -C "$repo" \
  -c user.name=Marmotz -c user.email=contact@marmotz.dev -c commit.gpgsign=false \
  commit --quiet -m "Update to $version"
git -C "$repo" push --quiet origin HEAD:refs/heads/master
echo "published graphene-term-bin $version on the AUR" >&2

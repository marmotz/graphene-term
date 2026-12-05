#!/usr/bin/env bash
# Build an Arch Linux package (graphene-term-bin) from a GitHub release tarball,
# using the AUR PKGBUILD template.
#
# Usage: scripts/build-arch-package.sh [version] [revision]
#   version:  a release tag (`v0.1.0`, `v0.1.0-dev.20261113205256`) or the same
#             without the leading `v`. Default: the most recent release, pre-releases
#             included.
#   revision: the package revision (`pkgrel`), an integer >= 1. Default: 1. Raise it
#             to fix the packaging without a new Graphene version.
# Output, in dist/arch (or $DIST_DIR):
#   graphene-term-bin-<pkgver>-<revision>-x86_64.pkg.tar.zst, the package;
#   aur/PKGBUILD, aur/.SRCINFO and aur/LICENSE, the files published on the AUR.
# Prints the package path on stdout, and the `pacman -U` command to install it on stderr.
#
# Requires: curl, jq, makepkg.
# Overrides, meant for tests: $GRAPHENE_RELEASES_API (releases API endpoint),
# $GRAPHENE_DOWNLOAD_URL (base URL of the release assets), $MAKEPKG.
set -euo pipefail

if [[ $# -gt 2 ]]; then
  echo "usage: $0 [version] [revision]" >&2
  exit 1
fi

pkgrel=1
if [[ $# -eq 2 ]]; then
  pkgrel=$2
fi
if [[ ! $pkgrel =~ ^[1-9][0-9]*$ ]]; then
  echo "invalid revision: $pkgrel (expected an integer >= 1)" >&2
  exit 1
fi

root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"

repo=marmotz/graphene-term
api=${GRAPHENE_RELEASES_API:-https://api.github.com/repos/${repo}/releases}
download=${GRAPHENE_DOWNLOAD_URL:-https://github.com/${repo}/releases/download}
makepkg=${MAKEPKG:-makepkg}
dist=${DIST_DIR:-dist/arch}

if [[ $# -ge 1 ]]; then
  tag="v${1#v}"
else
  tag=$(curl -sSfL "${api}?per_page=1" | jq -r '.[0].tag_name // empty')
  if [[ -z $tag ]]; then
    echo "no release found at $api" >&2
    exit 1
  fi
fi

if [[ ! $tag =~ ^v([0-9]+\.[0-9]+\.[0-9]+)(-dev\.([0-9]{14}))?$ ]]; then
  echo "unexpected version: $tag" >&2
  exit 1
fi
base_version=${BASH_REMATCH[1]}
build=${BASH_REMATCH[3]}
if [[ -n $build ]]; then
  pkgver="${base_version}.r${build}"
else
  pkgver=$base_version
fi

sums=$(curl -sSfL "${download}/${tag}/SHA256SUMS") || {
  echo "cannot download SHA256SUMS of release $tag" >&2
  exit 1
}

# The Linux tarball of the release. Releases up to v0.5.1 named it after the Rust target
# (`x86_64-unknown-linux-gnu`); they can still be packaged with a new revision.
sha256=
for target in x86_64-linux-gnu x86_64-unknown-linux-gnu; do
  dirname="graphene-${tag}-${target}"
  archive="${dirname}.tar.gz"
  sha256=$(awk -v f="$archive" '
    {
      name = $2
      sub(/^.*\//, "", name)
      if (name == f) {
        print $1
        exit
      }
    }
  ' <<< "$sums")
  if [[ -n $sha256 ]]; then
    break
  fi
done
if [[ -z $sha256 ]]; then
  echo "graphene-${tag}-x86_64-linux-gnu.tar.gz is not listed in the SHA256SUMS of release $tag" >&2
  exit 1
fi

mkdir -p "$dist"
dist=$(cd "$dist" && pwd)
builddir="$dist/build"
rm -rf "$builddir"
mkdir -p "$builddir"
trap 'rm -rf "$builddir"' EXIT

sed -e "s|@PKGVER@|${pkgver}|g" \
  -e "s|@PKGREL@|${pkgrel}|g" \
  -e "s|@TAG@|${tag}|g" \
  -e "s|@ARCHIVE@|${archive}|g" \
  -e "s|@DIRNAME@|${dirname}|g" \
  -e "s|@SHA256@|${sha256}|g" \
  packaging/aur/PKGBUILD.in > "$builddir/PKGBUILD"

echo "building graphene-term-bin ${pkgver}-${pkgrel} from release ${tag}" >&2
# --nodeps: nothing is compiled, so the libraries the package depends on need not be
# installed to build it.
(cd "$builddir" && PKGDEST="$dist" "$makepkg" --force --cleanbuild --nodeps >&2)
package=$(cd "$builddir" && PKGDEST="$dist" "$makepkg" --packagelist)

# The files published on the AUR.
aurdir="$dist/aur"
rm -rf "$aurdir"
mkdir -p "$aurdir"
cp "$builddir/PKGBUILD" "$aurdir/PKGBUILD"
(cd "$builddir" && "$makepkg" --printsrcinfo) > "$aurdir/.SRCINFO"
cp packaging/aur/LICENSE "$aurdir/LICENSE"

echo "$package"
# On stderr: stdout stays the package path, for callers.
{
  echo
  echo "install it with:"
  echo "  sudo pacman -U ${package//$'\n'/ }"
} >&2

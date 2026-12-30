#!/usr/bin/env bash
# Build an Arch Linux package (graphene-term-bin) from a GitHub release tarball, or from
# the current source code, using the AUR PKGBUILD template.
#
# Usage: scripts/build-arch-package.sh [version] [revision]
#        scripts/build-arch-package.sh --source [revision]
#   version:  a release tag (`v0.1.0`, `v0.1.0-dev.20261113205256`) or the same
#             without the leading `v`. Default: the most recent release, pre-releases
#             included.
#   --source: compile the working tree (uncommitted changes included) and package the
#             result instead of a release.
#   revision: the package revision (`pkgrel`), an integer >= 1. Default: 1. Raise it
#             to fix the packaging without a new Graphene version.
# Output, in dist/arch (or $DIST_DIR):
#   graphene-term-bin-<pkgver>-<revision>-<arch>.pkg.tar.zst, the package, for the
#   architecture of this machine (x86_64 or aarch64);
#   aur/PKGBUILD, aur/.SRCINFO and aur/LICENSE, the files published on the AUR (release
#   only: a package built from the source is for this machine).
# The files published on the AUR cover x86_64, and aarch64 when the release has an
# aarch64 tarball (releases up to v0.9.0 have none).
# Prints the package path on stdout, and the `pacman -U` command to install it on stderr.
#
# Requires: makepkg, plus curl and jq for a release, or cargo with --source.
# Overrides, meant for tests: $GRAPHENE_RELEASES_API (releases API endpoint),
# $GRAPHENE_DOWNLOAD_URL (base URL of the release assets), $MAKEPKG, $CARGO,
# $GRAPHENE_ARCH (replaces `uname -m` with --source).
set -euo pipefail

from_source=
if [[ ${1:-} == --source ]]; then
  from_source=1
  shift
fi

if [[ $# -gt 2 || ($from_source && $# -gt 1) ]]; then
  echo "usage: $0 [version] [revision]" >&2
  echo "       $0 --source [revision]" >&2
  exit 1
fi

pkgrel=1
if [[ $from_source ]]; then
  pkgrel=${1-1}
elif [[ $# -eq 2 ]]; then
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
cargo=${CARGO:-cargo}
dist=${DIST_DIR:-dist/arch}
target_dir=${CARGO_TARGET_DIR:-target}

if [[ $from_source ]]; then
  "$cargo" build --release --locked >&2
  binary="${target_dir}/release/graphene"
  version_output=$("$binary" --version)
  if [[ ! $version_output =~ ^graphene\ ([0-9]+\.[0-9]+\.[0-9]+(-dev\.[0-9]{14})?)$ ]]; then
    echo "unexpected '$binary --version' output: $version_output" >&2
    exit 1
  fi
  tag="v${BASH_REMATCH[1]}"
else
  if [[ $# -ge 1 ]]; then
    tag="v${1#v}"
  else
    tag=$(curl -sSfL "${api}?per_page=1" | jq -r '.[0].tag_name // empty')
    if [[ -z $tag ]]; then
      echo "no release found at $api" >&2
      exit 1
    fi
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

# The SHA-256 of the file named $1 in the SHA256SUMS of the release, if listed.
sum_of() {
  awk -v f="$1" '
    {
      name = $2
      sub(/^.*\//, "", name)
      if (name == f) {
        print $1
        exit
      }
    }
  ' <<< "$sums"
}

# The packaged architectures, and the end of the tarball names after the architecture.
arches=()
system=linux-gnu
sha256_x86_64=
sha256_aarch64=

if [[ $from_source ]]; then
  arch=${GRAPHENE_ARCH:-$(uname -m)}
  case $arch in
    x86_64 | aarch64) arches=("$arch") ;;
    *)
      echo "unsupported architecture: $arch (expected x86_64 or aarch64)" >&2
      exit 1
      ;;
  esac
else
  sums=$(curl -sSfL "${download}/${tag}/SHA256SUMS") || {
    echo "cannot download SHA256SUMS of release $tag" >&2
    exit 1
  }

  # The Linux tarballs of the release. Releases up to v0.5.1 named them after the Rust
  # target (`x86_64-unknown-linux-gnu`); they can still be packaged with a new revision.
  for name in linux-gnu unknown-linux-gnu; do
    sha256_x86_64=$(sum_of "graphene-${tag}-x86_64-${name}.tar.gz")
    if [[ -n $sha256_x86_64 ]]; then
      system=$name
      break
    fi
  done
  if [[ -z $sha256_x86_64 ]]; then
    echo "graphene-${tag}-x86_64-linux-gnu.tar.gz is not listed in the SHA256SUMS of release $tag" >&2
    exit 1
  fi
  arches=(x86_64)
  sha256_aarch64=$(sum_of "graphene-${tag}-aarch64-linux-gnu.tar.gz")
  if [[ -n $sha256_aarch64 ]]; then
    arches+=(aarch64)
  fi
fi

mkdir -p "$dist"
dist=$(cd "$dist" && pwd)
builddir="$dist/build"
rm -rf "$builddir"
mkdir -p "$builddir"
trap 'rm -rf "$builddir"' EXIT

# The template downloads the release tarball; from the source, it is made here instead,
# with the same content, and the PKGBUILD reads it next to itself.
edits=()
if [[ $from_source ]]; then
  dirname="graphene-${tag}-${arches[0]}-${system}"
  archive="${dirname}.tar.gz"
  mkdir "$builddir/$dirname"
  cp "$binary" packaging/graphene.desktop packaging/graphene.svg \
    README.md LICENSE-MIT LICENSE-APACHE assets/fonts/LICENSE-PHOSPHOR \
    packaging/LICENSE-SQLCIPHER "$builddir/$dirname/"
  tar -C "$builddir" -czf "$builddir/$archive" "$dirname"
  rm -rf "${builddir:?}/$dirname"
  sha256=$(sha256sum "$builddir/$archive")
  sha256=${sha256%% *}
  # Only the sum of the packaged architecture is left in the PKGBUILD.
  sha256_x86_64=$sha256
  sha256_aarch64=$sha256
  edits+=(-e 's|::https://[^"]*||')
fi

# The template lists every architecture; those without a tarball are removed.
for arch in x86_64 aarch64; do
  if [[ " ${arches[*]} " != *" $arch "* ]]; then
    edits+=(-e "/^source_${arch}=/d" -e "/^sha256sums_${arch}=/d" -e "/^arch=/s/ *'${arch}' */ /")
  fi
done
# What is left of a removed architecture in `arch=(...)`.
edits+=(-e "/^arch=/s/( /(/" -e "/^arch=/s/ )/)/")

sed "${edits[@]}" -e "s|@PKGVER@|${pkgver}|g" \
  -e "s|@PKGREL@|${pkgrel}|g" \
  -e "s|@TAG@|${tag}|g" \
  -e "s|@SYSTEM@|${system}|g" \
  -e "s|@SHA256_X86_64@|${sha256_x86_64}|g" \
  -e "s|@SHA256_AARCH64@|${sha256_aarch64}|g" \
  packaging/aur/PKGBUILD.in > "$builddir/PKGBUILD"

origin="release ${tag}"
if [[ $from_source ]]; then
  origin="the source code"
fi
echo "building graphene-term-bin ${pkgver}-${pkgrel} from ${origin}" >&2
# --nodeps: nothing is compiled, so the libraries the package depends on need not be
# installed to build it.
(cd "$builddir" && PKGDEST="$dist" "$makepkg" --force --cleanbuild --nodeps >&2)
package=$(cd "$builddir" && PKGDEST="$dist" "$makepkg" --packagelist)

if [[ ! $from_source ]]; then
  # The files published on the AUR.
  aurdir="$dist/aur"
  rm -rf "$aurdir"
  mkdir -p "$aurdir"
  cp "$builddir/PKGBUILD" "$aurdir/PKGBUILD"
  (cd "$builddir" && "$makepkg" --printsrcinfo) > "$aurdir/.SRCINFO"
  cp packaging/aur/LICENSE "$aurdir/LICENSE"
fi

echo "$package"
# On stderr: stdout stays the package path, for callers.
{
  echo
  echo "install it with:"
  echo "  sudo pacman -U ${package//$'\n'/ }"
} >&2

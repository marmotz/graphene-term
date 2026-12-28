#!/usr/bin/env bash
# Sign every .rpm of a directory with the repository key, then check each signature
# against the public key published with the project (packaging/repo/graphene-term.asc).
#
# The signature changes the files: run it before computing their checksums.
#
# Usage: REPO_GPG_PRIVATE_KEY=<armored private key> scripts/sign-rpms.sh <directory>
#
# Requires: gpg, rpmsign and rpmkeys.
# $GRAPHENE_REPO_PUBLIC_KEY overrides the public key, meant for tests.
set -euo pipefail

if [[ $# -ne 1 || ! -d ${1:-} ]]; then
  echo "usage: $0 <directory>" >&2
  exit 1
fi

root=$(cd "$(dirname "$0")/.." && pwd)
public_key=${GRAPHENE_REPO_PUBLIC_KEY:-$root/packaging/repo/graphene-term.asc}
# shellcheck source=scripts/repo-key.sh
source "$root/scripts/repo-key.sh"

shopt -s nullglob
packages=("$1"/*.rpm)
if [[ ${#packages[@]} -eq 0 ]]; then
  echo "no .rpm in $1" >&2
  exit 1
fi

# The private key only lives in this folder, removed on exit.
work=$(mktemp -d)
cleanup() {
  stop_repository_agent
  rm -rf "$work"
}
trap cleanup EXIT
import_repository_key "$work" "$public_key"

rpmsign --define "_gpg_name $fingerprint" --addsign "${packages[@]}"

# A database holding this key only: the check cannot pass thanks to another one.
rpmkeys --dbpath "$work/rpmdb" --import "$public_key"
for package in "${packages[@]}"; do
  # An unsigned package also passes, with "digests OK": require the signature.
  result=$(LC_ALL=C rpmkeys --dbpath "$work/rpmdb" --checksig "$package") || {
    echo "$result" >&2
    exit 1
  }
  echo "$result"
  if [[ $result != *"signatures OK"* ]]; then
    echo "$package is not signed" >&2
    exit 1
  fi
done

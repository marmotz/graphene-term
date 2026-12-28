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

if [[ -z ${REPO_GPG_PRIVATE_KEY:-} ]]; then
  echo "REPO_GPG_PRIVATE_KEY is empty: the packages cannot be signed" >&2
  exit 1
fi

shopt -s nullglob
packages=("$1"/*.rpm)
if [[ ${#packages[@]} -eq 0 ]]; then
  echo "no .rpm in $1" >&2
  exit 1
fi

# The private key only lives in this folder, removed on exit.
work=$(mktemp -d)
export GNUPGHOME=$work/gnupg
cleanup() {
  # The agent gpg started for this folder only.
  gpgconf --kill gpg-agent >/dev/null 2>&1 || true
  rm -rf "$work"
}
trap cleanup EXIT
mkdir -m 700 "$GNUPGHOME"

printf '%s\n' "$REPO_GPG_PRIVATE_KEY" | gpg --batch --quiet --import
# No other process needs it.
unset REPO_GPG_PRIVATE_KEY

fingerprint=$(gpg --batch --with-colons --show-keys "$public_key" |
  awk -F: '$1 == "fpr" { print $10; exit }')
if [[ -z $fingerprint ]]; then
  echo "no key in $public_key" >&2
  exit 1
fi
if ! gpg --batch --list-secret-keys "$fingerprint" >/dev/null 2>&1; then
  echo "REPO_GPG_PRIVATE_KEY is not the private key of $public_key ($fingerprint)" >&2
  exit 1
fi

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

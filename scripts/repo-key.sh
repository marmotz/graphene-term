# shellcheck shell=bash
# Sourced by the scripts that sign with the repository key (sign-rpms.sh,
# build-repos.sh): imports it into a temporary GPG folder.

# Imports $REPO_GPG_PRIVATE_KEY into "<work>/gnupg", makes it the GNUPGHOME and sets
# $fingerprint. Fails when it is not the private key of <public key>.
#
# Usage: import_repository_key <work directory> <public key file>
# The caller removes the work directory, after stop_repository_agent.
import_repository_key() {
  local public_key=$2
  if [[ -z ${REPO_GPG_PRIVATE_KEY:-} ]]; then
    echo "REPO_GPG_PRIVATE_KEY is empty: nothing can be signed" >&2
    return 1
  fi
  export GNUPGHOME=$1/gnupg
  mkdir -m 700 "$GNUPGHOME"
  printf '%s\n' "$REPO_GPG_PRIVATE_KEY" | gpg --batch --quiet --import
  # No other process needs it.
  unset REPO_GPG_PRIVATE_KEY

  fingerprint=$(gpg --batch --with-colons --show-keys "$public_key" |
    awk -F: '$1 == "fpr" { print $10; exit }')
  if [[ -z $fingerprint ]]; then
    echo "no key in $public_key" >&2
    return 1
  fi
  if ! gpg --batch --list-secret-keys "$fingerprint" >/dev/null 2>&1; then
    echo "REPO_GPG_PRIVATE_KEY is not the private key of $public_key ($fingerprint)" >&2
    return 1
  fi
}

# Stops the agent gpg started for the temporary folder only.
stop_repository_agent() {
  gpgconf --kill gpg-agent >/dev/null 2>&1 || true
}

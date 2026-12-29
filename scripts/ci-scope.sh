#!/usr/bin/env bash
# Tells which jobs of CI a change needs, from the changed paths read one per line, as
# `linux`, `macos` and `site` outputs of a step. `--all` asks for every job.
# Called by .github/workflows/ci.yml.

set -euo pipefail

linux=false
macos=false
site=false

all() {
    linux=true
    macos=true
    site=true
}

if [[ ${1:-} == --all ]]; then
    all
else
    seen=false
    while IFS= read -r file || [[ -n $file ]]; do
        seen=true
        case $file in
            # No test reads the backlog, and the changeset job checks the changesets.
            backlog/* | .changeset/*) ;;
            .github/*) all ;;
            # Embedded in the application and published on the site.
            docs/*)
                linux=true
                site=true
                ;;
            # A test of the application reads it.
            site/package.json)
                linux=true
                site=true
                ;;
            site/*) site=true ;;
            # Also read by the build of the site.
            Cargo.toml | packaging/graphene.svg) all ;;
            *)
                linux=true
                macos=true
                ;;
        esac
    done
    # No path at all is unexpected: run everything.
    [[ $seen == true ]] || all
fi

printf 'linux=%s\nmacos=%s\nsite=%s\n' "$linux" "$macos" "$site"

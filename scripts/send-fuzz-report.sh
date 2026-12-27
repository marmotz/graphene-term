#!/usr/bin/env bash
# Emails the report of a failed fuzz target: the output of the run, and the inputs that
# made it fail as attachments. Called by .github/workflows/fuzz.yml.
#
# The logs of the workflow are public: nothing of the report is ever printed.
#
# Usage: send-fuzz-report.sh <target> <log file> <artifacts directory>
# Environment: FUZZ_SMTP_URL (smtp://, upgraded with STARTTLS, or smtps://),
# FUZZ_SMTP_USER, FUZZ_SMTP_PASSWORD, FUZZ_REPORT_TO, and RUN_URL, optional.
# Needs curl 8.3 or later.

set -euo pipefail

# The end of the log holds the failure; most mail servers refuse larger messages.
readonly MAX_LOG_BYTES=2000000

die() {
    echo "The fuzzing report was not sent: $1. Reproduce the failure locally (see CONTRIBUTING.md)." >&2
    exit 1
}

[[ $# -eq 3 ]] || die "expected <target> <log file> <artifacts directory>"
target=$1
log=$2
artifacts=$3

for name in FUZZ_SMTP_URL FUZZ_SMTP_USER FUZZ_SMTP_PASSWORD FUZZ_REPORT_TO; do
    [[ -n ${!name:-} ]] || die "the secret $name is not set"
done
case $FUZZ_SMTP_URL in
    smtp://* | smtps://*) ;;
    *) die "FUZZ_SMTP_URL is neither an smtp:// nor an smtps:// address" ;;
esac
[[ -f $log ]] || die "the output of the run is missing"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
tail -c "$MAX_LOG_BYTES" -- "$log" > "$work/output.log"

# Some providers give a user name that is not an address.
from=$FUZZ_SMTP_USER
[[ $from == *@* ]] || from=$FUZZ_REPORT_TO

summary="Fuzz target $target failed.
Commit: ${GITHUB_SHA:-unknown}
Run: ${RUN_URL:-unknown}
Reproduce with: cargo +nightly fuzz run $target <attached file>"

parts=(
    --form-string "=$summary"
    -F "=<$work/output.log;type=text/plain;encoder=quoted-printable"
)
shopt -s nullglob
for input in "$artifacts"/*; do
    parts+=(-F "=@\"$input\";type=application/octet-stream;encoder=base64")
done

# --ssl-reqd refuses to go on when an smtp:// server offers no STARTTLS. The credentials
# are read from the environment, to stay out of the arguments of the process. What curl
# says is dropped: a server may quote the message in its answer.
status=0
curl -q --silent \
    --proto =smtp,smtps --ssl-reqd --tlsv1.2 \
    --connect-timeout 30 --max-time 300 \
    --url "$FUZZ_SMTP_URL" \
    --variable %FUZZ_SMTP_USER --variable %FUZZ_SMTP_PASSWORD \
    --expand-user '{{FUZZ_SMTP_USER}}:{{FUZZ_SMTP_PASSWORD}}' \
    --mail-from "$from" \
    --mail-rcpt "$FUZZ_REPORT_TO" \
    -H "From: $from" \
    -H "To: $FUZZ_REPORT_TO" \
    -H "Subject: Graphene fuzzing: $target failed" \
    -H "Date: $(LC_ALL=C date -R)" \
    "${parts[@]}" > /dev/null 2>&1 || status=$?
[[ $status -eq 0 ]] || die "curl failed with exit status $status"

echo "The fuzzing report was sent."

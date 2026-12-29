#!/usr/bin/env bash
# Reruns the failed jobs of a workflow run when GitHub never gave any of them a runner,
# which happens when the macOS runners run short. A job that ran and failed, or that was
# cancelled by hand or by a newer push, leaves the whole run as it is. `ci-ok`, which only
# reports the others, is ignored: the rerun includes it.
# Called by .github/workflows/rerun-unstarted-jobs.yml.
#
# Environment: GH_REPO (owner/name), RUN_ID, RUN_ATTEMPT, and GH_TOKEN for gh.

set -euo pipefail

# The first run and three reruns.
readonly MAX_ATTEMPTS=4
readonly NOT_ACQUIRED="was not acquired by Runner"

: "${GH_REPO:?}" "${RUN_ID:?}" "${RUN_ATTEMPT:?}"

if ((RUN_ATTEMPT >= MAX_ATTEMPTS)); then
    echo "Attempt $RUN_ATTEMPT of $MAX_ATTEMPTS: not rerunning."
    exit 0
fi

jobs=$(gh api --paginate "repos/$GH_REPO/actions/runs/$RUN_ID/attempts/$RUN_ATTEMPT/jobs" \
    --jq '.jobs[] | select(.conclusion == "failure" or .conclusion == "cancelled")
        | select(.name != "ci-ok") | .id')

if [[ -z $jobs ]]; then
    echo "No failed job: nothing to rerun."
    exit 0
fi

for job in $jobs; do
    annotations=$(gh api "repos/$GH_REPO/check-runs/$job/annotations" --jq '.[].message')
    if [[ $annotations != *"$NOT_ACQUIRED"* ]]; then
        echo "Job $job did not fail for lack of a runner: not rerunning."
        exit 0
    fi
done

gh api --method POST "repos/$GH_REPO/actions/runs/$RUN_ID/rerun-failed-jobs"
echo "Rerunning the jobs that never got a runner (after attempt $RUN_ATTEMPT)."

#!/usr/bin/env bash
# The plan job's step, at the start of each workflow: what a pull request's diff touches, by touched.py, the rule
# check:fast follows too, written as GitHub outputs. Anything but a pull request checks everything, by touched.py
# --all. The pull request's merge commit is checked out with its parent, fetch-depth 2; its first parent is the base.
# It runs in the repository it is started in, so that its tests can run it on a fixture.
# Outputs: plan, touched.py's lines; rust and policy, whether the test and policy jobs have work; samples, the samples
# bakeoff.yml builds, as JSON; android and ios, whether android.yml and ios.yml build theirs. A plan line touched.py's
# grammar doesn't hold fails it, so that no job reads a plan it doesn't understand as nothing to do.
set -euo pipefail
touched="$(cd "$(dirname "$0")" && pwd)/touched.py"
cd "$(git rev-parse --show-toplevel)"
if [ "${GITHUB_EVENT_NAME:-}" = pull_request ]; then
  plan=$(python3 -I "$touched" HEAD^1)
else
  plan=$(python3 -I "$touched" --all)
fi
printf '%s\n' "$plan" | sed 's/^/plan: /' >&2
grammar='^(all|policy|wasm|(crate|dependent) (native|mikoshi) [A-Za-z0-9_-]+|testfile (native|mikoshi) [A-Za-z0-9_-]+ [A-Za-z0-9_-]+( [a-z_][a-z0-9_]*)?|build (bakeoff|android|ios) [A-Za-z0-9_.-]+)$'
if bad=$(grep -vE "$grammar" <<<"$plan" | grep .); then
  printf 'plan: a line outside the plan'"'"'s grammar:\n%s\n' "$bad" >&2
  exit 1
fi
has() { grep -qE "$1" <<<"$plan" && echo true || echo false; }
{
  printf 'plan<<PLAN\n%s\nPLAN\n' "$plan"
  echo "rust=$(has '^(all|crate|dependent|testfile) ?')"
  echo "policy=$(has '^(all|policy|wasm)$')"
  echo "samples=$(sed -n 's/^build bakeoff //p' <<<"$plan" | sort | jq -Rnc '[inputs]')"
  echo "android=$(has '^build android ')"
  echo "ios=$(has '^build ios ')"
}

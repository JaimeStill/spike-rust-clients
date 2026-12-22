#!/usr/bin/env bash
# The plan job's step, at the start of each workflow: what a pull request's diff touches, by touched.py, the rule
# check:fast follows too, written as GitHub outputs. Anything but a pull request checks everything. The pull request's
# merge commit is checked out with its parent, fetch-depth 2; its first parent is the base.
# Outputs: plan, touched.py's lines; rust and policy, whether the test and policy jobs have work; samples, the desktop
# samples to build, as JSON; android and ios, whether the phone samples build.
set -euo pipefail
cd "$(dirname "$0")/../.."
if [ "${GITHUB_EVENT_NAME:-}" = pull_request ]; then
  plan=$(python3 -I scripts/check/touched.py HEAD^1)
else
  plan=all
fi
printf '%s\n' "$plan" | sed 's/^/plan: /' >&2
has() { grep -qE "$1" <<<"$plan" && echo true || echo false; }
everything=$(has '^all$')
sample() {
  if [ "$everything" = true ]; then echo true; else has "^sample $1\$"; fi
}
{
  printf 'plan<<PLAN\n%s\nPLAN\n' "$plan"
  echo "rust=$(has '^(all|crate|dependent|testfile) ?')"
  echo "policy=$(has '^(all|policy|wasm)$')"
  if [ "$everything" = true ]; then
    names=$(find bakeoff -mindepth 2 -maxdepth 2 -name Cargo.toml -printf '%h\n' | xargs -n1 basename)
  else
    names=$(sed -n 's/^sample //p' <<<"$plan")
  fi
  echo "samples=$(grep -vx egui-android <<<"$names" | sed '/^$/d' | sort | jq -Rnc '[inputs]')"
  echo "android=$(sample egui-android)"
  echo "ios=$(sample egui-ios)"
}

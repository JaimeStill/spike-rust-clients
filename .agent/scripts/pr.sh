#!/usr/bin/env bash
# The branch's pull request, from the first push to the merge: CI runs while the review does, and GitHub merges once
# the ruleset's required checks pass, `reviewed` among them.
#
# usage: .agent/scripts/pr.sh [ready SHA]
#   pr             pushes the branch and opens its pull request as a draft, titled and described from its commits, if
#                  none is open. A pull request already ready is made a draft again first, and its auto-merge turned
#                  off, and only then is the push made: what is new hasn't been reviewed.
#   pr ready SHA   only the lead, once the review and the acceptance test have accepted the commit SHA: refuses unless
#                  SHA is the branch's head on GitHub, marks the commit `reviewed`, marks the pull request ready, and
#                  turns on auto-merge.
# What has been reviewed is owned by the `reviewed` status of one commit, which the ruleset requires: a commit pushed
# by any route, `git push` included, has none, so it can't merge until `pr ready` names it.
set -euo pipefail
usage() { sed -n '5,13p' "$0" >&2; exit 2; }
case "${1:-}" in "") ;; ready) [ $# -eq 2 ] || usage ;; *) usage ;; esac
branch=$(git symbolic-ref --short HEAD)
[ "$branch" != main ] || { echo "pr: on main; a pull request needs its own branch" >&2; exit 2; }
repo=$(gh repo view --json nameWithOwner -q .nameWithOwner)
number=$(gh pr list --head "$branch" --state open --json number -q '.[0].number')

if [ "${1:-}" = ready ]; then
  [[ $2 =~ ^[0-9a-f]{7,40}$ ]] || { echo "pr: ready takes the reviewed commit's hash, not a name: $2" >&2; exit 2; }
  [ -n "$number" ] || { echo "pr: no open pull request for $branch" >&2; exit 2; }
  required=$(gh api "repos/$repo/rules/branches/main" \
    -q '[.[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context]')
  [[ $required == *'"reviewed"'* ]] || { echo "pr: main's rules don't require reviewed, so marking it guards nothing" >&2; exit 1; }
  head=$(gh pr view "$number" --json headRefOid -q .headRefOid)
  git fetch --quiet origin "$branch"
  sha=$(git rev-parse --verify "$2^{commit}")
  [ "$sha" = "$head" ] || { echo "pr: $sha isn't the pull request's head ($head); review that, or push and review" >&2; exit 2; }
  gh api --silent -X POST "repos/$repo/statuses/$sha" -f state=success -f context=reviewed \
    -f description="the review and the acceptance test accepted this commit"
  gh pr ready "$number"
  gh pr merge "$number" --auto --merge --match-head-commit "$sha"
  echo "pr: #$number merges by itself at $sha once its required checks pass"
  gh pr view "$number" --json url -q .url
  exit 0
fi

[ -z "$(git status --porcelain --untracked-files=no)" ] || echo "pr: the work holds changes not committed; they aren't pushed" >&2
if [ -n "$number" ]; then
  draft=$(gh pr view "$number" --json isDraft -q .isDraft)
  if [ "$draft" != true ]; then
    gh pr ready "$number" --undo
    if ! out=$(gh pr merge "$number" --disable-auto 2>&1); then
      case "$out" in *"Can't disable auto-merge"*) ;; *) echo "$out" >&2; exit 1 ;; esac
    fi
    echo "pr: #$number was ready; it is a draft again before this push, and \`pr ready SHA\` makes it ready"
  fi
fi
git push --quiet -u origin "$branch"
if [ -z "$number" ]; then
  gh pr create --draft --base main --head "$branch" --fill
  number=$(gh pr list --head "$branch" --state open --json number -q '.[0].number')
fi
echo "pr: #$number is a draft; CI runs on it, and \`pr ready SHA\` lets it merge"
gh pr view "$number" --json url -q .url

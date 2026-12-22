#!/usr/bin/env bash
# The branch's pull request, from the first push to the merge: CI runs while the review does, and GitHub merges once
# the ruleset's required checks pass.
#
# usage: .agent/scripts/pr.sh [ready]
#   pr         pushes the branch and opens its pull request as a draft, titled and described from its commits, if
#              none is open. Once it is ready, it turns auto-merge on again for the head just pushed.
#   pr ready   marks it ready, when the review and the acceptance test have accepted, and turns on auto-merge: a
#              merge commit, of this head commit alone, once every required check passes.
# A push after `pr ready` needs `pr` again: auto-merge holds to the commit it was given, and merges nothing newer.
set -euo pipefail
case "${1:-}" in "" | ready) ;; *) sed -n '4,10p' "$0" >&2; exit 2 ;; esac
branch=$(git symbolic-ref --short HEAD)
[ "$branch" != main ] || { echo "pr: on main; a pull request needs its own branch" >&2; exit 2; }
[ -z "$(git status --porcelain --untracked-files=no)" ] || echo "pr: the work holds changes not committed; they aren't pushed" >&2

git push --quiet -u origin "$branch"
head=$(git rev-parse HEAD)
number=$(gh pr list --head "$branch" --state open --json number -q '.[0].number')
if [ -z "$number" ]; then
  gh pr create --draft --base main --head "$branch" --fill
  number=$(gh pr list --head "$branch" --state open --json number -q '.[0].number')
fi
[ "${1:-}" != ready ] || gh pr ready "$number"
if [ "$(gh pr view "$number" --json isDraft -q .isDraft)" = false ]; then
  gh pr merge "$number" --auto --merge --match-head-commit "$head"
  echo "pr: #$number merges by itself at $head once its required checks pass"
else
  echo "pr: #$number is a draft; CI runs on it, and \`pr ready\` lets it merge"
fi
gh pr view "$number" --json url -q .url

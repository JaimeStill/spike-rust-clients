#!/usr/bin/env bash
# The branch's pull request, from the first push to the merge: CI runs while the review does, and GitHub merges once
# the ruleset's required checks pass.
#
# usage: .agent/scripts/pr.sh [ready]
#   pr         pushes the branch and opens its pull request as a draft, titled and described from its commits, if
#              none is open. A push to one already ready turns auto-merge off and makes it a draft again: what is
#              new hasn't been reviewed.
#   pr ready   marks it ready, when the review and the acceptance test have accepted, and turns on auto-merge: a
#              merge commit, once every required check passes. Only the lead runs it.
# GitHub keeps auto-merge on across a push, so a push after `pr ready` would merge unreviewed work: hence `pr`'s undo.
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
if [ "${1:-}" = ready ]; then
  gh pr ready "$number"
  gh pr merge "$number" --auto --merge --match-head-commit "$head"
  echo "pr: #$number merges by itself at $head once its required checks pass"
elif [ "$(gh pr view "$number" --json isDraft -q .isDraft)" = false ]; then
  gh pr merge "$number" --disable-auto 2>/dev/null || true
  gh pr ready "$number" --undo
  echo "pr: #$number was ready; this push is unreviewed, so it is a draft again and won't merge by itself"
else
  echo "pr: #$number is a draft; CI runs on it, and \`pr ready\` lets it merge"
fi
gh pr view "$number" --json url -q .url

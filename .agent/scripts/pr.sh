#!/usr/bin/env bash
# The branch's pull request, from the first push to the merge: CI runs while the review does, and GitHub merges once
# the ruleset's required checks pass, `reviewed` among them.
#
# usage: .agent/scripts/pr.sh [ready SHA]
#   pr             pushes the branch and opens its pull request as a draft, titled and described from its commits, if
#                  none is open. A pull request already ready is made a draft again first, and its auto-merge turned
#                  off, and only then is the push made: what is new hasn't been reviewed. It warns of a conflict with main.
#   pr ready SHA   only the lead, once the review and the acceptance test have accepted the commit SHA: refuses unless
#                  SHA is the branch's head on GitHub and merges with main without a conflict, marks the commit `reviewed`, marks the pull request ready, and
#                  turns on auto-merge. It says first when main's newest finished run failed, and goes on: the mend has to pass.
# What has been reviewed is owned by the `reviewed` status of one commit, which the ruleset requires: a commit pushed
# by any route, `git push` included, has none, so it can't merge until `pr ready` names it.
set -euo pipefail
usage() { sed -n '5,14p' "$0" >&2; exit 2; }
case "${1:-}" in "") ;; ready) [ $# -eq 2 ] || usage ;; *) usage ;; esac
branch=$(git symbolic-ref --short HEAD)
[ "$branch" != main ] || { echo "pr: on main; a pull request needs its own branch" >&2; exit 2; }

# Whether `$1` merges with main as it is on GitHub now; otherwise it names the files in conflict. GitHub starts no check on
# a pull request in conflict, and says nothing. git is asked, and not GitHub, which works it out later and answers UNKNOWN
# until then.
merges() {
  local main said
  # Each step says that it failed: bash passes over a failure in a function that is called before `||`.
  if ! { timeout 60 git fetch --quiet origin main && main=$(git rev-parse --verify FETCH_HEAD); }; then
    echo "pr: main couldn't be fetched, so whether $1 merges with it isn't known" >&2
    return 1
  fi
  said=$(git merge-tree --write-tree --name-only --no-messages "$main" "$1") && return 0
  [ $? -eq 1 ] || { echo "pr: git can't say whether $1 merges with main" >&2; return 1; }
  echo "pr: $1 conflicts with main, so GitHub runs no checks on it and can't merge it: merge origin/main first" >&2
  tail -n +2 <<<"$said" | sed 's/^/pr:   /' >&2
  return 1
}

night_came() {
  [ "$2" -le 26 ] ||
    echo "pr: ======== NO NIGHT CAME: main's newest finished run of $1 ended $2 hours ago, $3; start one: gh workflow run $1 ========" >&2
}

# Says so when main's newest finished run of the workflow `$1` failed: main is checked whole once a night, and no pull
# request waits for that.
# A run that a newer push replaced while it waited has no jobs, and is passed over. One that was cancelled and has jobs ran out
# of its time, since on main nothing ends a run that began.
# It says so too when that run ended more than 26 hours ago: then no night came, and a green run says nothing of today's main.
main_is_red() {
  local workflow=$1 runs id conclusion commit url hours jobs
  runs=$(timeout 30 gh run list --branch main --workflow "$workflow" --status completed --limit 40 \
    --json databaseId,conclusion,headSha,url,updatedAt -q '.[] | [.databaseId, .conclusion, .headSha[0:8], .url,
      ((now - (.updatedAt | fromdate)) / 3600 | floor)] | @tsv') || runs=
  while IFS=$'\t' read -r id conclusion commit url hours; do
    [ -n "$id" ] || break
    [ "$conclusion" != success ] || { night_came "$workflow" "$hours" "$url"; return 0; }
    jobs=$(timeout 30 gh run view "$id" --json jobs \
      -q '.jobs[] | [(.conclusion | IN("success", "skipped") | not), .name, .conclusion, .url] | @tsv') || break
    [ -n "$jobs" ] || [ "$conclusion" = cancelled ] || jobs=$'true\t'"the run itself"$'\t'"$conclusion"$'\t'"$url"
    [ -n "$jobs" ] || continue
    night_came "$workflow" "$hours" "$url"
    { echo "pr: ======== MAIN IS RED: its newest finished run of $workflow, at $commit, failed ========"
      sed -n 's/^true\t\(.*\)\t\(.*\)\t\(.*\)$/pr:   \1 (\2): \3/p' <<<"$jobs"
      echo "pr: ======== unless this pull request mends it, mend main first ========"; } >&2
    return 0
  done <<<"$runs"
  echo "pr: whether main's newest finished run of $workflow passed isn't known: GitHub named none" >&2
}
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
  merges "$sha" || exit 1
  for workflow in ci android ios bakeoff; do main_is_red "$workflow"; done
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
merges HEAD || true
echo "pr: #$number is a draft; CI runs on it, and \`pr ready SHA\` lets it merge"
gh pr view "$number" --json url -q .url

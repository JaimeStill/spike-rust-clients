#!/usr/bin/env bash
# The branch's pull request, from the first push to the merge: CI runs while the review does, and GitHub merges once
# the ruleset's required checks pass, `reviewed` among them.
#
# usage: .agent/scripts/pr.sh [ready SHA | watch]
#   pr             pushes the branch and opens its pull request as a draft, titled and described from its commits, if
#                  none is open. A pull request already ready is made a draft again first, and its auto-merge turned
#                  off, and only then is the push made: what is new hasn't been reviewed. It warns of a conflict with main.
#   pr ready SHA   only the lead, once the review and the acceptance test have accepted the commit SHA. It finds the pull request
#                  by that commit, from any folder and any branch: refuses unless SHA is the head of one open pull request and
#                  merges with main without a conflict, marks the commit `reviewed`, marks the pull request ready, turns on
#                  auto-merge, and sees that it is on. It says first when main's newest finished run failed, and goes on: the mend
#                  has to pass.
#   pr watch       waits, 55 minutes at most, until one of the pull requests that are ready merges (exit 0), or fails or
#                  conflicts (1), and says which. After a merge it puts the main folder at origin/main, if that is detached and
#                  holds no change, and no heavy job runs there. Exit 2: none is ready, or the time ran out.
# What has been reviewed is owned by the `reviewed` status of one commit, which the ruleset requires: a commit pushed
# by any route, `git push` included, has none, so it can't merge until `pr ready` names it.
set -euo pipefail
usage() { sed -n '/^# usage:/,/^# What has/{/^# What has/!p}' "$0" >&2; exit 2; }
case "${1:-}" in "") ;; ready) [ $# -eq 2 ] || usage ;; watch) [ $# -eq 1 ] || usage ;; *) usage ;; esac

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
# Each open pull request that is ready: its number, whether it is in conflict, and the checks that failed on its head, each by its
# newest run.
ready_ones() {
  timeout 60 gh pr list --state open --limit 50 --json number,isDraft,mergeable,statusCheckRollup -q '.[] | select(.isDraft | not) |
    [.number, .mergeable, ([.statusCheckRollup | group_by([.workflowName, .name // .context])[] | max_by(.startedAt) |
      select((.conclusion // .state) | IN("FAILURE", "TIMED_OUT", "CANCELLED", "ERROR", "STARTUP_FAILURE", "ACTION_REQUIRED")) | .name // .context] | join(", "))] | @tsv'
}

# Puts the main folder at the main that is on GitHub, unless somebody is at work in it.
move_main() {
  local main
  main=$(git worktree list --porcelain | sed -n '1s/^worktree //p')
  if git -C "$main" symbolic-ref -q HEAD >/dev/null || [ -n "$(git -C "$main" status --porcelain --untracked-files=no)" ] ||
    ! "$(dirname "$0")/../../scripts/at-rest.sh" "$main" 2>/dev/null; then
    echo "pr: the main folder stays where it is: it is on a branch, holds changes, or a heavy job runs there" >&2
  elif ! { timeout 60 git -C "$main" fetch --quiet origin main && git -C "$main" checkout --quiet --detach FETCH_HEAD; }; then
    echo "pr: the main folder couldn't be put at origin/main" >&2
  fi
}

if [ "${1:-}" = watch ]; then
  waited='' ended=''
  while [ -z "$ended" ]; do
    if [ "$SECONDS" -ge 3300 ]; then
      echo "pr: still open after 55 minutes: ${waited//$'\n'/ }" >&2
      exit 2
    fi
    # GitHub that doesn't answer isn't a merge: this turn says nothing.
    now=$(ready_ones) || { sleep "${PR_WATCH_EVERY:-30}"; continue; }
    for number in $waited; do
      grep -q "^$number"$'\t' <<<"$now" && continue
      state=$(timeout 30 gh pr view "$number" --json state -q .state) || continue
      [ "$state" = MERGED ] || continue
      echo "pr: #$number merged"
      ended=${ended:-0}
    done
    [ -z "$ended" ] || move_main
    while IFS=$'\t' read -r number mergeable failed; do
      [ -n "$number" ] || continue
      if [ "$mergeable" = CONFLICTING ]; then
        ended=1
        echo "pr: #$number conflicts with main"
        # GitHub sees one that git doesn't where the branch and main have two starting points in common (context/leading.md).
        if timeout 60 git fetch --quiet origin "refs/pull/$number/head" </dev/null && merges "$(git rev-parse FETCH_HEAD)" 2>/dev/null; then
          echo "pr: git sees no conflict there: merging origin/main into its branch has cleared that before"
        fi
      fi
      if [ -n "$failed" ]; then echo "pr: #$number failed: $failed"; ended=1; fi
    done <<<"$now"
    # One that becomes ready while this waits is waited for too.
    waited=$(sort -un <<<"$waited"$'\n'"$(cut -f1 <<<"$now")" | sed '/^$/d')
    [ -n "$waited" ] || { echo "pr: no pull request is ready" >&2; exit 2; }
    [ -n "$ended" ] || sleep "${PR_WATCH_EVERY:-30}"
  done
  exit "$ended"
fi

repo=$(gh repo view --json nameWithOwner -q .nameWithOwner)

if [ "${1:-}" = ready ]; then
  [[ $2 =~ ^[0-9a-f]{40}$ ]] || { echo "pr: ready takes the reviewed commit's whole hash: $2" >&2; exit 2; }
  found=$(gh pr list --base main --state open --limit 100 --json number,headRefOid,headRefName \
    -q '.[] | [.number, .headRefOid, .headRefName] | @tsv' | awk -F'\t' -v sha="$2" '$2 == sha')
  [ "$(grep -c . <<<"$found")" = 1 ] || {
    echo "pr: $2 isn't the head of one open pull request; review what is, or push and review:" >&2
    echo "pr:   ${found:-none has it}" >&2
    exit 2
  }
  IFS=$'\t' read -r number sha branch <<<"$found"
  required=$(gh api "repos/$repo/rules/branches/main" \
    -q '[.[] | select(.type == "required_status_checks") | .parameters.required_status_checks[].context]')
  [[ $required == *'"reviewed"'* ]] || { echo "pr: main's rules don't require reviewed, so marking it guards nothing" >&2; exit 1; }
  git fetch --quiet origin "$branch"
  merges "$sha" || exit 1
  for workflow in ci android ios bakeoff; do main_is_red "$workflow"; done
  gh api --silent -X POST "repos/$repo/statuses/$sha" -f state=success -f context=reviewed \
    -f description="the review and the acceptance test accepted this commit"
  gh pr ready "$number" >/dev/null
  gh pr merge "$number" --auto --merge --match-head-commit "$sha" >/dev/null
  # It may have merged at once, where every check had passed already.
  how=$(gh pr view "$number" --json state,autoMergeRequest -q 'if .state == "MERGED" or .autoMergeRequest then "on" else "off" end')
  [ "$how" = on ] || { echo "pr: #$number is ready, but auto-merge isn't on: it won't merge by itself" >&2; exit 1; }
  echo "pr: #$number ($branch) merges by itself at $sha once its required checks pass"
  exit 0
fi

branch=$(git symbolic-ref --short HEAD)
[ "$branch" != main ] || { echo "pr: on main; a pull request needs its own branch" >&2; exit 2; }
number=$(gh pr list --head "$branch" --state open --json number -q '.[0].number')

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

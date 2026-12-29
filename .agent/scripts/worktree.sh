#!/usr/bin/env bash
# The folders that builders work in: one worktree for each branch, in the main folder's .agent/worktrees/.
#
# usage: .agent/scripts/worktree.sh new BRANCH [FOLDER]        mise run worktree:new
#        .agent/scripts/worktree.sh done [--with-files] BRANCH  mise run worktree:done
#        .agent/scripts/worktree.sh keep BRANCH WHY             mise run worktree:keep
#   new   makes the branch from origin/main and its folder, named as the branch is unless FOLDER is given, with all that
#         an agent needs there. It refuses while as many branches in work have a folder as may build at once (MOST).
#   done  removes a branch's folder, never the branch, once origin/main holds it, nothing in the folder is uncommitted
#         and no heavy job runs there. What else git ignores there it lists, and then removes only --with-files.
#   keep  says why a branch that isn't in work keeps its folder: new doesn't count it, and done refuses it. An empty WHY
#         takes that back.
#
# A branch is in work while origin/main doesn't hold it, and also when it stands where main itself has stood, since
# nothing was committed on it yet. The pull requests' own merge commits tell that from a branch that was merged.
set -euo pipefail
usage() { sed -n '/^# usage:/,/^#$/p' "$0" >&2; exit 2; }
refuse() { echo "worktree: $1" >&2; exit 1; }
# How many build at once. The lead sets it by what the lanes of bounded.sh and the reviews keep up with (context/leading.md).
MOST=3
ask=${1:-}
shift || usage
main=$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")
cd "$main"

fetch() { timeout 60 git fetch --quiet origin main || refuse "origin/main couldn't be fetched, so what it holds isn't known"; }
is_merged() { git merge-base --is-ancestor "refs/heads/$1" refs/remotes/origin/main; }
is_untouched() { grep -qx "$(git rev-parse "refs/heads/$1")" < <(git rev-list --first-parent refs/remotes/origin/main); }
kept() { git config "branch.$1.kept" || true; }
# Each folder with its branch, a tab between.
folders() {
  git worktree list --porcelain | awk '/^worktree / { at = substr($0, 10) } /^branch / { print at "\t" substr($0, 19) }'
}
folder_of() { folders | awk -F'\t' -v branch="$1" '$2 == branch { print $1 }'; }

new() {
  [ $# -eq 1 ] || [ $# -eq 2 ] || usage
  local branch=$1 folder="$main/.agent/worktrees/${2:-$1}" at other busy=()
  [[ ${2:-$1} =~ ^[A-Za-z0-9_][A-Za-z0-9._-]*$ ]] || refuse "${2:-$1} isn't one folder's name; give another as FOLDER"
  git check-ref-format --branch "$branch" >/dev/null || refuse "$branch can't name a branch"
  ! git show-ref --verify --quiet "refs/heads/$branch" || refuse "there is a branch $branch already"
  [ ! -e "$folder" ] || refuse "$folder is there already"
  for settings in private-patterns.txt private-allowed.txt; do
    [ -f ".agent/$settings" ] || refuse "the main folder has no .agent/$settings to copy"
  done
  fetch
  while IFS=$'\t' read -r at other; do
    [ "$at" != "$main" ] && [ -z "$(kept "$other")" ] || continue
    if ! is_merged "$other" || is_untouched "$other"; then busy+=("$other in $at"); fi
  done < <(folders)
  if [ "${#busy[@]}" -ge "$MOST" ]; then
    printf 'worktree: in work: %s\n' "${busy[@]}" >&2
    refuse "at most $MOST build at once: end one by done, or say by keep why it stands"
  fi
  git worktree add --quiet --no-track -b "$branch" "$folder" refs/remotes/origin/main
  mkdir -p "$folder/.agent/tmp"
  cp .agent/private-patterns.txt .agent/private-allowed.txt "$folder/.agent/"
  for settings in mise.toml mise.agent.toml; do mise trust --quiet "$folder/$settings"; done
  # plant.sh builds in .state/plant/t, and says why a test's socket needs room beneath it.
  [ $((${#folder} + 36)) -le 107 ] || echo "worktree: plant can't run in a path this long; a shorter FOLDER lets it" >&2
  echo "$folder"
}

# The files that git ignores in the folder at hand, but for what a build or a script makes again: a folder that Cargo
# marks as its own, the scripts' own state, and the two private files where they are the main folder's.
others() {
  git ls-files -z --others --ignored --exclude-standard --directory | while IFS= read -r -d '' path; do
    find "./$path" \( -type d \( -exec test -f '{}/CACHEDIR.TAG' \; -o -path './.state/deny' -o -path './.state/fast' \
      -o -path './.state/plan' -o -path './.state/plant' -o -path './.state/mutants' \) -prune \) -o ! -type d -print
  done | while IFS= read -r path; do
    case "$path" in
      ./.agent/private-patterns.txt | ./.agent/private-allowed.txt) ! cmp -s "$path" "$main/$path" || continue ;;
    esac
    printf '%s\n' "${path#./}"
  done
}

CITED='^(\.agent/review|\.state/(shots|look|rec))/'
# How many files each folder holds, three levels deep, or fewer where that is more than 40 lines: none is left out.
by_folder() {
  local paths lines depth
  paths=$(cat)
  for depth in 3 2 1; do
    lines=$(awk -F/ -v depth="$depth" '
      { at = ""; for (i = 1; i < NF && i <= depth; i++) at = at $i "/"; count[at == "" ? $0 : at]++ }
      END { for (at in count) printf "  %6d  %s\n", count[at], at }' <<<"$paths")
    [ "$(wc -l <<<"$lines")" -gt 40 ] || break
  done
  sort -k2 <<<"$lines"
}

end() {
  local with_files='' branch folder left cited other
  if [ "${1:-}" = --with-files ]; then with_files=1; shift; fi
  [ $# -eq 1 ] || usage
  branch=$1
  folder=$(folder_of "$branch")
  [ -n "$folder" ] || refuse "no folder has the branch $branch"
  [ "$folder" != "$main" ] || refuse "$branch is in the main folder"
  [ -z "$(kept "$branch")" ] || refuse "$branch is kept: $(kept "$branch")"
  fetch
  is_merged "$branch" || refuse "origin/main doesn't hold $branch, $(git rev-list --count "origin/main..$branch") commits of it"
  "$main/scripts/at-rest.sh" "$folder" || refuse "$folder is in use"
  left=$(git -C "$folder" status --porcelain --untracked-files=all)
  [ -z "$left" ] || { printf '%s\n' "$left" >&2; refuse "$folder holds what isn't committed"; }
  left=$(cd "$folder" && others)
  if [ -n "$left" ]; then
    echo "worktree: $folder holds $(wc -l <<<"$left") files that git ignores and no build makes:" >&2
    cited=$(grep -E "$CITED" <<<"$left" || true)
    [ -z "$cited" ] || { echo " what a record may cite, by folder:"; by_folder <<<"$cited"; } >&2
    other=$(grep -vE "$CITED" <<<"$left" || true)
    [ -z "$other" ] || { echo " the rest, by folder:"; by_folder <<<"$other"; } >&2
    [ -n "$with_files" ] || refuse "nothing is removed; keep what is worth it, then: done --with-files $branch"
  fi
  # Without --force, so that git refuses too what changed since it was looked at.
  git worktree remove "$folder"
  echo "worktree: removed $folder; the branch $branch stays"
}

keep() {
  [ $# -eq 2 ] || usage
  git show-ref --verify --quiet "refs/heads/$1" || refuse "there is no branch $1"
  if [ -n "$2" ]; then git config "branch.$1.kept" "$2"; else git config --unset "branch.$1.kept"; fi
}

case "$ask" in
  new) new "$@" ;;
  done) end "$@" ;;
  keep) keep "$@" ;;
  *) usage ;;
esac

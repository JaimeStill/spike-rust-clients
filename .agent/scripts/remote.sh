#!/usr/bin/env bash
# Runs a command on another machine, in a build container there, on the commit at hand: for long runs of tests, which
# would hold this machine's build lane. A whole check is CI's, on the pull request's draft. What is short is quicker here,
# by `bounded.sh --light`, and what needs a screen, the experiment's own Mikoshi or this machine's files runs here too.
#
# usage: .agent/scripts/remote.sh [--limit SECONDS] COMMAND [ARGUMENT...]
#   The commit is HEAD. It is fetched there from GitHub, so it has to be pushed, and the work has to be clean.
#   Two run at once, each in its own tree with its own target folder; a third waits, for an hour at most.
#   SECONDS bounds the command once it has a slot, 1800 unless given. It may hold 20 GiB, which is counted each second.
#   `mise run check` leaves the private details out there, since what they are is known here alone: that step runs here
#   first. So do native-sound's tests on a sound server, in the light lane, where the branch touches native-sound;
#   otherwise it says that they were left out. If the folder changes under them, nothing is asked there: exit 2.
#   A tree's target folder is held to 45 GiB, before the command and after it: over that, Cargo's incremental state goes,
#   and the whole folder if that isn't enough. The log says which. With under 60 GiB free on that disk nothing starts.
#   Ended here, by a signal, the run is ended there too; and so it is when nobody asks after it for five minutes.
#   ssh that is refused, or doesn't answer, is asked again: 12 tries to begin the run, which begins once whatever their
#   number, and 60 each time it is asked after, which is while it waits, as it runs and for its end. It goes on there
#   meanwhile. The tries are five seconds apart, but the first five after "Permission denied" are one second apart, since
#   that comes now and then and has passed by the next. After the last try this says so, and ends with 75.
#   exit 75: it didn't run, or how it ended isn't known: no other machine is named, it couldn't be reached, its disk is too full, or what comes
#   before the command failed there, by the name that it says. 2: the work isn't clean or isn't pushed. 124: the time ran out. 137: the memory. Otherwise the command's own.
#
# The machine's name is private: it is read from .agent/remote-host in the main folder, which git ignores. Without that
# file nothing runs there, and all goes by bounded.sh.
set -euo pipefail
usage() { sed -n '/^# usage:/,/^#$/{/^# /p}' "$0"; }
seconds=1800 gib=20
case "${1:-}" in --help | -h) usage; exit 0 ;; --limit) seconds=${2:?--limit takes seconds}; shift 2 ;; esac
if [ $# -eq 0 ] || ! [[ $seconds =~ ^[0-9]+$ ]]; then usage >&2; exit 2; fi
here=$(cd "$(dirname "$0")" && pwd)
top=$(git rev-parse --show-toplevel)
named="$(dirname "$(git rev-parse --path-format=absolute --git-common-dir)")/.agent/remote-host"
[ -s "$named" ] || { echo "remote: no other machine is named in $named; run it here, by bounded.sh" >&2; exit 75; }
host=$(head -n 1 "$named")

[ -z "$(git -C "$top" status --porcelain)" ] || { echo "remote: the work holds what isn't committed, which the run wouldn't see" >&2; exit 2; }
sha=$(git rev-parse HEAD)
[ -n "$(git for-each-ref --contains "$sha" --count 1 refs/remotes/origin)" ] ||
  { echo "remote: ${sha:0:8} isn't on origin; push it first, by git push" >&2; exit 2; }
branch=$(git symbolic-ref --quiet --short HEAD || echo detached)
prefix=$(git rev-parse --show-prefix)

is_check=
[ "$*" != "mise run check" ] || is_check=1
command=("$@")
if [ -n "$is_check" ]; then
  "$top/scripts/check/private.sh"
  # Before the other machine's part: after it, the folder may hold another commit than the one that was checked.
  has_sound=1
  if git diff --quiet "origin/main...$sha" -- "$top/native/native-sound"; then has_sound=; fi
  if [ -n "$has_sound" ]; then
    echo "remote: the tests on a sound server, here" >&2
    (cd "$top/native" && "$here/bounded.sh" --light cargo nextest run --config-file "$top/.config/nextest.toml" --locked \
      -p native-sound --test it pipewire::)
  fi
  [ "$(git rev-parse HEAD)" = "$sha" ] && [ -z "$(git -C "$top" status --porcelain)" ] ||
    { echo "remote: the folder changed while its part ran here, which so says nothing of ${sha:0:8}" >&2; exit 2; }
  command=(env CHECK_APART=private "$@")
fi

mkdir -p "$top/.agent/tmp"
got=$(mktemp "$top/.agent/tmp/remote.XXXXXX")
# The time first, since the runs wait in the order of their names. What follows is by chance: another caller, elsewhere, may
# have this process's number in the same second, and would be told of this run as its own.
id="$(date +%s)-$(od -An -N8 -tx1 /dev/urandom | tr -d ' \n')" run=
# shellcheck disable=SC2329 # by the trap
finish() {
  last=
  [ -z "$run" ] || far 3 stop "$id" >/dev/null 2>&1 || echo "remote: it couldn't be told to end; it does so by itself in five minutes" >&2
  rm -f "$got" "$got.told"
}
last=
# What the call that failed wrote on stderr. A log is kept, and the machine's name and address aren't for it.
told_without_name() {
  sed -E "s/$(sed 's/[][\\.*^$+?(){}|/]/\\&/g' <<<"${host#*@}")/that machine/g; s/[0-9]+(\.[0-9]+){3}|[0-9a-fA-F]*(:[0-9a-fA-F]*){3,}/that address/g" "$got.told" >&2
}
# Calls the other side; what it answers goes to $got. The one place that ssh is called from. That it is refused, 255, or
# gives no answer, 124, says nothing of the run: it is asked again, `$1` times in all, and not once $last has passed.
far() {
  local tries=$1 try=1 pause code words why
  shift
  printf -v words '%q ' "$@"
  while :; do
    code=0
    timeout 60 ssh -o BatchMode=yes -o ConnectTimeout=10 -- "$host" \
      "docker exec -i -u 1000 spike-build bash -s -- $words" <"$here/remote-side.sh" >"$got" 2>"$got.told" || code=$?
    [ "$code" -ne 0 ] || return 0
    case "$code" in 124 | 255) ;; *) told_without_name; return "$code" ;; esac
    why="gave no answer" pause=5
    if grep -q "Permission denied" "$got.told"; then
      why="was refused, permission denied"
      [ "$try" -gt 5 ] || pause=1
    fi
    if [ "$try" -ge "$tries" ] || [ "$SECONDS" -gt "${last:-$SECONDS}" ]; then
      told_without_name
      echo "remote: ssh $why, the last of $try tries" >&2
      return "$code"
    fi
    [ "$try" -gt 1 ] || echo "remote: ssh $why; it is asked again, and a run there goes on" >&2
    try=$((try + 1))
    sleep "${REMOTE_PAUSE:-$pause}"
  done
}
trap finish EXIT
trap 'exit 143' TERM
trap 'exit 130' INT

run=$id
far 12 start "$id" "$sha" "$branch" "$prefix" "$seconds" "$gib" "${command[@]}" ||
  { echo "remote: the run couldn't be started; if it began all the same, it ends by itself in five minutes" >&2; exit 75; }
offset=0 state=running
# The hour for a slot, the command's own time, and half an hour for what comes before and after it.
last=$((SECONDS + seconds + ${REMOTE_AROUND:-5400}))
while [[ $state != ended* ]]; do
  [ "$SECONDS" -le "$last" ] || { echo "remote: it went on for longer than all its limits together" >&2; exit 75; }
  far 60 follow "$id" "$offset" ||
    { echo "remote: the run can't be asked after any more, so how the command ended isn't known; there it ends by itself in five minutes" >&2; exit 75; }
  read -r state <"$got" || true
  [[ $state =~ ^(running|ended\ [0-9]+)$ ]] || { echo "remote: it answered what makes no sense: $state" >&2; exit 75; }
  tail -c "+$((${#state} + 2))" "$got"
  offset=$((offset + $(stat -c %s "$got") - ${#state} - 1))
done
run=
code=${state#ended }

[ -z "$is_check" ] || [ -n "$has_sound" ] ||
  echo "remote: native-sound's tests on a sound server were left out: the branch doesn't touch it" >&2
echo "remote: ${sha:0:8} ended with $code" >&2
exit "$code"

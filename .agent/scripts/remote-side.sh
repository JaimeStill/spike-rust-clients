# shellcheck shell=bash
# The other machine's side of remote.sh, which sends it with each call; nothing of it is kept there but what a run needs.
# It runs in the build container, as a person who isn't root, and writes beneath $WORK alone.
#   start ID SHA BRANCH PREFIX SECONDS GIB COMMAND...   begins a run, once, whatever the number of calls
#   follow ID OFFSET     a line, `running` or `ended CODE`, and then what the run has said from there
#   stop ID              ends the run and all that it started
set -euo pipefail
WORK=${REMOTE_WORK:-/work}
# A slot is a tree with its own target folder, which stays where it is: Cargo builds anew what has moved.
SLOTS=(w1 w2)
# Without a word from the other side for so many seconds, a run ends: nobody waits for it.
SILENCE=300
# The longest that a run waits for a slot, in seconds.
WAIT=3600
KEPT_MIB=${REMOTE_KEPT_MIB:-102400}

# Every process of a run carries REMOTE_RUN and REMOTE_SLOT in its environment, whatever group or session it moved to,
# each with the whole path: this script's own test runs inside a run, and has slots of the same names elsewhere.
# These are the ones with the NAME=VALUE given.
processes() { grep -lzsx "$1" /proc/[0-9]*/environ 2>/dev/null | cut -d/ -f3 || true; }
end_all() {
  local pids signal
  for signal in TERM KILL KILL; do
    pids=$(processes "$1")
    [ -n "$pids" ] || return 0
    # shellcheck disable=SC2086 # one word for each
    kill -"$signal" $pids 2>/dev/null || true
    sleep 1
  done
}
# In GiB, what the processes with the NAME=VALUE given hold of their own.
held() {
  local pid
  for pid in $(processes "$1"); do cat "/proc/$pid/status" 2>/dev/null || true; done |
    awk '/^Rss(Anon|Shmem):/ { all += $2 } END { print int(all / 1048576) }'
}
# Why the run is to end though it could go on, or nothing.
unwanted() {
  [ ! -e "$1/stop" ] || { echo "it was ended"; return; }
  [ $(($(date +%s) - $(stat -c %Y "$1/alive"))) -le "$SILENCE" ] || echo "nobody has asked after it for $SILENCE seconds"
}

# Takes a slot, the one that last built this branch if it is free, in the order in which runs came. What a run whose
# supervisor died has left in it is ended first.
take_slot() {
  local run=$1 branch=$2 name order=() told='' first why asked=$SECONDS
  for name in "${SLOTS[@]}"; do
    if [ "$(cat "$WORK/slots/$name.branch" 2>/dev/null)" = "$branch" ]; then order=("$name" "${order[@]}"); else order+=("$name"); fi
  done
  while :; do
    touch "$run/waiting"
    first=$(find "$WORK/runs" -mindepth 2 -maxdepth 2 -name waiting -newermt '-30 seconds' | sort | sed -n 1p)
    if [ "$first" = "$run/waiting" ]; then
      for name in "${order[@]}"; do
        exec 9>"$WORK/slots/$name.lock"
        if flock -n 9; then
          slot=$name
          rm "$run/waiting"
          end_all "REMOTE_SLOT=$WORK/$name"
          return
        fi
      done
      exec 9>&-
    fi
    [ -n "$told" ] || { echo "remote: both slots are taken, or others wait before this one; it waits"; told=1; }
    why=$(unwanted "$run")
    [ -z "$why" ] || { echo "remote: $why"; exit 143; }
    [ $((SECONDS - asked)) -le "$WAIT" ] || { echo "remote: both slots stayed taken for $WAIT seconds"; exit 75; }
    sleep 2
  done
}

# The target folders are kept to KEPT_MIB in all: the one not used for longest goes first, and none that a run is using.
sweep() {
  local name targets=() oldest
  for name in "${SLOTS[@]}"; do [ ! -d "$WORK/$name/target" ] || targets+=("$WORK/$name/target"); done
  [ ${#targets[@]} -gt 0 ] || return 0
  mapfile -t oldest < <(for name in "${SLOTS[@]}"; do echo "$(stat -c %Y "$WORK/slots/$name.used" 2>/dev/null || echo 0) $name"; done | sort -n)
  for name in "${oldest[@]#* }"; do
    [ "$(du -scBM "${targets[@]}" 2>/dev/null | awk 'END { print int($1) }')" -gt "$KEPT_MIB" ] || return 0
    if [ "$name" = "$slot" ]; then rm -rf "${WORK:?}/$name/target"; continue; fi
    (flock -n 8 && rm -rf "${WORK:?}/$name/target") 8>"$WORK/slots/$name.lock" || true
  done
}

# What fails before the command itself says nothing of it.
unready() { echo "remote: $1 failed there, so the command didn't run"; exit 75; }

# It holds a lock in the run's folder, which `start` took for it, for as long as it lives.
supervise() {
  local id=$1 sha=$2 branch=$3 prefix=$4 seconds=$5 gib=$6 code=0 child why slot='' what="${*:7}"
  shift 6
  local run="$WORK/runs/$id"
  begun='' # Not local: the trap reads it once this has returned.
  exec >"$run/log" 2>&1 </dev/null
  # shellcheck disable=SC2064,SC2154 # with the run's name as it is now
  trap "ended=\$?; [ -n \"\$begun\" ] || [ \$ended -eq 143 ] || ended=75; rm -f '$run/waiting'; [ -e '$run/code' ] || { echo \$ended >'$run/code.new'; mv '$run/code.new' '$run/code'; }" EXIT
  take_slot "$run" "$branch"
  echo "$branch" >"$WORK/slots/$slot.branch"
  touch "$WORK/slots/$slot.used"
  export HOME="$WORK/home" TMPDIR="$WORK/tmp" PATH="$WORK/home/bin:$PATH" BOUNDED=1
  cd "$WORK/$slot" || unready "the slot's tree"
  timeout 120 git fetch --quiet origin "$sha" +refs/heads/main:refs/remotes/origin/main 9>&- 7>&- || unready "git fetch"
  git checkout --quiet --force --detach "$sha" || unready "git checkout"
  # What git ignores too, but for the target folders: an earlier run's state isn't this one's.
  git clean -fdqx --exclude=target || unready "git clean"
  for settings in mise.toml mise.agent.toml; do
    [ ! -f "$settings" ] || mise trust --quiet "$settings" || unready "mise trust"
  done
  timeout 600 mise install --quiet 9>&- 7>&- || unready "mise install"
  cd "./$prefix" || unready "cd $prefix"
  echo "remote: ${sha:0:8} in $slot, for at most $seconds s and $gib GiB: ${what:0:120}"
  begun=1
  REMOTE_RUN=$run REMOTE_SLOT=$WORK/$slot timeout --kill-after=10 "$seconds" mise exec -- "$@" 9>&- 7>&- &
  child=$!
  while kill -0 "$child" 2>/dev/null; do
    sleep 1
    why=$(unwanted "$run") code=143
    [ -n "$why" ] || [ "$(held "REMOTE_RUN=$run")" -lt "$gib" ] || { why="it holds $gib GiB, which is its limit"; code=137; }
    [ -z "$why" ] || { echo "remote: $why"; end_all "REMOTE_RUN=$run"; exit "$code"; }
  done
  code=0
  wait "$child" || code=$?
  [ "$code" -ne 124 ] || echo "remote: its $seconds seconds ran out"
  end_all "REMOTE_RUN=$run"
  touch "$WORK/slots/$slot.used"
  echo "$code" >"$run/code.new"
  mv "$run/code.new" "$run/code"
  sweep
}

start() {
  local run="$WORK/runs/$1"
  mkdir -p "$WORK/runs" "$WORK/slots"
  find "$WORK/runs" -mindepth 1 -maxdepth 1 -mtime +2 -exec rm -rf {} +
  mkdir "$run" 2>/dev/null || return 0
  : >"$run/log"
  touch "$run/alive"
  exec 7>"$run/held"
  flock 7
  { declare -p WORK SLOTS SILENCE WAIT KEPT_MIB; declare -f; echo 'set -euo pipefail; supervise "$@"'; } >"$run/side.sh"
  setsid -f bash "$run/side.sh" "$@" </dev/null >/dev/null 2>&1
}

follow() {
  local run="$WORK/runs/$1" from=$2 state=running
  touch "$run/alive"
  for _ in $(seq 75); do
    [ ! -e "$run/code" ] && [ "$(stat -c %s "$run/log")" -le "$from" ] || break
    sleep 0.2
  done
  # In this order: one that ends just now has written its code before it lets the lock go.
  if flock -n "$run/held" true && [ ! -e "$run/code" ]; then
    echo "remote: what watched over the run died; how the command ended isn't known" >>"$run/log"
    echo 75 >"$run/code"
  fi
  [ ! -e "$run/code" ] || state="ended $(cat "$run/code")"
  echo "$state"
  tail -c "+$((from + 1))" "$run/log"
}

stop() { [ ! -d "$WORK/runs/$1" ] || touch "$WORK/runs/$1/stop"; }

"$@"

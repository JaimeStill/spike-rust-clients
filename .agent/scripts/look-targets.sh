# shellcheck shell=bash disable=SC2016
# What `mise run look` can open, one line each: target NAME BUILD RUN
#
# BUILD runs first, from the repository's root, with your own environment; run cargo by
# .agent/scripts/bounded.sh, which holds the build lock every worktree shares, and bounds its memory. It may
# be empty. RUN starts the program inside the private session, from the same place, where only /tmp
# can be written, HOME is empty, and the only files of yours are this checkout's and .agent/scratch.
# Both are bash.
#
# A program reads what to show from its environment, which RUN may also pass on as arguments:
#   LOOK_SCREEN   the screen to open, by name, on fixture data. Exit with an error if unknown.
#   LOOK_THEME    light or dark
#   anything set with `--env NAME=VALUE`, for other state
# It opens one window, takes the size the compositor gives, and comes to rest: look captures once
# the picture holds still, and fails if it never does.
#
# WGPU_BACKEND=gl and LIBGL_ALWAYS_SOFTWARE=1 are set. RUN overrides either: env WGPU_BACKEND=vulkan ...
#
# Targets for this machine only go in .agent/look-targets.sh, in the same form.

# shellcheck disable=SC2016 # look's own shell expands the lock's path
target own \
  'cd bakeoff/own && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked --release -j 8' \
  'exec bakeoff/own/target/release/bakeoff-own'

target iced \
  'cd bakeoff/iced && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --release --locked -j 8' \
  'exec bakeoff/iced/target/release/bakeoff-iced'

# The same program with Iced's profiler, for bakeoff/iced/README.md.
target iced-measure \
  'cd bakeoff/iced && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --release --locked -j 8 --features measure --target-dir target/measure' \
  'exec bakeoff/iced/target/measure/release/bakeoff-iced'

target egui \
  'cd bakeoff/egui && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked --release -j 8' \
  'exec bakeoff/egui/target/release/bakeoff-egui'

target egui-as-shipped \
  'cd bakeoff/egui && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked --release --example as-shipped -j 8' \
  'exec bakeoff/egui/target/release/examples/as-shipped'

target gpui \
  '"$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build -j 8 --release --locked --target-dir bakeoff/gpui/target --manifest-path bakeoff/gpui/Cargo.toml' \
  'bakeoff/gpui/target/release/bakeoff-gpui'
target gpui-measure \
  '"$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build -j 8 --release --locked --features measure --target-dir bakeoff/gpui/target/measure --manifest-path bakeoff/gpui/Cargo.toml' \
  'bakeoff/gpui/target/measure/release/bakeoff-gpui'

# The client's own screen on a made-up service. mikoshi/mikoshi-preview/src/lib.rs says what it reads.
target preview \
  'cd mikoshi && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked --release -p mikoshi-preview -j 8' \
  'exec target/release/mikoshi-preview'

# The same without building it, for .agent/scripts/measure-demo.sh, which holds the build lock.
target preview-built '' 'exec target/release/mikoshi-preview'

# The same with no accessibility tool listening at first, for BENCH=connect.
target preview-built-unheard '' \
  'gdbus call --session --dest org.a11y.Bus --object-path /org/a11y/bus --method org.freedesktop.DBus.Properties.Set org.a11y.Status IsEnabled "<false>" >/dev/null; exec target/release/mikoshi-preview'

# The client on this experiment's own Mikoshi, with its folders in the session's /tmp.
target app \
  'cd mikoshi && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked -p mikoshi-app -j 8' \
  'export XDG_CONFIG_HOME=/tmp/m/config XDG_STATE_HOME=/tmp/m/state XDG_CACHE_HOME=/tmp/m/cache XDG_DATA_HOME=/tmp/m/data; exec target/debug/mikoshi-app'

# The same, launched again once the first closes, on the same folders: what the first chose, the second shows.
target app-restart \
  'cd mikoshi && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked -p mikoshi-app -j 8' \
  'export XDG_CONFIG_HOME=/tmp/m/config XDG_STATE_HOME=/tmp/m/state XDG_CACHE_HOME=/tmp/m/cache XDG_DATA_HOME=/tmp/m/data; target/debug/mikoshi-app; echo "first closed: $?"; cat /tmp/m/config/mikoshi/settings.json; exec target/debug/mikoshi-app'

# The host's request to stop: SIGTERM to the first launch, 15 s in, which steps fill with a choice. It has to end
# as a closed window does (exit 0, its claim let go, the choice on disk), or the run fails; then a second launch
# shows the choice.
target app-signal \
  'cd mikoshi && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked -p mikoshi-app -j 8' \
  'export XDG_CONFIG_HOME=/tmp/m/config XDG_STATE_HOME=/tmp/m/state XDG_CACHE_HOME=/tmp/m/cache XDG_DATA_HOME=/tmp/m/data
   target/debug/mikoshi-app & first=$!
   sleep 15; kill -TERM "$first"; status=0; wait "$first" || status=$?
   echo "first ended on SIGTERM: $status"; cat /tmp/m/config/mikoshi/settings.json; echo
   [ "$status" -eq 0 ] || { echo "SIGTERM did not shut down through the coordinator" >&2; exit 1; }
   [ ! -e /tmp/m/state/mikoshi/instance.sock ] || { echo "the claim was not let go of" >&2; exit 1; }
   grep -q "\"scheme\": \"dark\"" /tmp/m/config/mikoshi/settings.json || { echo "the choice was not written" >&2; exit 1; }
   exec target/debug/mikoshi-app'

# A second launch brings the running window to the front (xdg-activation), in view and from another workspace,
# and a launch without a token only asks for attention; the script says each outcome and fails on the first miss.
target app-raise \
  'cd mikoshi && "$(git rev-parse --show-toplevel)/.agent/scripts/bounded.sh" cargo build --locked -p mikoshi-app -j 8' \
  'exec sh .agent/scripts/look-raise.sh'

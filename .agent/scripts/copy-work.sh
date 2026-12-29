#!/usr/bin/env bash
# The one way to copy the work, to build or change it elsewhere: mutants.sh and plant.sh copy by it, and so does a
# reviewer who wants a copy to try things in. The work is what git would commit of this checkout as it stands: what
# isn't committed yet and new files with it, and nothing git ignores. The copy's own two settings files for mise are
# trusted, so that its tools run there: copy only work whose settings may run on this machine.
#
# usage: .agent/scripts/copy-work.sh DEST
#   Afterwards DEST holds the work's files and nothing else: whatever else is in it is deleted. So DEST has to be new,
#   empty, or an earlier copy, which the list beside it, DEST.files, shows. Keep it in .state/ or .agent/scratch/, and
#   its build output out of it: CARGO_TARGET_DIR, one kept beside it, builds only what changed since the last copy.
#
# A file is copied when its content differs, and dated now. With the work's own dates (rsync -a), Cargo took the build
# of a fault for a build of the file it was put back to, and ran the tests on the fault (issue 53).
set -euo pipefail
[[ $# -eq 1 && $1 != -* ]] || { sed -n '/^# usage:/,/^#$/p' "$0" >&2; exit 2; }
dest=$(realpath -m "$1")
files="$dest.files"
if [ -n "$(ls -A "$dest" 2>/dev/null)" ] && [ ! -f "$files" ]; then
  echo "copy-work: $dest holds files and isn't an earlier copy; remove it, or name another" >&2
  exit 2
fi
cd "$(git rev-parse --show-toplevel)"
if [[ "$dest/" == "$PWD/"* ]] && ! git check-ignore -q "$dest"; then
  echo "copy-work: git doesn't ignore $dest, so the copy would be part of the work; put it in .state/ or .agent/scratch/" >&2
  exit 2
fi
mkdir -p "$dest"
# A file deleted and not yet committed is still listed by git, and isn't there to copy.
git ls-files -z --cached --others --exclude-standard | while IFS= read -r -d '' path; do
  if [ -e "$path" ] || [ -L "$path" ]; then printf '%s\0' "$path"; fi
done | LC_ALL=C sort -z >"$files"
(
  cd "$dest"
  find . ! -type d -printf '%P\0' | LC_ALL=C sort -z | LC_ALL=C comm -z -23 - "$files" | xargs -0r rm -f --
  find . -mindepth 1 -type d -empty -delete
)
rsync -rlpD --checksum --from0 --files-from="$files" ./ "$dest/"
# Untrusted, every tool that mise stands before, python3 among them, refuses to run in the copy: a planted fault, and the
# code of a capture, never went in. Each file is trusted by its name, and nothing above the copy or below it.
if command -v mise >/dev/null; then
  for settings in mise.toml mise.agent.toml; do
    if [ -f "$dest/$settings" ]; then mise trust --quiet "$dest/$settings"; fi
  done
fi

#!/usr/bin/env bash
# Stands in for a C compiler and its archiver, for targets.sh: it leaves an empty file where they would leave an object
# or a library. Clippy for another system needs a build script such as aws-lc's to end, and never links what it made.
# It writes only in the build script's own folder under target/, which cargo names in OUT_DIR.
leave() {
  case "$(realpath -m "$1")" in
    "$(realpath -m "${OUT_DIR:?no build script runs this}")"/*) : >"$1" ;;
    *) echo "no_c: $1 isn't under $OUT_DIR" >&2; exit 1 ;;
  esac
}
for word in "$@"; do
  case "$word" in
    -E) exec cc -E "${@: -1}" ;;
    -Fo* | /Fo*) leave "${word:3}" ;;
    -out:* | -OUT:* | /OUT:* | /out:*) leave "${word:5}" ;;
    *.a) leave "$word" ;;
  esac
  [ "${last:-}" != -o ] || leave "$word"
  last=$word
done

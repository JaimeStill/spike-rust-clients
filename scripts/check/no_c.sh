#!/usr/bin/env bash
# Stands in for a C compiler and its archiver, for targets.sh: it leaves an empty file where they would leave an object
# or a library. Clippy for another system needs a build script such as aws-lc's to end, and never links what it made.
for word in "$@"; do
  case "$word" in
    -E) exec cc -E "${@: -1}" ;;
    -Fo* | /Fo*) : >"${word:3}" ;;
    -out:* | -OUT:* | /OUT:* | /out:*) : >"${word:5}" ;;
    *.a) : >"$word" ;;
  esac
  [ "${last:-}" != -o ] || : >"$word"
  last=$word
done

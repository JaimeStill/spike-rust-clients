#!/usr/bin/env bash
# Refuses private network details and key material in tracked or staged files.
# The machine-specific names are in .agent/private-patterns.txt, which is never committed. Beside it,
# .agent/private-allowed.txt may list whole lines that match by chance, such as a public crate's name.
# A tracked exception would give the private name away.
# The text search skips binary files, so a crash dump, which holds a program's memory, and any file over
# 1 MiB are refused by name and size.
set -euo pipefail
cd "$(dirname "$0")/.."

generic='-----BEGIN [A-Z ]*(PRIVATE KEY|CERTIFICATE)-----|\b10\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\b|\b192\.168\.[0-9]{1,3}\.[0-9]{1,3}\b|\b172\.(1[6-9]|2[0-9]|3[01])\.[0-9]{1,3}\.[0-9]{1,3}\b|\b100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.[0-9]{1,3}\.[0-9]{1,3}\b|[a-z0-9-]+\.ts\.net\b|AGE-SECRET-KEY-'
found=0

search() {
  if git grep --cached -nIiE "$@" -- ':!scripts/lint-private.sh'; then found=1; fi
}

search_names() {
  local allowed=.agent/private-allowed.txt matches before skipped status=0
  [ -f "$allowed" ] || allowed=/dev/null
  matches="$(git grep --cached -nIiE -f .agent/private-patterns.txt -- ':!scripts/lint-private.sh')" || status=$?
  if [ "$status" -gt 1 ]; then exit "$status"; fi
  before="$(grep -c . <<<"$matches" || true)"
  matches="$(awk 'FILENAME != "-" { allowed[$0]; next }
    { line = $0; sub(/^[^:]*:[0-9]+:/, "", line); if (!(line in allowed)) print }' \
    "$allowed" - <<<"$matches" | sed '/^$/d')"
  skipped=$((before - $(grep -c . <<<"$matches" || true)))
  if [ "$skipped" -gt 0 ]; then echo "lint-private: $skipped allowed lines skipped" >&2; fi
  if [ -n "$matches" ]; then
    echo "$matches"
    found=1
  fi
}

search_dumps_and_large() {
  local matches
  matches="$(git ls-files -s | awk '{ print $2, substr($0, index($0, "\t") + 1) }' |
    git cat-file --batch-check='%(objectsize) %(rest)' |
    awk '{ size = $1; sub(/^[0-9]+ /, "") }
      size > 1048576 || /(^|\/)core(\.[0-9]+)?$/ || /\.(core|dmp)$/ { print $0 ": " size " bytes" }')"
  if [ -n "$matches" ]; then
    echo "$matches"
    found=1
  fi
}

search -e "$generic"
search_dumps_and_large
if [ -s .agent/private-patterns.txt ]; then
  search_names
elif [ -z "${CI:-}" ]; then
  echo "lint-private: .agent/private-patterns.txt is missing" >&2
  exit 1
fi

if [ "$found" -ne 0 ]; then
  echo "lint-private: private details, crash dumps, or large files found above" >&2
  exit 1
fi

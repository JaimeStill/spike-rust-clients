#!/usr/bin/env bash
# Refuses private network details and key material in tracked or staged files.
# The machine-specific names are in .agent/private-patterns.txt, which is never committed.
set -euo pipefail
cd "$(dirname "$0")/.."

generic='-----BEGIN [A-Z ]*(PRIVATE KEY|CERTIFICATE)-----|\b10\.[0-9]{1,3}\.[0-9]{1,3}\.[0-9]{1,3}\b|\b192\.168\.[0-9]{1,3}\.[0-9]{1,3}\b|\b172\.(1[6-9]|2[0-9]|3[01])\.[0-9]{1,3}\.[0-9]{1,3}\b|\b100\.(6[4-9]|[7-9][0-9]|1[01][0-9]|12[0-7])\.[0-9]{1,3}\.[0-9]{1,3}\b|[a-z0-9-]+\.ts\.net\b|AGE-SECRET-KEY-'
found=0

search() {
  if git grep --cached -nIiE "$@" -- ':!scripts/lint-private.sh'; then found=1; fi
}

search -e "$generic"
if [ -s .agent/private-patterns.txt ]; then
  search -f .agent/private-patterns.txt
elif [ -z "${CI:-}" ]; then
  echo "lint-private: .agent/private-patterns.txt is missing" >&2
  exit 1
fi

if [ "$found" -ne 0 ]; then
  echo "lint-private: private details found above" >&2
  exit 1
fi

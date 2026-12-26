#!/usr/bin/env bash
# Refuses a curly apostrophe between two letters in the code, as in "don’t": what a person reads has the straight one, which
# most of the client's words, the web client's, and what the service says all have. One that ends a quotation is free.
# Part of the check's format step.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck disable=SC2016 # Perl expands them.
found=$(git ls-files -z --cached --others --exclude-standard -- '*.rs' |
  xargs -0 perl -CSD -Mutf8 -ne 'print "$ARGV:$.\n" if /[a-z](?:\\u\{2019\}|\x{2019})[a-z]/i; close ARGV if eof')
if [ -n "$found" ]; then
  echo "apostrophes: a curly one, where the client's words have a straight one:" >&2
  echo "$found" >&2
  exit 1
fi

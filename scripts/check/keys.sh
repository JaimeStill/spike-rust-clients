#!/usr/bin/env bash
# Refuses a test that presses a text key of one system by hand: A, C, V or X with another key held. A Mac holds Command for
# them where others hold Control, so such a test passes on one and fails on the other. The driver has `select_all()` and
# `copy()`, and `COMMAND` for the key that is held. Part of the check's format step.
set -euo pipefail
cd "$(dirname "$0")/../.."
# shellcheck disable=SC2016 # Perl expands them.
found=$(git ls-files -z --cached --others --exclude-standard -- 'native/*/tests/*.rs' 'mikoshi/*/tests/*.rs' |
  xargs -0 perl -0777 -ne '
    while (/\b(?:press|key)\(\s*(?:&mut\s+)?(?:\w+,\s*)?Key::Char\(.[acvx].\),\s*+(?!Modifiers::NONE|\w+::COMMAND)/g) {
      my $line = 1 + (substr($_, 0, $-[0]) =~ tr/\n//);
      print "$ARGV:$line\n";
    }')
if [ -n "$found" ]; then
  echo "keys: a text key pressed by hand, which each system holds another key for; use the driver's select_all(), copy() or COMMAND:" >&2
  echo "$found" >&2
  exit 1
fi

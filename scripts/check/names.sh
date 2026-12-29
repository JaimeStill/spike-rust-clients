#!/usr/bin/env bash
# What a source file may not name, so that the layers stay apart where no manifest shows it. It reads text alone, in under
# a second, so that the check while working runs it always; deps.sh runs it for the whole check. It refuses:
# - native-surface naming more of native-interface than a press and ARIA's words (surface_names.py);
# - the rules of a window, native-interaction, naming a backend or what shows them (rules_names.py);
# - a file in native/ naming mikoshi/ by a path, include!, #[path], or a link.
set -euo pipefail
echo "== native: the surface knows no page" >&2
python3 -I scripts/check/surface_names.py native/native-surface/src

echo "== native: the rules of a window name no backend and nothing that shows them" >&2
python3 -I scripts/check/rules_names.py native/native-interaction/src

echo "== native: no file names mikoshi/" >&2
named=$(grep -rnIE '\.\./mikoshi|mikoshi/|include(_str|_bytes)?!\([^)]*mikoshi|#\[path[^]]*mikoshi' native || true)
links=$(find native -type l -lname '*mikoshi*')
if [ -n "$named$links" ]; then
  printf 'names: a platform file names the app'"'"'s folder:\n%s\n%s\n' "$named" "$links" >&2
  exit 1
fi

#!/usr/bin/env bash
# The check's step for scripts and workflows: shellcheck, that each Python script parses, and actionlint.
set -euo pipefail
cd "$(dirname "$0")/../.."
shellcheck scripts/*.sh scripts/check/*.sh scripts/hooks/* .agent/scripts/*.sh
find mise-tasks .agent/mise-tasks -type f -exec shellcheck {} +
python3 -c 'import ast, sys; [ast.parse(open(f).read(), f) for f in sys.argv[1:]]' .agent/scripts/*.py .agent/scripts/tokens/*.py native/native-tokens/tools/*.py
actionlint

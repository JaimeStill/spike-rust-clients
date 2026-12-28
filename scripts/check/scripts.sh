#!/usr/bin/env bash
# The check's step for scripts and workflows: shellcheck, that each Python script parses, actionlint, and the plan's
# table, scripts/check/test_plan.py, with the tests beside it, whose fixtures go under .state/plan, unless PLAN_TABLE=skip.
set -euo pipefail
cd "$(dirname "$0")/../.."
shellcheck scripts/*.sh scripts/check/*.sh scripts/ci/*.sh bakeoff/egui-android/ci/*.sh scripts/hooks/* .agent/scripts/*.sh
find mise-tasks .agent/mise-tasks -type f -exec shellcheck {} +
python3 -c 'import ast, sys; [ast.parse(open(f).read(), f) for f in sys.argv[1:]]' .agent/scripts/*.py .agent/scripts/tokens/*.py native/native-tokens/tools/*.py
actionlint
[ "${PLAN_TABLE:-}" != skip ] || exit 0
mkdir -p .state/plan
TMPDIR="$PWD/.state/plan" timeout 300 python3 -I -B -m unittest discover -s scripts/check -p 'test_*.py'

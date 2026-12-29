#!/usr/bin/env bash
# CI's step for a service whose certificate the system itself comes to trust: one test, on each desktop system, which adds
# an authority made for the run to what the system trusts, and takes it out again. It refuses any machine but a runner
# that GitHub hosts, and so does the test itself. `mise run check` leaves it out.
# See mikoshi/mikoshi-domain/tests/it/trust/.
#
# usage: scripts/check/trust.sh PLAN   the lines scripts/check/touched.py prints, in a file; nothing runs unless they
#   name mikoshi-domain, whose test it is, or all
set -euo pipefail
[ $# -eq 1 ] || { sed -n '/^# usage:/,/^set /{/^#/p}' "$0" >&2; exit 2; }
[ "${GITHUB_ACTIONS:-}" = true ] && [ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] ||
  { echo "trust: it changes what the system trusts, so it runs on a GitHub runner alone" >&2; exit 2; }
grep -qE '^all$|^(crate|dependent) mikoshi mikoshi-domain$' "$1" || { echo "trust: nothing to do" >&2; exit 0; }
cd "$(dirname "$0")/../../mikoshi"
# Without what CHECK_EXCLUDE names, as in the step before: another choice of packages has other features, and is built anew. After
# a plan of all these are the same packages; after one that names some, a small crate is built again. nextest fails where the
# filter finds no test, as after a change of its name.
exclude=()
for crate in ${CHECK_EXCLUDE:-}; do exclude+=(--exclude "$crate"); done
TRUST_STORE_MAY_CHANGE=yes cargo nextest run --workspace ${exclude[@]+"${exclude[@]}"} --locked --config-file ../.config/nextest.toml \
  --run-ignored only --no-capture \
  -E 'package(mikoshi-domain) and test(=trust::an_authority_that_the_system_comes_to_trust_is_read_until_it_is_taken_out_again)'

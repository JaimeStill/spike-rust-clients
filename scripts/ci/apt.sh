#!/usr/bin/env bash
# Installs packages of the system's on CI's Ubuntu: apt.sh PACKAGE...
# What it downloads is held to a time, and tried three times. The runner asks Azure's mirror first, which gave 142 MB at
# 143 kB/s on 2026-12-28 and took 18 minutes for what takes 30 seconds. apt goes to the next mirror only from one that fails,
# not from a slow one, so after the first try Azure's leaves the runner's list. What came whole is kept from one try to the
# next. apt holds every package to Ubuntu's signed list, whichever mirror it is from.
set -euo pipefail
mirrors=${APT_MIRRORS:-/etc/apt/apt-mirrors.txt}
install=(apt-get install -qy --no-install-recommends)
for try in 1 2 3; do
  if sudo timeout --kill-after=10 60 apt-get update -q &&
    sudo timeout --kill-after=10 120 "${install[@]}" --download-only "$@"; then
    exec sudo "${install[@]}" --no-download "$@"
  fi
  echo "apt: try $try got not all of it in its time" >&2
  [ ! -f "$mirrors" ] || sudo sed -i /azure/d "$mirrors"
done
exit 1

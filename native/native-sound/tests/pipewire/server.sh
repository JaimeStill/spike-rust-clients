#!/usr/bin/env bash
# Starts the server that speaks PulseAudio's protocol, once more after a test has ended it, and leaves it running.
set -euo pipefail
pipewire-pulse &

#!/usr/bin/env bash
# Starts the server that speaks PulseAudio's protocol, once more after a test has ended it, and leaves it running.
set -euo pipefail
# It logs each time that a stream had no more for it: what the player is asked never to let happen.
PIPEWIRE_DEBUG=mod.protocol-pulse:3 pipewire-pulse 2>>/tmp/pulse.log &

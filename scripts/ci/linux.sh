#!/usr/bin/env bash
# Installs, on CI's Ubuntu, what native-video-helper is built with and what its tests play by, and a graphics card in
# software for native-egui's tests of what the card paints: in the versions that the runner's own system has. No package of
# ours holds any of it. See docs/decisions/0012-media.md
set -euo pipefail
sudo apt-get update -q
sudo apt-get install -qy --no-install-recommends \
  libgstreamer1.0-dev libgstreamer-plugins-base1.0-dev \
  gstreamer1.0-plugins-base gstreamer1.0-plugins-good gstreamer1.0-plugins-bad gstreamer1.0-libav \
  mesa-vulkan-drivers

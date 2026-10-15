#!/bin/bash
set -euo pipefail
probe_root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$probe_root/fixtures"
python --version
cmake --version
clang --version
xcrun --sdk macosx --show-sdk-path
colcon build --base-paths src --event-handlers console_direct+ \
  --cmake-args "-DPython_EXECUTABLE=$(command -v python)" \
  "-DPython3_EXECUTABLE=$(command -v python)" \
  -DPython_FIND_VIRTUALENV=ONLY -DPython3_FIND_VIRTUALENV=ONLY

#!/bin/bash
set -eo pipefail
probe_root="$(cd "$(dirname "$0")/.." && pwd)"
source "$probe_root/fixtures/install/local_setup.bash"
exec python "$probe_root/scripts/custom_probe.py" \
  --namespace "native_probe_$1" --output "$probe_root/evidence/custom-$1"

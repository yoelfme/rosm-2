#!/usr/bin/env bash
# Disposable Linux reference instrumentation; never the native app launcher.
set -euo pipefail
repo_root=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)
plan_name=${1:?Pass a plan filename within experiments/reference-calibration}
output_name=${2:?Pass a new output directory name}
[[ "$plan_name" != */* && "$output_name" != */* ]] || { echo 'Use simple filenames/directory names' >&2; exit 2; }
shift 2
mkdir -p "$repo_root/.reference/calibration-runs"
docker run --rm --init --platform linux/arm64 --shm-size=1g \
  --name rosm-2-calibration-run --label org.rosm2.purpose=reference-calibration \
  --mount "type=bind,source=$repo_root/experiments/reference-calibration,target=/calibration-tools,readonly" \
  --mount "type=bind,source=$repo_root/experiments/sensor-frame-reference,target=/frame-tools,readonly" \
  --mount "type=bind,source=$repo_root/.reference/calibration-build,target=/calibration-build,readonly" \
  --mount "type=bind,source=$repo_root/.reference/calibration-runs,target=/evidence" \
  sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3 \
  bash -c 'source /opt/ros/jazzy/setup.bash; export ROS_DOMAIN_ID=73; exec python3 /calibration-tools/run.py --plan "/calibration-tools/$1" --output "/evidence/$2" "${@:3}"' \
  bash "$plan_name" "$output_name" "$@"

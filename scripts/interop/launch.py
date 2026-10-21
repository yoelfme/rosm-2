#!/usr/bin/env python3
"""Launch one independently built role, also usable on a future separate LAN peer."""

import argparse
import json
from pathlib import Path
import subprocess

from build import ROOT, runtime_environment

p = argparse.ArgumentParser()
p.add_argument("--prefix", type=Path, required=True)
p.add_argument("--build", type=Path, required=True)
p.add_argument("--output", type=Path, required=True)
p.add_argument("--role", choices=["a", "b"], required=True)
p.add_argument("--case", required=True)
p.add_argument("--domain", type=int, required=True)
p.add_argument(
    "--discovery-range", choices=["LOCALHOST", "SUBNET"], default="LOCALHOST"
)
p.add_argument("--cpp", action="store_true")
a = p.parse_args()
prefix = a.prefix.resolve()
overlay = a.build.resolve()
output = a.output.resolve()
output.mkdir(parents=True, exist_ok=False)
env = runtime_environment(prefix, overlay, a.domain)
env["ROS_AUTOMATIC_DISCOVERY_RANGE"] = a.discovery_range
env["ROS_LOG_DIR"] = str(output / "ros-logs")
python = (
    prefix / "bin/python"
    if (prefix / "bin/python").exists()
    else Path("/usr/bin/python3")
)
cmd = (
    [str(overlay / "install/rosm_interop_peer/lib/rosm_interop_peer/peer")]
    if a.cpp
    else [str(python), str(ROOT / "scripts/interop/peer.py")]
)
cmd += [
    "--role",
    a.role,
    "--peer",
    "b" if a.role == "a" else "a",
    "--case",
    a.case,
    "--count",
    "10000",
]
(output / "command.json").write_text(
    json.dumps(
        {
            "argv": cmd,
            "environment": env,
            "cwd": str(ROOT),
            "scope": "fixture execution; independent LAN qualification requires topology evidence",
        },
        indent=2,
    )
)
with (output / "stdout.jsonl").open("wb") as out, (output / "stderr").open("wb") as err:
    r = subprocess.run(cmd, cwd=ROOT, env=env, stdout=out, stderr=err, timeout=150)
(output / "exit.json").write_text(json.dumps({"returncode": r.returncode}))
raise SystemExit(r.returncode)

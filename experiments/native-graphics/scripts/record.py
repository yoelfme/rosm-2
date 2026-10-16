"""Bounded command recorder for this disposable experiment (host Python)."""
import argparse
import datetime as dt
import json
import os
from pathlib import Path
import signal
import shutil
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parents[1]
EVIDENCE = ROOT / "evidence"
EVIDENCE.mkdir(exist_ok=True)
parser = argparse.ArgumentParser()
parser.add_argument("label")
parser.add_argument("--timeout", type=int, default=600)
parser.add_argument("command", nargs=argparse.REMAINDER)
args = parser.parse_args()
command = args.command
if command and command[0] == "--":
    command = command[1:]
if not command:
    parser.error("a command is required")
budget_path = EVIDENCE / "budget.json"
if not budget_path.exists():
    start = time.time()
    budget_path.write_text(json.dumps({"start_epoch": start, "start_utc": dt.datetime.fromtimestamp(start, dt.timezone.utc).isoformat(), "maximum_seconds": 7200}, indent=2) + "\n")
budget = json.loads(budget_path.read_text())
remaining = budget["start_epoch"] + budget["maximum_seconds"] - time.time()
if remaining <= 0:
    sys.exit("Experiment time cap reached; do not start another candidate command.")
env = os.environ.copy()
env["CARGO_HOME"] = str(ROOT / ".local/cargo")
env["CARGO_TARGET_DIR"] = str(ROOT / ".local/target")
env["CARGO_BUILD_JOBS"] = "6"
env.update({"PIXI_CACHE_DIR": str(ROOT / ".local/cache/pixi"), "RATTLER_CACHE_DIR": str(ROOT / ".local/cache/rattler"), "PIXI_HOME": str(ROOT / ".local/pixi-home"), "ROS_LOG_DIR": str(ROOT / ".local/ros-logs"), "ROS_HOME": str(ROOT / ".local/ros-home")})
log_path = EVIDENCE / f"{args.label}.log"
started = time.time()
timed_out = False
disk_stopped = False
with log_path.open("w") as log:
    proc = subprocess.Popen(command, cwd=ROOT, env=env, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    try:
        deadline = time.monotonic() + min(args.timeout, remaining)
        while proc.poll() is None:
            if shutil.disk_usage(ROOT).free < 4 * 1024**3:
                disk_stopped = True
                raise subprocess.TimeoutExpired(command, time.time() - started)
            if time.monotonic() >= deadline:
                raise subprocess.TimeoutExpired(command, time.time() - started)
            try:
                proc.wait(timeout=1)
            except subprocess.TimeoutExpired:
                pass
        code = proc.returncode
    except subprocess.TimeoutExpired:
        timed_out = not disk_stopped
        os.killpg(proc.pid, signal.SIGTERM)
        try:
            proc.wait(timeout=5)
        except subprocess.TimeoutExpired:
            os.killpg(proc.pid, signal.SIGKILL)
            proc.wait()
        code = 125 if disk_stopped else 124
record = {"label": args.label, "command": command, "cwd": str(ROOT), "started_utc": dt.datetime.fromtimestamp(started, dt.timezone.utc).isoformat(), "duration_seconds": round(time.time() - started, 3), "exit_code": code, "timed_out": timed_out, "log": str(log_path.relative_to(ROOT))}
record['disk_stopped'] = disk_stopped
with (EVIDENCE / "commands.jsonl").open("a") as out:
    out.write(json.dumps(record) + "\n")
print(json.dumps(record, indent=2))
print(log_path.read_text(errors="replace")[-5000:])
sys.exit(code)

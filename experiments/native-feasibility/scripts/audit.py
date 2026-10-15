"""Read-only closeout observations for the bounded runtime experiment."""
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import time
import datetime as dt

root = Path(__file__).resolve().parents[1]
os.chdir(root)
before = json.loads(Path("evidence/custom-source-before-build.json").read_text())
assert all(hashlib.sha256(Path(p).read_bytes()).hexdigest() == sha for p, sha in before.items() if p != "scripts/custom_probe.py")
repair = json.loads(Path("evidence/cleanup-repair.json").read_text())
assert before["scripts/custom_probe.py"] == repair["before_runner_sha256"]
assert hashlib.sha256(Path("scripts/custom_probe.py").read_bytes()).hexdigest() == repair["after_runner_sha256"]
ordinary = [json.loads(Path(f"evidence/ordinary-{i}/result.json").read_text()) for i in (1, 2)]
custom = [json.loads(Path(f"evidence/custom-{i}/summary.json").read_text()) for i in (3, 4)]
assert all(row["status"] == "passed" for row in ordinary + custom)
assert custom[0]["source_sha256"] == custom[1]["source_sha256"]
assert custom[1]["cwd"] == str(root / ".local/repeat-cwd")
binary_paths = sorted(p for p in Path("fixtures/install/rosm_probe_interfaces").rglob("*") if p.suffix in (".so", ".dylib") and p.is_file())
architecture = {str(p): subprocess.check_output(["file", str(p)], text=True).strip() for p in binary_paths}
assert binary_paths and all("arm64" in value for value in architecture.values())
known_pids = set()
for i in (1, 2):
    peer = json.loads(Path(f"evidence/ordinary-{i}/peer-result.json").read_text())
    for p in peer["processes"] + ordinary[i - 1]["processes"]:
        assert p["exit_code"] == 0
        known_pids.add(p["pid"])
for i in (1, 2, 3, 4):
    summary = json.loads(Path(f"evidence/custom-{i}/summary.json").read_text())
    assert summary["client_cleanup_exit_code"] == summary["launch_cleanup_exit_code"] == 0
    known_pids.update((summary["client_pid"], summary["launch_pid"]))
    launch_log = Path(f"evidence/custom-{i}/launch.log").read_text()
    known_pids.update(map(int, re.findall(r"process started with pid \[(\d+)\]", launch_log)))
    if i in (3, 4):
        assert "process has finished cleanly" in launch_log
        assert "process has died" not in launch_log and "Traceback" not in launch_log
ps = subprocess.check_output(["ps", "-axo", "pid=,command="], text=True)
remaining = [line for line in ps.splitlines() if line.strip() and int(line.split()[0]) in known_pids]
assert not remaining, remaining
budget = json.loads(Path("evidence/budget.json").read_text())
cache = Path("fixtures/build/rosm_probe_interfaces/CMakeCache.txt").read_text()
toolchain = [line for line in cache.splitlines() if re.match(r"(CMAKE_(C|CXX)_COMPILER|CMAKE_OSX_(ARCHITECTURES|SYSROOT)|Python3_EXECUTABLE):", line)]
elapsed = time.time() - budget["start_epoch"]
report = {"status": "passed", "audit_utc": dt.datetime.now(dt.timezone.utc).isoformat(), "elapsed_since_first_install_seconds": round(elapsed, 3), "budget_seconds": budget["maximum_seconds"], "custom_source_unchanged": True, "generated_binary_architectures": architecture, "cmake_toolchain": toolchain, "ordinary_runs": [{"received_sequences": p["received_sequences"], "service_response": p["service_response"], "duration_seconds": p["duration_seconds"]} for p in ordinary], "custom_runs": [{"status": p["status"], "cwd": p["cwd"], "runtime_seconds_before_cleanup": p["runtime_seconds_before_cleanup"], "observations": [e for e in p["client_events"] if e["event"].endswith("_pass")]} for p in custom], "owned_pids_checked": sorted(known_pids), "owned_pids_remaining": remaining, "free_bytes_after": shutil.disk_usage(root).free, "directory_disk_usage_kib": subprocess.check_output(["du", "-sk", ".pixi", ".local", "fixtures"], text=True), "active_developer_directory": subprocess.check_output(["xcode-select", "-p"], text=True).strip()}
assert elapsed <= budget["maximum_seconds"]
Path("evidence/final-audit.json").write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps({k: v for k, v in report.items() if k not in ("generated_binary_architectures", "custom_runs")}, indent=2))

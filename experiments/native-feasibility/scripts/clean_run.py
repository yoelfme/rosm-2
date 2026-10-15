"""Repeat from a different cwd with an explicit minimal parent environment."""
import json
import os
from pathlib import Path
import sys

root = Path(__file__).resolve().parents[1]
outside = root / ".local/repeat-cwd"
outside.mkdir(exist_ok=True)
temporary = root / ".local/tmp"
temporary.mkdir(exist_ok=True)
environment = {
    "HOME": os.environ["HOME"],
    "PATH": "/usr/bin:/bin:/usr/sbin:/sbin",
    "LANG": "en_US.UTF-8",
    "TMPDIR": str(temporary),
    "PIXI_CACHE_DIR": str(root / ".local/cache/pixi"),
    "RATTLER_CACHE_DIR": str(root / ".local/cache/rattler"),
    "PIXI_HOME": str(root / ".local/pixi-home"),
    "ROS_LOG_DIR": str(root / ".local/ros-logs"),
    "ROS_HOME": str(root / ".local/ros-home"),
}
pixi = root / ".local/tools/pixi"
arguments = [str(pixi), "run", "--locked", "--manifest-path", str(root / "pixi.toml"), "python", str(root / "scripts/from_elsewhere.py"), *sys.argv[1:]]
os.chdir(outside)
print(json.dumps({"clean_parent_environment": environment, "cwd": str(outside), "argv": arguments}), flush=True)
os.execve(pixi, arguments, environment)

#!/usr/bin/env python3
"""Build versioned definitions independently in a new selected-runtime overlay."""

import argparse
import hashlib
import json
import os
from pathlib import Path
import platform
import subprocess

ROOT = Path(__file__).resolve().parents[2]


def hashes(root):
    return {
        str(p.relative_to(root)): hashlib.sha256(p.read_bytes()).hexdigest()
        for p in sorted(root.rglob("*"))
        if p.is_file() and "__pycache__" not in p.parts
    }


def environment(prefix):
    env = {
        "PATH": str(prefix / "bin") + ":/usr/bin:/bin:/usr/sbin:/sbin",
        "AMENT_PREFIX_PATH": str(prefix),
        "CMAKE_PREFIX_PATH": str(prefix),
        "CONDA_PREFIX": str(prefix),
        "ROS_DISTRO": "jazzy",
        "ROS_VERSION": "2",
        "PYTHONNOUSERSITE": "1",
        "PYTHONDONTWRITEBYTECODE": "1",
        "PYTHONUNBUFFERED": "1",
    }
    if platform.system() == "Darwin":
        env["SDKROOT"] = subprocess.check_output(
            ["/usr/bin/xcrun", "--sdk", "macosx", "--show-sdk-path"], text=True
        ).strip()
    else:
        env["PYTHONPATH"] = str(prefix / "lib/python3.12/site-packages")
        env["LD_LIBRARY_PATH"] = str(prefix / "lib")
    return env


def runtime_environment(prefix, output, domain):
    env = environment(prefix)
    installs = [
        output / "install" / n
        for n in ["rosm_interop_interfaces", "example_interfaces", "rosm_interop_peer"]
        if (output / "install" / n).exists()
    ]
    env.update(
        ROS_DOMAIN_ID=str(domain),
        RMW_IMPLEMENTATION="rmw_fastrtps_cpp",
        ROS_AUTOMATIC_DISCOVERY_RANGE="LOCALHOST",
    )
    env["AMENT_PREFIX_PATH"] = ":".join(map(str, installs + [prefix]))
    env["PYTHONPATH"] = ":".join(
        str(p / "lib/python3.12/site-packages") for p in installs + [prefix]
    )
    env[
        (
            "LD_LIBRARY_PATH"
            if platform.system() != "Darwin"
            else "DYLD_FALLBACK_LIBRARY_PATH"
        )
    ] = ":".join(str(p / "lib") for p in installs + [prefix])
    return env


def build(prefix, output, cpp):
    output.mkdir(parents=True, exist_ok=False)
    env = environment(prefix)
    python = (
        prefix / "bin/python"
        if (prefix / "bin/python").exists()
        else Path("/usr/bin/python3")
    )
    colcon = (
        prefix / "bin/colcon"
        if (prefix / "bin/colcon").exists()
        else Path("/usr/bin/colcon")
    )
    cmd = [
        str(colcon),
        "build",
        "--base-paths",
        str(ROOT / "fixtures/interop/src"),
        "--packages-select",
        "example_interfaces",
        "rosm_interop_interfaces",
    ]
    if cpp:
        cmd.append("rosm_interop_peer")
    cmd += [
        "--executor",
        "sequential",
        "--event-handlers",
        "console_direct+",
        "--cmake-args",
        "-DCMAKE_EXPORT_COMPILE_COMMANDS=ON",
        "-DPython_EXECUTABLE=" + str(python),
        "-DPython3_EXECUTABLE=" + str(python),
    ]
    record = {
        "argv": cmd,
        "cwd": str(output),
        "environment": env,
        "platform": platform.platform(),
        "source_sha256": hashes(ROOT / "fixtures/interop"),
        "generated_support_copied": False,
    }
    (output / "provenance.json").write_text(json.dumps(record, indent=2))
    with (output / "build.log").open("wb") as log:
        result = subprocess.run(
            cmd, cwd=output, env=env, stdout=log, stderr=subprocess.STDOUT
        )
    (output / "exit.json").write_text(json.dumps({"returncode": result.returncode}))
    if result.returncode:
        raise RuntimeError("build failed: " + str(output / "build.log"))
    (output / "installed-sha256.json").write_text(
        json.dumps(hashes(output / "install"), indent=2)
    )


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("--prefix", type=Path, required=True)
    p.add_argument("--output", type=Path, required=True)
    p.add_argument("--cpp", action="store_true")
    a = p.parse_args()
    build(a.prefix.resolve(), a.output.resolve(), a.cpp)

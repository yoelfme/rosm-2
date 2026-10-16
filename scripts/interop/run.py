#!/usr/bin/env python3
"""Reproducible local controls; separate-host peers use peer.py / installed C++ peer."""

import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
import os
from pathlib import Path
import platform
import signal
import socket
import xml.etree.ElementTree as ET
import subprocess
import sys
import time

from build import ROOT, build, hashes, runtime_environment
from check import check


def write(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def command(cmd, cwd, out, env=None, timeout=300):
    write(
        out.with_suffix(".command.json"),
        {"argv": cmd, "cwd": str(cwd), "environment": env, "timeout_seconds": timeout},
    )
    with out.with_suffix(".stdout").open("wb") as stdout, out.with_suffix(
        ".stderr"
    ).open("wb") as stderr:
        p = subprocess.run(
            cmd, cwd=cwd, env=env, stdout=stdout, stderr=stderr, timeout=timeout
        )
    write(out.with_suffix(".exit.json"), {"returncode": p.returncode})
    return p.returncode


def host(output, prefix):
    result = {
        "platform": platform.platform(),
        "machine": platform.machine(),
        "hostname": platform.node(),
        "python": sys.version,
        "interfaces": socket.if_nameindex(),
        "scope": "local harness self-verification",
        "independent_lan_qualified": False,
    }
    commands = (
        [["/sbin/ifconfig"], ["/usr/sbin/netstat", "-rn"]]
        if platform.system() == "Darwin"
        else [
            ["ip", "-j", "address"],
            ["ip", "-j", "route"],
            [
                "dpkg-query",
                "-W",
                "ros-jazzy-rclcpp",
                "ros-jazzy-rclpy",
                "ros-jazzy-rmw-fastrtps-cpp",
                "ros-jazzy-std-msgs",
            ],
        ]
    )
    for i, cmd in enumerate(commands):
        try:
            command(cmd, ROOT, output / ("host-" + str(i)))
        except FileNotFoundError as e:
            result[str(i)] = {"unavailable": str(e)}
    if Path("/etc/os-release").exists():
        result["os_release"] = Path("/etc/os-release").read_text()
    result["packages"] = {}
    for name in [
        "rclpy",
        "rclcpp",
        "rmw_fastrtps_cpp",
        "std_msgs",
        "rosidl_default_generators",
    ]:
        path = prefix / "share" / name / "package.xml"
        if path.exists():
            result["packages"][name] = {
                "version": ET.parse(path).getroot().findtext("version"),
                "package_xml_sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
            }
    standard = prefix / "share/std_msgs/msg/String.msg"
    result["std_msgs_String_definition_sha256"] = hashlib.sha256(
        standard.read_bytes()
    ).hexdigest()
    for proc in ["/proc/net/route", "/proc/net/dev"]:
        if Path(proc).exists():
            result[proc] = Path(proc).read_text()
    write(output / "host.json", result)


def pair(
    prefix, overlay, output, cpp, count=10000, isolation=False, fault="none", domain=90
):
    output.mkdir(parents=True, exist_ok=False)
    write(
        output / "source.json",
        {
            "fixtures": hashes(ROOT / "fixtures/interop"),
            "scripts": hashes(ROOT / "scripts/interop"),
        },
    )
    case = "interop_" + hashlib.sha256(str(output).encode()).hexdigest()[:12]
    processes = {}
    streams = []
    commands = {}
    started = time.monotonic()
    python = (
        str(prefix / "bin/python")
        if (prefix / "bin/python").exists()
        else "/usr/bin/python3"
    )
    for role, peer in [("a", "b"), ("b", "a")]:
        env = runtime_environment(
            prefix, overlay, domain + (1 if isolation and role == "b" else 0)
        )
        env["ROS_LOG_DIR"] = str(output / (role + "-ros-logs"))
        cmd = (
            [str(overlay / "install/rosm_interop_peer/lib/rosm_interop_peer/peer")]
            if cpp and role == "b"
            else [python, str(ROOT / "scripts/interop/peer.py")]
        )
        cmd += ["--role", role, "--peer", peer, "--case", case, "--count", str(count)]
        if isolation:
            cmd += ["--negative"]
        if role == "a" and fault != "none":
            cmd += ["--fault", fault]
        commands[role] = {
            "argv": cmd,
            "environment": env,
            "cwd": str(ROOT),
            "implementation": "upstream C++" if cpp and role == "b" else "native rclpy",
            "domain": env["ROS_DOMAIN_ID"],
        }
        stdout = (output / (role + ".stdout.jsonl")).open("wb")
        stderr = (output / (role + ".stderr")).open("wb")
        streams.extend([stdout, stderr])
        processes[role] = subprocess.Popen(
            cmd, cwd=ROOT, env=env, stdout=stdout, stderr=stderr, start_new_session=True
        )
        commands[role]["pid"] = processes[role].pid
    write(output / "commands.json", commands)
    deadline = time.monotonic() + count / 100 + 45
    try:
        while (
            any(p.poll() is None for p in processes.values())
            and time.monotonic() < deadline
        ):
            time.sleep(0.05)
    finally:
        for p in processes.values():
            if p.poll() is None:
                os.killpg(p.pid, signal.SIGINT)
                try:
                    p.wait(timeout=5)
                except subprocess.TimeoutExpired:
                    os.killpg(p.pid, signal.SIGKILL)
                    p.wait()
        for stream in streams:
            stream.close()
    write(output / "exits.json", {role: p.returncode for role, p in processes.items()})
    write(
        output / "capture.json",
        {
            role: {
                "child_returncode": p.returncode,
                "parent_streams_closed": True,
                "stdout_bytes": (output / (role + ".stdout.jsonl")).stat().st_size,
                "stdout_sha256": hashlib.sha256(
                    (output / (role + ".stdout.jsonl")).read_bytes()
                ).hexdigest(),
                "stderr_sha256": hashlib.sha256(
                    (output / (role + ".stderr")).read_bytes()
                ).hexdigest(),
            }
            for role, p in processes.items()
        },
    )
    report = check(output, count, isolation)
    report.update(
        case=case,
        count=count,
        nominal_hz=100,
        elapsed_seconds=time.monotonic() - started,
        fault=fault,
        isolation=isolation,
        original_output=True,
        full_accepted_workload=count == 10000 and not isolation,
    )
    write(output / "result.json", report)
    print(
        json.dumps(
            {
                "case": str(output),
                "passed": report["passed"],
                "error_count": report["error_count"],
                "fault": fault,
            }
        ),
        flush=True,
    )
    return report


def fault_detected(result, fault):
    expected = (
        "payload/sequence"
        if fault == "payload"
        else (
            "topic_receive count"
            if fault == "missing-sequence"
            else "response mismatch"
        )
    )
    allowed = (
        ["payload/sequence"]
        if fault == "payload"
        else (
            ["payload/sequence", "topic_publish count", "topic_receive count"]
            if fault == "missing-sequence"
            else ["response mismatch"]
        )
    )
    detected = (
        not result["passed"]
        and any(expected in e for e in result["errors"])
        and all(any(token in e for token in allowed) for e in result["errors"])
    )
    return detected


def local(prefix, overlay, output, cpp, smoke=False):
    output.mkdir(parents=True, exist_ok=False)
    host(output, prefix)
    positive = []
    isolation = []
    broken = {k: [] for k in ["payload", "missing-sequence", "operation-attribution"]}
    for repetition in range(1, 2 if smoke else 4):
        positive.append(
            pair(
                prefix,
                overlay,
                output / f"positive-{repetition}",
                cpp,
                count=50 if smoke else 10000,
                domain=93 if cpp else 90,
            )
        )
        if not positive[-1]["passed"]:
            break
        isolation.append(
            pair(
                prefix,
                overlay,
                output / f"isolation-{repetition}",
                cpp,
                isolation=True,
                count=0,
                domain=94 if cpp else 91,
            )
        )
        for fault in broken:
            result = pair(
                prefix,
                overlay,
                output / f"{fault}-{repetition}",
                cpp,
                count=50,
                fault=fault,
                domain=93 if cpp else 90,
            )
            result["detected"] = fault_detected(result, fault)
            broken[fault].append(result)
    for result in positive + isolation + [r for rs in broken.values() for r in rs]:
        result["topology"] = (
            "ubuntu_python_cpp_local" if cpp else "native_mac_python_python_local"
        )
        for row in result["matrix"]:
            row["producer"] = (
                "upstream Ubuntu C++"
                if cpp and row["direction"].startswith("b")
                else "upstream Ubuntu Python" if cpp else "native Mac Python"
            )
            row["consumer"] = (
                "upstream Ubuntu C++"
                if cpp and row["direction"].endswith("b")
                else "upstream Ubuntu Python" if cpp else "native Mac Python"
            )
    summary = {
        "scope": "local harness self-verification",
        "independent_lan_qualified": False,
        "topology": (
            "Ubuntu Python <-> C++ in network-none container"
            if cpp
            else "native Mac Python <-> Python"
        ),
        "positive": positive,
        "isolation": isolation,
        "broken_controls": broken,
        "smoke_only": smoke,
    }
    summary["passed"] = all(x["passed"] for x in positive + isolation) and all(
        x["detected"] for rs in broken.values() for x in rs
    )
    write(output / "summary.json", summary)
    return summary


def self_verify(a):
    output = a.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    write(
        output / "source.json",
        {
            "revision": subprocess.check_output(
                ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
            ).strip(),
            "status": subprocess.check_output(
                ["git", "status", "--porcelain"], cwd=ROOT, text=True
            ),
            "inputs": hashes(ROOT / "fixtures/interop"),
            "scripts": hashes(ROOT / "scripts/interop"),
            "native_lock_sha256": hashlib.sha256(
                (ROOT / "runtime-inputs/ros/pixi.lock").read_bytes()
            ).hexdigest(),
            "reference_image": a.image,
        },
    )
    build(a.native_prefix.resolve(), output / "native-build", False)
    base = [
        "docker",
        "run",
        "--rm",
        "--network",
        "none",
        "--mount",
        f"type=bind,src={ROOT}/fixtures/interop,dst=/source/fixtures/interop,readonly",
        "--mount",
        f"type=bind,src={ROOT}/scripts/interop,dst=/source/scripts/interop,readonly",
        "--mount",
        f"type=bind,src={output},dst=/evidence",
    ]
    if command(
        base
        + [
            "--name",
            "rosm-interop36-build-" + str(os.getpid()),
            a.image,
            "python3",
            "/source/scripts/interop/build.py",
            "--prefix",
            "/opt/ros/jazzy",
            "--output",
            "/evidence/linux-build",
            "--cpp",
        ],
        ROOT,
        output / "linux-build-driver",
        timeout=360,
    ):
        raise RuntimeError("upstream build failed")
    linux = base + [
        "--name",
        "rosm-interop36-control-" + str(os.getpid()),
        a.image,
        "python3",
        "/source/scripts/interop/run.py",
        "local",
        "--prefix",
        "/opt/ros/jazzy",
        "--build",
        "/evidence/linux-build",
        "--output",
        "/evidence/linux",
        "--cpp",
    ]
    if a.smoke:
        linux += ["--smoke"]
    with ThreadPoolExecutor(max_workers=2) as pool:
        native = pool.submit(
            local,
            a.native_prefix.resolve(),
            output / "native-build",
            output / "native",
            False,
            a.smoke,
        )
        upstream = pool.submit(command, linux, ROOT, output / "linux-driver", None, 900)
        n = native.result()
        linux_exit = upstream.result()
    l = json.loads((output / "linux/summary.json").read_text())
    summary = {
        "scope": "local harness self-verification",
        "independent_lan_qualified": False,
        "positive": n["positive"] + l["positive"],
        "isolation": n["isolation"] + l["isolation"],
        "broken_controls": {},
        "smoke_only": a.smoke,
        "topologies": [n["topology"], l["topology"]],
    }
    for fault in n["broken_controls"]:
        attempts = n["broken_controls"][fault] + l["broken_controls"][fault]
        summary["broken_controls"][fault] = {
            "detected": all(x["detected"] for x in attempts),
            "attempts": attempts,
        }
    summary["passed"] = n["passed"] and l["passed"] and linux_exit == 0
    write(output / "summary.json", summary)
    return summary["passed"]


def verify_capture(capture, output):
    """Assess original closed worker streams into a NEW report; never rewrite originals."""
    output.mkdir(parents=True, exist_ok=False)
    original = json.loads((capture / "source.json").read_text())
    summary = {
        "scope": "local harness self-verification",
        "independent_lan_qualified": False,
        "positive": [],
        "isolation": [],
        "broken_controls": {},
        "smoke_only": False,
        "capture_source_revision": original["revision"],
        "checker_revision": subprocess.check_output(
            ["git", "rev-parse", "HEAD"], cwd=ROOT, text=True
        ).strip(),
        "checker_source_sha256": hashes(ROOT / "scripts/interop"),
        "original_assessment_passed": json.loads(
            (capture / "summary.json").read_text()
        )["passed"],
        "original_capture": str(capture),
        "new_external_operations": False,
    }
    original_files = {}
    faults = ["payload", "missing-sequence", "operation-attribution"]
    for fault in faults:
        summary["broken_controls"][fault] = {"attempts": []}
    for topology in ["native", "linux"]:
        pids = set()
        for repetition in range(1, 4):
            for case, count, isolation in [
                ("positive", 10000, False),
                ("isolation", 0, True),
            ] + [(f, 50, False) for f in faults]:
                directory = capture / topology / f"{case}-{repetition}"
                result = check(directory, count, isolation)
                result.update(
                    topology=topology,
                    repetition=repetition,
                    count=count,
                    case=str(directory),
                    fault=case if case in faults else "none",
                )
                commands = json.loads((directory / "commands.json").read_text())
                for role in ["a", "b"]:
                    pid = commands[role]["pid"]
                    if pid in pids:
                        raise ValueError("reused process identity within topology")
                    pids.add(pid)
                for path in directory.glob("*"):
                    if path.is_file():
                        original_files[str(path.relative_to(capture))] = {
                            "sha256": hashlib.sha256(path.read_bytes()).hexdigest(),
                            "bytes": path.stat().st_size,
                        }
                if case in faults:
                    result["detected"] = fault_detected(result, case)
                    summary["broken_controls"][case]["attempts"].append(result)
                else:
                    summary["isolation" if isolation else "positive"].append(result)
                write(output / f"{topology}-{case}-{repetition}.json", result)
    for row in summary["broken_controls"].values():
        row["detected"] = all(x["detected"] for x in row["attempts"])
    summary["passed"] = all(
        x["passed"] for x in summary["positive"] + summary["isolation"]
    ) and all(x["detected"] for x in summary["broken_controls"].values())
    write(output / "original-files.json", original_files)
    write(output / "summary.json", summary)
    return summary["passed"]


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    sub = p.add_subparsers(dest="command", required=True)
    s = sub.add_parser("self-verify")
    s.add_argument("--native-prefix", type=Path, required=True)
    s.add_argument("--image", required=True)
    s.add_argument("--output", type=Path, required=True)
    s.add_argument("--smoke", action="store_true")
    l = sub.add_parser("local")
    l.add_argument("--prefix", type=Path, required=True)
    l.add_argument("--build", type=Path, required=True)
    l.add_argument("--output", type=Path, required=True)
    l.add_argument("--cpp", action="store_true")
    l.add_argument("--smoke", action="store_true")
    q = sub.add_parser("pair")
    q.add_argument("--prefix", type=Path, required=True)
    q.add_argument("--build", type=Path, required=True)
    q.add_argument("--output", type=Path, required=True)
    q.add_argument("--cpp", action="store_true")
    q.add_argument("--count", type=int, default=10000)
    q.add_argument("--isolation", action="store_true")
    q.add_argument("--fault", default="none")
    q.add_argument("--domain", type=int, default=90)
    v = sub.add_parser("verify-capture")
    v.add_argument("capture", type=Path)
    v.add_argument("--output", type=Path, required=True)
    a = p.parse_args()
    if a.command == "self-verify":
        ok = self_verify(a)
    elif a.command == "verify-capture":
        ok = verify_capture(a.capture.resolve(), a.output.resolve())
    elif a.command == "local":
        ok = local(
            a.prefix.resolve(), a.build.resolve(), a.output.resolve(), a.cpp, a.smoke
        )["passed"]
    else:
        ok = pair(
            a.prefix.resolve(),
            a.build.resolve(),
            a.output.resolve(),
            a.cpp,
            a.count,
            a.isolation,
            a.fault,
            a.domain,
        )["passed"]
    raise SystemExit(0 if ok else 1)

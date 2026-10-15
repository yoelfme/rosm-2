"""Run unmodified demo_nodes_py through ros2; peer is started in a separate shell."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import signal
import subprocess
import time

import rclpy

ROOT = Path(__file__).resolve().parents[1]
parser = argparse.ArgumentParser()
parser.add_argument("mode", choices=["peer", "observe"])
parser.add_argument("run", type=int)
args = parser.parse_args()
directory = ROOT / "evidence" / f"ordinary-{args.run}"
directory.mkdir(exist_ok=True)
namespace = f"/rosm_probe/ordinary_{args.run}"
stop = directory / "stop-peer"
processes = []
handles = []

def start(executable):
    command = ["ros2", "run", "demo_nodes_py", executable, "--ros-args", "-r", f"__ns:={namespace}"]
    log = (directory / f"{executable}.log").open("w")
    proc = subprocess.Popen(command, stdout=log, stderr=subprocess.STDOUT, start_new_session=True)
    handles.append(log)
    processes.append((executable, proc, command))
    return proc

def cleanup():
    results = []
    for name, proc, command in processes:
        if proc.poll() is None:
            os.killpg(proc.pid, signal.SIGINT)
            try:
                proc.wait(timeout=3)
            except subprocess.TimeoutExpired:
                os.killpg(proc.pid, signal.SIGKILL)
                proc.wait()
        results.append({"name": name, "pid": proc.pid, "exit_code": proc.returncode, "command": command})
    for handle in handles:
        handle.close()
    return results

started = time.monotonic()
deadline = started + 30
if args.mode == "peer":
    if stop.exists():
        raise RuntimeError("Run ID already used; evidence must not be overwritten")
    proc = start("talker")
    (directory / "peer-started.json").write_text(json.dumps({"wrapper_pid": os.getpid(), "publisher_pid": proc.pid, "namespace": namespace, "independently_started": True}) + "\n")
    try:
        while not stop.exists() and proc.poll() is None and time.monotonic() < deadline:
            time.sleep(0.05)
        assert stop.exists(), "Publisher ended or 30-second watchdog expired without observer completion"
    finally:
        result = {"processes": cleanup(), "duration_seconds": time.monotonic() - started}
        (directory / "peer-result.json").write_text(json.dumps(result, indent=2) + "\n")
    print(json.dumps(result, indent=2))
else:
    rclpy.init()
    node = rclpy.create_node("ordinary_observer", namespace=namespace)
    result = {"namespace": namespace, "status": "failed", "expected_service": {"a": 2, "b": 3, "sum": 5}, "minimum_messages": 5}
    try:
        assert (directory / "peer-started.json").exists(), "Start peer separately first"
        listener = start("listener")
        server = start("add_two_ints_server")
        client = start("add_two_ints_client")
        while time.monotonic() < deadline:
            rclpy.spin_once(node, timeout_sec=0.05)
            heard = re.findall(r"I heard: \[Hello World: (\d+)\]", (directory / "listener.log").read_text())
            reply = (directory / "add_two_ints_client.log").read_text()
            publishers = node.get_publishers_info_by_topic(namespace + "/chatter")
            subscriptions = node.get_subscriptions_info_by_topic(namespace + "/chatter")
            matched = any(p.node_name == "talker" and p.node_namespace == namespace and p.topic_type == "std_msgs/msg/String" for p in publishers) and any(s.node_name == "listener" and s.node_namespace == namespace and s.topic_type == "std_msgs/msg/String" for s in subscriptions)
            assert listener.poll() is None and server.poll() is None, "A long-running demo exited early"
            if len(set(heard)) >= 5 and client.poll() == 0 and "Result of add_two_ints: 5" in reply and matched:
                break
        else:
            raise TimeoutError("Ordinary demo observation exceeded 30 seconds")
        published = re.findall(r'Publishing: "Hello World: (\d+)"', (directory / "talker.log").read_text())
        assert set(heard).issubset(set(published)), "Received messages must correspond to this independent publisher"
        result.update({"status": "passed", "received_sequences": list(map(int, heard)), "published_sequences": list(map(int, published)), "service_response": 5, "nodes": node.get_node_names_and_namespaces(), "topics": node.get_topic_names_and_types(), "services": node.get_service_names_and_types(), "publisher_endpoint": [{"name": p.node_name, "namespace": p.node_namespace, "type": p.topic_type, "qos": str(p.qos_profile)} for p in publishers], "subscriber_endpoint": [{"name": p.node_name, "namespace": p.node_namespace, "type": p.topic_type, "qos": str(p.qos_profile)} for p in subscriptions]})
    except Exception as exc:
        result["error"] = repr(exc)
        raise
    finally:
        result["processes"] = cleanup()
        stop.write_text(result["status"] + "\n")
        node.destroy_node()
        rclpy.shutdown()
        result["duration_seconds"] = time.monotonic() - started
        (directory / "result.json").write_text(json.dumps(result, indent=2) + "\n")
        print(json.dumps(result, indent=2))

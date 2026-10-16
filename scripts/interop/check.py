#!/usr/bin/env python3
"""Independent literal oracle over original peer output. Does not import either peer."""

import argparse
import json
import hashlib
import statistics
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
EXPECTED = json.loads((ROOT / "fixtures/interop/expected.json").read_text())


def read(path):
    return [json.loads(line) for line in path.read_text().splitlines() if line.strip()]


def _check(directory, count=10000, isolation=False):
    errors = []
    matrix = []
    timings = []

    def require(ok, message):
        if not ok:
            errors.append(message)

    def equal(actual, expected, where):
        require(actual == expected, where + " mismatch")

    def packet(seq, origin):
        return dict(EXPECTED["packet"], sequence=seq, origin=origin)

    def rows(trace, event, kind=None):
        return [
            x
            for x in trace
            if x["event"] == event and (kind is None or x.get("kind") == kind)
        ]

    traces = {role: read(directory / (role + ".stdout.jsonl")) for role in ["a", "b"]}
    capture = json.loads((directory / "capture.json").read_text())
    for role, trace in traces.items():
        require(
            bool(trace) and trace[-1]["event"] == "capture_complete",
            role + " final capture marker",
        )
        if trace and trace[-1]["event"] == "capture_complete":
            equal(
                trace[-1]["records_written"],
                len(trace) - 1,
                role + " complete record count",
            )
        equal(
            capture[role]["stdout_sha256"],
            hashlib.sha256(
                (directory / (role + ".stdout.jsonl")).read_bytes()
            ).hexdigest(),
            role + " closed stdout hash",
        )
        require(capture[role]["parent_streams_closed"], role + " output streams closed")
    exits = json.loads((directory / "exits.json").read_text())
    commands = json.loads((directory / "commands.json").read_text())
    domains = [commands[r]["domain"] for r in ["a", "b"]]
    require(
        (domains[0] != domains[1]) if isolation else (domains[0] == domains[1]),
        "selected domains",
    )
    for r in ["a", "b"]:
        equal(
            commands[r]["environment"]["RMW_IMPLEMENTATION"],
            "rmw_fastrtps_cpp",
            r + " middleware",
        )
        equal(
            commands[r]["environment"]["ROS_AUTOMATIC_DISCOVERY_RANGE"],
            "LOCALHOST",
            r + " local discovery",
        )
        require(
            "ROS_STATIC_PEERS" not in commands[r]["environment"],
            r + " static peers unset",
        )
    equal(exits, {"a": 0, "b": 0}, "process exits")
    for role, trace in traces.items():
        other = traces["b" if role == "a" else "a"]
        ready = rows(trace, "ready")
        endpoint = rows(trace, "endpoints")
        equal(len(ready), 1, role + " readiness")
        equal(len(endpoint), 1, role + " endpoint snapshot")
        require(not rows(trace, "failure"), role + " peer failure")
        if not endpoint:
            continue
        topics = endpoint[0]["topics"]
        require(bool(topics), role + " live endpoint inventory")
        own = [x for x in topics if x["node"] == "interop_" + role]
        require(len(own) >= 4, role + " created both live publishers/subscriptions")
        if isolation:
            isolated = rows(trace, "isolation")
            equal(len(isolated), 1, role + " isolation observation")
            if isolated:
                for key, value in {
                    "peer_discovered": False,
                    "received": 0,
                    "subscriptions": [0, 0],
                    "services": [False, False],
                    "actions": [False, False],
                }.items():
                    equal(isolated[0][key], value, role + " isolation " + key)
            require(
                not rows(trace, "topic_receive"), role + " isolation received topic"
            )
            require(
                not rows(trace, "service_server"), role + " isolation service invoked"
            )
            continue
        equal(len(rows(trace, "discovered")), 1, role + " discovery")
        equal(len(rows(trace, "complete")), 1, role + " completion")
        if ready and rows(trace, "discovered"):
            delay = (
                rows(trace, "discovered")[0]["monotonic_ns"] - ready[0]["monotonic_ns"]
            ) / 1e9
            require(delay <= 10.5, role + " discovery deadline")
            timings.append({"role": role, "discovery_seconds": delay})
        for kind, typename in [
            ("standard", "std_msgs/msg/String"),
            ("custom", "rosm_interop_interfaces/msg/Packet"),
        ]:
            found = [
                x
                for x in topics
                if x["name"].endswith("/" + role + "/" + kind + "/topic")
            ]
            require(
                any(x["direction"] == "publisher" for x in found),
                role + kind + " publisher inventory",
            )
            require(
                any(x["direction"] == "subscription" for x in found),
                role + kind + " matched subscription inventory",
            )
            for x in found:
                equal(x["types"], [typename], role + kind + " endpoint type")
                equal(x["qos"]["reliability"], 1, role + kind + " reliable QoS")
                equal(x["qos"]["durability"], 2, role + kind + " volatile QoS")
            for event, source in [("topic_publish", trace), ("topic_receive", other)]:
                messages = rows(source, event, kind)
                equal(len(messages), count, role + kind + event + " count")
                for i, m in enumerate(messages):
                    payload = (
                        m["payload"]
                        if kind == "custom"
                        else json.loads(m["payload"]["data"])
                    )
                    want = (
                        packet(i, role)
                        if kind == "custom"
                        else {
                            "sequence": i,
                            "origin": role,
                            "text": EXPECTED["standard_text"],
                        }
                    )
                    equal(payload, want, f"{role}/{kind}/{event}/{i} payload/sequence")
                if event == "topic_publish" and len(messages) > 1:
                    gaps = [
                        (b["monotonic_ns"] - a["monotonic_ns"]) / 1e6
                        for a, b in zip(messages, messages[1:])
                    ]
                    elapsed = (
                        messages[-1]["monotonic_ns"] - messages[0]["monotonic_ns"]
                    ) / 1e9
                    timings.append(
                        {
                            "role": role,
                            "kind": kind,
                            "requested_hz": 100,
                            "elapsed_seconds": elapsed,
                            "observed_hz": (len(messages) - 1) / elapsed,
                            "interval_ms_min": min(gaps),
                            "interval_ms_median": statistics.median(gaps),
                            "interval_ms_p99": sorted(gaps)[
                                int(0.99 * (len(gaps) - 1))
                            ],
                            "interval_ms_max": max(gaps),
                        }
                    )
                    require(
                        count != 10000 or elapsed >= (count - 1) / 100 - 0.02,
                        role + kind + " producer faster than requested schedule",
                    )
            matrix.append(
                {
                    "direction": role + "->" + ("b" if role == "a" else "a"),
                    "interface": kind,
                    "operation": "topic",
                    "observed": len(rows(other, "topic_receive", kind)),
                }
            )
            requests = rows(trace, "service_request", kind)
            responses = rows(trace, "service_response", kind)
            servers = rows(other, "service_server", kind)
            for label, items in [
                ("requests", requests),
                ("responses", responses),
                ("server", servers),
            ]:
                equal(len(items), 100, role + kind + " service " + label)
            for i in range(min(len(requests), len(responses), len(servers), 100)):
                op = f"{role}/{kind}/service/{i}"
                want_req = (
                    {"a": i, "b": 1000 + i}
                    if kind == "standard"
                    else {"operation_id": op, "payload": packet(i, role)}
                )
                want_res = (
                    {"sum": 1000 + 2 * i}
                    if kind == "standard"
                    else {
                        "operation_id": op,
                        "payload": packet(i, role),
                        "sum": 1000 + i,
                    }
                )
                equal(requests[i]["operation_id"], op, op + " request attribution")
                equal(responses[i]["operation_id"], op, op + " response attribution")
                equal(requests[i]["request"], want_req, op + " request")
                equal(servers[i]["request"], want_req, op + " server request")
                equal(responses[i]["response"], want_res, op + " response")
                equal(servers[i]["response"], want_res, op + " server response")
            matrix.append(
                {
                    "direction": role + "->" + ("b" if role == "a" else "a"),
                    "interface": kind,
                    "operation": "service",
                    "observed": len(responses),
                }
            )
            requests = rows(trace, "action_request", kind)
            responses = rows(trace, "action_response", kind)
            equal(len(requests), 20, role + kind + " action requests")
            equal(len(responses), 20, role + kind + " action responses")
            equal(
                len(rows(other, "action_goal_server", kind)),
                20,
                role + kind + " server goals",
            )
            equal(
                len(rows(trace, "action_cancel", kind)),
                5,
                role + kind + " cancellations",
            )
            equal(
                len(rows(other, "action_cancel_server", kind)),
                5,
                role + kind + " server cancellations",
            )
            counts = {"success": 0, "canceled": 0, "rejected": 0, "aborted": 0}
            for i in range(min(len(requests), len(responses), 20)):
                op = f"{role}/{kind}/action/{i}"
                m = i // 5
                state = ["success", "canceled", "rejected", "aborted"][m]
                counts[state] += 1
                goal_order = (
                    6 + i
                    if i < 5
                    else (
                        101 + i - 5
                        if i < 10
                        else -1 - (i - 10) if i < 15 else -11 - (i - 15)
                    )
                )
                want_goal = (
                    {"order": goal_order}
                    if kind == "standard"
                    else {"operation_id": op, "payload": packet(i, role), "mode": m}
                )
                equal(requests[i]["operation_id"], op, op + " request attribution")
                equal(requests[i]["goal"], want_goal, op + " goal")
                equal(responses[i]["operation_id"], op, op + " response attribution")
                equal(responses[i]["accepted"], m != 2, op + " acceptance")
                sg = [
                    x
                    for x in rows(other, "action_goal_server", kind)
                    if x["goal"] == want_goal
                ]
                equal(len(sg), 1, op + " server attribution")
                if sg:
                    equal(sg[0]["accepted"], m != 2, op + " server acceptance")
                results = [
                    x
                    for x in rows(trace, "action_result", kind)
                    if x["operation_id"] == op
                ]
                feedback = [
                    x
                    for x in rows(trace, "action_feedback", kind)
                    if x["operation_id"] == op
                ]
                if m == 2:
                    require(
                        not results and not feedback,
                        op + " rejected goal must not execute",
                    )
                    continue
                equal(len(results), 1, op + " terminal result")
                require(bool(feedback), op + " feedback")
                uuid = responses[i]["uuid"]
                require(isinstance(uuid, list) and len(uuid) == 16, op + " goal UUID")
                if not results:
                    continue
                result = results[0]
                status = EXPECTED["status"][state]
                equal(result["status"], status, op + " native status")
                equal(result["uuid"], uuid, op + " result UUID")
                want_result = (
                    {
                        "sequence": (
                            EXPECTED["fibonacci"][str(goal_order)] if m == 0 else [0, 1]
                        )
                    }
                    if kind == "standard"
                    else {
                        "operation_id": op,
                        "payload": packet(i, role),
                        "outcome": status,
                    }
                )
                equal(result["result"], want_result, op + " result payload")
                server_results = [
                    x
                    for x in rows(other, "action_result_server", kind)
                    if x["uuid"] == uuid
                ]
                equal(len(server_results), 1, op + " server result UUID")
                if server_results:
                    equal(
                        server_results[0]["result"], want_result, op + " server result"
                    )
                    equal(
                        server_results[0]["status"],
                        status,
                        op + " server native status",
                    )
                for f in feedback:
                    equal(f["uuid"], uuid, op + " feedback UUID")
                    equal(
                        f["feedback"],
                        (
                            {"sequence": [0, 1]}
                            if kind == "standard"
                            else {
                                "operation_id": op,
                                "payload": packet(i, role),
                                "stage": 1,
                            }
                        ),
                        op + " feedback payload",
                    )
                if m == 1:
                    cancels = [
                        x
                        for x in rows(trace, "action_cancel", kind)
                        if x["operation_id"] == op
                    ]
                    equal(len(cancels), 1, op + " cancel attribution")
                    if cancels:
                        equal(cancels[0]["return_code"], 0, op + " cancel code")
                        equal(cancels[0]["goals"], [uuid], op + " canceled UUID")
            matrix.append(
                {
                    "direction": role + "->" + ("b" if role == "a" else "a"),
                    "interface": kind,
                    "operation": "action",
                    "observed": len(responses),
                    "statuses": counts,
                }
            )
    if isolation:
        starts = [
            rows(t, "ready")[0]["monotonic_ns"]
            for t in traces.values()
            if rows(t, "ready")
        ]
        ends = [
            rows(t, "isolation")[0]["monotonic_ns"]
            for t in traces.values()
            if rows(t, "isolation")
        ]
        overlap = (
            (min(ends) - max(starts)) / 1e9
            if len(starts) == 2 and len(ends) == 2
            else 0
        )
        require(
            overlap >= 2,
            "negative control requires both live endpoints for >=2 seconds",
        )
        timings.append({"both_live_seconds": overlap})
    return {
        "passed": not errors,
        "errors": errors,
        "error_count": len(errors),
        "matrix": matrix,
        "timing": timings,
        "scope": "local harness self-verification",
        "independent_lan_qualified": False,
    }


def check(directory, count=10000, isolation=False):
    try:
        return _check(directory, count, isolation)
    except (OSError, ValueError, KeyError, TypeError, IndexError) as error:
        return {
            "passed": False,
            "errors": ["invalid or incomplete capture: " + str(error)],
            "error_count": 1,
            "matrix": [],
            "timing": [],
            "scope": "local harness self-verification",
            "independent_lan_qualified": False,
        }


if __name__ == "__main__":
    p = argparse.ArgumentParser()
    p.add_argument("directory", type=Path)
    p.add_argument("--count", type=int, default=10000)
    p.add_argument("--isolation", action="store_true")
    a = p.parse_args()
    result = check(a.directory, a.count, a.isolation)
    print(json.dumps(result, indent=2))
    raise SystemExit(0 if result["passed"] else 1)

#!/usr/bin/env python3
"""Ordinary rclpy peer. No application protocol; JSONL is original fixture output."""

import argparse
import json
import io
import sys
import math
import os
import threading
import time
import traceback

import rclpy
from rclpy.action import (
    ActionClient,
    ActionServer,
    CancelResponse,
    GoalResponse,
    get_action_names_and_types,
)
from rclpy.callback_groups import ReentrantCallbackGroup, MutuallyExclusiveCallbackGroup
from rclpy.executors import MultiThreadedExecutor
from rclpy.node import Node
from rclpy.qos import QoSProfile, ReliabilityPolicy
from rclpy.serialization import serialize_message, deserialize_message
from std_msgs.msg import String
from example_interfaces.srv import AddTwoInts
from example_interfaces.action import Fibonacci
from rosm_interop_interfaces.msg import Packet, Nested
from rosm_interop_interfaces.srv import Echo
from rosm_interop_interfaces.action import Work

# Preserve every original record while amortizing file I/O, including Docker bind mounts.
OUTPUT = io.open(os.dup(sys.stdout.fileno()), "w", buffering=262144, encoding="utf-8")
LOCK = threading.Lock()
LAST_FLUSH = 0
LOG_COUNT = 0
LOG_FORMAT_NS = 0
LOG_WRITE_NS = 0
ROLE = ""


def log(event, **data):
    global LAST_FLUSH, LOG_COUNT, LOG_FORMAT_NS, LOG_WRITE_NS
    observed = time.monotonic_ns()
    record = json.dumps(
        dict(event=event, role=ROLE, pid=os.getpid(), monotonic_ns=observed, **data),
        ensure_ascii=False,
        allow_nan=False,
        default=plain,
    )
    formatted = time.monotonic_ns()
    with LOCK:
        LOG_COUNT += 1
        LOG_FORMAT_NS += formatted - observed
        OUTPUT.write(record + "\n")
        if (
            event not in ("topic_publish", "topic_receive")
            or observed - LAST_FLUSH > 200_000_000
        ):
            OUTPUT.flush()
            LAST_FLUSH = observed
        LOG_WRITE_NS += time.monotonic_ns() - formatted


def plain(value):
    if hasattr(value, "item") and getattr(value, "ndim", None) == 0:
        return plain(value.item())
    if hasattr(value, "get_fields_and_field_types"):
        return {f: plain(getattr(value, f)) for f in value.get_fields_and_field_types()}
    if isinstance(value, float):
        if math.isnan(value):
            return "NaN"
        if math.isinf(value):
            return "+Infinity" if value > 0 else "-Infinity"
        if value == 0 and math.copysign(1, value) < 0:
            return "-0"
    if isinstance(value, (str, int, float, bool)):
        return value
    return [plain(x) for x in value]


def qos(q):
    return {
        "reliability": int(q.reliability),
        "durability": int(q.durability),
        "history": int(q.history),
        "depth": q.depth,
        "deadline_ns": q.deadline.nanoseconds,
        "lifespan_ns": q.lifespan.nanoseconds,
        "liveliness": int(q.liveliness),
        "lease_ns": q.liveliness_lease_duration.nanoseconds,
    }


def packet(seq, origin):
    p = Packet()
    p.sequence = seq
    p.origin = origin
    p.inner = Nested(text="nested café", edges=[-32768, 32767])
    p.nested = [Nested(text="", edges=[0, -1]), Nested(text="robot 🤖", edges=[17, 23])]
    p.fixed = [-2147483648, 0, 2147483647]
    p.bounded = [0, 127, 255, 42]
    p.label = "bounded"
    p.labels = ["", "left", "café", "robot 🤖"]
    p.samples = [-0.0, 1.25, float("nan"), float("inf"), -float("inf"), 5e-324]
    p.lower = -9223372036854775808
    p.upper = 18446744073709551615
    p.flag = True
    return p


def operation(kind, i):
    return f"{ROLE}/{kind}/{i}"


def order(i):
    return (
        6 + i
        if i < 5
        else 101 + i - 5 if i < 10 else -1 - (i - 10) if i < 15 else -11 - (i - 15)
    )


def mode(i):
    return i // 5


def await_result(future, timeout=10):
    until = time.monotonic() + timeout
    while not future.done():
        if time.monotonic() > until:
            raise TimeoutError("ROS future deadline")
        time.sleep(0.002)
    return future.result()


class Peer(Node):
    def __init__(self, a):
        super().__init__("interop_" + a.role)
        self.a = a
        self.group = ReentrantCallbackGroup()
        self.pub = {}
        self.service_clients = {}
        self.actions = {}
        self.received = 0
        qos = QoSProfile(depth=1000, reliability=ReliabilityPolicy.RELIABLE)
        self.keep = []
        for kind, typ, srv, act in [
            ("standard", String, AddTwoInts, Fibonacci),
            ("custom", Packet, Echo, Work),
        ]:
            own = f"/{a.case}/{a.role}/{kind}"
            other = f"/{a.case}/{a.peer}/{kind}"
            self.pub[kind] = self.create_publisher(typ, own + "/topic", qos)
            self.keep.append(
                self.create_subscription(
                    typ,
                    other + "/topic",
                    lambda msg, k=kind: self.receive(k, msg),
                    qos,
                    callback_group=MutuallyExclusiveCallbackGroup(),
                )
            )
            self.keep.append(
                self.create_service(
                    srv,
                    own + "/service",
                    lambda req, res, k=kind: self.service(k, req, res),
                    callback_group=self.group,
                )
            )
            self.service_clients[kind] = self.create_client(
                srv, other + "/service", callback_group=self.group
            )
            self.keep.append(
                ActionServer(
                    self,
                    act,
                    own + "/action",
                    execute_callback=lambda gh, k=kind: self.execute(k, gh),
                    goal_callback=lambda goal, k=kind: self.goal(k, goal),
                    cancel_callback=lambda gh, k=kind: self.cancel(k, gh),
                    callback_group=self.group,
                )
            )
            self.actions[kind] = ActionClient(
                self, act, other + "/action", callback_group=self.group
            )
        log(
            "ready",
            local_entities=True,
            domain=os.environ["ROS_DOMAIN_ID"],
            types={
                "topic": ["std_msgs/msg/String", "rosm_interop_interfaces/msg/Packet"],
                "service": [
                    "example_interfaces/srv/AddTwoInts",
                    "rosm_interop_interfaces/srv/Echo",
                ],
                "action": [
                    "example_interfaces/action/Fibonacci",
                    "rosm_interop_interfaces/action/Work",
                ],
            },
        )

    def receive(self, kind, msg):
        self.received += 1
        log("topic_receive", kind=kind, payload=plain(msg))

    def service(self, kind, req, res):
        if kind == "standard":
            res.sum = req.a + req.b
        else:
            res.operation_id = req.operation_id
            res.payload = req.payload
            res.sum = int(req.payload.sequence) + 1000
        if (
            self.a.fault == "operation-attribution"
            and kind == "custom"
            and req.payload.sequence == 17
        ):
            res.operation_id = "wrong-operation"
        log("service_server", kind=kind, request=plain(req), response=plain(res))
        return res

    def goal(self, kind, goal):
        reject = goal.order in range(-5, 0) if kind == "standard" else goal.mode == 2
        log("action_goal_server", kind=kind, goal=plain(goal), accepted=not reject)
        return GoalResponse.REJECT if reject else GoalResponse.ACCEPT

    def cancel(self, kind, gh):
        log("action_cancel_server", kind=kind, uuid=list(gh.goal_id.uuid))
        return CancelResponse.ACCEPT

    def execute(self, kind, gh):
        goal = gh.request
        result = Fibonacci.Result() if kind == "standard" else Work.Result()
        fb = Fibonacci.Feedback() if kind == "standard" else Work.Feedback()
        if kind == "standard":
            fb.sequence = [0, 1]
            result.sequence = [0, 1]
        else:
            fb.operation_id = goal.operation_id
            fb.payload = goal.payload
            fb.stage = 1
            result.operation_id = goal.operation_id
            result.payload = goal.payload
            result.outcome = 0
        gh.publish_feedback(fb)
        cancel = goal.order >= 100 if kind == "standard" else goal.mode == 1
        abort = goal.order <= -11 if kind == "standard" else goal.mode == 3
        until = time.monotonic() + (5 if cancel else 0.08)
        while time.monotonic() < until and not gh.is_cancel_requested:
            time.sleep(0.005)
        if gh.is_cancel_requested:
            if kind == "custom":
                result.outcome = 5
            gh.canceled()
            status = 5
        elif abort:
            if kind == "custom":
                result.outcome = 6
            gh.abort()
            status = 6
        else:
            if kind == "standard":
                seq = [0, 1]
                for _ in range(1, goal.order):
                    seq.append(seq[-1] + seq[-2])
                result.sequence = seq
            else:
                result.outcome = 4
            gh.succeed()
            status = 4
        log(
            "action_result_server",
            kind=kind,
            uuid=list(gh.goal_id.uuid),
            status=status,
            result=plain(result),
        )
        return result

    def endpoints(self):
        topics = []
        for name, types in self.get_topic_names_and_types():
            if not name.startswith("/" + self.a.case + "/"):
                continue
            for direction, infos in [
                ("publisher", self.get_publishers_info_by_topic(name)),
                ("subscription", self.get_subscriptions_info_by_topic(name)),
            ]:
                for x in infos:
                    q = x.qos_profile
                    topics.append(
                        dict(
                            name=name,
                            types=types,
                            direction=direction,
                            node=x.node_name,
                            type_hash=str(x.topic_type_hash),
                            gid=list(x.endpoint_gid),
                            qos={
                                "reliability": int(q.reliability),
                                "durability": int(q.durability),
                                "history": int(q.history),
                                "depth": q.depth,
                                "deadline_ns": q.deadline.nanoseconds,
                                "lifespan_ns": q.lifespan.nanoseconds,
                                "liveliness": int(q.liveliness),
                                "lease_ns": q.liveliness_lease_duration.nanoseconds,
                            },
                        )
                    )
        service_qos = [
            {
                "name": x.srv_name,
                "profile": qos(x.qos_profile),
                "provenance": "configured public rclpy service/client qos_profile",
            }
            for x in list(self.service_clients.values()) + list(self.services)
        ]
        log(
            "endpoints",
            topics=topics,
            services=self.get_service_names_and_types(),
            actions=get_action_names_and_types(self),
            service_qos=service_qos,
        )

    def work(self):
        until = time.monotonic() + (3 if self.a.negative else 10)
        matched = False
        while time.monotonic() < until:
            matched = (
                all(p.get_subscription_count() > 0 for p in self.pub.values())
                and all(c.service_is_ready() for c in self.service_clients.values())
                and all(c.server_is_ready() for c in self.actions.values())
            )
            if matched:
                break
            time.sleep(0.02)
        self.endpoints()
        if self.a.negative:
            log(
                "isolation",
                peer_discovered=matched,
                received=self.received,
                subscriptions=[p.get_subscription_count() for p in self.pub.values()],
                services=[c.service_is_ready() for c in self.service_clients.values()],
                actions=[c.server_is_ready() for c in self.actions.values()],
            )
            return
        if not matched:
            raise TimeoutError("peer discovery exceeded 10 seconds")
        log("discovered")
        sample = packet(0, ROLE)
        log(
            "serialization_roundtrip",
            payload=plain(deserialize_message(serialize_message(sample), Packet)),
        )
        for i in range(100):
            for kind in self.service_clients:
                req = (
                    AddTwoInts.Request(a=i, b=1000 + i)
                    if kind == "standard"
                    else Echo.Request(
                        operation_id=operation(kind + "/service", i),
                        payload=packet(i, ROLE),
                    )
                )
                log(
                    "service_request",
                    kind=kind,
                    operation_id=operation(kind + "/service", i),
                    request=plain(req),
                )
                res = await_result(self.service_clients[kind].call_async(req))
                log(
                    "service_response",
                    kind=kind,
                    operation_id=operation(kind + "/service", i),
                    response=plain(res),
                )
        for i in range(20):
            for kind in self.actions:
                op = operation(kind + "/action", i)
                goal = (
                    Fibonacci.Goal(order=order(i))
                    if kind == "standard"
                    else Work.Goal(
                        operation_id=op, payload=packet(i, ROLE), mode=mode(i)
                    )
                )
                log("action_request", kind=kind, operation_id=op, goal=plain(goal))
                gh = await_result(
                    self.actions[kind].send_goal_async(
                        goal,
                        feedback_callback=lambda f, k=kind, o=op: log(
                            "action_feedback",
                            kind=k,
                            operation_id=o,
                            uuid=list(f.goal_id.uuid),
                            feedback=plain(f.feedback),
                        ),
                    )
                )
                log(
                    "action_response",
                    kind=kind,
                    operation_id=op,
                    accepted=gh.accepted,
                    uuid=list(gh.goal_id.uuid),
                )
                if not gh.accepted:
                    continue
                if mode(i) == 1:
                    time.sleep(0.03)
                    cancel = await_result(gh.cancel_goal_async())
                    log(
                        "action_cancel",
                        kind=kind,
                        operation_id=op,
                        return_code=cancel.return_code,
                        goals=[list(x.goal_id.uuid) for x in cancel.goals_canceling],
                    )
                result = await_result(gh.get_result_async())
                log(
                    "action_result",
                    kind=kind,
                    operation_id=op,
                    uuid=list(gh.goal_id.uuid),
                    status=result.status,
                    result=plain(result.result),
                )
        start = time.monotonic()
        for i in range(self.a.count):
            remaining = start + i / 100 - time.monotonic()
            if remaining > 0:
                time.sleep(remaining)
            # Independent producer literals, never read expected.json.
            standard = String(
                data=json.dumps(
                    {
                        "sequence": i,
                        "origin": ROLE,
                        "text": "ROSM fixture | café | robot 🤖",
                    },
                    ensure_ascii=False,
                )
            )
            custom = packet(i, ROLE)
            for kind, msg in [("standard", standard), ("custom", custom)]:
                if self.a.fault == "missing-sequence" and i == 17:
                    continue
                if self.a.fault == "payload" and i == 17:
                    if kind == "custom":
                        msg.label = "BROKEN"
                    else:
                        msg.data = msg.data.replace("ROSM", "BROKEN")
                before = time.monotonic_ns()
                self.pub[kind].publish(msg)
                after = time.monotonic_ns()
                log(
                    "topic_publish",
                    kind=kind,
                    publish_begin_ns=before,
                    publish_end_ns=after,
                    payload=plain(msg),
                )
        log("published", count=self.a.count, elapsed=time.monotonic() - start)
        until = time.monotonic() + 30
        while self.received < 2 * self.a.count and time.monotonic() < until:
            time.sleep(0.02)
        time.sleep(0.2)
        log("complete", received=self.received)


def main():
    global ROLE
    p = argparse.ArgumentParser()
    p.add_argument("--role", required=True)
    p.add_argument("--peer", required=True)
    p.add_argument("--case", required=True)
    p.add_argument("--count", type=int, default=10000)
    p.add_argument("--negative", action="store_true")
    p.add_argument("--fault", default="none")
    a = p.parse_args()
    ROLE = a.role
    rclpy.init()
    node = Peer(a)
    executor = MultiThreadedExecutor(num_threads=4)
    executor.add_node(node)
    thread = threading.Thread(target=executor.spin)
    thread.start()
    status = 0
    try:
        node.work()
    except Exception:
        status = 1
        log("failure", traceback=traceback.format_exc())
    finally:
        executor.shutdown()
        thread.join()
        node.destroy_node()
        rclpy.shutdown()
        log(
            "capture_complete",
            records_written=LOG_COUNT,
            format_ns=LOG_FORMAT_NS,
            write_and_lock_wait_ns=LOG_WRITE_NS,
        )
        OUTPUT.close()
    raise SystemExit(status)


if __name__ == "__main__":
    main()

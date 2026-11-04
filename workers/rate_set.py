"""Rate-only subscriptions for every topic drawn around the selection (#170).

Each is raw, so no message is deserialized (#104). At most LIMIT topics, in
the order drawn. replace() keeps an unchanged topic's subscription and rate,
so a refresh does not restart its window, unless the topic's QoS changed.
Without rclpy so it is tested alone.
"""
import runpy
from pathlib import Path

TopicRate = runpy.run_path(str(Path(__file__).with_name('topic_rate.py')))['TopicRate']
LIMIT = 12


class RateSet:
    def __init__(self, node, message, qos, stamps):
        # message: a type name to its class; qos: (topic, type name) -> profile;
        # stamps: () -> (wall_ns, sim_ns or None).
        self.node, self.message, self.qos, self.stamps = node, message, qos, stamps
        self.kept = {}

    def __bool__(self):
        return bool(self.kept)

    def replace(self, wanted):
        keys = list(dict.fromkeys((w['topic'], w['type']) for w in wanted))[:LIMIT]
        for key in [k for k in self.kept if k not in keys]:
            self.node.destroy_subscription(self.kept.pop(key)[0])
        for topic, type_name in keys:
            qos = self.qos(topic, type_name)
            if (topic, type_name) in self.kept:
                if self.kept[(topic, type_name)][2] == qos:
                    continue
                self.node.destroy_subscription(self.kept.pop((topic, type_name))[0])
            rate = TopicRate()
            try:
                handle = self.node.create_subscription(
                    self.message(type_name), topic, lambda raw, rate=rate: rate.arrived(*self.stamps()),
                    qos, raw=True)
            except Exception:
                continue  # No type support: that topic has no rate, the rest still do.
            self.kept[(topic, type_name)] = (handle, rate, qos)

    def report(self):
        now_ns = self.stamps()[0]
        return {topic: rate.report(now_ns) for (topic, _), (_, rate, _) in self.kept.items()}

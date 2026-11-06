"""Subscriptions for the Scene overlays (#354, spec #349).

The window names the LaserScan, Odometry and TFMessage topics of its turned
on overlays with each graph request. Each message becomes a compact feed for
the window, at most one per topic every PERIOD_NS: a scan's ranges (a
non-finite range stays a float here; emit spells it as finite_json does,
#104), an odometry pose, or the transforms of a TF topic merged since the
last feed, so a throttled /tf loses no frame. Without rclpy so it is tested
alone.
"""
import math
import sys

PERIOD_NS = 200_000_000
LIMIT = 6
SCAN, ODOMETRY, TF = 'sensor_msgs/msg/LaserScan', 'nav_msgs/msg/Odometry', 'tf2_msgs/msg/TFMessage'
# shortcut: a longer scan is strided to this many ranges to stay under the 64 KiB channel; use the bulk ring if a dense lidar needs every ray.
RANGES = 4000
# The window draws at most this many frames (FRAMES in overlays.rs); with
# poses kept to 4 places a TF feed stays under the 64 KiB channel (#349).
FRAMES = 64


def pose(position, rotation):
    return [round(v, 4) for v in (position.x, position.y, position.z, rotation.x, rotation.y, rotation.z, rotation.w)]


def stamp_ns(header):
    return header.stamp.sec*1_000_000_000+header.stamp.nanosec


def compact(type_name, message, pending):
    """The feed of one message, merged into its topic's unsent feed."""
    if type_name == SCAN:
        step = max(1, math.ceil(len(message.ranges)/RANGES))
        return {'frame': message.header.frame_id, 'stamp_ns': stamp_ns(message.header),
                'angle_min': message.angle_min, 'angle_increment': message.angle_increment*step,
                'range_min': message.range_min, 'range_max': message.range_max,
                'ranges': [round(r, 3) if math.isfinite(r) else r for r in message.ranges[::step]]}
    if type_name == ODOMETRY:
        p = message.pose.pose
        return {'frame': message.header.frame_id, 'child': message.child_frame_id,
                'stamp_ns': stamp_ns(message.header), 'pose': pose(p.position, p.orientation)}
    merged = {t['child']: t for t in (pending or {}).get('transforms', [])}
    for t in message.transforms:
        if t.child_frame_id not in merged and len(merged) >= FRAMES:
            continue
        merged[t.child_frame_id] = {'parent': t.header.frame_id, 'child': t.child_frame_id,
                                    'pose': pose(t.transform.translation, t.transform.rotation)}
    return {'transforms': list(merged.values())}


class SceneFeed:
    def __init__(self, node, message, qos, emit, now_ns):
        # message: a type name to its class; qos: (topic, type name) -> profile;
        # emit: one feed dict to the window; now_ns: () -> wall ns.
        self.node, self.message, self.qos, self.emit, self.now_ns = node, message, qos, emit, now_ns
        self.kept, self.pending, self.due = {}, {}, {}

    def replace(self, wanted):
        keys = list(dict.fromkeys((w['topic'], w['type']) for w in wanted
                                  if w['type'] in (SCAN, ODOMETRY, TF)))[:LIMIT]
        for key in [k for k in self.kept if k not in keys]:
            self.node.destroy_subscription(self.kept.pop(key))
            self.pending.pop(key, None)
        for key in keys:
            if key in self.kept:
                continue
            try:
                self.kept[key] = self.node.create_subscription(
                    self.message(key[1]), key[0],
                    lambda message, key=key: self.received(key, message), self.qos(*key))
            except Exception:
                continue  # No type support: that overlay stays empty, the rest still draw.

    def received(self, key, message):
        self.pending[key] = compact(key[1], message, self.pending.get(key))

    def tick(self):
        now = self.now_ns()
        for key in list(self.pending):
            if now >= self.due.get(key, 0):
                self.due[key] = now+PERIOD_NS
                feed = self.pending.pop(key)
                try:
                    self.emit({'topic': key[0], 'type': key[1], **feed})
                except Exception as error:
                    # A feed the channel refuses is dropped; the observer stays.
                    print(f'scene feed {key[0]} dropped: {error}', file=sys.stderr, flush=True)

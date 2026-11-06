#!/usr/bin/env python3
"""The Scene overlay feed (#354): one subscription per wanted overlay topic, throttled compact feeds, merged TF."""
import json
import math
import runpy
import unittest
from pathlib import Path
from types import SimpleNamespace as N

workers=Path(__file__).resolve().parents[1]/'workers'
feed=runpy.run_path(str(workers/'scene_feed.py'))
SceneFeed, SCAN, ODOMETRY, TF=feed['SceneFeed'], feed['SCAN'], feed['ODOMETRY'], feed['TF']
finite=runpy.run_path(str(workers/'finite_json.py'))['finite']

class FakeNode:
    def __init__(self):
        self.live={}
    def create_subscription(self, cls, topic, callback, qos):
        handle=object()
        self.live[handle]=(topic, callback)
        return handle
    def destroy_subscription(self, handle):
        del self.live[handle]
    def deliver(self, topic, message):
        for name, callback in list(self.live.values()):
            if name==topic: callback(message)

def header(frame):
    return N(frame_id=frame, stamp=N(sec=1, nanosec=5))

def vector(x=0., y=0., z=0., w=None):
    return N(x=x, y=y, z=z) if w is None else N(x=x, y=y, z=z, w=w)

def transform(parent, child, x):
    return N(header=header(parent), child_frame_id=child, transform=N(translation=vector(x), rotation=vector(w=1.)))

class SceneFeedContract(unittest.TestCase):
    def setUp(self):
        self.node=FakeNode()
        self.now=[0]
        self.sent=[]
        self.feed=SceneFeed(self.node, lambda t: t, lambda topic, t: 'qos', self.sent.append, lambda: self.now[0])

    def test_only_overlay_types_are_subscribed_and_a_removed_one_is_dropped(self):
        self.feed.replace([{'topic':'/scan','type':SCAN},{'topic':'/chatter','type':'std_msgs/msg/String'}])
        self.assertEqual(sorted(t for t, _ in self.node.live.values()), ['/scan'])
        self.feed.replace([])
        self.assertEqual(self.node.live, {})

    def test_an_infinite_range_stays_and_is_spelled_finite_for_the_window(self):
        self.feed.replace([{'topic':'/scan','type':SCAN}])
        scan=N(header=header('base_scan'), angle_min=0., angle_increment=.1, range_min=.12, range_max=3.5,
               ranges=[math.inf, .4219, math.nan])
        self.node.deliver('/scan', scan)
        self.feed.tick()
        self.assertEqual(finite(self.sent[0]['ranges']), ['.inf', .422, '.nan'])
        self.assertEqual(self.sent[0]['frame'], 'base_scan')

    def test_feeds_are_throttled_and_tf_merges_frames_meanwhile(self):
        self.feed.replace([{'topic':'/tf','type':TF}])
        self.node.deliver('/tf', N(transforms=[transform('odom','base_footprint',1.)]))
        self.feed.tick()
        self.node.deliver('/tf', N(transforms=[transform('base_footprint','wheel',2.)]))
        self.node.deliver('/tf', N(transforms=[transform('odom','base_footprint',3.)]))
        self.now[0]=100_000_000
        self.feed.tick()
        self.assertEqual(len(self.sent), 1, 'a second feed inside the period')
        self.now[0]=200_000_000
        self.feed.tick()
        frames={t['child']:t['pose'][0] for t in self.sent[1]['transforms']}
        self.assertEqual(frames, {'base_footprint':3., 'wheel':2.})

    def test_odometry_keeps_its_frames_and_pose(self):
        self.feed.replace([{'topic':'/odom','type':ODOMETRY}])
        odom=N(header=header('odom'), child_frame_id='base_footprint',
               pose=N(pose=N(position=vector(1., 2.), orientation=vector(w=1.))))
        self.node.deliver('/odom', odom)
        self.feed.tick()
        self.assertEqual(self.sent[0]['pose'], [1., 2., 0., 0., 0., 0., 1.])
        self.assertEqual(self.sent[0]['stamp_ns'], 1_000_000_005)

    def test_a_large_tf_tree_is_capped_and_rounded_under_the_channel(self):
        self.feed.replace([{'topic':'/tf','type':TF}])
        frames=[transform('odom', f'link_{i:03d}_'+'x'*40, 1/3) for i in range(300)]
        self.node.deliver('/tf', N(transforms=frames))
        self.feed.tick()
        sent=self.sent[0]['transforms']
        self.assertEqual(len(sent), 64)
        self.assertEqual(sent[0]['pose'][0], .3333)
        self.assertLess(len(json.dumps(finite(self.sent[0])))+1, 65536)

    def test_a_refused_feed_is_dropped_and_the_next_still_goes(self):
        def refuse(value):
            raise RuntimeError('observation exceeds bounded 64 KiB control channel')
        self.feed.emit=refuse
        self.feed.replace([{'topic':'/tf','type':TF}])
        self.node.deliver('/tf', N(transforms=[transform('odom','base_footprint',1.)]))
        self.feed.tick()
        self.feed.emit=self.sent.append
        self.now[0]=200_000_000
        self.node.deliver('/tf', N(transforms=[transform('odom','base_footprint',2.)]))
        self.feed.tick()
        self.assertEqual(self.sent[0]['transforms'][0]['pose'][0], 2.)

if __name__=='__main__':
    unittest.main()

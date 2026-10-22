#!/usr/bin/env python3
"""The selected topic's rate (#157): measured against /clock when it is published, against wall time otherwise."""
import json
import math
import runpy
import unittest
from pathlib import Path

workers=Path(__file__).resolve().parents[1]/'workers'
TopicRate=runpy.run_path(str(workers/'topic_rate.py'))['TopicRate']
finite=runpy.run_path(str(workers/'finite_json.py'))['finite']
S=1_000_000_000

def strict(text):
    def refuse(token): raise ValueError('non-finite JSON token '+token)
    return json.loads(text,parse_constant=refuse)

class TopicRateContract(unittest.TestCase):
    def test_rate_is_reported_against_clock_when_published(self):
        rate=TopicRate()
        # Simulation runs at half real time: 0.2 s sim per 0.4 s wall.
        for i in range(5): rate.arrived(i*S*4//10, 10*S+i*S//5)
        self.assertEqual(rate.report(), {'hz':5.0,'clock':'sim','preview_hz':None})

    def test_rate_is_reported_against_wall_time_without_clock(self):
        rate=TopicRate()
        for i in range(5): rate.arrived(i*S*4//10, None)
        self.assertEqual(rate.report(), {'hz':2.5,'clock':'wall','preview_hz':None})

    def test_preview_rate_counts_only_the_delivered_samples(self):
        rate=TopicRate()
        for i in range(11):
            rate.arrived(i*S//10, None)
            if i%2==0: rate.previewed(i*S//10, None)
        self.assertEqual(rate.report(), {'hz':10.0,'clock':'wall','preview_hz':5.0})

    def test_arrivals_older_than_the_window_are_dropped(self):
        rate=TopicRate()
        for i in range(3): rate.arrived(i*S, None)
        rate.arrived(10*S, None)
        self.assertEqual(rate.report()['hz'], None)

    def test_laser_scan_with_infinite_ranges_keeps_every_sample_valid(self):
        # #104 regression: a paused simulation gives equal /clock stamps, so the
        # rate must not divide by zero, and the inf rays must not reach the wire.
        rate=TopicRate()
        for i in range(20):
            rate.arrived(i*S//5, 12*S)
            rate.previewed(i*S//5, 12*S)
            detail={'topic':'/scan','type':'sensor_msgs/msg/LaserScan','rate':rate.report(),
                    'value':{'ranges':[math.inf,1.28,-math.inf,math.nan],'range_max':3.5}}
            sample=strict(json.dumps(finite(detail)))
            self.assertEqual(sample['value']['ranges'],['.inf',1.28,'-.inf','.nan'])
            self.assertEqual(sample['rate'],{'hz':None,'clock':'sim','preview_hz':None})

if __name__=='__main__':unittest.main()

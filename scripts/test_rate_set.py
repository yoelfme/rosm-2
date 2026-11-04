#!/usr/bin/env python3
"""The rate set (#170): rate-only raw subscriptions for every drawn topic, at most 12, replaced when the drawn set changes."""
import runpy
import unittest
from pathlib import Path

workers=Path(__file__).resolve().parents[1]/'workers'
RateSet=runpy.run_path(str(workers/'rate_set.py'))['RateSet']
S=1_000_000_000

class FakeNode:
    def __init__(self):
        self.live={}
        self.created=[]
    def create_subscription(self, cls, topic, callback, qos, raw=False):
        if cls is None: raise ValueError('type_support_unavailable')
        handle=object()
        self.live[handle]=(topic, callback)
        self.created.append({'topic':topic,'raw':raw,'qos':qos})
        return handle
    def destroy_subscription(self, handle):
        del self.live[handle]
    def topics(self):
        return sorted(topic for topic, _ in self.live.values())
    def deliver(self, topic):
        for name, callback in list(self.live.values()):
            if name==topic: callback(b'\x00')

def message(type_name):
    return None if type_name=='custom_msgs/msg/Unknown' else type_name

def drawn(*names):
    return [{'topic':name,'type':'std_msgs/msg/String'} for name in names]

class RateSetContract(unittest.TestCase):
    def setUp(self):
        self.node=FakeNode()
        self.time=[0, None]
        self.qos={}
        self.rates=RateSet(self.node, message, qos=lambda topic, type_name: self.qos.get(topic, 'best_effort'),
                           stamps=lambda: tuple(self.time))

    def test_every_drawn_topic_gets_one_raw_subscription(self):
        self.rates.replace(drawn('/scan','/odom'))
        self.assertEqual(self.node.topics(), ['/odom','/scan'])
        self.assertTrue(all(c['raw'] for c in self.node.created))

    def test_the_set_is_capped_at_twelve_in_the_drawn_order(self):
        names=[f'/t{i:02}' for i in range(15)]
        self.rates.replace(drawn(*names))
        self.assertEqual(self.node.topics(), names[:12])

    def test_a_changed_set_is_replaced_and_unchanged_topics_keep_their_rate(self):
        self.rates.replace(drawn('/scan','/odom'))
        for i in range(5):
            self.time[0]=i*S//10
            self.node.deliver('/scan')
        self.rates.replace(drawn('/scan','/cmd_vel'))
        self.assertEqual(self.node.topics(), ['/cmd_vel','/scan'])
        self.assertEqual(len(self.node.created), 3, 'an unchanged topic was subscribed again')
        report=self.rates.report()
        self.assertEqual(report['/scan'], {'hz':10.0,'clock':'wall','preview_hz':None})
        self.assertEqual(report['/cmd_vel']['hz'], None)
        self.assertNotIn('/odom', report)

    def test_an_empty_set_drops_every_subscription(self):
        self.rates.replace(drawn('/scan'))
        self.rates.replace([])
        self.assertEqual(self.node.topics(), [])
        self.assertEqual(self.rates.report(), {})
        self.assertFalse(self.rates)

    def test_a_topic_without_type_support_is_skipped(self):
        self.rates.replace(drawn('/scan')+[{'topic':'/custom','type':'custom_msgs/msg/Unknown'}])
        self.assertEqual(self.node.topics(), ['/scan'])
        self.assertTrue(self.rates)

    def test_arrivals_are_counted_against_clock_when_published(self):
        self.rates.replace(drawn('/clocked'))
        for i in range(5):
            self.time[:]=[i*S*4//10, 10*S+i*S//5]
            self.node.deliver('/clocked')
        self.assertEqual(self.rates.report()['/clocked'], {'hz':5.0,'clock':'sim','preview_hz':None})

    def test_a_topic_whose_publisher_stopped_loses_its_rate(self):
        self.rates.replace(drawn('/scan'))
        for i in range(5):
            self.time[0]=i*S//10
            self.node.deliver('/scan')
        self.time[0]=10*S
        self.assertEqual(self.rates.report()['/scan']['hz'], None)

    def test_a_topic_gets_its_own_qos_and_a_changed_qos_subscribes_again(self):
        # An Image with reliable publishers gets a reliable reader (#299).
        self.rates.replace(drawn('/camera','/scan'))
        self.qos['/camera']='reliable'
        self.rates.replace(drawn('/camera','/scan'))
        self.assertEqual(self.node.topics(), ['/camera','/scan'])
        self.assertEqual([(c['topic'],c['qos']) for c in self.node.created],
                         [('/camera','best_effort'),('/scan','best_effort'),('/camera','reliable')])

if __name__=='__main__':unittest.main()

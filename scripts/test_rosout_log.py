#!/usr/bin/env python3
"""The observer's /rosout lines (#154): each message is one log frame with node, severity and stamp, without ROSM-2's own observer."""
import runpy
import unittest
from pathlib import Path
from types import SimpleNamespace

workers=Path(__file__).resolve().parents[1]/'workers'
RosoutLog=runpy.run_path(str(workers/'rosout_log.py'))['RosoutLog']
S=1_000_000_000

def message(name='turtlesim', level=30, text='Oh no! I hit the wall!', sec=12, nanosec=300_000_000):
    return SimpleNamespace(stamp=SimpleNamespace(sec=sec, nanosec=nanosec), level=level, name=name, msg=text,
                           file='turtle_frame.cpp', function='updateTurtles', line=170)

class RosoutLogContract(unittest.TestCase):
    def test_a_message_becomes_one_log_with_node_severity_and_stamp(self):
        self.assertEqual(RosoutLog('rosm_observer_0123').log(message(), 0),
                         {'stamp_ns':12_300_000_000,'node':'turtlesim','severity':'WARN',
                          'text':'Oh no! I hit the wall!','dropped':0})

    def test_each_ros_level_has_its_word(self):
        logs=RosoutLog('rosm_observer_0123')
        words=[logs.log(message(level=level), 0)['severity'] for level in (10,20,30,40,50)]
        self.assertEqual(words, ['DEBUG','INFO','WARN','ERROR','FATAL'])

    def test_rosm_observer_lines_are_left_out(self):
        logs=RosoutLog('rosm_observer_')
        self.assertIsNone(logs.log(message(name='rosm_observer_0123456789ab'), 0))
        self.assertIsNotNone(logs.log(message(name='talker'), 0))

    def test_a_chatty_second_is_capped_and_the_next_line_counts_the_skipped(self):
        logs=RosoutLog('rosm_observer_')
        kept=[logs.log(message(), i) for i in range(150)]
        self.assertEqual(sum(1 for log in kept if log), 100)
        self.assertEqual(logs.log(message(), S)['dropped'], 50)
        self.assertEqual(logs.log(message(), S)['dropped'], 0)

    def test_a_long_text_stays_inside_the_control_frame(self):
        log=RosoutLog('rosm_observer_').log(message(text='\U0001F422'*20_000, name='n'*5000), 0)
        import json
        self.assertLess(len(json.dumps(log)), 65536-1024)

if __name__=='__main__':unittest.main()

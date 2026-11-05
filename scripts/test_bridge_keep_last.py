#!/usr/bin/env python3
"""A full bridge queue without ROS (#311): it drops its oldest messages, like a ROS
KEEP_LAST publisher of that depth, delivers the newest in order, and logs the
drops of a reliable mapping at most once a second with their count."""
from collections import deque
import io
import runpy
import unittest
from pathlib import Path

common = runpy.run_path(str(Path(__file__).resolve().parents[1]/'workers/bridge/common.py'))


class KeepLast(unittest.TestCase):
    def test_a_full_queue_drops_the_oldest_and_keeps_the_newest_in_order(self):
        messages, depth = deque(), 16
        drops = [common['keep_last'](messages, n, depth) for n in range(1, 41)]
        self.assertEqual(drops, [False]*16 + [True]*24)
        self.assertEqual(list(messages), list(range(25, 41)))

    def test_a_reliable_queue_logs_its_drops_once_a_second_with_the_count(self):
        now = [10.0]; out = io.StringIO()
        log = common['DropLog'](clock=lambda: now[0], out=out)
        for total in range(1, 6):
            log.drop('cmd_vel', 16, total)
        now[0] = 11.5
        log.drop('cmd_vel', 16, 6)
        self.assertEqual(out.getvalue().splitlines(), [
            'bridge: full reliable queue cmd_vel (depth 16) dropped its oldest 1 message(s); 1 dropped in all',
            'bridge: full reliable queue cmd_vel (depth 16) dropped its oldest 5 message(s); 6 dropped in all'])

    def test_the_queue_faults_are_gone(self):
        root = Path(__file__).resolve().parents[1]
        for source in ('workers/bridge/native.cc', 'workers/bridge/ros.py'):
            self.assertNotIn('queue saturated', (root/source).read_text())


if __name__ == '__main__':
    unittest.main()

#!/usr/bin/env python3
"""Observer sample encoding: non-finite floats become their YAML spellings, as ros2 topic echo prints them."""
import json
import math
import runpy
import unittest
from pathlib import Path

finite=runpy.run_path(str(Path(__file__).resolve().parents[1]/'workers/finite_json.py'))['finite']

class FiniteContract(unittest.TestCase):
    def test_laser_scan_ranges_with_infinite_rays_encode(self):
        sample={'ranges':[math.inf,1.28,-math.inf,math.nan],'range_max':3.5,'header':{'frame_id':'base_scan'}}
        encoded=json.dumps(finite(sample))
        self.assertEqual(json.loads(encoded),{'ranges':['.inf',1.28,'-.inf','.nan'],'range_max':3.5,'header':{'frame_id':'base_scan'}})
        self.assertNotIn('Infinity',encoded);self.assertNotIn('NaN',encoded)
    def test_finite_values_are_unchanged(self):
        sample={'x':1.0,'n':3,'s':'text','b':True,'none':None,'nested':[[0.5],{'k':2.0}]}
        self.assertEqual(finite(sample),sample)
    def test_tuples_keep_order(self):
        self.assertEqual(finite((math.inf,0.0)),['.inf',0.0])

if __name__=='__main__':unittest.main()

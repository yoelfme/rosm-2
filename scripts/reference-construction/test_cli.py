"""Public construction checks. Synthetic timing records are validation tests only."""
from pathlib import Path
import json
import subprocess
import sys
import tempfile
import unittest
HERE=Path(__file__).resolve().parent
class Construction(unittest.TestCase):
 def test_processing_observation_distinguishes_unavailable_from_zero(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   (root/'observer-cost.json').write_text(json.dumps({'samples':2,'postupdate_callback_cpu_ns':3,'engine_start_cpu_ns':10,'engine_end_cpu_ns':20,'first_sim_ns':1000000,'last_sim_ns':2000000,'first_wall_ns':30,'last_wall_ns':50}))
   (root/'collector-cost.json').write_text(json.dumps({'clock':'thread CPU','streams':{'/imu':{'count':2,'cpu_ns':4}}}))
   command=[sys.executable,str(HERE/'check.py'),'observations',str(root),'--family','wheeled']
   result=subprocess.run(command,capture_output=True,text=True)
   self.assertEqual(result.returncode,0,result.stdout+result.stderr)
   (root/'observer-cost.json').unlink()
   result=subprocess.run(command,capture_output=True,text=True)
   self.assertNotEqual(result.returncode,0)
 def test_camera_targets_require_camera_bound_scene_observation(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   cameras={'backend_fsaa_choices':[1,2,4],'cameras':[{'name':'rig::body::rgb','width':640,'height':480,'camera_requested_aa':4}]}
   (root/'render-cameras.json').write_text(json.dumps(cameras))
   row={'camera':'rig::body::rgb','width':640,'height':480,'resident':True,'viewport_present':True,'target_present':True,'pixel_format':'PFG_RGBA8_UNORM_SRGB','actual_color_samples':4,'actual_coverage_samples':0,'texture_requested_color_samples':4,'texture_name':'runtime-target'}
   (root/'camera-targets.jsonl').write_text(json.dumps(row)+'\n')
   command=[sys.executable,str(HERE/'check.py'),'observations',str(root),'--family','resource']
   result=subprocess.run(command,capture_output=True,text=True)
   self.assertEqual(result.returncode,0,result.stdout+result.stderr)
   row['resident']=False
   (root/'camera-targets.jsonl').write_text(json.dumps(row)+'\n')
   result=subprocess.run(command,capture_output=True,text=True)
   self.assertNotEqual(result.returncode,0,'unresident target cannot supply effective samples')
if __name__=='__main__':unittest.main()

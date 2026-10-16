#!/usr/bin/env python3
"""Public fixture/capture/checker boundary tests. No native-sensor mocks."""
import json
import os
import gzip
import hashlib
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
HERE=Path(__file__).resolve().parent
class Construction(unittest.TestCase):
 def test_accepted_variants_are_complete_and_separate_noise_conditions(self):
  with tempfile.TemporaryDirectory() as tmp:
   result=subprocess.run([sys.executable,str(HERE/'generate.py'),'--output',tmp],capture_output=True,text=True)
   self.assertEqual(result.returncode,0,result.stderr)
   for variant,width,height,pose in [('P1',640,480,'0 0 1 0 0 0'),('P2',320,240,'0.2 0.1 1.2 0 0 0.2617993877991494')]:
    for condition in ['deterministic','noise']:
     root=ET.parse(Path(tmp)/f'{variant}-{condition}.sdf').getroot()
     self.assertEqual(root.attrib['version'],'1.9')
     model=root.find("world/model[@name='sensor_rig']")
     self.assertEqual(model.findtext('pose'),pose)
     for name,sigma in [('rgb',.01),('depth',.002)]:
      sensor=model.find(f"link/sensor[@name='{name}']")
      self.assertEqual(sensor.findtext('update_rate'),'15')
      self.assertEqual(sensor.findtext('camera/image/width'),str(width))
      self.assertEqual(sensor.findtext('camera/image/height'),str(height))
      self.assertEqual(sensor.findtext('camera/clip/near'),'0.1')
      self.assertEqual(sensor.findtext('camera/clip/far'),'10')
      self.assertEqual(sensor.findtext('camera/optical_frame_id'),'camera_optical')
      self.assertEqual(float(sensor.findtext('camera/noise/stddev')),sigma if condition=='noise' else 0)
     for name,x in [('target_near','0.51'),('target_mid','2.01'),('white','5.01')]:
      self.assertEqual(root.findtext(f"world/model[@name='{name}']/pose").split()[0],x)
     self.assertEqual(root.findtext("world/model[@name='ground']/link/collision/surface/friction/ode/mu"),'0.8')
     self.assertEqual(root.findtext("world/model[@name='ground']/link/collision/max_contacts"),'20')
     self.assertEqual(root.findtext("world/model[@name='ground']/link/inertial/mass"),'1')
     self.assertEqual(root.findtext("world/model[@name='sensor_rig']/link/inertial/mass"),'1')
     self.assertEqual(len([m for m in root.findall('world/model') if m.attrib['name'].startswith('common_box_')]),20)
     self.assertEqual(root.findtext("world/model[@name='occluder']/link/visual/geometry/box/size"),'0.02 0.5 0.5')
class NativeCapture(unittest.TestCase):
 def test_real_sensor_capture_passes_independent_construction_checker(self):
  capture=os.environ.get('PERCEPTION_CAPTURE')
  if not capture:self.skipTest('set PERCEPTION_CAPTURE to a real immutable attempt')
  result=subprocess.run([sys.executable,str(HERE/'check.py'),capture],capture_output=True,text=True)
  self.assertEqual(result.returncode,0,result.stdout+result.stderr)
  report=json.loads(result.stdout)
  self.assertEqual(report['construction'],'valid_descriptive_only')
  self.assertEqual(report['release_gate'],'blocked')
 def test_checker_rejects_resealed_fabricated_source_receipt_identity(self):
  capture=os.environ.get('PERCEPTION_CAPTURE')
  if not capture:self.skipTest('set PERCEPTION_CAPTURE to a real immutable attempt')
  with tempfile.TemporaryDirectory() as tmp:
   target=Path(tmp)/'tampered';shutil.copytree(capture,target)
   changed=target/'cloud-published.jsonl.gz'
   with gzip.open(changed,'rt') as f:rows=[json.loads(line) for line in f]
   rows[0]['source_receipt_monotonic_ns']=1
   with gzip.open(changed,'wt') as f:
    for row in rows:f.write(json.dumps(row)+'\n')
   index=json.loads((target/'index.json').read_text())
   for entry in index['artifacts']:
    if entry['path']==changed.name:entry.update(bytes=changed.stat().st_size,sha256=hashlib.sha256(changed.read_bytes()).hexdigest())
   (target/'index.json').write_text(json.dumps(index))
   result=subprocess.run([sys.executable,str(HERE/'check.py'),str(target)],capture_output=True,text=True)
   self.assertNotEqual(result.returncode,0,result.stdout[:1000]+result.stderr)
   self.assertIn('source receipt identity',result.stdout)
 def test_real_noise_workload_is_compared_with_separate_deterministic_capture(self):
  deterministic=os.environ.get('PERCEPTION_CAPTURE');noise=os.environ.get('PERCEPTION_NOISE')
  if not deterministic or not noise:self.skipTest('set both actual reference capture paths')
  result=subprocess.run([sys.executable,str(HERE/'compare.py'),deterministic,noise],capture_output=True,text=True)
  self.assertEqual(result.returncode,0,result.stdout[:1000]+result.stderr)
  report=json.loads(result.stdout)
  self.assertEqual(report['construction'],'separate_noise_workload_observed')
  self.assertGreater(report['rgb_output_changed_values'],0)
  self.assertGreater(report['depth_output_changed_finite_values'],0)
  self.assertEqual(report['release_gate'],'blocked')
 def test_checker_rejects_resealed_wrong_frame_resolution_and_renderer(self):
  capture=os.environ.get('PERCEPTION_CAPTURE')
  if not capture:self.skipTest('set PERCEPTION_CAPTURE to a real immutable attempt')
  for mutation,reason in [('frame','optical frame'),('resolution','accepted full resolution'),('renderer','renderer missing or silently substituted'),('channels','wrong RGB channels')]:
   with self.subTest(mutation=mutation),tempfile.TemporaryDirectory() as tmp:
    target=Path(tmp)/'tampered';shutil.copytree(capture,target);extra_changed=[]
    if mutation=='frame':
     changed=target/'rgb.jsonl.gz'
     with gzip.open(changed,'rt') as f:rows=[json.loads(line) for line in f]
     rows[0]['message']['header']['data'][0]['value']=['incorrect_body_frame']
     with gzip.open(changed,'wt') as f:
      for row in rows:f.write(json.dumps(row)+'\n')
    elif mutation=='resolution':
     changed=target/'profile.json';profile=json.loads(changed.read_text());profile['dimensions']=[96,64];changed.write_text(json.dumps(profile))
    elif mutation=='channels':
     changed=target/'rgb.jsonl.gz';arrays=target/'rgb.data.gz';extra_changed=[arrays]
     with gzip.open(changed,'rt') as f:rows=[json.loads(line) for line in f]
     with gzip.open(arrays,'rb') as f:buffer=bytearray(f.read())
     buffer[0::3],buffer[2::3]=buffer[2::3],buffer[0::3]
     offset=0
     for row in rows:
      size=row['data_bytes'];row['data_sha256']=hashlib.sha256(buffer[offset:offset+size]).hexdigest();offset+=size
     with gzip.open(arrays,'wb',compresslevel=1) as f:f.write(buffer)
     with gzip.open(changed,'wt') as f:
      for row in rows:f.write(json.dumps(row)+'\n')
    else:
     changed=target/'home/.gz/rendering/ogre2.log';changed.write_text(changed.read_text().replace('GL_RENDERER = llvmpipe','GL_RENDERER = substituted'))
    index=json.loads((target/'index.json').read_text())
    for entry in index['artifacts']:
     if entry['path'] in [str(path.relative_to(target)) for path in [changed]+extra_changed]:
      path=target/entry['path'];entry.update(bytes=path.stat().st_size,sha256=hashlib.sha256(path.read_bytes()).hexdigest())
    (target/'index.json').write_text(json.dumps(index))
    result=subprocess.run([sys.executable,str(HERE/'check.py'),str(target)],capture_output=True,text=True)
    self.assertNotEqual(result.returncode,0,result.stdout[:1000]+result.stderr)
    self.assertIn(reason,result.stdout)
if __name__=='__main__':unittest.main()

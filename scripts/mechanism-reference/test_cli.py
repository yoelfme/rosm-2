#!/usr/bin/env python3
"""Accepted seam: generated assets and real reference capture/check CLI."""
import json
import gzip
import hashlib
import shutil
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
HERE=Path(__file__).resolve().parent
class Mechanism(unittest.TestCase):
 def test_both_serial_variants_have_accepted_inertia_axes_and_force_mode(self):
  with tempfile.TemporaryDirectory() as tmp:
   out=Path(tmp);subprocess.run([sys.executable,str(HERE/'generate.py'),str(out)],check=True)
   for variant,length,mass,iyy in [('J1',.3,.5,.003854166666666667),('J2',.45,1.,.008541666666666668)]:
    root=ET.parse(out/(variant+'-motion.sdf')).getroot();self.assertEqual(root.attrib['version'],'1.9');model=root.find("world/model[@name='mechanism']")
    link=model.find("link[@name='link2']");self.assertEqual([float(x) for x in link.findtext('collision/geometry/box/size').split()],[length,.05,.05]);self.assertAlmostEqual(float(link.findtext('inertial/inertia/iyy')),iyy,places=15)
    self.assertEqual(float(model.findtext("link[@name='slider']/inertial/mass")),mass)
    for joint,axis,lo,hi,effort,damping,friction in [('joint1','0 1 0',-1.57,1.57,5,.1,.05),('joint2','0 1 0',-1.57,1.57,5,.1,.05),('slide','1 0 0',0,.2,10,1,.1)]:
     element=model.find("joint[@name='%s']"%joint);self.assertEqual(element.findtext('axis/xyz'),axis)
     for key,value in [('lower',lo),('upper',hi),('effort',effort)]:self.assertEqual(float(element.findtext('axis/limit/'+key)),value)
     self.assertEqual(float(element.findtext('axis/dynamics/damping')),damping);self.assertEqual(float(element.findtext('axis/dynamics/friction')),friction)
     controller=next(p for p in model.findall('plugin') if p.findtext('joint_name')==joint)
     self.assertEqual(controller.findtext('use_force_commands'),'true');self.assertEqual(float(controller.findtext('cmd_max')),effort);self.assertEqual(float(controller.findtext('cmd_min')),-effort)
    pendulum=ET.parse(out/(variant+'-pendulum.sdf')).getroot();self.assertFalse(pendulum.findall(".//plugin[@filename='gz-sim-joint-controller-system']"))
    self.assertEqual(pendulum.findtext("world/plugin[@name='rosm::MechanismObserver']/initial_position"),'0.3')
 @unittest.skipUnless(os.getenv('MECHANISM_REFERENCE_ATTEMPT'), 'set real complete motion capture path')
 def test_real_motion_and_semantic_corruption_are_distinguished(self):
  source=Path(os.environ['MECHANISM_REFERENCE_ATTEMPT']).resolve()
  def cli(path):
   result=subprocess.run([sys.executable,str(HERE/'check.py'),str(path)],capture_output=True,text=True)
   return result.returncode,json.loads(result.stdout)
  code,report=cli(source);self.assertEqual(code,0,report);self.assertEqual(report['construction'],'verified_discrete_capture');self.assertEqual(report['gate_result'],'blocked')
  for mutation in ['missing_joint_stream','wrong_ground','wrong_mass','wrong_published_joint','wrong_axis','wrong_inertia','wrong_limit','force_over_cap','kinematic_override','wrong_frame','wrong_program','missing_sample','hash_change']:
   with self.subTest(mutation=mutation),tempfile.TemporaryDirectory() as tmp:
    out=Path(tmp)/'capture';shutil.copytree(source,out)
    if mutation=='missing_joint_stream':(out/'joint.jsonl.gz').unlink()
    elif mutation=='wrong_ground':
     p=out/'world.sdf';tree=ET.parse(p);tree.find("world/model[@name='ground']/link/collision/geometry/plane/size").text='10 20';tree.write(p)
    elif mutation in ['wrong_axis','wrong_mass','wrong_inertia','wrong_limit']:
     p=out/'effective.json';data=json.loads(p.read_text())
     if mutation=='wrong_axis':data['joints']['joint1']['axis']=[1,0,0]
     elif mutation=='wrong_limit':data['joints']['slide']['upper']=.3
     elif mutation=='wrong_mass':data['links']['mechanism/link2']['mass_kg']=.6
     else:data['links']['mechanism/link2']['inertia_kg_m2'][1]*=2
     p.write_text(json.dumps(data))
    elif mutation=='wrong_published_joint':
     p=out/'joint.jsonl.gz'
     with gzip.open(p,'rt') as stream:data=[json.loads(line) for line in stream]
     next(row for row in data if row['message']['header']['stamp'].get('nsec',0))['message']['joint'][1]['axis1']['position']+=.1
     with gzip.open(p,'wt') as stream:
      for row in data:stream.write(json.dumps(row)+'\n')
    elif mutation=='hash_change':(out/'world.sdf').write_text((out/'world.sdf').read_text()+' ')
    else:
     p=out/'truth.jsonl.gz'
     with gzip.open(p,'rt') as stream:data=[json.loads(line) for line in stream]
     if mutation=='missing_sample':data.pop(100)
     elif mutation=='force_over_cap':data[100]['joints']['joint1']['force_command']=[5.01]
     elif mutation=='kinematic_override':data[100]['joints']['joint1']['kinematic_velocity_command']=[.5]
     elif mutation=='wrong_frame':data[100]['links']['mechanism/link2']['position_m'][0]+=.01
     elif mutation=='wrong_program':data[100]['command']['direction']=-1
     with gzip.open(p,'wt') as stream:
      for row in data:stream.write(json.dumps(row)+'\n')
    # Rehash semantic corruptions to prove validation beyond file integrity.
    if mutation!='hash_change':
     index=json.loads((out/'index.json').read_text());index['artifacts']=[{'path':p.relative_to(out).as_posix(),'bytes':p.stat().st_size,'sha256':hashlib.sha256(p.read_bytes()).hexdigest()} for p in sorted(out.rglob('*')) if p.is_file() and p.name!='index.json'];(out/'index.json').write_text(json.dumps(index))
    code,report=cli(out);self.assertNotEqual(code,0,report);self.assertEqual(report['construction'],'blocked')
if __name__=='__main__':unittest.main()


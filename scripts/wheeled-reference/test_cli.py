#!/usr/bin/env python3
"""Checks at the accepted expanded-asset and capture-checking public seams."""
import json
import gzip
import hashlib
import os
import shutil
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
import xml.etree.ElementTree as ET
HERE=Path(__file__).resolve().parent
class WheeledAssets(unittest.TestCase):
    def test_both_accepted_variants_have_analytic_inertia_and_full_sensor_workload(self):
        with tempfile.TemporaryDirectory() as tmp:
            out=Path(tmp)
            subprocess.run([sys.executable,str(HERE/'generate.py'),str(out)],check=True)
            for variant,radius,track,ixx,iyy in [('W1',.1,.4,.0006583333333333334,.00125),('W2',.15,.5,.0014395833333333333,.0028125)]:
                root=ET.parse(out/f'{variant}-motion.sdf').getroot()
                self.assertEqual(root.attrib['version'],'1.9')
                world=root.find('world'); model=world.find("model[@name='robot']")
                links={l.attrib['name']:l for l in model.findall('link')}
                self.assertAlmostEqual(sum(float(l.findtext('inertial/mass')) for l in links.values()),5)
                for axis,value in zip(['ixx','iyy','izz'],[.04820833333333334,.10754166666666667,.12608333333333333]): self.assertAlmostEqual(float(links['chassis'].findtext('inertial/inertia/'+axis)),value,places=15)
                for name in ['left','right']:
                    self.assertAlmostEqual(float(links[name].findtext('inertial/inertia/ixx')),ixx)
                    self.assertAlmostEqual(float(links[name].findtext('inertial/inertia/iyy')),iyy)
                    self.assertEqual(float(links[name].findtext('collision/geometry/cylinder/radius')),radius)
                poses=[float(links[n].findtext('pose').split()[1]) for n in ['left','right']]
                self.assertAlmostEqual(poses[0]-poses[1],track)
                sensors=links['chassis'].findall('sensor')
                for name,layers in [('planar',1),('multi',16)]:
                    s=next(x for x in sensors if x.attrib['name']==name)
                    self.assertEqual(int(s.findtext('lidar/scan/horizontal/samples')),720)
                    self.assertEqual(int(s.findtext('lidar/scan/vertical/samples')),layers)
                    self.assertEqual(float(s.findtext('update_rate')),10)
                self.assertEqual(len([x for x in world.findall('model') if x.attrib['name'].startswith('box_')]),20)
                self.assertAlmostEqual(float(links['support'].findtext('inertial/inertia/ixx')),.000032)
                self.assertEqual(model.find("joint[@name='support_mount']").attrib['type'],'fixed')

    @unittest.skipUnless(os.environ.get('ROSM_WHEELED_TRIAL'), 'requires complete real capture via ROSM_WHEELED_TRIAL')
    def test_complete_capture_and_resealed_missing_sample_fail_closed(self):
        trial=Path(os.environ['ROSM_WHEELED_TRIAL']).resolve()
        checked=subprocess.run([sys.executable,str(HERE/'check.py'),str(trial)],capture_output=True,text=True)
        self.assertEqual(checked.returncode,0,checked.stdout+checked.stderr)
        report=json.loads(checked.stdout)
        self.assertEqual(report['construction'],'verified_discrete_capture')
        self.assertEqual(report['gate_result'],'blocked')
        with tempfile.TemporaryDirectory() as tmp:
            copy=Path(tmp)/'trial';shutil.copytree(trial,copy)
            raw=copy/'imu.jsonl.gz'
            with gzip.open(raw,'rt') as f: rows=[json.loads(line) for line in f]
            # Preserve receipt numbering and reseal bytes: completeness must be
            # semantic, never just the producer's hashes or its success status.
            del rows[len(rows)//2]
            with gzip.open(raw,'wt') as f:
                for i,row in enumerate(rows,1):row['sequence']=i;f.write(json.dumps(row)+'\n')
            index=json.loads((copy/'index.json').read_text())
            for artifact in index['artifacts']:
                path=copy/artifact['path'];artifact.update(bytes=path.stat().st_size,sha256=hashlib.sha256(path.read_bytes()).hexdigest())
            (copy/'index.json').write_text(json.dumps(index))
            bad=subprocess.run([sys.executable,str(HERE/'check.py'),str(copy)],capture_output=True,text=True)
            self.assertNotEqual(bad.returncode,0,'checker accepted resealed missing IMU sample')
            self.assertIn('native cadence incomplete',bad.stdout)

    @unittest.skipUnless(os.environ.get('ROSM_WHEELED_TRIAL'), 'requires complete real capture via ROSM_WHEELED_TRIAL')
    def test_checker_rejects_an_unindexed_required_artifact(self):
        trial=Path(os.environ['ROSM_WHEELED_TRIAL']).resolve()
        with tempfile.TemporaryDirectory() as tmp:
            copy=Path(tmp)/'trial';shutil.copytree(trial,copy)
            path=copy/'index.json';index=json.loads(path.read_text())
            index['artifacts']=[a for a in index['artifacts'] if a['path']!='effective.json']
            path.write_text(json.dumps(index))
            checked=subprocess.run([sys.executable,str(HERE/'check.py'),str(copy)],capture_output=True,text=True)
            self.assertNotEqual(checked.returncode,0,'unindexed evidence was trusted')
            self.assertIn('artifact inventory incomplete',checked.stdout)

    @unittest.skipUnless(os.environ.get('ROSM_WHEELED_TRIAL'), 'requires complete real capture via ROSM_WHEELED_TRIAL')
    def test_checker_rejects_resealed_sensor_orientation_change(self):
        trial=Path(os.environ['ROSM_WHEELED_TRIAL']).resolve()
        with tempfile.TemporaryDirectory() as tmp:
            copy=Path(tmp)/'trial';shutil.copytree(trial,copy)
            raw=copy/'truth.jsonl.gz';original=raw.with_suffix('.original');raw.rename(original)
            with gzip.open(original,'rt') as source,gzip.open(raw,'wt') as output:
                row=json.loads(next(source));row['sensors']['planar']['quaternion_wxyz']=[0,1,0,0]
                output.write(json.dumps(row)+'\n');shutil.copyfileobj(source,output)
            original.unlink()
            index=json.loads((copy/'index.json').read_text())
            for artifact in index['artifacts']:
                if artifact['path']=='truth.jsonl.gz':artifact.update(bytes=raw.stat().st_size,sha256=hashlib.sha256(raw.read_bytes()).hexdigest())
            (copy/'index.json').write_text(json.dumps(index))
            checked=subprocess.run([sys.executable,str(HERE/'check.py'),str(copy)],capture_output=True,text=True)
            self.assertNotEqual(checked.returncode,0,'wrong sensor orientation was trusted')
            self.assertIn('sensor orientation composition disagrees',checked.stdout)

if __name__=='__main__': unittest.main()

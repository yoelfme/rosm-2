"""Public semantic negatives use exact native/source bytes with resealed metadata."""
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile
import unittest
HERE=Path(__file__).resolve().parent
class Package(unittest.TestCase):
 def test_missing_historical_failure_is_not_replaced_by_success_subset(self):
  # The historical file hash is an independent reviewed pin, not caller-supplied truth.
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp);(root/'historical/wheeled').mkdir(parents=True)
   for name,value in [('archive.json',{'sha256':'0'*64}),('archive-index.json',{'archive_sha256':'0'*64,'members':[]})]:
    (root/'historical/wheeled'/name).write_text(json.dumps(value))
   command=[sys.executable,'-B','-c','from history import verify;from pathlib import Path;verify(Path(__import__("sys").argv[1]),{})',str(root)]
   result=subprocess.run(command,cwd=HERE,capture_output=True,text=True)
   self.assertNotEqual(result.returncode,0);self.assertIn('historical archive identity substituted',result.stderr)
 @unittest.skipUnless(os.environ.get('ROSM_CONSTRUCTION_SOURCE'),'requires frozen package source')
 def test_public_reconstruction_checks_its_real_generator_closure(self):
  source=Path(os.environ['ROSM_CONSTRUCTION_SOURCE'])
  with tempfile.TemporaryDirectory() as tmp:
   result=subprocess.run([sys.executable,str(HERE/'reconstruct.py'),str(source),'--output',str(Path(tmp)/'output')],capture_output=True,text=True)
   self.assertEqual(result.returncode,0,result.stdout+result.stderr)
   self.assertEqual([r['files'] for r in json.loads(result.stdout)],[11,15,11,14])
 @unittest.skipUnless(os.environ.get('ROSM_CONSTRUCTION_CAPTURE'),'requires complete real P capture')
 def test_real_observations_and_resealed_wrong_camera_fail(self):
  capture=Path(os.environ['ROSM_CONSTRUCTION_CAPTURE'])
  # Only observation files are needed for this public seam; copies remain explicitly test derivatives.
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   for name in ('observer-cost.json','collector-cost.json','request.json','truth.jsonl.gz','counts.json','profile.json','render-cameras.json','camera-targets.jsonl','target-readback-2.json','target-readback-4.json','target-readback-8.json'):shutil.copyfile(capture/name,root/name)
   command=[sys.executable,str(HERE/'check.py'),'observations',str(root),'--family','perception']
   valid=subprocess.run(command,capture_output=True,text=True);self.assertEqual(valid.returncode,0,valid.stdout+valid.stderr)
   path=root/'render-cameras.json';value=json.loads(path.read_text());value['cameras'][0]['width']=1;path.write_text(json.dumps(value))
   invalid=subprocess.run(command,capture_output=True,text=True);self.assertNotEqual(invalid.returncode,0);self.assertIn('camera dimensions',invalid.stdout)
 @unittest.skipUnless(os.environ.get('ROSM_CONSTRUCTION_CAPTURE'),'requires complete real P capture')
 def test_false_collector_window_claim_is_rejected(self):
  capture=Path(os.environ['ROSM_CONSTRUCTION_CAPTURE'])
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)
   for name in ('observer-cost.json','collector-cost.json','request.json','truth.jsonl.gz','counts.json','profile.json','render-cameras.json','camera-targets.jsonl','target-readback-2.json','target-readback-4.json','target-readback-8.json'):shutil.copyfile(capture/name,root/name)
   path=root/'collector-cost.json';value=json.loads(path.read_text());value['scope']='active-only CPU; startup and drain excluded';path.write_text(json.dumps(value))
   result=subprocess.run([sys.executable,str(HERE/'check.py'),'observations',str(root),'--family','perception'],capture_output=True,text=True)
   self.assertEqual(result.returncode,1,result.stdout+result.stderr)
   self.assertIn('collector window declaration',result.stdout)
 @unittest.skipUnless(os.environ.get('ROSM_CONSTRUCTION_PACKAGE'),'requires complete frozen construction package')
 def test_public_package_rejects_missing_retained_failure_before_history(self):
  package=Path(os.environ['ROSM_CONSTRUCTION_PACKAGE'])
  import importlib.util
  sys.path.insert(0,str(HERE))
  from package import expected_matrix
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp);captures=root/'captures';captures.mkdir()
   names=set(expected_matrix())|{'attempt-001-P1-noise','final-resource-relative'}|{'final-v2-resource-'+case for case in ('relative','package','missing-mesh','broken-material','missing-texture','unsupported-joint')}
   for name in names:(captures/name).mkdir()
   archives=root/'archives.json';archives.write_text('{}')
   result=subprocess.run([sys.executable,str(HERE/'check.py'),'package',str(package),'--captures',str(captures),'--archives',str(archives)],capture_output=True,text=True)
   self.assertEqual(result.returncode,1,result.stdout+result.stderr);self.assertIn('complete issue45 attempt inventory differs',result.stdout);self.assertIn('final-resource-package',result.stdout)
 def test_generic_draft_runs_from_complete_frozen_analysis_without_writing_source(self):
  repo=HERE.parents[1]
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp);source=root/'source'
   shutil.copytree(repo/'scripts/reference-registration',source/'scripts/reference-registration',ignore=shutil.ignore_patterns('__pycache__'))
   shutil.copytree(repo/'fixtures/reference/freefall',source/'fixtures/reference/freefall')
   cli=source/'scripts/reference-registration/cli.py';draft=root/'draft.json'
   created=subprocess.run([sys.executable,str(cli),'template','--output',str(draft)],capture_output=True,text=True)
   self.assertEqual(created.returncode,0,created.stdout+created.stderr)
   self.assertFalse(any(p.name=='__pycache__' for p in source.rglob('*')),'template mutated frozen source')
   before={p.relative_to(source).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in source.rglob('*') if p.is_file()}
   checked=subprocess.run([sys.executable,str(cli),'validate-draft',str(draft),'--profile-root',str(source/'fixtures/reference/freefall'),'--analyzer-root',str(cli.parent)],capture_output=True,text=True)
   self.assertEqual(checked.returncode,2,checked.stdout+checked.stderr)
   self.assertEqual(json.loads(checked.stdout)['scientific_claim'],'blocked')
   after={p.relative_to(source).as_posix():hashlib.sha256(p.read_bytes()).hexdigest() for p in source.rglob('*') if p.is_file()}
   self.assertEqual(before,after)
if __name__=='__main__':unittest.main()

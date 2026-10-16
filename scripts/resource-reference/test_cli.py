#!/usr/bin/env python3
"""Public fixture generation/validation seam with independent source geometry checks."""
import hashlib
import json
from pathlib import Path
import struct
import subprocess
import sys
import tempfile
import unittest
import zlib
HERE=Path(__file__).resolve().parent
class ResourceCLI(unittest.TestCase):
 def test_missing_material_and_texture_are_actionable_not_silent_substitutes(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)/'project'
   subprocess.run([sys.executable,str(HERE/'generate.py'),'--output',str(root)],check=True)
   def check():return subprocess.run([sys.executable,str(HERE/'check.py'),'assets',str(root)],capture_output=True,text=True)
   good=check();self.assertEqual(good.returncode,0,good.stdout+good.stderr)
   texture=root/'textures/checker.png';content=texture.read_bytes();texture.unlink()
   bad=check();self.assertEqual(bad.returncode,1,bad.stdout+bad.stderr)
   self.assertIn('map_Kd',bad.stdout);self.assertIn('checker.png',bad.stdout)
   texture.write_bytes(content);(root/'meshes/panel.mtl').unlink()
   bad=check();self.assertEqual(bad.returncode,1,bad.stdout+bad.stderr);self.assertIn('mtllib',bad.stdout)
 def test_complete_workload_has_real_geometry_texture_and_description_sources(self):
  with tempfile.TemporaryDirectory() as tmp:
   root=Path(tmp)/'project'
   r=subprocess.run([sys.executable,str(HERE/'generate.py'),'--output',str(root)],capture_output=True,text=True)
   self.assertEqual(r.returncode,0,r.stdout+r.stderr)
   binary=(root/'meshes/panel.stl').read_bytes()
   self.assertEqual(struct.unpack_from('<I',binary,80)[0],100000)
   self.assertEqual(len(binary),84+50*100000)
   area=0
   for i in range(100000):
    v=struct.unpack_from('<12fH',binary,84+50*i);a,b,c=v[3:6],v[6:9],v[9:12]
    self.assertEqual(v[:3],(-1,0,0));self.assertEqual(a[0],0)
    area+=abs((b[1]-a[1])*(c[2]-a[2])-(b[2]-a[2])*(c[1]-a[1]))/2
   self.assertAlmostEqual(area,4,places=6)
   lines=(root/'meshes/panel.obj').read_text().splitlines()
   self.assertEqual(sum(x.startswith('f ') for x in lines),100000)
   self.assertTrue(any(x=='vn -1 0 0' for x in lines))
   self.assertTrue(any(x=='mtllib panel.mtl' for x in lines))
   png=(root/'textures/checker.png').read_bytes()
   self.assertEqual(png[:8],b'\x89PNG\r\n\x1a\n')
   self.assertEqual(struct.unpack_from('>II',png,16),(2048,2048))
   data=b'';offset=8
   while offset<len(png):
    size=struct.unpack_from('>I',png,offset)[0];kind=png[offset+4:offset+8]
    if kind==b'IDAT':data+=png[offset+8:offset+8+size]
    offset+=size+12
   pixels=zlib.decompress(data);self.assertEqual(len(pixels),2048*(1+2048*3))
   self.assertGreater(len(set(pixels)),2)
   manifest=json.loads((root/'assets.json').read_text())
   for name,value in manifest['assets'].items():self.assertEqual(hashlib.sha256((root/name).read_bytes()).hexdigest(),value)
   self.assertIn('xacro:include',(root/'robot.urdf.xacro').read_text())
   self.assertIn('xacro:macro',(root/'macros.xacro').read_text())
   self.assertTrue((root/'LICENSE').is_file())
if __name__=='__main__':unittest.main()

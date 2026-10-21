#!/usr/bin/env python3
"""Reference-only output distributions; neither calibration nor candidate oracle."""
import json
from pathlib import Path
import sys
# Archived entrypoints must never write bytecode into their sealed source tree.
sys.dont_write_bytecode = True
import xml.etree.ElementTree as ET
import numpy as np
from analyze import check, stream, require, ns

def without_noise(path):
 root=ET.parse(path).getroot()
 for camera in root.findall('world/model/link/sensor/camera'):
  noise=camera.find('noise')
  if noise is not None:camera.remove(noise)
 # Ignore indentation tails to compare the declared scene, not XML whitespace.
 for element in root.iter():
  if element.text is not None:element.text=element.text.strip()
  element.tail=None
 return ET.tostring(root)

def compare():
 deterministic=Path('/deterministic');noise=Path('/noise')
 reports=[check(root) for root in [deterministic,noise]]
 require(reports[0]['condition']=='deterministic' and reports[1]['condition']=='noise','separate deterministic and noise conditions required')
 require(reports[0]['variant']==reports[1]['variant'],'variant mismatch')
 require(without_noise(deterministic/'world.sdf')==without_noise(noise/'world.sdf'),'geometry/rendering changed between conditions')
 output={'construction':'separate_noise_workload_observed','release_gate':'blocked','variant':reports[0]['variant'],'limits':'one bounded trial per condition; full-image output differences include raster/temporal repeatability. Pixels and frames are correlated observations, not independent trials. No normality, final RGB8 sigma=.01, calibrated margins or candidate equivalence claim.','configured_gaussian_input_sigma':{'normalized_rgb':.01,'depth_metres':.002},'rgb_output_changed_values':0,'depth_output_changed_finite_values':0,'frames':[]}
 for name,dtype in [('rgb','u1'),('depth','<f4')]:
  left=list(stream(deterministic,name));right=list(stream(noise,name));require(len(left)==len(right),'condition frame count mismatch')
  for (a,raw_a),(b,raw_b) in zip(left,right):
   stamp=ns(a['message']['header']['stamp']);require(stamp==ns(b['message']['header']['stamp']),'condition native acquisition stamps differ; do not interpolate')
   aa=np.frombuffer(raw_a,dtype=dtype);bb=np.frombuffer(raw_b,dtype=dtype);finite=np.isfinite(aa)&np.isfinite(bb);delta=bb[finite].astype(float)-aa[finite].astype(float);changed=int(np.count_nonzero(delta));output['rgb_output_changed_values' if name=='rgb' else 'depth_output_changed_finite_values']+=changed
   output['frames'].append({'sensor':name,'sim_ns':stamp,'finite_pairs':int(finite.sum()),'changed_values':changed,'nonfinite_class_changes':int(np.count_nonzero(np.isfinite(aa)!=np.isfinite(bb))),'noise_minus_deterministic':{'mean':float(delta.mean()),'stddev_population':float(delta.std()),'minimum':float(delta.min()),'maximum':float(delta.max()),'q01_q50_q99':np.quantile(delta,[.01,.5,.99]).tolist()},'units':'RGB8 channel counts' if name=='rgb' else 'metres'})
 require(output['rgb_output_changed_values']>0 and output['depth_output_changed_finite_values']>0,'noise-enabled workload has no observable output change')
 return output
if __name__=='__main__':
 try:print(json.dumps(compare(),indent=2,allow_nan=False))
 except Exception as error:print(json.dumps({'construction':'invalid','release_gate':'blocked','reason':str(error)},indent=2));sys.exit(1)

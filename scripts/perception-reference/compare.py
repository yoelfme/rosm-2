#!/usr/bin/env python3
"""Compare separately captured deterministic/native-noise reference workloads."""
import argparse
from pathlib import Path
import subprocess
import sys
HERE=Path(__file__).resolve().parent
IMAGE='sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('deterministic',type=Path);p.add_argument('noise',type=Path);a=p.parse_args()
 result=subprocess.run(['docker','run','--rm','--network','none','--label','rosm.task=issue42-check','--mount',f'type=bind,src={a.deterministic.resolve()},dst=/deterministic,readonly','--mount',f'type=bind,src={a.noise.resolve()},dst=/noise,readonly','--mount',f'type=bind,src={HERE.parent},dst=/scripts,readonly',IMAGE,'bash','-lc','source /opt/ros/jazzy/setup.bash && python3 /scripts/perception-reference/compare_arrays.py'])
 sys.exit(result.returncode)

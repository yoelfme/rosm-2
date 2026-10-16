#!/usr/bin/env python3
"""Verify an immutable perception attempt using the same pinned reference tools."""
import argparse
from pathlib import Path
import subprocess
import sys
HERE=Path(__file__).resolve().parent
COMMON=HERE/'reference_common' if (HERE/'reference_common').is_dir() else HERE.parent/'reference_common'
IMAGE='sha256:c9457b83aa6b275bee0bf85e53b34a357ef4018c7db590d9804f725a1ed06ec3'
if __name__=='__main__':
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('attempt',type=Path);a=p.parse_args()
 result=subprocess.run(['docker','run','--rm','--network','none','--label','rosm.task=issue42-check','--mount',f'type=bind,src={a.attempt.resolve()},dst=/evidence,readonly','--mount',f'type=bind,src={HERE},dst=/source,readonly','--mount',f'type=bind,src={COMMON},dst=/reference_common,readonly',IMAGE,'bash','-lc','source /opt/ros/jazzy/setup.bash && python3 /source/analyze.py /evidence'])
 sys.exit(result.returncode)

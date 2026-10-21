#!/usr/bin/env python3
"""Capture one immutable W1/W2 reference attempt, preserving failed attempts."""
import argparse
from pathlib import Path
import sys
# Archived entrypoints must never write bytecode into their sealed source tree.
sys.dont_write_bytecode = True
HERE=Path(__file__).resolve().parent;REPO=HERE.parents[1]
sys.path.insert(0, str(HERE.parent))
from reference_common.capture import run_attempt
def main():
 p=argparse.ArgumentParser(description=__doc__);p.add_argument('--output',type=Path,required=True);p.add_argument('--variant',choices=['W1','W2'],required=True);p.add_argument('--case',choices=['motion','ramp','collision'],required=True);p.add_argument('--seed',type=int,required=True);p.add_argument('--abort-after-steps',type=int,default=0);a=p.parse_args()
 if not 0<=a.seed<=4294967295:p.error('uint32 seed required')
 planned=60000 if a.case=='motion' else 14000
 if a.abort_after_steps and not 0<a.abort_after_steps<planned:p.error('abort steps must precede planned completion')
 assets=REPO/'fixtures/reference/wheeled'
 req={'variant':a.variant,'case':a.case,'seed':a.seed,'planned_iterations':planned,'iterations':a.abort_after_steps or planned,'aborted':bool(a.abort_after_steps),'warmup_sim_s':0,'transport_warmup_paused_wall_s':2}
 return run_attempt(family_dir=HERE,output=a.output,assets={'world.sdf':assets/f'{a.variant}-{a.case}.sdf','profile.json':assets/f'{a.variant}.json','engine-contract.json':assets/'engine-contract.json'},request=req,task='issue40',kind='wheeled-reference-construction')
if __name__=='__main__':sys.exit(main())

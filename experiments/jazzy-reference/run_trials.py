#!/usr/bin/env python3
"""Run the initial calibration set sequentially, failing on any capture error."""
import argparse
from pathlib import Path
import subprocess


if __name__ == '__main__':
    parser = argparse.ArgumentParser()
    parser.add_argument('output', type=Path)
    args = parser.parse_args()
    if args.output.exists():
        parser.error('Use a new output directory; evidence must not be overwritten')
    trials = [(world, 'motion', suffix, seed)
              for world in ('empty', 'obstacles', 'corridor')
              for suffix, seed in [('42a', 42), ('42b', 42), ('43', 43), ('44', 44)]]
    trials += [(world, 'contact', str(seed), seed)
               for world in ('obstacles', 'corridor') for seed in (42, 43, 44)]
    for world, mode, suffix, seed in trials:
        output = args.output / f'{world}-{mode}-{suffix}'
        subprocess.run(['python3', str(Path(__file__).with_name('capture.py')),
            '--world', world, '--mode', mode, '--seed', str(seed), '--output', str(output)], check=True)
        print(f'Captured {output}', flush=True)

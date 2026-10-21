#!/usr/bin/env python3
"""One immutable resource construction attempt in the pinned upstream container."""
import argparse
from pathlib import Path
import sys
# Archived entrypoints must never write bytecode into their sealed source tree.
sys.dont_write_bytecode = True

HERE = Path(__file__).resolve().parent
REPO = HERE.parents[1]
sys.path.insert(0, str(HERE.parent))
from reference_common.capture import run_attempt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('--output', type=Path, required=True)
    parser.add_argument('--case', choices=['relative', 'package', 'missing-mesh',
                        'broken-material', 'missing-texture', 'unsupported-joint'], required=True)
    args = parser.parse_args()
    project = REPO/'fixtures/reference/resources/project'
    request = {'case': args.case, 'seed': 43, 'simulation_iterations': 4000,
               'original_project_path': '/evidence/original-project',
               'relocated_project_path': '/evidence/relocated/install/share/resource_fixture',
               'host_original_path': str(project), 'role': 'reference construction only'}
    return run_attempt(family_dir=HERE, output=args.output,
                       assets={'original-project': project}, request=request,
                       task='issue43', kind='resource-reference-construction', timeout_s=300)


if __name__ == '__main__':
    sys.exit(main())

"""Identity of the selected, already-installed, single-platform native closure."""
import hashlib
import json
from pathlib import Path
import re

LOCK = Path(__file__).resolve().parents[2]/'runtime-inputs/harmonic/pixi.lock'


def describe(prefix):
    content = LOCK.read_bytes()
    # This repository's immutable v7 lock has one platform and only Conda records.
    # Fail closed if its representation changes; this is not a general YAML parser.
    if not content.startswith(b'version: 7\n'):
        raise ValueError('unsupported Harmonic lock version')
    expected = {}
    for block in re.split(r'(?m)^- conda: ', content.decode())[1:]:
        lines = block.splitlines()
        hashes = [line.removeprefix('  sha256: ') for line in lines if line.startswith('  sha256: ')]
        if len(hashes) != 1 or not re.fullmatch(r'[a-f0-9]{64}', hashes[0]):
            raise ValueError('missing native package hash in lock')
        expected[lines[0]] = hashes[0]
    records = [json.loads(path.read_text()) for path in sorted((prefix/'conda-meta').glob('*.json'))]
    actual = {record['url']: record['sha256'] for record in records}
    if not expected or expected != actual or len(actual) != len(records):
        raise ValueError('selected native package records do not match the Harmonic lock')
    versions = {record['name']: record['version']+' '+record['build'] for record in records
                if record['name'] in ('libgz-sim8', 'libgz-transport13', 'libgz-msgs10')}
    versions['runtime_lock_sha256'] = hashlib.sha256(content).hexdigest()
    versions['package_records_sha256'] = hashlib.sha256(json.dumps(actual, sort_keys=True).encode()).hexdigest()
    return versions

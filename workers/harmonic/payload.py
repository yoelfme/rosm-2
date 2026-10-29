"""Identity of the selected, already-installed, single-platform native closure."""
import hashlib
import json
from pathlib import Path
import re

LOCK = Path(__file__).resolve().parents[2]/'runtime-inputs/harmonic/pixi.lock'
# The adapters were built against these; their versions must match the lock (#190).
GZ_PACKAGES = ('libgz-sim8', 'libgz-transport13', 'libgz-msgs10', 'libgz-sensors8', 'libgz-rendering8', 'libgz-physics7',
               'libgz-common5')  # the scene worker's mesh loaders (#183)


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
    installed = {record['name']: record for record in records}
    # name, version and build live only in the URL file name <name>-<version>-<build>.conda
    pinned = dict(url.rsplit('/', 1)[1].removesuffix('.conda').rsplit('-', 2)[:2] for url in expected)
    versions = {}
    for name in GZ_PACKAGES:
        if name not in pinned:
            raise ValueError(name+' is not pinned in the Harmonic lock')
        if name not in installed:
            raise ValueError(f'{name} is not installed in the selected prefix; the Harmonic lock pins {pinned[name]}')
        record = installed[name]
        if record['version'] != pinned[name]:
            raise ValueError(f'{name} {record["version"]} does not match the Harmonic lock {pinned[name]}')
        versions[name] = record['version']+' '+record['build']
    # Diagnostics, never a refusal: the version rule above decides acceptance.
    versions['package_records_match'] = str(bool(expected) and expected == actual).lower()
    versions['runtime_lock_sha256'] = hashlib.sha256(content).hexdigest()
    versions['package_records_sha256'] = hashlib.sha256(json.dumps(actual, sort_keys=True).encode()).hexdigest()
    return versions

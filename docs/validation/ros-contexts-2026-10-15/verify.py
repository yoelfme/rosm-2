"""Check the exact archived evidence bytes without extracting or running artifacts."""
import hashlib
import json
import tarfile
from pathlib import Path, PurePosixPath

root = Path(__file__).resolve().parent
index = json.loads((root/'artifact-index.json').read_text())
archive = root/index['archive']['path']
assert archive.stat().st_size == index['archive']['bytes'], 'archive size changed'
assert hashlib.sha256(archive.read_bytes()).hexdigest() == index['archive']['sha256'], 'archive checksum changed'
expected = {entry['path']:entry for entry in index['members']}
assert len(expected) == len(index['members']), 'duplicate indexed path'
seen = set()
with tarfile.open(archive, 'r:gz') as tar:
    for member in tar.getmembers():
        path = PurePosixPath(member.name)
        assert not path.is_absolute() and '..' not in path.parts, 'unsafe archive path'
        if member.issym() or member.islnk():
            link = PurePosixPath(member.linkname)
            assert not link.is_absolute() and '..' not in link.parts, 'unsafe archive link'
        if not member.isfile():
            continue
        assert member.name not in seen, 'duplicate archive path'
        seen.add(member.name)
        record = expected[member.name]
        data = tar.extractfile(member).read()
        assert len(data) == record['bytes'], member.name
        assert hashlib.sha256(data).hexdigest() == record['sha256'], member.name
assert seen == set(expected), 'missing or unindexed artifact'
print(json.dumps({'integrity':'valid','archived_files':len(seen),'archive_sha256':index['archive']['sha256']}))

"""One closed-capture byte inventory policy for the reference families.

Paths must be unique canonical relative POSIX paths. Symlinks (including internal
aliases), traversal, special files and unindexed files are rejected. Only the
root index itself is excluded. This verifies bytes, never scientific validity.
"""
import hashlib
import json
from pathlib import Path, PurePosixPath
import re


def file_digest(path):
    digest = hashlib.sha256()
    with path.open('rb') as source:
        for chunk in iter(lambda: source.read(1024 * 1024), b''):
            digest.update(chunk)
    return digest.hexdigest()


def verify_capture(root):
    root = Path(root).resolve()
    index_path = root/'index.json'
    if index_path.is_symlink():
        raise ValueError('unsafe artifact index symlink')
    index = json.loads(index_path.read_text())
    paths = set()
    for artifact in index['artifacts']:
        name = artifact['path']
        if not isinstance(name, str):
            raise ValueError('unsafe artifact path')
        relative = PurePosixPath(name)
        if (not name or relative.is_absolute() or '..' in relative.parts
                or '\\' in name or relative.as_posix() != name
                or name in ('.', 'index.json')):
            raise ValueError('unsafe artifact path: '+name)
        if name in paths:
            raise ValueError('duplicate artifact path: '+name)
        paths.add(name)
    actual = set()
    for path in root.rglob('*'):
        if path.is_symlink() or not (path.is_dir() or path.is_file()):
            raise ValueError('unsafe artifact path: '+path.relative_to(root).as_posix())
        if path.is_file() and path != index_path:
            actual.add(path.relative_to(root).as_posix())
    if actual != paths:
        raise ValueError('artifact inventory incomplete')
    for artifact in index['artifacts']:
        path = root/artifact['path']
        size, digest = artifact['bytes'], artifact['sha256']
        if (type(size) is not int or size < 0 or not isinstance(digest, str)
                or not re.fullmatch('[0-9a-f]{64}', digest)
                or path.stat().st_size != size or file_digest(path) != digest):
            raise ValueError('artifact hash changed: '+artifact['path'])
    return index

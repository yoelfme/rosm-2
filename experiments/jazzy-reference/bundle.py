#!/usr/bin/env python3
"""Make an offline Docker build context from hash-locked upstream archives."""
import argparse
from concurrent.futures import ThreadPoolExecutor
import hashlib
import json
from pathlib import Path
import shutil
import urllib.request

from prepare import ARCHIVES

HERE = Path(__file__).resolve().parent


def download(item, destination):
    path = destination / item['file']
    if not path.exists():
        temporary = path.with_suffix('.partial')
        with urllib.request.urlopen(item['url'], timeout=60) as source, temporary.open('wb') as target:
            shutil.copyfileobj(source, target)
        temporary.rename(path)
    if hashlib.sha256(path.read_bytes()).hexdigest() != item['sha256']:
        raise RuntimeError(f'Archive hash mismatch: {path}')


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument('directory', type=Path, nargs='?')
    parser.add_argument('--verify', type=Path)
    args = parser.parse_args()
    packages = json.loads((HERE / 'debs.lock.json').read_text())
    if args.verify:
        for item in packages:
            path = args.verify / item['file']
            if hashlib.sha256(path.read_bytes()).hexdigest() != item['sha256']:
                raise RuntimeError(f'Archive hash mismatch: {path}')
        print(f'Verified {len(packages)} pinned Debian archives')
        return
    if args.directory is None:
        parser.error('Pass a build-context directory or --verify')
    root = args.directory.resolve()
    for name in ('debs', 'sources', 'tools'):
        (root / name).mkdir(parents=True, exist_ok=True)
    with ThreadPoolExecutor(max_workers=4) as pool:
        list(pool.map(lambda item: download(item, root / 'debs'), packages))
    for name, (url, digest) in ARCHIVES.items():
        download(dict(file=f'{name}.tar.gz', url=url, sha256=digest), root / 'sources')
    for path in HERE.iterdir():
        if path.is_file():
            shutil.copyfile(path, root / 'tools' / path.name)
    shutil.copyfile(HERE / 'Dockerfile', root / 'Dockerfile')
    print(f'Offline build context ready: {root}')


if __name__ == '__main__':
    main()

#!/usr/bin/env python3
"""Verify the fixed resource evidence archive without extracting member paths."""
import argparse
import gzip
import hashlib
import json
from pathlib import Path
import tarfile


def digest(stream):
    size = 0
    value = hashlib.sha256()
    while chunk := stream.read(1024 * 1024):
        size += len(chunk)
        value.update(chunk)
    return size, value.hexdigest()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    args = parser.parse_args()
    here = Path(__file__).resolve().parent
    metadata = json.loads((here / "archive.json").read_text())
    index = json.loads((here / "archive-index.json").read_text())
    assert index["archive_sha256"] == metadata["sha256"]
    with args.archive.open("rb") as stream:
        assert digest(stream) == (metadata["bytes"], metadata["sha256"])
    expected = {entry["path"]: entry for entry in index["members"]}
    assert len(expected) == len(index["members"]), "duplicate indexed member"
    seen = set()
    decoded = 0
    with tarfile.open(args.archive, "r:*") as archive:
        for member in archive:
            assert member.isfile() and member.name in expected
            assert member.name not in seen, "duplicate archive member"
            entry = expected[member.name]
            with archive.extractfile(member) as stream:
                assert digest(stream) == (entry["bytes"], entry["sha256"]), member.name
            if "decoded_sha256" in entry:
                with archive.extractfile(member) as stream, gzip.GzipFile(fileobj=stream) as plain:
                    assert digest(plain) == (entry["decoded_bytes"], entry["decoded_sha256"]), member.name
                decoded += 1
            seen.add(member.name)
    assert seen == expected.keys(), "missing archive member"
    print(json.dumps({"verification": "verified", "archive_sha256": metadata["sha256"],
                      "original_members": len(seen), "decoded_gzip_members": decoded}))


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Verify a downloaded immutable fixture evidence archive before extracting it."""

import argparse
import hashlib
import json
from pathlib import Path
import tarfile

p = argparse.ArgumentParser()
p.add_argument("archive", type=Path)
a = p.parse_args()
index = json.loads((Path(__file__).parent / "archive-index.json").read_text())
expected = index["archive"]
assert a.archive.stat().st_size == expected["bytes"], "archive size"
assert (
    hashlib.sha256(a.archive.read_bytes()).hexdigest() == expected["sha256"]
), "archive SHA256"
with tarfile.open(a.archive, "r:gz") as tar:
    members = tar.getmembers()
    assert len(members) == len(index["members"]), "member count"
    lookup = {m.name: m for m in members}
    assert len(lookup) == len(members), "duplicate archive path"
    assert set(lookup) == {x["path"] for x in index["members"]}, "member paths"
    for record in index["members"]:
        member = lookup[record["path"]]
        assert (
            member.isfile()
            and not Path(member.name).is_absolute()
            and ".." not in Path(member.name).parts
        ), "unsafe member"
        content = tar.extractfile(member).read()
        assert len(content) == record["bytes"], member.name
        assert hashlib.sha256(content).hexdigest() == record["sha256"], member.name
print(
    json.dumps(
        {"passed": True, "members": len(members), "archive_sha256": expected["sha256"]}
    )
)

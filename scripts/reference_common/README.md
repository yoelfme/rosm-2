# Shared reference capture mechanics

Wheeled, mechanism and perception runners share the immutable attempt lifecycle
and byte-integrity policy here. Each family still selects its own accepted assets,
workload and scientific oracle. No numerical analysis or acceptance margin moves
into this module.

Every new attempt snapshots both its family directory and this directory at
`source/reference_common`, and indexes their exact bytes. The source-state record
identifies the shared snapshot explicitly. These are new capture source identities;
historical archives remain unchanged and their original sources remain readable.

The integrity verifier requires unique canonical relative POSIX paths, exact
inventory membership, lengths and SHA256 values. It rejects symlinks, traversal,
noncanonical aliases and special files. Only the root `index.json` is excluded
from the artifact list. Passing this check establishes byte integrity alone.

The public family checkers use this policy before their independent scientific
checks. The public failure tests use tiny synthetic aborted artifacts and an
explicit failing Docker command at the external boundary; neither is a native
capture or a scientific pass. Run them with:

```sh
python3 scripts/reference-tests/test_integrity.py
python3 scripts/reference-tests/test_lifecycle.py
```

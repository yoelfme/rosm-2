# Current integration build smoke

This supplement records one native ROS smoke and a real capture/recovery check
from clean integration source `ce64ef6f51b8250a4fa6c57088543b49fdfd28f6`, after
issue 30 diagnostic recovery was integrated with issue 33 packaging. Both native
binaries were rebuilt with `cargo build --locked --release --bins`. A new small
app shell uses those binaries and the unchanged, previously qualified ROS payload.
The historical app at `/tmp/rosm-phase1-33-qualified` was not modified.

The new app content-index SHA-256 is
`183cf95137a28665ff4da57a40675948329129869ddb035d27351c24afd49688`.
The payload content-index SHA-256 remains
`7132fced73dc032969c90943dff2360994b5959a198223c51082adc32c5b8091`.
The earlier full path/talker/mutation matrix remains qualified only for its
historical app digest `2c85657e92f38a46058fede21303137e34eb713bf5a5516b26ac1aca343cb702`.

The new app verified its complete selected file indexes and ran the original
native Python/ROS import, resource and publication probe with the archived
development-prefix denial policy. A fresh denial control again received
`Operation not permitted` when reading the original ROS resource. The probe
exited zero and reported no imports or loaded images outside the selected
payload and allowed system/app paths. `native.stdout`, `native.stderr` and the
exact command/environment preserve that observation.

The supervisor copied into the same app passed the `fresh process` diagnostic
fixture: real original byte capture, normal shutdown and fresh read-only recovery.
Its retained run metadata embeds the same clean source revision and its actual
binary SHA-256. The complete `packaged-capture/` observation is retained.

The integration also passed `cargo test --locked --test packaging_contract
--test diagnostics_contract` (one packaging contract and all eight diagnostic
groups), rustfmt, Clippy with warnings denied, input pins, Python syntax and Git
whitespace checks. Both binaries are discovered, and `default-run` explicitly
preserves the prior supervisor routing for `cargo run`.

This is a current-build smoke, not a repetition of the full relocation matrix,
upstream talker program, full process matrix, clean-machine qualification,
Developer ID signing or a release-gate pass. `source-provenance.json` hashes the
current implementation inputs; `artifact-index.json` hashes every other file in
this supplement. Neither index substitutes for signed artifact authentication.

## Why

<!-- The problem this change solves. Link the issue: Closes #123 -->

## What changes

<!-- The behavior after the change, as a user or a caller sees it. -->

## Checks

- [ ] `python3 scripts/check-inputs.py`
- [ ] `cargo fmt --all --check`
- [ ] `cargo test --locked --workspace`
- [ ] `cargo clippy --locked --workspace --all-targets -- -D warnings`
- [ ] Ignored native tests that this change touches, run explicitly: <!-- list them, or write "none" -->
- [ ] The documentation is updated for any behavior a user sees.

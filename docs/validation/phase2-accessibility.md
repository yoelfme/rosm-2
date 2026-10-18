# Native accessibility bridge validation

The AppKit bridge contract passed on macOS 27.0.1 arm64 at clean revision
`39c421db8cc0c6160f757f5d27255a0a0574c0db` with Rust 1.93.0 and GPUI 0.2.2.
The retained receipt is
`.reference/phase2-workspace-2026-10-18/accessibility/accessibility-native-003`.
It includes the exact compiled source, dependency hashes, compiler invocation,
native executable and result. Earlier local attempts are retained alongside it.

Build the workbench library, then run:

```sh
cargo build --locked -p rosm-workbench --lib
python3 scripts/check-accessibility.py \
  --dependency-dir target/debug/deps \
  --output target/accessibility-check
```

Use the actual target directory when `CARGO_TARGET_DIR` is set. The selected
dependency directory must contain exactly one rlib for each of GPUI, objc and
raw-window-handle; a separate target directory avoids ambiguous old artifacts.
The driver reads these artifacts and writes only its newly created output path.

The harness compiles the exact production bridge source into a macOS main-thread
program. It creates a real NSWindow/NSView and invokes native accessibility
selectors. It verifies native children, roles, labels, static text values, parent
relationships and clipped coordinate frames; repeated Press delivery; focus
acknowledgement only after the owner reports it; stable native object identity;
disabled control rejection; the 64-action queue bound; atomic rejection of
duplicate IDs; and rejection by externally retained elements after removal or
owner drop. Native stderr was empty.

This isolates native element ownership and callbacks. It does not exercise
`Accessibility::new` against a running GPUI window, external accessibility-client
discovery, VoiceOver reading order, keyboard traversal or the resulting product
operation. Those require the integrated workbench UI and its native client
receipt before accessibility can be claimed for the whole application.

Apple's documented custom-view model requires retained NSAccessibilityElement
children, roles, labels, parents and parent-space frames; see
[NSAccessibilityElement](https://developer.apple.com/documentation/appkit/nsaccessibilityelement-swift.class).

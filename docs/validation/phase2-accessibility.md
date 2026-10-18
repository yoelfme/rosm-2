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

## Focused-descendant delegation

At clean revision `8e32308657bc5ecd05819d38b8a2ce65d3ddca68`, the same native
harness also verified the view's `accessibilityFocusedUIElement` getter. The
regression first failed with the existing bridge: the child reported focused,
but querying the view returned the container instead of that child. Apple's
[focused-element contract](https://developer.apple.com/documentation/appkit/nsaccessibilitylayoutarea/accessibilityfocuseduielement)
and the installed SDK's `AppKit/NSAccessibility.h` getter documentation require
custom elements to descend into their focused children when queried.

The correction installs a no-ivar subclass of the exact existing view class on
only the owned instance. It overrides only the focused-descendant getter; all
other native behavior remains inherited. The getter reports the retained,
observed, enabled focused button and delegates to the original getter otherwise.
A focus request alone does not change the answer. Drop clears the retained focus
and restores the original instance class. If another owner has subsequently
changed that instance's class, cleanup preserves that unrelated change and leaves
only a permanent superclass reference for safe fallback. No existing class's
method implementation is replaced.

The pinned native run passed focused-child identity, focus transfer between two
buttons, disabled/removal fallback, unchanged unrelated views, inherited bounds,
duplicate-owner rejection, class restoration and reattachment, alongside all
previous lifecycle cases. Native stderr and compiler stderr were empty. The
exact-source harness also passed `clippy-driver -D warnings`; formatting, Python
syntax and whitespace checks passed. The initial attempt's fallback assertion
captured the native getter before accessibility-role initialization; that fixture
baseline was corrected to query the original getter after initialization. The
strict observed-focused-child assertion was retained throughout.

The immutable local archive is retained at
`.reference/phase2-accessibility-focus-2026-10-18/evidence.tar.gz`, SHA-256
`ef0ec71492ad0e9e19795d702121f153406db2568b0fd471654ff3291fd5d6b9`.
Its 45-file manifest covers exact compiled sources, native executables, dependency
hashes, compiler commands, original failing runs and successful runs. Every
archived file was read back and verified against the manifest. This receipt is
for the public native selector contract; a rebuilt GPUI application still needs
the external accessibility-client focused-child assertion before claiming the
integrated focus defect is resolved.

At integrated revision `dbd15d762bb3be63389defe7e59a37ada13e5caf`, the rebuilt
GPUI application's external native accessibility client reported the focused
**Scene** button after activation and the **Runs** button after Tab, replacing the
previous container-only result. Return activated Runs. Original AX observations,
screenshot and exact binary hash are retained in `target/workbench-ui-03/`; the
final workbench receipt records their durable archive. This establishes the
focused-descendant correction in the real application, not a complete VoiceOver
reading-order or assistive-technology qualification.

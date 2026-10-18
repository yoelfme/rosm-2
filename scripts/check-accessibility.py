#!/usr/bin/env python3
"""Run real AppKit accessibility lifecycle contracts on the macOS main thread.

First build rosm-workbench --lib. This driver reads its dependency artifacts and
compiles the exact bridge source into a separate, retained native harness. It
never writes the selected dependency directory or starts the product UI.
"""
import argparse
import hashlib
import json
import platform
import subprocess
from pathlib import Path

HARNESS = r'''
fn main() {
    unsafe {
        use gpui::{point, px, size};
        let pool: *mut Object = msg_send![class!(NSAutoreleasePool), new];
        let _app: *mut Object = msg_send![class!(NSApplication), sharedApplication];
        assert!(ensure_main_thread().is_ok());
        let rect = Rect { origin: Point { x: 100., y: 100. }, size: Size { width: 640., height: 480. } };
        let window: *mut Object = msg_send![class!(NSWindow), alloc];
        let window: *mut Object = msg_send![window, initWithContentRect: rect styleMask: 1usize backing: 2usize defer: NO];
        let view: *mut Object = msg_send![window, contentView];
        let _: *mut Object = msg_send![view, retain];
        let mut ax = Accessibility { view, queue: Arc::default(), elements: BTreeMap::new(), order: vec![], _main_thread: PhantomData };
        let mut button = Node { id: "prepare".into(), label: "Prepare workspace".into(), role: Role::Button, enabled: true, bounds: Bounds::new(point(px(10.), px(20.)), size(px(100.), px(30.))), focused: false };
        let summary = Node { id: "status".into(), label: "Workspace ready".into(), role: Role::StaticText, enabled: true, bounds: Bounds::new(point(px(5.), px(70.)), size(px(300.), px(40.))), focused: false };
        ax.update_nodes(vec![button.clone(), summary.clone()]).unwrap();
        let children: *mut Object = msg_send![view, accessibilityChildren];
        let count: usize = msg_send![children, count];
        assert_eq!(count, 2);
        let element = ax.elements["prepare"].object;
        let _: *mut Object = msg_send![element, retain];
        let role: *mut Object = msg_send![element, accessibilityRole];
        let role_bytes: *const std::ffi::c_char = msg_send![role, UTF8String];
        assert_eq!(std::ffi::CStr::from_ptr(role_bytes).to_str().unwrap(), "AXButton");
        let label: *mut Object = msg_send![element, accessibilityLabel];
        let label_bytes: *const std::ffi::c_char = msg_send![label, UTF8String];
        assert_eq!(std::ffi::CStr::from_ptr(label_bytes).to_str().unwrap(), "Prepare workspace");
        let text = ax.elements["status"].object;
        let value: *mut Object = msg_send![text, accessibilityValue];
        let value_bytes: *const std::ffi::c_char = msg_send![value, UTF8String];
        assert_eq!(std::ffi::CStr::from_ptr(value_bytes).to_str().unwrap(), "Workspace ready");
        let parent_frame: Rect = msg_send![element, accessibilityFrameInParentSpace];
        assert_eq!(parent_frame.origin, Point { x: 10., y: 430. });
        let frame: Rect = msg_send![element, accessibilityFrame];
        assert_eq!(frame.size, Size { width: 100., height: 30. });
        let parent: *mut Object = msg_send![element, accessibilityParent];
        assert_eq!(parent, view);
        let pressed: BOOL = msg_send![element, accessibilityPerformPress];
        assert_eq!(pressed, YES);
        let pressed: BOOL = msg_send![element, accessibilityPerformPress];
        assert_eq!(pressed, YES);
        assert_eq!(ax.take_actions(), vec![Action::Press("prepare".into()), Action::Press("prepare".into())]);
        let _: () = msg_send![element, setAccessibilityFocused: YES];
        let focused: BOOL = msg_send![element, isAccessibilityFocused];
        assert_eq!(focused, NO);
        assert_eq!(ax.take_actions(), vec![Action::Focus("prepare".into())]);
        button.focused = true;
        ax.update_nodes(vec![button.clone(), summary.clone()]).unwrap();
        assert_eq!(ax.elements["prepare"].object, element);
        let focused: BOOL = msg_send![element, isAccessibilityFocused];
        assert_eq!(focused, YES);
        button.enabled = false;
        ax.update_nodes(vec![button.clone(), summary.clone()]).unwrap();
        let enabled: BOOL = msg_send![element, isAccessibilityEnabled];
        assert_eq!(enabled, NO);
        let pressed: BOOL = msg_send![element, accessibilityPerformPress];
        assert_eq!(pressed, NO);
        let _: () = msg_send![element, setAccessibilityFocused: YES];
        assert!(ax.take_actions().is_empty());
        button.enabled = true;
        ax.update_nodes(vec![button.clone(), summary.clone()]).unwrap();
        for _ in 0..64 { let pressed: BOOL = msg_send![element, accessibilityPerformPress]; assert_eq!(pressed, YES); }
        let overflow: BOOL = msg_send![element, accessibilityPerformPress];
        assert_eq!(overflow, NO);
        assert_eq!(ax.take_actions().len(), 64);
        // Reject a malformed update atomically, retaining the visible tree.
        assert!(ax.update_nodes(vec![button.clone(), button.clone()]).is_err());
        assert_eq!(ax.order.len(), 2);
        button.bounds = Bounds::new(point(px(-10.), px(-20.)), size(px(30.), px(40.)));
        ax.update_nodes(vec![button.clone(), summary.clone()]).unwrap();
        let clipped: Rect = msg_send![element, accessibilityFrameInParentSpace];
        assert_eq!(clipped, Rect { origin: Point { x: 0., y: 460. }, size: Size { width: 20., height: 20. } });
        button.bounds = Bounds::new(point(px(999.), px(999.)), size(px(10.), px(10.)));
        ax.update_nodes(vec![button, summary]).unwrap();
        assert_eq!(ax.order, vec!["status"]);
        let stale_pressed: BOOL = msg_send![element, accessibilityPerformPress];
        assert_eq!(stale_pressed, NO);
        let _: () = msg_send![element, setAccessibilityFocused: YES];
        assert!(ax.take_actions().is_empty());
        drop(ax);
        let stale_pressed: BOOL = msg_send![element, accessibilityPerformPress];
        assert_eq!(stale_pressed, NO);
        let _: () = msg_send![element, release];
        let _: () = msg_send![window, release];
        let _: () = msg_send![pool, drain];
        println!("{{\"native_appkit_accessibility\":\"passed\",\"cases\":[\"native_children_role_frame_parent\",\"native_labels_and_static_value\",\"parent_space_coordinates_and_clipping\",\"repeat_press_preserved\",\"focus_requires_observed_update\",\"stable_native_identity\",\"disabled_rejected\",\"bounded_queue_64\",\"duplicate_ids_atomic_rejection\",\"retained_stale_child_rejected\",\"owner_drop_disables_retained_child\"]}}");
    }
}
'''


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--dependency-dir", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    if platform.system() != "Darwin":
        parser.error("native AppKit validation requires macOS")
    root = Path(__file__).resolve().parents[1]
    dependency_dir = args.dependency_dir.resolve(strict=True)
    output = args.output.resolve()
    output.mkdir(parents=True, exist_ok=False)
    source = root / "crates/rosm-workbench/src/accessibility.rs"
    command = ["rustc", "--edition", "2024", str(output / "check.rs"),
               "-o", str(output / "check"), "-L", "dependency=" + str(dependency_dir)]
    dependencies = {}
    for name in ["gpui", "objc", "raw_window_handle"]:
        matches = list(dependency_dir.glob("lib" + name + "-*.rlib"))
        if len(matches) != 1:
            parser.error(f"expected one {name} rlib in {dependency_dir}; found {len(matches)}")
        command += ["--extern", name + "=" + str(matches[0])]
        dependencies[name] = {"path": str(matches[0]), "sha256": hashlib.sha256(matches[0].read_bytes()).hexdigest()}
    (output / "check.rs").write_text(source.read_text() + HARNESS)
    (output / "provenance.json").write_text(json.dumps({
        "revision": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
        "working_tree": subprocess.check_output(["git", "status", "--short"], cwd=root, text=True),
        "host": platform.platform(),
        "rustc": subprocess.check_output(["rustc", "--version"], text=True).strip(),
        "source_sha256": hashlib.sha256(source.read_bytes()).hexdigest(),
        "dependencies": dependencies,
        "compile_command": command,
    }, indent=2) + "\n")
    with (output / "compile.stdout").open("w") as stdout, (output / "compile.stderr").open("w") as stderr:
        subprocess.run(command, stdout=stdout, stderr=stderr, check=True, timeout=120)
    with (output / "result.json").open("w") as stdout, (output / "stderr.log").open("w") as stderr:
        subprocess.run([str(output / "check")], stdout=stdout, stderr=stderr, check=True, timeout=30)
    print(output)


if __name__ == "__main__":
    main()

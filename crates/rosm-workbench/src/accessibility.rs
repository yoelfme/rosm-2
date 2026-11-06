//! AppKit accessibility for controls painted by GPUI. Native callbacks enqueue
//! requests; only the GPUI owner applies them and reports the resulting focus.

use gpui::{Bounds, Pixels, Window};
use objc::{
    Encode, Encoding, class,
    declare::ClassDecl,
    msg_send,
    runtime::{BOOL, Class, NO, Object, Protocol, Sel, YES},
    sel, sel_impl,
};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    ffi::c_void,
    marker::PhantomData,
    ptr,
    rc::Rc,
    sync::{
        Arc, Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Role {
    Button,
    StaticText,
    /// A single-line text field. It has a label, a value and keyboard focus,
    /// and no press action (#79).
    TextField,
    /// A labelled region, such as the terminal (#100). It has no value, no
    /// focus and no action; its bounds cover the controls it names.
    Group,
    /// An in-window modal (#145): a group with the dialog subrole, labelled
    /// by its title, whose bounds cover its panel.
    Dialog,
}

/// The AppKit role of each node role.
pub fn ax_role(role: Role) -> &'static str {
    match role {
        Role::Button => "AXButton",
        Role::StaticText => "AXStaticText",
        Role::TextField => "AXTextField",
        Role::Group | Role::Dialog => "AXGroup",
    }
}

/// The AppKit subrole of each node role, where it has one.
pub fn ax_subrole(role: Role) -> Option<&'static str> {
    (role == Role::Dialog).then_some("AXDialog")
}

/// The id prefix of every node inside an in-window modal. While a modal is
/// open only these nodes reach AppKit and the Tab cycle (#145).
const MODAL_PREFIX: &str = "modal";
pub fn in_modal(id: &str) -> bool {
    id.starts_with(MODAL_PREFIX)
}

/// The id of the Close button of a modal; focus moves to it on open.
pub const MODAL_CLOSE: &str = "modal-close";

/// The nodes of the Supported capabilities modal, in reading order, as
/// `(id, role, label)`: the dialog, its title, the environment name, the
/// column headings, every cell of `CAPABILITIES` and Close. The window paints
/// one node per entry with these ids and labels (#145).
pub fn capabilities_modal_nodes(environment: &str) -> Vec<(String, Role, String)> {
    let title = "Supported capabilities";
    let mut nodes = vec![
        (MODAL_PREFIX.to_owned(), Role::Dialog, title.to_owned()),
        ("modal-title".to_owned(), Role::StaticText, title.to_owned()),
        (
            "modal-environment".to_owned(),
            Role::StaticText,
            environment.to_owned(),
        ),
    ];
    for column in ["Capability", "Status", "Notes"] {
        nodes.push((
            format!("modal-column-{column}"),
            Role::StaticText,
            column.to_owned(),
        ));
    }
    for (index, (name, status, notes)) in crate::state::CAPABILITIES.iter().enumerate() {
        for (cell, text) in [("name", name), ("status", status), ("notes", notes)] {
            nodes.push((
                format!("modal-row-{index}-{cell}"),
                Role::StaticText,
                (*text).to_owned(),
            ));
        }
    }
    nodes.push((MODAL_CLOSE.to_owned(), Role::Button, "Close".to_owned()));
    nodes
}

/// The id of the Reset world button of the reset confirmation (#147).
pub const MODAL_CONFIRM: &str = "modal-confirm";

/// The nodes of the reset confirmation, in reading order, as
/// `(id, role, label)`: the dialog, its title, the body, the amber sentence
/// and one node per external node when there are any, then Cancel and Reset
/// world. Cancel has the Close id, so it takes focus when the dialog opens
/// (#147).
pub fn reset_modal_nodes(dialog: &crate::state::ResetDialog) -> Vec<(String, Role, String)> {
    use crate::state::{RESET_EXTERNAL_NODES, RESET_TITLE};
    let mut nodes = vec![
        (
            MODAL_PREFIX.to_owned(),
            Role::Dialog,
            RESET_TITLE.to_owned(),
        ),
        (
            "modal-title".to_owned(),
            Role::StaticText,
            RESET_TITLE.to_owned(),
        ),
        (
            "modal-body".to_owned(),
            Role::StaticText,
            dialog.body.clone(),
        ),
    ];
    if !dialog.external_nodes.is_empty() {
        nodes.push((
            "modal-external".to_owned(),
            Role::StaticText,
            RESET_EXTERNAL_NODES.to_owned(),
        ));
    }
    for (index, node) in dialog.external_nodes.iter().enumerate() {
        nodes.push((
            format!("modal-external-{index}"),
            Role::StaticText,
            node.clone(),
        ));
    }
    nodes.push((MODAL_CLOSE.to_owned(), Role::Button, "Cancel".to_owned()));
    nodes.push((
        MODAL_CONFIRM.to_owned(),
        Role::Button,
        "Reset world".to_owned(),
    ));
    nodes
}

#[cfg(test)]
mod role_tests {
    use super::{Role, ax_role, ax_subrole};

    #[test]
    fn the_terminal_region_is_an_appkit_group() {
        assert_eq!(ax_role(Role::Group), "AXGroup");
        assert_eq!(ax_role(Role::Button), "AXButton");
        assert_eq!(ax_role(Role::StaticText), "AXStaticText");
        assert_eq!(ax_role(Role::TextField), "AXTextField");
    }

    /// AppKit has no dialog role: an in-view dialog is a group with the
    /// dialog subrole, which VoiceOver announces as a dialog (#145).
    #[test]
    fn the_dialog_role_is_an_appkit_group_with_the_dialog_subrole() {
        assert_eq!(ax_role(Role::Dialog), "AXGroup");
        assert_eq!(ax_subrole(Role::Dialog), Some("AXDialog"));
        for role in [Role::Button, Role::StaticText, Role::TextField, Role::Group] {
            assert_eq!(ax_subrole(role), None);
        }
    }
}

#[cfg(test)]
mod modal_tests {
    use super::{
        MODAL_CLOSE, MODAL_CONFIRM, Role, capabilities_modal_nodes, in_modal, reset_modal_nodes,
    };
    use crate::state::{CAPABILITIES, RESET_EXTERNAL_NODES, RESET_TITLE, ResetDialog};

    #[test]
    fn the_capabilities_modal_nodes_hold_its_title_table_and_close_button() {
        let nodes = capabilities_modal_nodes("native-jazzy-dev");
        let has = |role: Role, label: &str| nodes.iter().any(|(_, r, l)| *r == role && l == label);
        assert_eq!(
            nodes
                .first()
                .map(|(_, role, label)| (*role, label.as_str())),
            Some((Role::Dialog, "Supported capabilities"))
        );
        assert!(has(Role::StaticText, "Supported capabilities"));
        assert!(has(Role::StaticText, "native-jazzy-dev"));
        for column in ["Capability", "Status", "Notes"] {
            assert!(has(Role::StaticText, column), "column {column:?}");
        }
        for (name, status, notes) in CAPABILITIES {
            for cell in [name, status, notes] {
                assert!(has(Role::StaticText, cell), "cell {cell:?}");
            }
        }
        assert!(has(Role::Button, "Close"));
        for (id, _, _) in &nodes {
            assert!(in_modal(id), "{id:?} belongs to the modal");
        }
        let mut ids: Vec<_> = nodes.iter().map(|(id, _, _)| id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), nodes.len(), "ids are unique");
    }

    // While a modal is open only its nodes reach AppKit and the Tab cycle,
    // so nothing behind it takes focus (#145).
    #[test]
    fn only_modal_ids_are_inside_the_modal() {
        assert!(in_modal("modal-close"));
        assert!(!in_modal("build"));
        assert!(!in_modal("owned-run-status"));
    }

    // The reset confirmation is announced as a dialog with its title, body,
    // the amber sentence, each external node, Cancel and Reset world.
    // Cancel has the Close id, so focus lands on it when the dialog opens
    // and Enter never resets by accident (#147).
    #[test]
    fn the_reset_dialog_nodes_hold_its_text_external_nodes_and_buttons() {
        let dialog = ResetDialog {
            body: "Run 3 will stop.".into(),
            external_nodes: vec!["/robot_state_publisher".into(), "/ros_gz_bridge".into()],
        };
        let nodes = reset_modal_nodes(&dialog);
        let has = |role: Role, label: &str| nodes.iter().any(|(_, r, l)| *r == role && l == label);
        assert_eq!(
            nodes
                .first()
                .map(|(_, role, label)| (*role, label.as_str())),
            Some((Role::Dialog, RESET_TITLE))
        );
        for text in [RESET_TITLE, "Run 3 will stop.", RESET_EXTERNAL_NODES] {
            assert!(has(Role::StaticText, text), "{text:?}");
        }
        for node in &dialog.external_nodes {
            assert!(has(Role::StaticText, node), "{node:?}");
        }
        assert!(nodes.contains(&(MODAL_CLOSE.into(), Role::Button, "Cancel".into())));
        assert!(nodes.contains(&(MODAL_CONFIRM.into(), Role::Button, "Reset world".into())));
        for (id, _, _) in &nodes {
            assert!(in_modal(id), "{id:?} belongs to the modal");
        }
        let mut ids: Vec<_> = nodes.iter().map(|(id, _, _)| id).collect();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), nodes.len(), "ids are unique");
    }

    #[test]
    fn with_no_external_nodes_the_reset_dialog_has_no_amber_sentence() {
        let nodes = reset_modal_nodes(&ResetDialog::default());
        assert!(!nodes.iter().any(|(_, _, l)| l == RESET_EXTERNAL_NODES));
    }
}

#[cfg(test)]
mod focus_tests {
    use super::*;

    /// A native element of `role` as `update_nodes` creates it, with its
    /// callback on `queue`.
    fn element(role: Role, id: &str, enabled: bool, queue: &Arc<Queue>) -> *mut Object {
        unsafe {
            let object: *mut Object = msg_send![element_class(role), alloc];
            let object: *mut Object = msg_send![object, init];
            let data = Box::into_raw(Box::new(Callback {
                id: id.into(),
                queue: queue.clone(),
                active: AtomicBool::new(true),
                enabled: AtomicBool::new(enabled),
                focused: AtomicBool::new(false),
            }));
            (*object).set_ivar("rosmCallback", data.cast::<c_void>());
            let _: () = msg_send![object, setAccessibilityRole: string(ax_role(role))];
            object
        }
    }

    /// Accessibility moves focus into an enabled value field: AppKit allows
    /// the focus setter, and setting it queues a focus request for the
    /// window. A disabled field queues nothing (#107).
    #[test]
    fn an_enabled_text_field_accepts_focus_through_accessibility() {
        let queue = Arc::<Queue>::default();
        let field = element(Role::TextField, "parameter-value", true, &queue);
        let disabled = element(Role::TextField, "program-arguments", false, &queue);
        let text = element(Role::StaticText, "banner", true, &queue);
        unsafe {
            let allowed: BOOL =
                msg_send![field, isAccessibilitySelectorAllowed: sel!(setAccessibilityFocused:)];
            assert_eq!(allowed, YES);
            let allowed: BOOL =
                msg_send![text, isAccessibilitySelectorAllowed: sel!(setAccessibilityFocused:)];
            assert_eq!(allowed, NO, "static text takes no focus");
            let _: () = msg_send![field, setAccessibilityFocused: YES];
            let _: () = msg_send![disabled, setAccessibilityFocused: YES];
            for object in [field, disabled, text] {
                let _: () = msg_send![object, release];
            }
        }
        let queued: Vec<_> = queue.0.lock().unwrap().drain(..).collect();
        assert_eq!(queued, vec![Action::Focus("parameter-value".into())]);
    }

    /// The words of an element's `accessibilityLabel` or `accessibilityValue`.
    unsafe fn words(object: *mut Object, value: bool) -> String {
        unsafe {
            let text: *mut Object = if value {
                msg_send![object, accessibilityValue]
            } else {
                msg_send![object, accessibilityLabel]
            };
            let bytes: *const std::ffi::c_char = msg_send![text, UTF8String];
            std::ffi::CStr::from_ptr(bytes).to_str().unwrap().to_owned()
        }
    }

    /// The arguments field announces its text as the value under its label,
    /// so the use_sim_time fill is read out as any other change of the text
    /// is (#194); a static text's value stays its words.
    #[test]
    fn a_text_field_announces_its_content_as_the_value_under_its_label() {
        let queue = Arc::<Queue>::default();
        let field = element(Role::TextField, "program-arguments", true, &queue);
        let text = element(Role::StaticText, "banner", true, &queue);
        let node = Node {
            id: "program-arguments".into(),
            label: "Arguments for demo".into(),
            value: crate::state::USE_SIM_TIME_ARGUMENTS.into(),
            role: Role::TextField,
            enabled: true,
            bounds: Bounds::default(),
            focused: false,
            selected: false,
        };
        unsafe {
            publish_text(field, &node);
            assert_eq!(words(field, false), "Arguments for demo");
            assert_eq!(words(field, true), "--ros-args -p use_sim_time:=true");
            publish_text(
                text,
                &Node {
                    id: "banner".into(),
                    label: "Workspace ready".into(),
                    role: Role::StaticText,
                    ..node
                },
            );
            assert_eq!(words(text, true), "Workspace ready");
            // A disabled button says why as its value, under its label (#353).
            let button = element(Role::Button, "start", false, &queue);
            publish_text(
                button,
                &Node {
                    id: "start".into(),
                    label: "Start program".into(),
                    value: "Select a program in Packages".into(),
                    role: Role::Button,
                    enabled: false,
                    bounds: Bounds::default(),
                    focused: false,
                    selected: false,
                },
            );
            assert_eq!(words(button, false), "Start program");
            assert_eq!(words(button, true), "Select a program in Packages");
            for object in [field, text, button] {
                let _: () = msg_send![object, release];
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Node {
    pub id: String,
    pub label: String,
    /// A text field's content, announced as its value under the label
    /// (#194), or a disabled button's reason (#353); empty otherwise.
    pub value: String,
    pub role: Role,
    pub enabled: bool,
    /// Logical pixels in the GPUI content view, with a top-left origin.
    pub bounds: Bounds<Pixels>,
    pub focused: bool,
    /// A selection control that holds the one selection (#167): the box or
    /// row reports itself pressed.
    pub selected: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Action {
    Press(String),
    Focus(String),
}

#[derive(Default)]
struct Queue(Mutex<VecDeque<Action>>);
impl Queue {
    fn push(&self, action: Action) -> BOOL {
        let mut queue = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if queue.len() == 64 {
            return NO;
        }
        queue.push_back(action);
        YES
    }
}

struct Callback {
    id: String,
    queue: Arc<Queue>,
    active: AtomicBool,
    enabled: AtomicBool,
    focused: AtomicBool,
}

struct Element {
    object: *mut Object,
    node: Node,
}
impl Element {
    fn callback(&self) -> &Callback {
        unsafe { callback(&*self.object).expect("initialized AX element") }
    }
}
impl Drop for Element {
    fn drop(&mut self) {
        self.callback().active.store(false, Ordering::Relaxed);
        unsafe {
            let _: () = msg_send![self.object, setAccessibilityParent: ptr::null_mut::<Object>()];
            let _: () = msg_send![self.object, release];
        }
    }
}

/// Main-thread-only ownership of the view's native accessibility children.
/// Dropping this bridge detaches all children and disables retained stale nodes.
pub struct Accessibility {
    view: *mut Object,
    original_class: &'static Class,
    focus_class: &'static Class,
    queue: Arc<Queue>,
    elements: BTreeMap<String, Element>,
    order: Vec<String>,
    _main_thread: PhantomData<Rc<()>>,
}

impl Accessibility {
    pub fn new(window: &mut Window) -> Result<Self, String> {
        Self::with_label(window, "ROSM Workbench")
    }

    /// A bridge for a secondary window. Each native view owns one bridge, and
    /// `label` names the view's accessibility group.
    pub fn with_label(window: &mut Window, label: &str) -> Result<Self, String> {
        ensure_main_thread()?;
        Self::for_view(view(window)?, label)
    }

    fn for_view(view: *mut Object, label: &str) -> Result<Self, String> {
        ensure_main_thread()?;
        let (original_class, focus_class) = unsafe { install_focus_delegate(view)? };
        unsafe {
            let _: *mut Object = msg_send![view, retain];
            let _: () = msg_send![view, setAccessibilityElement: YES];
            let _: () = msg_send![view, setAccessibilityRole: string("AXGroup")];
            let _: () = msg_send![view, setAccessibilityLabel: string(label)];
        }
        Ok(Self {
            view,
            original_class,
            focus_class,
            queue: Arc::default(),
            elements: BTreeMap::new(),
            order: Vec::new(),
            _main_thread: PhantomData,
        })
    }

    /// Reconcile the actual painted, visible controls. Duplicate IDs or a changed
    /// native window are rejected before changing the current accessibility tree.
    pub fn update(&mut self, window: &mut Window, nodes: Vec<Node>) -> Result<(), String> {
        ensure_main_thread()?;
        if view(window)? != self.view {
            return Err("Accessibility belongs to a different native view".into());
        }
        self.update_nodes(nodes)
    }

    pub fn take_actions(&mut self) -> Vec<Action> {
        self.queue
            .0
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .drain(..)
            .filter(|action| {
                let id = match action {
                    Action::Press(id) | Action::Focus(id) => id,
                };
                self.elements.get(id).is_some_and(|e| {
                    matches!(e.node.role, Role::Button | Role::TextField) && e.node.enabled
                })
            })
            .collect()
    }

    fn update_nodes(&mut self, nodes: Vec<Node>) -> Result<(), String> {
        let mut ids = BTreeSet::new();
        for node in &nodes {
            if node.id.is_empty() || !ids.insert(node.id.clone()) {
                return Err("Accessibility nodes require unique, nonempty IDs".into());
            }
        }
        unsafe {
            let previous_focus =
                objc_getAssociatedObject(self.view, &FOCUSED_CHILD as *const _ as *const c_void);
            let view_bounds: Rect = msg_send![self.view, bounds];
            let flipped: BOOL = msg_send![self.view, isFlipped];
            let nodes: Vec<_> = nodes
                .into_iter()
                .filter_map(|node| {
                    parent_frame(node.bounds, view_bounds, flipped != NO).map(|frame| (node, frame))
                })
                .collect();
            let order: Vec<_> = nodes.iter().map(|(n, _)| n.id.clone()).collect();
            let mut layout_changed = order != self.order;
            self.elements.retain(|id, _| order.contains(id));
            let children: *mut Object = msg_send![class!(NSMutableArray), array];
            for (node, frame) in nodes {
                if self
                    .elements
                    .get(&node.id)
                    .is_some_and(|e| e.node.role != node.role)
                {
                    self.elements.remove(&node.id);
                    layout_changed = true;
                }
                let mut created = false;
                if !self.elements.contains_key(&node.id) {
                    let class = element_class(node.role);
                    let object: *mut Object = msg_send![class, alloc];
                    let object: *mut Object = msg_send![object, init];
                    if object.is_null() {
                        return Err("Could not allocate native accessibility element".into());
                    }
                    let data = Box::into_raw(Box::new(Callback {
                        id: node.id.clone(),
                        queue: self.queue.clone(),
                        active: AtomicBool::new(true),
                        enabled: AtomicBool::new(node.enabled),
                        focused: AtomicBool::new(node.focused),
                    }));
                    (*object).set_ivar("rosmCallback", data.cast::<c_void>());
                    let _: () = msg_send![object, setAccessibilityRole: string(ax_role(node.role))];
                    if let Some(subrole) = ax_subrole(node.role) {
                        let _: () = msg_send![object, setAccessibilitySubrole: string(subrole)];
                    }
                    let _: () = msg_send![object, setAccessibilityIdentifier: string(&node.id)];
                    let _: () = msg_send![object, setAccessibilityParent: self.view];
                    self.elements.insert(
                        node.id.clone(),
                        Element {
                            object,
                            node: node.clone(),
                        },
                    );
                    created = true;
                    layout_changed = true;
                }
                let element = self.elements.get_mut(&node.id).expect("created AX element");
                let object = element.object;
                let text_changed =
                    element.node.label != node.label || element.node.value != node.value;
                let selected_changed = element.node.selected != node.selected;
                layout_changed |= element.node.bounds != node.bounds;
                element
                    .callback()
                    .enabled
                    .store(node.enabled, Ordering::Relaxed);
                element
                    .callback()
                    .focused
                    .store(node.focused, Ordering::Relaxed);
                let _: () =
                    msg_send![object, setAccessibilityEnabled: if node.enabled { YES } else { NO }];
                let _: () = msg_send![object, setAccessibilityFrameInParentSpace: frame];
                let _: () = msg_send![object, setAccessibilityFrame: NSAccessibilityFrameInView(self.view, frame)];
                if created || selected_changed {
                    let _: () = msg_send![object, setAccessibilitySelected: if node.selected { YES } else { NO }];
                    if !created {
                        notify(object, "AXSelectedChildrenChanged");
                    }
                }
                if created || text_changed {
                    publish_text(object, &node);
                    if !created {
                        notify(object, "AXValueChanged");
                    }
                }
                element.node = node;
                let _: () = msg_send![children, addObject: object];
            }
            if layout_changed {
                let _: () = msg_send![self.view, setAccessibilityChildren: children];
                let _: () =
                    msg_send![self.view, setAccessibilityChildrenInNavigationOrder: children];
                notify(self.view, "AXLayoutChanged");
            }
            let focused = order
                .iter()
                .filter_map(|id| self.elements.get(id))
                .find(|e| {
                    matches!(e.node.role, Role::Button | Role::TextField)
                        && e.node.enabled
                        && e.node.focused
                })
                .map_or(ptr::null_mut(), |e| e.object);
            objc_setAssociatedObject(
                self.view,
                &FOCUSED_CHILD as *const _ as *const c_void,
                focused,
                ASSOCIATION_RETAIN,
            );
            if previous_focus != focused {
                notify(
                    if focused.is_null() {
                        self.view
                    } else {
                        focused
                    },
                    "AXFocusedUIElementChanged",
                );
            }
            self.order = order;
        }
        Ok(())
    }
}

impl Drop for Accessibility {
    fn drop(&mut self) {
        unsafe {
            objc_setAssociatedObject(
                self.view,
                &FOCUSED_CHILD as *const _ as *const c_void,
                ptr::null_mut(),
                ASSOCIATION_RETAIN,
            );
            // Do not overwrite an unrelated later instance-class change. In that
            // case retain only the permanent superclass reference for delegation.
            if (*self.view).class() == self.focus_class {
                object_setClass(self.view, self.original_class);
                objc_setAssociatedObject(
                    self.view,
                    &ORIGINAL_VIEW_CLASS as *const _ as *const c_void,
                    ptr::null_mut(),
                    0,
                );
            }
            let empty: *mut Object = msg_send![class!(NSArray), array];
            let _: () = msg_send![self.view, setAccessibilityChildren: empty];
            let _: () = msg_send![self.view, setAccessibilityChildrenInNavigationOrder: empty];
            self.elements.clear();
            let _: () = msg_send![self.view, release];
        }
    }
}

// NSView's getter must descend into the custom non-view elements. Installing a
// no-ivar subclass on this instance preserves every GPUI responder/render method;
// superclass methods are never replaced. Runtime classes are cached per base class.
static ORIGINAL_VIEW_CLASS: u8 = 0;
static FOCUSED_CHILD: u8 = 0;
// objc/runtime.h: atomic strong association; removal passes nil with the same policy.
const ASSOCIATION_RETAIN: usize = 0o1401;

unsafe fn install_focus_delegate(
    view: *mut Object,
) -> Result<(&'static Class, &'static Class), String> {
    unsafe {
        let key = &ORIGINAL_VIEW_CLASS as *const _ as *const c_void;
        if !objc_getAssociatedObject(view, key).is_null() {
            return Err("Native view already has an accessibility focus owner".into());
        }
        let original: &'static Class = &*((*view).class() as *const Class);
        let name = format!(
            "ROSMWorkbenchAXFocus_{:x}",
            original as *const Class as usize
        );
        let focused = if let Some(class) = Class::get(&name) {
            class
        } else {
            let mut declaration = ClassDecl::new(&name, original)
                .ok_or("Could not register view accessibility focus delegate")?;
            declaration.add_method(
                sel!(accessibilityFocusedUIElement),
                focused_descendant as extern "C" fn(&Object, Sel) -> *mut Object,
            );
            declaration.register()
        };
        if focused.superclass() != Some(original) {
            return Err("Unexpected native accessibility focus class".into());
        }
        // Class objects live for the process lifetime; this reference is unowned.
        objc_setAssociatedObject(view, key, (original as *const Class).cast_mut().cast(), 0);
        object_setClass(view, focused);
        Ok((original, focused))
    }
}

extern "C" fn focused_descendant(view: &Object, _: Sel) -> *mut Object {
    unsafe {
        let child = objc_getAssociatedObject(view, &FOCUSED_CHILD as *const _ as *const c_void);
        if !child.is_null() {
            let focused: BOOL = msg_send![child, isAccessibilityFocused];
            if focused == YES {
                return child;
            }
        }
        let original =
            objc_getAssociatedObject(view, &ORIGINAL_VIEW_CLASS as *const _ as *const c_void)
                .cast::<Class>();
        if let Some(original) = original.as_ref() {
            msg_send![super(view, original), accessibilityFocusedUIElement]
        } else {
            ptr::null_mut()
        }
    }
}

unsafe extern "C" {
    fn object_setClass(object: *mut Object, class: *const Class) -> *const Class;
    fn objc_getAssociatedObject(object: *const Object, key: *const c_void) -> *mut Object;
    fn objc_setAssociatedObject(
        object: *mut Object,
        key: *const c_void,
        value: *mut Object,
        policy: usize,
    );
}

fn ensure_main_thread() -> Result<(), String> {
    let is_main: BOOL = unsafe { msg_send![class!(NSThread), isMainThread] };
    if is_main == YES {
        Ok(())
    } else {
        Err("AppKit accessibility must be updated on the main thread".into())
    }
}

fn view(window: &Window) -> Result<*mut Object, String> {
    match HasWindowHandle::window_handle(window)
        .map_err(|e| e.to_string())?
        .as_raw()
    {
        RawWindowHandle::AppKit(handle) => Ok(handle.ns_view.as_ptr().cast()),
        _ => Err("AppKit accessibility requires a macOS native window".into()),
    }
}

unsafe fn callback(object: &Object) -> Option<&Callback> {
    unsafe {
        let pointer: *mut c_void = *object.get_ivar("rosmCallback");
        pointer.cast::<Callback>().as_ref()
    }
}
extern "C" fn press(object: &Object, _: Sel) -> BOOL {
    let Some(data) = (unsafe { callback(object) }) else {
        return NO;
    };
    if !data.active.load(Ordering::Relaxed) || !data.enabled.load(Ordering::Relaxed) {
        return NO;
    }
    data.queue.push(Action::Press(data.id.clone()))
}
extern "C" fn focus(object: &Object, _: Sel, focused: BOOL) {
    let Some(data) = (unsafe { callback(object) }) else {
        return;
    };
    if focused != NO && data.active.load(Ordering::Relaxed) && data.enabled.load(Ordering::Relaxed)
    {
        data.queue.push(Action::Focus(data.id.clone()));
    }
}
extern "C" fn is_focused(object: &Object, _: Sel) -> BOOL {
    if unsafe { callback(object) }.is_some_and(|data| {
        data.active.load(Ordering::Relaxed)
            && data.enabled.load(Ordering::Relaxed)
            && data.focused.load(Ordering::Relaxed)
    }) {
        YES
    } else {
        NO
    }
}
extern "C" fn dealloc(object: &mut Object, _: Sel) {
    unsafe {
        let pointer: *mut c_void = *object.get_ivar("rosmCallback");
        object.set_ivar("rosmCallback", ptr::null_mut::<c_void>());
        if !pointer.is_null() {
            drop(Box::from_raw(pointer.cast::<Callback>()));
        }
        let _: () = msg_send![super(object, class!(NSAccessibilityElement)), dealloc];
    }
}

fn element_class(role: Role) -> &'static Class {
    static BUTTON: OnceLock<&'static Class> = OnceLock::new();
    static TEXT: OnceLock<&'static Class> = OnceLock::new();
    static FIELD: OnceLock<&'static Class> = OnceLock::new();
    static GROUP: OnceLock<&'static Class> = OnceLock::new();
    static DIALOG: OnceLock<&'static Class> = OnceLock::new();
    // A text field carries its value through the static-text protocol and
    // takes focus like a button; it has no press action. A group is a
    // labelled region without value, focus or action.
    let (cell, name, protocol) = match role {
        Role::Button => (&BUTTON, "ROSMWorkbenchAXButton", "NSAccessibilityButton"),
        Role::StaticText => (&TEXT, "ROSMWorkbenchAXText", "NSAccessibilityStaticText"),
        Role::TextField => (
            &FIELD,
            "ROSMWorkbenchAXTextField",
            "NSAccessibilityStaticText",
        ),
        Role::Group => (&GROUP, "ROSMWorkbenchAXGroup", "NSAccessibilityGroup"),
        Role::Dialog => (&DIALOG, "ROSMWorkbenchAXDialog", "NSAccessibilityGroup"),
    };
    cell.get_or_init(|| {
        let mut declaration =
            ClassDecl::new(name, class!(NSAccessibilityElement)).expect("unique AX class");
        declaration.add_ivar::<*mut c_void>("rosmCallback");
        if let Some(protocol) = Protocol::get(protocol) {
            declaration.add_protocol(protocol);
        }
        unsafe {
            declaration.add_method(sel!(dealloc), dealloc as extern "C" fn(&mut Object, Sel));
            declaration.add_method(
                sel!(isAccessibilityFocused),
                is_focused as extern "C" fn(&Object, Sel) -> BOOL,
            );
            if role == Role::Button {
                declaration.add_method(
                    sel!(accessibilityPerformPress),
                    press as extern "C" fn(&Object, Sel) -> BOOL,
                );
            }
            if matches!(role, Role::Button | Role::TextField) {
                declaration.add_method(
                    sel!(setAccessibilityFocused:),
                    focus as extern "C" fn(&Object, Sel, BOOL),
                );
            }
        }
        declaration.register()
    })
}

// NSRect uses double precision on every supported macOS architecture.
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Point {
    x: f64,
    y: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Size {
    width: f64,
    height: f64,
}
#[repr(C)]
#[derive(Clone, Copy, Debug, PartialEq)]
struct Rect {
    origin: Point,
    size: Size,
}
unsafe impl Encode for Rect {
    fn encode() -> Encoding {
        unsafe { Encoding::from_str("{CGRect={CGPoint=dd}{CGSize=dd}}") }
    }
}

fn parent_frame(bounds: Bounds<Pixels>, view: Rect, flipped: bool) -> Option<Rect> {
    let x = f64::from(bounds.origin.x);
    let y = f64::from(bounds.origin.y);
    let w = f64::from(bounds.size.width);
    let h = f64::from(bounds.size.height);
    if ![x, y, w, h].into_iter().all(f64::is_finite) || w <= 0.0 || h <= 0.0 {
        return None;
    }
    let left = x.max(0.0);
    let top = y.max(0.0);
    let right = (x + w).min(view.size.width);
    let bottom = (y + h).min(view.size.height);
    if right <= left || bottom <= top {
        return None;
    }
    Some(Rect {
        origin: Point {
            x: view.origin.x + left,
            y: view.origin.y
                + if flipped {
                    top
                } else {
                    view.size.height - bottom
                },
        },
        size: Size {
            width: right - left,
            height: bottom - top,
        },
    })
}

/// Publish a node's label, and as its value a static text's words, a text
/// field's content or a disabled button's reason (#353), so a changed field
/// is announced with its new text (#194).
unsafe fn publish_text(object: *mut Object, node: &Node) {
    unsafe {
        let _: () = msg_send![object, setAccessibilityLabel: string(&node.label)];
        let value = match node.role {
            Role::StaticText => &node.label,
            Role::TextField => &node.value,
            // A button without a reason gets nil, so a reason that goes
            // clears the old value and no button reads an empty one.
            Role::Button if node.value.is_empty() => {
                let none: *mut Object = std::ptr::null_mut();
                let _: () = msg_send![object, setAccessibilityValue: none];
                return;
            }
            Role::Button => &node.value,
            _ => return,
        };
        let _: () = msg_send![object, setAccessibilityValue: string(value)];
    }
}
unsafe fn string(value: &str) -> *mut Object {
    let allocated: *mut Object = msg_send![class!(NSString), alloc];
    let string: *mut Object =
        msg_send![allocated, initWithBytes: value.as_ptr() length: value.len() encoding: 4usize];
    msg_send![string, autorelease]
}
unsafe fn notify(object: *mut Object, name: &str) {
    unsafe {
        NSAccessibilityPostNotification(object, string(name));
    }
}

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {
    fn NSAccessibilityFrameInView(view: *mut Object, frame: Rect) -> Rect;
    fn NSAccessibilityPostNotification(element: *mut Object, notification: *mut Object);
}

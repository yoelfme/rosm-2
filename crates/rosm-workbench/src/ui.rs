use crate::backend::{Command, Controller, Startup};
use crate::state::{View, WorkbenchState};
use gpui::{prelude::*, *};
use serde_json::Value;
use std::time::Duration;

const BASE: u32 = 0x171d24;
const PANEL: u32 = 0x202832;
const LINE: u32 = 0x384655;
const TEXT: u32 = 0xe7edf3;
const MUTED: u32 = 0xb5c3d0;
const ACCENT: u32 = 0x9ad9e5;

#[derive(Clone)]
enum Action {
    Send(Command),
    Pick(Picker),
    View(View),
    Topic(Value),
    History(String),
    Reset,
}
#[derive(Clone, Copy)]
enum Picker {
    Workspace,
    Runtime,
    Program,
    Simulation,
}

struct Workbench {
    controller: Controller,
    state: WorkbenchState,
    focus: FocusHandle,
    selected: Option<Value>,
    _refresh: Task<()>,
}
impl Workbench {
    fn new(startup: Startup, cx: &mut Context<Self>) -> Self {
        let controller = Controller::start(startup);
        let refresh = cx.spawn(async move |entity, cx| {
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(50))
                    .await;
                if entity
                    .update(cx, |view, cx| {
                        view.state = view.controller.snapshot();
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        });
        Self {
            controller,
            state: WorkbenchState::default(),
            focus: cx.focus_handle(),
            selected: None,
            _refresh: refresh,
        }
    }
    fn invoke(&mut self, action: Action, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            Action::Send(command) => self.controller.send(command),
            Action::View(view) => {
                self.controller.send(Command::View(view));
                self.selected = None;
            }
            Action::Topic(topic) => {
                self.selected = Some(topic.clone());
                if let (Some(name), Some(kind)) =
                    (topic["name"].as_str(), topic["types"][0].as_str())
                {
                    self.controller.send(Command::Sample {
                        name: name.into(),
                        kind: kind.into(),
                    });
                }
            }
            Action::History(run) => self.controller.send(Command::History(run)),
            Action::Pick(kind) => {
                let prompt = cx.prompt_for_paths(PathPromptOptions {
                    files: !matches!(kind, Picker::Workspace),
                    directories: matches!(kind, Picker::Workspace),
                    multiple: false,
                    prompt: Some(
                        match kind {
                            Picker::Workspace => "Open ROS workspace",
                            Picker::Runtime => "Select runtime JSON",
                            Picker::Program => "Select Python program",
                            Picker::Simulation => "Select simulation JSON",
                        }
                        .into(),
                    ),
                });
                cx.spawn(async move |entity, cx| {
                    if let Ok(Ok(Some(paths))) = prompt.await {
                        if let Some(path) = paths.into_iter().next() {
                            let _ = entity.update(cx, |view, _| {
                                view.controller.send(match kind {
                                    Picker::Workspace => Command::Open(path),
                                    Picker::Runtime => Command::SelectRuntime(path),
                                    Picker::Program => Command::SelectProgram(path),
                                    Picker::Simulation => Command::Simulation(path),
                                })
                            });
                        }
                    }
                })
                .detach();
            }
            Action::Reset => {
                let prompt=window.prompt(PromptLevel::Warning,"Reset this simulation run?",Some("Owned programs and recording will stop. Existing logs and bags remain. The world returns to time zero and stays paused. External ROS nodes remain running and may still influence the world."),&["Cancel","Reset owned run"],cx);
                cx.spawn(async move |entity, cx| {
                    if prompt.await == Ok(1) {
                        let _ = entity.update(cx, |view, _| view.controller.send(Command::Reset));
                    }
                })
                .detach();
            }
        }
        cx.notify();
    }
    fn button(
        &self,
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        action: Action,
        enabled: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let key_action = action.clone();
        div()
            .id(id)
            .px_3()
            .py_2()
            .rounded_md()
            .border_1()
            .border_color(rgb(LINE))
            .text_color(rgb(if enabled { TEXT } else { 0x81909f }))
            .bg(rgb(PANEL))
            .text_sm()
            .when(enabled, |el| {
                el.cursor_pointer()
                    .focusable()
                    .tab_index(0)
                    .hover(|s| s.bg(rgb(0x303e4c)))
                    .focus(|s| s.border_color(rgb(ACCENT)))
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.invoke(action.clone(), window, cx)
                    }))
                    .on_key_down(cx.listener(move |view, event: &KeyDownEvent, window, cx| {
                        if event.keystroke.key == "enter" || event.keystroke.key == "space" {
                            cx.stop_propagation();
                            view.invoke(key_action.clone(), window, cx);
                        }
                    }))
            })
            .child(label.into())
            .into_any_element()
    }
    fn text_block(text: impl Into<SharedString>) -> AnyElement {
        div()
            .text_sm()
            .text_color(rgb(MUTED))
            .child(text.into())
            .into_any_element()
    }
    fn render_main(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let title = self.state.view.label();
        let mut content = div().flex().flex_col().gap_3().p_5().child(
            div()
                .text_lg()
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        );
        match self.state.view {
            View::Packages => {
                content=content.child(Self::text_block("Open a workspace in place, select its runtime, then review and build. Opening a directory does not execute project code."));
                if let Some(workspace) = &self.state.workspace {
                    if let Some(packages) = workspace["packages"].as_array() {
                        for package in packages {
                            content = content.child(
                                div()
                                    .border_b_1()
                                    .border_color(rgb(LINE))
                                    .py_3()
                                    .child(package["name"].as_str().unwrap_or("Package").to_owned())
                                    .child(Self::text_block(
                                        package["path"].as_str().unwrap_or("").to_owned(),
                                    )),
                            );
                        }
                    }
                    content = content.child(
                        div()
                            .mt_4()
                            .text_sm()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child("Command preview"),
                    );
                    content = content.child(Self::text_block(
                        self.state.preview.as_ref().map(pretty).unwrap_or_else(|| {
                            "Select a runtime JSON to resolve the pinned environment.".into()
                        }),
                    ));
                } else {
                    content = content.child(self.button(
                        "open-main",
                        "Open workspace…",
                        Action::Pick(Picker::Workspace),
                        true,
                        cx,
                    ));
                }
            }
            View::Graph => {
                content=content.child(Self::text_block("Discovered names and endpoint metadata. Graph presence does not grant process ownership."))
                    .child(self.button("refresh-graph","Refresh graph",Action::Send(Command::Graph),self.state.context.is_some(),cx));
                if let Some(graph) = self.state.graph.clone() {
                    if let Some(nodes) = graph["nodes"].as_array() {
                        content = content.child(
                            div()
                                .mt_3()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("Nodes · {}", nodes.len())),
                        );
                        for node in nodes {
                            content = content.child(Self::text_block(format!(
                                "{}{}  ·  external or unknown ownership",
                                node["namespace"].as_str().unwrap_or("/"),
                                node["name"].as_str().unwrap_or("")
                            )));
                        }
                    }
                    if let Some(topics) = graph["topics"].as_array() {
                        content = content.child(
                            div()
                                .mt_3()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(format!("Topics · {}", topics.len())),
                        );
                        for (i, topic) in topics.iter().enumerate() {
                            content = content.child(self.button(
                                ("topic", i),
                                topic["name"].as_str().unwrap_or("Unknown").to_owned(),
                                Action::Topic(topic.clone()),
                                true,
                                cx,
                            ));
                        }
                    }
                } else {
                    content=content.child(Self::text_block("No live graph snapshot. Connect the selected runtime to observe this domain."));
                }
            }
            View::Runs => {
                content=content.child(Self::text_block("Retained executions and their original evidence. Historical records are never live observations."));
                for (i, run) in self.state.runs.clone().iter().enumerate() {
                    let id = run["id"].as_str().unwrap_or("unknown");
                    content = content.child(self.button(
                        ("run", i),
                        format!("{}  ·  {}", id, run["status"].as_str().unwrap_or("unknown")),
                        Action::History(id.into()),
                        true,
                        cx,
                    ));
                }
                if let Some(id) = &self.state.historical {
                    content = content.child(
                        div()
                            .text_color(rgb(ACCENT))
                            .child(format!("Historical · {id}")),
                    );
                    if let Some(run) = self
                        .state
                        .runs
                        .iter()
                        .find(|r| r["id"].as_str() == Some(id))
                    {
                        content = content.child(Self::text_block(pretty(run)));
                    }
                }
                if self.state.runs.is_empty() {
                    content =
                        content.child(Self::text_block("No retained runs in this workspace yet."));
                }
            }
            View::Recordings => {
                content=content.child(Self::text_block("Bag references retained with runs. Recording controls are available only through a configured simulation coordinator in this increment; general MCAP/SQLite3 recording and replay remain unqualified."));
                let mut any = false;
                for run in &self.state.runs {
                    if let Some(bags) = run.get("bags") {
                        any = true;
                        content = content.child(Self::text_block(pretty(bags)));
                    }
                }
                if !any {
                    content = content.child(Self::text_block("No bag references recorded."));
                }
            }
            View::Capabilities => {
                for (name, status) in [
                    (
                        "Workspace build and Python launch",
                        "Selected pinned runtime; explicit build and owned process supervision",
                    ),
                    (
                        "Graph and message preview",
                        "Native observer; known generated message support and bounded previews",
                    ),
                    (
                        "External nodes",
                        "Observe without authority to stop their processes",
                    ),
                    (
                        "Simulation",
                        "Explicit Harmonic configuration; native scene and observed world control",
                    ),
                    (
                        "Services, actions, lifecycle and parameters in the UI",
                        "Not implemented in this workbench increment",
                    ),
                    (
                        "Independent Ubuntu LAN",
                        "Awaiting separate-host qualification",
                    ),
                    (
                        "Scientific fidelity and performance",
                        "Not qualified; reference calibration and release measurements remain",
                    ),
                    (
                        "Developer ID and hosted CI",
                        "Deferred; current development uses source builds and local checks",
                    ),
                ] {
                    content = content.child(
                        div()
                            .py_2()
                            .border_b_1()
                            .border_color(rgb(LINE))
                            .child(name)
                            .child(Self::text_block(status)),
                    );
                }
            }
            View::Scene => {
                content = content
                    .child(Self::text_block(self.state.world_state.clone()))
                    .child(self.button(
                        "simulation-file",
                        "Open simulation configuration…",
                        Action::Pick(Picker::Simulation),
                        !self.state.owned_active,
                        cx,
                    ));
                content = content.child(
                    div()
                        .flex()
                        .gap_2()
                        .child(self.button(
                            "pause",
                            "Pause",
                            Action::Send(Command::Pause),
                            self.state.scene.is_some(),
                            cx,
                        ))
                        .child(self.button(
                            "resume",
                            "Resume",
                            Action::Send(Command::Resume),
                            self.state.scene.is_some(),
                            cx,
                        ))
                        .child(self.button(
                            "reset",
                            "Reset…",
                            Action::Reset,
                            self.state.scene.is_some(),
                            cx,
                        )),
                );
                content=content.child(Self::text_block("Native scene connection is selected by the simulation configuration. Camera and sensor observations remain separate."));
                if let Some(scene) = &self.state.scene {
                    content = content.child(Self::text_block(pretty(scene)));
                }
            }
        }
        content.into_any_element()
    }
}
impl Render for Workbench {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let narrow = window.viewport_size().width < px(1050.);
        let mut tabs = div()
            .flex()
            .gap_1()
            .px_3()
            .py_2()
            .border_b_1()
            .border_color(rgb(LINE));
        for view in View::ALL {
            tabs = tabs.child(self.button(
                ("tab", view as usize),
                view.label(),
                Action::View(view),
                true,
                cx,
            ));
        }
        let main = self.render_main(cx);
        let mut sidebar = div()
            .w(px(210.))
            .flex_shrink_0()
            .bg(rgb(PANEL))
            .p_4()
            .flex()
            .flex_col()
            .gap_3()
            .border_r_1()
            .border_color(rgb(LINE))
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Workspace"));
        if let Some(ws) = &self.state.workspace {
            sidebar = sidebar.child(Self::text_block(
                ws["root"].as_str().unwrap_or("").to_owned(),
            ));
            if let Some(packages) = ws["packages"].as_array() {
                for package in packages {
                    sidebar = sidebar.child(Self::text_block(
                        package["name"].as_str().unwrap_or("").to_owned(),
                    ));
                }
            }
        }
        sidebar = sidebar
            .child(
                div()
                    .mt_5()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child("Environment"),
            )
            .child(Self::text_block(
                self.state
                    .selection_path
                    .clone()
                    .unwrap_or_else(|| "No runtime selected".into()),
            ))
            .child(self.button(
                "runtime-picker",
                "Select runtime…",
                Action::Pick(Picker::Runtime),
                !self.state.owned_active,
                cx,
            ))
            .child(self.button(
                "observe",
                "Connect graph",
                Action::Send(Command::Observe),
                self.state.selection_path.is_some(),
                cx,
            ));
        let mut inspector = div()
            .w(px(300.))
            .flex_shrink_0()
            .p_4()
            .bg(rgb(PANEL))
            .border_l_1()
            .border_color(rgb(LINE))
            .flex()
            .flex_col()
            .gap_3()
            .child(div().font_weight(FontWeight::SEMIBOLD).child("Inspector"));
        if let Some(selected) = &self.selected {
            inspector = inspector.child(Self::text_block(pretty(selected)));
        } else {
            inspector=inspector.child(Self::text_block("Select a topic to inspect its type, publisher endpoints and a bounded message preview."));
        }
        if let Some(sample) = &self.state.sample {
            inspector = inspector
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Message preview"),
                )
                .child(Self::text_block(pretty(sample)));
        }
        let mut logs = div()
            .id("output-scroll")
            .overflow_y_scroll()
            .flex_1()
            .px_4()
            .py_2()
            .text_xs()
            .font_family("Menlo");
        for line in self.state.log.iter().rev().take(35).rev() {
            logs = logs.child(div().child(line.clone()));
        }
        div()
            .track_focus(&self.focus)
            .key_context("Workbench")
            .size_full()
            .bg(rgb(BASE))
            .text_color(rgb(TEXT))
            .font_family(".AppleSystemUIFont")
            .text_sm()
            .flex()
            .flex_col()
            .on_key_down(cx.listener(|view, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "tab" {
                    if event.keystroke.modifiers.shift {
                        window.focus_prev();
                    } else {
                        window.focus_next();
                    }
                    cx.stop_propagation();
                }
                if event.keystroke.modifiers.platform {
                    match event.keystroke.key.as_str() {
                        "o" => view.invoke(Action::Pick(Picker::Workspace), window, cx),
                        "b" => view.controller.send(Command::Build),
                        "r" => view.controller.send(Command::Start),
                        "." => view.controller.send(Command::Stop),
                        _ => {}
                    }
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .px_4()
                    .py_3()
                    .bg(rgb(PANEL))
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .items_center()
                            .child(
                                div()
                                    .text_lg()
                                    .font_weight(FontWeight::BOLD)
                                    .child("ROSM-2"),
                            )
                            .child(Self::text_block(
                                self.state
                                    .workspace
                                    .as_ref()
                                    .and_then(|v| v["root"].as_str())
                                    .unwrap_or("Native ROS workbench")
                                    .to_owned(),
                            )),
                    )
                    .child(self.button(
                        "open-workspace",
                        "Open workspace…",
                        Action::Pick(Picker::Workspace),
                        !self.state.owned_active,
                        cx,
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .px_4()
                    .py_2()
                    .border_b_1()
                    .border_color(rgb(LINE))
                    .child(self.button(
                        "build",
                        "Build workspace",
                        Action::Send(Command::Build),
                        self.state.preview.is_some() && !self.state.owned_active,
                        cx,
                    ))
                    .child(self.button(
                        "program",
                        "Select program…",
                        Action::Pick(Picker::Program),
                        !self.state.owned_active,
                        cx,
                    ))
                    .child(self.button(
                        "start",
                        "Start program",
                        Action::Send(Command::Start),
                        self.state.build_ready
                            && self.state.entrypoint.is_some()
                            && !self.state.owned_active,
                        cx,
                    ))
                    .child(self.button(
                        "stop",
                        "Stop owned run",
                        Action::Send(Command::Stop),
                        self.state.can_stop(),
                        cx,
                    ))
                    .child(self.button(
                        "editor",
                        "Open in editor",
                        Action::Send(Command::Editor),
                        self.state.entrypoint.is_some(),
                        cx,
                    ))
                    .child(Self::text_block(self.state.operation.clone())),
            )
            .when_some(self.state.diagnostic.clone(), |el, diagnostic| {
                el.child(
                    div()
                        .px_4()
                        .py_2()
                        .bg(rgb(0x3b2d24))
                        .text_color(rgb(0xffd5ae))
                        .child(diagnostic),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(tabs)
                            .child(
                                div()
                                    .id("main-scroll")
                                    .overflow_y_scroll()
                                    .flex_1()
                                    .child(main),
                            ),
                    )
                    .when(!narrow, |el| {
                        el.child(
                            div()
                                .id("inspector-scroll")
                                .overflow_y_scroll()
                                .child(inspector),
                        )
                    }),
            )
            .child(
                div()
                    .h(px(180.))
                    .flex_shrink_0()
                    .flex()
                    .flex_col()
                    .border_t_1()
                    .border_color(rgb(LINE))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .px_4()
                            .py_2()
                            .bg(rgb(PANEL))
                            .child("Run output")
                            .child(Self::text_block(format!(
                                "Original logs retained · {} preview lines omitted",
                                self.state.log_dropped
                            ))),
                    )
                    .child(logs),
            )
    }
}
fn pretty(value: &Value) -> String {
    serde_json::to_string_pretty(value).unwrap_or_default()
}
pub fn run(startup: Startup) {
    Application::new().run(move |cx: &mut App| {
        cx.on_window_closed(|cx| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        let bounds = Bounds::centered(None, size(px(1380.), px(900.)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                window_min_size: Some(size(px(820.), px(620.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("ROSM-2 Workbench".into()),
                    ..Default::default()
                }),
                ..Default::default()
            },
            |window, cx| {
                let view = cx.new(|cx| Workbench::new(startup, cx));
                window.focus(&view.read(cx).focus);
                view
            },
        )
        .expect("open native workbench");
        cx.activate(true);
    });
}

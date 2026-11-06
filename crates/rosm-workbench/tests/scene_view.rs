//! The Scene view model (#152): the empty state, the HUD and the status line
//! built from the visualization worker's frame statistics.
use rosm_workbench::state::{SceneView, WorkbenchState, World, WorldOperation};

#[test]
fn with_no_simulation_the_scene_view_is_the_empty_state_with_open_simulation() {
    let empty = SceneView::Empty {
        message: "No simulation open",
        action: "Open simulation…",
    };
    for world in [
        World::NotConfigured,
        World::Stopped,
        // Failure case 4: a simulation that failed to open shows the empty state.
        World::Failed {
            operation: WorldOperation::Start,
            reason: "backend exited".into(),
        },
    ] {
        let state = WorkbenchState {
            world: world.clone(),
            ..Default::default()
        };
        assert_eq!(state.scene_view(None), empty, "{world:?}");
    }
}

mod live {
    use rosm_runtime::protocol::{Identity, RunIdentity};
    use rosm_scene::{FrameDescriptor, OwnedFrame};
    use rosm_workbench::state::{
        Axis, CAMERA_PITCH, Camera, CameraAction, SceneHud, SceneView, Tone, WorkbenchState, World,
        drag_command,
    };
    use serde_json::json;

    const MS: u64 = 1_000_000;

    fn frame(sequence: u64, capture_ms: u64) -> OwnedFrame {
        OwnedFrame {
            descriptor: FrameDescriptor {
                version: 1,
                slot: 0,
                lease: 1,
                sequence,
                run_generation: 2,
                size_generation: 1,
                width: 1,
                height: 1,
                stride: 4,
                length: 4,
                format: "BGRA8".into(),
                color_space: "sRGB".into(),
                alpha: "opaque".into(),
                capture_ns: capture_ms * MS,
                dropped: 0,
            },
            pixels: vec![0, 0, 0, 255],
        }
    }

    fn running() -> (WorkbenchState, Identity) {
        let identity = Identity {
            context_id: "scene-context".into(),
            context_generation: 1,
            run: Some(RunIdentity {
                id: "simulation".into(),
                generation: 2,
            }),
        };
        let mut state = WorkbenchState {
            world: World::Running,
            scene: Some(json!({"scene_connection": {"world": "obstacles"}})),
            ..Default::default()
        };
        state.begin_scene(identity.clone());
        state.entities = Some(json!({"entities": [
            {"id": 3, "parent": 0, "name": "ground_plane", "kind": "model"},
            {"id": 5, "parent": 0, "name": "turtlebot3_burger", "kind": "model"},
            {"id": 6, "parent": 5, "name": "base_link", "kind": "link"},
            {"id": 7, "parent": 6, "name": "base_scan", "kind": "link"},
        ]}));
        (state, identity)
    }

    fn hud(state: &WorkbenchState, selected: Option<u64>) -> SceneHud {
        match state.scene_view(selected) {
            SceneView::Live(hud) => hud,
            other => panic!("expected the HUD, got {other:?}"),
        }
    }

    #[test]
    fn the_breadcrumb_names_the_configuration_the_model_and_the_selected_frame() {
        let (state, _) = running();
        let selected = hud(&state, Some(7));
        assert_eq!(selected.configuration, "obstacles");
        assert_eq!(selected.model.as_deref(), Some("turtlebot3_burger"));
        assert_eq!(selected.frame.as_deref(), Some("base_scan"));
        assert_eq!(selected.generation, Some(2));
        // With nothing selected the breadcrumb stops at the configuration.
        let unselected = hud(&state, None);
        assert_eq!((unselected.model, unselected.frame), (None, None));
    }

    fn chip(state: &WorkbenchState) -> (String, Tone) {
        let frames = hud(state, None).frames;
        (frames.label, frames.tone)
    }

    #[test]
    fn the_frame_chip_counts_presented_and_produced_frames_from_the_worker() {
        let (mut state, identity) = running();
        assert_eq!(chip(&state), ("0/0 fps".into(), Tone::Plain));
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 0 of 0 this second"
        );
        // The first frame of a scene: nothing came before it.
        state.accept_frame(&identity, frame(1, 0));
        assert_eq!(chip(&state), ("1/1 fps".into(), Tone::Plain));
        // The worker numbers every frame it renders; gaps are frames it
        // superseded before the window took them.
        for (sequence, capture_ms) in [(3, 500), (10, 1200), (12, 1600), (13, 1900)] {
            state.accept_frame(&identity, frame(sequence, capture_ms));
        }
        // A replayed frame is rejected and not counted.
        state.accept_frame(&identity, frame(12, 1950));
        // The second ending at 1.9 s holds frames 10, 12 and 13 of the ten
        // the worker produced after frame 3: amber, below 90 %.
        assert_eq!(chip(&state), ("3/10 fps".into(), Tone::Amber));
        // The tooltip and VoiceOver value keep the full sentence.
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 3 of 10 this second"
        );
        // A new scene starts the count again.
        state.begin_scene(identity.clone());
        assert_eq!(chip(&state), ("0/0 fps".into(), Tone::Plain));
    }

    #[test]
    fn the_worker_s_diagnostics_are_a_separate_list_not_the_frame_sentence() {
        // #183: what the worker shows approximately or not at all, named and counted.
        let (mut state, _) = running();
        assert!(hud(&state, None).not_rendered.is_empty());
        let mut entities = state.entities.take().unwrap();
        entities["diagnostics"] = json!([
            "base_visual: material pbr not rendered",
            "lidar_sensor_visual: mesh model://absent/lds.stl not found"
        ]);
        state.entities = Some(entities);
        let hud = hud(&state, None);
        assert_eq!(
            hud.not_rendered,
            [
                "base_visual: material pbr not rendered",
                "lidar_sensor_visual: mesh model://absent/lds.stl not found"
            ]
        );
        assert_eq!(
            hud.status,
            "Frames from the visualization worker; presented 0 of 0 this second"
        );
        // The development document records the chip.
        let document = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/development/workbench.md"),
        )
        .unwrap();
        assert!(document.contains("`{n} not rendered`"));
    }

    #[test]
    fn each_camera_action_sends_its_scene_worker_command() {
        let (state, _) = running();
        let labels: Vec<_> = CameraAction::ALL.iter().map(|a| a.label()).collect();
        assert_eq!(
            labels,
            [
                "Orbit",
                "Pan",
                "Top-down",
                "Follow",
                "Select robot",
                "Reset camera"
            ]
        );
        let sent = |action, selected| {
            state
                .camera_command(action, selected)
                .map(|command| serde_json::to_value(command).unwrap()["command"].clone())
        };
        // Orbit and Pan are drag modes and send nothing (#352).
        assert_eq!(sent(CameraAction::Orbit, None), None);
        assert_eq!(sent(CameraAction::Pan, None), None);
        assert_eq!(sent(CameraAction::TopDown, None), Some(json!("look")));
        assert_eq!(
            sent(CameraAction::ResetCamera, None),
            Some(json!("reset_camera"))
        );
        // Select robot focuses the selected entity, or else the first
        // model with two or more links: not the ground plane (#260).
        let focus = |selected| {
            state
                .camera_command(CameraAction::SelectRobot, selected)
                .map(|command| serde_json::to_value(command).unwrap())
        };
        assert_eq!(
            focus(Some(7)),
            Some(json!({"command": "focus", "entity": 7}))
        );
        assert_eq!(focus(None), Some(json!({"command": "focus", "entity": 5})));
        assert_eq!(
            state.camera_label(CameraAction::SelectRobot),
            "Select robot"
        );
        assert_eq!(
            state.camera_unavailable(CameraAction::SelectRobot, None),
            None
        );
        // A world of one-link models has no robot: nothing selected says so.
        let mut flat = state.clone();
        flat.entities = Some(json!({"entities": [
            {"id": 3, "parent": 0, "name": "ground_plane", "kind": "model"},
            {"id": 4, "parent": 3, "name": "link", "kind": "link"},
            {"id": 8, "parent": 0, "name": "circuit", "kind": "model"},
            {"id": 9, "parent": 8, "name": "link", "kind": "link"},
        ]}));
        assert!(
            flat.camera_command(CameraAction::SelectRobot, None)
                .is_none()
        );
        // The label stays; the tooltip and VoiceOver value say why (#355).
        assert_eq!(flat.camera_label(CameraAction::SelectRobot), "Select robot");
        assert_eq!(
            flat.camera_unavailable(CameraAction::SelectRobot, None),
            Some("No robot selected")
        );
        assert_eq!(
            flat.camera_unavailable(CameraAction::SelectRobot, Some(3)),
            None
        );
        // The configuration's spawned model wins over a multi-link circuit
        // listed before it (#260).
        let mut circuit = state.clone();
        circuit.entities = Some(json!({"entities": [
            {"id": 4, "parent": 0, "name": "simple_circuit", "kind": "model"},
            {"id": 5, "parent": 4, "name": "track", "kind": "link"},
            {"id": 6, "parent": 4, "name": "kerb", "kind": "link"},
            {"id": 10, "parent": 0, "name": "f1", "kind": "model"},
            {"id": 11, "parent": 10, "name": "chassis_link", "kind": "link"},
        ]}));
        let focused = |s: &WorkbenchState| {
            s.camera_command(CameraAction::SelectRobot, None)
                .map(|command| serde_json::to_value(command).unwrap()["entity"].clone())
        };
        assert_eq!(focused(&circuit), Some(json!(4)), "links rule alone");
        circuit.robot_models = vec!["f1".into()];
        assert_eq!(focused(&circuit), Some(json!(10)));
        // With no entities there is nothing to focus.
        let empty = WorkbenchState::default();
        assert!(
            empty
                .camera_command(CameraAction::SelectRobot, None)
                .is_none()
        );
    }

    /// #248: Follow follows the selected entity, or the robot; while the
    /// worker reports it following, the action reads Stop following and
    /// stops. A new worker after Reset world or Close reports none.
    #[test]
    fn follow_toggles_on_the_worker_reported_state() {
        let (mut state, _) = running();
        let follow = |state: &WorkbenchState, selected| {
            state
                .camera_command(CameraAction::Follow, selected)
                .map(|command| serde_json::to_value(command).unwrap())
        };
        assert_eq!(state.following(), None);
        assert_eq!(state.camera_label(CameraAction::Follow), "Follow");
        assert_eq!(
            follow(&state, Some(5)),
            Some(json!({"command": "follow", "entity": 5}))
        );
        assert_eq!(
            follow(&state, None),
            Some(json!({"command": "follow", "entity": 5}))
        );
        state.entities.as_mut().unwrap()["following"] = json!(5);
        assert_eq!(state.following(), Some(5));
        assert_eq!(state.camera_label(CameraAction::Follow), "Stop following");
        assert_eq!(
            follow(&state, Some(5)),
            Some(json!({"command": "follow", "entity": null}))
        );
        // The worker stopped following, as when the model is gone.
        state.entities.as_mut().unwrap()["following"] = json!(null);
        assert_eq!(state.camera_label(CameraAction::Follow), "Follow");
        // With no scene there is nothing to follow.
        assert!(follow(&WorkbenchState::default(), None).is_none());
    }

    /// #352: no drag or arrow key takes the pitch outside 5 to 89 degrees,
    /// so the camera stays above the ground; a 150 by 50 px drag used to
    /// put it below.
    #[test]
    fn the_camera_pitch_stays_between_the_limits() {
        let (low, high) = CAMERA_PITCH;
        let mut camera = Camera::default();
        camera = camera.orbit(150., 50.);
        assert!(camera.pitch <= high.to_radians() && camera.pitch >= low.to_radians());
        for _ in 0..100 {
            camera = camera.orbit(0., 10.);
        }
        assert_eq!(camera.pitch, high.to_radians());
        for _ in 0..100 {
            camera = camera.orbit(0., -10.);
        }
        assert_eq!(camera.pitch, low.to_radians());
        // A look from outside the limits is clamped too.
        let below = Camera {
            yaw: 0.,
            pitch: -0.5,
        }
        .clamped();
        assert_eq!(below.pitch, low.to_radians());
    }

    #[test]
    fn the_left_button_follows_the_mode_and_middle_or_shift_always_pan() {
        let kind = |mode, middle, shift| {
            serde_json::to_value(drag_command(mode, middle, shift, 3., 4.)).unwrap()["command"]
                .clone()
        };
        assert_eq!(kind(CameraAction::Orbit, false, false), json!("orbit"));
        assert_eq!(kind(CameraAction::Pan, false, false), json!("pan"));
        assert_eq!(kind(CameraAction::Orbit, true, false), json!("pan"));
        assert_eq!(kind(CameraAction::Orbit, false, true), json!("pan"));
        assert!(CameraAction::Orbit.is_mode() && CameraAction::Pan.is_mode());
        assert!(!CameraAction::TopDown.is_mode());
    }

    #[test]
    fn an_axis_click_looks_along_that_axis_and_the_gizmo_turns_with_the_camera() {
        let (low, high) = CAMERA_PITCH;
        let camera = Camera {
            yaw: 0.3,
            pitch: 0.6,
        };
        let x = camera.snap(Axis::X);
        assert_eq!((x.yaw, x.pitch), (std::f64::consts::PI, low.to_radians()));
        let y = camera.snap(Axis::Y);
        assert_eq!(
            (y.yaw, y.pitch),
            (-std::f64::consts::FRAC_PI_2, low.to_radians())
        );
        // Z and the centre are both Top-down, keeping the yaw.
        assert_eq!(camera.snap(Axis::Z), camera.top_down());
        assert_eq!(
            camera.top_down(),
            Camera {
                yaw: 0.3,
                pitch: high.to_radians()
            }
        );
        // Looking along +X level: X points at the viewer, Y left, Z up.
        let [ax, ay, az] = Camera { yaw: 0., pitch: 0. }.axes();
        let near =
            |a: (f64, f64), b: (f64, f64)| (a.0 - b.0).abs() < 1e-9 && (a.1 - b.1).abs() < 1e-9;
        assert!(
            near(ax, (0., 0.)) && near(ay, (-1., 0.)) && near(az, (0., -1.)),
            "{ax:?} {ay:?} {az:?}"
        );
        // Top-down from yaw 0: Z points at the viewer, Y left, X up the screen.
        let [ax, ay, az] = Camera {
            yaw: 0.,
            pitch: std::f64::consts::FRAC_PI_2,
        }
        .axes();
        assert!(
            near(ax, (0., -1.)) && near(ay, (-1., 0.)) && near(az, (0., 0.)),
            "{ax:?} {ay:?} {az:?}"
        );
    }
}

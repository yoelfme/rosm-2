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
    use rosm_workbench::state::{CameraAction, SceneHud, SceneView, WorkbenchState, World};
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

    #[test]
    fn the_status_line_counts_presented_and_produced_frames_from_the_worker() {
        let (mut state, identity) = running();
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 0 of 0 this second"
        );
        // The first frame of a scene: nothing came before it.
        state.accept_frame(&identity, frame(1, 0));
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 1 of 1 this second"
        );
        // The worker numbers every frame it renders; gaps are frames it
        // superseded before the window took them.
        for (sequence, capture_ms) in [(3, 500), (10, 1200), (12, 1600), (13, 1900)] {
            state.accept_frame(&identity, frame(sequence, capture_ms));
        }
        // A replayed frame is rejected and not counted.
        state.accept_frame(&identity, frame(12, 1950));
        // The second ending at 1.9 s holds frames 10, 12 and 13 of the ten
        // the worker produced after frame 3.
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 3 of 10 this second"
        );
        // A new scene starts the count again.
        state.begin_scene(identity.clone());
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 0 of 0 this second"
        );
    }

    #[test]
    fn the_status_line_counts_and_names_the_worker_s_diagnostics() {
        // #183: what the worker shows approximately or not at all, named and counted.
        let (mut state, _) = running();
        let mut entities = state.entities.take().unwrap();
        entities["diagnostics"] = json!([
            "base_visual: material pbr not rendered",
            "lidar_sensor_visual: mesh model://absent/lds.stl not found"
        ]);
        state.entities = Some(entities);
        assert_eq!(
            hud(&state, None).status,
            "Frames from the visualization worker; presented 0 of 0 this second; \
             2 not rendered as reported: base_visual: material pbr not rendered; \
             lidar_sensor_visual: mesh model://absent/lds.stl not found"
        );
        // The development document records the status line's format.
        let document = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/development/workbench.md"),
        )
        .unwrap();
        assert!(document.contains("`; {n} not rendered as reported: {list}`"));
    }

    #[test]
    fn each_camera_action_sends_its_scene_worker_command() {
        let (state, _) = running();
        let labels: Vec<_> = CameraAction::ALL.iter().map(|a| a.label()).collect();
        assert_eq!(
            labels,
            ["Select robot", "Orbit", "Pan", "Follow", "Reset camera"]
        );
        let sent = |action, selected| {
            state
                .camera_command(action, selected)
                .map(|command| serde_json::to_value(command).unwrap()["command"].clone())
        };
        assert_eq!(sent(CameraAction::Orbit, None), Some(json!("orbit")));
        assert_eq!(sent(CameraAction::Pan, None), Some(json!("pan")));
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
            state.camera_label(CameraAction::SelectRobot, None),
            "Select robot"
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
        assert_eq!(
            flat.camera_label(CameraAction::SelectRobot, None),
            "Select robot, none selected"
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
        assert_eq!(state.camera_label(CameraAction::Follow, None), "Follow");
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
        assert_eq!(
            state.camera_label(CameraAction::Follow, None),
            "Stop following"
        );
        assert_eq!(
            follow(&state, Some(5)),
            Some(json!({"command": "follow", "entity": null}))
        );
        // The worker stopped following, as when the model is gone.
        state.entities.as_mut().unwrap()["following"] = json!(null);
        assert_eq!(state.camera_label(CameraAction::Follow, None), "Follow");
        // With no scene there is nothing to follow.
        assert!(follow(&WorkbenchState::default(), None).is_none());
    }
}

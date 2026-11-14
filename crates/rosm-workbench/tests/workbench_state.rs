use rosm_runtime::protocol::Identity;
use rosm_workbench::state::{
    GraphSelection, OwnedRun, SelectedNode, View, WorkbenchState, World, WorldOperation,
};
use serde_json::json;

#[test]
fn disconnected_and_historical_contexts_cannot_present_live_graph() {
    let mut state = WorkbenchState::default();
    let id = Identity {
        context_id: "actual-context".into(),
        context_generation: 2,
        run: None,
    };
    state.connect(id.clone());
    state.observe(&id, json!({"nodes":[{"name":"external"}]}));
    assert!(state.graph.is_some());
    let mut stale = id.clone();
    stale.context_generation = 1;
    state.observe(&stale, json!({"nodes":[{"name":"obsolete"}]}));
    assert_eq!(
        state.graph.as_ref().unwrap()["nodes"][0]["name"],
        "external"
    );
    state.disconnect("worker exited");
    assert!(state.graph.is_none());
    state.observe(&id, json!({"nodes":[]}));
    assert!(state.graph.is_none());
    state.show_history("run-previous");
    assert_eq!(state.view, View::Runs);
    assert_eq!(state.historical.as_deref(), Some("run-previous"));
    assert!(!state.can_stop());
}

#[test]
fn a_reset_invalidates_pixels_and_rejects_late_producer_frames() {
    use rosm_runtime::protocol::RunIdentity;
    use rosm_scene::{FrameDescriptor, OwnedFrame};
    let frame = |generation, sequence| OwnedFrame {
        descriptor: FrameDescriptor {
            version: 1,
            slot: 0,
            lease: 1,
            sequence,
            run_generation: generation,
            size_generation: 1,
            width: 1,
            height: 1,
            stride: 4,
            length: 4,
            format: "BGRA8".into(),
            color_space: "sRGB".into(),
            alpha: "opaque".into(),
            capture_ns: 1,
            dropped: 0,
        },
        pixels: vec![0, 0, 0, 255],
    };
    let mut old = Identity {
        context_id: "scene-context".into(),
        context_generation: 1,
        run: Some(RunIdentity {
            id: "simulation".into(),
            generation: 1,
        }),
    };
    let mut state = WorkbenchState::default();
    state.begin_scene(old.clone());
    state.accept_frame(&old, frame(1, 9));
    assert!(state.frame.is_some());
    state.invalidate_scene();
    state.accept_frame(&old, frame(1, 10));
    assert!(state.frame.is_none());
    let previous = old.clone();
    old.run.as_mut().unwrap().generation = 2;
    state.begin_scene(old.clone());
    state.accept_frame(&previous, frame(1, 11));
    assert!(state.frame.is_none());
    state.accept_frame(&old, frame(2, 1));
    assert_eq!(state.frame_descriptor.as_ref().unwrap().sequence, 1);
    state.accept_frame(&old, frame(2, 1));
    assert_eq!(state.frame_descriptor.as_ref().unwrap().sequence, 1);
}

#[test]
fn confirmed_native_reset_enables_explicit_restart_without_a_recorder_stopped_field() {
    // Relevant public fields from workbench-simulation-final-03/reset.json.
    // The coordinator's Reset result declares recording.active, unlike Observe's
    // additional recorder_stopped field. No frame or graph establishes ownership.
    let state = WorkbenchState {
        owned: OwnedRun::Idle,
        world: World::Paused,
        scene: Some(json!({
            "programs_stopped": true,
            "world": {"state": "paused", "simulation_ns": 0},
            "recording": {"active": false, "generation": 2, "bag": null,
                "historical_bag": {"generation": 1, "historical": true}, "topics": ["/clock"]}
        })),
        ..Default::default()
    };
    assert!(state.can_start_simulation());
}

#[test]
fn restart_stays_disabled_without_confirmed_owned_stopped_execution() {
    let paused = WorkbenchState {
        owned: OwnedRun::Idle,
        world: World::Paused,
        scene: Some(
            json!({"programs_stopped": true, "world": {"state": "paused"},
            "recording": {"active": false}}),
        ),
        ..Default::default()
    };
    assert!(paused.can_start_simulation());
    let mut state = paused.clone();
    state.owned = OwnedRun::Running;
    assert!(!state.can_start_simulation());
    let mut state = paused.clone();
    state.show_history("prior-run");
    assert!(!state.can_start_simulation());
    for world in [
        World::Running,
        World::Starting,
        World::Pending(WorldOperation::Start),
    ] {
        let mut state = paused.clone();
        state.world = world.clone();
        assert!(!state.can_start_simulation(), "{world:?}");
    }
    for scene in [
        None,
        Some(json!({})),
        Some(
            json!({"programs_stopped": true, "world": {"state": "unknown"}, "recording": {"active": false}}),
        ),
        Some(
            json!({"programs_stopped": false, "world": {"state": "paused"}, "recording": {"active": false}}),
        ),
        Some(
            json!({"programs_stopped": true, "world": {"state": "paused"}, "recording": {"active": true}}),
        ),
        Some(
            json!({"programs_stopped": true, "recorder_stopped": true, "world": {"state": "paused"}}),
        ),
    ] {
        let mut state = paused.clone();
        state.scene = scene;
        assert!(!state.can_start_simulation(), "{:?}", state.scene);
    }
}

/// Start program is enabled again after Stop owned run beside a simulation
/// (spec #181 stories 9, 21): the world runs on with its recording and the
/// coordinator reports programs stopped after the notice. It stays disabled
/// while the program is live, while programs are not reported stopped, while
/// the world is pending, and with a past run selected.
#[test]
fn start_program_is_enabled_after_stop_owned_run_with_the_world_running() {
    use rosm_workbench::state::StartOperation;
    let stopped = WorkbenchState {
        owned: OwnedRun::Finished {
            kind: "run".into(),
            exit: None,
            stop_requested: true,
        },
        world: World::Running,
        scene: Some(
            json!({"programs_stopped": true, "world": {"state": "running"},
            "recording": {"active": true}}),
        ),
        build_ready: true,
        entrypoint: Some("/workspace/src/lab/lab/lab.py".into()),
        ..Default::default()
    };
    assert_eq!(stopped.start_program(), (StartOperation::Program, true));
    assert!(!stopped.can_start_simulation() && stopped.can_close_simulation());
    let mut paused = stopped.clone();
    paused.world = World::Paused;
    assert_eq!(paused.start_program(), (StartOperation::Program, true));
    let mut live = stopped.clone();
    live.owned = OwnedRun::Running;
    assert_eq!(live.start_program(), (StartOperation::Program, false));
    let mut running = stopped.clone();
    running.scene.as_mut().unwrap()["programs_stopped"] = json!(false);
    assert_eq!(running.start_program(), (StartOperation::Program, false));
    let mut pending = stopped.clone();
    pending.world = World::Pending(WorldOperation::Reset);
    assert_eq!(pending.start_program(), (StartOperation::Program, false));
    let mut historical = stopped.clone();
    historical.show_history("prior-run");
    assert_eq!(historical.start_program(), (StartOperation::Program, false));
}

// Pure transition tables. Each test asserts the next variant together with
// the display string so one state can never show two phrases.
mod owned_run_table {
    use rosm_workbench::state::{
        OWNED_OPERATION_ACTIVE, OwnedFailure, OwnedInput, OwnedRun, StopPhase,
    };

    fn finished() -> OwnedInput {
        OwnedInput::Finished {
            kind: "run".into(),
            exit: Some(0),
            stop_requested: false,
        }
    }
    fn active_states() -> [OwnedRun; 5] {
        [
            OwnedRun::Building,
            OwnedRun::Installing,
            OwnedRun::Starting,
            OwnedRun::Running,
            OwnedRun::Stopping(StopPhase::Graceful),
        ]
    }
    fn resting_states() -> [OwnedRun; 4] {
        [
            OwnedRun::Idle,
            OwnedRun::Finished {
                kind: "build".into(),
                exit: Some(0),
                stop_requested: false,
            },
            OwnedRun::Failed(OwnedFailure::CleanupRequested),
            OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
        ]
    }

    #[test]
    fn every_variant_displays_the_contract_string() {
        for (state, display) in [
            (OwnedRun::Idle, "No owned run"),
            (OwnedRun::Building, "Building workspace…"),
            (OwnedRun::Installing, "Installing packages…"),
            (OwnedRun::Starting, "Starting program…"),
            (OwnedRun::Running, "Owned program active"),
            (
                OwnedRun::Stopping(StopPhase::Graceful),
                "Stopping owned execution…",
            ),
            (
                OwnedRun::Stopping(StopPhase::Terminate),
                "Stopping owned execution… terminate sent",
            ),
            (
                OwnedRun::Stopping(StopPhase::Kill),
                "Stopping owned execution… kill sent",
            ),
            (
                OwnedRun::Finished {
                    kind: "build".into(),
                    exit: Some(0),
                    stop_requested: false,
                },
                "build exited 0",
            ),
            (
                OwnedRun::Finished {
                    kind: "run".into(),
                    exit: None,
                    stop_requested: false,
                },
                "run exited; status unknown",
            ),
            (
                OwnedRun::Failed(OwnedFailure::CleanupRequested),
                "Failed; owned cleanup requested",
            ),
            (
                OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
                "Failed; owned processes unresolved after kill",
            ),
        ] {
            assert_eq!(state.display(), display, "{state:?}");
        }
        assert_eq!(OwnedRun::default(), OwnedRun::Idle);
    }

    #[test]
    fn build_and_start_begin_from_resting_states_only() {
        for state in resting_states() {
            let next = state.clone().apply(OwnedInput::BuildRequested).unwrap();
            assert_eq!(next, OwnedRun::Building, "{state:?}");
            assert_eq!(next.display(), "Building workspace…");
            let next = state.clone().apply(OwnedInput::StartRequested).unwrap();
            assert_eq!(next, OwnedRun::Starting, "{state:?}");
            assert_eq!(next.display(), "Starting program…");
            // An install (#121) is an owned operation under the same rule.
            let next = state.clone().apply(OwnedInput::InstallRequested).unwrap();
            assert_eq!(next, OwnedRun::Installing, "{state:?}");
            assert_eq!(next.display(), "Installing packages…");
        }
        for state in active_states() {
            for input in [
                OwnedInput::BuildRequested,
                OwnedInput::StartRequested,
                OwnedInput::InstallRequested,
            ] {
                assert_eq!(
                    state.clone().apply(input),
                    Err(OWNED_OPERATION_ACTIVE),
                    "{state:?}"
                );
            }
        }
        assert_eq!(
            OWNED_OPERATION_ACTIVE,
            "An owned operation is already active"
        );
    }

    #[test]
    fn observation_distinguishes_pending_from_observed() {
        let next = OwnedRun::Starting.apply(OwnedInput::Observed).unwrap();
        assert_eq!(next, OwnedRun::Running);
        assert_eq!(next.display(), "Owned program active");
        assert_eq!(
            OwnedRun::Building.apply(OwnedInput::Observed).unwrap(),
            OwnedRun::Building
        );
        assert_eq!(
            OwnedRun::Running.apply(OwnedInput::Observed).unwrap(),
            OwnedRun::Running
        );
        // A quiet poll after Stop keeps the stop phase visible.
        let stopping = OwnedRun::Stopping(StopPhase::Terminate);
        assert_eq!(
            stopping.clone().apply(OwnedInput::Observed).unwrap(),
            stopping
        );
        for state in resting_states() {
            assert_eq!(state.clone().apply(OwnedInput::Observed), Ok(state));
        }
    }

    #[test]
    fn stop_escalates_through_three_phases_and_can_end_unresolved() {
        for state in [OwnedRun::Building, OwnedRun::Starting, OwnedRun::Running] {
            let next = state.clone().apply(OwnedInput::StopRequested).unwrap();
            assert_eq!(next, OwnedRun::Stopping(StopPhase::Graceful), "{state:?}");
            assert_eq!(next.display(), "Stopping owned execution…");
        }
        let graceful = OwnedRun::Stopping(StopPhase::Graceful);
        assert_eq!(
            graceful.clone().apply(OwnedInput::StopRequested).unwrap(),
            graceful
        );
        let terminate = graceful
            .apply(OwnedInput::Escalated(StopPhase::Terminate))
            .unwrap();
        assert_eq!(terminate, OwnedRun::Stopping(StopPhase::Terminate));
        assert_eq!(
            terminate.display(),
            "Stopping owned execution… terminate sent"
        );
        let kill = terminate
            .apply(OwnedInput::Escalated(StopPhase::Kill))
            .unwrap();
        assert_eq!(kill, OwnedRun::Stopping(StopPhase::Kill));
        assert_eq!(kill.display(), "Stopping owned execution… kill sent");
        // A repeated Stop press never rewinds the escalation.
        assert_eq!(kill.clone().apply(OwnedInput::StopRequested).unwrap(), kill);
        let unresolved = kill.apply(OwnedInput::Unresolved).unwrap();
        assert_eq!(
            unresolved,
            OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill)
        );
        assert_eq!(
            unresolved.display(),
            "Failed; owned processes unresolved after kill"
        );
        assert_eq!(unresolved.clone().apply(finished()), Ok(unresolved));
        assert_eq!(
            OwnedRun::Running.apply(OwnedInput::Escalated(StopPhase::Kill)),
            Ok(OwnedRun::Stopping(StopPhase::Kill))
        );
        for state in resting_states() {
            assert!(
                state.clone().apply(OwnedInput::StopRequested).is_err(),
                "{state:?}"
            );
            assert!(
                state
                    .clone()
                    .apply(OwnedInput::Escalated(StopPhase::Terminate))
                    .is_err(),
                "{state:?}"
            );
            assert!(
                state.clone().apply(OwnedInput::Unresolved).is_err(),
                "{state:?}"
            );
        }
        for state in [OwnedRun::Building, OwnedRun::Starting, OwnedRun::Running] {
            assert!(
                state.clone().apply(OwnedInput::Unresolved).is_err(),
                "{state:?}"
            );
        }
    }

    #[test]
    fn finishing_records_kind_and_exit_from_every_active_state() {
        for state in active_states() {
            let next = state
                .clone()
                .apply(OwnedInput::Finished {
                    kind: "build".into(),
                    exit: Some(1),
                    stop_requested: false,
                })
                .unwrap();
            assert_eq!(
                next,
                OwnedRun::Finished {
                    kind: "build".into(),
                    exit: Some(1),
                    stop_requested: false,
                },
                "{state:?}"
            );
            assert_eq!(next.display(), "build exited 1");
        }
        for state in [
            OwnedRun::Idle,
            OwnedRun::Finished {
                kind: "run".into(),
                exit: None,
                stop_requested: false,
            },
            OwnedRun::Failed(OwnedFailure::CleanupRequested),
        ] {
            assert!(state.clone().apply(finished()).is_err(), "{state:?}");
        }
    }

    #[test]
    fn a_connection_failure_fails_the_run_from_any_state() {
        for state in active_states().into_iter().chain(resting_states()) {
            let next = state.clone().apply(OwnedInput::ConnectionFailed).unwrap();
            assert_eq!(
                next,
                OwnedRun::Failed(OwnedFailure::CleanupRequested),
                "{state:?}"
            );
            assert_eq!(next.display(), "Failed; owned cleanup requested");
        }
    }
}

mod world_table {
    use rosm_workbench::state::{World, WorldInput, WorldOperation};

    fn completed(operation: WorldOperation, paused: bool) -> WorldInput {
        WorldInput::Completed {
            operation,
            paused,
            time_zero: false,
            generation_advanced: false,
        }
    }
    fn failed_reset(reason: &str) -> World {
        World::Failed {
            operation: WorldOperation::Reset,
            reason: reason.into(),
        }
    }
    fn live_states() -> [World; 5] {
        [
            World::Starting,
            World::Running,
            World::Paused,
            World::Pending(WorldOperation::Pause),
            failed_reset("earlier"),
        ]
    }
    fn terminal_states() -> [World; 3] {
        [World::NotConfigured, World::Invalidated, World::Stopped]
    }

    #[test]
    fn every_variant_displays_the_contract_string() {
        for (state, display) in [
            (World::NotConfigured, "No simulation"),
            (World::Starting, "Waiting for native world observations"),
            (World::Running, "running"),
            (World::Paused, "paused"),
            (
                World::Pending(WorldOperation::Pause),
                "pause requested; awaiting observed completion",
            ),
            (
                World::Pending(WorldOperation::Resume),
                "resume requested; awaiting observed completion",
            ),
            (
                World::Pending(WorldOperation::Reset),
                "reset requested; awaiting observed completion",
            ),
            (
                World::Pending(WorldOperation::Start),
                "start requested; awaiting observed completion",
            ),
            (World::Invalidated, "Invalidated"),
            (World::Stopped, "Simulation stopped"),
            (
                failed_reset("world not paused"),
                "reset failed: world not paused",
            ),
            (
                World::Failed {
                    operation: WorldOperation::Pause,
                    reason: "Failure: {}".into(),
                },
                "pause failed: Failure: {}",
            ),
        ] {
            assert_eq!(state.display(), display, "{state:?}");
        }
        assert_eq!(World::default(), World::NotConfigured);
        for (operation, name) in [
            (WorldOperation::Pause, "pause"),
            (WorldOperation::Resume, "resume"),
            (WorldOperation::Reset, "reset"),
            (WorldOperation::Start, "start"),
        ] {
            assert_eq!(operation.name(), name);
            assert_eq!(WorldOperation::from_name(name), Some(operation));
        }
        assert_eq!(WorldOperation::from_name("observe"), None);
    }

    #[test]
    fn configuring_a_simulation_waits_for_observations() {
        for state in terminal_states().into_iter().chain([failed_reset("old")]) {
            let next = state.clone().apply(WorldInput::Configured);
            assert_eq!(next, World::Starting, "{state:?}");
            assert_eq!(next.display(), "Waiting for native world observations");
        }
    }

    #[test]
    fn observations_set_running_or_paused_and_requests_become_pending() {
        for state in live_states() {
            // A pause stays requested until time is observed stopped (#146).
            let running = if state == World::Pending(WorldOperation::Pause) {
                state.clone()
            } else {
                World::Running
            };
            assert_eq!(
                state.clone().apply(WorldInput::Observed { paused: false }),
                running,
                "{state:?}"
            );
            assert_eq!(
                state.clone().apply(WorldInput::Observed { paused: true }),
                World::Paused,
                "{state:?}"
            );
            let next = state
                .clone()
                .apply(WorldInput::Requested(WorldOperation::Resume));
            assert_eq!(next, World::Pending(WorldOperation::Resume), "{state:?}");
            assert_eq!(
                next.display(),
                "resume requested; awaiting observed completion"
            );
        }
        for state in terminal_states() {
            for input in [
                WorldInput::Observed { paused: true },
                WorldInput::Requested(WorldOperation::Pause),
                completed(WorldOperation::Pause, true),
                WorldInput::Failed {
                    operation: WorldOperation::Pause,
                    reason: "late".into(),
                },
                WorldInput::Cleared { paused: true },
            ] {
                assert_eq!(state.clone().apply(input), state, "{state:?}");
            }
        }
    }

    #[test]
    fn pause_resume_and_start_complete_from_the_observed_flag() {
        for operation in [
            WorldOperation::Pause,
            WorldOperation::Resume,
            WorldOperation::Start,
        ] {
            let pending = World::Pending(operation);
            let next = pending.clone().apply(completed(operation, true));
            assert_eq!(next, World::Paused);
            assert_eq!(next.display(), "paused");
            let next = pending.apply(completed(operation, false));
            assert_eq!(next, World::Running);
            assert_eq!(next.display(), "running");
        }
    }

    #[test]
    fn a_reset_is_accepted_only_when_paused_at_time_zero_with_the_next_generation() {
        let pending = World::Pending(WorldOperation::Reset);
        let accepted = pending.clone().apply(WorldInput::Completed {
            operation: WorldOperation::Reset,
            paused: true,
            time_zero: true,
            generation_advanced: true,
        });
        assert_eq!(accepted, World::Paused);
        assert_eq!(accepted.display(), "paused");
        // A reset invalidates the old generation before it completes, so the
        // completion is judged from Invalidated and from every other state.
        for state in live_states().into_iter().chain(terminal_states()) {
            assert_eq!(
                state.clone().apply(WorldInput::Completed {
                    operation: WorldOperation::Reset,
                    paused: true,
                    time_zero: true,
                    generation_advanced: true,
                }),
                World::Paused,
                "{state:?}"
            );
            assert_eq!(
                state.clone().apply(WorldInput::Completed {
                    operation: WorldOperation::Reset,
                    paused: true,
                    time_zero: true,
                    generation_advanced: false,
                }),
                failed_reset("generation not advanced by one"),
                "{state:?}"
            );
        }
        for (paused, time_zero, generation_advanced, reason) in [
            (false, true, true, "world not paused"),
            (true, false, true, "simulation time not zero"),
            (true, true, false, "generation not advanced by one"),
            (
                false,
                false,
                false,
                "world not paused, simulation time not zero, generation not advanced by one",
            ),
        ] {
            let next = pending.clone().apply(WorldInput::Completed {
                operation: WorldOperation::Reset,
                paused,
                time_zero,
                generation_advanced,
            });
            assert_eq!(next, failed_reset(reason));
            assert_eq!(next.display(), format!("reset failed: {reason}"));
        }
    }

    #[test]
    fn a_failed_operation_keeps_its_reason_until_cleared_or_observed() {
        let failed = World::Pending(WorldOperation::Pause).apply(WorldInput::Failed {
            operation: WorldOperation::Pause,
            reason: "TimedOut: {}".into(),
        });
        assert_eq!(
            failed,
            World::Failed {
                operation: WorldOperation::Pause,
                reason: "TimedOut: {}".into()
            }
        );
        assert_eq!(failed.display(), "pause failed: TimedOut: {}");
        for state in live_states() {
            assert!(
                matches!(
                    state.clone().apply(WorldInput::Failed {
                        operation: WorldOperation::Start,
                        reason: "rejected".into(),
                    }),
                    World::Failed {
                        operation: WorldOperation::Start,
                        ..
                    }
                ),
                "{state:?}"
            );
        }
        assert_eq!(
            failed.clone().apply(WorldInput::Cleared { paused: true }),
            World::Paused
        );
        assert_eq!(
            failed.clone().apply(WorldInput::Cleared { paused: false }),
            World::Running
        );
        assert_eq!(
            failed.apply(WorldInput::Observed { paused: false }),
            World::Running
        );
        for state in [
            World::Starting,
            World::Running,
            World::Paused,
            World::Pending(WorldOperation::Reset),
        ] {
            assert_eq!(
                state.clone().apply(WorldInput::Cleared { paused: true }),
                state,
                "{state:?}"
            );
        }
    }

    #[test]
    fn invalidation_and_stop_end_every_live_state() {
        for state in live_states() {
            let next = state.clone().apply(WorldInput::Invalidated);
            assert_eq!(next, World::Invalidated, "{state:?}");
            assert_eq!(next.display(), "Invalidated");
            let next = state.clone().apply(WorldInput::Stopped);
            assert_eq!(next, World::Stopped, "{state:?}");
            assert_eq!(next.display(), "Simulation stopped");
        }
        assert_eq!(
            World::Invalidated.apply(WorldInput::Stopped),
            World::Stopped
        );
    }
}

mod guards {
    use rosm_workbench::state::{
        OwnedFailure, OwnedRun, StopPhase, WorkbenchState, World, WorldOperation,
    };
    use serde_json::json;

    fn resting_owned() -> [OwnedRun; 4] {
        [
            OwnedRun::Idle,
            OwnedRun::Finished {
                kind: "run".into(),
                exit: Some(0),
                stop_requested: false,
            },
            OwnedRun::Failed(OwnedFailure::CleanupRequested),
            OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
        ]
    }
    // No coordinator lease is held: nothing to stop and nothing held.
    fn resting_worlds() -> [World; 2] {
        [World::NotConfigured, World::Stopped]
    }
    // A failed operation leaves the lease alive, so it holds the controls too.
    // So does an invalidated generation: the coordinator is still running
    // between the reset's Invalidated event and its completion (#73).
    fn live_worlds() -> [World; 6] {
        [
            World::Starting,
            World::Running,
            World::Paused,
            World::Pending(WorldOperation::Pause),
            World::Invalidated,
            World::Failed {
                operation: WorldOperation::Reset,
                reason: "world not paused".into(),
            },
        ]
    }

    #[test]
    fn stop_and_busy_follow_the_owned_run_and_the_live_world() {
        let idle = WorkbenchState::default();
        assert!(!idle.can_stop());
        assert!(!idle.is_busy());
        for owned in [OwnedRun::Building, OwnedRun::Starting, OwnedRun::Running] {
            let state = WorkbenchState {
                owned: owned.clone(),
                ..Default::default()
            };
            assert!(state.can_stop(), "{owned:?}");
            assert!(state.is_busy(), "{owned:?}");
            let mut historical = state.clone();
            historical.show_history("earlier");
            assert!(!historical.can_stop());
            assert!(historical.is_busy());
        }
        for phase in [StopPhase::Graceful, StopPhase::Terminate, StopPhase::Kill] {
            let state = WorkbenchState {
                owned: OwnedRun::Stopping(phase),
                ..Default::default()
            };
            assert!(!state.can_stop(), "{phase:?}");
            assert!(state.is_busy(), "{phase:?}");
        }
        for owned in resting_owned() {
            let state = WorkbenchState {
                owned: owned.clone(),
                ..Default::default()
            };
            assert!(!state.can_stop(), "{owned:?}");
            assert!(!state.is_busy(), "{owned:?}");
        }
        for world in live_worlds() {
            let state = WorkbenchState {
                world: world.clone(),
                ..Default::default()
            };
            assert!(state.can_stop(), "{world:?}");
            assert!(state.is_busy(), "{world:?}");
        }
        for world in resting_worlds() {
            let state = WorkbenchState {
                world: world.clone(),
                ..Default::default()
            };
            assert!(!state.can_stop(), "{world:?}");
            assert!(!state.is_busy(), "{world:?}");
        }
    }

    /// An open simulation is no longer an owned operation for Build (#193,
    /// spec #181): the Build button and the entry point rows follow the
    /// owned run alone, while Stop, `is_busy` and Open simulation keep
    /// reading the live world.
    #[test]
    fn build_and_entry_point_rows_follow_the_owned_run_not_the_world() {
        use rosm_workspace::entry_points::{EntryPoint, EntryPointKind};
        let entry = EntryPoint {
            kind: EntryPointKind::ConsoleScript,
            name: "talker".into(),
            path: "/ws/src/demo/talker.py".into(),
            arguments: Vec::new(),
            unselectable: None,
            note: None,
        };
        for world in live_worlds() {
            let state = WorkbenchState {
                world: world.clone(),
                preview: Some(json!({})),
                ..Default::default()
            };
            assert!(state.can_build(), "{world:?}");
            assert!(state.can_select_entry_point(&entry), "{world:?}");
            assert!(state.is_busy(), "{world:?}");
        }
        for owned in [
            OwnedRun::Building,
            OwnedRun::Running,
            OwnedRun::Stopping(StopPhase::Kill),
        ] {
            let state = WorkbenchState {
                owned: owned.clone(),
                world: World::Running,
                preview: Some(json!({})),
                ..Default::default()
            };
            assert!(!state.can_build(), "{owned:?}");
            assert!(!state.can_select_entry_point(&entry), "{owned:?}");
        }
        assert!(
            !WorkbenchState::default().can_build(),
            "no preview, nothing to build"
        );
    }

    #[test]
    fn start_configured_run_needs_a_paused_world_and_a_resting_owned_run() {
        let scene = json!({"programs_stopped": true, "world": {"state": "paused"},
            "recording": {"active": false}});
        for owned in resting_owned() {
            let state = WorkbenchState {
                owned: owned.clone(),
                world: World::Paused,
                scene: Some(scene.clone()),
                ..Default::default()
            };
            assert!(state.can_start_simulation(), "{owned:?}");
        }
        for owned in [
            OwnedRun::Building,
            OwnedRun::Starting,
            OwnedRun::Running,
            OwnedRun::Stopping(StopPhase::Kill),
        ] {
            let state = WorkbenchState {
                owned: owned.clone(),
                world: World::Paused,
                scene: Some(scene.clone()),
                ..Default::default()
            };
            assert!(!state.can_start_simulation(), "{owned:?}");
        }
        for world in live_worlds().into_iter().chain(resting_worlds()) {
            if world == World::Paused {
                continue;
            }
            let state = WorkbenchState {
                world: world.clone(),
                scene: Some(scene.clone()),
                ..Default::default()
            };
            assert!(!state.can_start_simulation(), "{world:?}");
        }
    }
}

// Tones and status nodes. The UI reads both from these functions only.
mod tones {
    use rosm_workbench::state::{OwnedFailure, OwnedRun, StopPhase, Tone, World, WorldOperation};

    fn finished(exit: Option<i32>) -> OwnedRun {
        OwnedRun::Finished {
            kind: "run".into(),
            exit,
            stop_requested: false,
        }
    }

    #[test]
    fn every_owned_run_variant_has_the_tone_from_the_table() {
        for (state, tone) in [
            (OwnedRun::Idle, Tone::Muted),
            (OwnedRun::Building, Tone::Plain),
            (OwnedRun::Starting, Tone::Plain),
            (OwnedRun::Running, Tone::Plain),
            (OwnedRun::Stopping(StopPhase::Graceful), Tone::Plain),
            (OwnedRun::Stopping(StopPhase::Terminate), Tone::Amber),
            (OwnedRun::Stopping(StopPhase::Kill), Tone::Amber),
            (finished(Some(0)), Tone::Muted),
            (finished(Some(1)), Tone::Amber),
            (finished(Some(-1)), Tone::Amber),
            (finished(None), Tone::Amber),
            (
                OwnedRun::Finished {
                    kind: "run".into(),
                    exit: Some(-15),
                    stop_requested: true,
                },
                Tone::Muted,
            ),
            (
                OwnedRun::Failed(OwnedFailure::CleanupRequested),
                Tone::Coral,
            ),
            (
                OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
                Tone::Coral,
            ),
        ] {
            assert_eq!(state.tone(), tone, "{state:?}");
        }
    }

    #[test]
    fn every_world_variant_has_the_tone_from_the_table() {
        for (state, tone) in [
            (World::NotConfigured, Tone::Muted),
            (World::Starting, Tone::Plain),
            (World::Running, Tone::Plain),
            (World::Paused, Tone::Plain),
            (World::Pending(WorldOperation::Pause), Tone::Plain),
            (World::Pending(WorldOperation::Reset), Tone::Plain),
            (World::Invalidated, Tone::Amber),
            (World::Stopped, Tone::Muted),
            (
                World::Failed {
                    operation: WorldOperation::Reset,
                    reason: "world not paused".into(),
                },
                Tone::Coral,
            ),
        ] {
            assert_eq!(state.tone(), tone, "{state:?}");
        }
        for (tone, name) in [
            (Tone::Plain, "plain"),
            (Tone::Muted, "muted"),
            (Tone::Amber, "amber"),
            (Tone::Coral, "coral"),
        ] {
            assert_eq!(tone.name(), name);
        }
    }

    // The tone-to-token mapping (#83, #143): each tone is one semantic role
    // and no tone fills its surface.
    #[test]
    fn every_tone_resolves_to_its_token_names() {
        for (tone, text) in [
            (Tone::Plain, "state-settled"),
            (Tone::Muted, "state-idle"),
            (Tone::Amber, "state-waiting"),
            (Tone::Coral, "state-fault"),
        ] {
            assert_eq!(tone.tokens().text, text, "{tone:?}");
        }
    }
}

// The status nodes are the only source of the UI's status labels, so the
// accessible label is the lifecycle phrase by construction (#146).
mod status_nodes {
    use rosm_workbench::state::{
        OwnedFailure, OwnedInput, OwnedRun, StopPhase, Tone, WorkbenchState, World, WorldInput,
        WorldOperation,
    };

    fn sample_states() -> Vec<WorkbenchState> {
        let mut states = vec![WorkbenchState::default()];
        let building = OwnedRun::Idle.apply(OwnedInput::BuildRequested).unwrap();
        let starting = World::NotConfigured.apply(WorldInput::Configured);
        states.push(WorkbenchState {
            owned: building.clone(),
            world: starting.clone(),
            ..Default::default()
        });
        let kill = OwnedRun::Running
            .apply(OwnedInput::StopRequested)
            .unwrap()
            .apply(OwnedInput::Escalated(StopPhase::Kill))
            .unwrap();
        let pending = starting
            .apply(WorldInput::Observed { paused: true })
            .apply(WorldInput::Requested(WorldOperation::Reset));
        states.push(WorkbenchState {
            owned: kill.clone(),
            world: pending.clone(),
            ..Default::default()
        });
        let unresolved = kill.apply(OwnedInput::Unresolved).unwrap();
        let failed = pending.apply(WorldInput::Completed {
            operation: WorldOperation::Reset,
            paused: true,
            time_zero: false,
            generation_advanced: true,
        });
        states.push(WorkbenchState {
            owned: unresolved,
            world: failed,
            ..Default::default()
        });
        states.push(WorkbenchState {
            owned: OwnedRun::Finished {
                kind: "build".into(),
                exit: Some(2),
                stop_requested: false,
            },
            world: World::Invalidated,
            ..Default::default()
        });
        states.push(WorkbenchState {
            owned: OwnedRun::Failed(OwnedFailure::CleanupRequested),
            world: World::Stopped,
            ..Default::default()
        });
        states
    }

    #[test]
    fn status_nodes_carry_stable_ids_display_labels_and_tones() {
        for state in sample_states() {
            let [owned, world, _, _] = state.status_nodes();
            assert_eq!(owned.id, "owned-run-status");
            assert_eq!(owned, state.header_run_status());
            assert_eq!(world.id, "world-status");
            assert_eq!(world, state.simulation_phrase());
        }
        let [owned, world, _, _] = WorkbenchState::default().status_nodes();
        assert_eq!(owned.label, "No owned run active");
        assert_eq!(owned.tone, Tone::Muted);
        assert_eq!(world.label, "none");
        assert_eq!(world.tone, Tone::Muted);
        let failed = WorkbenchState {
            owned: OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
            world: World::Failed {
                operation: WorldOperation::Reset,
                reason: "simulation time not zero".into(),
            },
            ..Default::default()
        };
        let [owned, world, _, _] = failed.status_nodes();
        assert_eq!(owned.label, "Stop escalated, owned processes unresolved");
        assert_eq!(owned.tone, Tone::Coral);
        assert_eq!(world.label, "reset failed, original diagnostic kept");
        assert_eq!(world.tone, Tone::Coral);
    }
}

// The workbench development document holds the state tables. Every display
// string and tone comes from the code, so the tables cannot drift from it.
mod state_tables_document {
    use rosm_workbench::state::{OwnedFailure, OwnedRun, StopPhase, Tone, World, WorldOperation};

    fn document() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    /// Each row the tables must hold: the display string with the variable
    /// parts written as placeholders, and the tone name.
    fn expected_rows() -> Vec<(String, Tone)> {
        let fixed_owned = [
            OwnedRun::Idle,
            OwnedRun::Building,
            OwnedRun::Installing,
            OwnedRun::Starting,
            OwnedRun::Running,
            OwnedRun::Stopping(StopPhase::Graceful),
            OwnedRun::Stopping(StopPhase::Terminate),
            OwnedRun::Stopping(StopPhase::Kill),
            OwnedRun::Failed(OwnedFailure::CleanupRequested),
            OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
        ];
        let mut rows: Vec<(String, Tone)> = fixed_owned
            .iter()
            .map(|state| (state.display(), state.tone()))
            .collect();
        for (stop_requested, exit) in [
            (true, Some(-15)),
            (false, Some(0)),
            (false, Some(3)),
            (false, Some(-9)),
            (false, None),
        ] {
            let finished = OwnedRun::Finished {
                kind: "{kind}".into(),
                exit,
                stop_requested,
            };
            let display = finished
                .display()
                .replace("exited 3", "exited {code}")
                .replace("signal 9", "signal {number}");
            rows.push((display, finished.tone()));
        }
        let fixed_world = [
            World::NotConfigured,
            World::Starting,
            World::Running,
            World::Paused,
            World::Invalidated,
            World::Stopped,
        ];
        rows.extend(
            fixed_world
                .iter()
                .map(|state| (state.display(), state.tone())),
        );
        let operation = WorldOperation::Reset;
        let pending = World::Pending(operation);
        rows.push((
            pending.display().replace(operation.name(), "{operation}"),
            pending.tone(),
        ));
        let failed = World::Failed {
            operation,
            reason: "{reason}".into(),
        };
        rows.push((
            failed.display().replace(operation.name(), "{operation}"),
            failed.tone(),
        ));
        rows
    }

    #[test]
    fn every_display_string_and_tone_is_a_row_in_the_state_tables() {
        let document = document();
        let section = document
            .split("## Owned-run and world states")
            .nth(1)
            .expect("section \"Owned-run and world states\"");
        let rows = expected_rows();
        assert_eq!(rows.len(), 23, "{rows:?}");
        for (display, tone) in rows {
            let cell = format!("| {display} |");
            let row = section.lines().find(|line| {
                line.contains(&cell) && line.contains(&format!("| {} |", tone.name()))
            });
            assert!(
                row.is_some(),
                "no table row holds {display:?} with the tone {:?}",
                tone.name()
            );
        }
        for guard in [
            "`can_stop`",
            "`is_busy`",
            "`can_start_simulation`",
            "`can_build`",
            "`Stop the current run before opening a simulation`",
            "leaves the world paused with nothing started",
        ] {
            assert!(section.contains(guard), "the section names {guard}");
        }
        assert!(
            section.contains("interrupted or outcome unknown"),
            "history records keep their own status strings"
        );
    }
}

// The design record describes the terminal group in its Colors section. The
// token values themselves are checked against the token module in
// `tests/design_tokens.rs` (#143).
mod design_record_document {
    #[test]
    fn the_colors_section_names_the_terminal_group() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DESIGN.md");
        let record = std::fs::read_to_string(path).expect("DESIGN.md");
        for phrase in [
            "**Terminal:**",
            "`terminal-background`",
            "`terminal-text`",
            "`terminal-cursor`",
            "`terminal-selection`",
            "`ansi-0` to `ansi-15`",
        ] {
            assert!(record.contains(phrase), "DESIGN.md Colors names {phrase:?}");
        }
    }
}

// The tab row holds five peer views, and the capabilities table lives in one
// static list that the in-window modal renders and this test reads (#84, #145).
mod navigation_and_capabilities {
    use rosm_workbench::state::{CAPABILITIES, Tone, View, capability_tone};

    #[test]
    fn the_view_list_has_five_peer_views_in_order_and_none_is_capabilities() {
        assert_eq!(
            View::ALL,
            [
                View::Packages,
                View::Graph,
                View::Scene,
                View::Runs,
                View::Recordings,
            ]
        );
        assert_eq!(View::default(), View::Packages);
        let labels: Vec<_> = View::ALL.iter().map(|view| view.label()).collect();
        assert_eq!(labels, ["Packages", "Graph", "Scene", "Runs", "Recordings"]);
        assert!(!labels.contains(&"Capabilities"));
    }

    #[test]
    fn the_capabilities_list_holds_the_eleven_rows_with_a_status_word_and_notes() {
        let expected = [
            (
                "Workspace build and Python launch",
                "supported",
                "Selected pinned runtime; explicit build and owned process supervision",
            ),
            (
                "Graph and message preview",
                "supported",
                "Native observer; known generated message support and bounded previews",
            ),
            (
                "External nodes",
                "supported",
                "Observe without authority to stop their processes",
            ),
            (
                "Simulation",
                "supported",
                "Explicit Harmonic configuration; native scene and observed world control",
            ),
            (
                "Typed ROS-Harmonic bridge",
                "partial",
                "Explicit Clock, Pose, IMU, Odometry, TF, JointState, CameraInfo, NavSatFix and Gazebo → ROS Int32 mappings; body-frame Twist and TwistStamped, Int32 and String commands; LaserScan, Image and PointCloud2 through the bulk ring",
            ),
            (
                "Parameters in the UI",
                "supported",
                "Get and set through the node's parameter services with endpoint identity",
            ),
            (
                "Services and actions in the UI",
                "partial",
                "Available through the Terminal tab with rosm2. No typed caller in this increment.",
            ),
            (
                "Managed lifecycle in the UI",
                "supported",
                "Discover state and transitions, request a transition and observe its result",
            ),
            (
                "Independent Ubuntu LAN",
                "partial",
                "Awaiting separate-host qualification",
            ),
            (
                "Scientific fidelity and performance",
                "partial",
                "Not qualified; reference calibration and release measurements remain",
            ),
            (
                "Developer ID and hosted CI",
                "deferred",
                "Deferred; current development uses source builds and local checks",
            ),
        ];
        assert_eq!(CAPABILITIES, expected);
    }

    // The modal draws `partial` and `viewer planned` in amber, `deferred`
    // muted and `supported` in the text colour (#145).
    #[test]
    fn a_capability_status_word_has_one_tone() {
        assert_eq!(capability_tone("supported"), Tone::Plain);
        assert_eq!(capability_tone("partial"), Tone::Amber);
        assert_eq!(capability_tone("viewer planned"), Tone::Amber);
        assert_eq!(capability_tone("deferred"), Tone::Muted);
        for (_, status, _) in CAPABILITIES {
            assert!(
                ["supported", "partial", "viewer planned", "deferred"].contains(&status),
                "{status:?} is a status word"
            );
        }
    }

    // The services and actions row changed with the Terminal tab (#99); the
    // Capabilities section of the development document quotes the row.
    #[test]
    fn the_services_and_actions_row_is_quoted_in_the_document() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document = std::fs::read_to_string(&path).unwrap();
        let (_, rest) = document
            .split_once("## Peer views and the Supported capabilities modal")
            .expect("a Capabilities section");
        let section = rest.split("\n## ").next().unwrap();
        let (name, _, notes) = CAPABILITIES
            .iter()
            .find(|(name, _, _)| *name == "Services and actions in the UI")
            .expect("the services and actions row");
        for text in [name, notes] {
            assert!(section.contains(text), "the section quotes {text:?}");
        }
    }
}

// One in-window modal at a time. Opening it records the control that had
// focus; closing it by Close or Escape hands that control back (#145).
mod modal {
    use rosm_workbench::state::{Modal, ModalState};

    #[test]
    fn closing_the_modal_returns_focus_to_the_control_that_opened_it() {
        let mut modal = ModalState::default();
        assert_eq!(modal.open_modal(), None);
        modal.open(Modal::Capabilities, Some("build".into()));
        assert_eq!(modal.open_modal(), Some(Modal::Capabilities));
        assert_eq!(modal.close(), Some(Some("build".into())));
        assert_eq!(modal.open_modal(), None);
    }

    #[test]
    fn escape_closes_the_modal_and_other_keys_do_not() {
        let mut modal = ModalState::default();
        modal.open(Modal::Capabilities, Some("output-tab-terminal".into()));
        assert_eq!(modal.key("tab"), None);
        assert_eq!(modal.open_modal(), Some(Modal::Capabilities));
        assert_eq!(
            modal.key("escape"),
            Some(Some("output-tab-terminal".into()))
        );
        assert_eq!(modal.open_modal(), None);
        assert_eq!(modal.key("escape"), None, "no modal, nothing to close");
    }

    // Opened from the menu bar no control in the window had focus, so close
    // returns focus to the window itself.
    #[test]
    fn a_modal_opened_with_no_focused_control_returns_no_opener() {
        let mut modal = ModalState::default();
        modal.open(Modal::Capabilities, None);
        assert_eq!(modal.close(), Some(None));
    }

    // A second open request keeps the first opener, so focus goes back to
    // the control the user started from.
    #[test]
    fn opening_the_open_modal_again_keeps_the_first_opener() {
        let mut modal = ModalState::default();
        modal.open(Modal::Capabilities, Some("build".into()));
        modal.open(Modal::Capabilities, Some("modal-close".into()));
        assert_eq!(modal.close(), Some(Some("build".into())));
    }
}

// The layout holds which regions are collapsed, and the Scene viewport size is
// one pure function of the window size, the thresholds and the layout (#85).
mod layout {
    use rosm_workbench::layout::{
        Layout, OUTPUT_HEADER_HEIGHT, Splitter, Thresholds, banner_line, first_sentence,
        inline_diagnostics, journal_path, letterbox, pane_widths, region_sizes,
        scene_viewport_size,
    };
    use rosm_workbench::state::{StatusNode, Tone, View};

    const T: Thresholds = Thresholds::DEFAULT;

    fn collapsed(inspector: bool, run_output: bool) -> Layout {
        let mut layout = Layout::default();
        if inspector {
            layout.toggle_inspector();
        }
        if run_output {
            layout.toggle_run_output();
        }
        layout
    }

    #[test]
    fn the_default_layout_shows_both_regions() {
        let layout = Layout::default();
        assert!(!layout.inspector_collapsed);
        assert!(!layout.run_output_collapsed);
        assert_eq!(layout.inspector_button_label(), "Hide Inspector");
        assert_eq!(layout.run_output_button_label(), "Hide run output");
        assert_eq!(layout.inspector_menu_label(), "Hide Inspector");
        assert_eq!(layout.run_output_menu_label(), "Hide Run Output");
    }

    #[test]
    fn one_toggle_collapses_one_region_and_a_second_toggle_restores_it() {
        let mut layout = Layout::default();
        layout.toggle_inspector();
        assert!(layout.inspector_collapsed);
        assert!(!layout.run_output_collapsed);
        assert_eq!(layout.inspector_button_label(), "Show Inspector");
        assert_eq!(layout.inspector_menu_label(), "Show Inspector");
        assert_eq!(layout.run_output_button_label(), "Hide run output");
        layout.toggle_inspector();
        assert_eq!(layout, Layout::default());

        layout.toggle_run_output();
        assert!(!layout.inspector_collapsed);
        assert!(layout.run_output_collapsed);
        assert_eq!(layout.run_output_button_label(), "Show run output");
        assert_eq!(layout.run_output_menu_label(), "Show Run Output");
        assert_eq!(layout.inspector_button_label(), "Hide Inspector");
        layout.toggle_run_output();
        assert_eq!(layout, Layout::default());
    }

    #[test]
    fn the_layout_round_trips_through_json_and_missing_fields_mean_shown() {
        let layout = collapsed(true, false);
        let json = serde_json::to_string(&layout).unwrap();
        assert_eq!(serde_json::from_str::<Layout>(&json).unwrap(), layout);
        assert_eq!(
            serde_json::from_str::<Layout>("{}").unwrap(),
            Layout::default()
        );
    }

    const W: (f32, f32) = (1440., 900.);

    /// Each splitter stays within the limits of spec #349, and a
    /// double-click sets the drawn size again (#351).
    #[test]
    fn a_drag_stays_within_the_limits_and_a_reset_sets_the_drawn_size() {
        let mut layout = Layout::default();
        let at = |layout: Layout| region_sizes(W.0, W.1, T, layout);
        for (x, width) in [(0., 180.), (300., 300.), (2000., 480.)] {
            layout.drag(Splitter::Sidebar, (x, 0.), W);
            assert_eq!(at(layout).sidebar, width);
        }
        for (x, width) in [(1400., 240.), (1040., 400.), (0., 560.)] {
            layout.drag(Splitter::Inspector, (x, 0.), W);
            assert_eq!(at(layout).inspector, width);
        }
        // 120 px to 60 % of the 900 px window.
        for (y, height) in [(890., 120.), (600., 300.), (0., 540.)] {
            layout.drag(Splitter::Output, (0., y), W);
            assert_eq!(at(layout).output, height);
        }
        // A dragged pane keeps its limit when the window gets shorter.
        assert_eq!(region_sizes(1440., 620., T, layout).output, 372.);
        for splitter in [Splitter::Sidebar, Splitter::Inspector, Splitter::Output] {
            layout.reset(splitter);
        }
        assert_eq!(layout, Layout::default());
    }

    /// A narrow window shrinks the inspector, then the sidebar, so the
    /// centre keeps a pane's minimum, two with a split; a drag stops there
    /// too (#349).
    #[test]
    fn the_centre_keeps_its_pane_minimum_in_a_narrow_window() {
        let mut layout = Layout::default();
        layout.drag(Splitter::Sidebar, (480., 0.), W);
        layout.drag(Splitter::Inspector, (880., 0.), W);
        let sizes = region_sizes(1000., 900., T, layout);
        assert_eq!(
            (sizes.sidebar, sizes.inspector, sizes.center_width),
            (440., 240., 320.)
        );
        layout.toggle_split(View::Scene);
        let sizes = region_sizes(1400., 900., T, layout);
        assert_eq!(
            (sizes.sidebar, sizes.inspector, sizes.center_width),
            (480., 280., 640.)
        );
        // Beside a 240 px inspector a 1000 px window has no room: the
        // sidebar stays at its minimum.
        layout.drag(Splitter::Sidebar, (470., 0.), (1000., 900.));
        assert_eq!(layout.sidebar_width, 180.);
        layout.drag(Splitter::Sidebar, (480., 0.), (1400., 900.));
        layout.drag(Splitter::Inspector, (0., 0.), (1400., 900.));
        assert_eq!(layout.inspector_width, 280.);
        assert_eq!(region_sizes(1400., 900., T, layout).center_width, 640.);
    }

    /// A collapsed sidebar leaves no gap: the center takes its width (#351).
    #[test]
    fn a_collapsed_sidebar_gives_the_center_its_width() {
        let mut layout = Layout::default();
        layout.toggle_sidebar();
        assert_eq!(layout.sidebar_menu_label(), "Show Sidebar");
        let sizes = region_sizes(W.0, W.1, T, layout);
        assert_eq!((sizes.sidebar, sizes.center_width), (0., 1128.));
        layout.toggle_sidebar();
        assert_eq!(layout, Layout::default());
        assert_eq!(layout.sidebar_menu_label(), "Hide Sidebar");
    }

    /// The split is optional: one pane by default; the second opens on
    /// Graph beside Scene and on Scene beside any other view (#351).
    #[test]
    fn the_split_opens_on_the_other_of_scene_and_graph_and_closes() {
        let mut layout = Layout::default();
        assert_eq!(layout.split, None);
        assert_eq!(layout.split_menu_label(), "Split Right");
        assert_eq!(region_sizes(W.0, W.1, T, layout).panes, (880., 0.));
        layout.toggle_split(View::Scene);
        assert_eq!(layout.split, Some(View::Graph));
        assert_eq!(layout.split_menu_label(), "Close Split");
        assert_eq!(region_sizes(W.0, W.1, T, layout).panes, (440., 440.));
        layout.toggle_split(View::Scene);
        assert_eq!(layout, Layout::default());
        for first in [View::Packages, View::Graph, View::Runs, View::Recordings] {
            let mut layout = Layout::default();
            layout.toggle_split(first);
            assert_eq!(layout.split, Some(View::Scene), "{first:?}");
        }
    }

    /// One view shows in one pane only: selecting the other pane's view in
    /// either pane swaps the two views (#351).
    #[test]
    fn selecting_the_other_panes_view_swaps_the_two() {
        let mut layout = Layout::default();
        layout.toggle_split(View::Scene);
        // In the second pane: a free view, then the first pane's view.
        assert_eq!(layout.select_in_split(View::Scene, View::Runs), None);
        assert_eq!(layout.split, Some(View::Runs));
        assert_eq!(
            layout.select_in_split(View::Scene, View::Scene),
            Some(View::Runs)
        );
        assert_eq!(layout.split, Some(View::Scene));
        // In the first pane: the published view moved to the second's.
        assert!(layout.follow_first(View::Runs, View::Scene));
        assert_eq!(layout.split, Some(View::Runs));
        assert!(!layout.follow_first(View::Scene, View::Graph));
        assert_eq!(layout.split, Some(View::Runs));
        // One pane: nothing to select or swap.
        let mut one = Layout::default();
        assert_eq!(one.select_in_split(View::Scene, View::Scene), None);
        assert!(!one.follow_first(View::Scene, View::Graph));
        assert_eq!(one, Layout::default());
    }

    /// Cmd-1 to Cmd-5 select the five views in tab order; other keys
    /// select none. In a focused second pane the key follows the tabs' swap
    /// rule (#355).
    #[test]
    fn cmd_one_to_five_select_the_views_in_tab_order() {
        let keys = ["1", "2", "3", "4", "5"].map(View::from_key);
        assert_eq!(keys, View::ALL.map(Some));
        for key in ["0", "6", "b", "", "-1"] {
            assert_eq!(View::from_key(key), None, "{key:?}");
        }
        // Cmd-3 in the second pane while the first shows Scene: they swap.
        let mut layout = Layout::default();
        layout.toggle_split(View::Scene);
        let scene = View::from_key("3").unwrap();
        assert_eq!(
            layout.select_in_split(View::Scene, scene),
            Some(View::Graph)
        );
        assert_eq!(layout.split, Some(View::Scene));
    }

    /// The Keyboard shortcuts search matches the area, the keys or the
    /// action, ignoring case, and drops the areas with no match (#355).
    #[test]
    fn the_shortcut_search_filters_rows_and_drops_empty_areas() {
        use rosm_workbench::state::{SHORTCUTS, shortcuts_matching};
        let all = shortcuts_matching("  ");
        assert_eq!(all.len(), SHORTCUTS.len());
        let areas: Vec<_> = all.iter().map(|(area, _)| *area).collect();
        for area in ["Run", "Layout", "Views", "Scene camera", "Terminal"] {
            assert!(areas.contains(&area), "{area}");
        }
        // The new layout and camera keys are listed.
        let rows: Vec<_> = all.iter().flat_map(|(_, rows)| rows.clone()).collect();
        for keys in [
            "Cmd-0",
            "Cmd-\\",
            "Cmd-1",
            "Cmd-5",
            "Shift-arrows",
            "+ or -",
            "Cmd-Option-I",
            "Cmd-Option-O",
        ] {
            assert!(rows.iter().any(|(k, _)| *k == keys), "{keys}");
        }
        // An action word, in any case.
        assert_eq!(
            shortcuts_matching("ZOOM"),
            vec![("Scene camera", vec![("+ or -", "Zoom in or out")])]
        );
        // An area name keeps its whole area.
        let terminal = shortcuts_matching("terminal");
        assert_eq!(terminal.len(), 1);
        assert_eq!(terminal[0].1.len(), 2);
        // A key.
        assert!(
            shortcuts_matching("cmd-option-i")
                .iter()
                .all(|(area, _)| *area == "Layout")
        );
        assert!(shortcuts_matching("no such shortcut").is_empty());
    }

    /// Each pane is at least 320 px; a double-click sets 50/50 (#351).
    #[test]
    fn each_pane_keeps_320_and_a_reset_sets_half() {
        let mut layout = Layout::default();
        layout.toggle_split(View::Scene);
        for (x, first) in [(0., 320.), (600., 352.), (1440., 560.)] {
            layout.drag(Splitter::Panes, (x, 0.), W);
            let sizes = region_sizes(W.0, W.1, T, layout);
            assert_eq!(sizes.panes, (first, 880. - first), "x {x}");
        }
        layout.reset(Splitter::Panes);
        assert_eq!(layout.split_ratio, 0.5);
        // A center too narrow for two minimums splits in half, never panics.
        assert_eq!(pane_widths(500., 0.9), (250., 250.));
        assert_eq!(pane_widths(0., 0.), (0., 0.));
    }

    /// The v2 open sizes (#144, spec #142): header 40, launch bar 44,
    /// sidebar 248, inspector 312, view strip 36, bottom pane 200.
    #[test]
    fn the_regions_take_the_v2_sizes_at_both_reference_windows() {
        for (width, height) in [(1440., 900.), (1280., 800.)] {
            let sizes = region_sizes(width, height, T, Layout::default());
            assert_eq!(
                (
                    sizes.header,
                    sizes.launch_bar,
                    sizes.sidebar,
                    sizes.inspector,
                    sizes.view_strip,
                    sizes.output
                ),
                (40., 44., 248., 312., 36., 200.),
                "{width}x{height}"
            );
        }
        let wide = region_sizes(1440., 900., T, Layout::default());
        assert_eq!((wide.center_width, wide.center_view), (880., 580.));
        let laptop = region_sizes(1280., 800., T, Layout::default());
        assert_eq!((laptop.center_width, laptop.center_view), (720., 480.));
    }

    /// No region overlaps another: the columns fill the window width and the
    /// rows fill its height, so the center view ends at the bottom pane's top
    /// edge exactly (#144).
    #[test]
    fn the_center_view_ends_at_the_bottom_pane_and_nothing_overlaps() {
        for layout in [
            Layout::default(),
            collapsed(true, false),
            collapsed(false, true),
            collapsed(true, true),
        ] {
            for (width, height) in [(1440., 900.), (1280., 800.), (1920., 1200.)] {
                let s = region_sizes(width, height, T, layout);
                assert!(s.center_view > 0. && s.center_width > 0., "{layout:?}");
                assert_eq!(s.sidebar + s.center_width + s.inspector, width);
                let center_bottom = s.header + s.launch_bar + s.view_strip + s.center_view;
                assert_eq!(
                    center_bottom,
                    height - s.output,
                    "{layout:?} {width}x{height}"
                );
            }
        }
    }

    #[test]
    fn collapse_frees_the_space_and_an_open_bottom_pane_keeps_120() {
        let inspector = region_sizes(1440., 900., T, collapsed(true, false));
        assert_eq!((inspector.inspector, inspector.center_width), (0., 1192.));
        // A collapsed bottom pane keeps only its 34 px tab strip.
        let output = region_sizes(1440., 900., T, collapsed(false, true));
        assert_eq!(output.output, OUTPUT_HEADER_HEIGHT);
        assert_eq!(OUTPUT_HEADER_HEIGHT, 34.);
        assert_eq!(output.center_view, 746.);
        // A short window gives the open bottom pane its minimum, never less.
        for height in [620., 700., 799.] {
            assert_eq!(
                region_sizes(1280., height, T, Layout::default()).output,
                120.
            );
        }
    }

    /// The v2 Scene view is the viewport: it fills the center view (#152).
    #[test]
    fn the_viewport_fills_the_center_view_with_both_regions_shown() {
        let shown = Layout::default();
        assert_eq!(scene_viewport_size(1440., 900., T, shown), (880., 580.));
        assert_eq!(scene_viewport_size(1280., 800., T, shown), (720., 480.));
    }

    #[test]
    fn a_collapsed_inspector_gives_the_viewport_its_width() {
        let layout = collapsed(true, false);
        assert_eq!(region_sizes(1440., 900., T, layout).inspector, 0.);
        assert_eq!(scene_viewport_size(1440., 900., T, layout), (1192., 580.));
        assert_eq!(scene_viewport_size(1280., 800., T, layout), (1032., 480.));
    }

    /// The frame is scaled to fit and centred; the rest is the deep ground
    /// (#152). A wide frame leaves bands above and below, a square one bands
    /// at the sides.
    #[test]
    fn the_frame_letterboxes_at_both_window_sizes() {
        let wide = letterbox(
            scene_viewport_size(1440., 900., T, Layout::default()),
            (1920., 1080.),
        );
        assert_eq!(wide, (0., 42.5, 880., 495.));
        let square = letterbox(
            scene_viewport_size(1280., 800., T, Layout::default()),
            (640., 640.),
        );
        assert_eq!(square, (120., 0., 480., 480.));
        // A frame of the viewport's own size fills it.
        assert_eq!(letterbox((720., 480.), (720., 480.)), (0., 0., 720., 480.));
    }

    /// A settings fault is held by the window, so it is shown next to the
    /// published diagnostic and survives every state revision until the next
    /// successful settings read or write (#85). Each banner line is an amber
    /// static text node with a stable id, so a screen reader reads it (#107).
    #[test]
    fn the_settings_diagnostic_is_shown_with_the_published_one() {
        let node = |id, label: &str| StatusNode {
            id,
            label: label.to_owned(),
            tone: Tone::Amber,
        };
        assert_eq!(inline_diagnostics(None, None, None), vec![]);
        assert_eq!(
            inline_diagnostics(Some("Worker connection failed"), None, None),
            vec![node("banner", "Worker connection failed")]
        );
        assert_eq!(
            inline_diagnostics(None, None, Some("Cannot read application settings: denied")),
            vec![node(
                "settings-banner",
                "Cannot read application settings: denied"
            )]
        );
        assert_eq!(
            inline_diagnostics(
                Some("Worker connection failed"),
                Some("Typed bridge fault: deadline"),
                Some("Cannot write application settings: denied")
            ),
            vec![
                node("banner", "Worker connection failed"),
                node("bridge-banner", "Typed bridge fault: deadline"),
                node(
                    "settings-banner",
                    "Cannot write application settings: denied"
                ),
            ]
        );
    }

    /// A fault banner is one line (#353): the first sentence of the live
    /// deadline fault, and its journal for Open journal.
    #[test]
    fn a_fault_banner_shows_the_first_sentence_and_finds_the_journal() {
        let fault = "Typed bridge fault: ROS adapter: bridge_ros exchange did not complete \
            in its 2000 ms deadline (no answer after 2005 ms). The machine is possibly \
            overloaded: stop other work or record fewer topics. observed completion deadline \
            exceeded; state is unknown (request 13016, journal /tmp/run/supervisor.jsonl)";
        assert_eq!(
            first_sentence(fault),
            "Typed bridge fault: ROS adapter: bridge_ros exchange did not complete \
            in its 2000 ms deadline (no answer after 2005 ms)."
        );
        assert_eq!(journal_path(fault), Some("/tmp/run/supervisor.jsonl"));
        assert_eq!(
            first_sentence("Worker connection failed"),
            "Worker connection failed"
        );
        assert_eq!(journal_path("Worker connection failed"), None);
        assert_eq!(journal_path("x (request ?, journal ?)"), None);
    }

    /// A raw JSON error reads as its error string (#349).
    #[test]
    fn a_json_error_banner_shows_the_error_string() {
        assert_eq!(
            banner_line(
                r#"scene camera failed: {"error":"unsupported camera command"} (request 4)"#
            ),
            "scene camera failed: unsupported camera command"
        );
        assert_eq!(banner_line("x: {not json"), "x: {not json");
        assert_eq!(
            banner_line("Worker connection failed"),
            "Worker connection failed"
        );
    }

    /// The Layout section names the banner nodes, so the document and the
    /// accessibility tree cannot drift (#107).
    #[test]
    fn the_document_names_the_banner_nodes() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let (_, rest) = document.split_once("## Layout").expect("a Layout section");
        let section = rest.split("\n## ").next().unwrap();
        for phrase in [
            "`banner`",
            "`bridge-banner`",
            "`settings-banner`",
            "`inline_diagnostics`",
        ] {
            assert!(
                section.contains(phrase),
                "the Layout section names {phrase}"
            );
        }
    }

    #[test]
    fn a_collapsed_run_output_gives_the_viewport_the_log_list_height() {
        let layout = collapsed(false, true);
        // A short window: the open bottom pane would take its 120 minimum.
        let (width, height) = scene_viewport_size(1280., 700., T, layout);
        assert_eq!(width, 720.);
        assert_eq!(height, 460. + (120. - OUTPUT_HEADER_HEIGHT));
        assert_eq!(scene_viewport_size(1440., 900., T, layout), (880., 746.));
    }

    #[test]
    fn the_viewport_is_the_center_view_at_every_size() {
        for layout in [
            Layout::default(),
            collapsed(true, false),
            collapsed(false, true),
            collapsed(true, true),
        ] {
            for (window_width, window_height) in [
                (1., 1.),
                (300., 400.),
                (820., 620.),
                (1380., 900.),
                (5000., 4000.),
            ] {
                let sizes = region_sizes(window_width, window_height, T, layout);
                assert_eq!(
                    scene_viewport_size(window_width, window_height, T, layout),
                    (sizes.center_width, sizes.center_view),
                    "{layout:?} at {window_width}x{window_height}"
                );
            }
        }
    }

    // The development document records the shortcuts and the button labels, so
    // the handoff revision draws the same words the code paints.
    #[test]
    fn the_development_document_records_the_toggles() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let shown = Layout::default();
        let hidden = collapsed(true, true);
        for phrase in [
            "Cmd-Option-I",
            "Cmd-Option-O",
            shown.inspector_button_label(),
            hidden.inspector_button_label(),
            shown.run_output_button_label(),
            hidden.run_output_button_label(),
            shown.inspector_menu_label(),
            hidden.inspector_menu_label(),
            shown.run_output_menu_label(),
            hidden.run_output_menu_label(),
            "always available",
        ] {
            assert!(document.contains(phrase), "the document names {phrase:?}");
        }
    }
}

// The run record strings are a contract between the view, the dialog and the
// development document (#80). The document names every string the module
// defines, so the design and the code cannot drift.
mod run_record_document {
    use rosm_workbench::backend::{
        CONSOLE_PREVIEW_NOTE, NO_MANIFEST_BESIDE_SELECTION, RUNTIME_CHANGED,
    };
    use rosm_workbench::console::PIXI_NOT_FOUND;
    use rosm_workbench::console::{CONSOLE_INDEX_FILE, CONSOLE_LOG_FILE};
    use rosm_workbench::run_record::{
        BUILD_RECORD_IN_USE, COMPRESSION_MARK, CONSOLE_KIND, DELETE_ACTION, DELETE_CANCEL,
        DELETE_CONFIRM, DELETE_TITLE, LIVE_RUN_CANNOT_BE_DELETED, RECORD_BEING_COMPRESSED,
        SIZE_UNKNOWN, delete_dialog, record_path, run_row,
    };
    use rosm_workbench::state::WorkbenchState;
    use rosm_workspace::{INSTALL_KIND, LAUNCH_KIND, NO_CONTEXT};
    use serde_json::json;

    fn section() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        document
            .split("## Run records")
            .nth(1)
            .expect("section \"Run records\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn the_development_document_records_every_run_record_string() {
        let section = section();
        let dialog = delete_dialog(&json!({"id":"{id}","size_bytes":null}));
        let refusal = record_path(std::path::Path::new("/runs"), "..").unwrap_err();
        for phrase in [
            DELETE_ACTION,
            DELETE_TITLE,
            DELETE_CANCEL,
            DELETE_CONFIRM,
            LIVE_RUN_CANNOT_BE_DELETED,
            BUILD_RECORD_IN_USE,
            RECORD_BEING_COMPRESSED,
            SIZE_UNKNOWN,
            COMPRESSION_MARK,
            "Bags inside this record are deleted: {names}",
            "Bags referenced outside this record stay in place: {names}",
            "Delete run record failed: {error}",
            "zstd",
            "MCAP",
            "`zstd` 0.14.3",
            "`mcap` 0.26.0",
            "ADR 0003",
            "| Arguments: {argv} |",
            "| No arguments |",
            "`public_arguments`",
            "`arguments_line`",
            "`join_arguments`",
            // A console record (#101): its row, its files and its preview.
            "`{id}, console, {status}, {size}`",
            CONSOLE_KIND,
            CONSOLE_LOG_FILE,
            CONSOLE_INDEX_FILE,
            CONSOLE_PREVIEW_NOTE,
            "`strip_escapes`",
            // The record kinds table and the install record (#121).
            "| Kind |",
            "| build |",
            "| run |",
            "| simulation |",
            // A helper of the simulation is a process of its record (#201).
            "`coordinator/processes/{name}-g{generation}/`",
            "`process_exits`",
            "| console |",
            &format!("| {INSTALL_KIND} |"),
            &format!("| {LAUNCH_KIND} |"),
            "`manifest`",
            "`installing`",
            PIXI_NOT_FOUND,
            NO_MANIFEST_BESIDE_SELECTION,
            RUNTIME_CHANGED,
            // An install runs with no ROS context (#140).
            NO_CONTEXT,
            "`rosm_workspace::start_install`",
            "Install evidence: {path}",
            // The listing cap and its line (audit 14).
            &format!(
                "`LISTED_RECORDS` ({})",
                rosm_workbench::state::LISTED_RECORDS
            ),
            "`{count} older records not listed`",
        ] {
            assert!(
                section.contains(phrase),
                "the Run records section names {phrase:?}"
            );
        }
        assert_eq!(
            rosm_workbench::views::older_records(3),
            "3 older records not listed"
        );
        assert_eq!(
            run_row(
                &json!({"id":"console-1","kind":CONSOLE_KIND,"status":"exited 0","size_bytes":1024})
            ),
            "console-1, console, exited 0, 1.0 KB"
        );
        // The line and the placeholder of the field use the same words (#90).
        assert_eq!(
            rosm_workbench::run_record::arguments_line(&[]),
            rosm_workbench::state::NO_ARGUMENTS
        );
        for line in dialog.body.lines() {
            let (prefix, _) = line.split_once(':').unwrap_or((line, ""));
            assert!(section.contains(prefix), "the section names {prefix:?}");
        }
        assert_eq!(
            refusal,
            "Run record \"..\" is not a folder directly inside the runs directory"
        );
        assert!(section.contains("is not a folder directly inside the runs directory"));
        assert_eq!(
            run_row(&json!({"id":"run-1","status":"stopped","size_bytes":2048})),
            "run-1, stopped, 2.0 KB"
        );
        assert!(section.contains("`{id}, {status}, {size}`"));
    }

    /// One status vocabulary for every finished run (#111, #136): a stop the
    /// owner asked for, an exit with its real code, or a signal.
    #[test]
    fn a_finished_run_reads_stopped_exited_or_ended_by_signal() {
        use rosm_workbench::run_record::finished_status;
        assert_eq!(finished_status(true, Some(-15)), "stopped");
        assert_eq!(finished_status(true, None), "stopped");
        assert_eq!(finished_status(false, Some(0)), "exited 0");
        assert_eq!(finished_status(false, Some(3)), "exited 3");
        assert_eq!(finished_status(false, Some(-9)), "ended by signal 9");
        assert_eq!(finished_status(false, None), "exited; status unknown");
        let section = section();
        for row in [
            "| stopped |",
            "| exited {code} |",
            "| ended by signal {number} |",
            "| exited; status unknown |",
        ] {
            assert!(section.contains(row), "missing row {row:?}");
        }
    }

    /// The delete button is disabled for the build record whose overlay the
    /// live program imports from, the same way as for the live record (#80).
    #[test]
    fn the_build_record_in_use_by_the_live_run_cannot_be_deleted_from_the_view() {
        let mut state = WorkbenchState {
            runs: vec![
                json!({"id":"build-1","kind":"build","historical":true}),
                json!({"id":"build-0","kind":"build","historical":true}),
            ],
            historical: Some("build-1".into()),
            ..Default::default()
        };
        assert!(state.can_delete_record("build-1"));
        state.live_build_record = Some("build-1".into());
        assert!(!state.can_delete_record("build-1"));
        state.historical = Some("build-0".into());
        assert!(state.can_delete_record("build-0"));
        state.live_build_record = None;
        state.historical = Some("build-1".into());
        assert!(state.can_delete_record("build-1"));
    }

    #[test]
    fn the_design_record_names_the_row_and_the_delete_confirmation() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DESIGN.md");
        let record =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for phrase in [
            "`{id}, {status}, {size}`",
            "`{id}, console, {status}, {size}`",
            DELETE_ACTION,
            SIZE_UNKNOWN,
            "Delete run record uses a native confirmation",
        ] {
            assert!(record.contains(phrase), "DESIGN.md names {phrase:?}");
        }
    }
}

// Application settings live in one versioned JSON file outside the workspace.
// Each test owns a directory under the system temporary directory named with
// the process id, in the pattern of the history and lifecycle tests (#85).
mod settings_store {
    use rosm_workbench::layout::{Layout, Splitter};
    use rosm_workbench::settings::{
        Appearance, PendingArguments, SETTINGS_VERSION, SentArguments, SettingsStore,
    };
    use rosm_workbench::state::ProgramIdentity;
    use std::{fs, path::PathBuf};

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let path =
                std::env::temp_dir().join(format!("rosm-settings-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn store(&self) -> SettingsStore {
            SettingsStore::at(self.0.join("ROSM-2/settings.json"))
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    fn collapsed_inspector() -> Layout {
        let mut layout = Layout::default();
        layout.toggle_inspector();
        layout
    }

    /// Sizes, collapsed states, the split, its view and its ratio come back
    /// when the workspace opens again; a file of an older build, without
    /// those fields, reads as the drawn sizes and one pane (#351).
    #[test]
    fn a_dragged_and_split_layout_reads_back_and_an_old_file_reads_the_defaults() {
        let dir = TempDir::new("split");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        let mut layout = Layout::default();
        layout.toggle_sidebar();
        layout.toggle_split(rosm_workbench::state::View::Packages);
        layout.drag(Splitter::Inspector, (1000., 0.), (1440., 900.));
        layout.drag(Splitter::Output, (0., 600.), (1440., 900.));
        layout.drag(Splitter::Panes, (700., 0.), (1440., 900.));
        store.write_layout(&root, layout).unwrap();
        assert_eq!(store.read_layout(&root), Ok(layout));

        fs::write(
            store.path(),
            format!(
                r#"{{"version":{SETTINGS_VERSION},"workspaces":{{"{}":{{"inspector_collapsed":true}}}}}}"#,
                root.display()
            ),
        )
        .unwrap();
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
    }

    /// View → Appearance (#356) is one application setting: System by
    /// default and in an older file, kept across every workspace, and only
    /// System follows macOS.
    #[test]
    fn the_appearance_choice_is_an_app_setting_and_only_system_follows_macos() {
        let dir = TempDir::new("appearance");
        let store = dir.store();
        assert_eq!(store.read_appearance(), Ok(Appearance::System));
        let root = dir.0.join("workspace-a");
        store.write_layout(&root, collapsed_inspector()).unwrap();
        store.write_appearance(Appearance::Light).unwrap();
        assert_eq!(store.read_appearance(), Ok(Appearance::Light));
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
        assert!(
            fs::read_to_string(store.path())
                .unwrap()
                .contains(r#""appearance": "light""#)
        );
        fs::write(store.path(), format!(r#"{{"version":{SETTINGS_VERSION}}}"#)).unwrap();
        assert_eq!(store.read_appearance(), Ok(Appearance::System));

        for (choice, macos_light, light) in [
            (Appearance::System, true, true),
            (Appearance::System, false, false),
            (Appearance::Light, false, true),
            (Appearance::Dark, true, false),
        ] {
            assert_eq!(
                choice.is_light(macos_light),
                light,
                "{choice:?} with macOS light {macos_light}"
            );
        }
    }

    #[test]
    fn an_evaluation_write_and_a_layout_write_both_survive() {
        let dir = TempDir::new("evaluation");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        let program = ProgramIdentity::File {
            relative_path: "src/talker.py".into(),
        };
        let file = dir.0.join("sim.launch.py");
        fs::write(&file, "a").unwrap();
        store.write_layout(&root, collapsed_inspector()).unwrap();
        store.write_arguments(&root, &program, "--verbose").unwrap();
        store.approve_evaluation(&root, &file).unwrap();
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
        assert_eq!(
            store.read_arguments(&root, &program),
            Ok("--verbose".into())
        );
        assert_eq!(store.evaluation_approved(&root, &file), Ok(true));
        // A later layout write keeps the evaluation choice.
        store.write_layout(&root, Layout::default()).unwrap();
        assert_eq!(store.evaluation_approved(&root, &file), Ok(true));
        assert_eq!(store.read_layout(&root), Ok(Layout::default()));
    }

    #[test]
    fn a_missing_file_reads_as_the_default_layout() {
        let dir = TempDir::new("missing");
        let store = dir.store();
        assert_eq!(
            store.read_layout(&dir.0.join("workspace-a")),
            Ok(Layout::default())
        );
        assert!(!store.path().exists(), "a read never creates the file");
    }

    #[test]
    fn a_written_layout_reads_back_equal_and_another_root_reads_the_default() {
        let dir = TempDir::new("round-trip");
        let store = dir.store();
        let first = dir.0.join("workspace-a");
        let second = dir.0.join("workspace-b");
        store.write_layout(&first, collapsed_inspector()).unwrap();
        assert_eq!(store.read_layout(&first), Ok(collapsed_inspector()));
        assert_eq!(store.read_layout(&second), Ok(Layout::default()));
    }

    #[test]
    fn overwriting_a_root_reads_the_new_value_and_keeps_the_other_root() {
        let dir = TempDir::new("overwrite");
        let store = dir.store();
        let first = dir.0.join("workspace-a");
        let second = dir.0.join("workspace-b");
        store.write_layout(&first, collapsed_inspector()).unwrap();
        store.write_layout(&second, collapsed_inspector()).unwrap();
        let mut both = collapsed_inspector();
        both.toggle_run_output();
        store.write_layout(&first, both).unwrap();
        assert_eq!(store.read_layout(&first), Ok(both));
        assert_eq!(store.read_layout(&second), Ok(collapsed_inspector()));
        store.write_layout(&first, Layout::default()).unwrap();
        assert_eq!(store.read_layout(&first), Ok(Layout::default()));
    }

    #[test]
    fn malformed_json_is_an_error_and_never_a_partial_layout() {
        let dir = TempDir::new("malformed");
        let store = dir.store();
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        let malformed = "{\"version\": 1, \"workspaces\": {\"/a\": {\"inspector_collapsed\": true";
        fs::write(store.path(), malformed).unwrap();
        let root = PathBuf::from("/a");
        let read = store.read_layout(&root);
        assert!(read.is_err(), "{read:?}");
        let error = read.unwrap_err();
        assert!(
            error.contains(&store.path().display().to_string()),
            "{error}"
        );
        let write = store.write_layout(&root, Layout::default());
        assert!(
            write.is_err(),
            "a write never replaces a file it cannot read"
        );
        assert_eq!(
            fs::read_to_string(store.path()).unwrap(),
            malformed,
            "the malformed file is left for the user"
        );
    }

    #[test]
    fn the_written_file_carries_the_version_field() {
        let dir = TempDir::new("version");
        let store = dir.store();
        store
            .write_layout(&dir.0.join("workspace-a"), collapsed_inspector())
            .unwrap();
        let file: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
        assert_eq!(file["version"], SETTINGS_VERSION);
        let key = dir.0.join("workspace-a").display().to_string();
        assert_eq!(file["workspaces"][&key]["inspector_collapsed"], true);
        assert_eq!(file["workspaces"][&key]["run_output_collapsed"], false);
    }

    #[test]
    fn an_unsupported_version_is_an_error() {
        let dir = TempDir::new("future");
        let store = dir.store();
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        fs::write(store.path(), "{\"version\": 99, \"workspaces\": {}}").unwrap();
        let read = store.read_layout(&dir.0.join("workspace-a"));
        assert!(read.is_err(), "{read:?}");
        assert!(read.unwrap_err().contains("99"));
    }

    // The arguments text is remembered per workspace and per program in the
    // same file, under the workspace key, next to the layout (#91).
    fn talker() -> ProgramIdentity {
        ProgramIdentity::EntryPoint {
            package: "pkg".into(),
            name: "talker".into(),
        }
    }
    fn script() -> ProgramIdentity {
        ProgramIdentity::File {
            relative_path: "src/pkg/pkg/node.py".into(),
        }
    }

    /// The arguments text is written at a write moment, not per keystroke
    /// (#91): each change marks the text pending, `take` gives the latest
    /// text once, and only when it parses, so an unbalanced quote is never
    /// remembered and a second take writes nothing.
    #[test]
    fn pending_arguments_are_taken_once_at_a_write_moment_and_only_when_they_parse() {
        let mut pending = PendingArguments::default();
        assert_eq!(pending.take(), None);
        pending.edit("--ros-args");
        pending.edit("--ros-args -p");
        pending.edit("--ros-args -p rate:=10");
        assert_eq!(pending.take().as_deref(), Some("--ros-args -p rate:=10"));
        assert_eq!(pending.take(), None);
        pending.edit("--remap 'turtle1/cmd_vel");
        assert_eq!(pending.take(), None);
        pending.edit("");
        assert_eq!(pending.take().as_deref(), Some(""));
        assert_eq!(pending.take(), None);
    }

    /// A program change then Start with no edit (#282): the backend cleared
    /// its text for the new program, so the field text is sent again even
    /// when it equals the text sent for the previous program.
    #[test]
    fn a_program_change_sends_the_field_text_the_backend_no_longer_holds() {
        let mut sent = SentArguments::default();
        assert_eq!(
            sent.send("--token s3cret").as_deref(),
            Some("--token s3cret")
        );
        assert_eq!(sent.send("--token s3cret"), None);
        sent.backend_holds("");
        assert_eq!(
            sent.send("--token s3cret").as_deref(),
            Some("--token s3cret")
        );
        sent.backend_holds("--ros-args -p use_sim_time:=true");
        assert_eq!(sent.send("--ros-args -p use_sim_time:=true"), None);
        assert_eq!(sent.send("").as_deref(), Some(""));
    }

    #[test]
    fn an_absent_arguments_entry_reads_as_empty_text() {
        let dir = TempDir::new("arguments-absent");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        assert_eq!(store.read_arguments(&root, &talker()), Ok(String::new()));
        assert!(!store.path().exists(), "a read never creates the file");
        // A workspace with a layout and no map reads as empty text too.
        store.write_layout(&root, collapsed_inspector()).unwrap();
        assert_eq!(store.read_arguments(&root, &talker()), Ok(String::new()));
        assert_eq!(store.read_arguments(&root, &script()), Ok(String::new()));
    }

    #[test]
    fn written_arguments_read_back_per_program_and_two_programs_keep_separate_text() {
        let dir = TempDir::new("arguments-round-trip");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        let other = dir.0.join("workspace-b");
        store
            .write_arguments(&root, &talker(), "--ros-args --remap 'a b:=c'")
            .unwrap();
        store
            .write_arguments(&root, &script(), "--token s3cret")
            .unwrap();
        assert_eq!(
            store.read_arguments(&root, &talker()),
            Ok("--ros-args --remap 'a b:=c'".to_owned())
        );
        assert_eq!(
            store.read_arguments(&root, &script()),
            Ok("--token s3cret".to_owned())
        );
        // Another workspace with the same program identity has its own text.
        assert_eq!(store.read_arguments(&other, &talker()), Ok(String::new()));
        // A new text replaces the old one for that program only.
        store.write_arguments(&root, &talker(), "--once").unwrap();
        assert_eq!(
            store.read_arguments(&root, &talker()),
            Ok("--once".to_owned())
        );
        assert_eq!(
            store.read_arguments(&root, &script()),
            Ok("--token s3cret".to_owned())
        );
        // The same program name in another package is another program.
        let other_package = ProgramIdentity::EntryPoint {
            package: "other".into(),
            name: "talker".into(),
        };
        assert_eq!(
            store.read_arguments(&root, &other_package),
            Ok(String::new())
        );
        // An empty text reads back as empty text, like an absent entry.
        store.write_arguments(&root, &talker(), "").unwrap();
        assert_eq!(store.read_arguments(&root, &talker()), Ok(String::new()));
    }

    #[test]
    fn the_layout_and_the_arguments_are_kept_apart_under_one_workspace_key() {
        let dir = TempDir::new("arguments-layout");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        store.write_layout(&root, collapsed_inspector()).unwrap();
        store.write_arguments(&root, &talker(), "--once").unwrap();
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
        store.write_layout(&root, Layout::default()).unwrap();
        assert_eq!(
            store.read_arguments(&root, &talker()),
            Ok("--once".to_owned()),
            "a layout write keeps the arguments"
        );
        let file: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
        assert_eq!(file["version"], SETTINGS_VERSION, "the version stays");
        let key = root.display().to_string();
        assert_eq!(file["workspaces"][&key]["inspector_collapsed"], false);
        assert_eq!(
            file["workspaces"][&key]["arguments"]["entry_point:pkg:talker"],
            "--once"
        );
    }

    #[test]
    fn an_older_file_without_the_map_reads_as_empty_text_and_keeps_its_layout() {
        let dir = TempDir::new("arguments-older");
        let store = dir.store();
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        fs::write(
            store.path(),
            "{\"version\": 1, \"workspaces\": {\"/a\": {\"inspector_collapsed\": true, \"run_output_collapsed\": false}}}",
        )
        .unwrap();
        let root = PathBuf::from("/a");
        assert_eq!(store.read_arguments(&root, &talker()), Ok(String::new()));
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
        store
            .write_arguments(&root, &script(), "-p rate:=10")
            .unwrap();
        assert_eq!(
            store.read_arguments(&root, &script()),
            Ok("-p rate:=10".to_owned())
        );
        assert_eq!(
            store.read_layout(&root),
            Ok(collapsed_inspector()),
            "the older layout survives the first arguments write"
        );
    }

    #[test]
    fn a_broken_file_is_an_arguments_read_and_write_error_too() {
        let dir = TempDir::new("arguments-malformed");
        let store = dir.store();
        fs::create_dir_all(store.path().parent().unwrap()).unwrap();
        let malformed = "{\"version\": 1, \"workspaces\": {\"/a\": {\"arguments\": {";
        fs::write(store.path(), malformed).unwrap();
        let root = PathBuf::from("/a");
        let read = store.read_arguments(&root, &talker());
        assert!(read.is_err(), "{read:?}");
        assert!(
            store.write_arguments(&root, &talker(), "--once").is_err(),
            "a write never replaces a file it cannot read"
        );
        assert_eq!(fs::read_to_string(store.path()).unwrap(), malformed);
    }

    // The window's current selection is remembered per workspace in the same
    // file, under the workspace key, beside the layout and the arguments, so
    // the command line in an external terminal follows the window (#98).
    #[test]
    fn a_missing_selection_entry_reads_as_none_and_a_written_one_reads_back() {
        let dir = TempDir::new("selection-round-trip");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        assert_eq!(store.read_selection(&root), Ok(None));
        let selection = dir.0.join("selection.json");
        store.write_selection(&root, Some(&selection)).unwrap();
        assert_eq!(store.read_selection(&root), Ok(Some(selection.clone())));
        assert_eq!(store.read_selection(&dir.0.join("workspace-b")), Ok(None));
        let file: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
        assert_eq!(file["version"], SETTINGS_VERSION);
        assert_eq!(
            file["workspaces"][root.display().to_string()]["selection"],
            serde_json::json!(selection)
        );
    }

    #[test]
    fn the_selection_entry_is_written_and_removed_without_disturbing_layout_and_arguments() {
        let dir = TempDir::new("selection-beside");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        let other = dir.0.join("workspace-b");
        store.write_layout(&root, collapsed_inspector()).unwrap();
        store.write_arguments(&root, &talker(), "--once").unwrap();
        store
            .write_selection(&other, Some(&dir.0.join("other.json")))
            .unwrap();
        let selection = dir.0.join("selection.json");
        store.write_selection(&root, Some(&selection)).unwrap();
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
        assert_eq!(store.read_arguments(&root, &talker()), Ok("--once".into()));
        assert_eq!(store.read_selection(&root), Ok(Some(selection)));
        store.write_selection(&root, None).unwrap();
        assert_eq!(store.read_selection(&root), Ok(None));
        assert_eq!(store.read_layout(&root), Ok(collapsed_inspector()));
        assert_eq!(store.read_arguments(&root, &talker()), Ok("--once".into()));
        assert_eq!(
            store.read_selection(&other),
            Ok(Some(dir.0.join("other.json")))
        );
        let file: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(store.path()).unwrap()).unwrap();
        assert_eq!(file["version"], SETTINGS_VERSION);
        let entry = &file["workspaces"][root.display().to_string()];
        assert!(
            entry.get("selection").is_none(),
            "a removed entry is absent: {entry}"
        );
        assert_eq!(entry["inspector_collapsed"], true);
        assert_eq!(entry["arguments"]["entry_point:pkg:talker"], "--once");
    }

    /// The window follows the published state with one entry tracker (#98):
    /// a selected runtime is written under the open workspace, a changed
    /// selection replaces it, a changed workspace removes the old root's
    /// entry and writes the new one, and the window closing removes it, so
    /// the file names a selection only while a window shows it.
    #[test]
    fn the_selection_entry_follows_the_published_root_and_selection_and_closes() {
        use rosm_workbench::settings::{SelectionEntry, SelectionWrite};
        use std::path::Path;
        let (a, b) = (Path::new("/w/a"), Path::new("/w/b"));
        let (first, second) = (Path::new("/s/first.json"), Path::new("/s/second.json"));
        let set = |root: &Path, selection: &Path| SelectionWrite::Set {
            root: root.to_path_buf(),
            selection: selection.to_path_buf(),
        };
        let remove = |root: &Path| SelectionWrite::Remove {
            root: root.to_path_buf(),
        };
        let mut entry = SelectionEntry::default();
        assert_eq!(entry.follow(None, None), vec![]);
        assert_eq!(
            entry.follow(Some(a), None),
            vec![],
            "a workspace alone writes nothing"
        );
        assert_eq!(
            entry.follow(None, Some(first)),
            vec![],
            "a selection alone writes nothing"
        );
        assert_eq!(entry.follow(Some(a), Some(first)), vec![set(a, first)]);
        assert_eq!(
            entry.follow(Some(a), Some(first)),
            vec![],
            "unchanged, written once"
        );
        assert_eq!(entry.follow(Some(a), Some(second)), vec![set(a, second)]);
        assert_eq!(
            entry.follow(Some(b), Some(second)),
            vec![remove(a), set(b, second)],
            "the old root's entry goes before the new one is written"
        );
        assert_eq!(entry.follow(None, Some(second)), vec![remove(b)]);
        assert_eq!(entry.follow(None, Some(second)), vec![]);
        assert_eq!(entry.follow(Some(b), Some(second)), vec![set(b, second)]);
        assert_eq!(entry.close(), vec![remove(b)]);
        assert_eq!(entry.close(), vec![], "closing twice removes nothing more");
        assert_eq!(entry.follow(Some(b), Some(second)), vec![set(b, second)]);
    }

    /// The Layout section of the development document names the selection
    /// entry and its rules, so the document and the store cannot drift (#98).
    #[test]
    fn the_document_names_the_selection_entry_and_its_rules() {
        let document = std::fs::read_to_string(
            std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../docs/development/workbench.md"),
        )
        .unwrap();
        let (_, rest) = document.split_once("## Layout").expect("a Layout section");
        let section = rest.split("\n## ").next().unwrap();
        for phrase in [
            "### Selection entry",
            "`\"selection\"`",
            "`selection_path`",
            "`SelectionEntry`",
            "`read_selection` and `write_selection`",
            "A changed selection replaces it.",
            "removes the entry of the workspace being left",
            "The window closing (Cmd-W, the close button, an application quit) removes it.",
            "Removing an absent entry is not an error.",
            "Cannot write application settings: <error>",
            "the version stays `1`",
        ] {
            assert!(
                section.contains(phrase),
                "the Layout section names {phrase:?}"
            );
        }
        assert_eq!(SETTINGS_VERSION, 1);
    }

    #[test]
    fn removing_an_absent_selection_entry_is_not_an_error() {
        let dir = TempDir::new("selection-absent");
        let store = dir.store();
        let root = dir.0.join("workspace-a");
        assert_eq!(store.write_selection(&root, None), Ok(()));
        assert_eq!(store.read_selection(&root), Ok(None));
    }
}

// The parameter table drives the inspector of a selected node (#79). Every
// test asserts the display string together with the transition, through the
// public transition function only.
mod parameter_table {
    use rosm_workbench::state::{
        NO_PARAMETER_NODE, PARAMETER_OPERATION_PENDING, ParameterCompletion, ParameterEndpoint,
        ParameterInput, ParameterOperation, ParameterRequest, ParameterState, Parameters,
        RowResult, SelectedNode, Tone, WorkbenchState, parse_parameter_text, value_text,
    };
    use serde_json::json;

    fn node() -> SelectedNode {
        SelectedNode {
            name: "set_parameters_callback".into(),
            namespace: "/".into(),
        }
    }
    fn endpoint(service: &str) -> ParameterEndpoint {
        ParameterEndpoint {
            node: "/set_parameters_callback".into(),
            service: format!("/set_parameters_callback/{service}"),
            observed_ns: 7,
        }
    }
    fn listed() -> Parameters {
        let mut parameters = Parameters::default();
        parameters.apply(ParameterInput::Selected(node())).unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Listed {
                parameters: vec![
                    ("param1".into(), "double".into()),
                    ("param2".into(), "double".into()),
                    ("label".into(), "string".into()),
                ],
                endpoint: endpoint("describe_parameters"),
            }))
            .unwrap();
        parameters
    }
    fn read() -> Parameters {
        let mut parameters = listed();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Get {
                names: vec![],
            }))
            .unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Got {
                values: vec![
                    ("param1".into(), "1.5".into()),
                    ("param2".into(), "4".into()),
                    ("label".into(), "demo".into()),
                ],
                read_at: "2026-10-19T10:00:00Z".into(),
                endpoint: endpoint("get_parameters"),
            }))
            .unwrap();
        parameters
    }
    fn results(parameters: &Parameters) -> Vec<String> {
        parameters
            .rows
            .iter()
            .map(|row| row.result.display())
            .collect()
    }
    fn values(parameters: &Parameters) -> Vec<Option<String>> {
        parameters
            .rows
            .iter()
            .map(|row| row.value.as_ref().map(|value| value.text.clone()))
            .collect()
    }

    #[test]
    fn every_variant_displays_the_contract_string() {
        for (state, display, tone) in [
            (
                ParameterState::NoSelection,
                "Select a node to inspect its parameters",
                Tone::Muted,
            ),
            (ParameterState::Listing, "Listing parameters…", Tone::Plain),
            (
                ParameterState::Listed { count: 3 },
                "3 parameters",
                Tone::Plain,
            ),
            (
                ParameterState::Getting { count: 2 },
                "Getting 2 values…",
                Tone::Plain,
            ),
            (
                ParameterState::Setting {
                    name: "param1".into(),
                },
                "Setting param1…",
                Tone::Plain,
            ),
            (
                ParameterState::SettingAtomically { count: 2 },
                "Setting 2 parameters atomically…",
                Tone::Plain,
            ),
            (
                ParameterState::Set {
                    name: "param1".into(),
                },
                "param1 set",
                Tone::Plain,
            ),
            (
                ParameterState::SetAll { count: 2 },
                "2 parameters set",
                Tone::Plain,
            ),
            (
                ParameterState::Rejected {
                    name: "param1".into(),
                    reason: "must be even".into(),
                },
                "param1 rejected: must be even",
                Tone::Amber,
            ),
            (
                ParameterState::AtomicRejected {
                    reason: "must be even".into(),
                },
                "Atomic update rejected: must be even. No value changed",
                Tone::Amber,
            ),
            (
                ParameterState::TimedOut {
                    operation: ParameterOperation::Get,
                },
                "Get timed out. Values unknown",
                Tone::Amber,
            ),
            (
                ParameterState::Failed {
                    operation: ParameterOperation::SetAtomically,
                    reason: "service exploded".into(),
                },
                "Atomic set failed: service exploded",
                Tone::Coral,
            ),
        ] {
            assert_eq!(state.display(), display, "{state:?}");
            assert_eq!(state.tone(), tone, "{state:?}");
        }
        assert_eq!(ParameterState::default(), ParameterState::NoSelection);
        assert_eq!(Parameters::default().state, ParameterState::NoSelection);
        for (operation, name, request) in [
            (ParameterOperation::List, "List", "list_parameters"),
            (ParameterOperation::Get, "Get", "get_parameters"),
            (ParameterOperation::Set, "Set", "set_parameters"),
            (
                ParameterOperation::SetAtomically,
                "Atomic set",
                "set_parameters_atomically",
            ),
        ] {
            assert_eq!(operation.name(), name);
            assert_eq!(operation.request(), request);
            assert_eq!(ParameterOperation::from_request(request), Some(operation));
        }
        assert_eq!(ParameterOperation::from_request("sample"), None);
    }

    #[test]
    fn selecting_a_node_lists_and_the_listing_fills_unread_rows() {
        let mut parameters = Parameters::default();
        assert_eq!(
            parameters.apply(ParameterInput::Requested(ParameterRequest::List)),
            Err(NO_PARAMETER_NODE.into())
        );
        parameters.apply(ParameterInput::Selected(node())).unwrap();
        assert_eq!(parameters.state, ParameterState::Listing);
        assert_eq!(parameters.state.display(), "Listing parameters…");
        assert_eq!(parameters.node.as_ref(), Some(&node()));
        assert_eq!(node().fully_qualified(), "/set_parameters_callback");
        let parameters = listed();
        assert_eq!(parameters.state, ParameterState::Listed { count: 3 });
        assert_eq!(parameters.state.display(), "3 parameters");
        assert_eq!(results(&parameters), ["not read", "not read", "not read"]);
        assert_eq!(values(&parameters), [None, None, None]);
        let types: Vec<_> = parameters
            .rows
            .iter()
            .map(|row| row.type_name.as_str())
            .collect();
        assert_eq!(types, ["double", "double", "string"]);
        assert_eq!(
            parameters.endpoint.as_ref().map(|e| e.display()),
            Some(
                "/set_parameters_callback, /set_parameters_callback/describe_parameters, observed at 7 ns"
                    .into()
            )
        );
    }

    #[test]
    fn a_second_request_while_one_is_pending_is_refused() {
        let mut parameters = Parameters::default();
        parameters.apply(ParameterInput::Selected(node())).unwrap();
        for request in [
            ParameterRequest::List,
            ParameterRequest::Get { names: vec![] },
            ParameterRequest::Set {
                name: "param1".into(),
            },
            ParameterRequest::SetAtomically {
                names: vec!["param1".into()],
            },
        ] {
            assert_eq!(
                parameters.apply(ParameterInput::Requested(request)),
                Err(PARAMETER_OPERATION_PENDING.into())
            );
            assert_eq!(parameters.state.display(), "Listing parameters…");
        }
        assert_eq!(
            PARAMETER_OPERATION_PENDING,
            "A parameter operation is already pending"
        );
        let mut parameters = listed();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Get {
                names: vec!["param1".into(), "label".into()],
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "Getting 2 values…");
        assert_eq!(
            parameters.apply(ParameterInput::Requested(ParameterRequest::List)),
            Err(PARAMETER_OPERATION_PENDING.into())
        );
        assert_eq!(parameters.state.pending(), Some(ParameterOperation::Get));
    }

    #[test]
    fn a_get_reads_values_with_their_time_and_endpoint() {
        let parameters = read();
        assert_eq!(parameters.state.display(), "3 parameters");
        assert_eq!(results(&parameters), ["read", "read", "read"]);
        assert_eq!(
            values(&parameters),
            [Some("1.5".into()), Some("4".into()), Some("demo".into())]
        );
        assert!(
            parameters
                .rows
                .iter()
                .all(|row| row.value.as_ref().unwrap().read_at == "2026-10-19T10:00:00Z")
        );
        assert_eq!(
            parameters.endpoint.as_ref().map(|e| e.service.as_str()),
            Some("/set_parameters_callback/get_parameters")
        );
        assert_eq!(
            parameters.apply_check(ParameterInput::Requested(ParameterRequest::Get {
                names: vec!["missing".into()],
            })),
            Err("No parameter missing on /set_parameters_callback".into())
        );
        assert_eq!(value_text(&json!(1.5), 0), "1.5");
        assert_eq!(value_text(&json!("demo"), 0), "demo");
        assert_eq!(value_text(&json!([1.0, 2.0]), 0), "[1.0,2.0]");
        assert_eq!(value_text(&json!([1, 2]), 40), "[1,2] … 40 more omitted");
    }

    #[test]
    fn a_single_set_marks_its_row_set_or_rejected() {
        let mut parameters = read();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Set {
                name: "param1".into(),
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "Setting param1…");
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Set {
                name: "param1".into(),
                accepted: true,
                reason: "success param1".into(),
                endpoint: endpoint("set_parameters"),
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "param1 set");
        assert_eq!(results(&parameters), ["set", "read", "read"]);
        assert_eq!(values(&parameters)[0], Some("1.5".into()));
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Set {
                name: "param2".into(),
            }))
            .unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Set {
                name: "param2".into(),
                accepted: false,
                reason: "must be even".into(),
                endpoint: endpoint("set_parameters"),
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "param2 rejected: must be even");
        assert_eq!(parameters.state.tone(), Tone::Amber);
        assert_eq!(
            results(&parameters),
            ["set", "rejected: must be even", "read"]
        );
        assert_eq!(
            parameters.rows[1].result,
            RowResult::Rejected("must be even".into())
        );
        // The reason stays until the next operation on this node.
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Get {
                names: vec!["param2".into()],
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "Getting 1 values…");
    }

    #[test]
    fn an_accepted_atomic_set_marks_every_row_of_the_request_set() {
        let mut parameters = read();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::SetAtomically {
                names: vec!["param1".into(), "label".into()],
            }))
            .unwrap();
        assert_eq!(
            parameters.state.display(),
            "Setting 2 parameters atomically…"
        );
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::SetAll {
                accepted: true,
                reason: String::new(),
                endpoint: endpoint("set_parameters_atomically"),
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "2 parameters set");
        assert_eq!(results(&parameters), ["set", "read", "set"]);
    }

    #[test]
    fn a_rejected_atomic_set_changes_no_value_and_marks_every_row_unchanged() {
        let mut parameters = read();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::SetAtomically {
                names: vec!["param1".into(), "param2".into()],
            }))
            .unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::SetAll {
                accepted: false,
                reason: "param2 must be even".into(),
                endpoint: endpoint("set_parameters_atomically"),
            }))
            .unwrap();
        assert_eq!(
            parameters.state.display(),
            "Atomic update rejected: param2 must be even. No value changed"
        );
        assert_eq!(parameters.state.tone(), Tone::Amber);
        assert_eq!(results(&parameters), ["unchanged", "unchanged", "read"]);
        assert_eq!(
            values(&parameters),
            [Some("1.5".into()), Some("4".into()), Some("demo".into())]
        );
        assert_eq!(
            parameters.endpoint.as_ref().map(|e| e.service.as_str()),
            Some("/set_parameters_callback/set_parameters_atomically")
        );
    }

    #[test]
    fn a_timeout_shows_values_unknown_and_returns_its_rows_to_not_read() {
        let mut parameters = read();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Set {
                name: "label".into(),
            }))
            .unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::TimedOut))
            .unwrap();
        assert_eq!(parameters.state.display(), "Set timed out. Values unknown");
        assert_eq!(parameters.state.tone(), Tone::Amber);
        assert_eq!(results(&parameters), ["read", "read", "not read"]);
        assert_eq!(values(&parameters)[2], None);
        // The next Get reads the row again.
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Get {
                names: vec!["label".into()],
            }))
            .unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Got {
                values: vec![("label".into(), "after".into())],
                read_at: "2026-10-19T10:01:00Z".into(),
                endpoint: endpoint("get_parameters"),
            }))
            .unwrap();
        assert_eq!(results(&parameters), ["read", "read", "read"]);
        assert_eq!(values(&parameters)[2], Some("after".into()));
    }

    #[test]
    fn a_failure_keeps_the_original_reason_and_the_rows() {
        let mut parameters = read();
        parameters
            .apply(ParameterInput::Requested(ParameterRequest::Get {
                names: vec![],
            }))
            .unwrap();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Failed {
                reason: "stale identity".into(),
            }))
            .unwrap();
        assert_eq!(parameters.state.display(), "Get failed: stale identity");
        assert_eq!(parameters.state.tone(), Tone::Coral);
        assert_eq!(results(&parameters), ["read", "read", "read"]);
    }

    #[test]
    fn clearing_returns_to_no_selection_and_drops_every_row_and_result() {
        let mut parameters = read();
        parameters.apply(ParameterInput::Cleared).unwrap();
        assert_eq!(parameters, Parameters::default());
        assert_eq!(
            parameters.state.display(),
            "Select a node to inspect its parameters"
        );
        assert!(parameters.rows.is_empty());
        assert!(parameters.endpoint.is_none());
        // Disconnecting the observer clears the selection on the workbench state.
        let mut state = WorkbenchState {
            parameters: read(),
            ..Default::default()
        };
        state.disconnect("Observer exited");
        assert_eq!(state.parameters, Parameters::default());
    }

    #[test]
    fn a_completion_without_a_pending_operation_is_discarded() {
        let mut parameters = read();
        let before = parameters.clone();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::Set {
                name: "param1".into(),
                accepted: true,
                reason: String::new(),
                endpoint: endpoint("set_parameters"),
            }))
            .unwrap();
        assert_eq!(parameters, before, "a late result changed the rows");
        let mut parameters = Parameters::default();
        parameters
            .apply(ParameterInput::Completed(ParameterCompletion::TimedOut))
            .unwrap();
        assert_eq!(parameters, Parameters::default());
        let other = SelectedNode {
            name: "other".into(),
            namespace: "/ns".into(),
        };
        assert_eq!(other.fully_qualified(), "/ns/other");
        assert!(!read().is_selected(&other));
        assert!(read().is_selected(&node()));
    }

    #[test]
    fn a_refused_parse_marks_only_that_row_and_the_state_is_unchanged() {
        let mut parameters = read();
        assert_eq!(
            parameters.apply(ParameterInput::ParseRefused {
                name: "param1".into(),
                type_name: "double".into(),
            }),
            Err("param1: value is not a double".into())
        );
        assert_eq!(parameters.state.display(), "3 parameters");
        assert_eq!(
            results(&parameters),
            ["rejected: value is not a double", "read", "read"]
        );
    }

    #[test]
    fn parameter_texts_parse_by_declared_type_or_an_explicit_prefix() {
        assert_eq!(
            parse_parameter_text("1.5", "double"),
            ("double".into(), Some(json!(1.5)))
        );
        assert_eq!(
            parse_parameter_text("7", "integer"),
            ("integer".into(), Some(json!(7)))
        );
        assert_eq!(
            parse_parameter_text("true", "bool"),
            ("bool".into(), Some(json!(true)))
        );
        assert_eq!(
            parse_parameter_text("hello world", "string"),
            ("string".into(), Some(json!("hello world")))
        );
        assert_eq!(
            parse_parameter_text("[1.0, 2]", "double_array"),
            ("double_array".into(), Some(json!([1.0, 2])))
        );
        assert_eq!(
            parse_parameter_text("[\"a\", \"b\"]", "string_array"),
            ("string_array".into(), Some(json!(["a", "b"])))
        );
        assert_eq!(
            parse_parameter_text("[0, 255]", "byte_array"),
            ("byte_array".into(), Some(json!([0, 255])))
        );
        assert_eq!(
            parse_parameter_text("x", "integer"),
            ("integer".into(), None)
        );
        assert_eq!(
            parse_parameter_text("1.5", "integer"),
            ("integer".into(), None)
        );
        assert_eq!(
            parse_parameter_text("[1, true]", "integer_array"),
            ("integer_array".into(), None)
        );
        assert_eq!(
            parse_parameter_text("[256]", "byte_array"),
            ("byte_array".into(), None)
        );
        assert_eq!(
            parse_parameter_text("1", "not_set"),
            ("not_set".into(), None)
        );
        // A prefix names the type to send, so the node's own type error can be observed.
        assert_eq!(
            parse_parameter_text("integer: 3", "double"),
            ("integer".into(), Some(json!(3)))
        );
        assert_eq!(
            parse_parameter_text("string:3", "double"),
            ("string".into(), Some(json!("3")))
        );
    }

    #[test]
    fn the_parameter_status_node_reads_the_display_string() {
        let state = WorkbenchState {
            parameters: read(),
            ..Default::default()
        };
        let [owned, world, parameters, _] = state.status_nodes();
        assert_eq!(owned.id, "owned-run-status");
        assert_eq!(world.id, "world-status");
        assert_eq!(parameters.id, "parameter-status");
        assert_eq!(parameters.label, state.parameters.state.display());
        assert_eq!(parameters.label, "3 parameters");
        assert_eq!(parameters.tone, Tone::Plain);
        let [_, _, none, _] = WorkbenchState::default().status_nodes();
        assert_eq!(none.label, "Select a node to inspect its parameters");
        assert_eq!(none.tone, Tone::Muted);
    }
}

// The workbench development document holds the parameter state table and the
// row result words. Every string comes from the code, so the table cannot
// drift from it (#79).
mod parameter_table_document {
    use rosm_workbench::state::{ParameterOperation, ParameterState, RowResult};

    fn section() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        document
            .split("## Parameters of a selected node")
            .nth(1)
            .expect("section \"Parameters of a selected node\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn every_parameter_display_string_and_tone_is_a_row_in_the_table() {
        let section = section();
        // The placeholder operation is the one word that appears in no other
        // display string, so the substitution touches only the placeholder.
        let operation = ParameterOperation::SetAtomically;
        let rows = [
            ParameterState::NoSelection,
            ParameterState::Listing,
            ParameterState::Listed { count: 0 },
            ParameterState::Getting { count: 0 },
            ParameterState::Setting {
                name: "{name}".into(),
            },
            ParameterState::SettingAtomically { count: 0 },
            ParameterState::Set {
                name: "{name}".into(),
            },
            ParameterState::SetAll { count: 0 },
            ParameterState::Rejected {
                name: "{name}".into(),
                reason: "{reason}".into(),
            },
            ParameterState::AtomicRejected {
                reason: "{reason}".into(),
            },
            ParameterState::TimedOut { operation },
            ParameterState::Failed {
                operation,
                reason: "{reason}".into(),
            },
        ];
        assert_eq!(rows.len(), 12);
        for state in rows {
            let display = state
                .display()
                .replace(operation.name(), "{operation}")
                .replace("0 ", "{count} ");
            let cell = format!("| {display} |");
            let row = section.lines().find(|line| {
                line.contains(&cell) && line.contains(&format!("| {} |", state.tone().name()))
            });
            assert!(
                row.is_some(),
                "no table row holds {display:?} with the tone {:?}",
                state.tone().name()
            );
        }
        for result in [
            RowResult::NotRead,
            RowResult::Read,
            RowResult::Unchanged,
            RowResult::Set,
            RowResult::Rejected("{reason}".into()),
        ] {
            let cell = format!("`{}`", result.display());
            assert!(section.contains(&cell), "the section names {cell}");
        }
        for operation in ParameterOperation::ALL {
            assert!(
                section.contains(&format!("`{}`", operation.request())),
                "the section names the request {}",
                operation.request()
            );
            assert!(
                section.contains(&format!("`{}`", operation.name())),
                "the section names the operation word {}",
                operation.name()
            );
        }
        assert!(section.contains("A parameter operation is already pending"));
        assert!(section.contains("{name}: value is not a {type}"));
        assert!(section.contains("`parameter-status`"));
    }
}

// The lifecycle table drives the lifecycle section of a selected node (#81).
// Every test asserts the display string together with the transition, through
// the public transition function only. The table returns the follow-up
// operation the backend sends next, so the chain is tested without I/O.
mod lifecycle_table {
    use rosm_workbench::state::{
        LIFECYCLE_OPERATION_PENDING, Lifecycle, LifecycleCompletion, LifecycleEndpoint,
        LifecycleInput, LifecycleLabel, LifecycleOperation, LifecycleRequest, LifecycleState,
        LifecycleTransition, NO_LIFECYCLE_NODE, NOT_A_MANAGED_NODE, Observed, OwnedInput, OwnedRun,
        RequestResult, SelectedNode, Tone, WorkbenchState,
    };

    fn node() -> SelectedNode {
        SelectedNode {
            name: "lc_talker".into(),
            namespace: "/".into(),
        }
    }
    fn endpoint(service: &str) -> LifecycleEndpoint {
        LifecycleEndpoint {
            node: "/lc_talker".into(),
            service: format!("/lc_talker/{service}"),
            observed_ns: 7,
        }
    }
    fn label(id: u8, label: &str) -> LifecycleLabel {
        LifecycleLabel {
            id,
            label: label.into(),
        }
    }
    fn transition(id: u8, name: &str, goal_id: u8, goal: &str) -> LifecycleTransition {
        LifecycleTransition {
            id,
            label: name.into(),
            goal: label(goal_id, goal),
        }
    }
    // The transitions the upstream state machine offers from each primary
    // state. The goal of each one is the transition state the node reports.
    fn unconfigured_transitions() -> Vec<LifecycleTransition> {
        vec![
            transition(1, "configure", 10, "configuring"),
            transition(5, "shutdown", 12, "shuttingdown"),
        ]
    }
    fn inactive_transitions() -> Vec<LifecycleTransition> {
        vec![
            transition(2, "cleanup", 11, "cleaningup"),
            transition(3, "activate", 13, "activating"),
            transition(6, "shutdown", 12, "shuttingdown"),
        ]
    }
    fn active_transitions() -> Vec<LifecycleTransition> {
        vec![
            transition(4, "deactivate", 14, "deactivating"),
            transition(7, "shutdown", 12, "shuttingdown"),
        ]
    }
    fn state(managed: bool, state: Option<LifecycleLabel>) -> LifecycleInput {
        LifecycleInput::Completed(LifecycleCompletion::State {
            managed,
            state,
            endpoint: endpoint("get_state"),
        })
    }
    fn transitions(transitions: Vec<LifecycleTransition>) -> LifecycleInput {
        LifecycleInput::Completed(LifecycleCompletion::Transitions {
            transitions,
            endpoint: endpoint("get_available_transitions"),
        })
    }
    fn changed(accepted: bool) -> LifecycleInput {
        LifecycleInput::Completed(LifecycleCompletion::Changed {
            accepted,
            endpoint: endpoint("change_state"),
        })
    }
    fn request(id: u8) -> LifecycleInput {
        LifecycleInput::Requested(LifecycleRequest::Transition { id })
    }
    /// A selected managed node after discovery: Ready with the node's own label.
    fn ready(current: (u8, &str), offered: Vec<LifecycleTransition>) -> Lifecycle {
        let mut lifecycle = Lifecycle::default();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Selected(node())),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(
            lifecycle.apply(state(true, Some(label(current.0, current.1)))),
            Ok(Some(LifecycleOperation::GetAvailableTransitions))
        );
        assert_eq!(lifecycle.state.display(), "Discovering lifecycle…");
        assert_eq!(lifecycle.apply(transitions(offered)), Ok(None));
        lifecycle
    }
    fn requested(lifecycle: &Lifecycle) -> Option<String> {
        lifecycle.requested.as_ref().map(|r| r.display())
    }
    fn observed(lifecycle: &Lifecycle) -> Option<String> {
        lifecycle.observed.as_ref().map(|o| o.display())
    }
    fn current(lifecycle: &Lifecycle) -> Option<&str> {
        lifecycle.current.as_ref().map(|c| c.label.as_str())
    }
    fn offered(lifecycle: &Lifecycle) -> Vec<&str> {
        lifecycle
            .transitions
            .iter()
            .map(|t| t.label.as_str())
            .collect()
    }

    #[test]
    fn every_variant_displays_the_contract_string() {
        for (state, display, tone) in [
            (
                LifecycleState::NoSelection,
                "Select a node to inspect its lifecycle",
                Tone::Muted,
            ),
            (
                LifecycleState::Discovering,
                "Discovering lifecycle…",
                Tone::Plain,
            ),
            (
                LifecycleState::NotManaged,
                "Not a managed node",
                Tone::Muted,
            ),
            (
                LifecycleState::Ready {
                    state: "inactive".into(),
                },
                "inactive",
                Tone::Plain,
            ),
            (
                LifecycleState::Transitioning {
                    transition: "configure".into(),
                },
                "configure requested",
                Tone::Plain,
            ),
            (
                LifecycleState::Observing {
                    transition: "configure".into(),
                    accepted: true,
                },
                "configure accepted. reading state…",
                Tone::Plain,
            ),
            (
                LifecycleState::Observing {
                    transition: "activate".into(),
                    accepted: false,
                },
                "activate rejected. reading state…",
                Tone::Plain,
            ),
            (
                LifecycleState::Accepted {
                    transition: "configure".into(),
                    state: "inactive".into(),
                },
                "configure accepted. observed inactive",
                Tone::Plain,
            ),
            (
                LifecycleState::Rejected {
                    transition: "activate".into(),
                    state: "active".into(),
                },
                "activate rejected. observed active",
                Tone::Amber,
            ),
            (
                LifecycleState::Unreachable {
                    transition: "shutdown".into(),
                    accepted: true,
                    reason: "node not in graph".into(),
                },
                "shutdown accepted. node unreachable: node not in graph",
                Tone::Amber,
            ),
            (
                LifecycleState::Unreachable {
                    transition: "shutdown".into(),
                    accepted: false,
                    reason: "node not in graph".into(),
                },
                "shutdown rejected. node unreachable: node not in graph",
                Tone::Amber,
            ),
            (
                LifecycleState::TimedOut {
                    transition: "activate".into(),
                },
                "activate timed out. State unknown",
                Tone::Amber,
            ),
            (
                LifecycleState::Failed {
                    operation: LifecycleOperation::GetAvailableTransitions,
                    reason: "service exploded".into(),
                },
                "Get available transitions failed: service exploded",
                Tone::Coral,
            ),
        ] {
            assert_eq!(state.display(), display, "{state:?}");
            assert_eq!(state.tone(), tone, "{state:?}");
        }
        assert_eq!(LifecycleState::default(), LifecycleState::NoSelection);
        assert_eq!(Lifecycle::default().state, LifecycleState::NoSelection);
        for (operation, name, request) in [
            (
                LifecycleOperation::GetState,
                "Get state",
                "get_lifecycle_state",
            ),
            (
                LifecycleOperation::GetAvailableTransitions,
                "Get available transitions",
                "get_available_transitions",
            ),
            (
                LifecycleOperation::ChangeState,
                "Change state",
                "change_lifecycle_state",
            ),
        ] {
            assert_eq!(operation.name(), name);
            assert_eq!(operation.request(), request);
            assert_eq!(LifecycleOperation::from_request(request), Some(operation));
        }
        assert_eq!(LifecycleOperation::from_request("sample"), None);
        // The requested field and the observed field have their own words.
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        lifecycle.apply(request(1)).unwrap();
        let requested_field = lifecycle.requested.clone().unwrap();
        for (result, display) in [
            (RequestResult::Requested, "configure requested"),
            (RequestResult::Accepted, "configure accepted"),
            (RequestResult::Rejected, "configure rejected"),
            (RequestResult::TimedOut, "configure timed out"),
        ] {
            let field = rosm_workbench::state::RequestedTransition {
                result,
                ..requested_field.clone()
            };
            assert_eq!(field.display(), display);
        }
        for (observed, display) in [
            (Observed::Reading, "reading state…"),
            (Observed::State("inactive".into()), "inactive"),
            (
                Observed::Unreachable("node not in graph".into()),
                "node unreachable: node not in graph",
            ),
            (Observed::Unknown, "State unknown"),
        ] {
            assert_eq!(observed.display(), display);
        }
    }

    #[test]
    fn selecting_a_node_discovers_its_state_and_its_transitions() {
        let mut lifecycle = Lifecycle::default();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Requested(LifecycleRequest::Refresh)),
            Err(NO_LIFECYCLE_NODE.into())
        );
        assert_eq!(NO_LIFECYCLE_NODE, "Select a node to inspect its lifecycle");
        assert_eq!(
            lifecycle.apply(LifecycleInput::Selected(node())),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(lifecycle.state, LifecycleState::Discovering);
        assert_eq!(lifecycle.state.display(), "Discovering lifecycle…");
        assert_eq!(lifecycle.pending(), Some(LifecycleOperation::GetState));
        assert_eq!(lifecycle.node.as_ref(), Some(&node()));
        assert_eq!(lifecycle.managed, None);
        // The state answer keeps discovering until the transitions are read.
        assert_eq!(
            lifecycle.apply(state(true, Some(label(1, "unconfigured")))),
            Ok(Some(LifecycleOperation::GetAvailableTransitions))
        );
        assert_eq!(lifecycle.state.display(), "Discovering lifecycle…");
        assert_eq!(lifecycle.managed, Some(true));
        assert_eq!(current(&lifecycle), Some("unconfigured"));
        assert_eq!(
            lifecycle.pending(),
            Some(LifecycleOperation::GetAvailableTransitions)
        );
        assert_eq!(
            lifecycle.apply(transitions(unconfigured_transitions())),
            Ok(None)
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Ready {
                state: "unconfigured".into()
            }
        );
        assert_eq!(lifecycle.state.display(), "unconfigured");
        assert_eq!(lifecycle.state.tone(), Tone::Plain);
        assert_eq!(lifecycle.pending(), None);
        assert_eq!(offered(&lifecycle), ["configure", "shutdown"]);
        assert_eq!(lifecycle.transitions[0].goal.label, "configuring");
        assert_eq!(requested(&lifecycle), None);
        assert_eq!(observed(&lifecycle), None);
        assert_eq!(
            lifecycle.endpoint.as_ref().map(|e| e.display()),
            Some("/lc_talker, /lc_talker/get_available_transitions, observed at 7 ns".into())
        );
        // A transition state is shown as the node's own label too.
        let lifecycle = ready((10, "configuring"), vec![]);
        assert_eq!(lifecycle.state.display(), "configuring");
    }

    #[test]
    fn a_node_without_lifecycle_services_is_not_managed() {
        let mut lifecycle = Lifecycle::default();
        lifecycle.apply(LifecycleInput::Selected(node())).unwrap();
        assert_eq!(lifecycle.apply(state(false, None)), Ok(None));
        assert_eq!(lifecycle.state, LifecycleState::NotManaged);
        assert_eq!(lifecycle.state.display(), "Not a managed node");
        assert_eq!(lifecycle.state.tone(), Tone::Muted);
        assert_eq!(lifecycle.managed, Some(false));
        assert_eq!(current(&lifecycle), None);
        assert!(lifecycle.transitions.is_empty());
        assert_eq!(lifecycle.pending(), None);
        // No made-up state and no transition: a request is refused.
        assert_eq!(lifecycle.apply(request(1)), Err(NOT_A_MANAGED_NODE.into()));
        assert_eq!(NOT_A_MANAGED_NODE, "Not a managed node");
        assert_eq!(lifecycle.state.display(), "Not a managed node");
        // Refresh reads again, because a node can become managed later.
        assert_eq!(
            lifecycle.apply(LifecycleInput::Requested(LifecycleRequest::Refresh)),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(lifecycle.state.display(), "Discovering lifecycle…");
        assert_eq!(lifecycle.managed, None);
    }

    #[test]
    fn a_second_request_while_one_is_pending_is_refused() {
        assert_eq!(
            LIFECYCLE_OPERATION_PENDING,
            "A lifecycle operation is already pending"
        );
        let mut lifecycle = Lifecycle::default();
        lifecycle.apply(LifecycleInput::Selected(node())).unwrap();
        for input in [
            LifecycleInput::Requested(LifecycleRequest::Refresh),
            request(1),
        ] {
            assert_eq!(
                lifecycle.apply(input),
                Err(LIFECYCLE_OPERATION_PENDING.into())
            );
            assert_eq!(lifecycle.state.display(), "Discovering lifecycle…");
        }
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        assert_eq!(
            lifecycle.apply(request(1)),
            Ok(Some(LifecycleOperation::ChangeState))
        );
        assert_eq!(lifecycle.state.display(), "configure requested");
        assert_eq!(
            lifecycle.apply(request(5)),
            Err(LIFECYCLE_OPERATION_PENDING.into())
        );
        assert_eq!(
            lifecycle.apply(LifecycleInput::Requested(LifecycleRequest::Refresh)),
            Err(LIFECYCLE_OPERATION_PENDING.into())
        );
        assert_eq!(lifecycle.state.display(), "configure requested");
        assert_eq!(lifecycle.pending(), Some(LifecycleOperation::ChangeState));
        // The read-back after the answer is pending too.
        assert_eq!(
            lifecycle.apply(changed(true)),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(
            lifecycle.apply(request(5)),
            Err(LIFECYCLE_OPERATION_PENDING.into())
        );
        assert_eq!(
            lifecycle.state.display(),
            "configure accepted. reading state…"
        );
        // A transition the node does not offer is refused by name.
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        assert_eq!(
            lifecycle.apply(request(3)),
            Err("No transition 3 offered by /lc_talker".into())
        );
        assert_eq!(lifecycle.state.display(), "unconfigured");
    }

    #[test]
    fn an_accepted_transition_shows_the_requested_and_the_observed_result_separately() {
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        assert_eq!(
            lifecycle.apply(request(1)),
            Ok(Some(LifecycleOperation::ChangeState))
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Transitioning {
                transition: "configure".into()
            }
        );
        assert_eq!(lifecycle.state.display(), "configure requested");
        assert_eq!(requested(&lifecycle), Some("configure requested".into()));
        assert_eq!(observed(&lifecycle), None);
        assert_eq!(
            lifecycle.requested.as_ref().map(|r| r.goal.label.as_str()),
            Some("configuring")
        );
        // The node's answer is the requested result. The observed result is
        // the state read back afterwards, never the request.
        assert_eq!(
            lifecycle.apply(changed(true)),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Observing {
                transition: "configure".into(),
                accepted: true
            }
        );
        assert_eq!(
            lifecycle.state.display(),
            "configure accepted. reading state…"
        );
        assert_eq!(requested(&lifecycle), Some("configure accepted".into()));
        assert_eq!(observed(&lifecycle), Some("reading state…".into()));
        assert_eq!(
            lifecycle.endpoint.as_ref().map(|e| e.service.as_str()),
            Some("/lc_talker/change_state")
        );
        assert_eq!(
            lifecycle.apply(state(true, Some(label(2, "inactive")))),
            Ok(Some(LifecycleOperation::GetAvailableTransitions))
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Accepted {
                transition: "configure".into(),
                state: "inactive".into()
            }
        );
        assert_eq!(
            lifecycle.state.display(),
            "configure accepted. observed inactive"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Plain);
        assert_eq!(requested(&lifecycle), Some("configure accepted".into()));
        assert_eq!(observed(&lifecycle), Some("inactive".into()));
        assert_eq!(current(&lifecycle), Some("inactive"));
        assert_eq!(
            lifecycle.endpoint.as_ref().map(|e| e.service.as_str()),
            Some("/lc_talker/get_state")
        );
        // The transitions are read again for the new state and the result stays.
        assert_eq!(
            lifecycle.apply(transitions(inactive_transitions())),
            Ok(None)
        );
        assert_eq!(
            lifecycle.state.display(),
            "configure accepted. observed inactive"
        );
        assert_eq!(offered(&lifecycle), ["cleanup", "activate", "shutdown"]);
        assert_eq!(lifecycle.pending(), None);
    }

    #[test]
    fn an_accepted_transition_with_an_unexpected_observed_state_stays_accepted_with_both_words() {
        let mut lifecycle = ready((2, "inactive"), inactive_transitions());
        lifecycle.apply(request(3)).unwrap();
        lifecycle.apply(changed(true)).unwrap();
        // The callback failed after acceptance: the node is inactive again.
        assert_eq!(
            lifecycle.apply(state(true, Some(label(2, "inactive")))),
            Ok(Some(LifecycleOperation::GetAvailableTransitions))
        );
        assert_eq!(
            lifecycle.state.display(),
            "activate accepted. observed inactive"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Plain);
        assert_eq!(requested(&lifecycle), Some("activate accepted".into()));
        assert_eq!(observed(&lifecycle), Some("inactive".into()));
        // The goal state stays next to it so the gap is readable.
        assert_eq!(
            lifecycle.requested.as_ref().map(|r| r.goal.label.as_str()),
            Some("activating")
        );
    }

    #[test]
    fn a_rejected_transition_stays_visible_until_the_next_request_or_refresh() {
        // The list is stale: the node is active and refuses activate itself.
        let mut lifecycle = ready((3, "active"), inactive_transitions());
        lifecycle.apply(request(3)).unwrap();
        assert_eq!(
            lifecycle.apply(changed(false)),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(
            lifecycle.state.display(),
            "activate rejected. reading state…"
        );
        assert_eq!(requested(&lifecycle), Some("activate rejected".into()));
        assert_eq!(
            lifecycle.apply(state(true, Some(label(3, "active")))),
            Ok(Some(LifecycleOperation::GetAvailableTransitions))
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Rejected {
                transition: "activate".into(),
                state: "active".into()
            }
        );
        assert_eq!(
            lifecycle.state.display(),
            "activate rejected. observed active"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Amber);
        assert_eq!(observed(&lifecycle), Some("active".into()));
        // The transitions refresh does not hide the rejection.
        assert_eq!(lifecycle.apply(transitions(active_transitions())), Ok(None));
        assert_eq!(
            lifecycle.state.display(),
            "activate rejected. observed active"
        );
        assert_eq!(offered(&lifecycle), ["deactivate", "shutdown"]);
        // Neither does a late completion with nothing pending.
        let before = lifecycle.clone();
        assert_eq!(lifecycle.apply(changed(true)), Ok(None));
        assert_eq!(lifecycle, before);
        // The next transition request replaces it.
        let mut next = lifecycle.clone();
        next.apply(request(4)).unwrap();
        assert_eq!(next.state.display(), "deactivate requested");
        assert_eq!(requested(&next), Some("deactivate requested".into()));
        assert_eq!(observed(&next), None);
        // Refresh lifecycle clears it and reads the state and the transitions.
        assert_eq!(
            lifecycle.apply(LifecycleInput::Requested(LifecycleRequest::Refresh)),
            Ok(Some(LifecycleOperation::GetState))
        );
        assert_eq!(lifecycle.state.display(), "Discovering lifecycle…");
        assert_eq!(requested(&lifecycle), None);
        assert_eq!(observed(&lifecycle), None);
        assert_eq!(lifecycle.node.as_ref(), Some(&node()));
        lifecycle
            .apply(state(true, Some(label(3, "active"))))
            .unwrap();
        lifecycle.apply(transitions(active_transitions())).unwrap();
        assert_eq!(lifecycle.state.display(), "active");
    }

    #[test]
    fn a_read_back_that_finds_no_node_is_unreachable_and_never_finalized() {
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        lifecycle.apply(request(5)).unwrap();
        lifecycle.apply(changed(true)).unwrap();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Completed(
                LifecycleCompletion::Unreachable {
                    reason: "node not in graph".into()
                }
            )),
            Ok(None)
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Unreachable {
                transition: "shutdown".into(),
                accepted: true,
                reason: "node not in graph".into()
            }
        );
        assert_eq!(
            lifecycle.state.display(),
            "shutdown accepted. node unreachable: node not in graph"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Amber);
        assert_eq!(requested(&lifecycle), Some("shutdown accepted".into()));
        assert_eq!(
            observed(&lifecycle),
            Some("node unreachable: node not in graph".into())
        );
        // The state is unknown: the last observed word is not kept as current.
        assert_eq!(current(&lifecycle), None);
        assert!(lifecycle.transitions.is_empty());
        assert_eq!(lifecycle.pending(), None);
        assert!(!format!("{lifecycle:?}").contains("finalized"));
        // Finalized is an observation: the node reports it after a shutdown.
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        lifecycle.apply(request(5)).unwrap();
        lifecycle.apply(changed(true)).unwrap();
        lifecycle
            .apply(state(true, Some(label(4, "finalized"))))
            .unwrap();
        assert_eq!(
            lifecycle.state.display(),
            "shutdown accepted. observed finalized"
        );
        // A node that vanished during discovery is a failed read, not a state.
        let mut lifecycle = Lifecycle::default();
        lifecycle.apply(LifecycleInput::Selected(node())).unwrap();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Completed(
                LifecycleCompletion::Unreachable {
                    reason: "node not in graph".into()
                }
            )),
            Ok(None)
        );
        assert_eq!(
            lifecycle.state.display(),
            "Get state failed: node unreachable: node not in graph"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Coral);
    }

    #[test]
    fn a_timeout_shows_state_unknown_and_is_never_a_success() {
        let mut lifecycle = ready((2, "inactive"), inactive_transitions());
        lifecycle.apply(request(3)).unwrap();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Completed(LifecycleCompletion::TimedOut {
                reason: "lifecycle service did not answer".into()
            })),
            Ok(None)
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::TimedOut {
                transition: "activate".into()
            }
        );
        assert_eq!(
            lifecycle.state.display(),
            "activate timed out. State unknown"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Amber);
        assert_eq!(requested(&lifecycle), Some("activate timed out".into()));
        assert_eq!(observed(&lifecycle), Some("State unknown".into()));
        assert_eq!(current(&lifecycle), None);
        assert_eq!(lifecycle.pending(), None);
        // A read-back that times out keeps the node's own answer in the
        // requested field and still shows the state unknown.
        let mut lifecycle = ready((2, "inactive"), inactive_transitions());
        lifecycle.apply(request(3)).unwrap();
        lifecycle.apply(changed(true)).unwrap();
        lifecycle
            .apply(LifecycleInput::Completed(LifecycleCompletion::TimedOut {
                reason: "lifecycle service did not answer".into(),
            }))
            .unwrap();
        assert_eq!(
            lifecycle.state.display(),
            "activate timed out. State unknown"
        );
        assert_eq!(requested(&lifecycle), Some("activate accepted".into()));
        assert_eq!(observed(&lifecycle), Some("State unknown".into()));
        // A discovery that times out is a failed read with the worker's reason.
        let mut lifecycle = Lifecycle::default();
        lifecycle.apply(LifecycleInput::Selected(node())).unwrap();
        lifecycle
            .apply(LifecycleInput::Completed(LifecycleCompletion::TimedOut {
                reason: "lifecycle service not available; state unknown".into(),
            }))
            .unwrap();
        assert_eq!(
            lifecycle.state.display(),
            "Get state failed: lifecycle service not available; state unknown"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Coral);
    }

    #[test]
    fn a_failure_keeps_the_original_reason_and_names_the_operation() {
        let mut lifecycle = Lifecycle::default();
        lifecycle.apply(LifecycleInput::Selected(node())).unwrap();
        lifecycle
            .apply(state(true, Some(label(1, "unconfigured"))))
            .unwrap();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Completed(LifecycleCompletion::Failed {
                reason: "service exploded".into()
            })),
            Ok(None)
        );
        assert_eq!(
            lifecycle.state,
            LifecycleState::Failed {
                operation: LifecycleOperation::GetAvailableTransitions,
                reason: "service exploded".into()
            }
        );
        assert_eq!(
            lifecycle.state.display(),
            "Get available transitions failed: service exploded"
        );
        assert_eq!(lifecycle.state.tone(), Tone::Coral);
        assert_eq!(lifecycle.pending(), None);
        // Refresh is the way out of a failed read.
        assert_eq!(
            lifecycle.apply(LifecycleInput::Requested(LifecycleRequest::Refresh)),
            Ok(Some(LifecycleOperation::GetState))
        );
        // A failed change keeps the request words next to the failure.
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        lifecycle.apply(request(1)).unwrap();
        lifecycle
            .apply(LifecycleInput::Completed(LifecycleCompletion::Failed {
                reason: "stale identity".into(),
            }))
            .unwrap();
        assert_eq!(
            lifecycle.state.display(),
            "Change state failed: stale identity"
        );
        assert_eq!(requested(&lifecycle), Some("configure requested".into()));
        // An answer for another operation is a failure and an error.
        let mut lifecycle = ready((1, "unconfigured"), unconfigured_transitions());
        lifecycle.apply(request(1)).unwrap();
        assert!(
            lifecycle
                .apply(transitions(unconfigured_transitions()))
                .is_err()
        );
        assert!(
            lifecycle
                .state
                .display()
                .starts_with("Change state failed: ")
        );
    }

    #[test]
    fn clearing_returns_to_no_selection_and_disconnect_clears_the_workbench_state() {
        let mut lifecycle = ready((2, "inactive"), inactive_transitions());
        lifecycle.apply(request(3)).unwrap();
        lifecycle.apply(changed(false)).unwrap();
        assert_eq!(lifecycle.apply(LifecycleInput::Cleared), Ok(None));
        assert_eq!(lifecycle, Lifecycle::default());
        assert_eq!(
            lifecycle.state.display(),
            "Select a node to inspect its lifecycle"
        );
        assert!(lifecycle.node.is_none());
        assert!(lifecycle.transitions.is_empty());
        assert_eq!(requested(&lifecycle), None);
        assert_eq!(observed(&lifecycle), None);
        assert!(lifecycle.endpoint.is_none());
        assert_eq!(lifecycle.pending(), None);
        // Disconnecting the observer clears the section on the workbench state.
        let mut state = WorkbenchState {
            lifecycle: ready((2, "inactive"), inactive_transitions()),
            ..Default::default()
        };
        state.disconnect("Observer exited");
        assert_eq!(state.lifecycle, Lifecycle::default());
    }

    #[test]
    fn a_completion_without_a_pending_operation_or_for_another_node_is_discarded() {
        let mut lifecycle = ready((2, "inactive"), inactive_transitions());
        let before = lifecycle.clone();
        assert_eq!(lifecycle.apply(changed(true)), Ok(None));
        assert_eq!(
            lifecycle.apply(state(true, Some(label(3, "active")))),
            Ok(None)
        );
        assert_eq!(lifecycle, before, "a late result changed the section");
        let mut lifecycle = Lifecycle::default();
        assert_eq!(
            lifecycle.apply(LifecycleInput::Completed(LifecycleCompletion::TimedOut {
                reason: "late".into()
            })),
            Ok(None)
        );
        assert_eq!(lifecycle, Lifecycle::default());
        let other = SelectedNode {
            name: "other".into(),
            namespace: "/ns".into(),
        };
        assert!(!before.is_selected(&other));
        assert!(before.is_selected(&node()));
    }

    #[test]
    fn no_lifecycle_input_changes_the_owned_run_state_and_no_owned_input_changes_the_lifecycle() {
        let mut state = WorkbenchState {
            owned: OwnedRun::Running,
            ..Default::default()
        };
        state
            .lifecycle
            .apply(LifecycleInput::Selected(node()))
            .unwrap();
        state
            .lifecycle
            .apply(self::state(true, Some(label(1, "unconfigured"))))
            .unwrap();
        state
            .lifecycle
            .apply(transitions(unconfigured_transitions()))
            .unwrap();
        state.lifecycle.apply(request(5)).unwrap();
        state.lifecycle.apply(changed(true)).unwrap();
        state
            .lifecycle
            .apply(self::state(true, Some(label(4, "finalized"))))
            .unwrap();
        assert_eq!(
            state.lifecycle.state.display(),
            "shutdown accepted. observed finalized"
        );
        // An observed finalized lifecycle is not a stopped process.
        assert_eq!(state.owned, OwnedRun::Running);
        assert_eq!(state.owned.display(), "Owned program active");
        assert!(state.can_stop());
        // Stop owned run and the owned-run table never touch the lifecycle.
        let lifecycle = state.lifecycle.clone();
        state.owned = state
            .owned
            .clone()
            .apply(OwnedInput::StopRequested)
            .unwrap();
        assert_eq!(state.owned.display(), "Stopping owned execution…");
        state.owned = state
            .owned
            .clone()
            .apply(OwnedInput::Finished {
                kind: "program".into(),
                exit: Some(0),
                stop_requested: false,
            })
            .unwrap();
        assert_eq!(
            state.owned,
            OwnedRun::Finished {
                kind: "program".into(),
                exit: Some(0),
                stop_requested: false,
            }
        );
        assert_eq!(state.lifecycle, lifecycle);
    }

    #[test]
    fn the_lifecycle_status_node_reads_the_display_string() {
        let state = WorkbenchState {
            lifecycle: ready((2, "inactive"), inactive_transitions()),
            ..Default::default()
        };
        let [owned, world, parameters, lifecycle] = state.status_nodes();
        assert_eq!(owned.id, "owned-run-status");
        assert_eq!(world.id, "world-status");
        assert_eq!(parameters.id, "parameter-status");
        assert_eq!(lifecycle.id, "lifecycle-status");
        assert_eq!(lifecycle.label, state.lifecycle.state.display());
        assert_eq!(lifecycle.label, "inactive");
        assert_eq!(lifecycle.tone, Tone::Plain);
        let [_, _, _, none] = WorkbenchState::default().status_nodes();
        assert_eq!(none.label, "Select a node to inspect its lifecycle");
        assert_eq!(none.tone, Tone::Muted);
    }
}

// The workbench development document holds the lifecycle state table and the
// field words. Every string comes from the code, so the table cannot drift
// from it (#81).
mod lifecycle_table_document {
    use rosm_workbench::state::{
        LifecycleLabel, LifecycleOperation, LifecycleState, Observed, RequestResult,
        RequestedTransition,
    };

    fn section() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        document
            .split("## Managed lifecycle of a selected node")
            .nth(1)
            .expect("section \"Managed lifecycle of a selected node\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn every_lifecycle_display_string_and_tone_is_a_row_in_the_table() {
        let section = section();
        let operation = LifecycleOperation::GetAvailableTransitions;
        let transition = || "{transition}".to_string();
        let state = || "{state}".to_string();
        let reason = || "{reason}".to_string();
        let rows = [
            LifecycleState::NoSelection,
            LifecycleState::Discovering,
            LifecycleState::NotManaged,
            LifecycleState::Ready { state: state() },
            LifecycleState::Transitioning {
                transition: transition(),
            },
            LifecycleState::Observing {
                transition: transition(),
                accepted: true,
            },
            LifecycleState::Observing {
                transition: transition(),
                accepted: false,
            },
            LifecycleState::Accepted {
                transition: transition(),
                state: state(),
            },
            LifecycleState::Rejected {
                transition: transition(),
                state: state(),
            },
            LifecycleState::Unreachable {
                transition: transition(),
                accepted: true,
                reason: reason(),
            },
            LifecycleState::Unreachable {
                transition: transition(),
                accepted: false,
                reason: reason(),
            },
            LifecycleState::TimedOut {
                transition: transition(),
            },
            LifecycleState::Failed {
                operation,
                reason: reason(),
            },
        ];
        assert_eq!(rows.len(), 13);
        for row in rows {
            let mut display = row.display().replace(operation.name(), "{operation}");
            // The answer word is the placeholder in the two states that show
            // the node's answer next to the read-back.
            if matches!(
                row,
                LifecycleState::Observing { .. } | LifecycleState::Unreachable { .. }
            ) {
                display = display
                    .replace("} accepted. ", "} {accepted or rejected}. ")
                    .replace("} rejected. ", "} {accepted or rejected}. ");
            }
            let cell = format!("| {display} |");
            let found = section.lines().find(|line| {
                line.contains(&cell) && line.contains(&format!("| {} |", row.tone().name()))
            });
            assert!(
                found.is_some(),
                "no table row holds {display:?} with the tone {:?}",
                row.tone().name()
            );
        }
        let goal = LifecycleLabel {
            id: 0,
            label: "{goal}".into(),
        };
        for result in [
            RequestResult::Requested,
            RequestResult::Accepted,
            RequestResult::Rejected,
            RequestResult::TimedOut,
        ] {
            let field = RequestedTransition {
                transition: "{transition}".into(),
                goal: goal.clone(),
                result,
            };
            let cell = format!("`{}`", field.display());
            assert!(section.contains(&cell), "the section names {cell}");
        }
        for observed in [
            Observed::Reading,
            Observed::State("{state}".into()),
            Observed::Unreachable("{reason}".into()),
            Observed::Unknown,
        ] {
            let cell = format!("`{}`", observed.display());
            assert!(section.contains(&cell), "the section names {cell}");
        }
        for operation in LifecycleOperation::ALL {
            assert!(
                section.contains(&format!("`{}`", operation.request())),
                "the section names the request {}",
                operation.request()
            );
            assert!(
                section.contains(&format!("`{}`", operation.name())),
                "the section names the operation word {}",
                operation.name()
            );
        }
        assert!(section.contains("A lifecycle operation is already pending"));
        assert!(section.contains("`lifecycle-status`"));
        assert!(section.contains("`external or unknown ownership`"));
    }
}

// The arguments field under the selected program (#89). The splitter, the
// row builder and the field label are pure functions in the state module, so
// the view and the tests read one source. Every string is checked against the
// Packages view section of the development document.
mod program_arguments {
    use rosm_workbench::state::{
        ARGUMENTS_UNBALANCED_QUOTE, NO_ARGUMENTS, ProgramArguments, ProgramIdentity,
        SelectedEntryPoint, USE_SIM_TIME_ARGUMENTS, WorkbenchState, argument_row,
        arguments_field_label, join_arguments, quote_argument, split_arguments,
    };
    use serde_json::json;

    fn words(text: &str) -> Vec<String> {
        split_arguments(text).unwrap_or_else(|e| panic!("{text:?}: {e}"))
    }

    #[test]
    fn plain_words_split_on_whitespace() {
        assert_eq!(
            words("--ros-args -p rate:=10"),
            ["--ros-args", "-p", "rate:=10"]
        );
        assert_eq!(words("a\tb  c"), ["a", "b", "c"]);
    }

    #[test]
    fn single_quotes_keep_everything_literal() {
        assert_eq!(words("'a b' 'c\\d' '$HOME'"), ["a b", "c\\d", "$HOME"]);
        assert_eq!(words("'it''s'"), ["its"]);
    }

    #[test]
    fn double_quotes_keep_spaces_and_allow_escaped_quotes_and_backslashes() {
        assert_eq!(words("\"a b\" \"say \\\"hi\\\"\""), ["a b", "say \"hi\""]);
        assert_eq!(words("\"back\\\\slash\""), ["back\\slash"]);
        // A backslash before any other character stays a backslash.
        assert_eq!(words("\"x\\y\""), ["x\\y"]);
        assert_eq!(words("pre\"fix ed\"post"), ["prefix edpost"]);
    }

    #[test]
    fn a_backslash_outside_quotes_escapes_the_next_character() {
        assert_eq!(words("a\\ b c\\'d \\\"e"), ["a b", "c'd", "\"e"]);
        assert_eq!(words("\\\\"), ["\\"]);
    }

    #[test]
    fn nothing_is_expanded() {
        assert_eq!(
            words("$HOME ~ * ~/x $(pwd) `ls`"),
            ["$HOME", "~", "*", "~/x", "$(pwd)", "`ls`"]
        );
    }

    #[test]
    fn an_empty_text_and_trailing_whitespace_give_no_arguments() {
        assert_eq!(words(""), Vec::<String>::new());
        assert_eq!(words("   "), Vec::<String>::new());
        assert_eq!(words("a b  "), ["a", "b"]);
        assert_eq!(words("  a"), ["a"]);
    }

    #[test]
    fn an_empty_quoted_string_is_one_empty_argument() {
        assert_eq!(words("'' \"\" a"), ["", "", "a"]);
    }

    #[test]
    fn an_unbalanced_quote_is_the_one_error() {
        assert_eq!(ARGUMENTS_UNBALANCED_QUOTE, "Arguments: unbalanced quote");
        for text in ["'a", "a \"b c", "a 'b' \"", "\"a\\\"", "it's"] {
            assert_eq!(
                split_arguments(text),
                Err(ARGUMENTS_UNBALANCED_QUOTE),
                "{text:?}"
            );
        }
        // A trailing backslash outside quotes is a literal backslash, not an
        // unbalanced quote.
        assert_eq!(words("a\\"), ["a\\"]);
    }

    #[test]
    fn joining_a_vector_round_trips_through_the_splitter() {
        let vectors: [&[&str]; 5] = [
            &[],
            &["--ros-args", "--remap", "turtle1/cmd_vel:=turtle2/cmd_vel"],
            &["a b", "it's", "say \"hi\"", ""],
            &["$HOME", "~", "*", "back\\slash"],
            &["tab\there", "new\nline"],
        ];
        for vector in vectors {
            let vector: Vec<String> = vector.iter().map(|s| s.to_string()).collect();
            let text = join_arguments(&vector);
            assert_eq!(words(&text), vector, "{text:?}");
        }
        assert_eq!(join_arguments(&["a".into(), "b c".into()]), "a 'b c'");
        assert_eq!(join_arguments(&[]), "");
    }

    /// One quoter serves the startup prefill of the field and the Runs line:
    /// both texts split back into the vector, and the line is the field text
    /// after its prefix, so the two call sites cannot drift. A `<redacted>`
    /// entry, `$HOME` and `*` are written as they are, because the splitter
    /// expands nothing.
    #[test]
    fn one_quoter_round_trips_the_field_text_and_the_runs_line() {
        use rosm_workbench::run_record::arguments_line;
        let vector: Vec<String> = [
            "a b",
            "tab\there",
            "it's",
            "say \"hi\"",
            "back\\slash",
            "",
            "$HOME",
            "*",
            "<redacted>",
        ]
        .iter()
        .map(|s| s.to_string())
        .collect();
        let text = join_arguments(&vector);
        assert_eq!(words(&text), vector, "{text:?}");
        let line = arguments_line(&vector);
        let line_text = line.strip_prefix("Arguments: ").unwrap();
        assert_eq!(words(line_text), vector, "{line:?}");
        assert_eq!(line_text, text);
        assert_eq!(
            text,
            "'a b' 'tab\there' 'it'\\''s' 'say \"hi\"' 'back\\slash' '' $HOME * <redacted>"
        );
        for (argument, quoted) in [
            ("plain", "plain"),
            ("", "''"),
            ("a b", "'a b'"),
            ("it's", "'it'\\''s'"),
            ("<redacted>", "<redacted>"),
        ] {
            assert_eq!(quote_argument(argument), quoted);
        }
    }

    #[test]
    fn each_argument_is_one_row_with_its_index() {
        assert_eq!(argument_row(1, "--ros-args"), "1: --ros-args");
        assert_eq!(argument_row(2, "a b"), "2: a b");
        let arguments = ProgramArguments::from_text("--ros-args 'a b'");
        assert_eq!(arguments.rows(), ["1: --ros-args", "2: a b"]);
        assert_eq!(
            ProgramArguments::from_text("'a").rows(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn the_text_is_the_source_and_the_vector_or_the_error_follows_it() {
        let arguments = ProgramArguments::from_text("--ros-args \"a b\"");
        assert_eq!(arguments.text, "--ros-args \"a b\"");
        assert_eq!(arguments.vector, ["--ros-args", "a b"]);
        assert_eq!(arguments.error, None);
        let broken = ProgramArguments::from_text("--ros-args \"a b");
        assert_eq!(broken.text, "--ros-args \"a b");
        assert_eq!(broken.vector, Vec::<String>::new());
        assert_eq!(broken.error.as_deref(), Some(ARGUMENTS_UNBALANCED_QUOTE));
        let from_vector = ProgramArguments::from_vector(vec!["a b".into(), "c".into()]);
        assert_eq!(from_vector.text, "'a b' c");
        assert_eq!(from_vector.vector, ["a b", "c"]);
        assert_eq!(ProgramArguments::default(), ProgramArguments::from_text(""));
    }

    #[test]
    fn the_field_is_labelled_for_the_selected_program() {
        assert_eq!(arguments_field_label("talker"), "Arguments for talker");
        let mut state = WorkbenchState::default();
        assert_eq!(state.program_name(), None);
        state.entrypoint = Some("/workspace/src/pkg/pkg/node.py".into());
        assert_eq!(state.program_name().as_deref(), Some("node.py"));
        state.selected_entry_point = Some(SelectedEntryPoint {
            package: "pkg".into(),
            name: "talker".into(),
        });
        assert_eq!(state.program_name().as_deref(), Some("talker"));
    }

    /// The identity the settings store keys the remembered text by: the
    /// package and name of an entry point, or the workspace-relative path of
    /// a file chosen with the picker (#91).
    #[test]
    fn the_program_identity_is_the_entry_point_or_the_workspace_relative_path() {
        let mut state = WorkbenchState::default();
        assert_eq!(state.program_identity(), None);
        state.workspace = Some(json!({"root": "/workspace"}));
        assert_eq!(state.program_identity(), None, "no program, no identity");
        state.entrypoint = Some("/workspace/src/pkg/pkg/node.py".into());
        assert_eq!(
            state.program_identity(),
            Some(ProgramIdentity::File {
                relative_path: "src/pkg/pkg/node.py".into()
            })
        );
        state.selected_entry_point = Some(SelectedEntryPoint {
            package: "pkg".into(),
            name: "talker".into(),
        });
        assert_eq!(
            state.program_identity(),
            Some(ProgramIdentity::EntryPoint {
                package: "pkg".into(),
                name: "talker".into()
            })
        );
        // A file outside the known root, or a program without a workspace,
        // has no identity, so nothing is read or written for it.
        state.selected_entry_point = None;
        state.entrypoint = Some("/elsewhere/node.py".into());
        assert_eq!(state.program_identity(), None);
        state.workspace = None;
        state.entrypoint = Some("/workspace/src/pkg/pkg/node.py".into());
        assert_eq!(state.program_identity(), None);
    }

    #[test]
    fn start_is_disabled_while_the_text_holds_an_unbalanced_quote() {
        let mut state = WorkbenchState::default();
        assert!(!state.can_start());
        state.build_ready = true;
        state.entrypoint = Some("/workspace/program.py".into());
        assert!(state.can_start());
        state.arguments = ProgramArguments::from_text("--name 'turtle");
        assert!(!state.can_start());
        state.arguments = ProgramArguments::from_text("--name 'turtle'");
        assert!(state.can_start());
        state.owned = rosm_workbench::state::OwnedRun::Running;
        assert!(!state.can_start());
    }

    #[test]
    fn the_strings_are_in_the_packages_section_and_the_design_record() {
        assert_eq!(NO_ARGUMENTS, "No arguments");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let section = document
            .split("## Packages view and entry points")
            .nth(1)
            .expect("section \"Packages view and entry points\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned();
        // Each string is a cell of the table, as in the other sections.
        for phrase in [
            format!("| {} |", arguments_field_label("{program}")),
            format!("| {NO_ARGUMENTS} |"),
            format!(
                "| {} |",
                argument_row(1, "{argument}").replacen('1', "{index}", 1)
            ),
            format!("| {ARGUMENTS_UNBALANCED_QUOTE} |"),
            format!("| {USE_SIM_TIME_ARGUMENTS} |"),
            "`WorkbenchState::prefill_sim_time`".into(),
            "`program-arguments`".into(),
            "`WorkbenchState::can_start`".into(),
            "`read_arguments`".into(),
            "`write_arguments`".into(),
            "`WorkbenchState::program_identity`".into(),
            "`quote_argument`".into(),
            "`PendingArguments`".into(),
            "when the field loses focus".into(),
            "when Start is pressed".into(),
            "when the program selection changes".into(),
            "when the workspace\nor the window closes".into(),
        ] {
            assert!(section.contains(&phrase), "the section names {phrase}");
        }
        let design = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DESIGN.md");
        let record = std::fs::read_to_string(&design).unwrap();
        for phrase in ["arguments field", NO_ARGUMENTS] {
            assert!(record.contains(phrase), "DESIGN.md names {phrase:?}");
        }
    }
}

// With a simulation open, the empty arguments field is filled once per
// selection with `use_sim_time` for a script or a console script (#194,
// spec #181); after that the field is the source of truth (#89).
mod sim_time_prefill {
    use rosm_workbench::state::{ProgramArguments, USE_SIM_TIME_ARGUMENTS, WorkbenchState, World};

    /// A paused simulation open beside the selected `program`.
    fn beside_simulation(program: &str) -> WorkbenchState {
        WorkbenchState {
            world: World::Paused,
            entrypoint: Some(program.into()),
            ..Default::default()
        }
    }

    #[test]
    fn an_empty_field_is_filled_once_for_a_script_and_for_a_console_script() {
        assert_eq!(USE_SIM_TIME_ARGUMENTS, "--ros-args -p use_sim_time:=true");
        for program in ["/ws/src/demo/demo.py", "/ws/src/demo/scripts/talker"] {
            let mut state = beside_simulation(program);
            assert!(state.prefill_sim_time(), "{program} is filled");
            assert_eq!(state.arguments.text, USE_SIM_TIME_ARGUMENTS);
            assert_eq!(
                state.arguments.vector,
                ["--ros-args", "-p", "use_sim_time:=true"]
            );
            assert!(!state.prefill_sim_time(), "{program} is filled once");
        }
    }

    #[test]
    fn a_field_with_text_is_left_alone() {
        let mut state = WorkbenchState {
            arguments: ProgramArguments::from_text("--token s3cret"),
            ..beside_simulation("/ws/src/demo/demo.py")
        };
        assert!(!state.prefill_sim_time());
        assert_eq!(state.arguments.text, "--token s3cret");
    }

    #[test]
    fn a_launch_file_is_never_filled() {
        let mut state = beside_simulation("/ws/src/demo/launch/sim.launch.py");
        assert!(!state.prefill_sim_time());
        assert_eq!(state.arguments.text, "");
    }

    #[test]
    fn without_a_simulation_nothing_is_filled() {
        let mut state = WorkbenchState {
            world: World::NotConfigured,
            ..beside_simulation("/ws/src/demo/demo.py")
        };
        assert!(!state.prefill_sim_time());
        assert_eq!(state.arguments.text, "");
    }

    #[test]
    fn the_field_cleared_by_the_student_is_not_refilled_for_the_same_selection() {
        let mut state = beside_simulation("/ws/src/demo/demo.py");
        assert!(state.prefill_sim_time());
        state.arguments = ProgramArguments::from_text("");
        assert!(!state.prefill_sim_time());
        assert_eq!(state.arguments.text, "");
    }

    /// The remembered text present at open decides the selection (review of
    /// spec #181, #194): clearing it afterwards never fills.
    #[test]
    fn clearing_a_remembered_field_after_open_does_not_fill() {
        let mut state = WorkbenchState {
            arguments: ProgramArguments::from_text("--token s3cret"),
            ..beside_simulation("/ws/src/demo/demo.py")
        };
        assert!(
            !state.prefill_sim_time(),
            "the remembered text is left alone"
        );
        state.arguments = ProgramArguments::from_text("");
        assert!(
            !state.prefill_sim_time(),
            "cleared since open, never filled"
        );
        assert_eq!(state.arguments.text, "");
    }

    #[test]
    fn a_new_selection_with_an_empty_field_is_filled_again() {
        let mut state = beside_simulation("/ws/src/demo/demo.py");
        assert!(state.prefill_sim_time());
        state.arguments = ProgramArguments::from_text("");
        state.entrypoint = Some("/ws/src/demo/other.py".into());
        assert!(state.prefill_sim_time());
        assert_eq!(state.arguments.text, USE_SIM_TIME_ARGUMENTS);
    }
}

// The window binary is `rosm2-app`; the bare `rosm2` name is reserved for the
// command line (#95). The usage string and every document name the binary
// through the one constant, so neither can drift.
mod window_binary {
    use rosm_workbench::state::{WINDOW_BINARY, usage};

    #[test]
    fn the_usage_string_names_the_window_binary() {
        assert_eq!(WINDOW_BINARY, "rosm2-app");
        assert!(usage().starts_with("rosm2-app [startup.json]\n"));
        assert!(!usage().contains("rosm2 "));
    }

    fn read(relative: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(relative);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn the_documents_name_the_window_binary_and_reserve_rosm2_for_the_command_line() {
        let workbench = read("../../docs/development/workbench.md");
        assert!(workbench.contains(&format!("binary `{WINDOW_BINARY}`")));
        assert!(workbench.contains(&format!("The window binary is named `{WINDOW_BINARY}`")));
        assert!(!workbench.contains("binary `rosm2`"));
        let validation = read("../../docs/development/local-validation.md");
        assert!(validation.contains(&format!("`target/debug/{WINDOW_BINARY}`")));
        assert!(!validation.contains("`target/debug/rosm2`"));
        let glossary = read("../../GLOSSARY.md");
        assert!(glossary.contains(&format!("**{WINDOW_BINARY}**:")));
        assert!(!glossary.contains("**rosm2**:"));
        let command_line = glossary
            .split("**Command line**:")
            .nth(1)
            .expect("glossary entry \"Command line\"")
            .split("\n\n")
            .next()
            .unwrap();
        assert!(command_line.contains(&format!("`{WINDOW_BINARY}`")));
        assert!(command_line.contains("`rosm2 open`"));
    }
}

// The repository is dual-licensed MIT or Apache-2.0 (#95): the two standard
// texts sit at the root, the README says so, and every crate manifest carries
// the license field.
mod dual_license {
    const LICENSE: &str = "MIT OR Apache-2.0";

    fn root() -> std::path::PathBuf {
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
    }

    fn read(relative: &str) -> String {
        let path = root().join(relative);
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn both_license_files_hold_the_standard_texts() {
        let mit = read("LICENSE-MIT");
        assert!(mit.contains("MIT License"));
        assert!(mit.contains(
            "Permission is hereby granted, free of charge, to any person obtaining a copy"
        ));
        assert!(mit.contains("THE SOFTWARE IS PROVIDED \"AS IS\", WITHOUT WARRANTY OF ANY KIND"));
        let apache = read("LICENSE-APACHE");
        assert!(apache.contains("Apache License"));
        assert!(apache.contains("Version 2.0, January 2004"));
        assert!(apache.contains("http://www.apache.org/licenses/"));
        assert!(apache.contains("Licensed under the Apache License, Version 2.0"));
    }

    #[test]
    fn the_readme_names_the_dual_license() {
        let readme = read("README.md");
        assert!(readme.contains(LICENSE));
        assert!(readme.contains("LICENSE-MIT"));
        assert!(readme.contains("LICENSE-APACHE"));
    }

    #[test]
    fn every_crate_manifest_carries_the_license_field() {
        let crates = std::fs::read_dir(root().join("crates")).unwrap();
        let mut seen = 0;
        for entry in crates {
            let manifest = entry.unwrap().path().join("Cargo.toml");
            if !manifest.is_file() {
                continue;
            }
            let text = std::fs::read_to_string(&manifest).unwrap();
            assert!(
                text.contains(&format!("license = \"{LICENSE}\"")),
                "{} lacks the license field",
                manifest.display()
            );
            seen += 1;
        }
        assert!(seen >= 5, "expected every workspace crate, saw {seen}");
    }
}

// The Terminal tab of the run-output region (#100): the tab row, the
// window strings and the terminal tokens come from the code, and the
// development document and the design record hold them.
mod console_session_document {
    use rosm_workbench::console::{
        CLOSE_SESSION_ACTION, CLOSE_WINDOW_BUTTONS, CLOSE_WINDOW_DETAIL, CLOSE_WINDOW_TITLE,
        CONSOLE_EMPTY_STATE, CONSOLE_EVIDENCE_LINE, CONSOLE_INDEX_FILE, CONSOLE_LOG_FILE,
        CONSOLE_STATUS_ID, CONTEXT_PATH_NAME, DEFAULT_SHELL, INHERITED_NAMES, NEW_SESSION_ACTION,
        PTY_OPEN_FAILED, RECORD_CREATE_FAILED, RECORD_SYNC_FAILED, RECORD_WRITE_FAILED,
        SELECTION_STATUS, TERMINAL_BOLD_WEIGHT, TERMINAL_ENVIRONMENT, TERMINAL_FONT_SIZE,
        TERMINAL_GROUP_ID, TERMINAL_GROUP_LABEL, TERMINAL_LINE_HEIGHT, TERMINAL_START_FAILED,
        USER_ZDOTDIR_NAME, ZSH_SHIM_DIRECTORY, ZSH_SHIM_FILES, ZSH_SHIM_WRITE_FAILED,
        console_message, selection_status,
    };
    use rosm_workbench::layout::OutputTab;
    use rosm_workbench::state::{
        CONSOLE_NEEDS_RUNTIME, CONSOLE_SESSION_OPEN, ConsoleSession, NO_CONSOLE_SESSION_TO_CLOSE,
        OwnedFailure, StopPhase, Tone,
    };
    use rosm_workbench::tokens;

    fn section() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        document
            .split("## Console session")
            .nth(1)
            .expect("section \"Console session\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned()
    }

    fn design_record() -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../DESIGN.md");
        std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
    }

    #[test]
    fn the_tab_row_has_one_tab_per_output_source_and_terminal() {
        let labels: Vec<&str> = OutputTab::ALL.iter().map(|tab| tab.label()).collect();
        assert_eq!(
            labels,
            ["Program", "/rosout", "Simulation", "Workbench", "Terminal"]
        );
        assert_eq!(OutputTab::Terminal.id(), "output-tab-terminal");
        assert_eq!(OutputTab::default(), OutputTab::Program);
    }

    #[test]
    fn the_development_document_holds_the_state_table_and_every_string() {
        let section = section();
        let states = [
            (ConsoleSession::Absent, Tone::Muted),
            (ConsoleSession::Starting, Tone::Plain),
            (ConsoleSession::Live, Tone::Plain),
            (ConsoleSession::Closing(StopPhase::Graceful), Tone::Plain),
            (ConsoleSession::Closing(StopPhase::Terminate), Tone::Amber),
            (ConsoleSession::Closing(StopPhase::Kill), Tone::Amber),
            (
                ConsoleSession::Failed(OwnedFailure::CleanupRequested),
                Tone::Coral,
            ),
            (
                ConsoleSession::Failed(OwnedFailure::UnresolvedAfterKill),
                Tone::Coral,
            ),
        ];
        for (state, tone) in states {
            assert_eq!(state.tone(), tone, "{state:?}");
            let row = format!("| {} | {} |", state.display(), tone.name());
            assert!(section.contains(&row), "missing row {row:?}");
        }
        for row in [
            "| Shell exited with status {code} | muted |",
            "| Shell exited with status {code} | amber |",
            "| Shell ended by signal {number} | amber |",
            "| Shell exited; status unknown | amber |",
        ] {
            assert!(section.contains(row), "missing row {row:?}");
        }
        let mut phrases = vec![
            CONSOLE_SESSION_OPEN,
            NO_CONSOLE_SESSION_TO_CLOSE,
            CONSOLE_NEEDS_RUNTIME,
            CLOSE_WINDOW_TITLE,
            CLOSE_WINDOW_DETAIL,
            CLOSE_SESSION_ACTION,
            NEW_SESSION_ACTION,
            TERMINAL_GROUP_LABEL,
            TERMINAL_GROUP_ID,
            CONSOLE_STATUS_ID,
            DEFAULT_SHELL,
            "`workers/console_session.py`",
            "`console_session`",
            "SIGHUP",
            "`rosm2`",
            "`ROSM2_SELECTION`",
            "`ROS_LOG_DIR`",
            "xterm-256color",
            "ADR 0004",
            "`encode_key`",
            "`shell_command`",
            "`workbench-run.json`",
            "`console-{unix ns}-{seq}`",
            // The record of the session (#101): the files, the index
            // fields, the seams and the empty state.
            CONSOLE_EMPTY_STATE,
            CONSOLE_LOG_FILE,
            CONSOLE_INDEX_FILE,
            "`sequence`",
            "`offset`",
            "`length`",
            "`monotonic_ns`",
            "`CLOCK_MONOTONIC`",
            "`take_output`",
            "`Recorder`",
            "`strip_escapes`",
            "A live run cannot be deleted",
        ];
        phrases.extend(CLOSE_WINDOW_BUTTONS);
        // Selection, copy and paste (#102).
        phrases.extend([
            "Cmd-C",
            "Cmd-V",
            "double click",
            "`CSI 200 ~`",
            "`CSI 201 ~`",
            "`paste_bytes`",
            "`Screen`",
            "`selected_text`",
            SELECTION_STATUS,
        ]);
        assert_eq!(selection_status("ab"), SELECTION_STATUS.replace("{n}", "2"));
        // The zsh startup shim and the terminal typography (#94, #96).
        phrases.extend([
            "`ZDOTDIR`",
            "`zsh_shim`",
            "`write_zsh_shim`",
            "path_helper",
            "`/etc/zprofile`",
            "`tokens::FONTS`",
            "`terminal-cursor`",
            "`terminal-selection`",
            "`selected`",
        ]);
        // The diagnostics and log lines of a start and of the record (#94):
        // each template is in the strings table, and the shared formatter
        // fills its one placeholder.
        phrases.extend([
            PTY_OPEN_FAILED,
            TERMINAL_START_FAILED,
            ZSH_SHIM_WRITE_FAILED,
            RECORD_CREATE_FAILED,
            RECORD_WRITE_FAILED,
            RECORD_SYNC_FAILED,
            CONSOLE_EVIDENCE_LINE,
        ]);
        assert_eq!(
            console_message(RECORD_WRITE_FAILED, "disk full"),
            "Console record write failed: disk full"
        );
        assert_eq!(
            console_message(
                CONSOLE_EVIDENCE_LINE,
                std::path::Path::new("/runs/console-1-1").display()
            ),
            "Console evidence: /runs/console-1-1"
        );
        phrases.extend(OutputTab::ALL.iter().map(|tab| tab.label()));
        phrases.extend(OutputTab::ALL.iter().map(|tab| tab.id()));
        phrases.extend(INHERITED_NAMES.iter().copied());
        phrases.extend(TERMINAL_ENVIRONMENT.iter().map(|(name, _)| *name));
        phrases.extend(ZSH_SHIM_FILES.iter().copied());
        let shim = [
            format!("`{CONTEXT_PATH_NAME}`"),
            format!("`{USER_ZDOTDIR_NAME}`"),
            format!("`{ZSH_SHIM_DIRECTORY}`"),
        ];
        phrases.extend(shim.iter().map(String::as_str));
        for phrase in phrases {
            assert!(section.contains(phrase), "missing {phrase:?}");
        }
    }

    /// The terminal typography role of the design record is the one the
    /// element paints with: the bundled family, the size, the line height
    /// and the bold weight (#96, #143).
    #[test]
    fn the_terminal_typography_is_the_design_record_role() {
        let record = design_record();
        let frontmatter = record
            .strip_prefix("---\n")
            .and_then(|rest| rest.split("\n---\n").next())
            .expect("frontmatter");
        let role = format!(
            "  terminal:\n    fontFamily: \"{}\"\n    fontSize: \"{}px\"\n    lineHeight: {}\n    boldWeight: {}\n",
            tokens::MONO_FAMILY,
            TERMINAL_FONT_SIZE,
            TERMINAL_LINE_HEIGHT / TERMINAL_FONT_SIZE,
            TERMINAL_BOLD_WEIGHT
        );
        assert!(
            frontmatter.contains(&role),
            "DESIGN.md typography lacks:\n{role}"
        );
        assert_eq!(tokens::MONO_FAMILY, "Source Code Pro");
        assert_eq!(TERMINAL_LINE_HEIGHT, 18.);
        assert_eq!(TERMINAL_BOLD_WEIGHT, 500);
        for phrase in ["Source Code Pro", "line height of 1.5", "weight 500"] {
            assert!(record.contains(phrase), "DESIGN.md lacks {phrase:?}");
        }
    }

    #[test]
    fn the_terminal_tokens_are_the_design_record_colors_and_the_record_names_the_tab() {
        let record = design_record();
        let frontmatter = record
            .strip_prefix("---\n")
            .and_then(|rest| rest.split("\n---\n").next())
            .expect("frontmatter");
        assert_eq!(tokens::DARK.terminal.len(), 20);
        for (name, _, _) in tokens::DARK.terminal {
            let line = format!("\n  {name}: \"");
            assert!(frontmatter.contains(&line), "missing {line:?}");
        }
        for phrase in [
            "Terminal tab",
            "Run output and Terminal",
            "terminal-background",
            "Close session",
            "New session",
            CONSOLE_EMPTY_STATE,
            "`terminal-selection` fill behind text",
            "`terminal-cursor`",
        ] {
            assert!(record.contains(phrase), "DESIGN.md lacks {phrase:?}");
        }
    }
}

// The Packages view header of a workspace environment (#122): the runtime
// line and the Install packages button, built by the state so the view and
// the accessibility tree read one source.
mod install_button {
    use rosm_workbench::console::PIXI_NOT_FOUND;
    use rosm_workbench::state::{Environment, INSTALL_PACKAGES, NOT_INSTALLED_YET, WorkbenchState};

    fn environment(manifest: bool, pixi: bool) -> Environment {
        Environment {
            prefix: "/ws/.pixi/envs/default".into(),
            lock: "pixi.lock".into(),
            manifest: manifest.then(|| "/ws/pixi.toml".to_string()),
            pixi: pixi.then(|| "/Users/me/.pixi/bin/pixi".to_string()),
            installed: true,
        }
    }

    #[test]
    fn a_missing_prefix_reads_not_installed_yet_with_install_enabled() {
        // The first install (#125, #141): the selection names a prefix that
        // does not exist yet.
        let state = WorkbenchState {
            environment: Some(Environment {
                installed: false,
                ..environment(true, true)
            }),
            ..Default::default()
        };
        assert_eq!(
            state.runtime_line().as_deref(),
            Some("/ws/.pixi/envs/default, Not installed yet")
        );
        let button = state.install_button().unwrap();
        assert_eq!(button.label, "Install packages");
        assert!(button.enabled);
    }

    #[test]
    fn no_runtime_means_no_line_and_no_manifest_means_no_button() {
        let mut state = WorkbenchState::default();
        assert_eq!(state.runtime_line(), None);
        assert_eq!(state.install_button(), None);
        state.environment = Some(environment(false, true));
        assert_eq!(
            state.runtime_line().as_deref(),
            Some("/ws/.pixi/envs/default, pixi.lock")
        );
        assert_eq!(state.install_button(), None);
    }

    #[test]
    fn the_button_is_enabled_with_pixi_and_disabled_with_the_reason_without_it() {
        let mut state = WorkbenchState {
            environment: Some(environment(true, true)),
            ..Default::default()
        };
        let button = state.install_button().unwrap();
        assert_eq!(button.label, "Install packages");
        assert!(button.enabled);
        state.environment = Some(environment(true, false));
        let button = state.install_button().unwrap();
        assert_eq!(button.label, "Install packages, pixi not found on the path");
        assert!(!button.enabled);
        // A live operation does not disable the button: the click is refused
        // by the backend with the owned-operation words (#122).
        state.owned = rosm_workbench::state::OwnedRun::Building;
        assert!(!state.install_button().unwrap().enabled);
        state.environment = Some(environment(true, true));
        assert!(state.install_button().unwrap().enabled);
    }

    #[test]
    fn the_examples_press_install_packages_with_no_terminal_install_step() {
        // The first install runs from the window (#125, #141).
        for example in ["turtlesim", "fsm-demo", "e2e-pilot"] {
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples")
                .join(example)
                .join("README.md");
            let readme = std::fs::read_to_string(&path)
                .unwrap_or_else(|e| panic!("{}: {e}", path.display()));
            assert!(
                readme.contains(&format!("Press \"{INSTALL_PACKAGES}\"")),
                "{example}"
            );
            assert!(readme.contains(NOT_INSTALLED_YET), "{example}");
            assert!(!readme.contains("&& pixi install"), "{example}");
        }
    }

    #[test]
    fn the_fsm_demo_readme_quotes_the_window_strings() {
        // The native-path steps name the window's strings as the source
        // writes them (#240), as the #241 run saw them; the launch-bar
        // labels live inline in ui.rs.
        use rosm_workbench::state::{
            OWNED_BY_LAUNCH_RUN, RESET_TITLE, USE_SIM_TIME_ARGUMENTS, WorkbenchState, World,
        };
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../examples/fsm-demo/README.md");
        let readme =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for text in [
            RESET_TITLE.to_owned(),
            USE_SIM_TIME_ARGUMENTS.to_owned(),
            WorkbenchState::default().header_run_status().label,
            format!("`{}`", World::Paused.display()),
            OWNED_BY_LAUNCH_RUN.replace("{process}", "robot_state_publisher-1"),
            format!("`{}`", rosm_workbench::state::NOT_INSTALLED_PRESS_INSTALL),
        ] {
            assert!(readme.contains(&text), "{text}");
        }
    }

    #[test]
    fn the_strings_are_in_the_packages_section_with_the_button_node() {
        assert_eq!(INSTALL_PACKAGES, "Install packages");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let section = document
            .split("## Packages view and entry points")
            .nth(1)
            .expect("section \"Packages view and entry points\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned();
        for phrase in [
            format!("| {INSTALL_PACKAGES} |"),
            format!("| {INSTALL_PACKAGES}, {PIXI_NOT_FOUND} |"),
            "| {prefix}, {lock} |".into(),
            format!("| {{prefix}}, {NOT_INSTALLED_YET} |"),
            format!("| {} |", rosm_workbench::state::NOT_INSTALLED_PRESS_INSTALL),
            format!("| {} |", rosm_workbench::state::NOT_INSTALLED_NO_MANIFEST),
            "`install-packages`".into(),
            "button role".into(),
            "`WorkbenchState::install_button`".into(),
            "`WorkbenchState::runtime_line`".into(),
            "An owned operation is already active".into(),
        ] {
            assert!(section.contains(&phrase), "the section names {phrase}");
        }
    }
}

// A refused value is shown at its field (#139): the state builds the message
// node attached to the field, so the view and the accessibility tree read
// one source.
mod field_errors {
    use rosm_workbench::state::{
        InputField, LAUNCH_ARGUMENT_UNDECLARED, PARAMETER_VALUE_REFUSED, Tone, WorkbenchState,
    };

    #[test]
    fn a_field_error_is_a_coral_node_attached_to_its_field() {
        let mut state = WorkbenchState::default();
        assert_eq!(state.field_error_node(InputField::ParameterValue), None);
        state.field_errors.insert(
            InputField::ParameterValue,
            "angular: value is not a double".into(),
        );
        let node = state.field_error_node(InputField::ParameterValue).unwrap();
        assert_eq!(node.id, "parameter-value-error");
        assert_eq!(node.label, "angular: value is not a double");
        assert_eq!(node.tone, Tone::Coral);
        assert_eq!(state.field_error_node(InputField::Arguments), None);
        assert_eq!(InputField::Arguments.id(), "program-arguments");
        assert_eq!(InputField::Arguments.error_id(), "program-arguments-error");
    }

    #[test]
    fn a_disconnect_clears_the_value_field_error_and_keeps_the_arguments_error() {
        let mut state = WorkbenchState::default();
        state.field_errors.insert(
            InputField::ParameterValue,
            "angular: value is not a double".into(),
        );
        state
            .field_errors
            .insert(InputField::Arguments, "undeclared".into());
        state.disconnect("Workspace changed; connect graph explicitly");
        assert_eq!(state.field_error(InputField::ParameterValue), None);
        assert_eq!(state.field_error(InputField::Arguments), Some("undeclared"));
    }

    #[test]
    fn the_field_error_strings_and_nodes_are_in_the_document() {
        assert_eq!(PARAMETER_VALUE_REFUSED, "{name}: value is not a {type}");
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let section = document
            .split("## Field errors")
            .nth(1)
            .expect("section \"Field errors\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned();
        for phrase in [
            format!("| {PARAMETER_VALUE_REFUSED} |"),
            format!("| {LAUNCH_ARGUMENT_UNDECLARED} |"),
            "`parameter-value-error`".into(),
            "`program-arguments-error`".into(),
            "`WorkbenchState::field_error_node`".into(),
        ] {
            assert!(section.contains(&phrase), "the section names {phrase}");
        }
    }
}

// A worker outcome reaches the banner as a plain word, never its Rust debug
// form (#111, #136).
mod observer_diagnostics {
    use rosm_runtime::protocol::Outcome;
    use rosm_workbench::state::outcome_word;

    #[test]
    fn every_outcome_reads_as_a_word_listed_in_the_document() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        for (outcome, word) in [
            (Outcome::Success, "succeeded"),
            (Outcome::Failure, "failed"),
            (Outcome::Cancelled, "cancelled"),
            (Outcome::TimedOut, "timed out"),
        ] {
            assert_eq!(outcome_word(&outcome), word);
            assert!(document.contains(&format!("`{word}`")), "{word:?}");
        }
        for row in [
            "| Sample {topic} ({type}): {outcome}: {detail} |",
            "| Observation {outcome}: {detail} |",
        ] {
            assert!(document.contains(row), "missing row {row:?}");
        }
    }
}

// The message preview of a selected topic (#138): the waiting line while the
// preview of that topic is empty and the delivery line of a sample, built by
// the state so the inspector and the tests read one source.
mod topic_preview {
    use rosm_workbench::state::{WAITING_FOR_MESSAGE, WorkbenchState};
    use serde_json::json;

    #[test]
    fn an_empty_preview_says_it_waits_for_the_selected_topic() {
        let mut state = WorkbenchState::default();
        assert_eq!(
            state.preview_waiting("/rosout").as_deref(),
            Some("Waiting for the next message on /rosout")
        );
        // A sample of another topic leaves the selected one empty.
        state.sample = Some(json!({"topic": "/chatter", "value": {"data": "hi"}}));
        assert_eq!(
            state.preview_waiting("/rosout").as_deref(),
            Some("Waiting for the next message on /rosout")
        );
        state.sample = Some(json!({"topic": "/rosout", "value": {}}));
        assert_eq!(state.preview_waiting("/rosout"), None);
        // A refused sample is an error in the banner, not a wait.
        state.sample = None;
        state.diagnostic = Some("Sample /rosout (rcl_interfaces/msg/Log): schema_conflict".into());
        assert_eq!(state.preview_waiting("/rosout"), None);
        // An unrelated banner keeps the wait shown (#135).
        state.diagnostic = Some("Runtime changed; connect graph explicitly".into());
        assert_eq!(
            state.preview_waiting("/rosout").as_deref(),
            Some("Waiting for the next message on /rosout")
        );
    }

    #[test]
    fn the_delivery_line_names_the_qos_the_preview_took() {
        let kept =
            json!({"preview_qos": {"reliability": "reliable", "durability": "transient_local"}});
        assert_eq!(
            WorkbenchState::preview_delivery(&kept),
            "Preview delivery: reliable, transient local, latest sample, original publisher QoS shown above"
        );
        let live = json!({"preview_qos": {"reliability": "best_effort", "durability": "volatile"}});
        assert_eq!(
            WorkbenchState::preview_delivery(&live),
            "Preview delivery: best effort, volatile, latest sample, original publisher QoS shown above"
        );
    }

    #[test]
    fn the_strings_are_in_the_topic_preview_section() {
        assert_eq!(
            WAITING_FOR_MESSAGE,
            "Waiting for the next message on {topic}"
        );
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        let section = document
            .split("## Topic preview")
            .nth(1)
            .expect("section \"Topic preview\"")
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned();
        let delivery = WorkbenchState::preview_delivery(
            &json!({"preview_qos": {"reliability": "{reliability}", "durability": "{durability}"}}),
        );
        for phrase in [
            format!("| {WAITING_FOR_MESSAGE} |"),
            format!("| {delivery} |"),
            "`WorkbenchState::preview_waiting`".into(),
            "`WorkbenchState::preview_delivery`".into(),
        ] {
            assert!(section.contains(&phrase), "the section names {phrase}");
        }
    }
}

// The header carries the run status sentence and the graph summary, both
// read from state (#144, spec #142 user stories 20 to 22).
mod header {
    use rosm_runtime::protocol::RunIdentity;
    use rosm_workbench::state::{
        Environment, OwnedFailure, OwnedRun, StatusNode, StopPhase, Tone, WorkbenchState,
    };
    use serde_json::json;

    /// Two earlier owned runs, a console and a simulation record, and the
    /// live owned run at generation 2.
    fn running() -> WorkbenchState {
        WorkbenchState {
            owned: OwnedRun::Running,
            live_run: Some(RunIdentity {
                id: "run-300-3".into(),
                generation: 2,
            }),
            runs: vec![
                json!({"id":"launch-200-2","kind":"launch"}),
                json!({"id":"console-150-1","kind":"console"}),
                json!({"id":"simulation-120-1","kind":"simulation"}),
                json!({"id":"run-100-1","kind":"run"}),
            ],
            ..Default::default()
        }
    }

    fn node(label: &str, tone: Tone) -> StatusNode {
        StatusNode {
            id: "owned-run-status",
            label: label.into(),
            tone,
        }
    }

    #[test]
    fn an_active_run_reads_its_number_and_generation() {
        assert_eq!(
            running().header_run_status(),
            node("Owned run 3, generation 2, running", Tone::Plain)
        );
    }

    #[test]
    fn no_run_reads_no_owned_run_active() {
        for owned in [
            OwnedRun::Idle,
            OwnedRun::Building,
            OwnedRun::Finished {
                kind: "run".into(),
                exit: Some(0),
                stop_requested: false,
            },
        ] {
            let state = WorkbenchState {
                owned,
                ..Default::default()
            };
            assert_eq!(
                state.header_run_status(),
                node("No owned run active", Tone::Muted)
            );
        }
    }

    #[test]
    fn a_starting_or_stopping_run_names_the_step_and_a_failure_keeps_its_words() {
        // The #146 lifecycle phrases.
        let starting = WorkbenchState {
            owned: OwnedRun::Starting,
            ..running()
        };
        assert_eq!(
            starting.header_run_status(),
            node("Starting run 3", Tone::Muted)
        );
        let stopping = WorkbenchState {
            owned: OwnedRun::Stopping(StopPhase::Graceful),
            ..running()
        };
        assert_eq!(
            stopping.header_run_status(),
            node("Stopping run 3", Tone::Amber)
        );
        let failed = WorkbenchState {
            owned: OwnedRun::Failed(OwnedFailure::UnresolvedAfterKill),
            ..running()
        };
        assert_eq!(
            failed.header_run_status(),
            node("Stop escalated, owned processes unresolved", Tone::Coral)
        );
    }

    #[test]
    fn the_graph_summary_reads_the_domain_and_the_external_node_count() {
        assert_eq!(WorkbenchState::default().graph_summary(), None);
        let mut state = WorkbenchState {
            observation_selection: Some(json!({"domain": 24})),
            ..Default::default()
        };
        assert_eq!(
            state.graph_summary().as_deref(),
            Some("domain 24, 0 external nodes")
        );
        state.graph = Some(json!({"nodes": [
            {"name": "talker", "namespace": "/"},
            {"name": "listener", "namespace": "/"},
            {"name": "driver", "namespace": "/robot"},
        ]}));
        // The live launch run owns /robot/driver, so two nodes are external.
        state.launch_nodes = vec![("driver".into(), Some("/robot/driver".into()))];
        assert_eq!(
            state.graph_summary().as_deref(),
            Some("domain 24, 2 external nodes")
        );
        state
            .launch_nodes
            .push(("talker".into(), Some("/talker".into())));
        assert_eq!(
            state.graph_summary().as_deref(),
            Some("domain 24, 1 external node")
        );
    }

    #[test]
    fn open_in_editor_hands_over_the_selected_file_or_the_workspace() {
        assert_eq!(WorkbenchState::default().editor_target(), None);
        let mut state = WorkbenchState {
            workspace: Some(json!({"root": "/ws/demo"})),
            ..Default::default()
        };
        assert_eq!(state.editor_target().as_deref(), Some("/ws/demo"));
        state.entrypoint = Some("/ws/demo/src/pkg/node.py".into());
        assert_eq!(
            state.editor_target().as_deref(),
            Some("/ws/demo/src/pkg/node.py")
        );
        // A built console script runs the installed wrapper in the build
        // overlay. Editing that copy changes the overlay the observer
        // verifies, so the editor gets the workspace instead (#162 F2).
        state.entrypoint = Some("/ws/demo/.rosm/runs/build-1-1/install/lib/pkg/drive".into());
        assert_eq!(state.editor_target().as_deref(), Some("/ws/demo"));
    }

    #[test]
    fn the_header_path_starts_at_home_and_the_environment_is_its_profile() {
        // The #150 review: `/Users/yoel/turtle_ws` and `runtime` (#163).
        let home = std::env::var("HOME").unwrap();
        let environment = |prefix: &str| Environment {
            prefix: prefix.into(),
            lock: "pixi.lock".into(),
            manifest: None,
            pixi: None,
            installed: true,
        };
        let mut state = WorkbenchState {
            workspace: Some(json!({"root": format!("{home}/turtle_ws")})),
            selection_path: Some(format!("{home}/turtle_ws/runtime.json")),
            environment: Some(environment(&format!("{home}/turtle_ws/.pixi/envs/default"))),
            ..Default::default()
        };
        assert_eq!(
            state.workspace_identity(),
            Some(("turtle_ws".into(), "~/turtle_ws".into()))
        );
        assert_eq!(state.environment_label(), "pixi default");
        assert_eq!(state.environment_row().unwrap().name, "pixi default");
        state.environment = Some(environment("/opt/ros/jazzy"));
        assert_eq!(state.environment_label(), "jazzy");
        // Open in editor keeps the full path.
        assert_eq!(state.editor_target(), Some(format!("{home}/turtle_ws")));
    }

    #[test]
    fn the_header_names_the_workspace_and_the_environment() {
        let state = WorkbenchState {
            workspace: Some(json!({"root": "/ws/demo"})),
            selection_path: Some("/profiles/jazzy-dev.json".into()),
            ..Default::default()
        };
        assert_eq!(
            state.workspace_identity(),
            Some(("demo".into(), "/ws/demo".into()))
        );
        // Before the backend prepares the environment, the selection name.
        assert_eq!(state.environment_label(), "jazzy-dev");
        assert_eq!(WorkbenchState::default().workspace_identity(), None);
        assert_eq!(
            WorkbenchState::default().environment_label(),
            "No runtime selected"
        );
    }
}

// Reset world… opens the reset confirmation in the in-window modal (#147).
// Its text is the design's, with run numbers from state, and it lists the
// external nodes discovery reports when it opens.
mod reset_dialog {
    use rosm_runtime::protocol::RunIdentity;
    use rosm_workbench::state::{
        Modal, ModalState, OwnedRun, RESET_EXTERNAL_NODES, RESET_TITLE, WorkbenchState,
    };
    use serde_json::json;

    /// Run 3 live at generation 2 after two earlier owned runs, with three
    /// discovered nodes; the live launch run owns `/robot/driver`.
    fn state() -> WorkbenchState {
        WorkbenchState {
            owned: OwnedRun::Running,
            live_run: Some(RunIdentity {
                id: "run-300-3".into(),
                generation: 2,
            }),
            runs: vec![
                json!({"id":"launch-200-2","kind":"launch"}),
                json!({"id":"run-100-1","kind":"run"}),
                json!({"id":"simulation-120-1","kind":"simulation"}),
            ],
            graph: Some(json!({"nodes": [
                {"name": "robot_state_publisher", "namespace": "/"},
                {"name": "driver", "namespace": "/robot"},
                {"name": "ros_gz_bridge", "namespace": "/"},
            ]})),
            launch_nodes: vec![("driver".into(), Some("/robot/driver".into()))],
            ..Default::default()
        }
    }

    #[test]
    fn the_dialog_text_is_the_design_text_with_run_numbers_from_state() {
        assert_eq!(RESET_TITLE, "Reset this simulation run?");
        assert_eq!(
            RESET_EXTERNAL_NODES,
            "External ROS nodes remain running and may still influence the world:"
        );
        assert_eq!(
            state().reset_dialog().body,
            "Run 3 will stop. The world and simulation time return to 0.000 s and a new \
             generation starts. Live samples are cleared; source code and the logs of runs \
             1 to 3 are kept."
        );
    }

    // A reset is offered with the programs stopped, so no run is said to stop
    // then; the logs kept are those of the recorded runs.
    #[test]
    fn with_no_live_run_the_dialog_names_only_the_runs_whose_logs_are_kept() {
        let mut state = state();
        state.owned = OwnedRun::Idle;
        state.live_run = None;
        assert_eq!(
            state.reset_dialog().body,
            "The world and simulation time return to 0.000 s and a new generation starts. \
             Live samples are cleared; source code and the logs of runs 1 to 2 are kept."
        );
        state.runs.remove(0);
        assert!(
            state
                .reset_dialog()
                .body
                .ends_with("source code and the logs of run 1 are kept."),
        );
        state.runs.clear();
        assert!(
            state
                .reset_dialog()
                .body
                .ends_with("Live samples are cleared; source code is kept."),
        );
    }

    #[test]
    fn the_dialog_lists_every_external_node_present_when_it_opens() {
        let mut state = state();
        let dialog = state.reset_dialog();
        assert_eq!(
            dialog.external_nodes,
            ["/robot_state_publisher", "/ros_gz_bridge"]
        );
        // A node discovered while the dialog is open does not change it.
        state.graph = Some(json!({"nodes": [{"name": "late", "namespace": "/"}]}));
        assert_eq!(
            dialog.external_nodes,
            ["/robot_state_publisher", "/ros_gz_bridge"]
        );
        assert_eq!(state.reset_dialog().external_nodes, ["/late"]);
        state.graph = None;
        assert!(state.reset_dialog().external_nodes.is_empty());
    }

    // Escape and Cancel close the dialog without a reset and hand focus back
    // to Reset world…, whose control id is `reset`.
    #[test]
    fn escape_closes_the_reset_dialog_and_returns_focus_to_reset_world() {
        let mut modal = ModalState::default();
        modal.open(Modal::Reset, Some("reset".into()));
        assert_eq!(modal.open_modal(), Some(Modal::Reset));
        assert_eq!(modal.key("escape"), Some(Some("reset".into())));
        assert_eq!(modal.open_modal(), None);
        modal.open(Modal::Reset, Some("reset".into()));
        assert_eq!(modal.close(), Some(Some("reset".into())));
    }
}

// The open simulation's own processes (#182, finding B of #203): a helper
// declared with `node` and the typed bridge's node are owned, with their own
// words, so the Reset dialog never lists them as external influences.
mod simulation_ownership {
    use rosm_runtime::protocol::{Identity, RunIdentity};
    use rosm_workbench::state::{
        EXTERNAL_OWNERSHIP, OWNED_BY_BRIDGE, OWNED_BY_HELPER, WorkbenchState, World,
    };
    use serde_json::json;

    /// An open simulation with a helper `rsp` expected at
    /// `/robot_state_publisher`, a helper `gz-rsp` whose node name is only
    /// known at runtime, a live typed bridge, and an external talker.
    fn state() -> WorkbenchState {
        let identity = Identity {
            context_id: "ros-0123456789abcdef0123".into(),
            context_generation: 1,
            run: Some(RunIdentity {
                id: "fixture".into(),
                generation: 1,
            }),
        };
        WorkbenchState {
            world: World::Running,
            helper_nodes: vec![
                ("rsp".into(), Some("/robot_state_publisher".into())),
                ("gz-rsp".into(), None),
            ],
            bridge: Some(rosm_bridge::BridgeStatus {
                state: "running".into(),
                error: None,
                fault_mapping: None,
                identity: identity.clone(),
                ros: json!({}),
                harmonic: json!({}),
            }),
            graph: Some(json!({"nodes": [
                {"name": "robot_state_publisher", "namespace": "/"},
                {"name": rosm_bridge::node_name(&identity).trim_start_matches('/'), "namespace": "/"},
                {"name": "talker", "namespace": "/"},
            ]})),
            ..Default::default()
        }
    }

    #[test]
    fn a_helper_declared_with_node_is_owned_by_the_simulation_with_its_name() {
        assert_eq!(OWNED_BY_HELPER, "owned by the simulation, helper {name}");
        assert_eq!(
            state().node_ownership("/robot_state_publisher"),
            "owned by the simulation, helper rsp"
        );
        // A helper without `node` stays unattributed, with the runtime note.
        assert_eq!(
            state().runtime_named_processes(),
            vec!["gz-rsp, node name decided at runtime".to_owned()]
        );
    }

    #[test]
    fn the_bridge_node_is_owned_by_rosm_2_with_the_workers_node_name() {
        assert_eq!(OWNED_BY_BRIDGE, "owned by ROSM-2, bridge");
        // workers/bridge/ros.py names its node rosm_bridge_ + context_id[4:16].
        assert_eq!(
            rosm_bridge::node_name(&state().bridge.unwrap().identity),
            "/rosm_bridge_0123456789ab"
        );
        assert_eq!(
            state().node_ownership("/rosm_bridge_0123456789ab"),
            "owned by ROSM-2, bridge"
        );
        assert_eq!(state().node_ownership("/talker"), EXTERNAL_OWNERSHIP);
    }

    /// The bulk status (#215, spec #184): one line per bulk mapping from the
    /// native counters the status carries, drawn beside the bridge
    /// diagnostic. The counters are those of a real `bulk-drop` run of
    /// `workers/bridge/check.py` (2026-10-29).
    #[test]
    fn the_bridge_status_gives_one_line_per_bulk_mapping_with_its_ring_drops_leases_and_fault_count()
     {
        let mut state = state();
        assert_eq!(state.bridge_bulk_lines(), Vec::<String>::new());
        let counters = json!({
            "clock": {"received": 180, "published": 0, "dropped": 100, "pending": 4, "capacity": 16, "reliability": "best_effort"},
            "scan": {"buffers": 1, "capacity": 4, "dropped": 18, "fault_after": 32, "full": 0, "leased": 0, "max_bytes": 4096,
                     "pending": 0, "published": 0, "received": 43, "reliability": "best_effort", "ros_topic": "/scan"},
        });
        state.bridge.as_mut().unwrap().harmonic =
            json!({"counters": counters, "state": "connected"});
        assert_eq!(
            state.bridge_bulk_lines(),
            vec!["/scan: 1 buffer × 4.0 KiB, 18 dropped, 0 leased".to_owned()]
        );
        let reliable = &mut state.bridge.as_mut().unwrap().harmonic["counters"]["scan"];
        reliable["reliability"] = json!("reliable");
        reliable["full"] = json!(2);
        reliable["buffers"] = json!(3);
        reliable["max_bytes"] = json!(1536);
        assert_eq!(
            state.bridge_bulk_lines(),
            vec!["/scan: 3 buffers × 1.5 KiB, 18 dropped, 0 leased, 2 of 32 full rings".to_owned()]
        );
        // After the ring's fault the status keeps the last good counters
        // beside the error (a real bulk-fault run), and the line of the
        // mapping the fault names says so; another mapping's fault does not.
        let bridge = state.bridge.as_mut().unwrap();
        bridge.state = "faulted".into();
        bridge.error = Some("Harmonic adapter: bridge_harmonic exchange failed: {\"state\":\"unknown\",\"error\":\"reliable bulk ring saturated: image after 32 consecutive full rings; evidence /tmp/bridge\",\"mapping\":\"image\"}".into());
        bridge.fault_mapping = Some("image".into());
        assert_eq!(
            state.bridge_bulk_lines(),
            vec!["/scan: 3 buffers × 1.5 KiB, 18 dropped, 0 leased, 2 of 32 full rings".to_owned()]
        );
        state.bridge.as_mut().unwrap().fault_mapping = Some("scan".into());
        assert_eq!(
            state.bridge_bulk_lines(),
            vec![
                "/scan: 3 buffers × 1.5 KiB, 18 dropped, 0 leased, 2 of 32 full rings, faulted"
                    .to_owned()
            ]
        );
    }

    #[test]
    fn the_reset_dialog_lists_neither_the_helper_nor_the_bridge_as_external() {
        assert_eq!(state().reset_dialog().external_nodes, ["/talker"]);
        // The coordinator's recorder is the simulation's own while its
        // recording is live, and external otherwise (#269).
        let mut recording = state();
        recording.graph.as_mut().unwrap()["nodes"]
            .as_array_mut()
            .unwrap()
            .push(json!({"name": "rosbag2_recorder", "namespace": "/"}));
        assert_eq!(
            recording.reset_dialog().external_nodes,
            ["/talker", "/rosbag2_recorder"]
        );
        recording.scene = Some(json!({"recording": {"active": true}}));
        assert_eq!(recording.reset_dialog().external_nodes, ["/talker"]);
        assert_eq!(
            recording.node_ownership("/rosbag2_recorder"),
            "owned by the simulation, recorder"
        );
        let inspector = state().node_inspector(&rosm_workbench::state::SelectedNode {
            name: "robot_state_publisher".into(),
            namespace: "/".into(),
        });
        assert_eq!(inspector.status, "owned, running");
        assert_eq!(inspector.external_note, None);
        assert_eq!(inspector.command, None, "a helper is not the program");
    }

    #[test]
    fn the_workbench_document_names_both_words() {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document = std::fs::read_to_string(path).unwrap();
        for word in [OWNED_BY_HELPER, OWNED_BY_BRIDGE] {
            assert!(
                document.contains(&format!("`{word}`"))
                    && document.contains(&format!("| {word} |")),
                "workbench.md names {word} in the Graph text and the launch run table"
            );
        }
    }
}

// The sidebar's Connected system, Topics and Environment sections (#148).
mod sidebar {
    use rosm_workbench::state::{
        CAPABILITIES, Modal, ModalState, OwnedRun, SIDEBAR_CAPABILITIES, SUPPORTED_CAPABILITIES,
        Tone, WorkbenchState, topic_kind,
    };
    use rosm_workspace::MissingDependencies;
    use serde_json::json;

    fn rows(state: &WorkbenchState) -> Vec<(String, String)> {
        state
            .node_rows()
            .into_iter()
            .map(|row| (row.node.fully_qualified(), row.ownership))
            .collect()
    }

    #[test]
    fn every_node_row_is_owned_or_external_and_the_observer_is_not_listed() {
        let mut state = WorkbenchState {
            observation_selection: Some(json!({"domain": 24})),
            graph: Some(json!({"nodes": [
                {"name": "fsm_demo_node", "namespace": "/"},
                {"name": "rosm_observer_0123456789ab", "namespace": "/"},
                {"name": "robot_state_publisher", "namespace": "/"},
            ]})),
            ..Default::default()
        };
        assert_eq!(
            rows(&state),
            [
                ("/fsm_demo_node".to_owned(), "external".to_owned()),
                ("/robot_state_publisher".to_owned(), "external".to_owned()),
            ]
        );
        // The header counts the same rows: the observer is not external.
        assert_eq!(
            state.graph_summary().as_deref(),
            Some("domain 24, 2 external nodes")
        );
        state.owned = OwnedRun::Running;
        state.launch_nodes = vec![("fsm".into(), Some("/fsm_demo_node".into()))];
        assert_eq!(
            rows(&state),
            [
                ("/fsm_demo_node".to_owned(), "owned, running".to_owned()),
                ("/robot_state_publisher".to_owned(), "external".to_owned()),
            ]
        );
    }

    #[test]
    fn a_topic_reads_retained_events_or_unknown_from_its_publishers() {
        let publisher = |durability: &str| json!({"node": "talker", "qos": {"reliability": "RELIABLE", "durability": durability}});
        let topic = |publishers: Vec<serde_json::Value>| json!({"name": "/t", "types": ["std_msgs/msg/String"], "publishers": publishers});
        assert_eq!(
            topic_kind(&topic(vec![publisher("TRANSIENT_LOCAL")])),
            "retained"
        );
        assert_eq!(topic_kind(&topic(vec![publisher("VOLATILE")])), "events");
        assert_eq!(
            topic_kind(&topic(vec![
                publisher("TRANSIENT_LOCAL"),
                publisher("VOLATILE")
            ])),
            "events"
        );
        assert_eq!(topic_kind(&topic(vec![])), "unknown");
        assert_eq!(
            topic_kind(&json!({"name": "/t", "publishers": [{"node": "talker"}]})),
            "unknown"
        );
    }

    #[test]
    fn the_environment_row_reads_pinned_or_its_issues() {
        assert_eq!(WorkbenchState::default().environment_row(), None);
        let mut state = WorkbenchState {
            selection_path: Some("/env/runtime.json".into()),
            environment: Some(rosm_workbench::state::Environment {
                prefix: "/env/native-jazzy-dev".into(),
                lock: "pixi.lock".into(),
                installed: true,
                ..Default::default()
            }),
            ..Default::default()
        };
        let row = state.environment_row().unwrap();
        assert_eq!(row.name, "native-jazzy-dev");
        assert_eq!(
            (row.status.as_str(), row.tone),
            ("Jazzy, pinned", Tone::Plain)
        );
        assert!(row.issues.is_empty());
        state.missing_dependencies = vec![MissingDependencies {
            package: "fsm_demo".into(),
            blocking: vec!["rclpy".into()],
            warning: vec![],
        }];
        let row = state.environment_row().unwrap();
        assert_eq!((row.status.as_str(), row.tone), ("1 issue", Tone::Amber));
        assert_eq!(row.issues.len(), 1);
        assert!(
            row.issues[0].starts_with("Missing dependency rclpy"),
            "{:?}",
            row.issues
        );
        state.environment.as_mut().unwrap().installed = false;
        let row = state.environment_row().unwrap();
        assert_eq!((row.status.as_str(), row.tone), ("2 issues", Tone::Amber));
        assert_eq!(row.issues[0], "Not installed yet");
    }

    // The Packages view no longer lists missing dependencies (#165): the
    // Environment row carries every line, the exec, test or doc warnings included.
    #[test]
    fn the_environment_row_carries_the_test_or_doc_dependency_warnings() {
        let state = WorkbenchState {
            selection_path: Some("/env/runtime.json".into()),
            missing_dependencies: vec![MissingDependencies {
                package: "fsm_demo".into(),
                blocking: vec![],
                warning: vec!["python3-pytest".into()],
            }],
            ..Default::default()
        };
        let row = state.environment_row().unwrap();
        assert_eq!(
            row.issues,
            ["Warning: exec, test or doc dependency python3-pytest is not in the environment"]
        );
        assert_eq!((row.status.as_str(), row.tone), ("1 issue", Tone::Amber));
    }

    // The sidebar row and the Help menu item carry one label and open the one
    // modal over the one capability record; only the opener differs.
    #[test]
    fn the_sidebar_row_and_the_help_menu_open_the_same_capability_record() {
        assert_eq!(SUPPORTED_CAPABILITIES, "Supported capabilities…");
        let mut from_sidebar = ModalState::default();
        from_sidebar.open(Modal::Capabilities, Some(SIDEBAR_CAPABILITIES.into()));
        let mut from_menu = ModalState::default();
        from_menu.open(Modal::Capabilities, None);
        assert_eq!(from_sidebar.open_modal(), from_menu.open_modal());
        assert!(!CAPABILITIES.is_empty());
        assert_eq!(
            from_sidebar.close(),
            Some(Some(SIDEBAR_CAPABILITIES.to_owned()))
        );
        assert_eq!(from_menu.close(), Some(None));
    }
}

/// One selection for the window (#166): the graph of fsm_demo with the
/// observer's own node listed first, as discovery may report it.
fn selection_graph(owned: &[&str]) -> WorkbenchState {
    WorkbenchState {
        program_nodes: owned.iter().map(|name| (*name).to_owned()).collect(),
        graph: Some(json!({
            "nodes": [
                {"name": "rosm_observer_ded4cc615872", "namespace": "/"},
                {"name": "ros_gz_bridge", "namespace": "/"},
                {"name": "fsm_demo_node", "namespace": "/"},
            ],
            "topics": [{"name": "/scan", "types": ["sensor_msgs/msg/LaserScan"]}],
        })),
        ..Default::default()
    }
}

fn node(name: &str) -> GraphSelection {
    GraphSelection::Node(SelectedNode {
        name: name.into(),
        namespace: "/".into(),
    })
}

#[test]
fn the_default_selection_is_the_owned_node_then_the_first_node() {
    let owned = selection_graph(&["/fsm_demo_node"]);
    assert_eq!(owned.selected(), node("fsm_demo_node"));
    let external = selection_graph(&[]);
    assert_eq!(external.selected(), node("ros_gz_bridge"));
    assert_eq!(WorkbenchState::default().selected(), GraphSelection::None);
}

#[test]
fn a_selection_that_discovery_no_longer_reports_falls_back_to_the_default() {
    let mut state = selection_graph(&["/fsm_demo_node"]);
    state.selection = GraphSelection::Topic("/scan".into());
    assert_eq!(state.selected(), GraphSelection::Topic("/scan".into()));
    state.selection = node("ros_gz_bridge");
    assert_eq!(state.selected(), node("ros_gz_bridge"));
    state.selection = GraphSelection::Topic("/gone".into());
    assert_eq!(state.selected(), node("fsm_demo_node"));
    state.selection = node("gone_node");
    assert_eq!(state.selected(), node("fsm_demo_node"));
}

/// A bridge fault stays in the window until the user acts (#258): the
/// banner comes from the bridge status, so a later operation that replaces
/// the published diagnostic (an observe, the default node selection) does not
/// remove it, and the Workbench log has one line for it. A start in the
/// middle of a run or at the start of the simulation takes the same path.
#[test]
fn a_bridge_fault_stays_in_the_banner_and_the_log_until_the_user_acts() {
    use rosm_workbench::state::OutputSource;
    let mut state = WorkbenchState::default();
    let identity = Identity {
        context_id: "ros-context".into(),
        context_generation: 1,
        run: None,
    };
    let status = |state: &str, error: Option<&str>| rosm_bridge::BridgeStatus {
        state: state.into(),
        error: error.map(str::to_owned),
        fault_mapping: None,
        identity: identity.clone(),
        ros: json!({"counters": {}}),
        harmonic: serde_json::Value::Null,
    };
    let fault = "ROS adapter: bridge_ros exchange did not complete in its 1 ms deadline";
    let lines = |state: &WorkbenchState| {
        state
            .log
            .iter()
            .filter(|l| l.source == OutputSource::Workbench && l.text.contains(fault))
            .count()
    };
    state.apply_bridge(status("connected", None));
    assert_eq!(state.bridge_fault(), None);
    state.apply_bridge(status("faulted", Some(fault)));
    let banner = format!("Typed bridge fault: {fault}");
    assert_eq!(state.bridge_fault().as_deref(), Some(banner.as_str()));
    assert_eq!(lines(&state), 1);
    // The backend clears the published diagnostic on each completion and
    // selection; the bridge line does not depend on it.
    state.diagnostic = None;
    state.apply_bridge(status("faulted", Some(fault)));
    assert_eq!(state.bridge_fault().as_deref(), Some(banner.as_str()));
    assert_eq!(lines(&state), 1, "one log line per fault");
    // A stop, a reset or a new open replaces the status.
    state.apply_bridge(status("stopped", Some(fault)));
    assert_eq!(state.bridge_fault(), None);
    assert_eq!(lines(&state), 1);
}

/// The coordinator's native library step (#60) shows as its own world state
/// before the observations: Stop acts on it, and a coordinator that ends in it
/// is a failed open, not a silent pass.
#[test]
fn loading_native_libraries_is_a_visible_world_state_before_the_observations() {
    use rosm_workbench::state::{Tone, WorldInput};
    let starting = World::NotConfigured.apply(WorldInput::Configured);
    let loading = starting.clone().apply(WorldInput::Loading);
    assert_eq!(loading, World::Loading);
    assert_eq!(loading.display(), "Loading native libraries…");
    assert_eq!(loading.tone(), Tone::Plain);
    assert_eq!(loading.clone().apply(WorldInput::Loaded), starting);
    // Out of order, the step moves nothing.
    assert_eq!(World::Paused.apply(WorldInput::Loading), World::Paused);
    assert_eq!(starting.clone().apply(WorldInput::Loaded), starting);
    assert_eq!(World::Stopped.apply(WorldInput::Loading), World::Stopped);

    let mut state = WorkbenchState {
        world: World::Loading,
        ..Default::default()
    };
    assert_eq!(state.simulation_phrase().label, "Loading native libraries…");
    assert!(state.can_stop());
    state.note_backend_exit("simulation-1", Some(1), 1);
    assert!(
        state
            .failures()
            .iter()
            .any(|case| case.title == "Simulation failed to open")
    );
}

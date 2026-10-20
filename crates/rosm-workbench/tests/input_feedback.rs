use rosm_workbench::{
    backend::{Controller, Startup},
    state::View,
};
use std::time::{Duration, Instant};

#[test]
fn only_the_current_requested_target_can_complete_view_feedback_once() {
    let controller = Controller::start(Startup::default());
    let probe = controller.presentation_probe();
    let first = probe
        .view_requested(View::Packages, View::Scene, Instant::now())
        .unwrap();
    probe.view_painted(first, View::Packages);
    assert!(controller.snapshot().input_feedback.is_empty());
    let second = probe
        .view_requested(
            View::Packages,
            View::Runs,
            Instant::now() - Duration::from_millis(5),
        )
        .unwrap();
    probe.view_painted(first, View::Scene);
    probe.view_painted(second, View::Scene);
    assert!(controller.snapshot().input_feedback.is_empty());
    probe.view_painted(second, View::Runs);
    probe.view_painted(second, View::Runs);
    let samples = controller.snapshot().input_feedback;
    assert_eq!(samples.len(), 1);
    assert_eq!(samples[0]["request_id"], second);
    assert_eq!(samples[0]["target_view"], "Runs");
    assert!(samples[0]["handler_to_paint_submit_ms"].as_f64().unwrap() >= 5.);
    let third = probe
        .view_requested(View::Runs, View::Scene, Instant::now())
        .unwrap();
    assert!(
        probe
            .view_requested(View::Runs, View::Runs, Instant::now())
            .is_none()
    );
    probe.view_painted(third, View::Scene);
    assert_eq!(controller.snapshot().input_feedback.len(), 1);
}

#[test]
fn feedback_samples_are_bounded_and_do_not_replace_frame_measurements() {
    let controller = Controller::start(Startup::default());
    let probe = controller.presentation_probe();
    for _ in 0..130 {
        let id = probe
            .view_requested(View::Packages, View::Graph, Instant::now())
            .unwrap();
        probe.view_painted(id, View::Graph);
    }
    let state = controller.snapshot();
    assert_eq!(state.input_feedback.len(), 120);
    assert_eq!(state.input_feedback[0]["request_id"], 11);
    assert_eq!(state.input_feedback[119]["request_id"], 130);
    assert!(state.presentation.is_empty());
}

#[test]
fn unchanged_presentation_ticks_do_not_copy_state_and_updates_keep_feedback() {
    use rosm_workbench::backend::{Command, StateRevision};
    let controller = Controller::start(Startup::default());
    let mut cursor = StateRevision::default();
    assert!(controller.snapshot_if_changed(&mut cursor).is_some());
    // A processed command is a public initialization barrier, without timing assumptions.
    controller.send(Command::View(View::Scene));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(state) = controller.snapshot_if_changed(&mut cursor)
            && state.view == View::Scene
        {
            break;
        }
        assert!(Instant::now() < deadline, "initial view was not published");
        std::thread::sleep(Duration::from_millis(5));
    }
    for _ in 0..1200 {
        assert!(controller.snapshot_if_changed(&mut cursor).is_none());
    }
    controller.send(Command::View(View::Runs));
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        if let Some(state) = controller.snapshot_if_changed(&mut cursor)
            && state.view == View::Runs
        {
            break;
        }
        assert!(Instant::now() < deadline, "view update was not published");
        std::thread::sleep(Duration::from_millis(5));
    }
    let probe = controller.presentation_probe();
    let request = probe
        .view_requested(View::Runs, View::Graph, Instant::now())
        .unwrap();
    let _ = controller.snapshot_if_changed(&mut cursor);
    probe.view_painted(request, View::Graph);
    let state = controller
        .snapshot_if_changed(&mut cursor)
        .expect("paint feedback publication was missed");
    assert_eq!(state.input_feedback.back().unwrap()["request_id"], request);
    assert!(controller.snapshot_if_changed(&mut cursor).is_none());
}

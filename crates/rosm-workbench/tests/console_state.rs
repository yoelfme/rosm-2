//! The console session state table of the Terminal tab (#100): pure
//! transitions and the one display string per state.
use rosm_workbench::state::{
    CONSOLE_SESSION_OPEN, ConsoleInput, ConsoleSession, NO_CONSOLE_SESSION_TO_CLOSE, OwnedFailure,
    StopPhase, Tone, console_exit_status,
};

#[test]
fn a_session_opens_is_observed_live_and_exits() {
    let session = ConsoleSession::default();
    assert_eq!(session, ConsoleSession::Absent);
    let session = session.apply(ConsoleInput::OpenRequested).unwrap();
    assert_eq!(session, ConsoleSession::Starting);
    let session = session.apply(ConsoleInput::Observed).unwrap();
    assert_eq!(session, ConsoleSession::Live);
    let session = session
        .apply(ConsoleInput::Exited { exit: Some(0) })
        .unwrap();
    assert_eq!(session, ConsoleSession::Exited { exit: Some(0) });
    // A new session replaces an exited one.
    assert_eq!(
        session.apply(ConsoleInput::OpenRequested),
        Ok(ConsoleSession::Starting)
    );
}

#[test]
fn close_escalates_through_the_phases_and_can_fail_unresolved() {
    let live = ConsoleSession::Live;
    let closing = live.apply(ConsoleInput::CloseRequested).unwrap();
    assert_eq!(closing, ConsoleSession::Closing(StopPhase::Graceful));
    let terminate = closing
        .apply(ConsoleInput::Escalated(StopPhase::Terminate))
        .unwrap();
    assert_eq!(terminate, ConsoleSession::Closing(StopPhase::Terminate));
    let kill = terminate
        .apply(ConsoleInput::Escalated(StopPhase::Kill))
        .unwrap();
    assert_eq!(kill, ConsoleSession::Closing(StopPhase::Kill));
    let failed = kill.clone().apply(ConsoleInput::Unresolved).unwrap();
    assert_eq!(
        failed,
        ConsoleSession::Failed(OwnedFailure::UnresolvedAfterKill)
    );
    // The failure survives the finishing exit, as the owned run's does.
    assert_eq!(
        failed
            .clone()
            .apply(ConsoleInput::Exited { exit: Some(-1) }),
        Ok(failed)
    );
    assert_eq!(
        kill.apply(ConsoleInput::Exited { exit: None }),
        Ok(ConsoleSession::Exited { exit: None })
    );
}

#[test]
fn a_second_open_and_a_close_without_a_session_are_refused() {
    for active in [
        ConsoleSession::Starting,
        ConsoleSession::Live,
        ConsoleSession::Closing(StopPhase::Graceful),
    ] {
        assert_eq!(
            active.apply(ConsoleInput::OpenRequested),
            Err(CONSOLE_SESSION_OPEN)
        );
    }
    for resting in [
        ConsoleSession::Absent,
        ConsoleSession::Exited { exit: Some(0) },
        ConsoleSession::Failed(OwnedFailure::CleanupRequested),
    ] {
        assert_eq!(
            resting.apply(ConsoleInput::CloseRequested),
            Err(NO_CONSOLE_SESSION_TO_CLOSE)
        );
    }
    // A repeated close while closing is accepted and keeps the phase.
    assert_eq!(
        ConsoleSession::Closing(StopPhase::Terminate).apply(ConsoleInput::CloseRequested),
        Ok(ConsoleSession::Closing(StopPhase::Terminate))
    );
    assert_eq!(
        ConsoleSession::Live.apply(ConsoleInput::ConnectionFailed),
        Ok(ConsoleSession::Failed(OwnedFailure::CleanupRequested))
    );
}

#[test]
fn every_state_has_one_display_string_and_a_tone() {
    let rows = [
        (ConsoleSession::Absent, "No console session", Tone::Muted),
        (
            ConsoleSession::Starting,
            "Starting console session…",
            Tone::Plain,
        ),
        (ConsoleSession::Live, "Console session active", Tone::Plain),
        (
            ConsoleSession::Closing(StopPhase::Graceful),
            "Closing console session…",
            Tone::Plain,
        ),
        (
            ConsoleSession::Closing(StopPhase::Terminate),
            "Closing console session… terminate sent",
            Tone::Amber,
        ),
        (
            ConsoleSession::Closing(StopPhase::Kill),
            "Closing console session… kill sent",
            Tone::Amber,
        ),
        (
            ConsoleSession::Exited { exit: Some(0) },
            "Shell exited with status 0",
            Tone::Muted,
        ),
        (
            ConsoleSession::Exited { exit: Some(130) },
            "Shell exited with status 130",
            Tone::Amber,
        ),
        (
            ConsoleSession::Exited { exit: Some(-1) },
            "Shell ended by signal 1",
            Tone::Amber,
        ),
        (
            ConsoleSession::Exited { exit: None },
            "Shell exited; status unknown",
            Tone::Amber,
        ),
        (
            ConsoleSession::Failed(OwnedFailure::CleanupRequested),
            "Console session failed; cleanup requested",
            Tone::Coral,
        ),
        (
            ConsoleSession::Failed(OwnedFailure::UnresolvedAfterKill),
            "Console session failed; processes unresolved after kill",
            Tone::Coral,
        ),
    ];
    for (state, display, tone) in rows {
        assert_eq!(state.display(), display, "{state:?}");
        assert_eq!(state.tone(), tone, "{state:?}");
    }
    assert_eq!(console_exit_status(Some(0)), "Shell exited with status 0");
    assert_eq!(console_exit_status(Some(-9)), "Shell ended by signal 9");
    assert_eq!(console_exit_status(None), "Shell exited; status unknown");
}

#[test]
fn only_an_open_session_is_live_for_the_close_window_prompt() {
    assert!(ConsoleSession::Starting.is_active());
    assert!(ConsoleSession::Live.is_active());
    assert!(ConsoleSession::Closing(StopPhase::Kill).is_active());
    assert!(!ConsoleSession::Absent.is_active());
    assert!(!ConsoleSession::Exited { exit: Some(0) }.is_active());
    assert!(!ConsoleSession::Failed(OwnedFailure::UnresolvedAfterKill).is_active());
}

//! Open simulation… with a launch file (#326, spec #320 Q2, Q10): the
//! arguments form and the memory of the evaluation choice.
use rosm_workbench::settings::SettingsStore;
use rosm_workbench::state::{
    LAUNCH_ARGUMENT_CHOICE, choose_launch_value, launch_argument_row, launch_form_pairs,
};
use rosm_workspace::LaunchArgument;

fn world() -> LaunchArgument {
    LaunchArgument {
        name: "world".into(),
        default: Some("obstacles".into()),
        description: None,
        choices: vec!["empty".into(), "obstacles".into(), "corridor".into()],
    }
}

#[test]
fn a_row_shows_the_choices() {
    assert_eq!(
        launch_argument_row(&world()),
        "world, default obstacles, choices empty | obstacles | corridor"
    );
}

#[test]
fn an_empty_form_keeps_the_defaults_and_a_choice_sets_one_pair() {
    let declared = [world()];
    assert_eq!(launch_form_pairs("", &declared), Ok(vec![]));
    let text = choose_launch_value("", "world", "corridor");
    assert_eq!(text, "world:=corridor");
    let text = choose_launch_value(&format!("{text} rate:=2"), "world", "obstacles");
    assert_eq!(text, "world:=obstacles rate:=2");
    assert_eq!(
        choose_launch_value("a:='x y'", "world", "empty"),
        "'a:=x y' world:=empty"
    );
    assert_eq!(
        launch_form_pairs("world:=obstacles", &declared),
        Ok(vec![("world".into(), "obstacles".into())])
    );
}

#[test]
fn a_value_outside_the_choices_is_refused() {
    assert_eq!(
        launch_form_pairs("world:=moon", &[world()]),
        Err(LAUNCH_ARGUMENT_CHOICE
            .replace("{name}", "world")
            .replace("{value}", "moon")
            .replace("{choices}", "empty | obstacles | corridor"))
    );
}

/// The choice to evaluate is remembered in the settings file for the file
/// until its digest changes, so it holds after a restart (#335).
#[test]
fn the_evaluation_choice_holds_after_a_restart_until_the_file_changes() {
    let folder = std::env::temp_dir().join(format!("rosm-memory-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&folder);
    std::fs::create_dir_all(&folder).unwrap();
    let root = folder.join("ws");
    let (file, other) = (folder.join("sim.launch.py"), folder.join("other.launch.py"));
    std::fs::write(&file, "a").unwrap();
    std::fs::write(&other, "a").unwrap();
    let settings = folder.join("ROSM-2/settings.json");
    let store = SettingsStore::at(settings.clone());
    assert_eq!(store.evaluation_approved(&root, &file), Ok(false));
    store.approve_evaluation(&root, &file).unwrap();
    // A restart: a new store reads the same file.
    let store = SettingsStore::at(settings);
    assert_eq!(store.evaluation_approved(&root, &file), Ok(true));
    assert_eq!(store.evaluation_approved(&root, &other), Ok(false));
    assert_eq!(
        store.evaluation_approved(&folder.join("other-ws"), &file),
        Ok(false)
    );
    std::fs::write(&file, "b").unwrap();
    assert_eq!(store.evaluation_approved(&root, &file), Ok(false));
    std::fs::remove_dir_all(&folder).unwrap();
}

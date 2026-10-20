//! Pure tests for the `rosm2` command line (#97): verb routing, selection
//! lookup order, the two messages and the passthrough command.
use rosm2::command::{Invocation, Verb, parse};

fn words(words: &[&str]) -> Vec<String> {
    words.iter().map(|w| (*w).to_owned()).collect()
}

mod verb_routing {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn the_native_verbs_are_open_version_and_help() {
        assert_eq!(rosm2::command::NATIVE_VERBS, ["open", "version", "help"]);
        assert_eq!(
            parse(&words(&["open", "/w"])).unwrap().verb,
            Verb::Open(words(&["/w"]))
        );
        assert_eq!(parse(&words(&["version"])).unwrap().verb, Verb::Version);
        for help in [&["help"][..], &["--help"], &["-h"], &[]] {
            assert_eq!(parse(&words(help)).unwrap().verb, Verb::Help, "{help:?}");
        }
    }

    #[test]
    fn options_before_the_verb_belong_to_rosm2() {
        let invocation = parse(&words(&[
            "--selection",
            "/sel.json",
            "--dry-run",
            "--daemon",
            "service",
            "list",
        ]))
        .unwrap();
        assert_eq!(
            invocation,
            Invocation {
                selection: Some(PathBuf::from("/sel.json")),
                dry_run: true,
                daemon: true,
                verb: Verb::Passthrough(words(&["service", "list"])),
            }
        );
    }

    #[test]
    fn a_selection_option_without_a_path_and_an_unknown_option_are_errors() {
        assert_eq!(
            parse(&words(&["--selection"])).unwrap_err(),
            "--selection needs a path"
        );
        assert_eq!(
            parse(&words(&["--verbose", "topic", "list"])).unwrap_err(),
            "unknown option --verbose; options come before the verb and are --selection <path>, --dry-run and --daemon"
        );
    }

    #[test]
    fn an_unknown_verb_passes_through_with_its_arguments_unchanged() {
        let invocation = parse(&words(["topic", "list", "--dry-run", "-v"].as_slice())).unwrap();
        assert_eq!(
            invocation,
            Invocation {
                selection: None,
                dry_run: false,
                daemon: false,
                verb: Verb::Passthrough(words(&["topic", "list", "--dry-run", "-v"])),
            }
        );
    }
}

mod selection_lookup {
    use rosm2::lookup::{NO_SELECTION, Selected, Source, find_selection, settings_selection};
    use std::path::{Path, PathBuf};

    fn none() -> Result<Option<PathBuf>, String> {
        Ok(None)
    }

    #[test]
    fn the_argument_wins_then_the_environment_then_the_settings_entry() {
        let argument = Some(PathBuf::from("/a.json"));
        let environment = Some(PathBuf::from("/e.json"));
        let settings = || Ok(Some(PathBuf::from("/s.json")));
        assert_eq!(
            find_selection(argument.clone(), environment.clone(), settings),
            Ok(Selected {
                path: PathBuf::from("/a.json"),
                source: Source::Argument
            })
        );
        assert_eq!(
            find_selection(None, environment.clone(), settings),
            Ok(Selected {
                path: PathBuf::from("/e.json"),
                source: Source::Environment
            })
        );
        assert_eq!(
            find_selection(None, None, settings),
            Ok(Selected {
                path: PathBuf::from("/s.json"),
                source: Source::Settings
            })
        );
    }

    #[test]
    fn the_settings_file_is_not_read_when_an_earlier_source_is_present() {
        let unreadable = || Err("settings unreadable".to_owned());
        assert!(find_selection(Some(PathBuf::from("/a.json")), None, unreadable).is_ok());
        assert!(find_selection(None, Some(PathBuf::from("/e.json")), unreadable).is_ok());
        assert_eq!(
            find_selection(None, None, unreadable),
            Err("settings unreadable".to_owned())
        );
    }

    #[test]
    fn no_source_names_the_three_places() {
        assert_eq!(
            find_selection(None, None, none),
            Err(NO_SELECTION.to_owned())
        );
        assert_eq!(
            NO_SELECTION,
            "No runtime selection was found. Pass --selection <path>, set ROSM2_SELECTION, or select a runtime in the window for the workspace that contains the current directory."
        );
    }

    #[test]
    fn the_settings_entry_is_the_selection_of_the_workspace_that_contains_the_directory() {
        let text = r#"{"version":1,"workspaces":{"/w":{"inspector_collapsed":false,"selection":"/w/sel.json"},"/other":{"selection":"/other.json"}}}"#;
        assert_eq!(
            settings_selection(text, Path::new("/w/src/pkg")),
            Ok(Some(PathBuf::from("/w/sel.json")))
        );
        assert_eq!(
            settings_selection(text, Path::new("/w")),
            Ok(Some(PathBuf::from("/w/sel.json")))
        );
        assert_eq!(settings_selection(text, Path::new("/elsewhere")), Ok(None));
        let without_entry = r#"{"version":1,"workspaces":{"/w":{"inspector_collapsed":false}}}"#;
        assert_eq!(settings_selection(without_entry, Path::new("/w")), Ok(None));
    }

    #[test]
    fn a_settings_file_of_another_version_or_shape_is_an_error() {
        assert_eq!(
            settings_selection(r#"{"version":2,"workspaces":{}}"#, Path::new("/w")),
            Err("settings version 2 is not supported; this build reads version 1".to_owned())
        );
        assert!(settings_selection("not json", Path::new("/w")).is_err());
    }
}

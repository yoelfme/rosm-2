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

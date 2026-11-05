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
    fn the_native_verbs_are_open_sim_version_and_help() {
        assert_eq!(
            rosm2::command::NATIVE_VERBS,
            ["open", "sim", "version", "help"]
        );
        assert_eq!(
            parse(&words(&["open", "/w"])).unwrap().verb,
            Verb::Open(words(&["/w"]))
        );
        assert_eq!(parse(&words(&["version"])).unwrap().verb, Verb::Version);
        assert_eq!(
            parse(&words(&["sim", "from-launch"])).unwrap().verb,
            Verb::Sim(words(&["from-launch"]))
        );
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

    #[test]
    fn the_help_text_states_the_passthrough_rule_in_one_sentence() {
        use rosm2::command::{HELP, PASSTHROUGH_RULE};
        assert_eq!(
            PASSTHROUGH_RULE,
            "Every other verb passes through to ros2 unchanged, under the selected runtime context, with the daemon off by default."
        );
        assert!(HELP.lines().any(|line| line == PASSTHROUGH_RULE));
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

mod passthrough_plan {
    use rosm_runtime::{
        context::{Discovery, ResolvedContext, Selection},
        protocol::Identity,
    };
    use rosm2::passthrough::{PROLOGUE, accepts_no_daemon, plan};
    use std::{collections::BTreeMap, path::PathBuf};

    fn resolved() -> ResolvedContext {
        ResolvedContext {
            selection: Selection {
                runtime_prefix: PathBuf::from("/prefix"),
                runtime_lock: PathBuf::from("/runtime.lock"),
                overlays: vec![PathBuf::from("/w/.rosm/runs/build-1-1/install")],
                domain: 86,
                discovery: Discovery {
                    range: "LOCALHOST".into(),
                    static_peers: vec![],
                },
                cwd: PathBuf::from("/w"),
                context_generation: 1,
                run: None,
            },
            identity: Identity {
                context_id: "ros-fixture".into(),
                context_generation: 1,
                run: None,
            },
            effective: serde_json::json!({}),
            environment: BTreeMap::from([
                ("PATH".to_owned(), "/prefix/bin:/usr/bin:/bin".to_owned()),
                ("ROS_DOMAIN_ID".to_owned(), "86".to_owned()),
            ]),
            runtime_lock_sha256: "0".repeat(64),
        }
    }

    #[test]
    fn the_prefix_interpreter_runs_ros2_with_the_overlays_first_and_the_daemon_off() {
        let preview = plan(&resolved(), &super::words(&["topic", "list"]), false);
        assert_eq!(preview.executable, PathBuf::from("/prefix/bin/python"));
        assert_eq!(
            preview.args,
            super::words(&[
                "-I",
                "-B",
                "-c",
                PROLOGUE,
                "/w/.rosm/runs/build-1-1/install/lib/python3.12/site-packages",
                "/prefix/lib/python3.12/site-packages",
                "--",
                "topic",
                "list",
                "--no-daemon",
            ])
        );
        assert_eq!(preview.cwd, PathBuf::from("/w"));
        assert_eq!(
            preview.environment,
            BTreeMap::from([
                ("PATH".to_owned(), "/prefix/bin:/usr/bin:/bin".to_owned()),
                ("ROS_DOMAIN_ID".to_owned(), "86".to_owned()),
                (
                    "ROS_LOG_DIR".to_owned(),
                    "/w/.rosm/command-line/ros-logs".to_owned()
                ),
            ])
        );
    }

    #[test]
    fn the_prologue_puts_the_paths_first_and_names_the_program_ros2() {
        assert_eq!(
            PROLOGUE,
            "import sys; i = sys.argv.index('--'); sys.path[:0] = sys.argv[1:i]; sys.argv = ['ros2'] + sys.argv[i + 1:]; from ros2cli.cli import main; sys.exit(main())"
        );
    }

    #[test]
    fn the_daemon_flag_goes_only_to_the_verbs_that_accept_it() {
        for accepted in [
            ["topic", "list"],
            ["topic", "echo"],
            ["node", "info"],
            ["service", "list"],
            ["param", "get"],
            ["lifecycle", "nodes"],
            ["component", "load"],
        ] {
            assert!(accepts_no_daemon(&super::words(&accepted)), "{accepted:?}");
        }
        for refused in [
            &["topic", "pub"][..],
            &["action", "list"],
            &["service", "call"],
            &["run", "pkg", "exe"],
            &["topic"],
            &["daemon", "stop"],
        ] {
            assert!(!accepts_no_daemon(&super::words(refused)), "{refused:?}");
        }
        let tail = |daemon, words: &[&str]| plan(&resolved(), &super::words(words), daemon).args;
        assert!(!tail(true, &["topic", "list"]).contains(&"--no-daemon".to_owned()));
        assert_eq!(
            tail(false, &["topic", "list", "--no-daemon"])
                .iter()
                .filter(|w| *w == "--no-daemon")
                .count(),
            1
        );
        assert_eq!(
            tail(false, &["topic", "pub", "/t", "std_msgs/msg/String"])
                .last()
                .unwrap(),
            "std_msgs/msg/String"
        );
    }
}

mod open_the_window {
    use rosm2::open::{
        BUNDLE_EXECUTABLE, NATIVES, NO_WINDOW, WINDOW_BINARY, WINDOW_VARIABLE, Window,
        WindowSource, find_window, startup,
    };
    use std::path::{Path, PathBuf};

    fn applications() -> Vec<PathBuf> {
        vec![
            PathBuf::from("/Users/me/Applications"),
            PathBuf::from("/Applications"),
        ]
    }

    #[test]
    fn the_sibling_wins_then_the_variable_then_the_bundles_in_order() {
        let everything = |_: &Path| true;
        let found = find_window(
            Some(Path::new("/build/debug")),
            Some(PathBuf::from("/override/rosm2-app")),
            &applications(),
            everything,
        );
        assert_eq!(
            found,
            Ok(Window {
                path: PathBuf::from("/build/debug/rosm2-app"),
                source: WindowSource::Sibling
            })
        );
        let no_sibling = |path: &Path| !path.starts_with("/build");
        let found = find_window(
            Some(Path::new("/build/debug")),
            Some(PathBuf::from("/override/rosm2-app")),
            &applications(),
            no_sibling,
        );
        assert_eq!(
            found,
            Ok(Window {
                path: PathBuf::from("/override/rosm2-app"),
                source: WindowSource::Environment
            })
        );
        let only_bundles =
            |path: &Path| path.starts_with("/Users") || path.starts_with("/Applications");
        let found = find_window(
            Some(Path::new("/build/debug")),
            Some(PathBuf::from("/override/rosm2-app")),
            &applications(),
            only_bundles,
        );
        assert_eq!(
            found,
            Ok(Window {
                path: PathBuf::from("/Users/me/Applications/ROSM-2.app/Contents/MacOS/rosm2-app"),
                source: WindowSource::Bundle
            })
        );
        let system_bundle = |path: &Path| path.starts_with("/Applications");
        let found = find_window(None, None, &applications(), system_bundle);
        assert_eq!(
            found,
            Ok(Window {
                path: PathBuf::from("/Applications/ROSM-2.app/Contents/MacOS/rosm2-app"),
                source: WindowSource::Bundle
            })
        );
        assert_eq!(WINDOW_BINARY, "rosm2-app");
        assert_eq!(WINDOW_VARIABLE, "ROSM2_APP");
        assert_eq!(BUNDLE_EXECUTABLE, "ROSM-2.app/Contents/MacOS/rosm2-app");
    }

    #[test]
    fn no_window_names_every_place_that_was_checked() {
        let nothing = |_: &Path| false;
        let found = find_window(
            Some(Path::new("/build/debug")),
            Some(PathBuf::from("/override/rosm2-app")),
            &applications(),
            nothing,
        );
        assert_eq!(
            found,
            Err(format!(
                "{NO_WINDOW}\n  /build/debug/rosm2-app\n  /override/rosm2-app (ROSM2_APP)\n  /Users/me/Applications/ROSM-2.app/Contents/MacOS/rosm2-app\n  /Applications/ROSM-2.app/Contents/MacOS/rosm2-app"
            ))
        );
        assert_eq!(
            NO_WINDOW,
            "No window binary rosm2-app was found. Build it beside rosm2, set ROSM2_APP to its path, or install the application bundle. Checked:"
        );
        assert_eq!(
            find_window(None, None, &[], nothing),
            Err(format!(
                "{NO_WINDOW}\n  (nothing: no sibling, no ROSM2_APP, no bundle)"
            ))
        );
    }

    #[test]
    fn the_startup_json_carries_the_workspace_the_explicit_selection_and_the_natives_beside_the_window()
     {
        let window = Path::new("/bin/rosm2-app");
        let none = |_: &Path| false;
        assert_eq!(
            startup(Some(Path::new("/w")), None, window, none),
            serde_json::json!({"workspace": "/w"})
        );
        assert_eq!(
            startup(
                Some(Path::new("/w")),
                Some(Path::new("/s.json")),
                window,
                none
            ),
            serde_json::json!({"workspace": "/w", "selection": "/s.json"})
        );
        assert_eq!(startup(None, None, window, none), serde_json::json!({}));
        assert_eq!(
            startup(None, Some(Path::new("/s.json")), window, none),
            serde_json::json!({"selection": "/s.json"})
        );
        // Each native worker is filled from the window's folder when it is
        // there (#236), and left out when it is not; a harmonic worker alone
        // is filled alone.
        assert_eq!(
            NATIVES,
            [
                ("scene_native", "scene-native"),
                ("harmonic_native", "harmonic-native"),
                ("bridge_native", "bridge-native"),
            ]
        );
        assert_eq!(
            startup(Some(Path::new("/w")), None, window, |path| path
                == Path::new("/bin/harmonic-native")),
            serde_json::json!({"workspace": "/w", "harmonic_native": "/bin/harmonic-native"})
        );
        assert_eq!(
            startup(None, None, window, |_| true),
            serde_json::json!({
                "scene_native": "/bin/scene-native",
                "harmonic_native": "/bin/harmonic-native",
                "bridge_native": "/bin/bridge-native",
            })
        );
    }
}

mod sim_from_launch {
    use super::words;
    use rosm2::command::{FromLaunch, SIM_USAGE, parse_from_launch};
    use std::path::PathBuf;

    #[test]
    fn the_words_give_the_package_file_pairs_output_and_record_topics() {
        assert_eq!(
            parse_from_launch(&words(&[
                "from-launch",
                "demos",
                "sim.launch.py",
                "world:=empty",
                "-o",
                "out/a.sim.yaml",
                "--record",
                "/scan",
                "/odom",
                "rviz:=false",
                "--evaluate",
            ]))
            .unwrap(),
            FromLaunch {
                package: "demos".into(),
                file: "sim.launch.py".into(),
                arguments: vec![
                    ("world".into(), "empty".into()),
                    ("rviz".into(), "false".into())
                ],
                output: PathBuf::from("out/a.sim.yaml"),
                record: words(&["/scan", "/odom"]),
                evaluate: true,
            }
        );
    }

    #[test]
    fn a_wrong_request_names_the_problem() {
        for (request, error) in [
            (&["convert"][..], SIM_USAGE.to_owned()),
            (&["from-launch", "p"], SIM_USAGE.to_owned()),
            (
                &["from-launch", "p", "f.launch.py"],
                format!("rosm2 sim from-launch needs -o <file.sim.yaml>; {SIM_USAGE}"),
            ),
            (
                &["from-launch", "p", "f.launch.py", "-o", "a.json"],
                "the output file a.json must end with .sim.yaml".to_owned(),
            ),
            (
                &[
                    "from-launch",
                    "p",
                    "f.launch.py",
                    "-o",
                    "a.sim.yaml",
                    "--record",
                    "scan",
                ],
                "record topic scan must start with /".to_owned(),
            ),
            (
                &["from-launch", "p", "f.launch.py", "--run"],
                format!("unknown option --run; {SIM_USAGE}"),
            ),
        ] {
            assert_eq!(
                parse_from_launch(&words(request)).unwrap_err(),
                error,
                "{request:?}"
            );
        }
    }
}

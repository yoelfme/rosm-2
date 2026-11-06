//! Launch run (#131): Start on a launch file entry point. The arguments field
//! takes `name:=value` pairs checked against the declared launch arguments,
//! the reader's refusal is the diagnostic, the record kind is `launch`, and a
//! historical launch record lists each process with its exit code.
use rosm_workbench::state::{
    LAUNCH_ARGUMENT_NOT_PAIR, LAUNCH_ARGUMENT_REQUIRED, LAUNCH_ARGUMENT_UNDECLARED,
    launch_argument_pairs,
};
use rosm_workspace::LaunchArgument;

fn declared(name: &str, default: Option<&str>) -> LaunchArgument {
    LaunchArgument {
        name: name.into(),
        default: default.map(Into::into),
        description: None,
        choices: Vec::new(),
    }
}

fn words(text: &[&str]) -> Vec<String> {
    text.iter().map(|w| w.to_string()).collect()
}

mod arguments {
    use super::*;

    #[test]
    fn pairs_of_declared_arguments_are_passed_in_order() {
        assert_eq!(
            launch_argument_pairs(
                &words(&["use_sim_time:=true", "world:=a:=b"]),
                &[
                    declared("use_sim_time", Some("false")),
                    declared("world", None)
                ],
            ),
            Ok(vec![
                ("use_sim_time".into(), "true".into()),
                ("world".into(), "a:=b".into()),
            ])
        );
    }

    #[test]
    fn an_undeclared_name_is_refused_listing_the_declared_names() {
        assert_eq!(
            launch_argument_pairs(
                &words(&["foo:=1"]),
                &[declared("use_sim_time", Some("false"))]
            ),
            Err("Launch argument foo is not declared; declared: use_sim_time".into())
        );
    }

    #[test]
    fn a_required_argument_without_a_value_is_refused_naming_it() {
        assert_eq!(
            launch_argument_pairs(
                &[],
                &[
                    declared("use_sim_time", Some("false")),
                    declared("world", None)
                ]
            ),
            Err("Launch argument world is required".into())
        );
    }

    #[test]
    fn a_word_that_is_not_a_pair_is_refused() {
        assert_eq!(
            launch_argument_pairs(&words(&["--verbose"]), &[]),
            Err("Launch arguments take name:=value: --verbose".into())
        );
    }

    #[test]
    fn with_no_declared_arguments_read_the_reader_decides() {
        // A Python file whose arguments are not readable statically lists
        // none, so the description reader checks the names.
        assert_eq!(
            launch_argument_pairs(&words(&["foo:=1"]), &[]),
            Ok(vec![("foo".into(), "1".into())])
        );
    }

    #[test]
    fn the_refusals_are_templates() {
        assert_eq!(
            LAUNCH_ARGUMENT_NOT_PAIR,
            "Launch arguments take name:=value: {argument}"
        );
        assert_eq!(
            LAUNCH_ARGUMENT_UNDECLARED,
            "Launch argument {name} is not declared; declared: {declared}"
        );
        assert_eq!(
            LAUNCH_ARGUMENT_REQUIRED,
            "Launch argument {name} is required"
        );
    }
}

mod attribution {
    use rosm_workbench::state::WorkbenchState;

    /// The state of a live launch run whose description expects
    /// `/fsm_demo_node` from `fsm_demo_node` and has a process whose node
    /// name is decided at runtime.
    fn live() -> WorkbenchState {
        WorkbenchState {
            launch_nodes: vec![
                ("fsm_demo_node".into(), Some("/fsm_demo_node".into())),
                ("gz-2".into(), None),
            ],
            ..Default::default()
        }
    }

    #[test]
    fn an_expected_node_is_owned_by_the_launch_run_with_its_process() {
        assert_eq!(
            live().node_ownership("/fsm_demo_node"),
            "owned by the launch run, fsm_demo_node"
        );
    }

    #[test]
    fn any_other_node_keeps_external_or_unknown_ownership() {
        assert_eq!(
            live().node_ownership("/talker"),
            "external or unknown ownership"
        );
        assert_eq!(
            WorkbenchState::default().node_ownership("/fsm_demo_node"),
            "external or unknown ownership"
        );
    }

    #[test]
    fn a_process_without_an_expected_name_is_decided_at_runtime() {
        assert_eq!(
            live().runtime_named_processes(),
            vec!["gz-2, node name decided at runtime".to_owned()]
        );
        assert!(
            WorkbenchState::default()
                .runtime_named_processes()
                .is_empty()
        );
    }
}

mod start {
    use rosm_workbench::{
        backend::{Command, Controller, Startup},
        run_record::run_row,
        state::{InputField, WorkbenchState},
    };
    use std::{
        fs,
        os::unix::fs::{PermissionsExt, symlink},
        path::{Path, PathBuf},
        thread,
        time::{Duration, Instant, SystemTime, UNIX_EPOCH},
    };

    fn write(path: &Path, text: &str) {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn wait_for(
        controller: &Controller,
        predicate: impl Fn(&WorkbenchState) -> bool,
    ) -> WorkbenchState {
        let deadline = Instant::now() + Duration::from_secs(6);
        loop {
            let state = controller.snapshot();
            if predicate(&state) {
                return state;
            }
            assert!(
                Instant::now() < deadline,
                "owned={} diagnostic={:?} runs={}",
                state.owned.display(),
                state.diagnostic,
                state.runs.len()
            );
            thread::sleep(Duration::from_millis(5));
        }
    }

    /// Remove the fixture once the backend is done writing under it: the
    /// compression of each finished record runs on a thread of its own and
    /// writes `.zst` files after the run ends (#333).
    fn finish(root: PathBuf, mut controller: Controller) {
        wait_for(&controller, |state| {
            state
                .runs
                .iter()
                .filter(|run| run["historical"] == true)
                .all(|run| {
                    matches!(
                        run["compression"]["state"].as_str(),
                        Some("complete" | "partial")
                    )
                })
        });
        controller.close();
        fs::remove_dir_all(root).unwrap();
    }

    /// A workspace whose package declares `sim.launch.xml` with the one
    /// argument `use_sim_time` and `timer.launch.xml` with an action the
    /// first increment refuses, an inert runtime prefix, and a scripted
    /// supervisor. For a launch kind the supervisor keeps the private spec in
    /// `launch-spec.json`, writes what the executor writes (the merged
    /// stream, one exit file per process and the run's exit file) and waits
    /// for the stop. A run with a process named `live` writes no exit file,
    /// so it stays live until Stop.
    fn fixture() -> (PathBuf, Controller) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "rosm-launch-run-{}-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&root).unwrap();
        let root = fs::canonicalize(root).unwrap();
        let workspace = root.join("workspace");
        let package = workspace.join("src/fixture");
        write(
            &package.join("package.xml"),
            "<package format=\"3\"><name>fixture</name><version>0.1.0</version><export><build_type>ament_python</build_type></export></package>",
        );
        write(
            &package.join("setup.py"),
            "raise RuntimeError('MUST NOT EXECUTE')\n",
        );
        write(
            &package.join("launch/sim.launch.xml"),
            r#"<launch>
  <arg name="use_sim_time" default="false"/>
  <executable cmd="/bin/echo $(var use_sim_time)" name="echo" on_exit="shutdown"/>
  <executable cmd="/bin/sleep 1" name="sleeper"/>
</launch>
"#,
        );
        write(
            &package.join("launch/timer.launch.xml"),
            "<launch>\n  <timer period=\"1.0\">\n    <executable cmd=\"true\"/>\n  </timer>\n</launch>\n",
        );
        write(
            &package.join("launch/live.launch.xml"),
            r#"<launch>
  <node exec="/bin/sleep" args="30" name="fsm_demo_node" exec_name="fsm_demo_node"/>
  <executable cmd="/bin/sleep 30" name="live"/>
</launch>
"#,
        );
        for path in [
            "assets/workers",
            "assets/scripts",
            "assets/runtime-inputs",
            "prefix/bin",
            "prefix/conda-meta",
            "prefix/lib/python3.12/site-packages/rclpy",
        ] {
            fs::create_dir_all(root.join(path)).unwrap();
        }
        for helper in ["workspace_operation.py", "workspace_program.py"] {
            write(
                &root.join("assets/workers").join(helper),
                "# selected fixture asset\n",
            );
        }
        symlink("/usr/bin/python3", root.join("prefix/bin/python")).unwrap();
        write(&root.join("prefix/bin/colcon"), "# not executed\n");
        write(
            &root.join("prefix/lib/librmw_fastrtps_cpp.dylib"),
            "inert metadata; not loaded\n",
        );
        write(&root.join("runtime.lock"), "version: 6\n");
        let selection = root.join("selection.json");
        write(&selection, &serde_json::json!({"runtime_prefix":root.join("prefix"),"runtime_lock":root.join("runtime.lock"),"overlays":[],"domain":86,"discovery":{"range":"LOCALHOST","static_peers":[]},"cwd":workspace,"context_generation":1,"run":null}).to_string());
        let supervisor = root.join("supervisor");
        write(
            &supervisor,
            r#"#!/usr/bin/python3
import json,pathlib,sys
launch=json.loads(sys.stdin.readline());directory=pathlib.Path(sys.argv[2]).parent
live=any(p['name'].startswith('live') for p in (launch.get('launch') or {}).get('processes',[]))
def exit_json(folder,code):
 if live: return
 temporary=folder/'exit.pending';temporary.write_text(json.dumps({'returncode':code}));temporary.rename(folder/'exit.json')
if launch.get('launch'):
 (pathlib.Path(__file__).parent/'launch-spec.json').write_text(json.dumps(launch))
 merged=[]
 for code,process in enumerate(launch['launch']['processes']):
  folder=directory/'processes'/process['name'];folder.mkdir(parents=True)
  merged.append('[%s] %s\n'%(process['name'],' '.join(process['argv'][1:])))
  exit_json(folder,code)
 (directory/'stdout.log').write_text(''.join(merged))
else:
 for name in ['stdout.log','stderr.log']: (directory/name).write_text('')
 (directory/'install').mkdir()
exit_json(directory,0)
for line in sys.stdin:
 if json.loads(line)['type']=='stop': break
"#,
        );
        fs::set_permissions(&supervisor, fs::Permissions::from_mode(0o700)).unwrap();
        let controller = Controller::start(Startup {
            workspace: Some(workspace.clone()),
            selection: Some(selection),
            repository: Some(root.join("assets")),
            supervisor: Some(supervisor),
            evidence_root: Some(workspace.join(".rosm/runs")),
            ..Default::default()
        });
        wait_for(&controller, |state| state.preview.is_some());
        controller.send(Command::Build);
        wait_for(&controller, |state| !state.is_busy() && state.build_ready);
        (root, controller)
    }

    fn select(controller: &Controller, name: &str, arguments: &str) {
        controller.send(Command::SelectEntryPoint {
            package: "fixture".into(),
            name: name.into(),
        });
        wait_for(controller, |state| {
            state
                .entrypoint
                .as_deref()
                .is_some_and(|program| program.ends_with(name))
        });
        controller.send(Command::SetArguments(arguments.into()));
        wait_for(controller, |state| state.arguments.text == arguments);
    }

    #[test]
    fn start_on_a_launch_file_records_a_launch_run_with_its_row_and_process_exits() {
        let (root, controller) = fixture();
        select(&controller, "sim.launch.xml", "use_sim_time:=true");
        controller.send(Command::Start);
        let state = wait_for(&controller, |state| {
            state
                .runs
                .first()
                .is_some_and(|run| run["kind"] == "launch" && run["historical"] == true)
        });
        let record = &state.runs[0];
        let id = record["id"].as_str().unwrap().to_owned();
        assert!(id.starts_with("launch-"), "{id}");
        assert_eq!(record["status"], "exited 0");
        assert!(
            run_row(record).starts_with(&format!("{id}, launch, exited 0, ")),
            "{}",
            run_row(record)
        );
        // The supervisor got the description with the given argument applied.
        let spec: serde_json::Value =
            serde_json::from_slice(&fs::read(root.join("launch-spec.json")).unwrap()).unwrap();
        assert_eq!(
            spec["launch"]["processes"][0]["argv"],
            serde_json::json!(["/bin/echo", "true"])
        );
        // The Run output tab shows the merged stream.
        assert!(
            state
                .log
                .iter()
                .any(|line| line.text.contains("[echo-1] true")),
            "{:?}",
            state.log
        );
        // The historical record lists each process with its exit code.
        controller.send(Command::History(id.clone()));
        let state = wait_for(&controller, |state| state.historical_output.is_some());
        let (shown, output) = state.historical_output.unwrap();
        assert_eq!(shown, id);
        assert!(
            output.starts_with("echo-1, exit 0\nsleeper-2, exit 1\n"),
            "{output}"
        );
        finish(root, controller);
    }

    #[test]
    fn the_live_launch_run_owns_its_expected_nodes_until_it_ends() {
        let (root, controller) = fixture();
        select(&controller, "live.launch.xml", "");
        controller.send(Command::Start);
        let state = wait_for(&controller, |state| !state.launch_nodes.is_empty());
        assert_eq!(
            state.node_ownership("/fsm_demo_node"),
            "owned by the launch run, fsm_demo_node-1"
        );
        assert_eq!(
            state.node_ownership("/other"),
            "external or unknown ownership"
        );
        assert_eq!(
            state.runtime_named_processes(),
            vec!["live-2, node name decided at runtime".to_owned()]
        );
        controller.send(Command::Stop);
        // Wait for the background compression too, so it does not refill the
        // folder while the teardown removes it.
        let state = wait_for(&controller, |state| {
            state.runs.first().is_some_and(|run| {
                run["kind"] == "launch"
                    && run["historical"] == true
                    && !run["compression"].is_null()
            })
        });
        assert_eq!(
            state.node_ownership("/fsm_demo_node"),
            "external or unknown ownership"
        );
        assert!(state.runtime_named_processes().is_empty());
        finish(root, controller);
    }

    #[test]
    fn an_undeclared_argument_is_refused_before_start() {
        let (root, controller) = fixture();
        select(&controller, "sim.launch.xml", "foo:=1");
        controller.send(Command::Start);
        let refused = |state: &WorkbenchState| {
            state.field_error(InputField::Arguments)
                == Some("Launch argument foo is not declared; declared: use_sim_time")
        };
        let state = wait_for(&controller, refused);
        // The refusal belongs to the arguments field, not the banner (#139).
        assert_eq!(state.diagnostic, None);
        assert!(!root.join("launch-spec.json").exists());
        assert!(state.runs.iter().all(|run| run["kind"] != "launch"));
        // The first edit clears it; the next refused Start shows it again.
        controller.send(Command::SetArguments("foo:=2".into()));
        let state = wait_for(&controller, |state| state.arguments.text == "foo:=2");
        assert_eq!(state.field_error(InputField::Arguments), None);
        controller.send(Command::Start);
        let state = wait_for(&controller, |state| {
            state.field_error(InputField::Arguments).is_some()
        });
        assert_eq!(
            state.field_error(InputField::Arguments),
            Some("Launch argument foo is not declared; declared: use_sim_time")
        );
        assert_eq!(state.diagnostic, None);
        finish(root, controller);
    }

    #[test]
    fn a_reader_refusal_is_the_diagnostic() {
        let (root, controller) = fixture();
        select(&controller, "timer.launch.xml", "");
        controller.send(Command::Start);
        let state = wait_for(&controller, |state| state.diagnostic.is_some());
        let file = root.join("workspace/src/fixture/launch/timer.launch.xml");
        assert_eq!(
            state.diagnostic.as_deref(),
            Some(
                rosm_workspace::launch::UNSUPPORTED_ACTION
                    .replace("{name}", "timer")
                    .replace("{file}", &file.display().to_string())
                    .as_str()
            )
        );
        assert!(!root.join("launch-spec.json").exists());
        finish(root, controller);
    }
}

mod document {
    use rosm_workbench::{
        run_record::{PROCESS_EXIT, PROCESS_NO_EXIT, run_row},
        state::{
            EXTERNAL_OWNERSHIP, LAUNCH_ARGUMENT_NOT_PAIR, LAUNCH_ARGUMENT_REQUIRED,
            LAUNCH_ARGUMENT_UNDECLARED, NODE_NAME_AT_RUNTIME, OWNED_BY_LAUNCH_RUN, OwnedInput,
            OwnedRun,
        },
    };
    use rosm_workspace::LAUNCH_KIND;

    fn section() -> String {
        named("Launch run")
    }

    fn named(heading: &str) -> String {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../docs/development/workbench.md");
        let document =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        document
            .split(&format!("## {heading}"))
            .nth(1)
            .unwrap_or_else(|| panic!("section {heading:?}"))
            .split("\n## ")
            .next()
            .unwrap()
            .to_owned()
    }

    #[test]
    fn the_launch_run_section_records_every_string() {
        let section = section();
        for text in [
            LAUNCH_ARGUMENT_NOT_PAIR,
            LAUNCH_ARGUMENT_UNDECLARED,
            LAUNCH_ARGUMENT_REQUIRED,
            PROCESS_EXIT,
            PROCESS_NO_EXIT,
            "{id}, launch, {status}, {size}",
            "launch exited {code}",
            "[{process}] {line}",
            OWNED_BY_LAUNCH_RUN,
            NODE_NAME_AT_RUNTIME,
            EXTERNAL_OWNERSHIP,
        ] {
            assert!(
                section.contains(&format!("| {text} |")),
                "the Launch run section has the row {text:?}"
            );
        }
        for phrase in [
            "`launch_argument_pairs`",
            "`process_exits`",
            "`UNSUPPORTED_ACTION`",
            "processes/{name}/exit.json",
            "ADR 0005",
            "`node_ownership`",
            "`runtime_named_processes`",
        ] {
            assert!(section.contains(phrase), "the section names {phrase}");
        }
        // The rows the table shows are the ones the code builds.
        assert_eq!(
            run_row(&serde_json::json!({"id":"{id}","kind":LAUNCH_KIND,"status":"{status}","size_bytes":0}))
                .replace("0 bytes", "{size}"),
            "{id}, launch, {status}, {size}"
        );
        let finished = OwnedRun::Running
            .apply(OwnedInput::Finished {
                kind: LAUNCH_KIND.into(),
                exit: Some(0),
                stop_requested: false,
            })
            .unwrap();
        assert_eq!(finished.display(), "launch exited 0");
    }

    /// The Graph view's description of its rows names the ownership texts (#132).
    #[test]
    fn the_graph_view_section_names_the_ownership_texts() {
        let section = named("Parameters of a selected node");
        for text in [
            EXTERNAL_OWNERSHIP,
            OWNED_BY_LAUNCH_RUN,
            NODE_NAME_AT_RUNTIME,
        ] {
            assert!(
                section.contains(&format!("`{text}`")),
                "the Graph view paragraph names {text:?}"
            );
        }
    }
}

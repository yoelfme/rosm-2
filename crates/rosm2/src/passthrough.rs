//! The passthrough command: the selected prefix interpreter runs the ros2
//! entry point under the resolved context environment, with the overlay
//! site-packages first and the daemon off by default.
use rosm_runtime::context::ResolvedContext;
use rosm_workspace::CommandPreview;

/// The `-c` program. The interpreter runs with `-I -B`, so no environment
/// variable or working directory reaches `sys.path`; the site-packages
/// directories arrive as arguments before `--`, overlays first, the way
/// `workers/workspace_program.py` inserts them for owned programs. The
/// program name is set to `ros2` so its usage text reads as ros2's does.
pub const PROLOGUE: &str = "import sys; i = sys.argv.index('--'); sys.path[:0] = sys.argv[1:i]; sys.argv = ['ros2'] + sys.argv[i + 1:]; from ros2cli.cli import main; sys.exit(main())";

/// The log directory under the selection's working directory.
pub const LOG_DIRECTORY: &str = ".rosm/command-line/ros-logs";

/// The ros2 verbs whose parser takes `--no-daemon`, read from ros2cli 0.32.11
/// in the pinned prefix: every verb that calls
/// `ros2cli.node.strategy.add_arguments`. The other verbs reject the flag,
/// so they are passed unchanged even though some of them spawn a daemon.
pub const NO_DAEMON_VERBS: [(&str, &[&str]); 6] = [
    ("component", &["list", "load", "standalone", "unload"]),
    ("lifecycle", &["get", "list", "nodes", "set"]),
    ("node", &["info", "list"]),
    (
        "param",
        &["delete", "describe", "dump", "get", "list", "load", "set"],
    ),
    ("service", &["info", "list"]),
    ("topic", &["echo", "find", "info", "list", "type"]),
];

/// Whether `words` starts with a group and verb that accept `--no-daemon`.
pub fn accepts_no_daemon(words: &[String]) -> bool {
    let [group, verb, ..] = words else {
        return false;
    };
    NO_DAEMON_VERBS
        .iter()
        .any(|(g, verbs)| g == group && verbs.contains(&verb.as_str()))
}

/// The exact command for `words`, without executing it. `daemon` keeps the
/// ros2 daemon by leaving the flag out.
pub fn plan(resolved: &ResolvedContext, words: &[String], daemon: bool) -> CommandPreview {
    let selection = &resolved.selection;
    let site_packages = |prefix: &std::path::Path| {
        prefix
            .join("lib/python3.12/site-packages")
            .to_string_lossy()
            .into_owned()
    };
    let mut args = vec![
        "-I".to_owned(),
        "-B".to_owned(),
        "-c".to_owned(),
        PROLOGUE.to_owned(),
    ];
    args.extend(selection.overlays.iter().map(|p| site_packages(p)));
    args.push(site_packages(&selection.runtime_prefix));
    args.push("--".to_owned());
    args.extend_from_slice(words);
    if !daemon && accepts_no_daemon(words) && !words.iter().any(|w| w == "--no-daemon") {
        args.push("--no-daemon".to_owned());
    }
    let mut environment = resolved.environment.clone();
    environment.insert(
        "ROS_LOG_DIR".into(),
        selection
            .cwd
            .join(LOG_DIRECTORY)
            .to_string_lossy()
            .into_owned(),
    );
    CommandPreview {
        executable: selection.runtime_prefix.join("bin/python"),
        args,
        cwd: selection.cwd.clone(),
        environment,
    }
}

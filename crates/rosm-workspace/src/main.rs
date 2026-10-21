use rosm_runtime::{context::Selection, protocol::RunIdentity};
use rosm_workspace::{OwnedOperation, PreparedWorkspace, Workspace};
use std::{
    fs::File,
    io::{BufRead, Write},
    path::{Path, PathBuf},
    sync::mpsc,
    thread,
    time::Duration,
};
fn prepared(root: &str, selection_file: &str) -> Result<PreparedWorkspace, String> {
    let selection: Selection =
        serde_json::from_reader(File::open(selection_file).map_err(|e| e.to_string())?)
            .map_err(|e| e.to_string())?;
    Workspace::open(root)?.prepare_with_manifest(
        selection,
        None,
        rosm_workspace::manifest_path(Path::new(selection_file)).as_deref(),
    )
}
fn supervisor() -> Result<PathBuf, String> {
    Ok(std::env::current_exe()
        .map_err(|e| e.to_string())?
        .with_file_name("rosm-supervisor"))
}
fn drive(operation: &mut OwnedOperation) -> Result<(), String> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        for line in std::io::stdin().lock().lines() {
            if line.ok().is_some_and(|s| s == "stop") {
                let _ = sender.send(());
            }
        }
    });
    loop {
        if receiver.try_recv().is_ok() {
            operation.stop()?;
        }
        let update = operation.poll()?;
        print!("{}", update.stdout);
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        eprint!("{}", update.stderr);
        if update.finished {
            return if update.exit_code == Some(0) || update.stopped {
                Ok(())
            } else {
                Err(format!(
                    "operation ended with {:?}; evidence: {}",
                    update.exit_code,
                    operation.evidence_dir().display()
                ))
            };
        }
        thread::sleep(Duration::from_millis(40));
    }
}
fn execute() -> Result<(), String> {
    let args: Vec<_> = std::env::args().collect();
    match args.as_slice() {
        [_, command, root] if command == "inspect" => println!("{}",serde_json::to_string_pretty(&Workspace::open(root)?).map_err(|e| e.to_string())?),
        [_, command, root, selection, evidence] if command == "preview" => println!("{}",serde_json::to_string_pretty(&prepared(root,selection)?.build_preview(Path::new(evidence))?).map_err(|e|e.to_string())?),
        [_, command, root, selection, evidence] if command == "build" => {
            let prepared = prepared(root,selection)?;
            let mut operation = prepared.start_build(&supervisor()?,Path::new(evidence))?;
            drive(&mut operation)?;
            let built = prepared.finish_build(&mut operation)?;
            eprintln!("Workspace ready; context {}; evidence {}",built.identity().context_id,built.build_evidence.display());
        },
        [_, command, root, selection, build_evidence, run_evidence, script, rest @ ..] if command == "run" => {
            let prepared = prepared(root,selection)?;
            let built = prepared.open_build(Path::new(build_evidence))?;
            let run = RunIdentity{id: format!("local-{}-{}",std::process::id(),std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_err(|e|e.to_string())?.as_nanos()),generation:1};
            let mut operation = built.launch_python(Path::new(script),rest,run,&supervisor()?,Path::new(run_evidence))?;
            drive(&mut operation)?;
        },
        _ => return Err("usage: rosm-workspace inspect <workspace> | preview|build <workspace> <selection.json> <new-absolute-evidence-dir> | run <workspace> <selection.json> <successful-build-dir> <new-run-dir> <script> [arguments...]\nType stop on stdin to stop an operation.".into()),
    }
    Ok(())
}
fn main() {
    if let Err(error) = execute() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

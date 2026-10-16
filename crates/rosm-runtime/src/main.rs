use std::path::Path;

fn main() {
    let args: Vec<_> = std::env::args().collect();
    let result = match args.as_slice() {
        [_, mode, selection, directory] if mode == "ros-context" => rosm_runtime::context::observe(Path::new(selection), Path::new(directory)),
        [_, mode, spec, directory] if mode == "run" => rosm_runtime::supervision::supervise(Path::new(spec), Path::new(directory)),
        [_, mode, spec, directory] if mode == "reaper" => rosm_runtime::supervision::reaper(Path::new(spec), Path::new(directory)),
        [_, mode, spec, directory] if mode == "guardian" => rosm_runtime::supervision::guardian(Path::new(spec), Path::new(directory)),
        [_, mode, directory] if mode == "recover" => rosm_runtime::diagnostics::recover(Path::new(directory)),
        [_, mode, index] if mode == "evaluate" => rosm_runtime::evidence::evaluate_file(Path::new(index)),
        _ => Err("usage: rosm-supervisor run <launch.json> <new-evidence-directory> | ros-context <selection.json> <new-evidence-directory> | recover <run-directory> | evaluate <index.json>".into()),
    };
    if let Err(error) = result {
        eprintln!("{error}");
        std::process::exit(1);
    }
}

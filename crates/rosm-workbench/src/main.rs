#[cfg(target_os = "macos")]
mod ui;
#[cfg(target_os = "macos")]
use rosm_workbench::{backend, layout, run_record, settings, state};
fn main() {
    #[cfg(target_os = "macos")]
    {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        if args.first().is_some_and(|a| a == "--help") {
            println!(
                "rosm-workbench [startup.json]\nNative ROS workbench. Configuration selects workspace, runtime selection JSON, program, literal arguments, supervisor, evidence_root and optional editor argv. Opening a workspace does not build or run project code. Optional start_simulation explicitly starts the configured simulation on launch."
            );
            return;
        }
        let startup = if let Some(path) = args.first() {
            match std::fs::File::open(path)
                .map_err(|e| e.to_string())
                .and_then(|f| {
                    serde_json::from_reader::<_, backend::Startup>(f).map_err(|e| e.to_string())
                }) {
                Ok(s) => s,
                Err(e) => {
                    eprintln!("Cannot open workbench configuration: {e}");
                    std::process::exit(2);
                }
            }
        } else {
            backend::Startup::default()
        };
        ui::run(startup);
    }
    #[cfg(not(target_os = "macos"))]
    {
        eprintln!(
            "The native workbench currently requires macOS. Use rosm-workspace for portable infrastructure checks."
        );
        std::process::exit(2);
    }
}

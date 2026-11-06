#[cfg(target_os = "macos")]
mod ui;
#[cfg(target_os = "macos")]
use rosm_workbench::{
    backend, console, layout, overlays, run_record, settings, state, tokens, views,
};
fn main() {
    #[cfg(target_os = "macos")]
    {
        let args: Vec<_> = std::env::args_os().skip(1).collect();
        if args.first().is_some_and(|a| a == "--help") {
            println!("{}", state::usage());
            return;
        }
        let startup = if let Some(path) = args.first() {
            match backend::read_startup(std::path::Path::new(path)) {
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

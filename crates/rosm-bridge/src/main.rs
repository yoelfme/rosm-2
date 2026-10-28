use rosm_bridge::{BridgeConfig, BridgeSession, Result};
use serde_json::json;
use std::{
    fs,
    io::{self, BufRead},
    path::Path,
};
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: rosm-bridge identity SELECTION.json | serve CONFIG.json".into());
    }
    if args[1] == "identity" {
        let selected = rosm_runtime::context::Selection::read(Path::new(&args[2]))
            .map_err(|e| e.to_string())?;
        let resolved = rosm_runtime::context::resolve(selected).map_err(|e| e.to_string())?;
        println!("{}", serde_json::to_string(&resolved.identity)?);
        return Ok(());
    }
    if args[1] != "serve" {
        return Err("unknown bridge mode".into());
    }
    let config: BridgeConfig = serde_json::from_slice(&fs::read(&args[2])?)?;
    let mut bridge = BridgeSession::start(config)?;
    println!("{}", json!({"ready":true,"status":bridge.status()}));
    for line in io::stdin().lock().lines() {
        match line?.as_str() {
            "status" => println!("{}", serde_json::to_string(&bridge.status())?),
            "stop" => break,
            _ => return Err("unsupported bridge control".into()),
        }
    }
    bridge.stop()?;
    println!("{}", serde_json::to_string(&bridge.status())?);
    Ok(())
}

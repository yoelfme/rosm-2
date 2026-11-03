use rosm_scene::{CameraCommand, Result, SceneConfig, SceneSession};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    fs,
    io::{self, BufRead},
    thread,
    time::{Duration, Instant},
};

fn next_frame(session: &mut SceneSession) -> Result<rosm_scene::OwnedFrame> {
    let deadline = Instant::now() + Duration::from_secs(3);
    loop {
        if let Some(frame) = session.frame()? {
            return Ok(frame);
        }
        if Instant::now() >= deadline {
            return Err("no native frame before deadline".into());
        }
        thread::sleep(Duration::from_millis(10));
    }
}
fn main() -> Result<()> {
    let args: Vec<_> = std::env::args().collect();
    if args.len() != 3 {
        return Err("usage: rosm-scene check|serve CONFIG.json".into());
    }
    let config: SceneConfig = serde_json::from_slice(&fs::read(&args[2])?)?;
    let evidence_dir = config.evidence.clone();
    let mut session = SceneSession::start(config)?;
    if args[1] == "serve" {
        println!("{}", json!({"ready":true,"scene":session.scene()?}));
        for line in io::stdin().lock().lines() {
            let v: Value = serde_json::from_str(&line?)?;
            let result=match v["operation"].as_str(){
                Some("scene")=>session.scene(),
                Some("frame")=>session.frame().map(|f|f.map(|f|json!({"descriptor":f.descriptor,"sha256":format!("{:x}",Sha256::digest(&f.pixels))})).unwrap_or(Value::Null)),
                Some("camera")=>session.command(serde_json::from_value(v["arguments"].clone())?),
                Some("stop")=>break,
                _=>Err("unsupported CLI operation".into()),
            };
            println!(
                "{}",
                match result {
                    Ok(v) => json!({"result":v}),
                    Err(e) => json!({"error":e.to_string()}),
                }
            );
        }
    } else if args[1] == "producer-death" {
        next_frame(&mut session)?;
        let pid = session.scene()?["producer_pid"]
            .as_i64()
            .ok_or("missing producer identity")? as i32;
        if unsafe { libc::kill(pid, libc::SIGKILL) } != 0 {
            return Err(std::io::Error::last_os_error().into());
        }
        thread::sleep(Duration::from_millis(300));
        let error = match session.frame() {
            Err(e) => e.to_string(),
            Ok(_) => return Err("dead renderer remained live".into()),
        };
        let evidence = json!({"schema":1,"status":"passed","injection":"SIGKILL selected owned renderer","producer_pid":pid,"observed_invalidation":error});
        fs::write(
            evidence_path(&args[2])?,
            serde_json::to_vec_pretty(&evidence)?,
        )?;
        println!("{}", evidence);
        return Ok(());
    } else if args[1] == "meshes" || args[1] == "burger" {
        // #183: meshes, lights and material diagnostics on a fixture world.
        let state = session.scene()?;
        let visuals: Vec<&str> = state["entities"]
            .as_array()
            .ok_or("no entities")?
            .iter()
            .filter(|e| e["kind"] == "visual")
            .filter_map(|e| e["name"].as_str())
            .collect();
        let diagnostics = state["diagnostics"]
            .as_array()
            .ok_or("no diagnostics list")?;
        let frame = next_frame(&mut session)?;
        // The frame is evidence whether or not the checks below hold.
        fs::write(evidence_dir.join("first.bgra"), &frame.pixels)?;
        // A frame timing sample with the meshes loaded: the worker's capture
        // interval and the host interval between two received frames, each
        // on its own clock. Evidence only: the scene check has no numeric
        // gate for it.
        let host = Instant::now();
        let second = next_frame(&mut session)?;
        let timing = json!({
            "capture_interval_ms": second.descriptor.capture_ns.saturating_sub(frame.descriptor.capture_ns) as f64 / 1e6,
            "host_interval_ms": host.elapsed().as_secs_f64() * 1e3,
            "gate": Value::Null,
        });
        let centre = {
            let d = &frame.descriptor;
            let at = (d.height as usize / 2 * d.width as usize + d.width as usize / 2) * 4;
            frame.pixels[at..at + 3].to_vec()
        };
        if args[1] == "meshes" {
            if diagnostics != &[json!("pbr_visual: material pbr not rendered")] {
                return Err(format!("unexpected diagnostics {diagnostics:?}").into());
            }
            if !visuals.contains(&"cube_visual") || !visuals.contains(&"pbr_visual") {
                return Err(format!("mesh or PBR visual absent from {visuals:?}").into());
            }
            // The camera targets the cube; the sun lights it beyond the 0.15 ambient.
            if centre.iter().max().copied().unwrap_or(0) < 80 {
                return Err(format!("centre pixel not lit: {centre:?}").into());
            }
            let pick = session.command(CameraCommand::Pick {
                x: 0.5,
                y: 0.5,
                sequence: frame.descriptor.sequence,
            })?;
            let cube = state["entities"]
                .as_array()
                .unwrap()
                .iter()
                .find(|e| e["name"] == "cube_visual")
                .map(|e| e["id"].clone());
            if pick["stale"] != false || cube.is_none() || Some(&pick["entity"]) != cube.as_ref() {
                return Err(format!("centre pick is not the mesh cube: {pick}").into());
            }
        } else {
            for name in [
                "base_visual",
                "lidar_sensor_visual",
                "wheel_left_visual",
                "wheel_right_visual",
            ] {
                if !visuals.contains(&name) {
                    return Err(format!("{name} absent from {visuals:?}").into());
                }
            }
            if !diagnostics.is_empty() {
                return Err(format!("burger meshes not drawn: {diagnostics:?}").into());
            }
        }
        session.stop()?;
        let evidence = json!({"schema":1,"status":"passed","case":args[1],"scene":state,"first":frame.descriptor,"first_sha256":format!("{:x}",Sha256::digest(&frame.pixels)),"centre_rgb":centre,"timing":timing,"limitations":["the timing sample is evidence, not a gate: the scene check has no numeric presentation gate"]});
        fs::write(
            evidence_path(&args[2])?,
            serde_json::to_vec_pretty(&evidence)?,
        )?;
        println!("{}", evidence);
        return Ok(());
    } else if args[1] == "check" {
        let initial = session.scene()?;
        if initial["entities"].as_array().is_none_or(Vec::is_empty) {
            return Err("no authoritative entities".into());
        }
        // #248: a followed body keeps its offset from the camera while it
        // falls; Follow off and Reset camera stop it, and an absent entity
        // is refused.
        let body = initial["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["name"] == "reset_body")
            .ok_or("missing reset_body")?["id"]
            .as_u64()
            .ok_or("invalid entity ID")?;
        if session
            .command(CameraCommand::Follow {
                entity: Some(u64::MAX),
            })
            .is_ok()
        {
            return Err("follow accepted an absent entity".into());
        }
        let offset = |state: &Value| -> Result<[f64; 3]> {
            let position = state["entities"]
                .as_array()
                .and_then(|v| v.iter().find(|e| e["id"] == body))
                .ok_or("followed body absent")?["position"]
                .clone();
            Ok([0, 1, 2].map(|i| {
                state["camera_position"][i].as_f64().unwrap_or(f64::NAN)
                    - position[i].as_f64().unwrap_or(f64::NAN)
            }))
        };
        session.command(CameraCommand::Follow { entity: Some(body) })?;
        let follow_start = session.scene()?;
        for _ in 0..10 {
            next_frame(&mut session)?;
        }
        let follow_end = session.scene()?;
        let (start, end) = (offset(&follow_start)?, offset(&follow_end)?);
        if follow_end["following"] != body
            || start
                .iter()
                .zip(end)
                .any(|(a, b)| (a - b).abs() >= 1e-6 || (a - b).is_nan())
        {
            return Err(format!("follow offset moved: {start:?} to {end:?}").into());
        }
        for stop in [
            CameraCommand::Follow { entity: None },
            CameraCommand::ResetCamera,
        ] {
            session.command(CameraCommand::Follow { entity: Some(body) })?;
            session.command(stop.clone())?;
            if !session.scene()?["following"].is_null() {
                return Err(format!("{stop:?} kept following").into());
            }
        }
        let first = next_frame(&mut session)?;
        if first
            .pixels
            .chunks_exact(4)
            .all(|p| p == &first.pixels[..4])
        {
            return Err("native scene is uniformly colored".into());
        }
        fs::write(evidence_dir.join("first.bgra"), &first.pixels)?;
        let first_hash = format!("{:x}", Sha256::digest(&first.pixels));
        session.command(CameraCommand::Orbit { x: 65., y: 20. })?;
        let orbit = next_frame(&mut session)?;
        let orbit_hash = format!("{:x}", Sha256::digest(&orbit.pixels));
        if first_hash == orbit_hash {
            return Err("camera orbit did not change rendered scene".into());
        }
        session.command(CameraCommand::Pan { x: 15., y: 10. })?;
        next_frame(&mut session)?;
        session.command(CameraCommand::Zoom { amount: 0.4 })?;
        next_frame(&mut session)?;
        let entity = initial["entities"]
            .as_array()
            .unwrap()
            .iter()
            .find(|e| e["kind"] == "visual")
            .ok_or("no visual")?["id"]
            .as_u64()
            .ok_or("invalid entity ID")?;
        session.command(CameraCommand::Focus { entity })?;
        let focused = next_frame(&mut session)?;
        let pick = session.command(CameraCommand::Pick {
            x: 0.5,
            y: 0.5,
            sequence: focused.descriptor.sequence,
        })?;
        if pick["stale"] != false || pick["entity"].is_null() {
            return Err("fresh frame pick did not identify actual native entity".into());
        }
        // A displayed frame may lag acquisitions on the background render pump.
        for _ in 0..2 {
            next_frame(&mut session)?;
        }
        let retained = session.command(CameraCommand::Pick {
            x: 0.5,
            y: 0.5,
            sequence: focused.descriptor.sequence,
        })?;
        if retained["stale"] != false || retained["entity"] != pick["entity"] {
            return Err("retained presented frame lost its own native pick snapshot".into());
        }
        for _ in 0..2 {
            next_frame(&mut session)?;
        }
        let evicted = session.command(CameraCommand::Pick {
            x: 0.5,
            y: 0.5,
            sequence: focused.descriptor.sequence,
        })?;
        if evicted["stale"] != true {
            return Err("evicted frame pick was not rejected".into());
        }
        let stale = session.command(CameraCommand::Pick {
            x: 0.5,
            y: 0.5,
            sequence: 0,
        })?;
        if stale["stale"] != true {
            return Err("stale pick not rejected".into());
        }
        session.command(CameraCommand::Visible { visible: false })?;
        let hidden = session.scene()?;
        thread::sleep(Duration::from_millis(150));
        if session.frame()?.is_some() || session.scene()?["sequence"] != hidden["sequence"] {
            return Err("hidden view kept rendering".into());
        }
        session.command(CameraCommand::Visible { visible: true })?;
        session.command(CameraCommand::Resize {
            width: 0,
            height: 0,
        })?;
        if session.frame()?.is_some() {
            return Err("zero-size view produced frame".into());
        }
        session.command(CameraCommand::Resize {
            width: 320,
            height: 200,
        })?;
        let resized = next_frame(&mut session)?;
        if resized.descriptor.width != 320
            || resized.descriptor.height != 200
            || resized.descriptor.size_generation != 3
        {
            return Err("resize descriptor mismatch".into());
        }
        thread::sleep(Duration::from_millis(500));
        let slow = next_frame(&mut session)?;
        if slow.descriptor.dropped == 0 {
            return Err("slow consumer did not report superseded previews".into());
        }
        let final_scene = session.scene()?;
        if initial["sensors"].as_array().is_none_or(Vec::is_empty)
            || initial["sensors"] != final_scene["sensors"]
        {
            return Err("owned camera changed authoritative sensor extrinsics".into());
        }
        let body_z = |state: &Value| {
            state["entities"]
                .as_array()
                .and_then(|v| v.iter().find(|e| e["name"] == "reset_body"))
                .and_then(|e| e["position"][2].as_f64())
        };
        if (body_z(&initial).ok_or("missing initial body")?
            - body_z(&final_scene).ok_or("missing live body")?)
        .abs()
            < 0.01
        {
            return Err("scene did not track moving native body".into());
        }
        session.stop()?;
        let evidence = json!({"schema":1,"status":"passed","initial_scene":initial,"final_scene":final_scene,"first":first.descriptor,"first_sha256":first_hash,"orbit_sha256":orbit_hash,"resized":resized.descriptor,"slow_consumer":slow.descriptor,"follow_start":follow_start,"follow_end":follow_end,"pick":pick,"retained_pick":retained,"evicted_pick":evicted,"stale_pick":stale,"hidden":hidden,"limitations":["bounded primitive native scene; not generic asset qualification","timing measurements are hooks, not release performance qualification","sensor delivery uses its separate path"]});
        fs::write(
            evidence_path(&args[2])?,
            serde_json::to_vec_pretty(&evidence)?,
        )?;
        println!("{}", evidence);
        return Ok(());
    } else {
        return Err("unknown CLI command".into());
    }
    session.stop()
}
fn evidence_path(path: &str) -> Result<std::path::PathBuf> {
    let c: SceneConfig = serde_json::from_slice(&fs::read(path)?)?;
    Ok(c.evidence.join("result.json"))
}

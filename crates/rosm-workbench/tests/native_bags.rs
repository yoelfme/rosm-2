//! A compressed MCAP bag stays readable by the pinned runtime's `ros2 bag`
//! commands (#80). This test runs only with the native Jazzy prefix, in the
//! pattern of the native workspace test.
use std::{
    collections::BTreeMap,
    fs,
    io::BufWriter,
    path::Path,
    process::Command,
    time::{SystemTime, UNIX_EPOCH},
};

fn cdr_string(text: &str) -> Vec<u8> {
    let mut data = vec![0x00, 0x01, 0x00, 0x00];
    data.extend((text.len() as u32 + 1).to_le_bytes());
    data.extend(text.as_bytes());
    data.push(0);
    data
}

#[test]
#[ignore = "requires the locked native Jazzy prefix; set ROSM_NATIVE_PREFIX"]
fn ros2_bag_info_and_play_open_a_compressed_mcap_bag() {
    let prefix = std::env::var("ROSM_NATIVE_PREFIX").expect("ROSM_NATIVE_PREFIX is required");
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .canonicalize()
        .unwrap();
    let output = root.join("target/run-record-evidence").join(format!(
        "native-bag-{}",
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let record = output.join("run-native-1");
    let bag = record.join("coordinator/bag-g1");
    fs::create_dir_all(&bag).unwrap();
    let path = bag.join("bag-g1_0.mcap");
    let messages = 12u32;
    {
        let file = BufWriter::new(fs::File::create(&path).unwrap());
        let mut writer = mcap::WriteOptions::new()
            .compression(None)
            .profile("ros2")
            .create(file)
            .unwrap();
        let schema = writer
            .add_schema("std_msgs/msg/String", "ros2msg", b"string data")
            .unwrap();
        let channel = writer
            .add_channel(schema, "/chatter", "cdr", &BTreeMap::new())
            .unwrap();
        for index in 0..messages {
            writer
                .write_to_known_channel(
                    &mcap::records::MessageHeader {
                        channel_id: channel,
                        sequence: index,
                        log_time: 100_000_000 * u64::from(index) + 1,
                        publish_time: 100_000_000 * u64::from(index),
                    },
                    &cdr_string(&format!("message {index}")),
                )
                .unwrap();
        }
        writer.finish().unwrap();
    }
    let mark = rosm_workbench::run_record::compress_record(&record).unwrap();
    assert_eq!(mark.state, rosm_workbench::run_record::MarkState::Complete);
    let ros2 = Path::new(&prefix).join("bin/ros2");
    let info = Command::new(&ros2)
        .args(["bag", "info"])
        .arg(&path)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&info.stdout);
    assert!(
        info.status.success(),
        "{}",
        String::from_utf8_lossy(&info.stderr)
    );
    let count = text
        .lines()
        .find_map(|line| line.trim().strip_prefix("Messages:"))
        .and_then(|rest| rest.trim().parse::<u32>().ok());
    assert_eq!(count, Some(messages), "{text}");
    let play = Command::new(&ros2)
        .args(["bag", "play", "--rate", "50"])
        .arg(&path)
        .output()
        .unwrap();
    assert!(
        play.status.success(),
        "{}",
        String::from_utf8_lossy(&play.stderr)
    );
}

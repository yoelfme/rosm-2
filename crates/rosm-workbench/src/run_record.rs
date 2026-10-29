//! Run record storage (#80, ADR 0003). A run record is the retained evidence of
//! one run: the folder under the runs directory with its generations, logs,
//! journals and the bags it recorded. This module computes the stored size of a
//! record, deletes a record on request, and compresses a record once with
//! standard formats: zstd for logs and journals, and MCAP native chunk
//! compression for bags recorded as MCAP. SQLite3 bags stay as recorded. No
//! record is deleted automatically.
//!
//! Every function here works on the file system and the record's JSON only. The
//! backend decides when a record is live and schedules the work off the
//! interface thread. The view builds its strings through the functions here, so
//! the tests and the view read one source.
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use std::{
    collections::{HashMap, hash_map::Entry},
    fs,
    io::{self, BufWriter, Read, Write},
    ops::ControlFlow,
    path::{Path, PathBuf},
};

/// The refusal when the record belongs to the active owned operation or the
/// active simulation.
pub const LIVE_RUN_CANNOT_BE_DELETED: &str = "A live run cannot be deleted";
/// The refusal when the record is the build whose install overlay the live
/// owned program imports from. The delete is available again once the
/// program finishes.
pub const BUILD_RECORD_IN_USE: &str = "A build record in use by the live run cannot be deleted";
/// The refusal while the record's compression pass is still running. The
/// delete is available again once the record's size updates.
pub const RECORD_BEING_COMPRESSED: &str = "Run record is still being compressed";
/// The size text for a folder that cannot be walked. A read error is never
/// shown as zero bytes.
pub const SIZE_UNKNOWN: &str = "size unknown";
/// The Runs view action on the selected historical record.
pub const DELETE_ACTION: &str = "Delete run record…";
/// The native confirmation dialog, at warning level like the reset dialog.
pub const DELETE_TITLE: &str = "Delete this run record?";
pub const DELETE_CANCEL: &str = "Cancel";
pub const DELETE_CONFIRM: &str = "Delete run record";
/// The compression mark file inside the record folder.
pub const COMPRESSION_MARK: &str = "compression.json";
/// The suffix of a compressed log or journal, next to where the original was.
pub const ZSTD_SUFFIX: &str = "zst";
const REWRITE_SUFFIX: &str = "rewrite";
const PARTIAL_SUFFIX: &str = "partial";
const ZSTD_LEVEL: i32 = 3;

/// The record folder, as the backend annotates it when it loads or writes
/// the record.
pub fn record_folder(record: &Value) -> Option<PathBuf> {
    record["folder"]
        .as_str()
        .or_else(|| record["evidence"].as_str())
        .map(PathBuf::from)
}

/// The stored size of a record: the sum of the regular file sizes under its
/// folder. Symbolic links are skipped, so a linked bag outside the folder is
/// never counted. Any read error gives no size.
pub fn stored_size(folder: &Path) -> Option<u64> {
    let mut total = 0u64;
    let mut pending = vec![folder.to_path_buf()];
    while let Some(directory) = pending.pop() {
        for entry in fs::read_dir(&directory).ok()? {
            let entry = entry.ok()?;
            let metadata = entry.metadata().ok()?;
            let kind = metadata.file_type();
            if kind.is_symlink() {
                continue;
            }
            if kind.is_dir() {
                pending.push(entry.path());
            } else {
                total = total.checked_add(metadata.len())?;
            }
        }
    }
    Some(total)
}

/// Bytes, KB, MB or GB with one decimal, in units of 1024.
pub fn format_size(bytes: u64) -> String {
    const KB: f64 = 1024.;
    let value = bytes as f64;
    if value < KB {
        format!("{bytes} bytes")
    } else if value < KB * KB {
        format!("{:.1} KB", value / KB)
    } else if value < KB * KB * KB {
        format!("{:.1} MB", value / (KB * KB))
    } else {
        format!("{:.1} GB", value / (KB * KB * KB))
    }
}

/// The size text of a record: the formatted `size_bytes`, or `size unknown`.
pub fn size_label(record: &Value) -> String {
    match record["size_bytes"].as_u64() {
        Some(bytes) => format_size(bytes),
        None => SIZE_UNKNOWN.into(),
    }
}

/// The record kind of a console session (#101, ADR 0004).
pub const CONSOLE_KIND: &str = "console";

/// The one place the Runs view row text is built: the id, the status and the
/// stored size. A console record and a launch run name their kind between the
/// id and the status, so a recorded shell or launch is told from a run at a
/// glance (#101, #131).
pub fn run_row(record: &Value) -> String {
    let id = record["id"].as_str().unwrap_or("unknown");
    let status = run_status(record);
    let size = size_label(record);
    if let Some(kind @ (CONSOLE_KIND | rosm_workspace::LAUNCH_KIND)) = record["kind"].as_str() {
        format!("{id}, {kind}, {status}, {size}")
    } else {
        format!("{id}, {status}, {size}")
    }
}

/// A record's status in #136's words. A record from before #136 stored
/// `exited Some(<code>)`.
pub fn run_status(record: &Value) -> String {
    let status = record["status"].as_str().unwrap_or("unknown");
    let legacy = status
        .strip_prefix("exited Some(")
        .and_then(|c| c.strip_suffix(')')?.parse().ok());
    legacy.map_or(status.into(), |code| finished_status(false, Some(code)))
}

/// The status of a finished run, on every row and the owned status line
/// (#111): `stopped` when the owner asked for the stop, else the real exit
/// code, or the signal that ended it (a negative code from the launcher).
pub fn finished_status(stop_requested: bool, exit: Option<i32>) -> String {
    match exit {
        _ if stop_requested => "stopped".into(),
        Some(code) if code < 0 => format!("ended by signal {}", -code),
        Some(code) => format!("exited {code}"),
        None => "exited; status unknown".into(),
    }
}

/// The historical row of one process of a launch run, from its exit file (#131).
pub const PROCESS_EXIT: &str = "{name}, exit {code}";
/// The historical row of a launch process with no readable exit file.
pub const PROCESS_NO_EXIT: &str = "{name}, no exit recorded";

/// One row per process of a launch record, from `processes/<name>/exit.json`,
/// in name order: the name and its exit code, the negative signal for a
/// signalled process as the executor records it.
pub fn process_exits(folder: &Path) -> Vec<String> {
    let mut names: Vec<_> = fs::read_dir(folder.join("processes"))
        .into_iter()
        .flatten()
        .flatten()
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
        .into_iter()
        .map(|name| {
            let code = fs::read(folder.join("processes").join(&name).join("exit.json"))
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .and_then(|exit| exit["returncode"].as_i64());
            match code {
                Some(code) => PROCESS_EXIT
                    .replace("{name}", &name)
                    .replace("{code}", &code.to_string()),
                None => PROCESS_NO_EXIT.replace("{name}", &name),
            }
        })
        .collect()
}

/// The public argument vector of a historical record: the arguments of a run
/// record's command metadata after the program prefix, each one as the
/// record keeps it, so a `<redacted>` entry stays redacted (#90). A record of
/// another kind, or one without command metadata, has no arguments.
pub fn public_arguments(record: &Value) -> Vec<String> {
    if record["kind"] != "run" {
        return Vec::new();
    }
    record["command"]["args"]
        .as_array()
        .map(|args| {
            args.iter()
                .skip(rosm_workspace::PROGRAM_ARGUMENTS_START)
                .filter_map(|argument| argument.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

/// The one place the Runs view arguments line is built (#90): `Arguments:`
/// and the vector joined by `join_arguments` in the state module, the same
/// quoter the arguments field prefill uses, so the line splits back into the
/// vector when it is copied into the field; or `No arguments` for an empty
/// vector.
pub fn arguments_line(arguments: &[String]) -> String {
    if arguments.is_empty() {
        return crate::state::NO_ARGUMENTS.into();
    }
    format!("Arguments: {}", crate::state::join_arguments(arguments))
}

/// Every bag path the record references: the last observed recording, its
/// historical bag and the previous generations.
pub fn bag_references(record: &Value) -> Vec<PathBuf> {
    let bags = &record["bags"];
    let mut paths = Vec::new();
    let mut push = |value: &Value| {
        if let Some(path) = value.as_str()
            && !path.is_empty()
            && !paths.iter().any(|known: &PathBuf| known == Path::new(path))
        {
            paths.push(PathBuf::from(path));
        }
    };
    for observed in [&bags["current"], &bags["last_observed"]] {
        push(&observed["bag"]);
        push(&observed["historical_bag"]["path"]);
    }
    if let Some(previous) = bags["previous"].as_array() {
        for generation in previous {
            push(&generation["bag"]);
        }
    }
    paths
}

/// The strings the confirmation dialog shows for one record.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeleteDialog {
    pub title: &'static str,
    pub body: String,
    pub buttons: [&'static str; 2],
}

fn names(paths: &[PathBuf]) -> String {
    if paths.is_empty() {
        return "none".into();
    }
    paths
        .iter()
        .map(|path| {
            path.file_name()
                .map(|name| name.to_string_lossy().into_owned())
                .unwrap_or_else(|| path.display().to_string())
        })
        .collect::<Vec<_>>()
        .join(", ")
}

/// Build the confirmation dialog from a record. A bag whose path is inside the
/// record folder is deleted with it. Any other referenced bag stays in place.
pub fn delete_dialog(record: &Value) -> DeleteDialog {
    let folder = record_folder(record);
    let (inside, outside): (Vec<PathBuf>, Vec<PathBuf>) =
        bag_references(record).into_iter().partition(|path| {
            folder
                .as_ref()
                .is_some_and(|folder| path.starts_with(folder))
        });
    DeleteDialog {
        title: DELETE_TITLE,
        body: format!(
            "Run record {}\nStored size: {}\nBags inside this record are deleted: {}\nBags referenced outside this record stay in place: {}",
            record["id"].as_str().unwrap_or("unknown"),
            size_label(record),
            names(&inside),
            names(&outside)
        ),
        buttons: [DELETE_CANCEL, DELETE_CONFIRM],
    }
}

/// Resolve an id to the record folder: a direct child of the runs directory
/// whose name is the id and which is a directory, not a link.
pub fn record_path(runs: &Path, id: &str) -> Result<PathBuf, String> {
    let refused =
        || format!("Run record {id:?} is not a folder directly inside the runs directory");
    if id.is_empty() || id == "." || id == ".." || id.contains('/') || id.contains('\\') {
        return Err(refused());
    }
    let folder = runs.join(id);
    if folder.file_name().and_then(|name| name.to_str()) != Some(id)
        || folder.parent() != Some(runs)
    {
        return Err(refused());
    }
    match fs::symlink_metadata(&folder) {
        Ok(metadata) if metadata.is_dir() => Ok(folder),
        _ => Err(refused()),
    }
}

/// Remove the record folder. Links inside are removed as links and never
/// followed. No path outside the folder is touched.
pub fn delete_record(runs: &Path, id: &str) -> Result<(), String> {
    let folder = record_path(runs, id)?;
    fs::remove_dir_all(&folder).map_err(|error| format!("{}: {error}", folder.display()))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum MarkState {
    /// Written before the first file is rewritten. A record with this mark at
    /// reopen is resumed.
    Started,
    /// Every candidate file is compressed. The record is never compressed again.
    Complete,
    /// Some file was left as recorded. `reason` names each one.
    Partial,
}

/// The compression mark, stored as `compression.json` inside the record folder
/// and mirrored on the record as `compression`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CompressionMark {
    pub state: MarkState,
    #[serde(default)]
    pub reason: Option<String>,
    /// The files rewritten, relative to the record folder.
    #[serde(default)]
    pub files: Vec<String>,
}

pub fn read_mark(folder: &Path) -> Option<CompressionMark> {
    let bytes = fs::read(folder.join(COMPRESSION_MARK)).ok()?;
    serde_json::from_slice(&bytes).ok()
}

fn write_mark(folder: &Path, mark: &CompressionMark) -> Result<(), String> {
    let path = folder.join(COMPRESSION_MARK);
    let bytes = serde_json::to_vec_pretty(mark).map_err(|e| e.to_string())?;
    write_synced(&path, &bytes)
}

fn write_synced(path: &Path, bytes: &[u8]) -> Result<(), String> {
    let mut file = fs::File::create(path).map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(bytes)
        .and_then(|_| file.sync_all())
        .map_err(|e| format!("{}: {e}", path.display()))
}

/// True when the record has no compression mark or a started one, so it
/// still needs the compression pass.
pub fn needs_compression(folder: &Path) -> bool {
    !matches!(
        read_mark(folder).map(|mark| mark.state),
        Some(MarkState::Complete | MarkState::Partial)
    )
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Candidate {
    Log,
    Mcap,
}

fn is_log_folder(name: &std::ffi::OsStr) -> bool {
    name == "colcon-log" || name == "ros-logs"
}

/// Classify one regular file by its path inside the record folder. The build
/// and install folders are the retained build and the overlay Start uses, so
/// nothing under them is touched. Index, exit, cleanup, context, command,
/// operation and launch records are JSON and stay by name.
fn classify(relative: &Path) -> Option<Candidate> {
    let mut components = relative.components();
    let first = components.next()?.as_os_str().to_owned();
    if relative.components().count() > 1 && (first == "build" || first == "install") {
        return None;
    }
    let extension = relative.extension().and_then(|e| e.to_str());
    match extension {
        Some("mcap") => return Some(Candidate::Mcap),
        Some("log" | "jsonl") => return Some(Candidate::Log),
        Some(e) if e == ZSTD_SUFFIX || e == REWRITE_SUFFIX || e == PARTIAL_SUFFIX => return None,
        _ => {}
    }
    let in_log_folder = relative
        .parent()
        .map(|parent| parent.components().any(|c| is_log_folder(c.as_os_str())))
        .unwrap_or(false);
    in_log_folder.then_some(Candidate::Log)
}

/// The files under the folder that compression would rewrite, sorted.
pub fn candidates(folder: &Path) -> Result<Vec<PathBuf>, String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries =
            fs::read_dir(&directory).map_err(|e| format!("{}: {e}", directory.display()))?;
        for entry in entries {
            let entry = entry.map_err(|e| format!("{}: {e}", directory.display()))?;
            let kind = entry
                .file_type()
                .map_err(|e| format!("{}: {e}", entry.path().display()))?;
            if kind.is_symlink() {
                continue;
            }
            let path = entry.path();
            if kind.is_dir() {
                pending.push(path);
            } else if let Ok(relative) = path.strip_prefix(folder)
                && classify(relative).is_some()
            {
                found.push(path);
            }
        }
    }
    found.sort();
    Ok(found)
}

/// Compress the record once. The mark is written before the first file is
/// rewritten and updated at the end. A complete or partial mark returns at
/// once. A started mark resumes: files already compressed are skipped and
/// files still plain are compressed. Each log is written next to the original
/// with the zstd suffix, synced, and only then is the original removed. Each
/// MCAP file is rewritten with zstd chunk compression into a temporary file in
/// the same folder, synced, reopened once and only then renamed over the
/// original. A file that does not parse is left as recorded and the mark says
/// partial with the file name and the reason.
pub fn compress_record(folder: &Path) -> Result<CompressionMark, String> {
    if let Some(mark) = read_mark(folder)
        && mark.state != MarkState::Started
    {
        return Ok(mark);
    }
    let mut mark = CompressionMark {
        state: MarkState::Started,
        reason: None,
        files: Vec::new(),
    };
    write_mark(folder, &mark)?;
    let mut problems = Vec::new();
    for path in candidates(folder)? {
        let relative = path
            .strip_prefix(folder)
            .unwrap_or(&path)
            .display()
            .to_string();
        let result = match classify(Path::new(&relative)) {
            Some(Candidate::Log) => compress_log(&path),
            Some(Candidate::Mcap) => compress_mcap(&path),
            None => Ok(false),
        };
        match result {
            Ok(true) => mark.files.push(relative),
            Ok(false) => {}
            Err(reason) => problems.push(format!("{relative}: {reason}")),
        }
    }
    mark.state = if problems.is_empty() {
        MarkState::Complete
    } else {
        MarkState::Partial
    };
    mark.reason = (!problems.is_empty()).then(|| problems.join("; "));
    write_mark(folder, &mark)?;
    Ok(mark)
}

/// Whether a log exists, plain or compressed, so a reader can skip a log a
/// record never had without hiding a read error of one it has.
pub fn log_exists(path: &Path) -> bool {
    path.exists() || with_suffix(path, ZSTD_SUFFIX).exists()
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(".");
    name.push(suffix);
    path.with_file_name(name)
}

/// Returns true when the file was rewritten.
fn compress_log(path: &Path) -> Result<bool, String> {
    let compressed = with_suffix(path, ZSTD_SUFFIX);
    let partial = with_suffix(&compressed, PARTIAL_SUFFIX);
    let describe = |e: io::Error| format!("{e}");
    let mut source = fs::File::open(path).map_err(describe)?;
    {
        let file = fs::File::create(&partial).map_err(describe)?;
        let mut encoder =
            zstd::stream::Encoder::new(BufWriter::new(file), ZSTD_LEVEL).map_err(describe)?;
        io::copy(&mut source, &mut encoder).map_err(describe)?;
        let buffered = encoder.finish().map_err(describe)?;
        let file = buffered.into_inner().map_err(|e| e.to_string())?;
        file.sync_all().map_err(describe)?;
    }
    fs::rename(&partial, &compressed).map_err(describe)?;
    fs::remove_file(path).map_err(describe)?;
    Ok(true)
}

/// Read a log or journal: the plain file when it exists, otherwise the zstd
/// file next to where it was. Compression is invisible to the reader.
pub fn read_text(path: &Path) -> Result<String, String> {
    match fs::read(path) {
        Ok(bytes) => return Ok(String::from_utf8_lossy(&bytes).into_owned()),
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(format!("{}: {error}", path.display()));
        }
        Err(_) => {}
    }
    let compressed = with_suffix(path, ZSTD_SUFFIX);
    let file = fs::File::open(&compressed).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut decoder = zstd::stream::Decoder::new(file).map_err(|e| e.to_string())?;
    let mut bytes = Vec::new();
    decoder
        .read_to_end(&mut bytes)
        .map_err(|e| format!("{}: {e}", compressed.display()))?;
    Ok(String::from_utf8_lossy(&bytes).into_owned())
}

/// Read the last `max_bytes` of a log or journal, plain or zstd, for a
/// bounded preview. The plain file is read from its tail. The zstd stream is
/// decoded in order and only the last window is kept, so a large compressed
/// log never sits in memory whole.
pub fn read_tail(path: &Path, max_bytes: usize) -> Result<String, String> {
    use std::io::{Seek, SeekFrom};
    match fs::File::open(path) {
        Ok(mut file) => {
            let length = file
                .metadata()
                .map_err(|e| format!("{}: {e}", path.display()))?
                .len();
            let start = length.saturating_sub(max_bytes as u64);
            file.seek(SeekFrom::Start(start))
                .map_err(|e| format!("{}: {e}", path.display()))?;
            let mut bytes = Vec::new();
            file.read_to_end(&mut bytes)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            return Ok(String::from_utf8_lossy(&bytes).into_owned());
        }
        Err(error) if error.kind() != io::ErrorKind::NotFound => {
            return Err(format!("{}: {error}", path.display()));
        }
        Err(_) => {}
    }
    let compressed = with_suffix(path, ZSTD_SUFFIX);
    let file = fs::File::open(&compressed).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut decoder = zstd::stream::Decoder::new(file).map_err(|e| e.to_string())?;
    let mut window = Vec::new();
    let mut chunk = vec![0u8; 64 * 1024];
    loop {
        let read = decoder
            .read(&mut chunk)
            .map_err(|e| format!("{}: {e}", compressed.display()))?;
        if read == 0 {
            break;
        }
        window.extend_from_slice(&chunk[..read]);
        if window.len() > max_bytes * 2 {
            window.drain(..window.len() - max_bytes);
        }
    }
    if window.len() > max_bytes {
        window.drain(..window.len() - max_bytes);
    }
    Ok(String::from_utf8_lossy(&window).into_owned())
}

/// Walk every record of an MCAP file in order and hand each one to `visit`.
/// The file is read in the pieces the reader asks for, one chunk at a time,
/// so a bag of any size never sits in memory whole. With `whole_chunks` each
/// chunk is handed over as one record and its content is not opened. Without
/// it the records inside each chunk are handed over one by one. `visit`
/// returns `Break` to stop before the end of the file.
fn walk_mcap(
    path: &Path,
    whole_chunks: bool,
    mut visit: impl FnMut(mcap::records::Record<'_>) -> Result<ControlFlow<()>, String>,
) -> Result<(), String> {
    use mcap::sans_io::{LinearReadEvent, LinearReader, LinearReaderOptions};
    let mut file = io::BufReader::new(fs::File::open(path).map_err(|e| e.to_string())?);
    let mut reader = LinearReader::new_with_options(
        LinearReaderOptions::default().with_emit_chunks(whole_chunks),
    );
    while let Some(event) = reader.next_event() {
        match event.map_err(|e| e.to_string())? {
            LinearReadEvent::ReadRequest(need) => {
                let read = file.read(reader.insert(need)).map_err(|e| e.to_string())?;
                reader.notify_read(read);
            }
            LinearReadEvent::Record { data, opcode } => {
                let record = mcap::parse_record(opcode, data).map_err(|e| e.to_string())?;
                if visit(record)?.is_break() {
                    return Ok(());
                }
            }
        }
    }
    Ok(())
}

/// Returns true when the file was rewritten. A file whose chunks are all
/// compressed already is left alone. The bag is streamed, never loaded whole:
/// one pass over the chunk headers decides, one pass over the records
/// rewrites, and one pass over the rewrite checks its message count (#80).
fn compress_mcap(path: &Path) -> Result<bool, String> {
    use mcap::{
        Attachment, Compression, WriteOptions,
        records::{MessageHeader, Record},
    };
    let mut profile = String::new();
    let mut plain = false;
    walk_mcap(path, true, |record| {
        match record {
            Record::Header(header) => profile = header.profile,
            Record::Chunk { header, .. } if header.compression.is_empty() => plain = true,
            Record::Message { .. } => plain = true,
            _ => {}
        }
        Ok(if plain {
            ControlFlow::Break(())
        } else {
            ControlFlow::Continue(())
        })
    })?;
    if !plain {
        return Ok(false);
    }
    let temporary = with_suffix(path, REWRITE_SUFFIX);
    let rewrite = || -> Result<(), String> {
        let file = BufWriter::new(fs::File::create(&temporary).map_err(|e| e.to_string())?);
        let mut writer = WriteOptions::new()
            .compression(Some(Compression::Zstd))
            .profile(profile.clone())
            .create(file)
            .map_err(|e| e.to_string())?;
        // The schema and channel ids of the source, mapped to the ids the
        // writer gave them. A schema or channel repeated in a later chunk or
        // in the summary is added once.
        let mut schemas = HashMap::<u16, u16>::new();
        let mut channels = HashMap::<u16, u16>::new();
        let mut source_count = 0u64;
        walk_mcap(path, false, |record| {
            match record {
                Record::Schema { header, data } => {
                    if let Entry::Vacant(slot) = schemas.entry(header.id) {
                        let id = writer
                            .add_schema(&header.name, &header.encoding, &data)
                            .map_err(|e| e.to_string())?;
                        slot.insert(id);
                    }
                }
                Record::Channel(channel) => {
                    if let Entry::Vacant(slot) = channels.entry(channel.id) {
                        let schema = match channel.schema_id {
                            0 => 0,
                            id => *schemas.get(&id).ok_or_else(|| {
                                format!("channel {} refers to unknown schema {id}", channel.topic)
                            })?,
                        };
                        let id = writer
                            .add_channel(
                                schema,
                                &channel.topic,
                                &channel.message_encoding,
                                &channel.metadata,
                            )
                            .map_err(|e| e.to_string())?;
                        slot.insert(id);
                    }
                }
                Record::Message { header, data } => {
                    let channel_id = *channels.get(&header.channel_id).ok_or_else(|| {
                        format!(
                            "message {} refers to unknown channel {}",
                            header.sequence, header.channel_id
                        )
                    })?;
                    writer
                        .write_to_known_channel(
                            &MessageHeader {
                                channel_id,
                                ..header
                            },
                            &data,
                        )
                        .map_err(|e| e.to_string())?;
                    source_count += 1;
                }
                Record::Metadata(metadata) => writer
                    .write_metadata(&metadata)
                    .map_err(|e| e.to_string())?,
                Record::Attachment { header, data, .. } => writer
                    .attach(&Attachment {
                        log_time: header.log_time,
                        create_time: header.create_time,
                        name: header.name,
                        media_type: header.media_type,
                        data,
                    })
                    .map_err(|e| e.to_string())?,
                _ => {}
            }
            Ok(ControlFlow::Continue(()))
        })?;
        writer.finish().map_err(|e| e.to_string())?;
        let file = writer
            .into_inner()
            .into_inner()
            .map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        drop(file);
        let mut count = 0u64;
        walk_mcap(&temporary, false, |record| {
            if matches!(record, Record::Message { .. }) {
                count += 1;
            }
            Ok(ControlFlow::Continue(()))
        })?;
        if count != source_count {
            return Err(format!(
                "rewritten file holds {count} messages, the original {source_count}"
            ));
        }
        Ok(())
    };
    if let Err(reason) = rewrite() {
        let _ = fs::remove_file(&temporary);
        return Err(reason);
    }
    fs::rename(&temporary, path).map_err(|e| e.to_string())?;
    Ok(true)
}

/// Annotate a record with its folder, its stored size and its compression
/// mark, so the view and the dialog read them from the record.
pub fn annotate(record: &mut Value, folder: &Path) {
    record["folder"] = json!(folder);
    record["size_bytes"] = match stored_size(folder) {
        Some(bytes) => json!(bytes),
        None => Value::Null,
    };
    record["compression"] = match read_mark(folder) {
        Some(mark) => json!(mark),
        None => Value::Null,
    };
}

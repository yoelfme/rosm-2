//! Static entry point discovery (#82). Every reader in this module treats a
//! package file as text or data. No interpreter is started and no project code
//! is imported, so opening a workspace stays safe.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
};

/// The package-level note for a `setup.py` whose `entry_points` value is not a
/// plain literal.
pub const ENTRY_POINTS_NOT_READABLE: &str = "Entry points not readable without running setup.py";
/// The entry-level note for a Python launch file with no literal argument
/// declarations.
pub const ARGUMENTS_NOT_READABLE: &str = "Arguments not readable without running the launch file";

/// How an entry point starts. The order of the variants is the list order.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EntryPointKind {
    ConsoleScript,
    LaunchFile,
    Executable,
}
impl EntryPointKind {
    /// The kind as the Packages view shows it.
    pub fn label(self) -> &'static str {
        match self {
            Self::ConsoleScript => "console script",
            Self::LaunchFile => "launch file",
            Self::Executable => "executable",
        }
    }
}

pub use rosm_runtime::launch::LaunchArgument;

/// A declared way to start a program, found in a package's `setup.py` or
/// `setup.cfg`, its launch directory, or the install space of a build.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EntryPoint {
    pub kind: EntryPointKind,
    pub name: String,
    pub path: PathBuf,
    /// The declared launch arguments. Empty for a console script or an executable.
    #[serde(default)]
    pub arguments: Vec<LaunchArgument>,
    /// Why this entry point cannot be selected. `None` when it can.
    #[serde(default)]
    pub unselectable: Option<String>,
    /// A readability note for this entry, such as launch arguments that need
    /// the launch file to run.
    #[serde(default)]
    pub note: Option<String>,
}

pub(crate) struct Discovered {
    pub entry_points: Vec<EntryPoint>,
    pub notes: Vec<String>,
}

/// Discover the entry points of one package. `install` is the install space of
/// the current successful build, or `None` before a build.
pub(crate) fn discover(package: &str, path: &Path, install: Option<&Path>) -> Discovered {
    let mut notes = Vec::new();
    let mut entry_points = Vec::new();
    let installed = install.map(|install| install.join("lib").join(package));
    let (scripts, script_notes) = console_scripts(path);
    notes.extend(script_notes);
    for (name, module) in &scripts {
        entry_points.push(console_script(path, installed.as_deref(), name, module));
    }
    entry_points.extend(launch_files(path));
    if let Some(installed) = &installed {
        entry_points.extend(
            executables(installed)
                .into_iter()
                .filter(|(name, _)| scripts.iter().all(|(script, _)| script != name))
                .map(|(name, path)| EntryPoint {
                    kind: EntryPointKind::Executable,
                    name,
                    path,
                    arguments: Vec::new(),
                    unselectable: None,
                    note: None,
                }),
        );
    }
    entry_points.sort_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.name.cmp(&b.name)));
    Discovered {
        entry_points,
        notes,
    }
}

/// A console script resolves to its installed executable when the build
/// produced one, and to its declared module file otherwise.
fn console_script(
    package: &Path,
    installed: Option<&Path>,
    name: &str,
    module: &str,
) -> EntryPoint {
    if let Some(executable) = installed.map(|dir| dir.join(name))
        && executable.is_file()
    {
        return EntryPoint {
            kind: EntryPointKind::ConsoleScript,
            name: name.to_owned(),
            path: executable,
            arguments: Vec::new(),
            unselectable: None,
            note: None,
        };
    }
    let relative = format!("{}.py", module.replace('.', "/"));
    let path = package.join(&relative);
    let unselectable = (!path.is_file()).then(|| format!("Module file not found: {relative}"));
    EntryPoint {
        kind: EntryPointKind::ConsoleScript,
        name: name.to_owned(),
        path,
        arguments: Vec::new(),
        unselectable,
        note: None,
    }
}

/// The `console_scripts` entries declared in `setup.py` and `setup.cfg`, as
/// (name, module) pairs, with the package-level readability notes.
fn console_scripts(package: &Path) -> (Vec<(String, String)>, Vec<String>) {
    let mut scripts: Vec<(String, String)> = Vec::new();
    let mut notes = Vec::new();
    let mut add = |entry: &str| {
        if let Some((name, module)) = parse_console_script(entry)
            && scripts.iter().all(|(existing, _)| *existing != name)
        {
            scripts.push((name, module));
        }
    };
    match read_text(&package.join("setup.py")) {
        Ok(Some(text)) => match setup_py_console_scripts(&text) {
            Ok(entries) => entries.iter().for_each(|entry| add(entry)),
            Err(()) => notes.push(ENTRY_POINTS_NOT_READABLE.to_owned()),
        },
        Ok(None) => {}
        Err(error) => notes.push(format!("setup.py: {error}")),
    }
    match read_text(&package.join("setup.cfg")) {
        Ok(Some(text)) => setup_cfg_console_scripts(&text)
            .iter()
            .for_each(|entry| add(entry)),
        Ok(None) => {}
        Err(error) => notes.push(format!("setup.cfg: {error}")),
    }
    (scripts, notes)
}

fn read_text(path: &Path) -> Result<Option<String>, String> {
    if !path.is_file() {
        return Ok(None);
    }
    fs::read_to_string(path)
        .map(Some)
        .map_err(|e| e.to_string())
}

/// `name = module:function` becomes (name, module). Extras in brackets are dropped.
fn parse_console_script(entry: &str) -> Option<(String, String)> {
    let (name, target) = entry.split_once('=')?;
    let name = name.trim();
    let module = target.split_once(':').map_or(target, |(m, _)| m).trim();
    let module = module.split_once('[').map_or(module, |(m, _)| m).trim();
    if name.is_empty() || module.is_empty() {
        return None;
    }
    Some((name.to_owned(), module.to_owned()))
}

/// The `console_scripts` strings in the `entry_points` literal of a `setup.py`.
/// `Err` means the value is not a plain literal and the file would have to run.
fn setup_py_console_scripts(text: &str) -> Result<Vec<String>, ()> {
    let Some(start) = find_keyword(text, "entry_points") else {
        return Ok(Vec::new());
    };
    let mut cursor = Cursor::new(text, start);
    cursor.skip_space();
    if !cursor.eat(b'=') || cursor.peek() == Some(b'=') {
        return Err(());
    }
    let Some(Literal::Dict(pairs)) = cursor.literal() else {
        return Err(());
    };
    let mut scripts = Vec::new();
    for (key, value) in pairs {
        let Literal::Str(key) = key else {
            return Err(());
        };
        if key != "console_scripts" {
            continue;
        }
        let Literal::List(items) = value else {
            return Err(());
        };
        for item in items {
            let Literal::Str(item) = item else {
                return Err(());
            };
            scripts.push(item);
        }
    }
    Ok(scripts)
}

/// The byte offset just after the first stand-alone occurrence of `word`.
fn find_keyword(text: &str, word: &str) -> Option<usize> {
    let bytes = text.as_bytes();
    let mut from = 0;
    while let Some(found) = text[from..].find(word) {
        let at = from + found;
        let end = at + word.len();
        let before = at.checked_sub(1).map(|i| bytes[i]);
        let after = bytes.get(end).copied();
        if !before.is_some_and(is_identifier_byte) && !after.is_some_and(is_identifier_byte) {
            return Some(end);
        }
        from = end;
    }
    None
}

fn is_identifier_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// The `console_scripts` lines of the `[options.entry_points]` section.
fn setup_cfg_console_scripts(text: &str) -> Vec<String> {
    let mut entries = Vec::new();
    let mut section = String::new();
    let mut collecting = false;
    for line in text.lines() {
        let trimmed = line.trim();
        let indented = line.starts_with([' ', '\t']);
        if collecting {
            if trimmed.is_empty() {
                continue;
            }
            if indented && !trimmed.starts_with(['#', ';']) {
                entries.push(trimmed.to_owned());
                continue;
            }
            collecting = false;
        }
        if trimmed.is_empty() || trimmed.starts_with(['#', ';']) {
            continue;
        }
        if let Some(name) = trimmed.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            section = name.trim().to_owned();
            continue;
        }
        if section != "options.entry_points" || indented {
            continue;
        }
        let Some((key, value)) = trimmed.split_once(['=', ':']) else {
            continue;
        };
        if key.trim() == "console_scripts" {
            if !value.trim().is_empty() {
                entries.push(value.trim().to_owned());
            }
            collecting = true;
        }
    }
    entries
}

/// The launch files in the package's launch directory, with the arguments each
/// declares, read statically.
fn launch_files(package: &Path) -> Vec<EntryPoint> {
    let Ok(entries) = fs::read_dir(package.join("launch")) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let Some(format) = LaunchFormat::of(&name) else {
            continue;
        };
        if !path.is_file() {
            continue;
        }
        let (arguments, note) = match fs::read_to_string(&path) {
            Ok(text) => launch_arguments(format, &text),
            Err(error) => (
                Vec::new(),
                Some(format!("Launch file not readable: {error}")),
            ),
        };
        files.push(EntryPoint {
            kind: EntryPointKind::LaunchFile,
            name,
            path,
            arguments,
            unselectable: None,
            note,
        });
    }
    files
}

/// Whether a file is a launch file by its name, the rule the launch
/// directory listing uses: `.launch.py`, `.launch.xml` or `.launch.yaml`.
pub fn is_launch_file(path: &Path) -> bool {
    path.file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| LaunchFormat::of(name).is_some())
}

#[derive(Clone, Copy)]
enum LaunchFormat {
    Python,
    Xml,
    Yaml,
}
impl LaunchFormat {
    fn of(name: &str) -> Option<Self> {
        if name.ends_with(".launch.py") {
            Some(Self::Python)
        } else if name.ends_with(".launch.xml") {
            Some(Self::Xml)
        } else if name.ends_with(".launch.yaml") {
            Some(Self::Yaml)
        } else {
            None
        }
    }
}

fn launch_arguments(format: LaunchFormat, text: &str) -> (Vec<LaunchArgument>, Option<String>) {
    match format {
        LaunchFormat::Python => {
            let arguments = python_launch_arguments(text);
            if arguments.is_empty() {
                (arguments, Some(ARGUMENTS_NOT_READABLE.to_owned()))
            } else {
                (arguments, None)
            }
        }
        LaunchFormat::Xml => match roxmltree::Document::parse(text) {
            Ok(document) => (xml_launch_arguments(&document), None),
            Err(error) => (
                Vec::new(),
                Some(format!("Launch file not readable: {error}")),
            ),
        },
        LaunchFormat::Yaml => (yaml_launch_arguments(text), None),
    }
}

/// `<arg name="…" default="…" description="…"/>` elements. An `arg` with a
/// `value` sets a fixed value and is not a launch argument.
fn xml_launch_arguments(document: &roxmltree::Document) -> Vec<LaunchArgument> {
    document
        .descendants()
        .filter(|node| node.has_tag_name("arg") && !node.has_attribute("value"))
        .filter_map(|node| {
            Some(LaunchArgument {
                name: node.attribute("name")?.to_owned(),
                default: node.attribute("default").map(str::to_owned),
                description: node.attribute("description").map(str::to_owned),
                choices: Vec::new(),
            })
        })
        .collect()
}

/// `- arg:` blocks with indented `name`, `default` and `description` keys. The
/// reader follows the block structure of the launch YAML format and does not
/// evaluate anything.
fn yaml_launch_arguments(text: &str) -> Vec<LaunchArgument> {
    let mut arguments = Vec::new();
    let mut block: Option<YamlArgBlock> = None;
    for line in text.lines() {
        let indent = line.len() - line.trim_start().len();
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if let Some(current) = &mut block
            && indent > current.indent
        {
            if let Some((key, value)) = trimmed.split_once(':') {
                let value = yaml_scalar(value);
                match key.trim() {
                    "name" => current.name = Some(value),
                    "default" => current.default = Some(value),
                    "description" => current.description = Some(value),
                    _ => {}
                }
            }
            continue;
        }
        arguments.extend(block.take().and_then(YamlArgBlock::finish));
        if trimmed == "- arg:" || trimmed == "arg:" {
            block = Some(YamlArgBlock {
                indent,
                name: None,
                default: None,
                description: None,
            });
        }
    }
    arguments.extend(block.take().and_then(YamlArgBlock::finish));
    arguments
}

/// An `arg:` block being read, with the indent of its opening line.
struct YamlArgBlock {
    indent: usize,
    name: Option<String>,
    default: Option<String>,
    description: Option<String>,
}
impl YamlArgBlock {
    fn finish(self) -> Option<LaunchArgument> {
        Some(LaunchArgument {
            name: self.name?,
            default: self.default,
            description: self.description,
            choices: Vec::new(),
        })
    }
}

/// A plain or quoted YAML scalar without evaluation.
fn yaml_scalar(value: &str) -> String {
    let value = value.trim();
    for quote in ['"', '\''] {
        if let Some(inner) = value
            .strip_prefix(quote)
            .and_then(|rest| rest.rfind(quote).map(|end| &rest[..end]))
        {
            return inner.to_owned();
        }
    }
    value
        .split_once(" #")
        .map_or(value, |(plain, _)| plain)
        .trim()
        .to_owned()
}

/// Every `DeclareLaunchArgument(...)` call whose name, default and description
/// are string literals. A call with a computed part is not readable and is
/// skipped. The source is scanned as text and never executed.
fn python_launch_arguments(text: &str) -> Vec<LaunchArgument> {
    let mut arguments = Vec::new();
    let mut from = 0;
    while let Some(after) = find_keyword(&text[from..], "DeclareLaunchArgument") {
        let mut cursor = Cursor::new(text, from + after);
        from += after;
        cursor.skip_space();
        if !cursor.eat(b'(') {
            continue;
        }
        if let Some(argument) = cursor.declare_launch_argument() {
            arguments.push(argument);
        }
    }
    arguments
}

/// A Python literal, as far as entry point discovery needs it.
#[derive(Debug)]
enum Literal {
    Str(String),
    List(Vec<Literal>),
    Dict(Vec<(Literal, Literal)>),
    None,
}

/// One call argument: a keyword, if any, and the literal value, if the value
/// is a literal.
struct CallArgument {
    keyword: Option<String>,
    value: Option<Literal>,
}

struct Cursor<'a> {
    bytes: &'a [u8],
    at: usize,
}
impl<'a> Cursor<'a> {
    fn new(text: &'a str, at: usize) -> Self {
        Self {
            bytes: text.as_bytes(),
            at,
        }
    }
    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.at).copied()
    }
    fn eat(&mut self, byte: u8) -> bool {
        if self.peek() == Some(byte) {
            self.at += 1;
            true
        } else {
            false
        }
    }
    /// Skip whitespace, line continuations and comments.
    fn skip_space(&mut self) {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\r' | b'\n') => self.at += 1,
                Some(b'\\') if self.bytes.get(self.at + 1) == Some(&b'\n') => self.at += 2,
                Some(b'#') => {
                    while !matches!(self.peek(), None | Some(b'\n')) {
                        self.at += 1;
                    }
                }
                _ => return,
            }
        }
    }
    fn identifier(&mut self) -> Option<String> {
        let start = self.at;
        while self.peek().is_some_and(is_identifier_byte) {
            self.at += 1;
        }
        (self.at > start).then(|| String::from_utf8_lossy(&self.bytes[start..self.at]).into_owned())
    }
    /// A string, list, tuple, dict or `None` literal. Anything else is not a
    /// literal and gives `None`.
    fn literal(&mut self) -> Option<Literal> {
        self.skip_space();
        match self.peek()? {
            b'\'' | b'"' | b'r' | b'R' | b'u' | b'U' | b'b' | b'B' => {
                self.string().map(Literal::Str)
            }
            open @ (b'[' | b'(') => {
                let close = if open == b'[' { b']' } else { b')' };
                self.at += 1;
                let mut items = Vec::new();
                loop {
                    self.skip_space();
                    if self.eat(close) {
                        return Some(Literal::List(items));
                    }
                    items.push(self.literal()?);
                    self.skip_space();
                    if self.eat(close) {
                        // `(x)` is a parenthesized value, not a one-item tuple.
                        if open == b'(' && items.len() == 1 {
                            return items.pop();
                        }
                        return Some(Literal::List(items));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'{' => {
                self.at += 1;
                let mut pairs = Vec::new();
                loop {
                    self.skip_space();
                    if self.eat(b'}') {
                        return Some(Literal::Dict(pairs));
                    }
                    let key = self.literal()?;
                    self.skip_space();
                    if !self.eat(b':') {
                        return None;
                    }
                    let value = self.literal()?;
                    pairs.push((key, value));
                    self.skip_space();
                    if self.eat(b'}') {
                        return Some(Literal::Dict(pairs));
                    }
                    if !self.eat(b',') {
                        return None;
                    }
                }
            }
            b'N' => {
                let start = self.at;
                if self.identifier().as_deref() == Some("None") {
                    Some(Literal::None)
                } else {
                    self.at = start;
                    None
                }
            }
            _ => None,
        }
    }
    /// One or more adjacent string literals joined together. A formatted
    /// string is computed, so it is not a literal.
    fn string(&mut self) -> Option<String> {
        let mut text = String::new();
        let mut parts = 0;
        loop {
            self.skip_space();
            let start = self.at;
            let mut raw = false;
            while let Some(prefix) = self.peek()
                && prefix.is_ascii_alphabetic()
            {
                if matches!(prefix, b'r' | b'R') {
                    raw = true;
                } else if !matches!(prefix, b'u' | b'U' | b'b' | b'B') {
                    self.at = start;
                    return (parts > 0).then_some(text);
                }
                self.at += 1;
            }
            let Some(quote @ (b'\'' | b'"')) = self.peek() else {
                self.at = start;
                return (parts > 0).then_some(text);
            };
            let triple = self.bytes[self.at..].starts_with(&[quote, quote, quote]);
            self.at += if triple { 3 } else { 1 };
            loop {
                let byte = self.peek()?;
                if triple && self.bytes[self.at..].starts_with(&[quote, quote, quote]) {
                    self.at += 3;
                    break;
                }
                if !triple && byte == quote {
                    self.at += 1;
                    break;
                }
                if !triple && byte == b'\n' {
                    return None;
                }
                if byte == b'\\' && !raw {
                    let escaped = *self.bytes.get(self.at + 1)?;
                    text.push(match escaped {
                        b'n' => '\n',
                        b't' => '\t',
                        b'\n' => {
                            self.at += 2;
                            continue;
                        }
                        other => other as char,
                    });
                    self.at += 2;
                    continue;
                }
                let rest = &self.bytes[self.at..];
                let width = utf8_width(rest[0]);
                text.push_str(&String::from_utf8_lossy(&rest[..width.min(rest.len())]));
                self.at += width;
            }
            parts += 1;
        }
    }
    /// Skip one balanced expression up to a top-level `,` or closing bracket.
    fn skip_expression(&mut self) -> Option<()> {
        let mut depth = 0usize;
        loop {
            self.skip_space();
            match self.peek()? {
                b'\'' | b'"' => {
                    let start = self.at;
                    if self.string().is_none() {
                        self.at = start;
                        return None;
                    }
                }
                b'(' | b'[' | b'{' => {
                    depth += 1;
                    self.at += 1;
                }
                b')' | b']' | b'}' if depth == 0 => return Some(()),
                b')' | b']' | b'}' => {
                    depth -= 1;
                    self.at += 1;
                }
                b',' if depth == 0 => return Some(()),
                _ => self.at += 1,
            }
        }
    }
    /// The arguments of a call. The cursor is just after the opening parenthesis.
    fn call_arguments(&mut self) -> Option<Vec<CallArgument>> {
        let mut arguments = Vec::new();
        loop {
            self.skip_space();
            if self.eat(b')') {
                return Some(arguments);
            }
            let start = self.at;
            let mut keyword = None;
            if let Some(name) = self.identifier() {
                self.skip_space();
                if self.peek() == Some(b'=') && self.bytes.get(self.at + 1) != Some(&b'=') {
                    self.at += 1;
                    keyword = Some(name);
                } else {
                    self.at = start;
                }
            }
            let value_start = self.at;
            let value = self.literal();
            self.skip_space();
            if value.is_none() || !matches!(self.peek(), Some(b',' | b')')) {
                self.at = value_start;
                self.skip_expression()?;
                arguments.push(CallArgument {
                    keyword,
                    value: None,
                });
            } else {
                arguments.push(CallArgument { keyword, value });
            }
            self.skip_space();
            if self.eat(b')') {
                return Some(arguments);
            }
            if !self.eat(b',') {
                return None;
            }
        }
    }
    /// The declaration after `DeclareLaunchArgument(`, when every used part is
    /// a literal.
    fn declare_launch_argument(&mut self) -> Option<LaunchArgument> {
        let arguments = self.call_arguments()?;
        let mut name = None;
        let mut default = None;
        let mut description = None;
        for (index, argument) in arguments.into_iter().enumerate() {
            let slot = match argument.keyword.as_deref() {
                None if index == 0 => &mut name,
                Some("name") => &mut name,
                Some("default_value") => &mut default,
                Some("description") => &mut description,
                _ => continue,
            };
            *slot = Some(match argument.value {
                Some(Literal::Str(text)) => Some(text),
                Some(Literal::None) => None,
                _ => return None,
            });
        }
        Some(LaunchArgument {
            name: name??,
            default: default.flatten(),
            description: description.flatten(),
            choices: Vec::new(),
        })
    }
}

fn utf8_width(first: u8) -> usize {
    match first {
        0x00..=0x7f => 1,
        0xc0..=0xdf => 2,
        0xe0..=0xef => 3,
        _ => 4,
    }
}

/// The regular files with an execute bit directly under `dir`, as (name, path).
fn executables(dir: &Path) -> Vec<(String, PathBuf)> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    entries
        .flatten()
        .filter_map(|entry| {
            let metadata = fs::metadata(entry.path()).ok()?;
            (metadata.is_file() && metadata.permissions().mode() & 0o111 != 0).then(|| {
                (
                    entry.file_name().to_string_lossy().into_owned(),
                    entry.path(),
                )
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn setup_py_literals_cover_adjacent_strings_comments_and_trailing_commas() {
        let text = "setup(\n  entry_points = {  # scripts\n    'console_scripts': [\n      'a = p.a:main',\n      \"b\" \" = p.b:main\",\n    ],\n    'other': (),\n  },\n)\n";
        assert_eq!(
            setup_py_console_scripts(text).unwrap(),
            ["a = p.a:main", "b = p.b:main"]
        );
    }

    #[test]
    fn setup_py_without_entry_points_has_no_scripts() {
        assert_eq!(
            setup_py_console_scripts("setup(name='x')").unwrap(),
            Vec::<String>::new()
        );
    }

    #[test]
    fn a_formatted_or_computed_value_is_not_readable() {
        for text in [
            "setup(entry_points=make())",
            "setup(entry_points={'console_scripts': [f'{n} = p:m']})",
            "setup(entry_points={'console_scripts': scripts})",
            "setup(entry_points={**base})",
        ] {
            assert!(setup_py_console_scripts(text).is_err(), "{text}");
        }
    }

    #[test]
    fn a_declaration_with_a_computed_default_is_skipped() {
        let text = "DeclareLaunchArgument('a', default_value=LaunchConfiguration('b'))\nDeclareLaunchArgument('c', default_value=('x' 'y'), description=None)";
        let arguments = python_launch_arguments(text);
        assert_eq!(arguments.len(), 1);
        assert_eq!(arguments[0].name, "c");
        assert_eq!(arguments[0].default.as_deref(), Some("xy"));
        assert_eq!(arguments[0].description, None);
    }

    #[test]
    fn yaml_scalars_drop_quotes_and_trailing_comments() {
        assert_eq!(yaml_scalar(" \"0.5\" "), "0.5");
        assert_eq!(yaml_scalar("'it''s'"), "it''s");
        assert_eq!(yaml_scalar("plain # note"), "plain");
    }
}

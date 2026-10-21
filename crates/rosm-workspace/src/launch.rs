//! The launch description, the native XML and YAML launch readers (#127) and
//! the description worker for Python launch files (#128). A reader resolves
//! substitutions, conditions and includes the way `ros2 launch` does, and
//! starts nothing.
use crate::{LaunchArgument, Result};
use rosm_runtime::assets::RuntimeAssets;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap},
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

/// The refusal for an element the first increment does not execute.
pub const UNSUPPORTED_ACTION: &str =
    "launch action {name} is not executed by this increment: {file}";
/// The refusal for an attribute or nested element the first increment does
/// not execute.
pub const UNSUPPORTED_ATTRIBUTE: &str =
    "launch attribute {name} of {action} is not executed by this increment: {file}";
/// The refusal for a substitution other than `var`, `env`, `find-pkg-share`
/// and `dirname`.
pub const UNSUPPORTED_SUBSTITUTION: &str =
    "launch substitution {name} is not executed by this increment: {file}";
/// The refusal for a `$(var name)` or a required argument with no value.
pub const MISSING_ARGUMENT: &str = "launch argument {name} has no value: {file}";
/// The refusal for a given `name:=value` whose name the top-level file does
/// not declare.
pub const UNDECLARED_ARGUMENT: &str =
    "launch argument {name} is not declared; the declared arguments are {declared}: {file}";
/// The refusal for a package that no `AMENT_PREFIX_PATH` entry holds.
pub const PACKAGE_NOT_FOUND: &str = "package {name} not found in AMENT_PREFIX_PATH: {file}";
/// The refusal for a node executable missing from its package.
pub const EXECUTABLE_NOT_FOUND: &str = "executable {name} not found in package {package}: {file}";
/// The refusal for a file that does not parse or holds an invalid value.
pub const NOT_READABLE: &str = "launch file not readable: {reason}: {file}";

/// The flat form of a launch file that the supervisor executes. It is one
/// JSON value, the contract both the native readers and the Python worker
/// meet, and it travels inside the supervisor's private launch specification,
/// one frame of at most 64 KiB. So it stays compact: parameter files stay as
/// paths in `argv` and are never inlined, and empty fields are left out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchDescription {
    /// The arguments the top-level file declares; a default is the text as written.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub arguments: Vec<LaunchArgument>,
    /// The file's `set_env` additions, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environment: Vec<(String, String)>,
    /// The processes, in start order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub processes: Vec<LaunchProcess>,
    /// Handlers for the exit of any process. A handler for one process is that
    /// process's `on_exit`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub event_handlers: Vec<EventHandler>,
}

/// One process of a launch description.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LaunchProcess {
    /// The name launch prints as the output prefix, such as `talker-2`.
    pub name: String,
    /// The full command line, with the `--ros-args` a node gets.
    pub argv: Vec<String>,
    /// The working directory; `None` is the run's.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cwd: Option<String>,
    /// The additions to the context environment: the `set_env` actions before
    /// the process, then its own `env` entries.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub environment: Vec<(String, String)>,
    /// The full node name a node is expected to take, such as `/sim/talker`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub node: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub on_exit: Option<OnExit>,
}

/// What happens when a process exits. Shutdown stops the whole run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OnExit {
    Shutdown,
}

/// An event handler. The first increment has only on-exit shutdown.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventHandler {
    pub on_exit: OnExit,
}

/// Read an XML or YAML launch file into its description. `arguments` are the
/// given `name:=value` pairs and `environment` is the context environment that
/// `$(env …)` and `$(find-pkg-share …)` read.
pub fn read_launch_file(
    path: &Path,
    arguments: &[(String, String)],
    environment: &BTreeMap<String, String>,
) -> Result<LaunchDescription> {
    let mut reader = Reader {
        configurations: arguments.iter().cloned().collect(),
        context: environment.clone(),
        additions: Vec::new(),
        description: LaunchDescription::default(),
        file: path.to_path_buf(),
    };
    reader.include(path, true)?;
    reader.description.environment = std::mem::take(&mut reader.additions);
    let declared: Vec<_> = reader
        .description
        .arguments
        .iter()
        .map(|a| a.name.as_str())
        .collect();
    if let Some((name, _)) = arguments
        .iter()
        .find(|(n, _)| !declared.contains(&n.as_str()))
    {
        return Err(reader.refuse(
            UNDECLARED_ARGUMENT,
            &[("name", name), ("declared", &declared.join(", "))],
        ));
    }
    Ok(reader.description)
}

/// Read a Python launch file through the description worker,
/// `workers/launch_description.py`. The program worker runs it under the
/// workspace environment's `python` with the selected `context` file, so it
/// imports that environment's `launch` library. It gets the given
/// `name:=value` pairs and only the context `environment`. A refusal is the
/// worker's sentence, which uses the texts of this module.
pub fn read_python_launch_file(
    python: &Path,
    assets: &RuntimeAssets,
    context: &Path,
    path: &Path,
    arguments: &[(String, String)],
    environment: &BTreeMap<String, String>,
) -> Result<LaunchDescription> {
    let worker = |name: &str| assets.file(name).map_err(|e| e.to_string());
    let output = Command::new(python)
        .args(["-I", "-B", "-u"])
        .arg(worker("workers/workspace_program.py")?)
        .arg(context)
        .arg(worker("workers/launch_description.py")?)
        .arg(path)
        .args(
            arguments
                .iter()
                .map(|(name, value)| format!("{name}:={value}")),
        )
        .env_clear()
        .envs(environment)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| format!("description worker {}: {e}", python.display()))?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    if output.status.success() {
        return serde_json::from_str(&stdout).map_err(|e| e.to_string());
    }
    match stdout.trim() {
        "" => Err(String::from_utf8_lossy(&output.stderr).trim().to_owned()),
        refusal => Err(refusal.to_owned()),
    }
}

fn fill(template: &str, pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .fold(template.to_owned(), |text, (key, value)| {
            text.replace(&format!("{{{key}}}"), value)
        })
}

/// A launch file element: an XML element or a YAML mapping. Nested elements,
/// such as the `arg` of an `include`, are children.
struct Entity {
    tag: String,
    attributes: Vec<(String, String)>,
    children: Vec<Entity>,
}

fn xml_entity(node: roxmltree::Node) -> Entity {
    Entity {
        tag: node.tag_name().name().to_owned(),
        attributes: node
            .attributes()
            .map(|a| (a.name().to_owned(), a.value().to_owned()))
            .collect(),
        children: node
            .children()
            .filter(|n| n.is_element())
            .map(xml_entity)
            .collect(),
    }
}

fn yaml_entity(tag: &str, value: &serde_yaml::Value) -> std::result::Result<Entity, String> {
    use serde_yaml::Value;
    let mut entity = Entity {
        tag: tag.to_owned(),
        attributes: Vec::new(),
        children: Vec::new(),
    };
    let empty = serde_yaml::Mapping::new();
    let mapping = match value {
        Value::Mapping(mapping) => mapping,
        Value::Null => &empty,
        _ => return Err(format!("{tag} is not a mapping")),
    };
    for (key, value) in mapping {
        let key = key.as_str().ok_or("a key is not text")?;
        match value {
            Value::String(text) => entity.attributes.push((key.to_owned(), text.clone())),
            Value::Bool(_) | Value::Number(_) => entity.attributes.push((
                key.to_owned(),
                serde_yaml::to_string(value).unwrap().trim().to_owned(),
            )),
            Value::Sequence(items) => {
                for item in items {
                    entity.children.push(yaml_entity(key, item)?);
                }
            }
            _ => return Err(format!("{key} of {tag} is not a value or a list")),
        }
    }
    Ok(entity)
}

/// The root's children: the `launch` element of XML, or the list under the
/// one `launch` key of YAML.
fn actions(path: &Path, text: &str) -> std::result::Result<Vec<Entity>, String> {
    let name = path.to_string_lossy();
    if name.ends_with(".xml") {
        let document = roxmltree::Document::parse(text).map_err(|e| e.to_string())?;
        let root = document.root_element();
        if !root.has_tag_name("launch") {
            return Err("the root element is not launch".to_owned());
        }
        Ok(xml_entity(root).children)
    } else if name.ends_with(".yaml") || name.ends_with(".yml") {
        let value: serde_yaml::Value = serde_yaml::from_str(text).map_err(|e| e.to_string())?;
        let Some(serde_yaml::Value::Sequence(items)) = value.get("launch") else {
            return Err("the root key is not launch with a list".to_owned());
        };
        items
            .iter()
            .map(|item| match item.as_mapping() {
                Some(mapping) if mapping.len() == 1 => {
                    let (tag, value) = mapping.iter().next().unwrap();
                    yaml_entity(tag.as_str().ok_or("a key is not text")?, value)
                }
                _ => Err("an action is not a mapping with one key".to_owned()),
            })
            .collect()
    } else {
        Err("not an XML or YAML launch file".to_owned())
    }
}

/// A `$(…)` substitution or literal text in an attribute.
enum Fragment {
    Text(String),
    Substitution(String, Vec<Vec<Fragment>>),
}

/// Parse the launch frontend's substitution grammar. `stop` ends the
/// template outside a substitution: a closing quote, or a space or `)` for an
/// unquoted substitution argument.
fn template(
    chars: &mut std::iter::Peekable<std::str::Chars>,
    stop: &dyn Fn(char) -> bool,
) -> std::result::Result<Vec<Fragment>, String> {
    let mut fragments = Vec::new();
    let mut text = String::new();
    while let Some(&c) = chars.peek() {
        if stop(c) {
            break;
        }
        chars.next();
        if c == '\\' {
            text.extend(chars.next());
        } else if c == '$' && chars.peek() == Some(&'(') {
            chars.next();
            if !text.is_empty() {
                fragments.push(Fragment::Text(std::mem::take(&mut text)));
            }
            fragments.push(substitution(chars)?);
        } else {
            text.push(c);
        }
    }
    if !text.is_empty() {
        fragments.push(Fragment::Text(text));
    }
    Ok(fragments)
}

fn substitution(
    chars: &mut std::iter::Peekable<std::str::Chars>,
) -> std::result::Result<Fragment, String> {
    let mut name = String::new();
    while let Some(&c) = chars
        .peek()
        .filter(|c| c.is_alphanumeric() || **c == '_' || **c == '-')
    {
        name.push(c);
        chars.next();
    }
    let mut arguments = Vec::new();
    loop {
        match chars.next() {
            Some(')') => return Ok(Fragment::Substitution(name, arguments)),
            Some(' ') => {}
            _ => return Err(format!("unclosed substitution $({name}")),
        }
        while chars.peek() == Some(&' ') {
            chars.next();
        }
        match chars.peek().copied() {
            Some(quote @ ('\'' | '"')) => {
                chars.next();
                arguments.push(template(chars, &|c| c == quote)?);
                if chars.next() != Some(quote) {
                    return Err(format!("unclosed quote in $({name}"));
                }
            }
            Some(')') => {}
            _ => arguments.push(template(chars, &|c| c == ' ' || c == ')')?),
        }
    }
}

fn parse(text: &str) -> std::result::Result<Vec<Fragment>, String> {
    let mut chars = text.chars().peekable();
    template(&mut chars, &|_| false)
}

/// `shlex.split` in POSIX mode: spaces split words, quotes group them and a
/// backslash outside single quotes escapes the next character.
fn shell_split(text: &str) -> std::result::Result<Vec<String>, String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        match c {
            c if c.is_whitespace() => words.extend(word.take()),
            '\'' => {
                let w = word.get_or_insert_with(String::new);
                loop {
                    match chars.next() {
                        Some('\'') => break,
                        Some(c) => w.push(c),
                        None => return Err("no closing quotation".to_owned()),
                    }
                }
            }
            '"' => {
                let w = word.get_or_insert_with(String::new);
                loop {
                    match chars.next() {
                        Some('"') => break,
                        Some('\\') => match chars.next() {
                            Some(c @ ('"' | '\\' | '$' | '`')) => w.push(c),
                            Some(c) => w.extend(['\\', c]),
                            None => return Err("no closing quotation".to_owned()),
                        },
                        Some(c) => w.push(c),
                        None => return Err("no closing quotation".to_owned()),
                    }
                }
            }
            '\\' => word.get_or_insert_with(String::new).extend(chars.next()),
            c => word.get_or_insert_with(String::new).push(c),
        }
    }
    words.extend(word);
    Ok(words)
}

/// Reads one element's attributes and nested elements, and refuses any it
/// was not asked for.
struct Element<'a> {
    entity: &'a Entity,
    used: Vec<&'a str>,
}
impl<'a> Element<'a> {
    fn new(entity: &'a Entity) -> Self {
        Self {
            entity,
            used: Vec::new(),
        }
    }
    fn attribute(&mut self, name: &'a str) -> Option<&'a str> {
        self.used.push(name);
        let entity: &'a Entity = self.entity;
        entity
            .attributes
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value.as_str())
    }
    fn children(&mut self, tag: &'a str) -> impl Iterator<Item = &'a Entity> {
        self.used.push(tag);
        let entity: &'a Entity = self.entity;
        entity.children.iter().filter(move |child| child.tag == tag)
    }
    /// The first attribute or nested element nobody read.
    fn unread(&self) -> Option<&'a str> {
        let entity: &'a Entity = self.entity;
        entity
            .attributes
            .iter()
            .map(|(key, _)| key.as_str())
            .chain(entity.children.iter().map(|child| child.tag.as_str()))
            .find(|name| !self.used.contains(name))
    }
}

struct Reader {
    configurations: HashMap<String, String>,
    /// The context environment with the `set_env` additions so far.
    context: BTreeMap<String, String>,
    additions: Vec<(String, String)>,
    description: LaunchDescription,
    /// The file being read, for `$(dirname)` and the refusals.
    file: PathBuf,
}

fn set(pairs: &mut Vec<(String, String)>, name: String, value: String) {
    match pairs.iter_mut().find(|(key, _)| *key == name) {
        Some(pair) => pair.1 = value,
        None => pairs.push((name, value)),
    }
}

impl Reader {
    fn refuse(&self, template: &str, pairs: &[(&str, &str)]) -> String {
        let file = self.file.display().to_string();
        let mut pairs = pairs.to_vec();
        pairs.push(("file", &file));
        fill(template, &pairs)
    }

    fn unreadable(&self, reason: &str) -> String {
        self.refuse(NOT_READABLE, &[("reason", reason)])
    }

    fn include(&mut self, path: &Path, top: bool) -> Result<()> {
        let outer = std::mem::replace(&mut self.file, path.to_path_buf());
        let text = fs::read_to_string(path).map_err(|e| self.unreadable(&e.to_string()))?;
        let actions = actions(path, &text).map_err(|e| self.unreadable(&e))?;
        for action in &actions {
            self.action(action, top)?;
        }
        self.file = outer;
        Ok(())
    }

    fn resolve(&self, fragments: &[Fragment]) -> Result<String> {
        fragments.iter().map(|f| self.fragment(f)).collect()
    }

    fn fragment(&self, fragment: &Fragment) -> Result<String> {
        let (name, arguments) = match fragment {
            Fragment::Text(text) => return Ok(text.clone()),
            Fragment::Substitution(name, arguments) => (name, arguments),
        };
        let arguments = arguments
            .iter()
            .map(|a| self.resolve(a))
            .collect::<Result<Vec<_>>>()?;
        let count = |range: std::ops::RangeInclusive<usize>| {
            if range.contains(&arguments.len()) {
                Ok(())
            } else {
                Err(self.unreadable(&format!("wrong argument count for $({name})")))
            }
        };
        match name.as_str() {
            "var" | "env" => {
                count(1..=2)?;
                let found = if name == "var" {
                    self.configurations.get(&arguments[0])
                } else {
                    self.context.get(&arguments[0])
                };
                match (found, arguments.get(1)) {
                    (Some(value), _) | (None, Some(value)) => Ok(value.clone()),
                    (None, None) if name == "var" => {
                        Err(self.refuse(MISSING_ARGUMENT, &[("name", &arguments[0])]))
                    }
                    (None, None) => Err(self
                        .unreadable(&format!("environment variable {} is not set", arguments[0]))),
                }
            }
            "find-pkg-share" => {
                count(1..=1)?;
                Ok(self
                    .package_prefix(&arguments[0])?
                    .join("share")
                    .join(&arguments[0])
                    .display()
                    .to_string())
            }
            "dirname" => {
                count(0..=0)?;
                Ok(self
                    .file
                    .parent()
                    .unwrap_or(Path::new(""))
                    .display()
                    .to_string())
            }
            _ => Err(self.refuse(UNSUPPORTED_SUBSTITUTION, &[("name", name)])),
        }
    }

    fn package_prefix(&self, package: &str) -> Result<PathBuf> {
        self.context
            .get("AMENT_PREFIX_PATH")
            .into_iter()
            .flat_map(|paths| paths.split(':'))
            .map(PathBuf::from)
            .find(|prefix| {
                prefix
                    .join("share/ament_index/resource_index/packages")
                    .join(package)
                    .is_file()
            })
            .ok_or_else(|| self.refuse(PACKAGE_NOT_FOUND, &[("name", package)]))
    }

    fn substitute(&self, text: &str) -> Result<String> {
        self.resolve(&parse(text).map_err(|e| self.unreadable(&e))?)
    }

    /// `ExecuteProcess._parse_cmdline`: literal text is split like a shell
    /// line, and a substitution joins the word it touches.
    fn command_line(&self, text: &str) -> Result<Vec<String>> {
        let mut words = Vec::new();
        let mut word = String::new();
        for fragment in parse(text).map_err(|e| self.unreadable(&e))? {
            let Fragment::Text(text) = &fragment else {
                word += &self.fragment(&fragment)?;
                continue;
            };
            let tokens = shell_split(text).map_err(|e| self.unreadable(&e))?;
            let (Some(first), Some(last)) = (tokens.first(), tokens.last()) else {
                words.push(std::mem::take(&mut word));
                continue;
            };
            if text.starts_with(char::is_whitespace) && !word.is_empty() {
                words.push(std::mem::take(&mut word));
            }
            word += first;
            if tokens.len() > 1 {
                words.push(std::mem::take(&mut word));
                words.extend(tokens[1..tokens.len() - 1].iter().cloned());
                word = last.clone();
            }
            if text.ends_with(char::is_whitespace) {
                words.push(std::mem::take(&mut word));
            }
        }
        if !word.is_empty() {
            words.push(word);
        }
        Ok(words)
    }

    /// `if` and `unless`, evaluated as launch evaluates a condition expression.
    fn condition(&self, element: &mut Element) -> Result<bool> {
        let (expression, negate) = match (element.attribute("if"), element.attribute("unless")) {
            (None, None) => return Ok(true),
            (Some(expression), None) => (expression, false),
            (None, Some(expression)) => (expression, true),
            (Some(_), Some(_)) => return Err(self.unreadable("both if and unless are given")),
        };
        let value = self.substitute(expression)?.trim().to_lowercase();
        match value.as_str() {
            "true" | "1" => Ok(!negate),
            "false" | "0" => Ok(negate),
            _ => Err(self.unreadable(&format!("invalid condition expression {value}"))),
        }
    }

    fn required<'a>(&self, element: &mut Element<'a>, name: &'a str) -> Result<&'a str> {
        let tag = &element.entity.tag;
        element
            .attribute(name)
            .ok_or_else(|| self.unreadable(&format!("{tag} needs {name}")))
    }

    fn action(&mut self, entity: &Entity, top: bool) -> Result<()> {
        if !["arg", "set_env", "include", "node", "executable"].contains(&entity.tag.as_str()) {
            return Err(self.refuse(UNSUPPORTED_ACTION, &[("name", &entity.tag)]));
        }
        let mut element = Element::new(entity);
        let run = self.condition(&mut element)?;
        match entity.tag.as_str() {
            "arg" => {
                let name = self.required(&mut element, "name")?;
                let default = element.attribute("default");
                let description = element.attribute("description");
                self.finish(&element)?;
                if top {
                    self.description.arguments.push(LaunchArgument {
                        name: name.to_owned(),
                        default: default.map(str::to_owned),
                        description: description.map(str::to_owned),
                    });
                }
                if run && !self.configurations.contains_key(name) {
                    let Some(default) = default else {
                        return Err(self.refuse(MISSING_ARGUMENT, &[("name", name)]));
                    };
                    let value = self.substitute(default)?;
                    self.configurations.insert(name.to_owned(), value);
                }
            }
            "set_env" => {
                let name = self.required(&mut element, "name")?;
                let value = self.required(&mut element, "value")?;
                self.finish(&element)?;
                if run {
                    let (name, value) = (self.substitute(name)?, self.substitute(value)?);
                    self.context.insert(name.clone(), value.clone());
                    set(&mut self.additions, name, value);
                }
            }
            "include" => {
                let file = self.required(&mut element, "file")?;
                let arguments: Vec<_> = element.children("arg").collect();
                self.finish(&element)?;
                if run {
                    let file = PathBuf::from(self.substitute(file)?);
                    for argument in arguments {
                        let mut argument = Element::new(argument);
                        let name = self.required(&mut argument, "name")?;
                        let value = self.required(&mut argument, "value")?;
                        self.finish(&argument)?;
                        let (name, value) = (self.substitute(name)?, self.substitute(value)?);
                        self.configurations.insert(name, value);
                    }
                    self.include(&file, false)?;
                }
            }
            _ if run => {
                let process = self.process(&mut element)?;
                self.description.processes.push(process);
            }
            _ => {}
        }
        Ok(())
    }

    fn finish(&self, element: &Element) -> Result<()> {
        match element.unread() {
            Some(name) => Err(self.refuse(
                UNSUPPORTED_ATTRIBUTE,
                &[("name", name), ("action", &element.entity.tag)],
            )),
            None => Ok(()),
        }
    }

    /// An `executable` or a `node`, with the `--ros-args` `launch_ros` adds.
    fn process(&self, element: &mut Element) -> Result<LaunchProcess> {
        // shortcut: output and emulate_tty are read and ignored; the supervisor keeps one log pair per process.
        element.attribute("output");
        element.attribute("emulate_tty");
        let cwd = element
            .attribute("cwd")
            .map(|c| self.substitute(c))
            .transpose()?;
        let on_exit = match element.attribute("on_exit") {
            None => None,
            Some("shutdown") => Some(OnExit::Shutdown),
            Some(other) => return Err(self.unreadable(&format!("on_exit {other} is not shutdown"))),
        };
        let mut environment = self.additions.clone();
        for env in element.children("env") {
            let mut env = Element::new(env);
            let name = self.required(&mut env, "name")?;
            let value = self.required(&mut env, "value")?;
            self.finish(&env)?;
            set(
                &mut environment,
                self.substitute(name)?,
                self.substitute(value)?,
            );
        }
        let (argv, name, node) = if element.entity.tag == "node" {
            self.node(element)?
        } else {
            let argv = self.command_line(self.required(element, "cmd")?)?;
            let name = element
                .attribute("name")
                .map(|n| self.substitute(n))
                .transpose()?;
            (argv, name, None)
        };
        self.finish(element)?;
        let name = name.unwrap_or_else(|| {
            let first = argv.first().map(String::as_str).unwrap_or("");
            Path::new(first)
                .file_name()
                .map_or(first.to_owned(), |f| f.to_string_lossy().into_owned())
        });
        Ok(LaunchProcess {
            name: format!("{name}-{}", self.description.processes.len() + 1),
            argv,
            cwd,
            environment,
            node,
            on_exit,
        })
    }

    fn node(&self, element: &mut Element) -> Result<(Vec<String>, Option<String>, Option<String>)> {
        let executable = self.substitute(self.required(element, "exec")?)?;
        let mut argv = match element.attribute("pkg") {
            Some(package) => {
                let package = self.substitute(package)?;
                let path = self
                    .package_prefix(&package)?
                    .join("lib")
                    .join(&package)
                    .join(&executable);
                let runnable = fs::metadata(&path)
                    .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0);
                if !runnable {
                    return Err(self.refuse(
                        EXECUTABLE_NOT_FOUND,
                        &[("name", &executable), ("package", &package)],
                    ));
                }
                vec![path.display().to_string()]
            }
            None => vec![executable],
        };
        if let Some(arguments) = element.attribute("args") {
            argv.extend(self.command_line(arguments)?);
        }
        if let Some(arguments) = element.attribute("ros_args") {
            argv.push("--ros-args".to_owned());
            argv.extend(self.command_line(arguments)?);
        }
        argv.push("--ros-args".to_owned());
        let name = element
            .attribute("name")
            .map(|n| self.substitute(n))
            .transpose()?;
        let namespace = element
            .attribute("namespace")
            .map(|n| self.substitute(n))
            .transpose()?
            .map(|n| format!("/{}", n.trim_matches('/')));
        if let Some(name) = &name {
            argv.extend(["-r".to_owned(), format!("__node:={name}")]);
        }
        if let Some(namespace) = &namespace {
            argv.extend(["-r".to_owned(), format!("__ns:={namespace}")]);
        }
        for parameter in element.children("param") {
            self.parameter(parameter, "", &mut argv)?;
        }
        for remap in element.children("remap") {
            let mut remap = Element::new(remap);
            let from = self.substitute(self.required(&mut remap, "from")?)?;
            let to = self.substitute(self.required(&mut remap, "to")?)?;
            self.finish(&remap)?;
            argv.extend(["-r".to_owned(), format!("{from}:={to}")]);
        }
        let process = element
            .attribute("exec_name")
            .map(|n| self.substitute(n))
            .transpose()?;
        let node = name.map(|name| match namespace.as_deref() {
            None | Some("/") => format!("/{name}"),
            Some(namespace) => format!("{namespace}/{name}"),
        });
        Ok((argv, process, node))
    }

    /// A `param`: a file stays a `--params-file` path, and a value, nested or
    /// not, is a `-p name:=value` rule so reading writes no temporary file.
    fn parameter(&self, entity: &Entity, prefix: &str, argv: &mut Vec<String>) -> Result<()> {
        let mut element = Element::new(entity);
        if prefix.is_empty()
            && let Some(file) = element.attribute("from")
        {
            let file = self.substitute(file)?;
            self.finish(&element)?;
            argv.extend(["--params-file".to_owned(), file]);
            return Ok(());
        }
        let name = format!(
            "{prefix}{}",
            self.substitute(self.required(&mut element, "name")?)?
        );
        let value = element.attribute("value");
        let nested: Vec<_> = element.children("param").collect();
        self.finish(&element)?;
        match value {
            Some(value) => argv.extend([
                "-p".to_owned(),
                format!("{name}:={}", self.substitute(value)?),
            ]),
            None => {
                for child in nested {
                    self.parameter(child, &format!("{name}."), argv)?;
                }
            }
        }
        Ok(())
    }
}

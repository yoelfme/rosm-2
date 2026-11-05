//! The XML text reader (#323): each launch element becomes the value of the
//! Python launch class it stands for, so one converter reads both. It adds
//! the ros_gz tags `<gz_server>`, `<ros_gz_bridge>` and `<gz_spawn_model>`.
use super::{Call, Value, needs_python};
use crate::launch::{Fragment, parse};
use std::path::Path;

/// The Python launch class of each tag.
const TAGS: &[(&str, &str)] = &[
    ("arg", "DeclareLaunchArgument"),
    ("let", "SetLaunchConfiguration"),
    ("set_env", "SetEnvironmentVariable"),
    ("append_env", "AppendEnvironmentVariable"),
    ("include", "IncludeLaunchDescription"),
    ("node", "Node"),
    ("executable", "ExecuteProcess"),
    ("group", "GroupAction"),
    ("push_ros_namespace", "PushRosNamespace"),
    ("push-ros-namespace", "PushRosNamespace"),
    ("timer", "TimerAction"),
    ("log", "LogInfo"),
    ("gz_server", "GzServer"),
    ("ros_gz_bridge", "RosGzBridge"),
    ("gz_spawn_model", "GzSpawnModel"),
];

/// The XML attribute names whose Python keyword differs.
const RENAMED: &[(&str, &str, &str)] = &[
    ("node", "pkg", "package"),
    ("node", "exec", "executable"),
    ("arg", "default", "default_value"),
    ("include", "file", "launch_file_path"),
    ("push_ros_namespace", "ns", "namespace"),
    ("push-ros-namespace", "ns", "namespace"),
];

pub(crate) fn read(file: &Path, text: &str) -> Result<Vec<Value>, String> {
    let unreadable =
        |reason: String| format!("launch file not readable: {reason}: {}", file.display());
    let document = roxmltree::Document::parse(text).map_err(|e| unreadable(e.to_string()))?;
    let root = document.root_element();
    if !root.has_tag_name("launch") {
        return Err(unreadable("the root element is not launch".into()));
    }
    let directory = file.parent().unwrap_or(Path::new("")).display().to_string();
    let reader = Xml {
        file,
        document: &document,
        directory,
    };
    root.children()
        .filter(|n| n.is_element())
        .map(|n| reader.element(n))
        .collect()
}

struct Xml<'a, 'input> {
    file: &'a Path,
    document: &'a roxmltree::Document<'input>,
    directory: String,
}

impl Xml<'_, '_> {
    fn at(&self, node: roxmltree::Node) -> String {
        let line = self.document.text_pos_at(node.range().start).row;
        format!("{} line {line}", self.file.display())
    }

    /// An attribute's value: one substitution keeps its value, so a
    /// `$(command …)` stays a command; anything else is the parts in order.
    fn value(&self, text: &str, at: &str) -> Result<Value, String> {
        let fragments = parse(text)
            .map_err(|e| format!("launch file not readable: {e}: {}", self.file.display()))?;
        let mut parts: Vec<Value> = fragments
            .iter()
            .map(|f| self.fragment(f, at))
            .collect::<Result<_, _>>()?;
        Ok(match parts.len() {
            0 => Value::Str(String::new()),
            1 => parts.remove(0),
            _ => Value::List(parts),
        })
    }

    fn fragment(&self, fragment: &Fragment, at: &str) -> Result<Value, String> {
        let (name, arguments) = match fragment {
            Fragment::Text(text) => return Ok(Value::Str(text.clone())),
            Fragment::Substitution(name, arguments) => (name, arguments),
        };
        let mut values = Vec::new();
        for argument in arguments {
            let parts: Vec<Value> = argument
                .iter()
                .map(|f| self.fragment(f, at))
                .collect::<Result<_, _>>()?;
            values.push(if parts.len() == 1 {
                parts.into_iter().next().unwrap_or(Value::None)
            } else {
                Value::List(parts)
            });
        }
        let call = |name: &str, args: Vec<Value>| {
            Value::Call(Call {
                name: name.into(),
                args,
                kwargs: Vec::new(),
                at: at.to_owned(),
            })
        };
        Ok(match name.as_str() {
            "var" => call("LaunchConfiguration", values),
            "env" => call("EnvironmentVariable", values),
            "find-pkg-share" => call("FindPackageShare", values),
            "find-pkg-prefix" => call("FindPackagePrefix", values),
            "find-exec" => call("FindExecutable", values),
            "command" => call("Command", values),
            "dirname" => Value::Str(self.directory.clone()),
            other => Value::Fail(needs_python(at, &format!("the substitution $({other})"))),
        })
    }

    fn element(&self, node: roxmltree::Node) -> Result<Value, String> {
        let at = self.at(node);
        let tag = node.tag_name().name();
        let Some((_, class)) = TAGS.iter().find(|(t, _)| *t == tag) else {
            return Ok(Value::Fail(format!(
                "{at}: the launch action {tag} is not read by the text reader; {}",
                super::EVALUATE
            )));
        };
        let mut kwargs = Vec::new();
        let mut condition = None;
        for attribute in node.attributes() {
            let value = self.value(attribute.value(), &at)?;
            let name = attribute.name();
            match name {
                "if" | "unless" => {
                    let class = if name == "if" {
                        "IfCondition"
                    } else {
                        "UnlessCondition"
                    };
                    condition = Some(Value::Call(Call {
                        name: class.into(),
                        args: vec![value],
                        kwargs: Vec::new(),
                        at: at.clone(),
                    }));
                }
                // `args` and `cmd` are command lines that the reader splits.
                "args" | "cmd" => kwargs.push((
                    if name == "args" { "arguments" } else { "cmd" }.to_owned(),
                    Value::Call(Call {
                        name: "CommandLine".into(),
                        args: vec![value],
                        kwargs: Vec::new(),
                        at: at.clone(),
                    }),
                )),
                _ => {
                    let renamed = RENAMED
                        .iter()
                        .find(|(t, xml, _)| *t == tag && *xml == name)
                        .map_or(name, |(_, _, python)| python);
                    kwargs.push((renamed.to_owned(), value));
                }
            }
        }
        if let Some(condition) = condition {
            kwargs.push(("condition".into(), condition));
        }
        let children: Vec<_> = node.children().filter(|n| n.is_element()).collect();
        let mut parameters = Vec::new();
        let mut remappings = Vec::new();
        let mut launch_arguments = Vec::new();
        let mut actions = Vec::new();
        for child in children {
            let attribute = |name: &str| -> Result<Value, String> {
                let text = child.attribute(name).ok_or_else(|| {
                    format!(
                        "launch file not readable: {} needs {name}: {}",
                        child.tag_name().name(),
                        self.file.display()
                    )
                })?;
                self.value(text, &at)
            };
            match (tag, child.tag_name().name()) {
                ("node" | "ros_gz_bridge", "param") => match child.attribute("from") {
                    Some(from) => parameters.push(self.value(from, &at)?),
                    None => parameters
                        .push(Value::Dict(vec![(attribute("name")?, attribute("value")?)])),
                },
                ("node", "remap") => {
                    remappings.push(Value::List(vec![attribute("from")?, attribute("to")?]))
                }
                ("include", "arg") => launch_arguments
                    .push(Value::List(vec![attribute("name")?, attribute("value")?])),
                ("group" | "timer", _) => actions.push(self.element(child)?),
                (_, other) => {
                    return Ok(Value::Fail(format!(
                        "{at}: the element {other} inside {tag} is not read by the text reader; {}",
                        super::EVALUATE
                    )));
                }
            }
        }
        if !parameters.is_empty() {
            kwargs.push(("parameters".into(), Value::List(parameters)));
        }
        if !remappings.is_empty() {
            kwargs.push(("remappings".into(), Value::List(remappings)));
        }
        if tag == "include" {
            kwargs.push(("launch_arguments".into(), Value::List(launch_arguments)));
        }
        if tag == "group" || tag == "timer" {
            kwargs.push(("actions".into(), Value::List(actions)));
        }
        Ok(Value::Call(Call {
            name: (*class).to_owned(),
            args: Vec::new(),
            kwargs,
            at,
        }))
    }
}

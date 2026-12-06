use crate::{
    Error, ErrorKind, FlagDecl, FlagKind, MetadataMode, PromptMeta, is_reserved, syntax::Node,
};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Map, Value};

/// Named variable and flag inputs for formatting a compiled prompt.
#[derive(Debug, Default, Clone)]
pub struct Inputs {
    pub(crate) variables: Map<String, Value>,
    pub(crate) flags: Option<Map<String, Value>>,
}

/// A native conditional flag is either a boolean or an enum string.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagValue {
    Boolean(bool),
    Enum(String),
}
impl From<bool> for FlagValue {
    fn from(value: bool) -> Self {
        Self::Boolean(value)
    }
}
impl From<String> for FlagValue {
    fn from(value: String) -> Self {
        Self::Enum(value)
    }
}
impl From<&str> for FlagValue {
    fn from(value: &str) -> Self {
        Self::Enum(value.to_owned())
    }
}
impl Inputs {
    /// Start with no variables or flags.
    pub fn new() -> Self {
        Self::default()
    }
    /// Bind one literal text substitution.
    pub fn var(mut self, name: impl Into<String>, value: impl Into<String>) -> Self {
        self.variables
            .insert(name.into(), Value::String(value.into()));
        self
    }
    /// Bind one boolean or enum flag.
    pub fn flag(mut self, name: impl Into<String>, value: impl Into<FlagValue>) -> Self {
        let value = match value.into() {
            FlagValue::Boolean(b) => Value::Bool(b),
            FlagValue::Enum(s) => Value::String(s),
        };
        self.flags
            .get_or_insert_with(Map::new)
            .insert(name.into(), value);
        self
    }
}

#[derive(Debug, Default)]
struct EnumUses {
    cases: IndexSet<String>,
    // Intersection of cases across switch occurrences without a fallback.
    // None means every occurrence can accept any string via its fallback.
    required_cases: Option<IndexSet<String>>,
}

#[derive(Debug, Default)]
pub(crate) struct Refs {
    variables: IndexSet<String>,
    booleans: IndexSet<String>,
    enums: IndexMap<String, EnumUses>,
}

// Per-occurrence checks need each switch's cases even when two switches share a flag.
struct SwitchUse<'a> {
    name: &'a str,
    cases: &'a [(String, Vec<Node>)],
    has_else: bool,
}
impl Refs {
    fn collect<'a>(&mut self, nodes: &'a [Node], switches: &mut Vec<SwitchUse<'a>>) {
        for node in nodes {
            match node {
                Node::Text(_) => {}
                Node::Variable(name) => {
                    self.variables.insert(name.clone());
                }
                Node::If {
                    flag,
                    body,
                    otherwise,
                    ..
                } => {
                    self.booleans.insert(flag.clone());
                    self.collect(body, switches);
                    if let Some(branch) = otherwise {
                        self.collect(branch, switches);
                    }
                }
                Node::Switch {
                    flag,
                    cases,
                    otherwise,
                } => {
                    let usage = self.enums.entry(flag.clone()).or_default();
                    if otherwise.is_none() {
                        match &mut usage.required_cases {
                            Some(required) => {
                                required.retain(|value| cases.iter().any(|(case, _)| case == value))
                            }
                            None => {
                                usage.required_cases =
                                    Some(cases.iter().map(|(case, _)| case.clone()).collect());
                            }
                        }
                    }
                    switches.push(SwitchUse {
                        name: flag,
                        cases,
                        has_else: otherwise.is_some(),
                    });
                    for (name, branch) in cases {
                        self.enums
                            .get_mut(flag)
                            .expect("switch registered")
                            .cases
                            .insert(name.clone());
                        self.collect(branch, switches);
                    }
                    if let Some(branch) = otherwise {
                        self.collect(branch, switches);
                    }
                }
            }
        }
    }
}

pub(crate) fn reconcile(
    nodes: &[Node],
    meta: &PromptMeta,
    mode: MetadataMode,
) -> Result<(Refs, IndexMap<String, FlagDecl>), Error> {
    let mut refs = Refs::default();
    let mut switches = Vec::new();
    refs.collect(nodes, &mut switches);
    let semantic = |code, message| Error::coded(ErrorKind::Semantic, code, message);
    let flags = || refs.booleans.iter().chain(refs.enums.keys());
    for name in &refs.variables {
        if refs.booleans.contains(name)
            || refs.enums.contains_key(name)
            || meta.flags.contains_key(name)
        {
            return Err(semantic(
                "E_FLAG_AND_VARIABLE_COLLISION",
                format!("{name:?} is both a variable and a flag"),
            ));
        }
    }
    for name in flags() {
        if meta.variables.contains_key(name) {
            return Err(semantic(
                "E_FLAG_AND_VARIABLE_COLLISION",
                format!("Declared variable {name:?} is used as a flag"),
            ));
        }
    }
    for flag in &refs.booleans {
        if refs.enums.contains_key(flag) {
            return Err(semantic(
                "E_FLAG_USED_AS_BOTH_IF_AND_SWITCH",
                format!("Flag {flag:?} is used in both if and switch"),
            ));
        }
    }
    if mode == MetadataMode::Strict {
        for name in flags() {
            if !meta.flags.contains_key(name) {
                return Err(semantic(
                    "E_UNDECLARED_FLAG",
                    format!("Flag {name:?} requires a declaration in strict mode"),
                ));
            }
        }
        for (name, decl) in &meta.flags {
            if decl
                .description
                .as_deref()
                .unwrap_or_default()
                .trim()
                .is_empty()
            {
                return Err(Error::coded(
                    ErrorKind::Frontmatter,
                    "E_BAD_SCHEMA_SHAPE",
                    format!("Flag {name:?} requires a nonempty description in strict mode"),
                )
                .field(format!("flags.{name}.description")));
            }
        }
    }
    let mut implicit = IndexMap::new();
    for flag in &refs.booleans {
        match meta.flags.get(flag).map(|f| &f.kind) {
            Some(FlagKind::Enum(_)) => {
                return Err(semantic(
                    "E_FLAG_USED_AS_BOTH_IF_AND_SWITCH",
                    format!("Enum flag {flag:?} is used in if"),
                ));
            }
            Some(FlagKind::Boolean) => {}
            None => {
                implicit.insert(flag.clone(), FlagDecl::new(FlagKind::Boolean));
            }
        }
    }
    for usage in switches {
        let Some(decl) = meta.flags.get(usage.name) else {
            continue;
        };
        let FlagKind::Enum(values) = &decl.kind else {
            return Err(semantic(
                "E_FLAG_USED_AS_BOTH_IF_AND_SWITCH",
                format!("Boolean flag {:?} is used in switch", usage.name),
            ));
        };
        let present: IndexSet<&str> = usage.cases.iter().map(|(name, _)| name.as_str()).collect();
        for &case in &present {
            if !values.iter().any(|v| v == case) {
                return Err(semantic(
                    "E_INVALID_CASE_VALUE",
                    format!(
                        "Case {case:?} is outside the declaration for {:?}",
                        usage.name
                    ),
                ));
            }
        }
        if !usage.has_else {
            let missing: Vec<_> = values
                .iter()
                .filter(|v| !present.contains(v.as_str()))
                .map(String::as_str)
                .collect();
            if !missing.is_empty() {
                return Err(semantic(
                    "E_NON_EXHAUSTIVE_SWITCH",
                    format!(
                        "Switch on {:?} is missing cases: {}",
                        usage.name,
                        missing.join(", ")
                    ),
                ));
            }
        }
    }
    for (flag, usage) in &refs.enums {
        if !meta.flags.contains_key(flag) {
            implicit.insert(
                flag.clone(),
                FlagDecl::new(FlagKind::Enum(usage.cases.iter().cloned().collect())),
            );
        }
    }
    Ok((refs, implicit))
}

pub(crate) enum Flags<'a> {
    Missing,
    Object(&'a Map<String, Value>),
    Invalid,
}
impl<'a> Flags<'a> {
    pub(crate) fn from_json(value: Option<&'a Value>) -> Self {
        match value {
            None | Some(Value::Null) => Self::Missing,
            Some(Value::Object(map)) => Self::Object(map),
            _ => Self::Invalid,
        }
    }
}
fn format_error(code: &'static str, message: impl Into<String>) -> Error {
    Error::coded(ErrorKind::Format, code, message)
}
impl Refs {
    fn validate(
        &self,
        meta: &PromptMeta,
        vars: &Map<String, Value>,
        flags: &Flags<'_>,
    ) -> Result<(), Error> {
        let map = match flags {
            Flags::Object(map) => Some(*map),
            _ => None,
        };
        for name in vars.keys().chain(map.into_iter().flat_map(Map::keys)) {
            if is_reserved(name) {
                return Err(format_error(
                    "E_RESERVED_KEY",
                    format!("Reserved keyword {name:?} cannot be used as an input key"),
                ));
            }
        }
        if !self.booleans.is_empty() || !self.enums.is_empty() {
            let flags = match flags {
                Flags::Missing => {
                    return Err(format_error(
                        "E_MISSING_FLAGS_OBJECT",
                        "The prompt requires a flags object",
                    ));
                }
                Flags::Invalid => {
                    return Err(format_error(
                        "E_BAD_FLAGS_TYPE",
                        "Expected flags to be an object",
                    ));
                }
                Flags::Object(map) => map,
            };
            let required = |name: &str| {
                flags.get(name).ok_or_else(|| {
                    format_error(
                        "E_MISSING_FLAG",
                        format!("Flag {name:?} required but not provided"),
                    )
                })
            };
            for name in &self.booleans {
                if !required(name)?.is_boolean() {
                    return Err(format_error(
                        "E_WRONG_FLAG_TYPE",
                        format!("Expected a boolean for flag {name:?}"),
                    ));
                }
            }
            for (name, usage) in &self.enums {
                let val = required(name)?.as_str().ok_or_else(|| {
                    format_error(
                        "E_WRONG_FLAG_TYPE",
                        format!("Expected an enum string for flag {name:?}"),
                    )
                })?;
                let valid = match meta.flags.get(name).map(|decl| &decl.kind) {
                    Some(FlagKind::Enum(values)) => values.iter().any(|v| v == val),
                    _ => usage
                        .required_cases
                        .as_ref()
                        .is_none_or(|cases| cases.contains(val)),
                };
                if !valid {
                    return Err(format_error(
                        "E_INVALID_FLAG_VALUE",
                        format!("Invalid value {val:?} for flag {name:?}"),
                    ));
                }
            }
        }
        for name in &self.variables {
            if !vars.contains_key(name) {
                return Err(format_error(
                    "E_MISSING_VARIABLE",
                    format!("Variable {name:?} required but not provided"),
                ));
            }
        }
        Ok(())
    }
}

/// SPEC §5.2 uses ECMAScript String(value) spelling for portable JSON inputs.
fn write_value(value: &Value, out: &mut String) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Value::Number(n) => {
            // A consumer can enable serde_json's arbitrary_precision feature.
            // ECMAScript rounds magnitudes beyond binary64 to signed infinity.
            let number = n.as_f64().unwrap_or_else(|| {
                if n.to_string().starts_with('-') {
                    f64::NEG_INFINITY
                } else {
                    f64::INFINITY
                }
            });
            out.push_str(ryu_js::Buffer::new().format(number));
        }
        Value::String(s) => out.push_str(s),
        Value::Object(_) => out.push_str("[object Object]"),
        Value::Array(values) => {
            for (i, value) in values.iter().enumerate() {
                if i > 0 {
                    out.push(',');
                }
                if !value.is_null() {
                    write_value(value, out);
                }
            }
        }
    }
}
fn write_nodes(
    nodes: &[Node],
    vars: &Map<String, Value>,
    flags: Option<&Map<String, Value>>,
    out: &mut String,
) {
    for node in nodes {
        match node {
            Node::Text(s) => out.push_str(s),
            Node::Variable(name) => write_value(&vars[name], out),
            Node::If {
                flag,
                negated,
                body,
                otherwise,
            } => {
                let enabled =
                    flags.and_then(|m| m.get(flag)).and_then(Value::as_bool) == Some(true);
                if enabled != *negated {
                    write_nodes(body, vars, flags, out);
                } else if let Some(branch) = otherwise {
                    write_nodes(branch, vars, flags, out);
                }
            }
            Node::Switch {
                flag,
                cases,
                otherwise,
            } => {
                let value = flags.and_then(|m| m.get(flag)).and_then(Value::as_str);
                let body = cases
                    .iter()
                    .find(|(name, _)| Some(name.as_str()) == value)
                    .map(|(_, body)| body)
                    .or(otherwise.as_ref());
                if let Some(branch) = body {
                    write_nodes(branch, vars, flags, out);
                }
            }
        }
    }
}
pub(crate) fn render(
    nodes: &[Node],
    refs: &Refs,
    meta: &PromptMeta,
    vars: &Map<String, Value>,
    flags: Flags<'_>,
) -> Result<String, Error> {
    refs.validate(meta, vars, &flags)?;
    let mut out = String::new();
    let map = match flags {
        Flags::Object(map) => Some(map),
        _ => None,
    };
    write_nodes(nodes, vars, map, &mut out);
    Ok(out)
}

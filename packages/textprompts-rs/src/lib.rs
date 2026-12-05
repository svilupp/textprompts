#![doc = include_str!("../docs/guide.md")]
mod config;
mod error;
mod format;
mod metadata;
mod model;
pub mod sections;
mod syntax;
pub use sections::*;
#[cfg(feature = "fs")]
mod files;

pub use config::{
    FrontmatterFormat, LoadOptions, MetadataMode, get_metadata, set_metadata, skip_metadata,
    warn_on_ignored_metadata,
};
pub use error::{Error, ErrorKind};
#[cfg(feature = "fs")]
pub use files::{SaveContent, load_section, save_prompt, save_prompt_as};
pub use format::{FlagValue, Inputs};
pub use model::{Extras, FlagDecl, FlagKind, MetaValue, PromptMeta, VariableDecl};
use serde_json::{Map, Value};
use std::{
    fmt,
    path::{Path, PathBuf},
    str::FromStr,
};

/// Writable frontmatter formats.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub enum SaveFormat {
    #[default]
    Toml,
    Yaml,
}

pub(crate) fn is_identifier(s: &str) -> bool {
    let mut bytes = s.bytes();
    bytes
        .next()
        .is_some_and(|c| c == b'_' || c.is_ascii_alphabetic())
        && bytes.all(|c| c == b'_' || c.is_ascii_alphanumeric())
}
pub(crate) fn is_reserved(s: &str) -> bool {
    matches!(s, "if" | "else" | "end" | "switch" | "case" | "flags")
}

fn normalize(source: &str) -> String {
    source
        .strip_prefix('\u{feff}')
        .unwrap_or(source)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}
fn dedent(text: &str) -> String {
    let indent = text
        .split('\n')
        .filter(|line| !line.trim().is_empty())
        .map(|line| {
            line.bytes()
                .take_while(|c| matches!(c, b' ' | b'\t'))
                .count()
        })
        .min()
        .unwrap_or(0);
    if indent == 0 {
        return text.to_owned();
    }
    text.split('\n')
        .map(|line| {
            if line.trim().is_empty() {
                ""
            } else {
                &line[indent..]
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
fn split_header(text: &str) -> Result<(Option<&str>, &str), Error> {
    let Some(rest) = text.strip_prefix("---\n") else {
        if text == "---" {
            return Err(Error::new(
                ErrorKind::MalformedHeader,
                "Missing closing delimiter '---'",
            ));
        }
        return Ok((None, text));
    };
    let mut offset = 0;
    for line in rest.split_inclusive('\n') {
        if line.trim_end_matches('\n') == "---" {
            let body = &rest[offset + line.len()..];
            return Ok((
                Some(&rest[..offset]),
                body.strip_prefix('\n').unwrap_or(body),
            ));
        }
        offset += line.len();
    }
    Err(Error::new(
        ErrorKind::MalformedHeader,
        "Missing closing delimiter '---'",
    ))
}

/// An immutable, validated template, reusable across threads.
#[derive(Debug)]
pub struct Prompt {
    path: Option<PathBuf>,
    body: String,
    authored: PromptMeta,
    with_inferred_flags: Option<PromptMeta>,
    nodes: Vec<syntax::Node>,
    refs: format::Refs,
    ignored_metadata: bool,
}
impl Prompt {
    /// Parse a template with explicit load settings.
    pub fn parse_with_options(text: &str, options: &LoadOptions) -> Result<Self, Error> {
        Self::load(
            text,
            None,
            options.source_path.as_deref(),
            options,
            config::defaults(),
            false,
        )
    }
    pub(crate) fn load(
        text: &str,
        selected: Option<&str>,
        path: Option<&Path>,
        options: &LoadOptions,
        defaults: config::Defaults,
        file: bool,
    ) -> Result<Self, Error> {
        let mode = options.metadata.unwrap_or(defaults.mode);
        let normalized = normalize(text);
        let result = (|| {
            let (header, body) = if mode == MetadataMode::Ignore {
                (None, normalized.as_str())
            } else {
                split_header(&normalized)?
            };
            let mut meta = metadata::decode(header, options.frontmatter_format, mode)?;
            if meta.title.is_none() {
                meta.title = path
                    .and_then(Path::file_stem)
                    .map(|s| s.to_string_lossy().into_owned());
            }
            let body = match selected {
                Some(part) => dedent(&normalize(part)),
                None => dedent(body.strip_prefix('\u{feff}').unwrap_or(body)),
            };
            let mut prompt = Self::compile(body, meta, mode, path)?;
            prompt.ignored_metadata = file
                && mode == MetadataMode::Ignore
                && defaults.warn
                && normalized.starts_with("---")
                && normalized[3..].contains("---");
            Ok(prompt)
        })();
        result.map_err(|e: Error| e.with_path(path))
    }
    /// Construct a template from a body and already authored declarations.
    pub fn from_parts(body: &str, authored_meta: PromptMeta) -> Result<Self, Error> {
        metadata::validate(&authored_meta, MetadataMode::Allow)?;
        Self::compile(
            dedent(&normalize(body)),
            authored_meta,
            MetadataMode::Allow,
            None,
        )
    }
    fn compile(
        body: String,
        authored: PromptMeta,
        mode: MetadataMode,
        path: Option<&Path>,
    ) -> Result<Self, Error> {
        if body.trim().is_empty() {
            return Err(Error::coded(
                ErrorKind::Parse,
                "E_EMPTY_PROMPT",
                "Prompt body is empty",
            ));
        }
        let nodes = syntax::parse(&body)?;
        let (refs, implicit) = format::reconcile(&nodes, &authored, mode)?;
        let with_inferred_flags = (!implicit.is_empty()).then(|| {
            let mut effective = authored.clone();
            effective.flags.extend(implicit);
            effective
        });
        Ok(Self {
            path: path.map(Path::to_owned),
            body,
            authored,
            with_inferred_flags,
            nodes,
            refs,
            ignored_metadata: false,
        })
    }
    /// Render the prepared template with named Rust inputs.
    pub fn format(&self, inputs: &Inputs) -> Result<String, Error> {
        format::render(
            &self.nodes,
            &self.refs,
            &self.authored,
            &inputs.variables,
            inputs
                .flags
                .as_ref()
                .map_or(format::Flags::Missing, format::Flags::Object),
        )
        .map_err(|e| e.with_path(self.path()))
    }
    /// Render a JSON envelope containing optional `variables` and `flags` objects.
    pub fn format_json(&self, inputs: &Value) -> Result<String, Error> {
        let envelope = inputs.as_object().ok_or_else(|| {
            Error::new(ErrorKind::Format, "Expected an input object").with_path(self.path())
        })?;
        let empty = Map::new();
        let vars = envelope
            .get("variables")
            .and_then(Value::as_object)
            .unwrap_or(&empty);
        format::render(
            &self.nodes,
            &self.refs,
            &self.authored,
            vars,
            format::Flags::from_json(envelope.get("flags")),
        )
        .map_err(|e| e.with_path(self.path()))
    }
    /// Normalized, unformatted template text.
    pub fn body(&self) -> &str {
        &self.body
    }
    /// Effective metadata, including body-inferred flags.
    pub fn meta(&self) -> &PromptMeta {
        self.with_inferred_flags.as_ref().unwrap_or(&self.authored)
    }
    /// Metadata with only authored flag declarations.
    pub fn authored_meta(&self) -> &PromptMeta {
        &self.authored
    }
    /// Supplied source path, if any.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }
    /// Whether a file's header was ignored with warnings enabled.
    pub fn ignored_metadata(&self) -> bool {
        self.ignored_metadata
    }
}
impl FromStr for Prompt {
    type Err = Error;
    fn from_str(text: &str) -> Result<Self, Error> {
        Self::parse_with_options(text, &LoadOptions::default())
    }
}
impl AsRef<str> for Prompt {
    fn as_ref(&self) -> &str {
        self.body()
    }
}
impl fmt::Display for Prompt {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.body())
    }
}

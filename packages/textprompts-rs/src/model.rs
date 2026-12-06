//! Authored and inferred prompt metadata.
use indexmap::IndexMap;
use serde::{Serialize, Serializer, ser::SerializeStruct};

/// Insertion-ordered metadata fields.
pub type Extras = IndexMap<String, MetaValue>;

/// A metadata value. Integers retain all 64 signed bits.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(untagged)]
pub enum MetaValue {
    Null,
    Bool(bool),
    Integer(i64),
    Float(f64),
    String(String),
    Array(Vec<MetaValue>),
    Table(Extras),
    #[serde(serialize_with = "datetime_as_string")]
    Datetime(toml::value::Datetime),
}
fn datetime_as_string<S: Serializer>(
    date: &toml::value::Datetime,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    serializer.collect_str(date)
}
/// The type of a conditional flag and its permitted enum values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlagKind {
    Boolean,
    Enum(Vec<String>),
}

/// One flag declaration or a body-inferred flag in the introspection view.
#[derive(Debug, Clone, PartialEq)]
pub struct FlagDecl {
    pub kind: FlagKind,
    pub description: Option<String>,
    pub extras: Extras,
}
impl FlagDecl {
    /// Construct a declaration with an empty description and extras.
    pub fn new(kind: FlagKind) -> Self {
        Self {
            kind,
            description: None,
            extras: Extras::new(),
        }
    }
}
impl Serialize for FlagDecl {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let (kind, values) = match &self.kind {
            FlagKind::Boolean => ("boolean", None),
            FlagKind::Enum(values) => ("enum", Some(values)),
        };
        let mut out = serializer.serialize_struct("FlagDecl", 4)?;
        out.serialize_field("kind", kind)?;
        out.serialize_field("values", &values)?;
        out.serialize_field("description", &self.description)?;
        out.serialize_field("extras", &self.extras)?;
        out.end()
    }
}
/// Optional documentation and custom metadata for a named variable.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct VariableDecl {
    pub description: Option<String>,
    pub extras: Extras,
}
/// Standard fields, named declarations and custom frontmatter.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct PromptMeta {
    pub title: Option<String>,
    pub description: Option<String>,
    pub version: Option<String>,
    pub author: Option<String>,
    pub created: Option<String>,
    pub extras: Extras,
    pub flags: IndexMap<String, FlagDecl>,
    pub variables: IndexMap<String, VariableDecl>,
}

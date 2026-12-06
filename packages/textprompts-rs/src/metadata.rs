//! Frontmatter parsing and serialization, separate from body reconciliation.
#[cfg(any(feature = "fs", test))]
use crate::SaveFormat;
use crate::{
    Error, ErrorKind, Extras, FlagDecl, FlagKind, FrontmatterFormat, MetaValue, MetadataMode,
    PromptMeta, VariableDecl, is_identifier, is_reserved,
};
use serde::{
    Deserialize, Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_saphyr::{Spanned, Tagged};
use std::{collections::HashSet, fmt};

const STANDARD_FIELDS: &[&str] = &["title", "description", "version", "author", "created"];
const TOP_RESERVED: &[&str] = &[
    "title",
    "description",
    "version",
    "author",
    "created",
    "flags",
    "variables",
];
const FLAG_RESERVED: &[&str] = &["type", "values", "description"];

fn invalid(message: impl Into<String>, field: &str) -> Error {
    Error::new(ErrorKind::InvalidMetadata, message).field(field)
}
fn schema(code: &'static str, message: impl Into<String>, field: &str) -> Error {
    Error::coded(ErrorKind::Frontmatter, code, message).field(field)
}
fn child_path(parent: &str, key: &str) -> String {
    if parent.is_empty() {
        key.to_owned()
    } else {
        format!("{parent}.{key}")
    }
}

// A custom YAML visitor avoids a JSON intermediary, which can round large
// integers and erase non-string mapping keys before schema validation.
type YamlValue = Spanned<Tagged<YamlNode>>;

#[derive(Debug)]
enum YamlNode {
    Scalar(MetaValue),
    Array(Vec<YamlValue>),
    Table(Vec<(YamlValue, YamlValue)>),
}
impl<'de> Deserialize<'de> for YamlNode {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct YamlVisitor;
        impl<'de> Visitor<'de> for YamlVisitor {
            type Value = YamlNode;
            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a metadata scalar, array, or mapping")
            }
            fn visit_unit<E: de::Error>(self) -> Result<Self::Value, E> {
                Ok(YamlNode::Scalar(MetaValue::Null))
            }
            fn visit_none<E: de::Error>(self) -> Result<Self::Value, E> {
                self.visit_unit()
            }
            fn visit_bool<E: de::Error>(self, value: bool) -> Result<Self::Value, E> {
                Ok(YamlNode::Scalar(MetaValue::Bool(value)))
            }
            fn visit_i64<E: de::Error>(self, value: i64) -> Result<Self::Value, E> {
                Ok(YamlNode::Scalar(MetaValue::Integer(value)))
            }
            fn visit_u64<E: de::Error>(self, value: u64) -> Result<Self::Value, E> {
                i64::try_from(value)
                    .map(|v| YamlNode::Scalar(MetaValue::Integer(v)))
                    .map_err(|_| E::custom("Metadata integer is outside the signed 64-bit range"))
            }
            fn visit_f64<E: de::Error>(self, value: f64) -> Result<Self::Value, E> {
                if !value.is_finite() {
                    return Err(E::custom("Metadata floats must be finite"));
                }
                Ok(YamlNode::Scalar(MetaValue::Float(value)))
            }
            fn visit_str<E: de::Error>(self, value: &str) -> Result<Self::Value, E> {
                self.visit_string(value.to_owned())
            }
            fn visit_string<E: de::Error>(self, value: String) -> Result<Self::Value, E> {
                Ok(YamlNode::Scalar(MetaValue::String(value)))
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = seq.next_element()? {
                    values.push(value);
                }
                Ok(YamlNode::Array(values))
            }
            fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
                let mut values = Vec::new();
                while let Some(value) = map.next_entry()? {
                    values.push(value);
                }
                Ok(YamlNode::Table(values))
            }
        }
        deserializer.deserialize_any(YamlVisitor)
    }
}

fn yaml_value(node: YamlValue, source: &str, path: &str) -> Result<MetaValue, Error> {
    match node.value.0 {
        YamlNode::Scalar(value) => {
            // serde-saphyr retries overflowing and zero-padded decimal integer
            // tokens as f64. Recover their exact spelling before a rounded value
            // can enter the model, unless the author explicitly requested float.
            if matches!(value, MetaValue::Float(_))
                && node.value.1.as_deref() != Some("tag:yaml.org,2002:float")
            {
                let span = node.defined.span();
                if let (Some(start), Some(len)) = (span.byte_offset(), span.byte_len())
                    && let Some(raw) = source.get(start as usize..(start + len) as usize)
                {
                    let unsigned = raw.trim().strip_prefix(['+', '-']).unwrap_or(raw.trim());
                    if !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit()) {
                        return raw
                            .trim()
                            .parse::<i64>()
                            .map(MetaValue::Integer)
                            .map_err(|_| {
                                invalid("Metadata integer is outside the signed 64-bit range", path)
                            });
                    }
                }
            }
            Ok(value)
        }
        YamlNode::Array(values) => values
            .into_iter()
            .enumerate()
            .map(|(i, value)| yaml_value(value, source, &format!("{path}[{i}]")))
            .collect::<Result<Vec<_>, _>>()
            .map(MetaValue::Array),
        YamlNode::Table(values) => {
            let mut table = Extras::new();
            for (key, value) in values {
                let YamlNode::Scalar(MetaValue::String(key)) = key.value.0 else {
                    return Err(if matches!(path, "flags" | "variables") {
                        schema(
                            "E_INVALID_IDENTIFIER",
                            "Declaration names must be string identifiers",
                            path,
                        )
                    } else {
                        invalid("Metadata mapping keys must be strings", path)
                    });
                };
                let field = child_path(path, &key);
                if table.contains_key(&key) {
                    return Err(invalid("Duplicate metadata mapping key", &field));
                }
                table.insert(key, yaml_value(value, source, &field)?);
            }
            Ok(MetaValue::Table(table))
        }
    }
}
fn from_toml(value: toml::Value) -> MetaValue {
    match value {
        toml::Value::String(value) => MetaValue::String(value),
        toml::Value::Integer(value) => MetaValue::Integer(value),
        toml::Value::Float(value) => MetaValue::Float(value),
        toml::Value::Boolean(value) => MetaValue::Bool(value),
        toml::Value::Datetime(value) => MetaValue::Datetime(value),
        toml::Value::Array(values) => MetaValue::Array(values.into_iter().map(from_toml).collect()),
        toml::Value::Table(values) => MetaValue::Table(
            values
                .into_iter()
                .map(|(key, value)| (key, from_toml(value)))
                .collect(),
        ),
    }
}
pub(crate) fn parse_toml(header: &str) -> Result<MetaValue, Error> {
    toml::from_str::<toml::Table>(header)
        .map(|value| from_toml(toml::Value::Table(value)))
        .map_err(|e| {
            Error::new(
                ErrorKind::InvalidMetadata,
                format!("Invalid TOML in frontmatter: {e}"),
            )
            .caused_by(e)
        })
}
pub(crate) fn parse_yaml(header: &str) -> Result<MetaValue, Error> {
    let mut options = serde_saphyr::Options::default();
    options.strict_booleans = true;
    let raw = serde_saphyr::from_str_with_options::<YamlValue>(header, options).map_err(|e| {
        Error::new(
            ErrorKind::InvalidMetadata,
            format!("Invalid YAML in frontmatter: {e}"),
        )
        .caused_by(e)
    })?;
    yaml_value(raw, header, "")
}

pub(crate) fn decode(
    header: Option<&str>,
    format: FrontmatterFormat,
    mode: MetadataMode,
) -> Result<PromptMeta, Error> {
    if mode == MetadataMode::Ignore {
        return Ok(PromptMeta::default());
    }
    let Some(header) = header.filter(|h| !h.trim().is_empty()) else {
        if mode == MetadataMode::Strict {
            return Err(Error::new(
                ErrorKind::MissingMetadata,
                "STRICT mode requires metadata",
            ));
        }
        return Ok(PromptMeta::default());
    };
    let value = match format {
        FrontmatterFormat::Auto => match parse_toml(header) {
            Ok(value) => value,
            Err(toml_error) => match parse_yaml(header) {
                Ok(value) => value,
                Err(error) if error.kind() == ErrorKind::Frontmatter => return Err(error),
                Err(_) => return Err(toml_error),
            },
        },
        FrontmatterFormat::Toml => parse_toml(header)?,
        FrontmatterFormat::Yaml => parse_yaml(header)?,
    };
    let MetaValue::Table(mut data) = value else {
        return Err(Error::new(
            ErrorKind::InvalidMetadata,
            "Expected a metadata mapping",
        ));
    };
    if mode == MetadataMode::Strict {
        for name in ["title", "description", "version"] {
            let Some(value) = data.get(name) else {
                return Err(invalid(
                    "Missing required metadata field (STRICT mode)",
                    name,
                ));
            };
            if matches!(
                value,
                MetaValue::Null | MetaValue::Bool(false) | MetaValue::Integer(0)
            ) || matches!(value, MetaValue::Float(v) if *v == 0.0)
                || matches!(value, MetaValue::String(v) if v.trim().is_empty())
            {
                return Err(invalid("Empty required metadata field (STRICT mode)", name));
            }
        }
    }
    let mut meta = PromptMeta::default();
    for name in STANDARD_FIELDS {
        let Some(value) = data.shift_remove(*name) else {
            continue;
        };
        let value = scalar_text(value, name)?;
        match *name {
            "title" => meta.title = value,
            "description" => meta.description = value,
            "version" => meta.version = value,
            "author" => meta.author = value,
            "created" => meta.created = value,
            _ => unreachable!(),
        }
    }
    if let Some(value) = data.shift_remove("flags")
        && !matches!(value, MetaValue::Null)
    {
        for (name, value) in take_table(value, "flags")? {
            identifier(&name, &format!("flags.{name}"))?;
            meta.flags
                .insert(name.clone(), flag_decl(value, &format!("flags.{name}"))?);
        }
    }
    if let Some(value) = data.shift_remove("variables")
        && !matches!(value, MetaValue::Null)
    {
        for (name, value) in take_table(value, "variables")? {
            identifier(&name, &format!("variables.{name}"))?;
            let field = format!("variables.{name}");
            let mut fields = take_table(value, &field)?;
            let description = take_description(&mut fields, &field)?;
            meta.variables.insert(
                name,
                VariableDecl {
                    description,
                    extras: fields,
                },
            );
        }
    }
    meta.extras = data;
    validate(&meta, mode)?;
    Ok(meta)
}

fn scalar_text(value: MetaValue, field: &str) -> Result<Option<String>, Error> {
    Ok(Some(match value {
        MetaValue::Null => return Ok(None),
        MetaValue::String(value) => value,
        MetaValue::Bool(value) => if value { "True" } else { "False" }.to_owned(),
        MetaValue::Integer(value) => value.to_string(),
        MetaValue::Float(value) if value.is_finite() => {
            // Debug uses the shortest round-trip spelling and preserves .0
            // and signed zero. Python also includes an exponent sign and at
            // least two exponent digits.
            let text = format!("{value:?}");
            if let Some((mantissa, exponent)) = text.split_once('e') {
                let negative = exponent.starts_with('-');
                let digits = exponent.trim_start_matches(['+', '-']);
                format!(
                    "{mantissa}e{}{digits:0>2}",
                    if negative { '-' } else { '+' }
                )
            } else {
                text
            }
        }
        MetaValue::Datetime(value) => value.to_string(),
        _ => {
            return Err(invalid(
                "Standard metadata fields must be scalar values",
                field,
            ));
        }
    }))
}
fn take_table(value: MetaValue, field: &str) -> Result<Extras, Error> {
    if let MetaValue::Table(table) = value {
        Ok(table)
    } else {
        Err(schema(
            "E_BAD_SCHEMA_SHAPE",
            "Expected a table/object",
            field,
        ))
    }
}
fn take_description(fields: &mut Extras, field: &str) -> Result<Option<String>, Error> {
    match fields.shift_remove("description") {
        None | Some(MetaValue::Null) => Ok(None),
        Some(MetaValue::String(value)) => Ok(Some(value)),
        Some(_) => Err(schema(
            "E_BAD_SCHEMA_SHAPE",
            "Description must be a string",
            &format!("{field}.description"),
        )),
    }
}
fn flag_decl(value: MetaValue, field: &str) -> Result<FlagDecl, Error> {
    let mut fields = take_table(value, field)?;
    let is_enum = match fields.shift_remove("type") {
        None => false,
        Some(MetaValue::String(value)) if value == "boolean" => false,
        Some(MetaValue::String(value)) if value == "enum" => true,
        _ => {
            return Err(schema(
                "E_INVALID_FLAG_TYPE",
                "Flag type must be \"boolean\" or \"enum\"",
                field,
            ));
        }
    };
    let description = take_description(&mut fields, field)?;
    let kind = if is_enum {
        let Some(MetaValue::Array(values)) = fields.shift_remove("values") else {
            return Err(schema(
                "E_INVALID_FLAG_VALUES",
                "Enum flag requires a non-empty values array",
                &format!("{field}.values"),
            ));
        };
        let values = values
            .into_iter()
            .map(|value| match value {
                MetaValue::String(value) => Ok(value),
                _ => Err(schema(
                    "E_INVALID_FLAG_VALUES",
                    "Enum values must be identifier strings",
                    &format!("{field}.values"),
                )),
            })
            .collect::<Result<Vec<_>, _>>()?;
        FlagKind::Enum(values)
    } else {
        if fields.contains_key("values") {
            return Err(schema(
                "E_INVALID_FLAG_VALUES",
                "Boolean flags must not declare values",
                &format!("{field}.values"),
            ));
        }
        FlagKind::Boolean
    };
    Ok(FlagDecl {
        kind,
        description,
        extras: fields,
    })
}
fn identifier(name: &str, field: &str) -> Result<(), Error> {
    if !is_identifier(name) {
        return Err(schema(
            "E_INVALID_IDENTIFIER",
            format!("Invalid identifier {name:?}; expected [a-zA-Z_][a-zA-Z0-9_]*"),
            field,
        ));
    }
    if is_reserved(name) {
        return Err(schema(
            "E_RESERVED_IDENTIFIER",
            format!("Reserved keyword {name:?} cannot be an identifier"),
            field,
        ));
    }
    Ok(())
}
fn validate_extras(extras: &Extras, reserved: &[&str], field: &str) -> Result<(), Error> {
    for (name, value) in extras {
        let path = child_path(field, name);
        if reserved.contains(&name.as_str()) {
            return Err(schema(
                "E_BAD_SCHEMA_SHAPE",
                "Custom metadata conflicts with a reserved schema field",
                &path,
            ));
        }
        validate_value(value, &path)?;
    }
    Ok(())
}
fn validate_value(value: &MetaValue, field: &str) -> Result<(), Error> {
    match value {
        MetaValue::Float(value) if !value.is_finite() => {
            return Err(invalid("Metadata floats must be finite", field));
        }
        // Datetime's public fields permit invalid dates and component
        // combinations; a parser round-trip checks both.
        MetaValue::Datetime(value)
            if !value
                .to_string()
                .parse::<toml::value::Datetime>()
                .is_ok_and(|parsed| parsed == *value) =>
        {
            return Err(invalid("Invalid TOML datetime", field));
        }
        MetaValue::Array(values) => {
            for (i, value) in values.iter().enumerate() {
                validate_value(value, &format!("{field}[{i}]"))?;
            }
        }
        MetaValue::Table(table) => validate_extras(table, &[], field)?,
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests;

pub(crate) fn validate(meta: &PromptMeta, mode: MetadataMode) -> Result<(), Error> {
    if mode == MetadataMode::Strict {
        for (name, value) in [
            ("title", &meta.title),
            ("description", &meta.description),
            ("version", &meta.version),
        ] {
            match value {
                None => {
                    return Err(invalid(
                        "Missing required metadata field (STRICT mode)",
                        name,
                    ));
                }
                Some(value) if value.trim().is_empty() => {
                    return Err(invalid("Empty required metadata field (STRICT mode)", name));
                }
                _ => {}
            }
        }
    }
    if let Some(created) = &meta.created {
        let valid_shape = created.len() == 10
            && created.as_bytes().iter().enumerate().all(|(i, b)| {
                if matches!(i, 4 | 7) {
                    *b == b'-'
                } else {
                    b.is_ascii_digit()
                }
            });
        if !valid_shape
            || created.starts_with("0000")
            || time::Date::parse(
                created,
                &time::macros::format_description!("[year]-[month]-[day]"),
            )
            .is_err()
        {
            return Err(invalid(
                "created must be a valid calendar date in YYYY-MM-DD form",
                "created",
            ));
        }
    }
    validate_extras(&meta.extras, TOP_RESERVED, "")?;
    for (name, decl) in &meta.flags {
        let field = format!("flags.{name}");
        identifier(name, &field)?;
        if meta.variables.contains_key(name) {
            return Err(schema(
                "E_DUPLICATE_NAME",
                format!("Name {name:?} is declared as both a flag and a variable"),
                name,
            ));
        }
        if let FlagKind::Enum(values) = &decl.kind {
            let values_field = format!("{field}.values");
            if values.is_empty() {
                return Err(schema(
                    "E_INVALID_FLAG_VALUES",
                    "Enum values must not be empty",
                    &values_field,
                ));
            }
            let mut seen = HashSet::new();
            for value in values {
                identifier(value, &values_field)?;
                if !seen.insert(value) {
                    return Err(schema(
                        "E_INVALID_FLAG_VALUES",
                        "Duplicate enum value",
                        &values_field,
                    ));
                }
            }
        }
        validate_extras(&decl.extras, FLAG_RESERVED, &field)?;
    }
    for (name, decl) in &meta.variables {
        let field = format!("variables.{name}");
        identifier(name, &field)?;
        validate_extras(&decl.extras, &["description"], &field)?;
    }
    Ok(())
}

#[cfg(any(feature = "fs", test))]
fn authored_fields(meta: &PromptMeta) -> Extras {
    let mut fields = Extras::new();
    for (name, value) in [
        ("title", &meta.title),
        ("description", &meta.description),
        ("version", &meta.version),
        ("author", &meta.author),
        ("created", &meta.created),
    ] {
        if let Some(value) = value {
            fields.insert(name.to_owned(), MetaValue::String(value.clone()));
        }
    }
    fields.extend(meta.extras.clone());
    if !meta.flags.is_empty() {
        let mut flags = Extras::new();
        for (name, decl) in &meta.flags {
            let mut fields = Extras::new();
            fields.insert(
                "type".to_owned(),
                MetaValue::String(
                    match &decl.kind {
                        FlagKind::Boolean => "boolean",
                        FlagKind::Enum(_) => "enum",
                    }
                    .to_owned(),
                ),
            );
            if let FlagKind::Enum(values) = &decl.kind {
                fields.insert(
                    "values".to_owned(),
                    MetaValue::Array(values.iter().cloned().map(MetaValue::String).collect()),
                );
            }
            if let Some(value) = &decl.description {
                fields.insert("description".to_owned(), MetaValue::String(value.clone()));
            }
            fields.extend(decl.extras.clone());
            flags.insert(name.clone(), MetaValue::Table(fields));
        }
        fields.insert("flags".to_owned(), MetaValue::Table(flags));
    }
    if !meta.variables.is_empty() {
        let mut variables = Extras::new();
        for (name, decl) in &meta.variables {
            let mut fields = Extras::new();
            if let Some(value) = &decl.description {
                fields.insert("description".to_owned(), MetaValue::String(value.clone()));
            }
            fields.extend(decl.extras.clone());
            variables.insert(name.clone(), MetaValue::Table(fields));
        }
        fields.insert("variables".to_owned(), MetaValue::Table(variables));
    }
    fields
}
#[cfg(any(feature = "fs", test))]
fn to_toml(value: MetaValue, field: &str) -> Result<toml::Value, Error> {
    Ok(match value {
        MetaValue::Null => {
            return Err(Error::new(
                ErrorKind::Save,
                "TOML cannot represent null metadata; use YAML",
            )
            .field(field));
        }
        MetaValue::Bool(value) => toml::Value::Boolean(value),
        MetaValue::Integer(value) => toml::Value::Integer(value),
        MetaValue::Float(value) => toml::Value::Float(value),
        MetaValue::String(value) => toml::Value::String(value),
        MetaValue::Datetime(value) => toml::Value::Datetime(value),
        MetaValue::Array(values) => toml::Value::Array(
            values
                .into_iter()
                .enumerate()
                .map(|(i, value)| to_toml(value, &format!("{field}[{i}]")))
                .collect::<Result<_, _>>()?,
        ),
        MetaValue::Table(values) => toml::Value::Table(
            values
                .into_iter()
                .map(|(key, value)| {
                    to_toml(value, &child_path(field, &key)).map(|value| (key, value))
                })
                .collect::<Result<_, _>>()?,
        ),
    })
}
#[cfg(any(feature = "fs", test))]
fn protect_toml_delimiter(header: String) -> Result<String, Error> {
    use toml_parser::lexer::TokenKind;
    use toml_writer::{ToTomlValue, TomlStringBuilder};

    // Prompt and section readers recognize a delimiter before parsing the header.
    // Keep ordinary TOML formatting and quote any multiline string that could end it.
    let contains_delimiter = |text: &str| text.lines().any(|line| line.trim() == "---");
    if !contains_delimiter(&header) {
        return Ok(header);
    }
    let source = toml_parser::Source::new(&header);
    let mut output = String::with_capacity(header.len());
    let mut copied = 0;
    for token in source.lex() {
        if !matches!(
            token.kind(),
            TokenKind::MlBasicString | TokenKind::MlLiteralString
        ) {
            continue;
        }
        let raw = source.get(token).expect("token from the emitted TOML");
        if contains_delimiter(raw.as_str()) {
            let mut decoded = String::new();
            let mut error: Option<toml_parser::ParseError> = None;
            let _ = raw.decode_scalar(&mut decoded, &mut error);
            if let Some(error) = error {
                return Err(Error::new(ErrorKind::Save, error.description()));
            }
            output.push_str(&header[copied..token.span().start()]);
            output.push_str(&TomlStringBuilder::new(&decoded).as_basic().to_toml_value());
            copied = token.span().end();
        }
    }
    output.push_str(&header[copied..]);
    Ok(output)
}

#[cfg(any(feature = "fs", test))]
pub(crate) fn encode(meta: &PromptMeta, format: SaveFormat) -> Result<String, Error> {
    validate(meta, MetadataMode::Allow)?;
    let fields = authored_fields(meta);
    match format {
        SaveFormat::Toml => {
            let header = toml::to_string(&to_toml(MetaValue::Table(fields), "")?)
                .map_err(|e| Error::new(ErrorKind::Save, e.to_string()).caused_by(e))?;
            protect_toml_delimiter(header)
        }
        SaveFormat::Yaml => {
            // Quote embedded newlines so an indented delimiter in a block scalar
            // cannot end the frontmatter during section discovery.
            let mut options = serde_saphyr::SerializerOptions::default();
            options.prefer_block_scalars = false;
            serde_saphyr::to_string_with_options(&fields, options)
                .map_err(|e| Error::new(ErrorKind::Save, e.to_string()).caused_by(e))
        }
    }
}

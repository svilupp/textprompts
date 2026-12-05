use crate::{Error, ErrorKind, LoadOptions, Prompt, PromptMeta, SaveFormat, config, metadata};
use std::{fs, io, path::Path};
fn file_error(path: &Path, e: io::Error) -> Error {
    let kind = match e.kind() {
        io::ErrorKind::NotFound | io::ErrorKind::IsADirectory => ErrorKind::MissingFile,
        io::ErrorKind::InvalidData => ErrorKind::InvalidUtf8,
        _ => ErrorKind::Io,
    };
    Error::new(kind, e.to_string())
        .with_path(Some(path))
        .caused_by(e)
}
impl Prompt {
    /// Load a UTF-8 prompt file with the current default metadata mode.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, Error> {
        Self::from_path_with_options(path, &LoadOptions::default())
    }
    /// Load a UTF-8 prompt file with explicit options.
    pub fn from_path_with_options(
        path: impl AsRef<Path>,
        options: &LoadOptions,
    ) -> Result<Self, Error> {
        let defaults = config::defaults();
        let path = path.as_ref();
        let source = read_source(path)?;
        Self::load(&source, None, Some(path), options, defaults, true)
    }
}
fn read_source(path: &Path) -> Result<String, Error> {
    let stat = fs::metadata(path).map_err(|e| file_error(path, e))?;
    if !stat.is_file() {
        return Err(
            Error::new(ErrorKind::MissingFile, "Expected a regular prompt file")
                .with_path(Some(path)),
        );
    }
    fs::read_to_string(path).map_err(|e| file_error(path, e))
}
/// Compile one selected section using the original file's header and source path.
pub fn load_section(
    path: impl AsRef<Path>,
    anchor_id: &str,
    options: &LoadOptions,
) -> Result<Prompt, Error> {
    let defaults = config::defaults();
    let path = path.as_ref();
    let source = read_source(path)?;
    let selected = crate::parse_sections(&source)
        .get_section_text(anchor_id)
        .ok_or_else(|| {
            Error::new(
                ErrorKind::MissingSection,
                format!("Section {anchor_id:?} was not found"),
            )
            .with_path(Some(path))
        })?;
    Prompt::load(
        &source,
        Some(&selected),
        Some(path),
        options,
        defaults,
        true,
    )
}
/// Text or a compiled prompt accepted by the saver.
pub enum SaveContent<'a> {
    Body(&'a str),
    Prompt(&'a Prompt),
}
impl<'a> From<&'a str> for SaveContent<'a> {
    fn from(s: &'a str) -> Self {
        Self::Body(s)
    }
}
impl<'a> From<&'a Prompt> for SaveContent<'a> {
    fn from(p: &'a Prompt) -> Self {
        Self::Prompt(p)
    }
}
/// Save a prompt with TOML frontmatter.
pub fn save_prompt<'a>(
    path: impl AsRef<Path>,
    content: impl Into<SaveContent<'a>>,
) -> Result<(), Error> {
    save_prompt_as(path, content, SaveFormat::Toml)
}
/// Save a raw body or compiled prompt. Only authored declarations are written.
pub fn save_prompt_as<'a>(
    path: impl AsRef<Path>,
    content: impl Into<SaveContent<'a>>,
    format: SaveFormat,
) -> Result<(), Error> {
    let header_template = PromptMeta {
        title: Some(String::new()),
        description: Some(String::new()),
        version: Some(String::new()),
        ..Default::default()
    };
    let (body, meta) = match content.into() {
        SaveContent::Body(s) => (s, &header_template),
        SaveContent::Prompt(p) => (p.body(), p.authored_meta()),
    };
    let path = path.as_ref();
    let header = metadata::encode(meta, format).map_err(|e| e.with_path(Some(path)))?;
    let content = format!("---\n{}\n---\n\n{}", header.trim_end_matches('\n'), body);
    fs::write(path, content).map_err(|e| file_error(path, e))
}

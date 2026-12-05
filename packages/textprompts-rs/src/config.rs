//! Loader options and process defaults.
use crate::{Error, ErrorKind};
use std::{
    path::PathBuf,
    str::FromStr,
    sync::{LazyLock, RwLock},
};

/// Handling of the optional file header.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum MetadataMode {
    #[default]
    Allow,
    Strict,
    Ignore,
}
impl FromStr for MetadataMode {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Error> {
        match value.to_ascii_lowercase().as_str() {
            "allow" => Ok(Self::Allow),
            "strict" => Ok(Self::Strict),
            "ignore" => Ok(Self::Ignore),
            _ => Err(Error::new(
                ErrorKind::InvalidMetadata,
                format!("Unknown metadata mode {value:?}. Expected allow, strict or ignore"),
            )),
        }
    }
}
/// Select the header parser. Auto tries TOML followed by YAML.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum FrontmatterFormat {
    #[default]
    Auto,
    Toml,
    Yaml,
}
impl FromStr for FrontmatterFormat {
    type Err = Error;
    fn from_str(value: &str) -> Result<Self, Error> {
        match value {
            "auto" => Ok(Self::Auto),
            "toml" => Ok(Self::Toml),
            "yaml" => Ok(Self::Yaml),
            _ => Err(Error::new(
                ErrorKind::InvalidMetadata,
                format!("Unknown frontmatter format {value:?}. Expected auto, toml or yaml"),
            )),
        }
    }
}
/// Options shared by string, path and section loading.
#[derive(Debug, Clone, Default)]
pub struct LoadOptions {
    pub metadata: Option<MetadataMode>,
    pub frontmatter_format: FrontmatterFormat,
    /// Optional diagnostic path and title source for in-memory prompts.
    pub source_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Defaults {
    pub mode: MetadataMode,
    pub warn: bool,
}
static DEFAULTS: LazyLock<RwLock<Defaults>> = LazyLock::new(|| {
    RwLock::new(Defaults {
        mode: std::env::var("TEXTPROMPTS_METADATA_MODE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or_default(),
        warn: true,
    })
});
pub(crate) fn defaults() -> Defaults {
    *DEFAULTS.read().expect("metadata configuration lock")
}
/// Current process-wide default, initially set from TEXTPROMPTS_METADATA_MODE.
pub fn get_metadata() -> MetadataMode {
    defaults().mode
}
/// Set the default for subsequent loads. Per-call options take precedence.
pub fn set_metadata(mode: MetadataMode) {
    DEFAULTS.write().expect("metadata configuration lock").mode = mode;
}
/// Ignore headers for subsequent loads and optionally suppress the file warning.
pub fn skip_metadata(skip_warning: bool) {
    *DEFAULTS.write().expect("metadata configuration lock") = Defaults {
        mode: MetadataMode::Ignore,
        warn: !skip_warning,
    };
}
/// Whether file loaders record an ignored-metadata warning.
pub fn warn_on_ignored_metadata() -> bool {
    defaults().warn
}

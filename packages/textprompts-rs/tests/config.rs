//! A separate integration-test process isolates changes to global loader defaults.
#![cfg(feature = "fs")]
use std::path::{Path, PathBuf};
use textprompts::{
    ErrorKind, LoadOptions, MetadataMode, Prompt, get_metadata, load_section, set_metadata,
};

// Trigger a settings change as the loader accesses its path, with no sleeps or races.
struct ChangeDefaultOnAccess(PathBuf);
impl AsRef<Path> for ChangeDefaultOnAccess {
    fn as_ref(&self) -> &Path {
        set_metadata(MetadataMode::Ignore);
        &self.0
    }
}

#[test]
fn file_and_section_loads_snapshot_defaults_before_accessing_the_path() {
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("settings.txt");
    std::fs::write(&file, "# Header\nhello\n").unwrap();
    for section in [false, true] {
        set_metadata(MetadataMode::Strict);
        let path = ChangeDefaultOnAccess(file.clone());
        let result = if section {
            load_section(path, "header", &LoadOptions::default())
        } else {
            Prompt::from_path(path)
        };
        assert_eq!(result.unwrap_err().kind(), ErrorKind::MissingMetadata);
        assert_eq!(get_metadata(), MetadataMode::Ignore);
        assert!(Prompt::from_path(&file).is_ok());
    }
}

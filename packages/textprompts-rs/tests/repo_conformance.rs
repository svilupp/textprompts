//! Checkout-only harness for the canonical corpora shared by all language ports.
use serde::Deserialize;
use serde_json::Value;
use std::{
    fs,
    path::{Path, PathBuf},
};
use textprompts::{ErrorKind, LoadOptions, Prompt, parse_sections};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
}
fn read(path: &Path) -> Vec<u8> {
    fs::read(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
fn json<T: serde::de::DeserializeOwned>(path: &Path) -> T {
    serde_json::from_slice(&read(path)).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
struct Options {
    metadata: Option<String>,
    frontmatter_format: Option<String>,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ExpectedError {
    code: String,
    category: String,
    message_contains: Option<String>,
}
fn check_fixture(dir: &Path) -> Result<(), String> {
    let options: Options = json(&dir.join("options.json"));
    let options = LoadOptions {
        metadata: options
            .metadata
            .map(|s| s.parse())
            .transpose()
            .map_err(|e| format!("{e}"))?,
        frontmatter_format: options
            .frontmatter_format
            .map(|s| s.parse())
            .transpose()
            .map_err(|e| format!("{e}"))?
            .unwrap_or_default(),
        source_path: None,
    };
    let success = dir.join("expected.txt");
    let error = dir.join("expected-error.json");
    if success.exists() == error.exists() {
        return Err("fixture must define exactly one expected result".into());
    }
    let source = String::from_utf8(read(&dir.join("prompt.txt"))).unwrap();
    let inputs: Value = json(&dir.join("input.json"));
    let actual = Prompt::parse_with_options(&source, &options).and_then(|p| p.format_json(&inputs));
    if success.exists() {
        let actual = actual.map_err(|e| format!("{:?} {e}", e.code()))?;
        let expected = read(&success);
        if expected != actual.as_bytes() {
            return Err(format!(
                "expected {:?}, got {actual:?}",
                String::from_utf8_lossy(&expected)
            ));
        }
    } else {
        let expected: ExpectedError = json(&error);
        let err = actual.err().ok_or("unexpected success")?;
        let category = match expected.category.as_str() {
            "parse" => ErrorKind::Parse,
            "semantic" => ErrorKind::Semantic,
            "frontmatter" => ErrorKind::Frontmatter,
            "format" => ErrorKind::Format,
            other => return Err(format!("unknown fixture category {other:?}")),
        };
        if err.kind() != category
            || err.code() != Some(&expected.code)
            || expected
                .message_contains
                .is_some_and(|s| !err.to_string().contains(&s))
        {
            return Err(format!(
                "expected {category:?} {}, got {:?} {:?}: {err}",
                expected.code,
                err.kind(),
                err.code()
            ));
        }
    }
    Ok(())
}
#[test]
fn conditional_corpus() {
    let mut dirs: Vec<PathBuf> = fs::read_dir(root().join("docs/specs/fixtures"))
        .unwrap()
        .map(|d| d.unwrap().path())
        .filter(|p| p.is_dir())
        .collect();
    dirs.sort();
    assert!(!dirs.is_empty(), "conditional corpus is empty");
    let failures: Vec<_> = dirs
        .iter()
        .filter_map(|d| {
            check_fixture(d)
                .err()
                .map(|e| format!("{}: {e}", d.file_name().unwrap().to_string_lossy()))
        })
        .collect();
    assert!(failures.is_empty(), "\n{}", failures.join("\n"));
    println!("{} conditional fixtures passed", dirs.len());
}
#[derive(Deserialize)]
struct SectionCase {
    name: String,
    document: String,
    expected: Value,
}
#[test]
fn section_corpus() {
    let cases: Vec<SectionCase> = json(&root().join("testdata/sections/cases.json"));
    assert!(!cases.is_empty(), "section corpus is empty");
    for case in &cases {
        assert_eq!(
            serde_json::to_value(parse_sections(&case.document)).unwrap(),
            case.expected,
            "{}",
            case.name
        );
    }
    println!("{} section fixtures passed", cases.len());
}

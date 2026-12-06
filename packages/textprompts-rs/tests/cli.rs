#![cfg(feature = "cli")]
use std::{
    fs,
    process::{Command, Output},
};
use tempfile::tempdir;
fn run(args: &[&str], cwd: &std::path::Path, env: Option<&str>) -> Output {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_textprompts-rs"));
    cmd.current_dir(cwd)
        .args(args)
        .env_remove("TEXTPROMPTS_METADATA_MODE");
    if let Some(mode) = env {
        cmd.env("TEXTPROMPTS_METADATA_MODE", mode);
    }
    cmd.output().unwrap()
}
#[test]
fn installed_interface_keeps_body_json_and_errors_separate() {
    let tmp = tempdir().unwrap();
    let d = tmp.path();
    let text = "---\ntitle: My prompt\nauthor: Ada\n---\n\nHello {name}\n";
    fs::write(d.join("-test.txt"), text).unwrap();
    let raw = run(&["--", "-test.txt"], d, Some("strict"));
    assert!(raw.status.success());
    assert_eq!(raw.stdout, format!("{text}\n").as_bytes());
    assert!(!raw.stderr.is_empty());
    let body = run(&["--metadata", "allow", "--", "-test.txt"], d, None);
    assert!(body.status.success());
    assert_eq!(body.stdout, b"Hello {name}\n\n");
    assert!(body.stderr.is_empty());
    let meta = run(&["--json", "--", "-test.txt"], d, None);
    assert!(meta.status.success());
    let json: serde_json::Value = serde_json::from_slice(&meta.stdout).unwrap();
    assert_eq!(json["title"], "My prompt");
    assert_eq!(json["author"], "Ada");
    assert!(json["version"].is_null());
    assert_eq!(json["flags"], serde_json::json!({}));
    let strict = run(&["--json", "--", "-test.txt"], d, Some("strict"));
    assert_eq!(strict.status.code(), Some(1));
    assert!(strict.stdout.is_empty());
    for args in [
        &["--metadata", "bad", "a"][..],
        &["--frontmatter-format", "bad", "a"],
        &[],
    ] {
        assert_eq!(run(args, d, None).status.code(), Some(2));
    }
    assert!(run(&["--help"], d, None).status.success());
    let missing = run(&["absent.txt"], d, None);
    assert_eq!(missing.status.code(), Some(1));
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8_lossy(&missing.stderr).contains("absent.txt"));
}

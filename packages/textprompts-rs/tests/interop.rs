//! Opt-in checkout test using the actual Python, TypeScript and Rust file APIs.
#![cfg(feature = "fs")]

use serde::Serialize;
use serde_json::{Value, json};
use std::{
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::tempdir;
use textprompts::{ErrorKind, FlagKind, Prompt, SaveFormat, save_prompt_as};

#[derive(Serialize)]
struct Request {
    path: PathBuf,
    save: Option<PathBuf>,
    format: &'static str,
    inputs: Vec<Value>,
    edit_tier: bool,
}

impl Request {
    fn new(path: PathBuf, save: Option<PathBuf>, format: &'static str) -> Self {
        Self {
            path,
            save,
            format,
            inputs: inputs(),
            edit_tier: false,
        }
    }
}

struct Case {
    name: String,
    path: PathBuf,
    format: &'static str,
    declared: bool,
    fallback: bool,
}

fn inputs() -> Vec<Value> {
    vec![
        json!({"person":"Ada", "flags":{"show":true,"tier":"free"}}),
        json!({"person":"Ada", "flags":{"show":true,"tier":"trial"}}),
        json!({"person":"Ada", "flags":{"show":false,"tier":"free"}}),
        json!({"person":"Ada", "flags":{"show":"yes","tier":"free"}}),
        json!({"flags":{"show":false,"tier":"free"}}),
        json!({"person":"Ada"}),
        json!({"person":"Ada", "flags":{"show":true}}),
        json!({"person":"Ada", "flags":{"show":true,"tier":false}}),
    ]
}

fn reference(port: &str, requests: &[Request], scratch: &Path) -> Vec<Value> {
    let krate = Path::new(env!("CARGO_MANIFEST_DIR"));
    let repo = krate.parent().unwrap().parent().unwrap();
    let spec = scratch.join("requests.json");
    fs::write(&spec, serde_json::to_vec(requests).unwrap()).unwrap();
    let mut command = match port {
        "python" => {
            let mut command = Command::new("uv");
            command
                .args(["run", "--frozen", "--project"])
                .arg(repo)
                .arg("python")
                .arg(krate.join("tests/interop/reference.py"));
            command
        }
        "typescript" => {
            let mut command = Command::new("bun");
            command.arg(krate.join("tests/interop/reference.ts"));
            command
        }
        _ => panic!("Unknown reference port {port}"),
    };
    let output = command.current_dir(repo).arg(spec).output().unwrap();
    assert!(
        output.status.success(),
        "{port}: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}

fn view(prompt: &Prompt) -> Value {
    let outcomes: Vec<_> = inputs()
        .iter()
        .map(|inputs| {
            // Each port receives its documented call shape: Rust's JSON API
            // uses a variables envelope; Python/TS take named substitutions.
            let mut variables = inputs.as_object().unwrap().clone();
            let flags = variables.remove("flags");
            let mut envelope = json!({"variables": variables});
            if let Some(flags) = flags {
                envelope["flags"] = flags;
            }
            match prompt.format_json(&envelope) {
                Ok(text) => json!(["ok", text]),
                Err(error) => {
                    assert_eq!(error.kind(), ErrorKind::Format);
                    json!(["error", "format", error.code()])
                }
            }
        })
        .collect();
    json!({"body": prompt.body(), "meta": prompt.meta(), "outcomes": outcomes})
}

fn assert_contract(prompt: &Prompt, case: &Case) {
    let meta = prompt.meta();
    assert_eq!(meta.flags.len(), 3);
    assert_eq!(meta.flags["show"].kind, FlagKind::Boolean);
    assert_eq!(meta.flags["tier"].kind, FlagKind::Enum(vec!["free".into()]));
    assert_eq!(meta.flags["unused"].kind, FlagKind::Boolean);
    for name in ["show", "tier"] {
        assert_eq!(
            prompt.authored_meta().flags.contains_key(name),
            case.declared
        );
    }
    assert!(prompt.authored_meta().flags.contains_key("unused"));
    assert_eq!(meta.variables.len(), 2);
    assert_eq!(
        meta.variables["person"].description.as_deref(),
        Some("Name")
    );
    let trial = if !case.declared && case.fallback {
        json!(["ok", "Hello Ada: other\n"])
    } else {
        json!(["error", "format", "E_INVALID_FLAG_VALUE"])
    };
    assert_eq!(
        view(prompt)["outcomes"],
        json!([
            ["ok", "Hello Ada: free\n"],
            trial,
            ["ok", "Hello Ada: \n"],
            ["error", "format", "E_WRONG_FLAG_TYPE"],
            ["error", "format", "E_MISSING_VARIABLE"],
            ["error", "format", "E_MISSING_FLAGS_OBJECT"],
            ["error", "format", "E_MISSING_FLAG"],
            ["error", "format", "E_WRONG_FLAG_TYPE"],
        ]),
        "{}",
        case.name
    );
}

fn source(declared: bool, fallback: bool, nested: bool) -> String {
    let top = if nested {
        "\"team.name\" = { nested = [1, 'two', true, { \"x.y\" = ['three', 4] }] }\n"
    } else {
        // The TS TOML writer supports homogeneous arrays and scalars. Its
        // unsupported nested-object writes are pinned separately below.
        "\"team.name\" = [1, 2]\n"
    };
    let audit = if nested {
        "audit = { active = true, values = [1, 'two', { \"a.b\" = false }] }\n"
    } else {
        ""
    };
    let flags = if declared {
        format!(
            "[flags.show]\ntype='boolean'\ndescription='Show'\nowner='ui'\n[flags.tier]\ntype='enum'\nvalues=['free']\ndescription='Plan'\nteam='support'\n{audit}"
        )
    } else {
        String::new()
    };
    let context = if nested {
        "context = { labels = ['name', 2], \"x.y\" = { ok = true } }\n"
    } else {
        ""
    };
    let other = if fallback { "{else}other" } else { "" };
    format!(
        "---\ntitle='Example'\nversion='1'\ndescription=\"First\\n---\\nLast\"\nauthor='Ada'\ncreated='2025-01-01'\n{top}\"release channel\"='canary'\nenabled=true\nbudget=1.25\n{flags}[flags.unused]\ndescription='Unused flag'\nowner='ops'\n[variables.person]\ndescription='Name'\nowner='docs'\n{context}[variables.unused_var]\ndescription='Unused variable'\nsample=['x','y']\n---\n\nHello {{person}}: {{if show}}{{switch tier}}{{case free}}free{other}{{end}}{{end}}\n"
    )
}

fn save_format(format: &str) -> SaveFormat {
    match format {
        "toml" => SaveFormat::Toml,
        "yaml" => SaveFormat::Yaml,
        _ => unreachable!(),
    }
}

fn roundtrip(
    writer: &str,
    cases: &[Case],
    dir: &Path,
    verification: &mut Vec<Request>,
    expected: &mut Vec<Value>,
) -> usize {
    let writes: Vec<_> = cases
        .iter()
        .map(|case| {
            Request::new(
                case.path.clone(),
                Some(dir.join(format!("{writer}-{}.txt", case.name))),
                case.format,
            )
        })
        .collect();
    let responses = reference(writer, &writes, dir);
    assert_eq!(responses.len(), cases.len());
    for ((case, request), response) in cases.iter().zip(&writes).zip(responses) {
        let original = Prompt::from_path(&case.path).unwrap();
        assert_contract(&original, case);
        let before = view(&original);
        assert_eq!(response["view"], before, "{writer} source {}", case.name);
        assert_eq!(
            response["save"],
            json!({"ok":true}),
            "{writer} saving {}: {response}",
            case.name
        );
        let reopened = Prompt::from_path(request.save.as_ref().unwrap()).unwrap();
        assert_contract(&reopened, case);
        assert_eq!(view(&reopened), before, "{writer} -> Rust {}", case.name);
        let path = dir.join(format!("rust-{writer}-{}.txt", case.name));
        save_prompt_as(&path, &reopened, save_format(case.format)).unwrap();
        verification.push(Request::new(path, None, case.format));
        expected.push(before);
    }
    cases.len()
}

fn edited_inferred_roundtrip(
    dir: &Path,
    verification: &mut Vec<Request>,
    expected: &mut Vec<Value>,
) -> usize {
    let path = dir.join("before-inferred-edit.txt");
    let original = source(false, true, false);
    fs::write(&path, &original).unwrap();
    let authored_source = original.replace(
        "[flags.unused]",
        "[flags.tier]\ntype='enum'\nvalues=['free']\ndescription='Edited plan'\nreview='explicitly authored'\n[flags.unused]",
    );
    let authored: Prompt = authored_source.parse().unwrap();
    let authored_view = view(&authored);
    assert_eq!(
        authored_view["outcomes"][1],
        json!(["error", "format", "E_INVALID_FLAG_VALUE"])
    );

    for writer in ["python", "typescript"] {
        let writes: Vec<_> = ["toml", "yaml"]
            .into_iter()
            .map(|format| {
                let mut request = Request::new(
                    path.clone(),
                    Some(dir.join(format!("{writer}-edited-{format}.txt"))),
                    format,
                );
                request.edit_tier = true;
                request
            })
            .collect();
        let responses = reference(writer, &writes, dir);
        assert_eq!(responses.len(), writes.len());
        for (request, response) in writes.iter().zip(responses) {
            assert_eq!(response["save"], json!({"ok":true}), "{writer}: {response}");
            assert_eq!(response["view"]["meta"], authored_view["meta"]);
            // Editing the introspection record does not rewrite the compiled
            // validation snapshot. Saving and reopening makes it authored.
            assert_eq!(
                response["view"]["outcomes"][1],
                json!(["ok", "Hello Ada: other\n"])
            );
            assert_eq!(
                response["reopened"], authored_view,
                "{writer} edited reopen"
            );
            let reopened = Prompt::from_path(request.save.as_ref().unwrap()).unwrap();
            assert_eq!(view(&reopened), authored_view, "{writer} edit -> Rust");
            assert!(reopened.authored_meta().flags.contains_key("tier"));
            assert!(!reopened.authored_meta().flags.contains_key("show"));
            let path = dir.join(format!("rust-{writer}-edited-{}.txt", request.format));
            save_prompt_as(&path, &reopened, save_format(request.format)).unwrap();
            verification.push(Request::new(path, None, request.format));
            expected.push(authored_view.clone());
        }
    }
    4
}

#[test]
#[ignore = "requires uv, Bun and the TypeScript package dependencies"]
fn reference_writers_and_readers_preserve_metadata_and_rendering() {
    let temp = tempdir().unwrap();
    let dir = temp.path();
    let mut portable = Vec::new();
    for declared in [false, true] {
        for fallback in [false, true] {
            let path = dir.join(format!("portable-{declared}-{fallback}.txt"));
            fs::write(&path, source(declared, fallback, false)).unwrap();
            for format in ["toml", "yaml"] {
                portable.push(Case {
                    name: format!("portable-{declared}-{fallback}-{format}"),
                    path: path.clone(),
                    format,
                    declared,
                    fallback,
                });
            }
        }
    }
    let rich_path = dir.join("nested-mixed.txt");
    fs::write(&rich_path, source(true, true, true)).unwrap();
    let nested: Vec<_> = ["toml", "yaml"]
        .into_iter()
        .map(|format| Case {
            name: format!("nested-{format}"),
            path: rich_path.clone(),
            format,
            declared: true,
            fallback: true,
        })
        .collect();
    let mut verification = Vec::new();
    let mut expected = Vec::new();
    let mut reference_writes = 0;
    for writer in ["python", "typescript"] {
        reference_writes += roundtrip(writer, &portable, dir, &mut verification, &mut expected);
    }
    reference_writes += roundtrip("python", &nested, dir, &mut verification, &mut expected);
    // YAML is a supported TS output for these nested and heterogeneous values.
    reference_writes += roundtrip(
        "typescript",
        &nested[1..],
        dir,
        &mut verification,
        &mut expected,
    );
    reference_writes += edited_inferred_roundtrip(dir, &mut verification, &mut expected);

    let rich = Prompt::from_path(&rich_path).unwrap();
    let rich_view = view(&rich);
    assert_eq!(
        rich_view["meta"]["extras"]["team.name"]["nested"],
        json!([1,"two",true,{"x.y":["three",4]}])
    );
    assert_eq!(
        rich_view["meta"]["flags"]["tier"]["extras"]["audit"]["values"],
        json!([1,"two",{"a.b":false}])
    );
    for case in &nested {
        let path = dir.join(format!("rust-direct-{}.txt", case.name));
        save_prompt_as(&path, &rich, save_format(case.format)).unwrap();
        assert_contract(&Prompt::from_path(&path).unwrap(), case);
        verification.push(Request::new(path, None, case.format));
        expected.push(rich_view.clone());
    }

    for reader in ["python", "typescript"] {
        let responses = reference(reader, &verification, dir);
        assert_eq!(responses.len(), expected.len());
        for ((response, expected), request) in responses.iter().zip(&expected).zip(&verification) {
            assert_eq!(
                &response["view"],
                expected,
                "Rust -> {reader} {}",
                request.path.display()
            );
            assert_eq!(response["save"], Value::Null);
        }
    }

    // Keep the real reference limitation visible instead of filtering the
    // failing value or altering the TypeScript package to make the test pass.
    let unsupported_path = dir.join("typescript-unsupported-toml.txt");
    let response = reference(
        "typescript",
        &[Request::new(
            rich_path,
            Some(unsupported_path.clone()),
            "toml",
        )],
        dir,
    )
    .remove(0);
    assert_eq!(response["view"], rich_view);
    assert_eq!(response["save"]["ok"], false);
    assert_eq!(response["save"]["name"], "TextPromptsError");
    assert!(
        response["save"]["message"].as_str().unwrap().contains(
            "Cannot serialize top-level extras key 'team.name' to TOML: unsupported value"
        )
    );
    assert!(!unsupported_path.exists());
    println!(
        "{reference_writes} reference-written files read and saved by Rust; {} Rust-written files reopened by both reference APIs ({} final file reads, 8 formatting probes each)",
        verification.len(),
        verification.len() * 2
    );
    println!(
        "Observed expected TypeScript nested/mixed TOML write rejection; YAML writes and TOML/YAML reads preserved the complete metadata"
    );
    println!(
        "Four Python/TypeScript edited inferred declarations became authored after save/reopen, including in Rust"
    );
}

use serde_json::json;
use std::{path::PathBuf, sync::Arc};
use textprompts::{
    ErrorKind, FlagDecl, FlagKind, Inputs, LoadOptions, MetadataMode, Prompt, PromptMeta,
};

#[test]
fn validate_all_branches_and_retry_the_same_prompt() {
    let prompt: Prompt = "A{if show} {name}{else} off{end}!".parse().unwrap();
    assert_eq!(
        prompt
            .format(&Inputs::new().flag("show", false))
            .unwrap_err()
            .code(),
        Some("E_MISSING_VARIABLE")
    );
    assert_eq!(
        prompt
            .format(&Inputs::new().flag("show", false).var("name", "Ada"))
            .unwrap(),
        "A off!"
    );
    assert_eq!(
        prompt
            .format(&Inputs::new().flag("show", true).var("name", "{end}\r\n"))
            .unwrap(),
        "A {end}\r\n!"
    );
    for (args, code) in [
        (json!({}), "E_MISSING_FLAGS_OBJECT"),
        (json!({"flags":{}}), "E_MISSING_FLAG"),
        (json!({"flags":"oops"}), "E_BAD_FLAGS_TYPE"),
        (json!({"flags":{"show":"true"}}), "E_WRONG_FLAG_TYPE"),
        (json!({"flags":{"end":false}}), "E_RESERVED_KEY"),
    ] {
        assert_eq!(prompt.format_json(&args).unwrap_err().code(), Some(code));
    }
}

#[test]
fn declared_enum_exhaustiveness_is_checked_for_each_occurrence() {
    let mut meta = PromptMeta::default();
    meta.flags.insert(
        "tier".into(),
        FlagDecl::new(FlagKind::Enum(vec!["free".into(), "pro".into()])),
    );
    let first = "{switch tier}{case free}a{end}";
    let second = "{switch tier}{case pro}b{else}c{end}";
    let source = format!("{first}|{second}");
    assert_eq!(
        Prompt::from_parts(&source, meta).unwrap_err().code(),
        Some("E_NON_EXHAUSTIVE_SWITCH")
    );
    let inferred: Prompt = source.parse().unwrap();
    assert_eq!(
        inferred
            .format(&Inputs::new().flag("tier", "enterprise"))
            .unwrap_err()
            .code(),
        Some("E_INVALID_FLAG_VALUE")
    );
}

#[test]
fn implicit_switches_match_independent_occurrence_evaluation() {
    let shapes: Vec<_> = [&["free"][..], &["pro"][..], &["free", "pro"][..]]
        .into_iter()
        .flat_map(|cases| [false, true].map(move |fallback| (cases, fallback)))
        .collect();
    let source = |(cases, fallback): (&[&str], bool)| {
        let branches: String = cases
            .iter()
            .map(|case| format!("{{case {case}}}{case}"))
            .collect();
        let otherwise = if fallback { "{else}OTHER" } else { "" };
        format!("{{switch tier}}{branches}{otherwise}{{end}}")
    };
    let mut failures = Vec::new();
    for &left in &shapes {
        for &right in &shapes {
            let prompt: Prompt = format!("{}|{}", source(left), source(right))
                .parse()
                .unwrap();
            for value in ["free", "pro", "trial"] {
                let uses = [left, right];
                let acceptable = uses
                    .iter()
                    .all(|(cases, fallback)| cases.contains(&value) || *fallback);
                let expected = if acceptable {
                    Ok(uses
                        .iter()
                        .map(|(cases, _)| {
                            if cases.contains(&value) {
                                value
                            } else {
                                "OTHER"
                            }
                        })
                        .collect::<Vec<_>>()
                        .join("|"))
                } else {
                    Err(Some("E_INVALID_FLAG_VALUE".to_owned()))
                };
                let actual = prompt
                    .format_json(&json!({"flags": {"tier": value}}))
                    .map_err(|error| error.code().map(str::to_owned));
                if actual != expected {
                    failures.push(format!(
                        "{left:?} {right:?} {value}: {actual:?} != {expected:?}"
                    ));
                }
            }
        }
    }
    assert!(
        failures.is_empty(),
        "{} of 108 combinations differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}

#[test]
fn inactive_implicit_switch_still_requires_a_matching_case() {
    let prompt: Prompt = concat!(
        "{if active}{switch tier}{case pro}PRO{end}{end}|",
        "{switch tier}{case free}FREE{else}OTHER{end}",
    )
    .parse()
    .unwrap();
    assert_eq!(
        prompt
            .format(&Inputs::new().flag("active", false).flag("tier", "free"))
            .unwrap_err()
            .code(),
        Some("E_INVALID_FLAG_VALUE")
    );
}

#[test]
fn programmatic_declarations_and_body_share_one_validation_path() {
    let mut meta = PromptMeta::default();
    meta.flags
        .insert("same".into(), FlagDecl::new(FlagKind::Boolean));
    assert_eq!(
        Prompt::from_parts("{same}", meta).unwrap_err().code(),
        Some("E_FLAG_AND_VARIABLE_COLLISION")
    );
    let p: Prompt = "{self}: {if constructor}x{end}".parse().unwrap();
    assert_eq!(
        p.format(&Inputs::new().var("self", "Ada").flag("constructor", true))
            .unwrap(),
        "Ada: x"
    );
}

#[test]
fn inferred_cases_follow_depth_first_source_order() {
    let p: Prompt = "{switch x}{case a}{switch x}{case nested}n{end}{case b}b{end}"
        .parse()
        .unwrap();
    assert_eq!(
        p.meta().flags["x"].kind,
        FlagKind::Enum(vec!["a".into(), "nested".into(), "b".into()])
    );
}

#[test]
fn malformed_variables_still_follow_format_error_precedence() {
    let p: Prompt = "{if show}{name}{end}".parse().unwrap();
    for (args, expected) in [
        (json!({"variables":42}), "E_MISSING_FLAGS_OBJECT"),
        (
            json!({"variables":[],"flags":{"show":true}}),
            "E_MISSING_VARIABLE",
        ),
        (
            json!({"variables":false,"flags":{"end":true}}),
            "E_RESERVED_KEY",
        ),
    ] {
        assert_eq!(p.format_json(&args).unwrap_err().code(), Some(expected));
    }
}

#[test]
fn source_preparation_uses_the_same_whitespace_as_the_template_parser() {
    let with_bom = "  first\n\u{feff}\n  last".parse::<Prompt>().unwrap();
    assert_eq!(with_bom.body(), "first\n\nlast");
    let next_line = "  first\n\u{85}\n  last";
    assert_eq!(next_line.parse::<Prompt>().unwrap().body(), next_line);
    assert_eq!("\u{85}".parse::<Prompt>().unwrap().body(), "\u{85}");
    assert_eq!(
        " \t\n".parse::<Prompt>().unwrap_err().code(),
        Some("E_EMPTY_PROMPT")
    );
}

#[test]
fn body_preparation_preserves_boundaries_and_optional_source_path() {
    let opts = LoadOptions {
        source_path: Some(PathBuf::from("templates/chat.txt")),
        ..Default::default()
    };
    let inner_bom =
        Prompt::parse_with_options("---\ntitle='T'\n---\n\n\u{feff}  Hi", &opts).unwrap();
    assert_eq!(inner_bom.body(), "Hi");
    assert_eq!(
        inner_bom.format_json(&json!(null)).unwrap_err().path(),
        opts.source_path.as_deref()
    );
    let p = Prompt::parse_with_options(
        "\u{feff}---\r\ntitle=\"T\"\r---\r\n\r\n\r\n  {name}\r\n    next\r\n",
        &opts,
    )
    .unwrap();
    assert_eq!(p.body(), "\n{name}\n  next\n");
    assert_eq!(p.path(), opts.source_path.as_deref());
    assert_eq!(p.meta().title.as_deref(), Some("T"));
    assert_eq!(
        Prompt::parse_with_options("----\nraw", &opts)
            .unwrap()
            .body(),
        "----\nraw"
    );
    let e = Prompt::parse_with_options("{end}", &opts).unwrap_err();
    assert_eq!(e.path(), opts.source_path.as_deref());
    assert_eq!(e.kind(), ErrorKind::Parse);
    let strict = LoadOptions {
        metadata: Some(MetadataMode::Strict),
        ..Default::default()
    };
    assert_eq!(
        Prompt::parse_with_options("raw", &strict)
            .unwrap_err()
            .kind(),
        ErrorKind::MissingMetadata
    );
}

#[test]
fn inputs_are_isolated_between_threads() {
    fn send_sync<T: Send + Sync>() {}
    send_sync::<Prompt>();
    let p = Arc::new("Hello {name}".parse::<Prompt>().unwrap());
    std::thread::scope(|scope| {
        let threads: Vec<_> = ["Ada", "Bob"]
            .into_iter()
            .map(|name| {
                let p = Arc::clone(&p);
                scope.spawn(move || p.format(&Inputs::new().var("name", name)).unwrap())
            })
            .collect();
        let output: Vec<_> = threads.into_iter().map(|t| t.join().unwrap()).collect();
        assert_eq!(output, ["Hello Ada", "Hello Bob"]);
    });
}

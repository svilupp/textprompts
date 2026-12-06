#![cfg(feature = "fs")]
use std::fs;
use tempfile::tempdir;
use textprompts::{
    ErrorKind, Inputs, LoadOptions, MetaValue, MetadataMode, Prompt, SaveFormat, load_section,
    save_prompt, save_prompt_as,
};

#[test]
fn multiline_metadata_cannot_end_frontmatter_when_saving() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("sections.txt");
    // Exercise TOML's multiline basic and literal quoting choices and nested strings.
    for value in [
        "first\n---\n# Hidden\nlast",
        "quote \" and slash \\\n  --- \t\n# Hidden\nlast",
        "---\n# Hidden\nlast",
    ] {
        let mut meta = textprompts::PromptMeta {
            title: Some("Doc".into()),
            description: Some(value.into()),
            ..Default::default()
        };
        meta.extras.insert(
            "notes".into(),
            MetaValue::Array(vec![MetaValue::String(value.into())]),
        );
        let prompt = Prompt::from_parts("# Real\nHello", meta).unwrap();
        for format in [SaveFormat::Toml, SaveFormat::Yaml] {
            save_prompt_as(&path, &prompt, format).unwrap();
            let loaded = Prompt::from_path(&path).unwrap();
            assert_eq!(loaded.authored_meta(), prompt.authored_meta(), "{format:?}");
            assert_eq!(loaded.body(), prompt.body());
            let saved = fs::read_to_string(&path).unwrap();
            let sections = textprompts::parse_sections(&saved);
            assert!(!sections.anchors().contains_key("hidden"));
            assert_eq!(sections.get_section_text("real").as_deref(), Some("Hello"));
        }
    }
}

#[test]
fn saving_preserves_the_authored_enum_contract() {
    let tmp = tempdir().unwrap();
    for declared in [false, true] {
        for fallback in [false, true] {
            let header = if declared {
                "---\n[flags.tier]\ntype='enum'\nvalues=['free']\ndescription='Plan'\nowner='A'\n[variables.person]\ndescription='Name'\n---\n"
            } else {
                ""
            };
            let body = format!(
                "{{switch tier}}{{case free}}free{}{{end}}",
                if fallback { "{else}other" } else { "" }
            );
            let original: Prompt = format!("{header}{body}").parse().unwrap();
            for fmt in [SaveFormat::Toml, SaveFormat::Yaml] {
                let path = tmp.path().join("saved.txt");
                save_prompt_as(&path, &original, fmt).unwrap();
                let reopened = Prompt::from_path(&path).unwrap();
                assert_eq!(reopened.body(), body);
                assert_eq!(
                    reopened.authored_meta().flags.contains_key("tier"),
                    declared
                );
                assert_eq!(reopened.meta().flags, original.meta().flags);
                assert_eq!(reopened.meta().variables, original.meta().variables);
                for input in ["free", "trial"] {
                    let inputs = Inputs::new().flag("tier", input);
                    let expected = if input == "free" {
                        Ok("free".into())
                    } else if !declared && fallback {
                        Ok("other".into())
                    } else {
                        Err(Some("E_INVALID_FLAG_VALUE"))
                    };
                    for prompt in [&original, &reopened] {
                        assert_eq!(prompt.format(&inputs).map_err(|e| e.code()), expected);
                    }
                }
            }
        }
    }
}

#[test]
fn protect_destination_on_unrepresentable_metadata_and_retry() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("saved.txt");
    fs::write(&path, b"previous").unwrap();
    let prompt: Prompt = "---\nsettings: {field: null}\n---\ncontent"
        .parse()
        .unwrap();
    assert_eq!(
        save_prompt(&path, &prompt).unwrap_err().kind(),
        ErrorKind::Save
    );
    assert_eq!(fs::read(&path).unwrap(), b"previous");
    save_prompt_as(&path, &prompt, SaveFormat::Yaml).unwrap();
    assert_eq!(
        Prompt::from_path(&path).unwrap().meta().extras,
        prompt.meta().extras
    );
}

#[test]
fn raw_saves_provide_an_editable_header_and_preserve_body_bytes() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("template.txt");
    let body = "  first\r\n  second\n";
    for format in [SaveFormat::Toml, SaveFormat::Yaml] {
        save_prompt_as(&path, body, format).unwrap();
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.ends_with(format!("\n\n{body}").as_bytes()));
        let prompt = Prompt::from_path(&path).unwrap();
        let meta = prompt.authored_meta();
        assert_eq!(meta.title.as_deref(), Some(""));
        assert_eq!(meta.description.as_deref(), Some(""));
        assert_eq!(meta.version.as_deref(), Some(""));
        assert!(meta.flags.is_empty() && meta.variables.is_empty());
    }
}

#[test]
fn literal_keys_and_integers_round_trip_both_formats() {
    let source = "---\n\"team.name\" = 9223372036854775807\n[flags.on]\ntype='boolean'\n\"a.b\" = [1,2]\n[variables.sample]\n\"ab.cd\" = { \"x.y\" = true }\n---\n{if on}{sample}{end}";
    let p: Prompt = source.parse().unwrap();
    let tmp = tempdir().unwrap();
    let f = tmp.path().join("p.txt");
    for fmt in [SaveFormat::Toml, SaveFormat::Yaml] {
        save_prompt_as(&f, &p, fmt).unwrap();
        let q = Prompt::from_path(&f).unwrap();
        assert_eq!(q.meta().extras["team.name"], MetaValue::Integer(i64::MAX));
        assert_eq!(q.meta().flags, p.meta().flags);
        assert_eq!(q.meta().variables, p.meta().variables);
    }
}

#[test]
fn section_inherits_outer_header_and_compiles_only_selected_text() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("outer.txt");
    let strict = LoadOptions {
        metadata: Some(MetadataMode::Strict),
        ..Default::default()
    };
    let ignore = LoadOptions {
        metadata: Some(MetadataMode::Ignore),
        ..Default::default()
    };
    let header = "---\ntitle='Outer'\ndescription='Document'\nversion='1'\n[flags.tier]\ntype='enum'\nvalues=['free']\ndescription='Plan'\n---\n";
    let body = "<note id='my-choice'>\n  Hello {name}, {switch tier}{case free}FREE{else}OTHER{end}\n</note>\n<note id='broken'>Bad {if other}</note>";
    fs::write(&path, format!("{header}{body}")).unwrap();
    assert!(Prompt::from_path(&path).is_err());
    let q = load_section(&path, "my_choice", &strict).unwrap();
    assert_eq!(q.meta().title.as_deref(), Some("Outer"));
    let input = Inputs::new().var("name", "Ada").flag("tier", "trial");
    assert_eq!(
        q.format(&input).unwrap_err().code(),
        Some("E_INVALID_FLAG_VALUE")
    );
    let ignored = load_section(&path, "my-choice", &ignore).unwrap();
    assert_eq!(ignored.meta().title.as_deref(), Some("outer"));
    assert_eq!(ignored.format(&input).unwrap(), "Hello Ada, OTHER");
    assert_eq!(
        load_section(&path, "absent", &strict).unwrap_err().kind(),
        ErrorKind::MissingSection
    );
    let literal = "---\ntitle='Inner'\n---\nHello {name}";
    fs::write(&path, format!("<note>\n{literal}\n</note>")).unwrap();
    assert_eq!(
        load_section(&path, "note", &strict).unwrap_err().kind(),
        ErrorKind::MissingMetadata
    );
    assert_eq!(
        load_section(&path, "note", &LoadOptions::default())
            .unwrap()
            .body(),
        literal
    );
}

#[test]
fn file_errors_retain_the_path() {
    let tmp = tempdir().unwrap();
    let path = tmp.path().join("bad.txt");
    assert_eq!(
        Prompt::from_path(&path).unwrap_err().kind(),
        ErrorKind::MissingFile
    );
    assert_eq!(
        Prompt::from_path(tmp.path()).unwrap_err().kind(),
        ErrorKind::MissingFile
    );
    fs::write(&path, [0xff]).unwrap();
    let e = Prompt::from_path(&path).unwrap_err();
    assert_eq!(e.kind(), ErrorKind::InvalidUtf8);
    assert_eq!(e.path(), Some(path.as_path()));
}

#[test]
fn explicitly_editing_or_copying_an_inferred_record_authors_only_that_record() {
    let src: Prompt = "{switch tier}{case free}free{else}other{end}{if show} visible{end}"
        .parse()
        .unwrap();
    let mut meta = src.authored_meta().clone();
    let mut tier = src.meta().flags["tier"].clone();
    tier.description = Some("Plan".into());
    meta.flags.insert("tier".into(), tier);
    meta.flags
        .insert("copy".into(), src.meta().flags["show"].clone());
    let edited = Prompt::from_parts(src.body(), meta).unwrap();
    let temp = tempdir().unwrap();
    let target = temp.path().join("edited.txt");
    let trial = Inputs::new().flag("tier", "trial").flag("show", false);
    assert_eq!(src.format(&trial).unwrap(), "other");
    for fmt in [SaveFormat::Toml, SaveFormat::Yaml] {
        save_prompt_as(&target, &edited, fmt).unwrap();
        let reopened = Prompt::from_path(&target).unwrap();
        assert_eq!(reopened.authored_meta().flags, edited.authored_meta().flags);
        assert!(reopened.meta().flags.contains_key("show"));
        assert!(!reopened.authored_meta().flags.contains_key("show"));
        assert_eq!(
            reopened.format(&trial).unwrap_err().code(),
            Some("E_INVALID_FLAG_VALUE")
        );
    }
}

#[test]
fn ignored_metadata_requires_a_complete_header() {
    let dir = tempdir().unwrap();
    let path = dir.path().join("prompt.txt");
    let options = LoadOptions {
        metadata: Some(MetadataMode::Ignore),
        ..Default::default()
    };
    for (source, detected) in [
        ("--- heading\nordinary prose\n---\nbody", false),
        ("---\nordinary prose ---\nbody", false),
        ("plain prose\n---\nbody", false),
        ("---\r\ntitle = \"Example\"\r\n---\r\nbody", true),
        ("---\ntitle = \"Example\"\n---\nbody", true),
    ] {
        fs::write(&path, source).unwrap();
        let prompt = Prompt::from_path_with_options(&path, &options).unwrap();
        assert_eq!(prompt.ignored_metadata(), detected, "{source:?}");
        assert_eq!(prompt.body(), source.replace("\r\n", "\n"));
    }
}

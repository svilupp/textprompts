use super::*;

fn yaml(source: &str) -> PromptMeta {
    decode(Some(source), FrontmatterFormat::Yaml, MetadataMode::Allow).unwrap()
}

#[test]
fn metadata_structural_round_trip_both_formats_and_literal_keys() {
    let meta = yaml(
        r#"
title: Demo
description: Test
version: '1'
author: Jane
created: 2024-02-29
'literal.key':
  '': empty key
  'quote"slash\\': [true, 3.5, -0.0, [1, 2], {"a.b": {"on": yes}}]
  tables: [{"first.key": 1}, {"second.key": [2, 3]}]
flags:
  on:
    description: Enabled
    owner: '@team'
    'literal.key': {"off": false}
  tier:
    type: enum
    values: [free, premium]
    description: Tier
    'nested.key': [{"flags": {"description": 9}}]
variables:
  yes:
    description: Name
    'literal.key': {"type": ["one", true]}
  no: {}
"#,
    );
    for output in [SaveFormat::Toml, SaveFormat::Yaml] {
        let encoded = encode(&meta, output).unwrap();
        let format = match output {
            SaveFormat::Toml => FrontmatterFormat::Toml,
            SaveFormat::Yaml => FrontmatterFormat::Yaml,
        };
        let restored = decode(Some(&encoded), format, MetadataMode::Allow).unwrap();
        assert_eq!(restored, meta, "{encoded}");
        if output == SaveFormat::Toml {
            let tree: toml::Table = toml::from_str(&encoded).unwrap();
            assert!(tree.contains_key("literal.key"));
            assert!(!tree.contains_key("literal"));
            assert!(tree["literal.key"].as_table().unwrap().contains_key(""));
            assert!(
                tree["flags"]["on"]
                    .as_table()
                    .unwrap()
                    .contains_key("literal.key")
            );
            assert!(
                tree["variables"]["yes"]
                    .as_table()
                    .unwrap()
                    .contains_key("literal.key")
            );
            assert!(tree["variables"]["no"].as_table().unwrap().is_empty());
        }
    }
}

#[test]
fn metadata_signed_i64_exact_through_both_codecs_and_json() {
    let numbers = [
        0,
        12345,
        9007199254740991,
        9007199254740993,
        -9007199254740993,
        i64::MIN,
        i64::MAX,
    ];
    for source_format in [FrontmatterFormat::Toml, FrontmatterFormat::Yaml] {
        let sep = if source_format == FrontmatterFormat::Toml {
            " = "
        } else {
            ": "
        };
        let items = numbers
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>()
            .join(", ");
        let source = format!("items{sep}[{items}]\n");
        let mut meta = decode(Some(&source), source_format, MetadataMode::Allow).unwrap();
        let expected = MetaValue::Array(numbers.iter().copied().map(MetaValue::Integer).collect());
        assert_eq!(meta.extras["items"], expected);
        let mut flag = FlagDecl::new(FlagKind::Boolean);
        flag.extras
            .insert("large".into(), MetaValue::Integer(i64::MAX));
        meta.flags.insert("enabled".into(), flag);
        let mut variable = VariableDecl::default();
        variable
            .extras
            .insert("large".into(), MetaValue::Integer(i64::MIN));
        meta.variables.insert("name".into(), variable);
        for output in [SaveFormat::Toml, SaveFormat::Yaml] {
            let encoded = encode(&meta, output).unwrap();
            let restored =
                decode(Some(&encoded), FrontmatterFormat::Auto, MetadataMode::Allow).unwrap();
            assert_eq!(meta, restored);
        }
        let json = serde_json::to_string(&meta).unwrap();
        for value in numbers {
            assert!(json.contains(&value.to_string()), "{json}");
        }
    }
}

#[test]
fn metadata_yaml_boolean_like_names_and_keys_are_strings() {
    for name in ["on", "off", "yes", "no", "ON", "Off"] {
        for key in [name.to_owned(), format!("\"{name}\"")] {
            let source = format!(
                "flags:\n  {key}: {{type: boolean}}\nsettings: {{{key}: true, disabled: false}}\n"
            );
            let meta = yaml(&source);
            assert!(meta.flags.contains_key(name));
            let MetaValue::Table(settings) = &meta.extras["settings"] else {
                panic!()
            };
            assert_eq!(settings[name], MetaValue::Bool(true));
            assert_eq!(settings["disabled"], MetaValue::Bool(false));
            let saved = encode(&meta, SaveFormat::Yaml).unwrap();
            assert_eq!(yaml(&saved), meta);
        }
    }
}

#[test]
fn metadata_schema_errors_have_stable_codes_and_paths() {
    for (source, code, field) in [
        ("flags: []", "E_BAD_SCHEMA_SHAPE", "flags"),
        ("variables: x", "E_BAD_SCHEMA_SHAPE", "variables"),
        ("flags: {x: false}", "E_BAD_SCHEMA_SHAPE", "flags.x"),
        ("variables: {x: []}", "E_BAD_SCHEMA_SHAPE", "variables.x"),
        (
            "flags: {bad-name: {}}",
            "E_INVALID_IDENTIFIER",
            "flags.bad-name",
        ),
        (
            "variables: {end: {}}",
            "E_RESERVED_IDENTIFIER",
            "variables.end",
        ),
        (
            "flags: {x: {type: string}}",
            "E_INVALID_FLAG_TYPE",
            "flags.x",
        ),
        ("flags: {x: {type: null}}", "E_INVALID_FLAG_TYPE", "flags.x"),
        (
            "flags: {x: {values: null}}",
            "E_INVALID_FLAG_VALUES",
            "flags.x.values",
        ),
        (
            "flags: {x: {type: enum}}",
            "E_INVALID_FLAG_VALUES",
            "flags.x.values",
        ),
        (
            "flags: {x: {type: enum, values: []}}",
            "E_INVALID_FLAG_VALUES",
            "flags.x.values",
        ),
        (
            "flags: {x: {type: enum, values: [a, 1]}}",
            "E_INVALID_FLAG_VALUES",
            "flags.x.values",
        ),
        (
            "flags: {x: {type: enum, values: [a, a]}}",
            "E_INVALID_FLAG_VALUES",
            "flags.x.values",
        ),
        (
            "flags: {x: {type: enum, values: [a-b]}}",
            "E_INVALID_IDENTIFIER",
            "flags.x.values",
        ),
        (
            "flags: {x: {type: enum, values: [if]}}",
            "E_RESERVED_IDENTIFIER",
            "flags.x.values",
        ),
        (
            "flags: {x: {description: 1}}",
            "E_BAD_SCHEMA_SHAPE",
            "flags.x.description",
        ),
        (
            "variables: {x: {description: false}}",
            "E_BAD_SCHEMA_SHAPE",
            "variables.x.description",
        ),
        (
            "flags: {x: {}}\nvariables: {x: {}}",
            "E_DUPLICATE_NAME",
            "x",
        ),
        ("flags: {123: {}}", "E_INVALID_IDENTIFIER", "flags"),
        ("variables: {true: {}}", "E_INVALID_IDENTIFIER", "variables"),
    ] {
        let error = decode(Some(source), FrontmatterFormat::Yaml, MetadataMode::Allow).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Frontmatter, "{source}: {error}");
        assert_eq!(error.code(), Some(code), "{source}: {error}");
        assert_eq!(error.field_path(), Some(field), "{source}: {error}");
    }
}

#[test]
fn metadata_standard_scalar_coercion_and_strict_raw_truthiness() {
    let meta =
        yaml("title: true\ndescription: 123\nversion: 2.0\nauthor: false\ncreated: 2024-02-29");
    assert_eq!(meta.title.as_deref(), Some("True"));
    assert_eq!(meta.description.as_deref(), Some("123"));
    assert_eq!(meta.version.as_deref(), Some("2.0"));
    assert_eq!(meta.author.as_deref(), Some("False"));
    for (value, expected) in [
        ("1e20", "1e+20"),
        ("1e-5", "1e-05"),
        ("1e-4", "0.0001"),
        ("-0.0", "-0.0"),
        ("1.5e100", "1.5e+100"),
    ] {
        assert_eq!(
            yaml(&format!("version: {value}")).version.as_deref(),
            Some(expected)
        );
    }
    for value in ["false", "0", "0.0", "-0.0", "''", "'   '", "null"] {
        let source = format!("title: {value}\ndescription: D\nversion: '1'");
        let error =
            decode(Some(&source), FrontmatterFormat::Yaml, MetadataMode::Strict).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidMetadata);
        assert_eq!(error.field_path(), Some("title"));
    }
    // Authored strings containing 0/False remain ordinary non-empty text.
    decode(
        Some("title: '0'\ndescription: 'False'\nversion: true"),
        FrontmatterFormat::Yaml,
        MetadataMode::Strict,
    )
    .unwrap();
    for value in ["[]", "{}"] {
        let source = format!("title: {value}");
        assert_eq!(
            decode(Some(&source), FrontmatterFormat::Yaml, MetadataMode::Allow)
                .unwrap_err()
                .kind(),
            ErrorKind::InvalidMetadata
        );
    }
}

#[test]
fn metadata_absence_ignore_and_partial_fields() {
    for source in [None, Some(""), Some("  \n")] {
        assert_eq!(
            decode(source, FrontmatterFormat::Auto, MetadataMode::Allow).unwrap(),
            PromptMeta::default()
        );
        assert_eq!(
            decode(source, FrontmatterFormat::Auto, MetadataMode::Strict)
                .unwrap_err()
                .kind(),
            ErrorKind::MissingMetadata
        );
    }
    assert_eq!(
        decode(
            Some("invalid: ["),
            FrontmatterFormat::Yaml,
            MetadataMode::Ignore
        )
        .unwrap(),
        PromptMeta::default()
    );
    let meta = yaml("title: Partial");
    for format in [SaveFormat::Toml, SaveFormat::Yaml] {
        let saved = encode(&meta, format).unwrap();
        assert!(!saved.contains("description"));
        assert!(!saved.contains("version"));
        assert_eq!(
            decode(Some(&saved), FrontmatterFormat::Auto, MetadataMode::Allow).unwrap(),
            meta
        );
    }
    assert_eq!(
        yaml("flags: null\nvariables: null\ntitle: null"),
        PromptMeta::default()
    );
    assert_eq!(
        yaml("flags: {x: {description: null}}\nvariables: {y: {description: null}}").flags["x"]
            .description,
        None
    );
}

#[test]
fn metadata_created_calendar_validation() {
    for source in [
        "created: 2024-02-29",
        "created: '2024-02-29'",
        "created = 2024-02-29",
    ] {
        assert_eq!(
            decode(Some(source), FrontmatterFormat::Auto, MetadataMode::Allow)
                .unwrap()
                .created
                .as_deref(),
            Some("2024-02-29")
        );
    }
    for date in [
        "0000-01-01",
        "2023-02-29",
        "2024-02-30",
        "2024-13-01",
        "2024-00-01",
        "2024-1-01",
        "2024-01-01T00:00:00Z",
        "",
        "no",
    ] {
        let source = format!("created: '{date}'");
        let error =
            decode(Some(&source), FrontmatterFormat::Yaml, MetadataMode::Allow).unwrap_err();
        assert_eq!(error.field_path(), Some("created"));
        let meta = PromptMeta {
            created: Some(date.into()),
            ..Default::default()
        };
        assert!(validate(&meta, MetadataMode::Allow).is_err());
    }
}

#[test]
fn metadata_toml_datetime_native_save_and_iso_yaml_json() {
    let source = "date = 2024-02-29\ntime = 13:14:15.123\nlocal = 2024-02-29T13:14:15\noffset = 2024-02-29T13:14:15+01:30\n";
    let meta = decode(Some(source), FrontmatterFormat::Toml, MetadataMode::Allow).unwrap();
    for value in meta.extras.values() {
        assert!(matches!(value, MetaValue::Datetime(_)));
    }
    let encoded = encode(&meta, SaveFormat::Toml).unwrap();
    let tree: toml::Table = toml::from_str(&encoded).unwrap();
    for value in tree.values() {
        assert!(value.is_datetime());
    }
    assert_eq!(
        decode(Some(&encoded), FrontmatterFormat::Toml, MetadataMode::Allow).unwrap(),
        meta
    );
    let yaml = yaml(&encode(&meta, SaveFormat::Yaml).unwrap());
    let json = serde_json::to_value(&meta).unwrap();
    for (key, value) in &meta.extras {
        let MetaValue::Datetime(date) = value else {
            panic!()
        };
        assert_eq!(yaml.extras[key], MetaValue::String(date.to_string()));
        assert_eq!(json["extras"][key], date.to_string());
    }
}

#[test]
fn metadata_null_yaml_preserved_toml_fails_with_nested_path() {
    let meta = yaml(
        "settings: [{nested: null}]\nflags: {enabled: {nullable: null}}\nvariables: {name: {nullable: null}}",
    );
    let encoded = encode(&meta, SaveFormat::Yaml).unwrap();
    assert_eq!(yaml(&encoded), meta);
    let error = encode(&meta, SaveFormat::Toml).unwrap_err();
    assert_eq!(error.kind(), ErrorKind::Save);
    assert_eq!(error.field_path(), Some("settings[0].nested"));
    for source in [
        "flags: {enabled: {nullable: null}}",
        "variables: {name: {nullable: null}}",
    ] {
        let error = encode(&yaml(source), SaveFormat::Toml).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::Save);
        assert!(error.field_path().unwrap().ends_with(".nullable"));
    }
}

#[test]
fn metadata_programmatic_names_and_reserved_extras_are_validated_before_saving() {
    let mut meta = PromptMeta::default();
    meta.flags
        .insert("name".into(), FlagDecl::new(FlagKind::Boolean));
    meta.variables
        .insert("name".into(), VariableDecl::default());
    assert_eq!(
        crate::Prompt::from_parts("Body", meta).unwrap_err().code(),
        Some("E_DUPLICATE_NAME")
    );
    for key in TOP_RESERVED {
        let mut meta = PromptMeta::default();
        meta.extras
            .insert((*key).into(), MetaValue::String("overwritten".into()));
        assert_eq!(
            validate(&meta, MetadataMode::Allow).unwrap_err().code(),
            Some("E_BAD_SCHEMA_SHAPE")
        );
        assert!(encode(&meta, SaveFormat::Yaml).is_err());
        assert!(crate::Prompt::from_parts("Body", meta).is_err());
    }
    for key in FLAG_RESERVED {
        let mut flag = FlagDecl::new(FlagKind::Boolean);
        flag.extras.insert((*key).into(), MetaValue::Null);
        let mut meta = PromptMeta::default();
        meta.flags.insert("unused".into(), flag);
        assert_eq!(
            validate(&meta, MetadataMode::Allow)
                .unwrap_err()
                .field_path(),
            Some(format!("flags.unused.{key}").as_str())
        );
    }
    let mut variable = VariableDecl::default();
    variable
        .extras
        .insert("description".into(), MetaValue::Null);
    let mut meta = PromptMeta::default();
    meta.variables.insert("unused".into(), variable);
    assert!(encode(&meta, SaveFormat::Yaml).is_err());
    for (name, kind, code) in [
        ("bad-name", FlagKind::Boolean, "E_INVALID_IDENTIFIER"),
        ("if", FlagKind::Boolean, "E_RESERVED_IDENTIFIER"),
        ("unused", FlagKind::Enum(vec![]), "E_INVALID_FLAG_VALUES"),
        (
            "unused",
            FlagKind::Enum(vec!["a".into(), "a".into()]),
            "E_INVALID_FLAG_VALUES",
        ),
        (
            "unused",
            FlagKind::Enum(vec!["else".into()]),
            "E_RESERVED_IDENTIFIER",
        ),
    ] {
        let mut meta = PromptMeta::default();
        meta.flags.insert(name.into(), FlagDecl::new(kind));
        assert_eq!(
            validate(&meta, MetadataMode::Allow).unwrap_err().code(),
            Some(code)
        );
        assert!(crate::Prompt::from_parts("Body", meta).is_err());
    }
}

#[test]
fn metadata_invalid_public_values_do_not_produce_lossy_saves() {
    for value in [
        MetaValue::Float(f64::NAN),
        MetaValue::Float(f64::INFINITY),
        MetaValue::Datetime(toml::value::Datetime {
            date: Some(toml::value::Date {
                year: 2023,
                month: 2,
                day: 29,
            }),
            time: None,
            offset: None,
        }),
        MetaValue::Datetime(toml::value::Datetime {
            date: None,
            time: None,
            offset: None,
        }),
    ] {
        let mut meta = PromptMeta::default();
        meta.extras.insert("invalid".into(), value);
        for format in [SaveFormat::Toml, SaveFormat::Yaml] {
            assert!(encode(&meta, format).is_err());
        }
        assert!(crate::Prompt::from_parts("Body", meta).is_err());
    }
}

#[test]
fn metadata_yaml_overflow_duplicates_and_non_string_extra_keys_rejected() {
    for source in [
        "value: 9223372036854775808",
        "value: -9223372036854775809",
        "value: 18446744073709551616",
        "value: 1\nvalue: 2",
        "settings: {true: 1}",
        "value: .nan",
        "value: .inf",
    ] {
        assert!(
            decode(Some(source), FrontmatterFormat::Yaml, MetadataMode::Allow).is_err(),
            "{source}"
        );
    }
    let meta = yaml(
        "float: 1e100\ninteger_spelling: '9223372036854775808'\nexplicit_float: !!float 1\nleading_zero: 001",
    );
    assert_eq!(meta.extras["float"], MetaValue::Float(1e100));
    assert_eq!(meta.extras["explicit_float"], MetaValue::Float(1.0));
    assert_eq!(meta.extras["leading_zero"], MetaValue::Integer(1));
    assert_eq!(
        meta.extras["integer_spelling"],
        MetaValue::String("9223372036854775808".into())
    );
}

#[test]
fn metadata_yaml_zero_padded_decimals_retain_exact_signed_integers() {
    for (token, expected) in [
        ("00", 0),
        ("-00", 0),
        ("01", 1),
        ("00010", 10),
        ("09007199254740993", 9_007_199_254_740_993),
        ("+09007199254740993", 9_007_199_254_740_993),
        ("-09007199254740993", -9_007_199_254_740_993),
        ("0009223372036854775807", i64::MAX),
        ("+0009223372036854775807", i64::MAX),
        ("-0009223372036854775808", i64::MIN),
    ] {
        let source = format!(
            "value: &number {token}\ncopy: *number\nitems: [*number]\nflags:\n  enabled:\n    count: {token}\nvariables:\n  name:\n    count: {token}"
        );
        let meta = yaml(&source);
        let expected = MetaValue::Integer(expected);
        assert_eq!(meta.extras["value"], expected, "{token}");
        assert_eq!(meta.extras["copy"], expected, "{token}");
        assert_eq!(
            meta.extras["items"],
            MetaValue::Array(vec![expected.clone()]),
            "{token}"
        );
        assert_eq!(meta.flags["enabled"].extras["count"], expected, "{token}");
        assert_eq!(meta.variables["name"].extras["count"], expected, "{token}");
        for format in [SaveFormat::Toml, SaveFormat::Yaml] {
            let encoded = encode(&meta, format).unwrap();
            let restored =
                decode(Some(&encoded), FrontmatterFormat::Auto, MetadataMode::Allow).unwrap();
            assert_eq!(restored, meta, "{token}: {encoded}");
        }
    }
}

#[test]
fn metadata_yaml_zero_padded_overflow_is_rejected_before_rounding() {
    for token in [
        "0009223372036854775808",
        "+0009223372036854775808",
        "-0009223372036854775809",
        "00018446744073709551616",
    ] {
        let source = format!("nested: {{items: [{token}]}}");
        let error =
            decode(Some(&source), FrontmatterFormat::Yaml, MetadataMode::Allow).unwrap_err();
        assert_eq!(error.kind(), ErrorKind::InvalidMetadata, "{token}");
        assert_eq!(error.field_path(), Some("nested.items[0]"), "{token}");
    }
}

#[test]
fn metadata_yaml_integer_recovery_respects_explicit_float_tags_and_strings() {
    for tag in ["!!float", "!<tag:yaml.org,2002:float>"] {
        for token in ["1", "001", "09007199254740993", "0009223372036854775808"] {
            let source = format!("value: &number {tag}\n  {token}\ncopy: *number");
            let meta = yaml(&source);
            let expected = MetaValue::Float(token.parse().unwrap());
            assert_eq!(meta.extras["value"], expected, "{source}");
            assert_eq!(meta.extras["copy"], expected, "{source}");
        }
    }
    let meta = yaml(
        "quoted: '09007199254740993'\ntagged: !!str 09007199254740993\ntext: 001abc\nfloat: 001.5\nexponent: 001e3",
    );
    assert_eq!(
        meta.extras["quoted"],
        MetaValue::String("09007199254740993".into())
    );
    assert_eq!(meta.extras["tagged"], meta.extras["quoted"]);
    assert_eq!(meta.extras["text"], MetaValue::String("001abc".into()));
    assert_eq!(meta.extras["float"], MetaValue::Float(1.5));
    assert_eq!(meta.extras["exponent"], MetaValue::Float(1000.0));
}

# Rust guide

## Load and render

Parse a string with `str::parse::<Prompt>()` or load UTF-8 with `Prompt::from_path`. Inspect the prepared source with `body()` and the effective metadata with `meta()`. Template variables and flags from every branch must be supplied on each render.

```rust
use textprompts::{Error, Inputs, Prompt};

let prompt: Prompt = "{if show}Hello {name}{else}Welcome{end}".parse()?;
let missing = prompt.format(&Inputs::new().flag("show", false)).unwrap_err();
assert_eq!(missing.code(), Some("E_MISSING_VARIABLE"));
let inputs = Inputs::new().var("name", "Ada").flag("show", false);
assert_eq!(prompt.format(&inputs)?, "Welcome");
# Ok::<(), Error>(())
```

Native variables take text, and flags take a boolean or enum string. For serialized inputs, `format_json` accepts a JSON object with `variables` and `flags` maps. JSON numbers, booleans, nulls, collections and plain objects use v2’s portable spelling. Variable numbers follow binary64 semantics. A metadata integer preserves all 64 signed bits. Pass a string as the variable when every digit of a large integer matters.

```rust
use serde_json::json;
use textprompts::{Error, Prompt};

let prompt: Prompt = "items={items}".parse()?;
let output = prompt.format_json(&json!({"variables": {"items": [true, null, 3]}}))?;
assert_eq!(output, "items=true,,3");
# Ok::<(), Error>(())
```

Use `{{` and `}}` to emit literal braces. The renderer inserts variable text verbatim. Conditional blocks can nest up to 128 levels. Exceeding this limit returns a located `E_BAD_TAG` error. A compiled prompt can be shared across threads. Construct a new prompt to change the body or declarations.

## Choose metadata settings

`Allow` permits headerless documents and infers flags. `Strict` requires a header with nonempty title, version and description, declarations for referenced flags, and a description for every declared flag. `Ignore` compiles the complete source as the body. BOM removal, newline normalization and common indentation removal apply to file and string templates.

```rust
use textprompts::{Error, FrontmatterFormat, LoadOptions, MetadataMode, Prompt};

let options = LoadOptions {
    metadata: Some(MetadataMode::Strict),
    frontmatter_format: FrontmatterFormat::Yaml,
    ..Default::default()
};
let source = "---\ntitle: Greeting\ndescription: Example\nversion: '1'\n---\nHi";
let prompt = Prompt::parse_with_options(source, &options)?;
assert_eq!(prompt.meta().title.as_deref(), Some("Greeting"));
# Ok::<(), Error>(())
```

`FrontmatterFormat::Auto` tries TOML first, then YAML. A per-call metadata setting wins over the process default. The default is initialized from `TEXTPROMPTS_METADATA_MODE`, falling back to `allow`. Use `set_metadata` to change the default or `skip_metadata(true)` to enable ignore mode and suppress ignored-file warnings. Each load snapshots these settings before reading its source. `Prompt::ignored_metadata` reports whether a file warning was recorded.

## Save a prompt

With the `fs` feature, `save_prompt(path, &prompt)` writes TOML. `save_prompt_as(path, &prompt, SaveFormat::Yaml)` writes YAML. Passing `&str` writes an editable header template followed by the supplied body. Both file formats use exact `---` delimiter lines.

`meta()` includes inferred flags. `authored_meta()` exposes the declarations used for validation and saving. For an inferred switch, an unseen value may reach its else branch even after a save/reload. An enum with authored values rejects an unlisted value. The saver preserves top-level, flag and variable extras, including literal dotted keys. A YAML null is representable in YAML and produces a save error in TOML. Metadata conversion finishes before opening the destination.

Programmatic authors can use `Prompt::from_parts(body, PromptMeta { .. })`. File, string and programmatic entry points all validate the compiled body and declarations.

To edit an inferred flag, start with a clone of `authored_meta()`, copy the flag you want from `meta()`, and build a new prompt. Each entry you insert is an explicit declaration. Other inferred flags can continue to use their fallback values after saving.

```rust
use textprompts::{Error, Inputs, Prompt};

let source: Prompt = "{switch tier}{case free}Free{else}Other{end}".parse()?;
let mut authored = source.authored_meta().clone();
let mut tier = source.meta().flags["tier"].clone();
tier.description = Some("Plan".into());
authored.flags.insert("tier".into(), tier);
let edited = Prompt::from_parts(source.body(), authored)?;
let trial = Inputs::new().flag("tier", "trial");
assert_eq!(source.format(&trial)?, "Other");
assert_eq!(edited.format(&trial).unwrap_err().code(), Some("E_INVALID_FLAG_VALUE"));
# Ok::<(), Error>(())
```

When exchanging files, use strings for title, description and version. Rust follows Python's coercion for scalar standard fields, including `True` and `False`. A native TOML datetime in an extra stays a datetime in TOML and becomes ISO text in YAML or CLI JSON. Rust and Python can both write nested metadata tables. The TypeScript TOML writer rejects some nested tables or mixed arrays that its reader accepts.

## Navigate sections

Section discovery understands Markdown headings, matched XML elements, explicit anchors, links and fenced code. Lines are one-based. Counts are UTF-8 bytes with CRLF counted as one newline. `get_section_text` returns the first registered normalized anchor, trims exterior blank lines, and preserves indentation within the selected body.

```rust
use textprompts::{inject_anchors, parse_sections, render_toc};

let text = "# Brief\n\n<note id='first-step'>Read the source.</note>";
let doc = parse_sections(text);
assert_eq!(doc.get_section_text("first_step").as_deref(), Some("Read the source."));
assert!(render_toc(&doc, "brief.txt").contains("# Brief"));
let anchored = inject_anchors(text);
assert!(anchored.source().contains("<a id=\"brief\"></a>"));
```

`load_section(path, anchor, &options)` compiles only that section’s text using the outer file’s metadata. A sibling can have unrelated placeholders or incomplete template syntax. An inner `---` block remains literal body content. Section discovery recognizes TOML between `+++` lines. Between `---` lines it tries TOML first and otherwise reports YAML.

## Inspect files and diagnose failures

```sh
textprompts-rs path/to/prompt.txt
textprompts-rs --metadata allow path/to/prompt.txt
textprompts-rs --json --frontmatter-format yaml path/to/prompt.txt
```

Plain output defaults to ignore mode, includes the original header after source preparation, and adds one LF. Explicit allow mode prints the prepared template body. JSON output uses the configured metadata mode and includes the standard fields, extras and effective declarations. Library callers render with inputs using `Prompt::format` or `format_json`.

The executable uses stderr for diagnostics. A load failure exits 1 and an argument error exits 2. Library callers can match `ErrorKind` and read a stable `code()` for v2 failures. Where available, errors carry a source path, metadata field path, or one-based line and column in the prepared body.

## Cargo features

The default build includes `fs` and `cli`. For a string-only consumer choose `default-features = false`. Add `features = ["fs"]` for file operations without the CLI argument parser. All three configurations expose the same core `Prompt` type.

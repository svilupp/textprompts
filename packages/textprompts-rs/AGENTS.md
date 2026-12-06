# textprompts (Rust)

Rust library and `textprompts-rs` CLI. Implements v2 conditional rendering and section parsing at parity with the TS reference.

## Layout

```
packages/textprompts-rs/
  src/lib.rs              Public API re-exports
  src/syntax.rs           v2 lexer/parser/renderer
  src/format.rs           Input validation and rendering
  src/metadata.rs         TOML/YAML frontmatter, flags/variables schema
  src/model.rs            Prompt, PromptMeta
  src/sections.rs         Markdown/XML section parser
  src/files.rs            Load/save (feature `fs`)
  src/config.rs           Metadata mode resolution
  src/error.rs            Typed errors with stable codes
  src/bin/textprompts-rs.rs   CLI (feature `cli`)
  tests/repo_conformance.rs   Runs docs/specs/fixtures and testdata/sections/cases.json
  tests/interop.rs        Python/TS/Rust save-and-reopen workflows (ignored by default)
  scripts/check-package.py    Extracted-crate packaging check
```

Features: `default = ["fs", "cli"]`. Code must build and pass clippy with `--no-default-features`.

## Commands (from repo root)

- `make rs-check` -- fmt, clippy (all features and no default features), tests
- `make rs-docs` -- `cargo doc` with warnings denied
- `make rs-interop` -- cross-port interop (needs `bun`, `uv`)
- `make rs-package-check` -- package the crate and install its CLI

MSRV is 1.89 (`rust-version` in `Cargo.toml`); keep it in sync with `.github/workflows/rust-ci.yml`.

# Changelog

## [2.2.0] — 2026-12-06

### Changed

- Non-string variables render with the portable spelling from SPEC §5.2, matching TypeScript: `true`/`false`, `null`, `1` for `1.0`, arrays comma-joined. Pass a string for exact text.
- Implicit `{switch}` coverage and enum exhaustiveness are checked for every occurrence, not just the first.
- `textprompts --json` uses the configured metadata mode instead of forcing `ignore`.

### Fixed

- Prompt bodies: cached AST and declared schema are refreshed on reassignment and copies; `self` is a valid variable name; authored flag declarations survive metadata edits.
- Metadata: YAML boolean-like keys and literal TOML extras keys are preserved; control characters are escaped on save; the ignored-metadata warning fires only for paired delimiters.
- Conditionals: inline form is kept across whitespace between tags; inline keyword lines compare against their opener.
- Sections: nested and compact XML tags, quoted XML attributes, Markdown fence suffixes, pending anchors, and TOML section frontmatter are parsed consistently with the shared fixtures.

## [2.1.0] — 2026-06-23

### Added

- `textprompts.__version__` now exposes the installed package version.

## [2.0.0] — 2026-05-19

### BREAKING CHANGES

- Reserved keywords cannot be flag names, variable names, or enum case values: `if`, `else`, `end`, `switch`, `case`, `flags`.
- `flags` is reserved across the whole API surface.
- The positional placeholders `{0}` and `{}` raise `ParseError` at load time.
- Migration guide in the Agents skill: `docs/writing-prompts-with-textprompts` (details in `references/migration-from-v1.md`).

### Added

- Conditional rendering: `{if flag}`, `{if !flag}`, `{else}`, `{switch flag}` / `{case}` — block and inline forms.
- Typed `[flags.<name>]` and `[variables.<name>]` frontmatter; exhaustiveness + case-value checks at parse time.
- `Prompt.from_string(...)`; `frontmatter_format="auto"|"toml"|"yaml"`.
- Typed errors: `ParseError`, `FrontmatterError`, `SemanticError`, `FormatError` with stable codes.

### Changed

- `Prompt.format(name=..., flags={...})` is the canonical signature.

### Deprecated

- `meta=` loader kwarg. Use `metadata=`.

### Removed

- `{0}` positional placeholders.
- `{}` empty placeholders.
- The `skip_validation=` option on `format()` was removed. It now behaves like an ordinary template variable. An unused value is ignored, and missing required inputs still raise `FormatError`.

## [1.6.0] — 2026-03-29

Default metadata mode `IGNORE` → `ALLOW`. Removed `load_prompts()` (roll your own glob).

## [1.5.0] — 2026-03-19

Section anchors normalise to underscore IDs.

## [1.4.0] — 2026-03-15

Section parsing: `parse_sections`, `generate_slug`, `inject_anchors`, `render_toc`.

## [1.3.0] — 2026-03-01

Custom frontmatter fields kept in `meta.extras`.

## [1.2.0] — 2026-02-14

YAML frontmatter alongside TOML. `save_prompt(format="yaml")`.

## [1.1.0] — 2025-10-12

Removed `Prompt.body`. Use `Prompt.prompt`.

## [1.0.0] — 2025-10-05

First stable release.

## [0.0.x] — 2025-07

Initial releases: loader, TOML frontmatter, `{var}` placeholders, CLI.

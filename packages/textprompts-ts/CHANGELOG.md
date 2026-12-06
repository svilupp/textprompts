# Changelog

All notable changes to the textprompts TypeScript package will be documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/en/1.0.0/),
and this project adheres to [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

## [Unreleased]

## [1.1.0] — 2026-12-06

### Changed

- Frontmatter requires an exact `---` opening line; `---suffix`, `----` and `--- ` load as body text.
- Flag/variable names that collide between declarations and the body are rejected at load time.
- Implicit `{switch}` coverage and enum exhaustiveness are checked for every occurrence.
- JSON records render with the portable collection spelling (SPEC §5.2), including records with coercion-named keys.
- `textprompts --json` uses the configured metadata mode instead of forcing `ignore`.

### Fixed

- Packaging: ESM/CJS root and core entries share runtime state and classes; `Prompt.fromPath` works from bundles; the core entry stays browser-compatible.
- Metadata: signed 64-bit integers, TOML number spellings, records and mixed arrays round-trip; literal TOML keys are preserved; control characters are escaped; sparse arrays emit JSON nulls.
- Flags: authored flag declarations survive metadata edits and apply to live rendering; inherited object keys are not treated as declared flags; custom coercion hooks are read once.
- Sections: nested and compact XML tags, quoted XML attributes, fence suffixes, anchor lookup, and section frontmatter match the shared fixtures; `loadSection` keeps file metadata.

## [1.0.0] — 2026-05-19

Conditional rendering. v2 reference implementation. Matches Python `textprompts` 2.0.0 on disk + error codes.

### BREAKING CHANGES

- Reserved keywords cannot be flag names, variable names, or enum case values: `if`, `else`, `end`, `switch`, `case`, `flags`.
- `flags` is reserved across the whole API surface.
- Removals below (`{0}`, `{}`, `args` overload, `skipValidation`, `meta:`) throw `ParseError` / `TypeError` instead of silently working.
- Migration: [`docs/writing-prompts-with-textprompts/references/migration-from-v1.md`](../../docs/writing-prompts-with-textprompts/references/migration-from-v1.md).

### Added

- Conditional rendering: `{if flag}`, `{if !flag}`, `{else}`, `{switch flag}` / `{case}` — block and inline forms; exhaustiveness checks.
- Typed `[flags.*]` and `[variables.*]` frontmatter; extras preserved on `prompt.meta`.
- `frontmatterFormat: "auto" | "toml" | "yaml"` loader option.
- AST-backed lexer + parser + renderer.
- Typed errors with stable string `code`: `ParseError`, `FrontmatterError`, `SemanticError`, `FormatError` (all extend `TextPromptsError`).
- Conformance corpus at `docs/specs/fixtures/` driven by `tests/conformance.test.ts`.
- `parseFile` surfaced from the public index.

### Changed

- `metadata:` loader option (replaces `meta:`).
- `prompt.meta` is a plain JSON-serializable object (no `Map`, no class instances).

### Removed

- `{0}` positional placeholders, `{}` empty placeholders.
- `args` overload on `Prompt.format` / `PromptString.format`.
- Public `PromptString` export — use `Prompt.fromString`.
- `meta:` loader option, `skipValidation` option.
- `extractPlaceholders`, `getPlaceholderInfo` helpers.

## [0.8.0] - 2026-03-29

### BREAKING CHANGES

**`loadPrompts()` has been removed.** Multi-file/directory scanning and the `fast-glob` dependency have been dropped entirely — they were too platform-specific to maintain cross-compatibility across Node.js, edge runtimes, and browsers. If you relied on `loadPrompts()`, implement your own file discovery and call `loadPrompt()` for each file.

### Added
- `textprompts/core` entry point — pure-string APIs with zero `node:` imports, safe for edge runtimes

### Removed
- `loadPrompts()` function and `LoadPromptsOptions` type
- `fast-glob` dependency (and all its transitive `node:fs` imports)

## [0.7.0] - 2026-03-19

### Changed
- Section anchors now normalize to underscore IDs, generic XML sections use tag-based anchors, and TypeScript adds section body loading helpers

## [0.6.0] - 2026-03-15

### Added
- Section parsing APIs: `parseSections()`, `generateSlug()`, `injectAnchors()`, and `renderToc()`
- Shared cross-language section parser corpus under `testdata/sections`

## [0.5.0] - 2026-03-01

### Added
- Custom frontmatter fields preserved in `prompt.meta.extras` record (previously dropped silently)

## [0.4.0] - 2026-02-14

### Added
- **YAML front matter support**: Prompts can now use YAML syntax (`key: value`) in addition to TOML (`key = "value"`) for front matter metadata
- Parse-then-fallback detection in `parser.ts`: tries TOML first (backward compatible), falls back to YAML automatically
- `savePrompt()` now accepts an optional `{ format: "toml" | "yaml" }` options parameter
- New dependency: `yaml` (^2.4.0)

## [0.3.0] - 2025-11-12

### Changed
- **BREAKING:** Default metadata mode changed from `IGNORE` to `ALLOW` for better out-of-box experience (previously was `IGNORE` for faster onboarding but it led to confusion)

### Added
- Dual ESM/CJS build support with separate `.mjs` and `.cjs` outputs using Bun build system

## [0.2.0] - 2025-10-16

### Added
- `Prompt.fromString()` static method for loading prompts from string content
- Support for bundlers (Vite, Webpack) via `?raw` imports
- Improved documentation with bundler examples

### Changed
- Enhanced error messages with better context

## [0.1.0] - 2025-10-12

### Added
- Initial TypeScript implementation
- Core features: `loadPrompt`, `loadPrompts`, `savePrompt`
- `PromptString` class for safe string formatting
- TOML front-matter support for metadata
- Three metadata modes: STRICT, ALLOW, IGNORE
- CLI tool for prompt inspection
- Comprehensive test suite
- Examples for OpenAI, Anthropic, and Vercel AI SDK

[Unreleased]: https://github.com/svilupp/textprompts/compare/v1.0.0...HEAD
[1.0.0]: https://github.com/svilupp/textprompts/compare/v0.8.0...v1.0.0
[0.8.0]: https://github.com/svilupp/textprompts/compare/v0.7.0...v0.8.0
[0.7.0]: https://github.com/svilupp/textprompts/releases/tag/v0.7.0
[0.6.0]: https://github.com/svilupp/textprompts/releases/tag/v0.6.0
[0.5.0]: https://github.com/svilupp/textprompts/releases/tag/v0.5.0
[0.4.0]: https://github.com/svilupp/textprompts/releases/tag/v0.4.0
[0.3.0]: https://github.com/svilupp/textprompts/releases/tag/v0.3.0
[0.2.0]: https://github.com/svilupp/textprompts/releases/tag/v0.2.0
[0.1.0]: https://github.com/svilupp/textprompts/releases/tag/v0.1.0

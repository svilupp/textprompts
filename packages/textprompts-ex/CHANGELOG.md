# Changelog

All notable changes to this package will be documented in this file. Format: [Keep a Changelog](https://keepachangelog.com/en/1.0.0/), versioning: [SemVer](https://semver.org/spec/v2.0.0.html).

## [0.1.1] - 2026-12-06

### Fixed

- Nested TOML and YAML extras are preserved; custom YAML keys are quoted at the root; metadata control characters are escaped.
- `mix textprompts --json` output stays parseable.
- Sections: XML content windows and boundaries, nested and compact XML tags, quoted XML attributes, indented and suffixed fences, anchor lookup, and section frontmatter match the shared fixtures.

## [0.1.0] - 2026-04-26

- Initial release. Elixir port of `textprompts` at parity with the Python, Go, TypeScript, and Julia implementations against the shared `testdata/sections/cases.json` fixtures.

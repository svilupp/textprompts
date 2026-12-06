# textprompts (Go)

Go port of `textprompts`: frontmatter loading/saving, `{name}` placeholders, Markdown/XML section parsing. Does not implement v2 conditional syntax (`{if}` / `{switch}`), so `docs/specs/fixtures/` does not apply.

## Layout

```
packages/textprompts-go/
  textprompts.go       Package version constant (`Version`)
  loaders.go           LoadPrompt and load options
  parser.go            File parsing, metadata modes
  frontmatter.go       TOML/YAML frontmatter split and decode
  models.go            Prompt, PromptMeta
  prompt_string.go     Formatting
  placeholders.go      Placeholder extraction
  savers.go            SavePrompt
  section.go           Section parser
  config.go            Metadata mode (ModeAllow default)
  errors.go            Typed errors
```

## Commands

Run inside `packages/textprompts-go`:

- `go test -race ./...` (includes `section_test.go`, which runs `../../testdata/sections/cases.json`)
- `go vet ./...`
- `go mod tidy` must leave `go.mod` / `go.sum` unchanged

Releases are tagged `packages/textprompts-go/vX.Y.Z`; bump `Version` in `textprompts.go` and `CHANGELOG.md` together.

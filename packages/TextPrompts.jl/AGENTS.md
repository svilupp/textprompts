# TextPrompts.jl (Julia)

Julia port of `textprompts`: frontmatter loading/saving, `{name}` placeholders, Markdown/XML section parsing. Does not implement v2 conditional syntax (`{if}` / `{switch}`), so `docs/specs/fixtures/` does not apply.

## Layout

```
packages/TextPrompts.jl/
  src/TextPrompts.jl   Module and exports
  src/types.jl         Prompt, PromptMeta, PromptString
  src/parser.jl        Frontmatter parsing, metadata modes
  src/loaders.jl       load_prompt, from_path, from_string
  src/savers.jl        save_prompt (TOML/YAML)
  src/placeholders.jl  Placeholder extraction and formatting
  src/sections.jl      Section parser
  src/config.jl        Metadata mode
  src/errors.jl        Typed errors
  test/runtests.jl     Tests, including ../../testdata/sections/cases.json
  docs/                Documenter site
```

## Commands

Run inside `packages/TextPrompts.jl`:

- `julia --project=. -e 'using Pkg; Pkg.test()'`

Section sizes and offsets are UTF-8 byte counts; never index strings by character position.
Bump `version` in `Project.toml` and `CHANGELOG.md` together.

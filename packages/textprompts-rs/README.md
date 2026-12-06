# textprompts for Rust

Load, validate, render and save the same textprompts v2 files used by the Python and TypeScript packages. The library also discovers Markdown and XML sections. The `textprompts-rs` executable displays a file’s template body or metadata.

## Install the CLI

```sh
cargo install textprompts --locked
textprompts-rs --help
```

## Run from a checkout

Use Rust 1.89 or newer. From the repository root:

```sh
cargo run --locked --manifest-path packages/textprompts-rs/Cargo.toml --example render
cargo install --locked --path packages/textprompts-rs --bin textprompts-rs
textprompts-rs --json tests/fixtures/good.txt
```

The example prints `Hello Ada!`. Cargo installs the executable in its install root’s `bin` directory.

## Use the library

From your Rust project, add the dependency:

```sh
cargo add textprompts
```

```rust
use textprompts::{Error, Inputs, Prompt};

fn main() -> Result<(), Error> {
    let prompt: Prompt = "Hello {name}{if excited}!{else}.{end}".parse()?;
    let inputs = Inputs::new().var("name", "Ada").flag("excited", true);
    assert_eq!(prompt.format(&inputs)?, "Hello Ada!");
    Ok(())
}
```

A project can also pin a Git revision that contains the Rust package. Use the repository URL `https://github.com/svilupp/textprompts` with Cargo’s `git` and `rev` dependency keys. For a CLI installation use `cargo install --locked --git https://github.com/svilupp/textprompts --rev "$RUST_REV" textprompts --bin textprompts-rs`, with `RUST_REV` set to that revision.

## Documentation and checks

The [Rust guide](docs/guide.md) covers metadata modes, flags, saving and sections. Run `cargo doc --no-deps --open` from this directory for the local API reference.

From the repository root, `make rs-check` runs formatting, Clippy, portable tests, doctests and both shared fixture corpora. `make rs-interop` additionally runs the real Python and TypeScript readers and writers and requires uv and Bun. `make rs-package-check` installs an extracted Cargo archive and exercises an independent library consumer.

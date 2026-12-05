use clap::Parser;
use std::{
    error::Error,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};
use textprompts::{FrontmatterFormat, LoadOptions, MetadataMode, Prompt};

/// Show a textprompts file's unformatted body or metadata.
#[derive(Parser)]
#[command(version)]
struct Args {
    /// UTF-8 prompt file to inspect.
    file: PathBuf,
    /// Print metadata as JSON.
    #[arg(long)]
    json: bool,
    /// Metadata mode (allow, strict, ignore).
    #[arg(long)]
    metadata: Option<MetadataMode>,
    /// Header format (auto, toml, yaml).
    #[arg(long, default_value = "auto")]
    frontmatter_format: FrontmatterFormat,
}
fn run(args: Args) -> Result<(), Box<dyn Error>> {
    let options = LoadOptions {
        metadata: args
            .metadata
            .or_else(|| (!args.json).then_some(MetadataMode::Ignore)),
        frontmatter_format: args.frontmatter_format,
        ..Default::default()
    };
    let prompt = Prompt::from_path_with_options(&args.file, &options)?;
    if prompt.ignored_metadata() {
        eprintln!("Warning: metadata detected but ignored");
    }
    let mut stdout = io::stdout().lock();
    if args.json {
        serde_json::to_writer_pretty(&mut stdout, prompt.meta())?;
    } else {
        stdout.write_all(prompt.body().as_bytes())?;
    }
    stdout.write_all(b"\n")?;
    stdout.flush()?;
    Ok(())
}
fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

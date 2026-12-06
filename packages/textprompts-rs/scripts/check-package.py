"""Exercise the actual crate archive, an installed CLI, and external consumers.

Uses only the Python standard library. Cargo build directories, installation,
consumer source, and the command log live in a fresh temporary directory (TMPDIR
can place it on another disk). Failed runs retain that directory for inspection.
The active Cargo/Rust toolchain is honored, including RUSTUP_TOOLCHAIN overrides.
"""

import hashlib
import json
import os
import platform
import shlex
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time
from pathlib import Path, PurePosixPath

CRATE = Path(__file__).resolve().parents[1]
CHECKOUT = CRATE.parents[1]


class Smoke:
    def __init__(self, directory):
        self.directory = directory
        self.log = directory / "commands.log"
        self.targets = {
            stage: directory / f"target-{stage}"
            for stage in ("package", "archive", "consumer")
        }

    def run(self, *args, cwd, stage="archive", expected=0):
        """Record stdout/stderr even for assertions and failed subprocesses."""
        command = list(map(str, args))
        env = os.environ.copy()
        target = str(self.targets[stage])
        # Override both Cargo spellings, plus newer Cargo's separate build-dir.
        # A caller's shared target/config must not reuse checkout artifacts.
        env["CARGO_TARGET_DIR"] = target
        env["CARGO_BUILD_TARGET_DIR"] = target
        env["CARGO_BUILD_BUILD_DIR"] = str(self.targets[stage] / "build")
        display = (
            subprocess.list2cmdline(command) if os.name == "nt" else shlex.join(command)
        )
        receipt = f"[{stage}] {display}\n  cwd={cwd}\n  target={target}"
        print(receipt, flush=True)
        started = time.monotonic()
        result = subprocess.run(
            command,
            cwd=cwd,
            env=env,
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            check=False,
        )
        elapsed = time.monotonic() - started
        with self.log.open("a", encoding="utf-8") as log:
            log.write(f"{receipt}\nexit={result.returncode} elapsed={elapsed:.2f}s\n")
            log.write(
                f"--- stdout ---\n{result.stdout}\n--- stderr ---\n{result.stderr}\n"
            )
        if result.returncode != expected:
            print(result.stdout, file=sys.stdout, end="", flush=True)
            print(result.stderr, file=sys.stderr, end="", flush=True)
            raise RuntimeError(
                f"Expected exit {expected}, got {result.returncode}: {display}; log: {self.log}"
            )
        print(f"  exit={result.returncode} ({elapsed:.2f}s)", flush=True)
        return result

    def cargo(self, *args, cwd=CRATE, stage="archive"):
        return self.run("cargo", *args, cwd=cwd, stage=stage).stdout

    def require(self, condition, message):
        if not condition:
            raise RuntimeError(f"{message}; command log: {self.log}")


def extract_archive(archive, directory, package_name):
    """Extract regular Cargo files portably, including on Python 3.11.

    Cargo archives contain no required links or special files. Avoid extractall's
    platform-dependent path/link handling and Python-version-dependent filters.
    """
    seen = set()
    with tarfile.open(archive, "r:gz") as packed:
        for member in packed:
            path = PurePosixPath(member.name)
            if (
                path.is_absolute()
                or not path.parts
                or path.parts[0] != package_name
                or any(
                    part in (".", "..") or "\\" in part or ":" in part
                    for part in path.parts
                )
                or member.name in seen
                or not (member.isdir() or member.isfile())
            ):
                raise RuntimeError(f"Unexpected crate archive entry: {member.name!r}")
            seen.add(member.name)
            target = directory.joinpath(*path.parts)
            if member.isdir():
                target.mkdir(parents=True, exist_ok=True)
            else:
                target.parent.mkdir(parents=True, exist_ok=True)
                with packed.extractfile(member) as source, target.open("wb") as output:
                    shutil.copyfileobj(source, output)


def verify(directory):
    smoke = Smoke(directory)
    smoke.require(
        not directory.is_relative_to(CHECKOUT),
        "Package smoke must use a temporary directory outside the checkout",
    )
    print(
        f"Python {platform.python_version()} ({sys.executable}), {platform.platform()}\n"
        f"Scratch: {directory}\nInherited CARGO_TARGET_DIR: {os.environ.get('CARGO_TARGET_DIR', '<unset>')}\n"
        f"Log: {smoke.log}",
        flush=True,
    )
    print(smoke.cargo("--version", stage="package").strip(), flush=True)
    metadata = json.loads(
        smoke.cargo("metadata", "--format-version=1", "--no-deps", stage="package")
    )
    package = next(
        package
        for package in metadata["packages"]
        if Path(package["manifest_path"]).resolve() == CRATE / "Cargo.toml"
    )
    name = f"{package['name']}-{package['version']}"
    files = set(
        smoke.cargo(
            "package", "--list", "--locked", "--allow-dirty", stage="package"
        ).splitlines()
    )
    required = {
        "README.md",
        "LICENSE",
        "Cargo.lock",
        "docs/guide.md",
        "examples/render.rs",
        "src/lib.rs",
        "src/bin/textprompts-rs.rs",
        "tests/public_api.rs",
    }
    smoke.require(required <= files, f"Archive is missing files: {required - files}")
    smoke.require(
        not any(
            path.startswith(("scripts/", "tests/interop/"))
            or path in {"tests/repo_conformance.rs", "tests/interop.rs"}
            for path in files
        ),
        "Archive includes repository-only checks",
    )
    smoke.cargo("package", "--locked", "--allow-dirty", stage="package")
    archive = Path(metadata["target_directory"]) / "package" / f"{name}.crate"
    with archive.open("rb") as source:
        digest = hashlib.file_digest(source, "sha256").hexdigest()
    extract_archive(archive, directory, name)
    extracted = directory / name
    extracted_metadata = json.loads(
        smoke.cargo(
            "metadata", "--format-version=1", "--no-deps", "--locked", cwd=extracted
        )
    )
    smoke.require(
        Path(extracted_metadata["target_directory"]).resolve()
        == smoke.targets["archive"],
        "Extracted crate target is not isolated",
    )
    smoke.require(
        Path(extracted_metadata["packages"][0]["manifest_path"]).resolve()
        == extracted / "Cargo.toml",
        "Cargo did not select the extracted crate manifest",
    )
    smoke.cargo("test", "--locked", "--all-features", cwd=extracted)
    smoke.cargo("doc", "--locked", "--no-deps", "--all-features", cwd=extracted)
    example = smoke.cargo(
        "run",
        "--quiet",
        "--locked",
        "--manifest-path",
        extracted / "Cargo.toml",
        "--example",
        "render",
        cwd=directory,
    )
    smoke.require(example == "Hello Ada!\n", f"Unexpected example output: {example!r}")

    prefix = directory / "installed"
    smoke.cargo(
        "install",
        "--locked",
        "--path",
        extracted,
        "--root",
        prefix,
        "--bin",
        "textprompts-rs",
        cwd=directory,
    )
    executable = (
        prefix / "bin" / ("textprompts-rs.exe" if os.name == "nt" else "textprompts-rs")
    )
    source = directory / "greeting.txt"
    source.write_bytes(b'---\ntitle = "Greeting"\n---\n\nHello {name}\n')
    result = smoke.run(
        executable, "--json", "--metadata", "allow", source, cwd=directory
    )
    smoke.require(
        json.loads(result.stdout)["title"] == "Greeting" and not result.stderr,
        "Installed CLI JSON output failed",
    )
    result = smoke.run(executable, "--metadata", "allow", source, cwd=directory)
    smoke.require(
        result.stdout == "Hello {name}\n\n" and not result.stderr,
        "Installed CLI body output failed",
    )
    result = smoke.run(executable, directory / "absent.txt", cwd=directory, expected=1)
    smoke.require(
        not result.stdout and "absent.txt" in result.stderr,
        "Installed CLI error contract failed",
    )

    consumer = directory / "consumer"
    (consumer / "src").mkdir(parents=True)
    (consumer / "Cargo.toml").write_text(
        '[package]\nname="consumer"\nversion="0.0.0"\nedition="2024"\n'
        '[workspace]\n[features]\nfs=["textprompts/fs"]\n'
        f'[dependencies]\ntextprompts={{path="../{name}", default-features=false}}\n',
        encoding="utf-8",
    )
    (consumer / "src/main.rs").write_text(
        """use textprompts::{Error, Inputs, Prompt};
fn main() -> Result<(), Error> {
    let prompt: Prompt = "Hello {name}{if excited}!{else}.{end}".parse()?;
    assert_eq!(prompt.format(&Inputs::new().var("name", "Ada").flag("excited", true))?, "Hello Ada!");
    #[cfg(feature = "fs")]
    check_files()?;
    println!("core consumer passed");
    Ok(())
}
#[cfg(feature = "fs")]
fn check_files() -> Result<(), Error> {
    use textprompts::{get_metadata, set_metadata, skip_metadata, ErrorKind, LoadOptions, MetadataMode};
    let path = std::env::args_os().nth(1).unwrap();
    set_metadata(MetadataMode::Strict);
    assert_eq!(get_metadata(), MetadataMode::Strict);
    assert_eq!(Prompt::from_path(&path).unwrap_err().kind(), ErrorKind::InvalidMetadata);
    let options = LoadOptions { metadata: Some(MetadataMode::Allow), ..Default::default() };
    let prompt = Prompt::from_path_with_options(&path, &options)?;
    assert_eq!(prompt.format(&Inputs::new()).unwrap_err().code(), Some("E_MISSING_VARIABLE"));
    print!("{}", prompt.format(&Inputs::new().var("name", "Alice"))?);
    skip_metadata(true);
    let ignored = Prompt::from_path(&path)?;
    assert!(!ignored.ignored_metadata());
    assert!(ignored.body().starts_with("---"));
    Ok(())
}
""",
        encoding="utf-8",
    )
    smoke.cargo("generate-lockfile", "--offline", cwd=consumer, stage="consumer")
    for features, expected in [
        ([], "core consumer passed\n"),
        (["--features", "fs"], "Hello Alice\ncore consumer passed\n"),
    ]:
        output = smoke.cargo(
            "run",
            "--quiet",
            "--locked",
            "--offline",
            "--no-default-features",
            *features,
            "--",
            source,
            cwd=consumer,
            stage="consumer",
        )
        smoke.require(
            output == expected, f"Unexpected external consumer output: {output!r}"
        )
        tree = smoke.cargo(
            "tree",
            "--locked",
            "--offline",
            "--no-default-features",
            *features,
            "--prefix",
            "none",
            "--format",
            "{p}",
            cwd=consumer,
            stage="consumer",
        )
        smoke.require(
            not any(line.startswith("clap ") for line in tree.splitlines()),
            "External consumer unexpectedly enabled CLI dependencies",
        )
    print(
        f"PASS {archive.name}: sha256={digest}, {len(files)} files; extracted tests/docs/example, "
        "installed CLI success/error contracts, and independent core/fs consumers passed.\n"
        "All three Cargo target directories were isolated from the checkout. Scratch is removed on success.",
        flush=True,
    )


if __name__ == "__main__":
    if sys.version_info < (3, 11):
        raise SystemExit(
            "Package smoke requires Python 3.11 or newer (CI uses Python 3.12)."
        )
    scratch = Path(tempfile.mkdtemp(prefix="textprompts-package-")).resolve()
    try:
        verify(scratch)
    except BaseException:
        print(
            f"Package smoke failed; retained scratch and command log: {scratch}",
            file=sys.stderr,
            flush=True,
        )
        raise
    else:
        shutil.rmtree(scratch)

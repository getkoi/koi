use std::env;
use std::error::Error;
use std::io;
use std::path::Path;
use std::process::Command;

fn main() -> Result<(), Box<dyn Error>> {
    let manifest_dir = env::var("CARGO_MANIFEST_DIR")?;
    let reader = Path::new(&manifest_dir).join("reader");

    for path in [
        "reader/index.html",
        "reader/package.json",
        "reader/pnpm-lock.yaml",
        "reader/tsconfig.json",
        "reader/vite.config.ts",
        "reader/public",
        "reader/scripts",
        "reader/src",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }

    verify_pnpm(&reader)?;
    run_pnpm(&reader, &["install", "--frozen-lockfile"])?;
    run_pnpm(&reader, &["run", "build"])?;
    Ok(())
}

fn verify_pnpm(reader: &Path) -> Result<(), Box<dyn Error>> {
    const REQUIRED: &str = "10.33.2";
    let output = Command::new("pnpm")
        .arg("--version")
        .current_dir(reader)
        .output()
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "Orihon source builds require Node.js and pnpm {REQUIRED}; failed to run `pnpm --version`: {error}"
                ),
            )
        })?;
    let version = String::from_utf8_lossy(&output.stdout);
    if !output.status.success() || version.trim() != REQUIRED {
        return Err(io::Error::other(format!(
            "Orihon source builds require pnpm {REQUIRED}; found `{}`. Run `corepack prepare pnpm@{REQUIRED} --activate`.",
            version.trim()
        ))
        .into());
    }
    Ok(())
}

fn run_pnpm(reader: &Path, arguments: &[&str]) -> Result<(), Box<dyn Error>> {
    let status = Command::new("pnpm")
        .args(arguments)
        .current_dir(reader)
        .status()
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!(
                    "Orihon source builds require Node.js and pnpm; failed to run `pnpm {}`: {error}",
                    arguments.join(" ")
                ),
            )
        })?;

    if !status.success() {
        return Err(io::Error::other(format!(
            "Orihon reader command `pnpm {}` exited with {status}",
            arguments.join(" ")
        ))
        .into());
    }
    Ok(())
}

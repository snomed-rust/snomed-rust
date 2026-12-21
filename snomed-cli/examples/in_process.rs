//! Drives the `snomed` command line in process through [`snomed_cli::run`]:
//! the same parsing, output, and errors as the binary, returned as values
//! rather than printed — the way the crate's own tests use it.
//!
//! Run: `cargo run --example in_process -p snomed-cli`

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: an example is a crate root.

use std::error::Error;

fn run(args: &[&str]) -> Result<String, Box<dyn Error>> {
    let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
    snomed_cli::run(&args)
}

fn main() -> Result<(), Box<dyn Error>> {
    // A command that needs no release at all.
    print!("{}", run(&["sctid", "22298006"])?);

    // Write a small random release, then use it like any other.
    let dir = std::env::temp_dir().join(format!("snomed-cli-example-{}", std::process::id()));
    let dir = dir.to_str().ok_or("temp dir is not UTF-8")?;
    print!(
        "{}",
        run(&["random", dir, "--concepts", "200", "--seed", "5"])?
    );
    print!("{}", run(&["validate", dir])?);
    print!("{}", run(&["lookup", dir, "138875005"])?);
    let ecl = run(&["ecl", dir, "< 138875005"])?;
    // The first line is the match count; the rest list each concept.
    if let Some(count) = ecl.lines().next() {
        println!("{count}");
    }

    // Argument errors are values too: a UsageError carrying clap's message.
    match run(&["load"]) {
        Err(error) if error.downcast_ref::<snomed_cli::UsageError>().is_some() => {
            println!("usage error, as expected:\n{error}");
        }
        other => println!("unexpected: {other:?}"),
    }
    std::fs::remove_dir_all(dir)?;
    Ok(())
}

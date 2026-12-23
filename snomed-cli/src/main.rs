//! The `snomed` binary: hands its arguments and output streams to
//! [`snomed_cli::run_binary`]. All logic lives in the library so it can be
//! tested without spawning this binary (`agents/cli-engineer.md`).

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: this workspace contains no `unsafe`, and
// the compiler enforces that rather than a grep.

use std::io;
use std::process::ExitCode;

fn main() -> ExitCode {
    let args = std::env::args_os().skip(1);
    ExitCode::from(snomed_cli::run_binary(
        args,
        &mut io::stdout(),
        &mut io::stderr(),
    ))
}

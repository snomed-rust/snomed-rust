#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: this workspace contains no `unsafe`, and
// the compiler enforces that rather than a grep.

fn run() -> Result<String, Box<dyn std::error::Error>> {
    let mut args = Vec::new();
    for (index, arg) in std::env::args_os().skip(1).enumerate() {
        let arg = arg.into_string().map_err(|_| {
            #[expect(
                clippy::arithmetic_side_effects,
                reason = "RCA-EXC-2: CLI argv count is bounded well below usize::MAX"
            )]
            let position = index + 1;
            format!("argument {position} is not valid Unicode")
        })?;
        args.push(arg);
    }
    snomed_cli::run(&args)
}

fn main() {
    match run() {
        Ok(output) => print!("{output}"),
        Err(e) => {
            if let Some(failed) = e.downcast_ref::<snomed_cli::ValidationFailed>() {
                print!("{}", failed.report);
            }
            eprintln!("error: {e}");
            std::process::exit(1);
        }
    }
}

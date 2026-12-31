//! The `snomed` command line: SCTID validation, release loading, concept
//! lookup, ECL queries, NDJSON export, release validation, OWL
//! classification, necessary normal form, and fake release generation.
//!
//! Installing this crate (`cargo install snomed-cli`) installs one binary,
//! **`snomed`**. Its subcommands:
//!
//! | Subcommand | What it does | Built on |
//! |---|---|---|
//! | `sctid <ID>` | validate an SCTID and show its structure | `snomed-core` (spec/04) |
//! | `load <RELEASE_DIR> [--full]` | load a release, summarize what loaded and what was skipped | `snomed-store` (spec/02, spec/09) |
//! | `lookup <RELEASE_DIR> <ID>` | FSN, synonyms, parents, children | `snomed-store` |
//! | `ecl <RELEASE_DIR> <EXPRESSION>` | evaluate an ECL expression | `snomed-ecl` (spec/10) |
//! | `export <INPUT> [OUTPUT] [--full]` | one RF2 file, or a whole release, to NDJSON | `snomed-rf2`, `snomed-store` |
//! | `validate <RELEASE_DIR> [--full] [--module-version ID=DATE]...` | referential integrity, IS-A acyclicity, module dependencies | `snomed-store` (spec/07, spec/08) |
//! | `classify <RELEASE_DIR> [CONCEPT_ID] [--full]` | EL classification of the OWL refset | `snomed-owl`, `snomed-classify` (spec/12, spec/13) |
//! | `nnf <RELEASE_DIR> [CONCEPT_ID] [--full]` | necessary normal form | `snomed-classify` (spec/14) |
//! | `fake <OUTPUT_DIR> [OPTIONS]` | write a fake, fictional RF2 release | `snomed-fake` (spec/15) |
//!
//! `snomed help <SUBCOMMAND>` (or `snomed <SUBCOMMAND> --help`) describes
//! each one's arguments and defaults.
//!
//! # Try it without a licence
//!
//! ```sh
//! snomed fake ./release --concepts 2000   # fictional; add --seed N to repeat a run
//! snomed validate ./release
//! snomed ecl ./release "<< 138875005"
//! snomed classify ./release
//! ```
//!
//! # Design
//!
//! This crate is a thin presentation layer: every subcommand is a few lines
//! of formatting around calls into the library crates. New domain logic
//! belongs in those crates, not here (`agents/cli-engineer.md`).
//!
//! Argument parsing uses [clap](https://docs.rs/clap)'s builder API — the
//! workspace's one external dependency, recorded in `plan.md` — with
//! default features off and no derive macros, so it pulls in no proc-macro
//! crates and every line of the command definition runs under test (the
//! exact-coverage gate, `spec/rust-coverage.md`).
//!
//! The output streams, failures and exit status follow spec/16.
//!
//! [`run`] is the entry point. It returns the formatted output as a
//! `String` instead of printing, so every subcommand is testable without
//! spawning the binary:
//!
//! ```
//! let args = ["sctid".to_string(), "22298006".to_string()];
//! let output = snomed_cli::run(&args).unwrap();
//! assert!(output.contains("component type: Concept"));
//!
//! // Argument errors come back as a UsageError carrying clap's message.
//! let error = snomed_cli::run(&["sctid".to_string()]).unwrap_err();
//! assert!(error.downcast_ref::<snomed_cli::UsageError>().is_some());
//! ```
//!
//! # Trademarks
//!
//! SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of
//! International Health Terminology Standards Development Organisation
//! (IHTSDO). Use of the trademarks does not constitute endorsement of this
//! product by IHTSDO. This project is an independent work: it is not
//! affiliated with, endorsed by, or certified by SNOMED International, and it
//! ships no SNOMED CT content.

#![forbid(unsafe_code)]
#![cfg_attr(coverage_nightly, feature(coverage_attribute))]
#![cfg_attr(coverage_nightly, allow(unused_features))]
// Per spec/rust-no-unsafe/index.md: this workspace contains no `unsafe`, and
// the compiler enforces that rather than a grep.

mod json;

use std::error::Error;
use std::ffi::OsString;
use std::fmt::Write as _;
use std::fs::{self, File, OpenOptions};
use std::hash::{BuildHasher, RandomState};
use std::io::{self, BufReader, BufWriter};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Instant;

use snomed_core::components::{
    AlternateIdentifier, Concept, Description, Relationship, RelationshipConcreteValue,
};
use snomed_core::sctid::SctId;
use snomed_core::time::EffectiveTime;
use snomed_rf2::filename::{RefsetKind, ReleaseFileName};
use snomed_rf2::reader::Rf2Reader;
use snomed_rf2::record::Rf2Record;
use snomed_rf2::refset::{
    AssociationRefsetMember, AttributeValueRefsetMember, ComponentAnnotationRefsetMember,
    DescriptionTypeRefsetMember, ExtendedMapRefsetMember, LanguageRefsetMember,
    MemberAnnotationRefsetMember, ModuleDependencyRefsetMember, MrcmAttributeDomainRefsetMember,
    MrcmAttributeRangeRefsetMember, MrcmDomainRefsetMember, MrcmModuleScopeRefsetMember,
    OrderedAssociationRefsetMember, OrderedComponentRefsetMember, OwlExpressionRefsetMember,
    RefsetDescriptorRefsetMember, SimpleMapRefsetMember, SimpleRefsetMember,
};
use snomed_rf2::release_type::ReleaseType;
use snomed_store::{is_release_named, LoadReport, SnapshotStore, SnapshotStoreBuilder};

use clap::error::ErrorKind;
use clap::{value_parser, Arg, ArgAction, ArgMatches, Command};
use snomed_ecl::{ExpressionConstraint, FieldSelection, MemberFieldRow, SchemeAliasMap};
use snomed_fake::{generate, FakeOptions};
use snomed_owl::Axiom;

/// One subcommand: its clap definition and the function that runs it.
///
/// `define` builds the clap [`Command`] (name, help, arguments); `run` reads
/// the matched arguments back out and calls the subcommand's `cmd_*`
/// function. Adding a subcommand means adding one entry to [`SUBCOMMANDS`]
/// and one `cmd_*` function — see `agents/cli-engineer.md`.
struct Subcommand {
    name: &'static str,
    define: fn() -> Command,
    run: Run,
}

/// Runs a subcommand on its matched arguments and returns its answer.
type Run = fn(&ArgMatches, Notes<'_>, Option<&mut dyn io::Write>) -> Result<String, Box<dyn Error>>;

/// Receives one line at a time of what is worth knowing but is not the
/// answer, such as skipped files and elapsed time (spec/16 rules 1 and 2).
type Notes<'a> = &'a mut dyn FnMut(&str);

/// Every subcommand, in `--help` order. The command line is built from this
/// table and dispatched through it, so the two cannot disagree.
const SUBCOMMANDS: [Subcommand; 9] = [
    Subcommand {
        name: "sctid",
        define: || {
            Command::new("sctid")
                .about("Validate an SCTID and show its structure")
                .arg(
                    Arg::new("id")
                        .value_name("ID")
                        .required(true)
                        .help("The SCTID to check"),
                )
        },
        run: |m, _, _| cmd_sctid(text(m, "id")),
    },
    Subcommand {
        name: "load",
        define: || {
            Command::new("load")
                .about("Load a release directory, print a summary")
                .arg(release_dir())
                .arg(full())
        },
        run: |m, notes, _| {
            cmd_load(
                text(m, "release_dir"),
                release_type(m.get_flag("full")),
                notes,
            )
        },
    },
    Subcommand {
        name: "lookup",
        define: || {
            Command::new("lookup")
                .about("Look up a concept: FSN, synonyms, parents, children")
                .arg(release_dir())
                .arg(
                    Arg::new("id")
                        .value_name("ID")
                        .required(true)
                        .help("The concept SCTID"),
                )
        },
        run: |m, notes, _| cmd_lookup(text(m, "release_dir"), text(m, "id"), notes),
    },
    Subcommand {
        name: "ecl",
        define: || {
            Command::new("ecl")
                .about("Evaluate an ECL expression (quote it)")
                .arg(release_dir())
                .arg(
                    Arg::new("expression")
                        .value_name("EXPRESSION")
                        .required(true)
                        .help("The ECL expression, as one argument"),
                )
                .arg(
                    Arg::new("alias")
                        .long("alias")
                        .value_name("NAME=SCTID")
                        .action(ArgAction::Append)
                        .help("Name an identifier scheme, for NAME#code (repeatable)"),
                )
        },
        run: |m, notes, _| {
            let aliases = scheme_aliases(m.get_many::<String>("alias").into_iter().flatten())?;
            cmd_ecl(
                text(m, "release_dir"),
                text(m, "expression"),
                &aliases,
                notes,
            )
        },
    },
    Subcommand {
        name: "export",
        define: || {
            Command::new("export")
                .about(
                    "Convert one RF2 file to NDJSON (stdout if no output file), or every \
                     exportable file in a release directory into an output directory",
                )
                .arg(
                    Arg::new("input")
                        .value_name("INPUT")
                        .required(true)
                        .help("An RF2 file, or a release directory"),
                )
                .arg(
                    Arg::new("output")
                        .value_name("OUTPUT")
                        .help("The output file (optional for a file), or the output directory"),
                )
                .arg(full())
        },
        run: |m, notes, stdout| {
            cmd_export(
                text(m, "input"),
                optional_text(m, "output"),
                m.get_flag("full"),
                notes,
                stdout,
            )
        },
    },
    Subcommand {
        name: "validate",
        define: || {
            Command::new("validate")
                .about("Check referential integrity, IS-A acyclicity, and module dependencies")
                .arg(release_dir())
                .arg(full())
                .arg(
                    Arg::new("module_version")
                        .long("module-version")
                        .value_name("MODULE_ID=YYYYMMDD")
                        .action(ArgAction::Append)
                        .help("An authoritative module version, repeatable"),
                )
        },
        run: |m, notes, _| {
            let flags: Vec<String> = m
                .get_many::<String>("module_version")
                .into_iter()
                .flatten()
                .cloned()
                .collect();
            cmd_validate(
                text(m, "release_dir"),
                release_type(m.get_flag("full")),
                &flags,
                notes,
            )
        },
    },
    Subcommand {
        name: "classify",
        define: || {
            Command::new("classify")
                .about(
                    "Classify the release's OWL axioms; show one concept's entailed \
                     supertypes, or a summary",
                )
                .arg(release_dir())
                .arg(concept_id())
                .arg(full())
        },
        run: |m, notes, _| {
            cmd_classify(
                text(m, "release_dir"),
                optional_text(m, "concept_id"),
                release_type(m.get_flag("full")),
                notes,
            )
        },
    },
    Subcommand {
        name: "nnf",
        define: || {
            Command::new("nnf")
                .about(
                    "Necessary normal form: proximal parents and redundancy-reduced \
                     attributes, or a summary",
                )
                .arg(release_dir())
                .arg(concept_id())
                .arg(full())
        },
        run: |m, notes, _| {
            cmd_nnf(
                text(m, "release_dir"),
                optional_text(m, "concept_id"),
                release_type(m.get_flag("full")),
                notes,
            )
        },
    },
    Subcommand {
        name: "fake",
        define: fake_command,
        run: |m, _, _| cmd_fake(m),
    },
];

fn release_dir() -> Arg {
    Arg::new("release_dir")
        .value_name("RELEASE_DIR")
        .required(true)
        .help("An unzipped RF2 release directory")
}

fn full() -> Arg {
    Arg::new("full")
        .long("full")
        .action(ArgAction::SetTrue)
        .help("Read the Full view instead of the Snapshot")
}

fn concept_id() -> Arg {
    Arg::new("concept_id")
        .value_name("CONCEPT_ID")
        .help("Show this concept instead of a summary")
}

/// `fake`'s options, one per [`FakeOptions`] field, each defaulting to
/// [`FakeOptions::default`]'s value, except that the seed defaults to a
/// random one (spec/15 rule 10).
fn fake_command() -> Command {
    let defaults = FakeOptions::default();
    let number = |id: &'static str, default: String, help: &'static str| {
        Arg::new(id)
            .long(id.replace('_', "-"))
            .value_parser(value_parser!(u64))
            .default_value(default)
            .help(help)
    };
    let percent = |id: &'static str, default: u8, help: &'static str| {
        Arg::new(id)
            .long(id.replace('_', "-"))
            .value_parser(value_parser!(u8))
            .default_value(default.to_string())
            .help(help)
    };
    Command::new("fake")
        .about("Write a fake, fictional RF2 release (spec/15)")
        .arg(
            Arg::new("output_dir")
                .value_name("OUTPUT_DIR")
                .required(true)
                .help("Directory to write into; created if missing, existing files are never overwritten"),
        )
        .arg(
            Arg::new("seed")
                .long("seed")
                .value_parser(value_parser!(u64))
                .help("Repeat the run that printed this seed, given its other options too [default: random]"),
        )
        .arg(number(
            "concepts",
            defaults.concepts.to_string(),
            "Concepts below the top-level hierarchies",
        ))
        .arg(number(
            "top_level",
            defaults.top_level.to_string(),
            "Top-level hierarchies under the root",
        ))
        .arg(number(
            "attribute_types",
            defaults.attribute_types.to_string(),
            "Fictional attribute types (zero disables both percentages)",
        ))
        .arg(number(
            "refsets",
            defaults.refsets.to_string(),
            "Fictional simple refsets",
        ))
        .arg(percent(
            "attribute_percent",
            defaults.attribute_percent,
            "Percentage of concepts with a role group of attributes",
        ))
        .arg(percent(
            "defined_percent",
            defaults.defined_percent,
            "Percentage of concepts with attributes that are fully defined",
        ))
        .arg(number(
            "first_item",
            defaults.first_item.to_string(),
            "First item identifier of every generated SCTID",
        ))
        .arg(
            Arg::new("effective_time")
                .long("effective-time")
                .value_name("YYYYMMDD")
                .value_parser(EffectiveTime::parse)
                .default_value(defaults.effective_time.to_string())
                .help("effectiveTime of the first release version"),
        )
        .arg(number(
            "releases",
            defaults.releases.to_string(),
            "Release versions, a year apart; more than one also writes Full and Delta",
        ))
}

/// The whole command line.
fn command() -> Command {
    SUBCOMMANDS.iter().fold(
        Command::new("snomed")
            // A repeated flag is accepted, the last one winning.
            .args_override_self(true)
            .version(env!("CARGO_PKG_VERSION"))
            .about("snomed — local SNOMED CT RF2 toolkit")
            .after_help(
                "<RELEASE_DIR> is an unzipped RF2 release directory. Commands read its\n\
                 Snapshot view by default; pass `--full` to `load`, `validate`,\n\
                 `classify`, `nnf`, or directory `export` to read the Full view.",
            ),
        |command, subcommand| command.subcommand((subcommand.define)()),
    )
}

/// A required string argument's value. clap has already rejected a command
/// line without it, so the empty fallback is never reached.
fn text<'a>(matches: &'a ArgMatches, id: &str) -> &'a str {
    matches.get_one::<String>(id).map_or("", String::as_str)
}

fn optional_text<'a>(matches: &'a ArgMatches, id: &str) -> Option<&'a str> {
    matches.get_one::<String>(id).map(String::as_str)
}

/// A command line clap rejected: the message and usage clap rendered,
/// without its own leading `error: `, which the binary adds.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct UsageError {
    /// clap's rendered message, usage line, and hint.
    pub message: String,
}

impl std::fmt::Display for UsageError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl Error for UsageError {}

/// Parses `args` (the subcommand and its arguments, without the program
/// name) and returns the subcommand's formatted output. An empty command
/// line, `help`, `--help`, and `--version` return the rendered text as
/// output; any other argument error is a [`UsageError`].
///
/// # Errors
///
/// A [`UsageError`] for a command line clap rejects; a
/// [`ValidationFailed`] when `validate` finds issues (its report is in the
/// error); otherwise the library crate's own error (a [`snomed_core::sctid::SctIdError`],
/// `snomed_store::LoadError`, `snomed_ecl::EclError`, `snomed_fake::FakeError`, …).
///
/// ```
/// let dir = std::env::temp_dir().join(format!("snomed-cli-doc-{}", std::process::id()));
/// # let _ = std::fs::remove_dir_all(&dir);
/// let dir = dir.to_str().unwrap().to_string();
/// let run = |args: &[&str]| {
///     let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
///     snomed_cli::run(&args)
/// };
///
/// let written = run(&["fake", &dir, "--concepts", "50"]).unwrap();
/// assert!(written.starts_with("wrote 6 file(s)"));
/// let report = run(&["validate", &dir]).unwrap();
/// assert!(report.contains("no issues found"));
/// # std::fs::remove_dir_all(&dir).unwrap();
/// ```
pub fn run(args: &[String]) -> Result<String, Box<dyn Error>> {
    run_with_notes(args, &mut |_| {})
}

/// [`run`], passing each note to `notes` as it arises, without a line ending:
/// the files a release directory's loader skipped, and elapsed time. The
/// binary prints them to standard error (spec/16 rules 1 and 2).
///
/// # Errors
///
/// As for [`run`].
pub fn run_with_notes(
    args: &[String],
    notes: &mut dyn FnMut(&str),
) -> Result<String, Box<dyn Error>> {
    dispatch(args, notes, None)
}

fn dispatch(
    args: &[String],
    notes: Notes<'_>,
    stdout: Option<&mut dyn io::Write>,
) -> Result<String, Box<dyn Error>> {
    let argv = std::iter::once("snomed").chain(args.iter().map(String::as_str));
    let mut cli = command();
    let matches = match cli.try_get_matches_from_mut(argv) {
        Ok(matches) => matches,
        Err(error) => return parse_failure(&error),
    };
    let selected = matches.subcommand().and_then(|(name, matched)| {
        SUBCOMMANDS
            .iter()
            .find(|sub| sub.name == name)
            .map(|sub| (sub, matched))
    });
    match selected {
        Some((sub, matched)) => (sub.run)(matched, notes, stdout),
        None => Ok(cli.render_help().to_string()),
    }
}

/// The whole `snomed` binary except the process around it: runs `args`,
/// writes the answer to `out` and notes and errors to `err`, and returns the
/// exit status (spec/16).
pub fn run_binary(
    args: impl IntoIterator<Item = OsString>,
    out: &mut dyn io::Write,
    err: &mut dyn io::Write,
) -> u8 {
    // Nothing useful can be done when standard error itself fails.
    let result = unicode_args(args).and_then(|args| {
        dispatch(
            &args,
            &mut |note| {
                let _ = writeln!(err, "{note}");
            },
            Some(out),
        )
    });
    let (answer, mut failure) = match result {
        Ok(answer) => (answer, None),
        Err(error) => {
            let report = error.downcast_ref::<ValidationFailed>();
            let report = report.map_or(String::new(), |failed| failed.report.clone());
            (report, Some(error.to_string()))
        }
    };
    if let Err(error) = out.write_all(answer.as_bytes()).and_then(|()| out.flush()) {
        if error.kind() != io::ErrorKind::BrokenPipe {
            failure = Some(format!("cannot write the output: {error}"));
        }
    }
    match failure {
        Some(message) => {
            let _ = writeln!(err, "error: {message}");
            1
        }
        None => 0,
    }
}

fn unicode_args(args: impl IntoIterator<Item = OsString>) -> Result<Vec<String>, Box<dyn Error>> {
    args.into_iter()
        .zip(1u64..)
        .map(|(arg, position)| {
            arg.into_string()
                .map_err(|_| format!("argument {position} is not valid Unicode").into())
        })
        .collect()
}

/// Help and version requests are output; every other parse failure is a
/// [`UsageError`].
fn parse_failure(error: &clap::Error) -> Result<String, Box<dyn Error>> {
    let rendered = error.render().to_string();
    match error.kind() {
        ErrorKind::DisplayHelp | ErrorKind::DisplayVersion => Ok(rendered),
        _ => Err(Box::new(UsageError {
            message: rendered
                .strip_prefix("error: ")
                .unwrap_or(&rendered)
                .trim_end()
                .to_string(),
        })),
    }
}

fn release_type(full: bool) -> ReleaseType {
    if full {
        ReleaseType::Full
    } else {
        ReleaseType::Snapshot
    }
}

fn cmd_sctid(raw: &str) -> Result<String, Box<dyn Error>> {
    let id = SctId::parse(raw)?;

    let mut out = String::new();
    let _ = writeln!(out, "{id}");
    let component_type = component_type_label(id);
    let _ = writeln!(out, "  component type: {}", component_type);
    let _ = writeln!(
        out,
        "  format:         {}",
        if id.is_long_format() {
            "long (extension)"
        } else {
            "short (International)"
        }
    );
    let _ = writeln!(out, "  partition:      {:02}", id.partition());
    if let Some(ns) = id.namespace() {
        let _ = writeln!(out, "  namespace:      {ns:07}");
    }
    let _ = writeln!(out, "  item id:        {}", id.item_identifier());
    let _ = writeln!(out, "  check digit:    {}", id.check_digit());
    Ok(out)
}

fn component_type_label(id: SctId) -> String {
    match id.component_type() {
        Some(component_type) => component_type.to_string(),
        None => "unknown".to_string(),
    }
}

/// Loads `dir`, noting how long it took.
fn load(
    dir: &str,
    release_type: ReleaseType,
    notes: Notes<'_>,
) -> Result<(SnapshotStore, LoadReport), Box<dyn Error>> {
    let start = Instant::now();
    let mut builder = SnapshotStoreBuilder::new();
    let report = builder.load_release_dir(Path::new(dir), release_type)?;
    let store = builder.build();
    notes(&format!("read {dir} in {:.2?}", start.elapsed()));
    Ok((store, report))
}

/// What was loaded and what was skipped, and why.
fn load_summary(report: &LoadReport) -> String {
    let mut out = format!(
        "loaded {} file(s), skipped {}",
        report.loaded.len(),
        report.skipped.len()
    );
    for (path, reason) in &report.skipped {
        let _ = write!(out, "\n  skipped {}: {reason}", path.display());
    }
    out
}

/// [`load`] for commands whose answer is not about the files themselves: the
/// summary is a note (spec/16 rule 2).
fn load_quietly(
    dir: &str,
    release_type: ReleaseType,
    notes: Notes<'_>,
) -> Result<(SnapshotStore, LoadReport), Box<dyn Error>> {
    let (store, report) = load(dir, release_type, notes)?;
    notes(&load_summary(&report));
    Ok((store, report))
}

/// The Snapshot of `dir`, or an error if it holds no concepts to query
/// (spec/16 rule 3).
fn load_concepts(dir: &str, notes: Notes<'_>) -> Result<SnapshotStore, Box<dyn Error>> {
    let (store, _) = load_quietly(dir, ReleaseType::Snapshot, notes)?;
    if store.concept_count() == 0 {
        return Err(format!("no concepts loaded from {dir}: nothing to query").into());
    }
    Ok(store)
}

fn cmd_load(
    dir: &str,
    release_type: ReleaseType,
    notes: Notes<'_>,
) -> Result<String, Box<dyn Error>> {
    let (store, report) = load(dir, release_type, notes)?;
    let summary = load_summary(&report);
    if report.loaded.is_empty() {
        notes(&summary);
        return Err(format!("no {release_type} release files loaded from {dir}").into());
    }
    Ok(format!(
        "{summary}\nconcepts: {} ({} active)\n",
        store.concept_count(),
        store.active_concepts().count()
    ))
}

/// `validate` found issues, or found nothing to check: the complete report
/// is in `report`. The binary prints it to stdout (like a clean report) and
/// exits non-zero, so a release pipeline cannot pass a bad or empty release.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ValidationFailed {
    /// The full `validate` output, exactly as a clean run would print it.
    pub report: String,
}

impl std::fmt::Display for ValidationFailed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("validation failed")
    }
}

impl Error for ValidationFailed {}

fn parse_module_version_flag(spec: &str) -> Result<(SctId, EffectiveTime), Box<dyn Error>> {
    let Some((module, date)) = spec.split_once('=') else {
        return Err(format!(
            "invalid `--module-version` `{spec}`: expected `<module-id>=<YYYYMMDD>`"
        )
        .into());
    };
    Ok((SctId::parse(module)?, EffectiveTime::parse(date)?))
}

fn cmd_validate(
    dir: &str,
    release_type: ReleaseType,
    module_version_flags: &[String],
    notes: Notes<'_>,
) -> Result<String, Box<dyn Error>> {
    let module_versions = module_version_flags
        .iter()
        .map(|flag| parse_module_version_flag(flag))
        .collect::<Result<Vec<_>, _>>()?;
    let (store, files) = load_quietly(dir, release_type, notes)?;
    let mut out = String::new();
    write_unchecked_files(&mut out, &files);
    let report = store.validate_with_module_versions(module_versions);

    if report.is_clean() {
        if store.concept_count() == 0 {
            let _ = writeln!(out, "no concepts loaded: nothing to validate");
            return Err(Box::new(ValidationFailed { report: out }));
        }
        let _ = writeln!(
            out,
            "no issues found ({} concepts checked)",
            store.concept_count()
        );
        return Ok(out);
    }

    let _ = writeln!(out, "{} issue(s) found:", report.issue_count());
    write_ids(
        &mut out,
        "dangling description concept references",
        &report.dangling_description_concepts,
    );
    write_ids(
        &mut out,
        "dangling relationship source references",
        &report.dangling_relationship_sources,
    );
    write_ids(
        &mut out,
        "dangling relationship destination references",
        &report.dangling_relationship_destinations,
    );
    write_ids(
        &mut out,
        "concepts on a cyclic IS-A path",
        &report.cyclic_concepts,
    );
    write_ids(
        &mut out,
        "active concepts with no IS-A parent (spec/07 rule 2)",
        &report.rootless_concepts,
    );
    write_ids(
        &mut out,
        "active concepts with only inactive IS-A parents (spec/07 rule 2)",
        &report.concepts_with_only_inactive_parents,
    );
    write_ids(
        &mut out,
        "refset members naming a missing component",
        &report.dangling_member_components,
    );
    write_ids(
        &mut out,
        "member annotations naming a missing member",
        &report.dangling_annotation_members,
    );
    write_ids(
        &mut out,
        "UUIDs used by multiple refset member types",
        &report.conflicting_member_ids,
    );
    write_ids(
        &mut out,
        "components with contradictory rows (spec/09 rule 5)",
        &report.contradictory_component_ids,
    );
    write_ids(
        &mut out,
        "refset members with contradictory rows (spec/09 rule 5)",
        &report.contradictory_member_ids,
    );
    let identifiers: Vec<String> = report
        .contradictory_alternate_identifiers
        .iter()
        .map(|(scheme, code)| format!("{scheme}#{code}"))
        .collect();
    write_ids(
        &mut out,
        "alternate identifiers with contradictory rows (spec/09 rule 5)",
        &identifiers,
    );
    if !report.unsatisfied_module_dependencies.is_empty() {
        let _ = writeln!(
            out,
            "  module dependencies whose target module is not loaded at the required version (spec/08 rule 5) ({}):",
            report.unsatisfied_module_dependencies.len()
        );
        for id in &report.unsatisfied_module_dependencies {
            let _ = writeln!(out, "    {id}");
        }
    }
    if !report.unverified_module_dependencies.is_empty() {
        let _ = writeln!(
            out,
            "  module dependencies whose target module version is not verified (spec/08 rule 5) ({}):",
            report.unverified_module_dependencies.len()
        );
        for id in &report.unverified_module_dependencies {
            let _ = writeln!(out, "    {id}");
        }
    }
    Err(Box::new(ValidationFailed { report: out }))
}

/// Lists the skipped files that are release files by name: a clean report says
/// nothing about them (spec/16 rule 4).
fn write_unchecked_files(out: &mut String, files: &LoadReport) {
    let unchecked: Vec<_> = files
        .skipped
        .iter()
        .filter(|(path, _)| {
            is_release_named(path)
                || path
                    .file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| ReleaseFileName::parse(name).is_ok())
        })
        .collect();
    if unchecked.is_empty() {
        return;
    }
    let _ = writeln!(out, "{} release file(s) not checked:", unchecked.len());
    for (path, reason) in unchecked {
        let _ = writeln!(out, "  {}: {reason}", path.display());
    }
}

fn write_ids(out: &mut String, label: &str, ids: &[impl std::fmt::Display]) {
    if ids.is_empty() {
        return;
    }
    let _ = writeln!(out, "  {label} ({}):", ids.len());
    for id in ids {
        let _ = writeln!(out, "    {id}");
    }
}

/// Fails for a concept that is neither loaded nor named by an axiom, rather
/// than answering about it (spec/16 rule 3).
fn require_known(store: &SnapshotStore, id: SctId, in_axioms: bool) -> Result<(), Box<dyn Error>> {
    if in_axioms || store.concept(id).is_some() {
        Ok(())
    } else {
        Err(format!("{id}: not in the release").into())
    }
}

/// Parses every active OWLExpression refset member in the loaded release
/// and runs `snomed-classify`'s EL completion over the result. With a
/// `concept-id`, shows that concept's entailed supertypes (spec/13);
/// without one, a summary. A row that fails to parse (an OWL construct
/// `snomed-owl` doesn't support yet, spec/12) is skipped and reported —
/// same "don't let one bad row block everything else" philosophy as
/// `load`/`validate`, not a hard error.
fn cmd_classify(
    dir: &str,
    concept_id: Option<&str>,
    release_type: ReleaseType,
    notes: Notes<'_>,
) -> Result<String, Box<dyn Error>> {
    let concept_id = concept_id.map(SctId::parse).transpose()?;

    let (store, _) = load_quietly(dir, release_type, notes)?;
    let mut out = String::new();
    let axioms = load_owl_axioms(&store, &mut out)?;

    let report = snomed_classify::classify(&axioms);
    if !report.skipped.is_empty() {
        let _ = writeln!(
            out,
            "{} construct(s) not modeled during classification:",
            report.skipped.len()
        );
        write_capped(&mut out, &report.skipped, write_skipped_construct);
    }

    match concept_id {
        Some(id) => {
            require_known(
                &store,
                id,
                report.classification.concepts().any(|c| c == id),
            )?;
            let mut supers: Vec<SctId> = report.classification.subsumers(id).collect();
            supers.sort();
            let _ = writeln!(
                out,
                "{id} is entailed to be subsumed by {} concept(s):",
                supers.len()
            );
            for s in supers {
                let name = concept_name(&store, s);
                let _ = writeln!(out, "  {s}  {name}");
            }
        }
        None => {
            let concepts: Vec<SctId> = report.classification.concepts().collect();
            let mut total_pairs = 0usize;
            for &concept in &concepts {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "RCA-EXC-2: total entailed pairs in-memory fits in usize"
                )]
                {
                    total_pairs += report.classification.subsumers(concept).count();
                }
            }
            let _ = writeln!(
                out,
                "{} concept(s) classified, {total_pairs} entailed subsumption pair(s) total",
                concepts.len()
            );
        }
    }
    Ok(out)
}

/// Parses every active OWLExpression refset member in `store`, reporting
/// (into `out`) how many parsed versus failed — a row that fails to parse
/// (an OWL construct `snomed-owl` doesn't support yet, spec/12) is
/// skipped and reported, not a hard error, same philosophy as
/// `load`/`validate`. Shared by `classify` and `nnf`, the two subcommands
/// that both start from "every OWL axiom in this release".
///
/// No readable axiom at all is an error: there is nothing to reason about
/// (spec/16 rule 3).
fn load_owl_axioms(store: &SnapshotStore, out: &mut String) -> Result<Vec<Axiom>, Box<dyn Error>> {
    let mut axioms = Vec::new();
    let mut parse_failures: Vec<(SctId, String)> = Vec::new();
    for member in store.all_owl_expression_members() {
        // spec/12: OWL Ontology refset rows (762103008) carry Prefix/Ontology
        // headers rather than concept axioms, even though both share the
        // `sct2_sRefset_OWLExpression` pattern.
        if member.core.refset_id == snomed_core::constants::OWL_ONTOLOGY_REFSET {
            continue;
        }
        match snomed_owl::parse(&member.owl_expression) {
            Ok(axiom) => axioms.push(axiom),
            Err(e) => parse_failures.push((member.core.referenced_component_id, e.to_string())),
        }
    }
    if axioms.is_empty() {
        return Err(match parse_failures.first() {
            Some((id, why)) => format!(
                "none of the {} OWL axiom(s) could be parsed; the first, on {id}: {why}",
                parse_failures.len()
            ),
            None => "no OWL axioms loaded: nothing to classify".to_string(),
        }
        .into());
    }
    let _ = writeln!(
        out,
        "OWL axioms: {} parsed, {} failed to parse",
        axioms.len(),
        parse_failures.len()
    );
    write_capped(out, &parse_failures, write_parse_failure);
    Ok(axioms)
}

/// Computes the necessary normal form (spec/14) of the release's OWL
/// axioms: proximal (non-redundant) entailed parents, plus role-grouped,
/// redundancy-reduced attributes — built on `snomed-classify`'s
/// classification, one layer up from `classify` itself. With a
/// `concept-id`, shows that concept's form; without one, a summary.
fn cmd_nnf(
    dir: &str,
    concept_id: Option<&str>,
    release_type: ReleaseType,
    notes: Notes<'_>,
) -> Result<String, Box<dyn Error>> {
    let concept_id = concept_id.map(SctId::parse).transpose()?;

    let (store, _) = load_quietly(dir, release_type, notes)?;
    let mut out = String::new();
    let axioms = load_owl_axioms(&store, &mut out)?;

    let report = snomed_classify::necessary_normal_form(&axioms);
    if !report.skipped.is_empty() {
        let _ = writeln!(
            out,
            "{} construct(s) not modeled while computing necessary normal form:",
            report.skipped.len()
        );
        write_capped(&mut out, &report.skipped, write_skipped_construct);
    }

    if let Some(id) = concept_id {
        require_known(&store, id, report.forms.contains_key(&id))?;
    }
    match concept_id {
        Some(id) => match report.forms.get(&id) {
            Some(form) => {
                let _ = writeln!(out, "{id} necessary normal form:");
                let _ = writeln!(out, "  is-a ({}):", form.is_a.len());
                for &parent in &form.is_a {
                    let _ = writeln!(out, "    {parent}  {}", concept_name(&store, parent));
                }
                let _ = writeln!(out, "  attributes ({}):", form.attributes.len());
                for attr in &form.attributes {
                    let _ = writeln!(
                        out,
                        "    group {}: {} ({})  =  {} ({})",
                        attr.group,
                        attr.type_id,
                        concept_name(&store, attr.type_id),
                        attr.destination_id,
                        concept_name(&store, attr.destination_id)
                    );
                }
                if report.incomplete.contains(&id) {
                    let _ = writeln!(
                        out,
                        "  incomplete: this form omits a concrete value or an unmodeled attribute"
                    );
                }
            }
            None => {
                let _ = writeln!(
                    out,
                    "{id}: no necessary normal form (not named by any input axiom)"
                );
            }
        },
        None => {
            let concept_count = report.forms.len();
            let mut total_parents = 0usize;
            let mut total_attributes = 0usize;
            for form in report.forms.values() {
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "RCA-EXC-2: total in-memory parent and attribute counts fit in usize"
                )]
                {
                    total_parents += form.is_a.len();
                    total_attributes += form.attributes.len();
                }
            }
            let _ = writeln!(
                out,
                "{concept_count} concept(s), {total_parents} proximal parent(s), \
                 {total_attributes} attribute(s) total"
            );
            if !report.incomplete.is_empty() {
                let _ = writeln!(
                    out,
                    "{} form(s) omit a concrete value or an unmodeled attribute",
                    report.incomplete.len()
                );
            }
        }
    }
    Ok(out)
}

/// Writes at most the first 5 items via `write_one`, then a "... and N
/// more" line if there were more — used for lists that could be large
/// (parse failures, skipped constructs) where dumping every one would
/// swamp the summary this subcommand is meant to give.
fn write_capped<T>(out: &mut String, items: &[T], write_one: fn(&mut String, &T)) {
    const CAP: usize = 5;
    for item in items.iter().take(CAP) {
        write_one(out, item);
    }
    if let Some(rest) = items.get(CAP..).filter(|rest| !rest.is_empty()) {
        let _ = writeln!(out, "  ... and {} more", rest.len());
    }
}

fn write_skipped_construct(out: &mut String, skipped: &snomed_classify::SkippedConstruct) {
    let _ = writeln!(out, "  {skipped}");
}

fn write_parse_failure(out: &mut String, failure: &(SctId, String)) {
    let (id, reason) = failure;
    let _ = writeln!(out, "  parse error on {id}: {reason}");
}

fn concept_name(store: &SnapshotStore, id: SctId) -> &str {
    match store.fsn(id) {
        Some(description) => description.term.as_str(),
        None => "?",
    }
}

/// A seed for a `fake` run that was not given one (spec/15 rule 10). The
/// standard library's only source of randomness is the keys of its hash maps,
/// so this hashes nothing with new keys. It keeps 32 bits, which are easier to
/// type again than 64.
fn random_seed() -> u64 {
    RandomState::new().hash_one(()) >> 32_i32
}

/// Generates a fake release (spec/15) and writes it under `OUTPUT_DIR`.
fn cmd_fake(matches: &ArgMatches) -> Result<String, Box<dyn Error>> {
    let number = |id: &str, default: u64| matches.get_one::<u64>(id).copied().unwrap_or(default);
    let percent = |id: &str, default: u8| matches.get_one::<u8>(id).copied().unwrap_or(default);
    let output_dir = text(matches, "output_dir");
    let mut options = FakeOptions::default();
    let seed = matches.get_one::<u64>("seed").copied();
    options.seed = seed.unwrap_or_else(random_seed);
    options.concepts = number("concepts", options.concepts);
    options.top_level = number("top_level", options.top_level);
    options.attribute_types = number("attribute_types", options.attribute_types);
    options.refsets = number("refsets", options.refsets);
    options.attribute_percent = percent("attribute_percent", options.attribute_percent);
    options.defined_percent = percent("defined_percent", options.defined_percent);
    options.first_item = number("first_item", options.first_item);
    options.effective_time = matches
        .get_one::<EffectiveTime>("effective_time")
        .copied()
        .unwrap_or(options.effective_time);
    options.releases = number("releases", options.releases);
    let release = generate(&options)?;
    let views: &[ReleaseType] = if options.releases == 1 {
        &[ReleaseType::Snapshot]
    } else {
        &[ReleaseType::Full, ReleaseType::Snapshot, ReleaseType::Delta]
    };
    let written = release.write_views(Path::new(output_dir), views)?;

    let is_a = release
        .relationships
        .iter()
        .filter(|r| r.type_id == snomed_core::constants::IS_A)
        .count();
    let mut out = String::new();
    let _ = writeln!(out, "wrote {} file(s) to {output_dir}", written.len());
    let _ = writeln!(out, "  concepts:               {}", release.concepts.len());
    let _ = writeln!(
        out,
        "  descriptions:           {}",
        release.descriptions.len()
    );
    let _ = writeln!(
        out,
        "  inferred relationships: {} ({is_a} IS-A)",
        release.relationships.len()
    );
    let _ = writeln!(
        out,
        "  OWL axioms:             {}",
        release.owl_members.len()
    );
    let _ = writeln!(
        out,
        "  language members:       {}",
        release.language_members.len()
    );
    let _ = writeln!(
        out,
        "  simple refset members:  {}",
        release.simple_members.len()
    );
    let _ = writeln!(out, "  seed:                   {}", options.seed);
    if seed.is_none() {
        let _ = writeln!(
            out,
            "to write this release again: the same options and --seed {}",
            options.seed
        );
    }
    Ok(out)
}

fn cmd_lookup(dir: &str, id_raw: &str, notes: Notes<'_>) -> Result<String, Box<dyn Error>> {
    let id = SctId::parse(id_raw)?;
    let store = load_concepts(dir, notes)?;

    let mut out = String::new();
    let Some(concept) = store.concept(id) else {
        return Err(format!("{id}: not found in this snapshot").into());
    };
    let _ = writeln!(
        out,
        "{id}  active={}  module={}",
        concept.active, concept.module_id
    );
    if let Some(fsn) = store.fsn(id) {
        let _ = writeln!(out, "  FSN: {}", fsn.term);
    }
    for description in store.descriptions_of(id) {
        if description.active && description.is_synonym() {
            let _ = writeln!(out, "  synonym: {}", description.term);
        }
    }
    write_related(&mut out, "parents", store.parents(id), &store);
    write_related(&mut out, "children", store.children(id), &store);
    Ok(out)
}

fn write_related(out: &mut String, label: &str, ids: &[SctId], store: &SnapshotStore) {
    if ids.is_empty() {
        return;
    }
    let _ = writeln!(out, "  {label}:");
    for &id in ids {
        let name = concept_name(store, id);
        let _ = writeln!(out, "    {id}  {name}");
    }
}

/// `--alias`'s values as the map `ecl` resolves `NAME#code` with (spec/16 rule 9).
fn scheme_aliases<'a>(
    values: impl Iterator<Item = &'a String>,
) -> Result<SchemeAliasMap, Box<dyn Error>> {
    let mut aliases = SchemeAliasMap::new();
    for value in values {
        let parsed = value
            .split_once('=')
            .filter(|(name, _)| !name.is_empty())
            .and_then(|(name, id)| SctId::parse(id).ok().map(|id| (name, id)));
        let Some((name, id)) = parsed else {
            return Err(format!("--alias {value}: expected NAME=SCTID").into());
        };
        aliases.insert(name, id);
    }
    Ok(aliases)
}

fn cmd_ecl(
    dir: &str,
    expr_str: &str,
    aliases: &SchemeAliasMap,
    notes: Notes<'_>,
) -> Result<String, Box<dyn Error>> {
    let expr = snomed_ecl::parse_with_aliases(expr_str, aliases)?;
    let store = load_concepts(dir, notes)?;
    if let ExpressionConstraint::MemberFieldSelection { fields, .. } = &expr {
        if !expr.is_concept_valued() {
            return snomed_ecl::evaluate_fields(&expr, &store)
                .map(|rows| field_rows(fields, &rows))
                .map_err(Box::from);
        }
    }
    let matches = snomed_ecl::evaluate(&expr, &store);
    let mut sorted: Vec<SctId> = matches.into_iter().collect();
    sorted.sort();

    let mut out = String::new();
    let _ = writeln!(out, "{} match(es)", sorted.len());
    for id in sorted {
        let name = concept_name(&store, id);
        let _ = writeln!(out, "{id}  {name}");
    }
    Ok(out)
}

/// The rows of a field selection that is not a set of concepts (spec/16 rule 8).
fn field_rows(selection: &FieldSelection, rows: &[MemberFieldRow]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{} row(s)", rows.len());
    for row in rows {
        let columns: Vec<String> = match selection {
            FieldSelection::Wildcard => row
                .fields
                .iter()
                .map(|(name, value)| format!("{name}={value}"))
                .collect(),
            FieldSelection::Fields(names) => names
                .iter()
                .filter_map(|name| row.fields.get(name).map(|value| format!("{name}={value}")))
                .collect(),
        };
        let _ = writeln!(out, "{}", columns.join("\t"));
    }
    out
}

/// An export that failed, naming its input and any destination (spec/16 rule 5).
#[derive(Debug)]
struct ExportError {
    destination: Option<PathBuf>,
    path: PathBuf,
    source: Box<dyn Error>,
}

impl ExportError {
    fn new(path: &Path, destination: Option<&Path>, source: Box<dyn Error>) -> Self {
        ExportError {
            destination: destination.map(Path::to_owned),
            path: path.to_path_buf(),
            source,
        }
    }
}

impl std::fmt::Display for ExportError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let input = self.path.display();
        match &self.destination {
            Some(output) => write!(
                f,
                "exporting {input} to {}: {}",
                output.display(),
                self.source
            ),
            None => write!(f, "exporting {input}: {}", self.source),
        }
    }
}

impl Error for ExportError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        Some(self.source.as_ref())
    }
}

/// Dispatches to single-file mode (`export <rf2-file> [output-file]`) or
/// whole-release-directory mode (`export <release-dir> <output-dir>
/// [--full]`), auto-detected by whether the first argument is a directory —
/// so the common single-file shape needs no extra flag.
fn cmd_export(
    input: &str,
    output: Option<&str>,
    full: bool,
    notes: Notes<'_>,
    stdout: Option<&mut dyn io::Write>,
) -> Result<String, Box<dyn Error>> {
    let is_dir = Path::new(input).is_dir();
    if full && !is_dir {
        return Err(format!(
            "{input} is not a directory: `--full` is for exporting a release directory"
        )
        .into());
    }
    if is_dir {
        let out_dir = output.ok_or("usage: snomed export <RELEASE_DIR> <OUTPUT_DIR> [--full]")?;
        cmd_export_dir(input, out_dir, release_type(full), notes)
    } else {
        cmd_export_file(input, output, stdout)
    }
}

/// Converts one RF2 file to NDJSON, dispatching by (content type, summary)
/// exactly like `SnapshotStoreBuilder::load_release_dir`'s internal
/// dispatch — same content types, just serialized instead of stored.
fn cmd_export_file(
    input: &str,
    output: Option<&str>,
    stdout: Option<&mut dyn io::Write>,
) -> Result<String, Box<dyn Error>> {
    let path = Path::new(input);
    let failure = |source| ExportError::new(path, output.map(Path::new), source);
    let file_name = utf8_file_name(path).map_err(failure)?;
    let parsed = ReleaseFileName::parse(file_name).map_err(|e| failure(e.into()))?;
    let export = exporter_for(&parsed).map_err(|e| failure(e.into()))?;

    match (output, stdout) {
        (Some(out_path), _) => {
            protect_inputs([path])(Path::new(out_path))?;
            let line_count =
                export(path, ExportTarget::File(Path::new(out_path))).map_err(failure)?;
            Ok(format!("wrote {line_count} line(s) to {out_path}\n"))
        }
        (None, Some(out)) => match export(path, ExportTarget::Stream(out)) {
            Ok(_) => Ok(String::new()),
            Err(e)
                if e.downcast_ref::<io::Error>()
                    .is_some_and(|err| err.kind() == io::ErrorKind::BrokenPipe) =>
            {
                Ok(String::new())
            }
            Err(e) => Err(failure(e).into()),
        },
        (None, None) => {
            let mut ndjson = String::new();
            export(path, ExportTarget::Buffer(&mut ndjson)).map_err(failure)?;
            Ok(ndjson)
        }
    }
}

/// Exports every exportable RF2 file under a release directory in one
/// invocation, mirroring `list_release_files` + per-file dispatch rather
/// than duplicating directory-walking/release-view-filtering logic here —
/// that's real domain logic and belongs in `snomed-store` (see
/// `agents/cli-engineer.md`). One `<file-stem>.ndjson` is written per
/// exported file, flattened into `out_dir`. Duplicate output names are
/// rejected before writing any files. Unsupported content types
/// are skipped and reported, same as `load`; malformed data in a
/// recognized file is a hard error, same as `load`.
fn cmd_export_dir(
    dir: &str,
    out_dir: &str,
    release_type: ReleaseType,
    notes: Notes<'_>,
) -> Result<String, Box<dyn Error>> {
    let mut skips = Vec::new();
    let files =
        snomed_store::list_all_release_files_with_skips(Path::new(dir), &mut |path, reason| {
            skips.push((path.to_owned(), reason.to_owned()));
        })?;
    let check_destination = protect_inputs(files.iter().map(|(path, _)| path.as_path()));
    let mut jobs = Vec::new();
    let mut outputs = std::collections::BTreeMap::new();
    for (path, parsed) in files
        .iter()
        .filter(|(_, file)| file.release_type == release_type)
    {
        let export = match exporter_for(parsed) {
            Ok(export) => export,
            Err(reason) => {
                skips.push((path.clone(), reason));
                continue;
            }
        };
        let name = format!("{}.ndjson", parsed.file_stem());
        let destination = Path::new(out_dir).join(&name);
        // Compare ASCII-lowercased filenames so case-differing stems do not
        // overwrite each other on case-insensitive filesystems (macOS/Windows).
        if let Some(first) = outputs.insert(name.to_ascii_lowercase(), path) {
            return Err(format!(
                "{} and {} would both export to {name}",
                first.display(),
                path.display(),
            )
            .into());
        }
        jobs.push((path, destination, export));
    }

    skips.sort();
    let skipped = skips.len();
    for (path, reason) in skips {
        notes(&format!("  skipped {}: {reason}", path.display()));
    }
    if jobs.is_empty() {
        return Err(format!("no exportable {release_type} release files in {dir}").into());
    }

    // Every destination is checked before any is written: reject inputs across
    // all release views and refuse distinct outputs whose resolved publication
    // paths target the same file (spec/02-release-types.md, "Exporting").
    let mut published = std::collections::BTreeMap::new();
    for (path, destination, _) in &jobs {
        check_destination(destination)?;
        let target = publication_key(destination)?;
        if let Some(first) = published.insert(target, path.as_path()) {
            return Err(format!(
                "{} and {} would both publish to {}",
                first.display(),
                path.display(),
                destination.display(),
            )
            .into());
        }
    }

    fs::create_dir_all(out_dir).map_err(|e| format!("creating output directory {out_dir}: {e}"))?;
    let exported = jobs.len();
    for (path, destination, export) in jobs {
        export(path, ExportTarget::File(&destination))
            .map_err(|source| ExportError::new(path, Some(&destination), source))?;
    }

    Ok(format!(
        "exported {exported} file(s), skipped {skipped} to {out_dir}\n"
    ))
}

fn utf8_file_name(path: &Path) -> Result<&str, Box<dyn Error>> {
    match path.file_name() {
        Some(name) => match name.to_str() {
            Some(name) => Ok(name),
            None => Err("input file name is not valid UTF-8".into()),
        },
        None => Err("input file name is not valid UTF-8".into()),
    }
}

enum ExportTarget<'a> {
    Buffer(&'a mut String),
    Stream(&'a mut dyn io::Write),
    File(&'a Path),
}

type Exporter = fn(&Path, ExportTarget<'_>) -> Result<usize, Box<dyn Error>>;

/// Selects the typed exporter from the file name before opening any files.
fn exporter_for(f: &ReleaseFileName) -> Result<Exporter, String> {
    macro_rules! export {
        ($record:ty, $to_json:path) => {
            Ok(|path, target| export_rows::<$record, _>(path, target, $to_json))
        };
    }
    match f.content_type.as_str() {
        "Concept" => export!(Concept, json::concept_to_json),
        "Description" | "TextDefinition" => {
            export!(Description, json::description_to_json)
        }
        "Relationship" | "StatedRelationship" => {
            export!(Relationship, json::relationship_to_json)
        }
        "RelationshipConcreteValues" => export!(
            RelationshipConcreteValue,
            json::relationship_concrete_value_to_json
        ),
        "Identifier" => export!(AlternateIdentifier, json::alternate_identifier_to_json),
        _ => match f.refset_kind() {
            Some(RefsetKind::Simple) => export!(SimpleRefsetMember, json::simple_refset_to_json),
            Some(RefsetKind::Language) => {
                export!(LanguageRefsetMember, json::language_refset_to_json)
            }
            Some(RefsetKind::Association) => {
                export!(AssociationRefsetMember, json::association_refset_to_json)
            }
            Some(RefsetKind::AttributeValue) => {
                export!(
                    AttributeValueRefsetMember,
                    json::attribute_value_refset_to_json
                )
            }
            Some(RefsetKind::SimpleMap) => {
                export!(SimpleMapRefsetMember, json::simple_map_refset_to_json)
            }
            Some(RefsetKind::OwlExpression) => {
                export!(
                    OwlExpressionRefsetMember,
                    json::owl_expression_refset_to_json
                )
            }
            Some(RefsetKind::ExtendedMap) => {
                export!(ExtendedMapRefsetMember, json::extended_map_refset_to_json)
            }
            Some(RefsetKind::ModuleDependency) => export!(
                ModuleDependencyRefsetMember,
                json::module_dependency_refset_to_json
            ),
            Some(RefsetKind::RefsetDescriptor) => export!(
                RefsetDescriptorRefsetMember,
                json::refset_descriptor_refset_to_json
            ),
            Some(RefsetKind::DescriptionType) => export!(
                DescriptionTypeRefsetMember,
                json::description_type_refset_to_json
            ),
            Some(RefsetKind::MrcmModuleScope) => export!(
                MrcmModuleScopeRefsetMember,
                json::mrcm_module_scope_refset_to_json
            ),
            Some(RefsetKind::MrcmDomain) => {
                export!(MrcmDomainRefsetMember, json::mrcm_domain_refset_to_json)
            }
            Some(RefsetKind::MrcmAttributeDomain) => {
                export!(
                    MrcmAttributeDomainRefsetMember,
                    json::mrcm_attribute_domain_refset_to_json
                )
            }
            Some(RefsetKind::MrcmAttributeRange) => export!(
                MrcmAttributeRangeRefsetMember,
                json::mrcm_attribute_range_refset_to_json
            ),
            Some(RefsetKind::OrderedComponent) => export!(
                OrderedComponentRefsetMember,
                json::ordered_component_refset_to_json
            ),
            Some(RefsetKind::OrderedAssociation) => export!(
                OrderedAssociationRefsetMember,
                json::ordered_association_refset_to_json
            ),
            Some(RefsetKind::ComponentAnnotation) => {
                export!(
                    ComponentAnnotationRefsetMember,
                    json::component_annotation_refset_to_json
                )
            }
            Some(RefsetKind::MemberAnnotation) => {
                export!(
                    MemberAnnotationRefsetMember,
                    json::member_annotation_refset_to_json
                )
            }
            None => Err(format!(
                "content type `{}` (summary `{}`) is not yet exportable",
                f.content_type, f.summary
            )),
        },
    }
}

fn write_stream<T, F>(
    reader: Rf2Reader<BufReader<File>, T>,
    writer: &mut dyn io::Write,
    to_json: F,
) -> Result<usize, Box<dyn Error>>
where
    T: Rf2Record,
    F: Fn(&T) -> String,
{
    let mut count = 0usize;
    for row in reader {
        writeln!(writer, "{}", to_json(&row?))?;
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: row count increments once per streamed RF2 row"
        )]
        {
            count += 1;
        }
    }
    writer.flush()?;
    Ok(count)
}

/// Include aliases through symbolic links and hard links.
#[cfg(unix)]
fn file_identity(path: &Path) -> Option<(u64, u64)> {
    use std::os::unix::fs::MetadataExt;
    fs::metadata(path).ok().map(|m| (m.dev(), m.ino()))
}

/// Portable fallback. Replacing a hard link leaves the input's contents alone.
#[cfg(not(unix))]
fn file_identity(path: &Path) -> Option<PathBuf> {
    fs::canonicalize(path).ok()
}

/// Index all views once. Keep the first input in traversal order for diagnostics.
fn protect_inputs<'a>(
    inputs: impl IntoIterator<Item = &'a Path>,
) -> impl Fn(&Path) -> Result<(), Box<dyn Error>> + 'a {
    let mut protected = std::collections::HashMap::new();
    for path in inputs {
        if let Some(key) = file_identity(path) {
            protected.entry(key).or_insert(path);
        }
    }
    move |destination| match file_identity(destination).and_then(|key| protected.get(&key)) {
        Some(input) => Err(format!(
            "output {} is an input file ({}); choose another output",
            destination.display(),
            input.display(),
        )
        .into()),
        None => Ok(()),
    }
}

/// Where a file that does not exist yet should be created: `destination`, or,
/// if that is a symbolic link, the path the chain of links ends at.
fn resolve_new_target(destination: &Path) -> Result<PathBuf, Box<dyn Error>> {
    let mut target = destination.to_path_buf();
    // The usual platform limit on links followed in one path.
    for _ in 0_i32..40_i32 {
        let Ok(next) = fs::read_link(&target) else {
            return Ok(target);
        };
        // An absolute `next` replaces the whole path.
        target = target.with_file_name(next);
    }
    Err(format!("{}: too many symbolic links", destination.display()).into())
}

/// Canonicalizes a destination's resolved publication path so directory export
/// can detect two jobs targeting the same existing or not-yet-created file.
fn publication_key(destination: &Path) -> Result<PathBuf, Box<dyn Error>> {
    if let Ok(canonical) = fs::canonicalize(destination) {
        return Ok(PathBuf::from(
            canonical.to_string_lossy().to_ascii_lowercase(),
        ));
    }
    let resolved = resolve_new_target(destination)?;
    let parent = resolved.parent().unwrap_or(Path::new(""));
    let name = resolved.file_name().unwrap_or(resolved.as_os_str());
    let target = match fs::canonicalize(parent) {
        Ok(canonical_parent) => canonical_parent.join(name),
        Err(_) => resolved,
    };
    Ok(PathBuf::from(target.to_string_lossy().to_ascii_lowercase()))
}

/// Publishes one output file only when all of it has been written
/// (spec/02-release-types.md, "Exporting"): writes a temporary file beside
/// the destination, then renames it into place. A destination that exists and
/// is not a regular file, such as `/dev/null` or a pipe, is written directly.
fn write_replacing(
    destination: &Path,
    write: impl FnOnce(&mut dyn io::Write) -> Result<usize, Box<dyn Error>>,
) -> Result<usize, Box<dyn Error>> {
    static NEXT: AtomicU64 = AtomicU64::new(0);

    let existing = fs::metadata(destination).ok();
    if existing.as_ref().is_some_and(|found| !found.is_file()) {
        return write(&mut BufWriter::new(File::create(destination)?));
    }
    // An existing destination must be writable, and a link to it stays a
    // link: the file it names is the one replaced.
    let target = match existing {
        Some(_) => OpenOptions::new()
            .write(true)
            .open(destination)
            .and_then(|_| fs::canonicalize(destination))?,
        None => resolve_new_target(destination)?,
    };
    let temporary = target.with_file_name(format!(
        ".snomed-export-{}-{}.tmp",
        std::process::id(),
        NEXT.fetch_add(1, Ordering::Relaxed),
    ));
    let file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&temporary)?;
    let published = existing
        .map_or(Ok(()), |found| file.set_permissions(found.permissions()))
        .map_err(Box::<dyn Error>::from)
        .and_then(|()| write(&mut BufWriter::new(file)))
        .and_then(|count| {
            fs::rename(&temporary, &target)
                .map(|()| count)
                .map_err(Box::<dyn Error>::from)
        });
    if published.is_err() {
        // The export's own error is the one worth reporting.
        let _ = fs::remove_file(&temporary);
    }
    published
}

fn export_rows<T, F>(
    path: &Path,
    target: ExportTarget<'_>,
    to_json: F,
) -> Result<usize, Box<dyn Error>>
where
    T: Rf2Record,
    F: Fn(&T) -> String,
{
    let file = File::open(path)?;
    let reader = Rf2Reader::<_, T>::new(BufReader::new(file))?;
    match target {
        ExportTarget::Stream(out) => write_stream(reader, out, to_json),
        ExportTarget::Buffer(out) => {
            let mut count = 0usize;
            for row in reader {
                out.push_str(&to_json(&row?));
                out.push('\n');
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "RCA-EXC-2: each row appends >= 2 bytes to in-memory buffer"
                )]
                {
                    count += 1;
                }
            }
            Ok(count)
        }
        ExportTarget::File(destination) => {
            write_replacing(destination, |writer| write_stream(reader, writer, to_json))
        }
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    fn args(strs: &[&str]) -> Vec<String> {
        strs.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn no_args_prints_usage() {
        let out = run(&[]).unwrap();
        assert!(out.contains("Usage: snomed [COMMAND]"), "{out}");
    }

    #[test]
    fn help_and_version_are_output_not_errors() {
        for flags in [&["help"][..], &["--help"], &["-h"], &["help", "fake"]] {
            let out = run(&args(flags)).unwrap();
            assert!(out.contains("Usage: snomed"), "{flags:?}: {out}");
        }
        let version = run(&args(&["--version"])).unwrap();
        assert_eq!(version, format!("snomed {}\n", env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn unknown_command_errors() {
        let err = run(&args(&["nope"])).unwrap_err();
        let usage = err.downcast_ref::<UsageError>().unwrap();
        assert!(
            usage.message.starts_with("unrecognized subcommand 'nope'"),
            "{usage}"
        );
        assert!(!usage.message.ends_with('\n'));
        assert_eq!(err.to_string(), usage.message);
    }

    #[test]
    fn sctid_reports_structure() {
        let out = run(&args(&["sctid", "138875005"])).unwrap();
        assert!(out.contains("component type: Concept"));
        assert!(out.contains("short (International)"));
    }

    #[test]
    fn sctid_rejects_malformed_input() {
        let err = run(&args(&["sctid", "not-an-id"])).unwrap_err();
        assert!(!err.to_string().is_empty());
    }

    #[test]
    fn load_missing_dir_errors() {
        let err = run(&args(&["load"])).unwrap_err();
        assert!(err.to_string().contains("Usage: snomed load"), "{err}");
    }

    #[test]
    fn sctid_reports_extension_namespace() {
        let id = SctId::compose(
            1234,
            snomed_core::sctid::ComponentType::Concept,
            Some(1000124),
        )
        .unwrap();
        let out = run(&args(&["sctid", &id.to_string()])).unwrap();
        assert!(out.contains("long (extension)"));
        assert!(out.contains("namespace:      1000124"));
    }

    #[test]
    fn load_accepts_full_and_rejects_extras() {
        assert_eq!(release_type(true), ReleaseType::Full);
        assert_eq!(release_type(false), ReleaseType::Snapshot);
        let error = run(&args(&["load", "one", "two"])).unwrap_err();
        assert!(
            error.to_string().contains("unexpected argument 'two'"),
            "{error}"
        );
    }

    #[test]
    fn commands_validate_required_arguments_before_io() {
        for command in [
            "sctid", "load", "validate", "lookup", "ecl", "classify", "nnf", "export",
        ] {
            let error = run(&args(&[command])).unwrap_err();
            assert!(error.to_string().contains("Usage:"), "{command}: {error}");
        }

        for command in ["classify", "nnf"] {
            let error = run(&args(&[command, "--full"])).unwrap_err();
            assert!(error.to_string().contains("Usage:"), "{command}: {error}");
        }

        let error = run(&args(&["export", "one", "two", "three"])).unwrap_err();
        assert!(
            error.to_string().contains("Usage: snomed export"),
            "{error}"
        );
        let error = run(&args(&["export", "one", "--full"])).unwrap_err();
        assert!(
            error.to_string().contains("one is not a directory"),
            "{error}"
        );
    }

    #[test]
    fn commands_propagate_io_identifier_and_rf2_failures() {
        let missing = "/definitely/not/a/snomed-release";
        for command in ["load", "validate", "classify", "nnf", "ecl"] {
            let mut command_args = vec![command.to_string(), missing.to_string()];
            if command == "ecl" {
                command_args.push("*".to_string());
            }
            assert!(run(&command_args).is_err(), "{command} hid a load failure");
        }
        assert!(run(&args(&["lookup", missing, "138875005"])).is_err());
        assert!(run(&args(&["lookup", missing, "not-an-id"])).is_err());

        let root = std::env::temp_dir().join(format!(
            "snomed-cli-unit-errors-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let root_text = root.to_str().unwrap();
        assert!(run(&args(&["classify", root_text, "not-an-id"])).is_err());
        assert!(run(&args(&["nnf", root_text, "not-an-id"])).is_err());

        let missing_file = root.join("sct2_Concept_Snapshot_INT_20240131.txt");
        assert!(run(&args(&["export", missing_file.to_str().unwrap()])).is_err());

        let destination = root.join("missing-input.ndjson");
        let error = cmd_export_file(missing_file.to_str().unwrap(), destination.to_str(), None)
            .unwrap_err();
        assert!(error.to_string().contains("missing-input.ndjson"));
        assert!(!destination.exists());

        fs::write(&missing_file, "malformed header\n").unwrap();
        assert!(run(&args(&["export", missing_file.to_str().unwrap()])).is_err());

        fs::write(
            &missing_file,
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\nmalformed\n",
        )
        .unwrap();
        assert!(run(&args(&["export", missing_file.to_str().unwrap()])).is_err());

        fs::write(
            &missing_file,
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
             138875005\t20240131\t1\t900000000000207008\t900000000000074008\n",
        )
        .unwrap();
        let lookup = run(&args(&["lookup", root_text, "138875005"])).unwrap();
        assert!(lookup.contains("active=true"));
        assert!(!lookup.contains("FSN:"));
        let unwritable = root.join("missing-parent/out.ndjson");
        assert!(run(&args(&[
            "export",
            missing_file.to_str().unwrap(),
            unwritable.to_str().unwrap(),
        ]))
        .is_err());

        let out_file = root.join("out-file");
        fs::write(&out_file, "not a directory").unwrap();
        assert!(cmd_export_dir(
            root_text,
            out_file.to_str().unwrap(),
            ReleaseType::Snapshot,
            &mut |_| {}
        )
        .is_err());

        let release = root.join("release");
        let out_dir = root.join("out-dir");
        fs::create_dir_all(&release).unwrap();
        let malformed = release.join("sct2_Concept_Snapshot_INT_20240131.txt");
        fs::write(&malformed, "malformed header\n").unwrap();
        assert!(cmd_export_dir(
            release.to_str().unwrap(),
            out_dir.to_str().unwrap(),
            ReleaseType::Snapshot,
            &mut |_| {}
        )
        .is_err());

        fs::write(
            &malformed,
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
             138875005\t20240131\t1\t900000000000207008\t900000000000074008\n",
        )
        .unwrap();
        fs::create_dir_all(&out_dir).unwrap();
        fs::create_dir_all(out_dir.join("sct2_Concept_Snapshot_INT_20240131.ndjson")).unwrap();
        assert!(cmd_export_dir(
            release.to_str().unwrap(),
            out_dir.to_str().unwrap(),
            ReleaseType::Snapshot,
            &mut |_| {}
        )
        .is_err());

        assert!(cmd_export_dir(
            missing,
            out_dir.to_str().unwrap(),
            ReleaseType::Snapshot,
            &mut |_| {}
        )
        .is_err());

        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn unchecked_identifier_and_non_utf8_path_helpers_are_total() {
        assert_eq!(component_type_label(SctId::new_unchecked(1)), "unknown");
        assert!(cmd_export_file("/", None, None).is_err());

        #[cfg(unix)]
        {
            use std::ffi::OsString;
            use std::os::unix::ffi::OsStringExt;

            let path = std::path::PathBuf::from(OsString::from_vec(b"invalid-\xff.txt".to_vec()));
            assert!(utf8_file_name(&path).is_err());
        }
    }

    #[test]
    fn every_export_shape_propagates_typed_field_errors() {
        let root = std::env::temp_dir().join(format!(
            "snomed-cli-export-fields-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&root);
        fs::create_dir_all(&root).unwrap();
        let common = "id\teffectiveTime\tactive\tmoduleId";
        let member = format!("{common}\trefsetId\treferencedComponentId");
        let cases = [
            ("sct2_Concept_Snapshot_INT_20190731.txt", format!("{common}\tdefinitionStatusId")),
            ("sct2_Description_Snapshot-en_INT_20190731.txt", format!("{common}\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId")),
            ("sct2_Relationship_Snapshot_INT_20190731.txt", format!("{common}\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId")),
            ("sct2_RelationshipConcreteValues_Snapshot_INT_20190731.txt", format!("{common}\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId")),
            ("sct2_Identifier_Snapshot_INT_20190731.txt", "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId".to_string()),
            ("der2_Refset_SimpleSnapshot_INT_20190731.txt", member.clone()),
            ("der2_cRefset_LanguageSnapshot-en_INT_20190731.txt", format!("{member}\tacceptabilityId")),
            ("der2_cRefset_AssociationSnapshot_INT_20190731.txt", format!("{member}\ttargetComponentId")),
            ("der2_cRefset_AttributeValueSnapshot_INT_20190731.txt", format!("{member}\tvalueId")),
            ("der2_sRefset_SimpleMapSnapshot_INT_20190731.txt", format!("{member}\tmapTarget")),
            ("der2_iisssccRefset_ExtendedMapSnapshot_INT_20190731.txt", format!("{member}\tmapGroup\tmapPriority\tmapRule\tmapAdvice\tmapTarget\tcorrelationId\tmapCategoryId")),
            ("der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt", format!("{member}\towlExpression")),
            ("der2_ssRefset_ModuleDependencySnapshot_INT_20190731.txt", format!("{member}\tsourceEffectiveTime\ttargetEffectiveTime")),
            ("der2_cciRefset_RefsetDescriptorSnapshot_INT_20190731.txt", format!("{member}\tattributeDescription\tattributeType\tattributeOrder")),
            ("der2_ciRefset_DescriptionTypeSnapshot_INT_20190731.txt", format!("{member}\tdescriptionFormat\tdescriptionLength")),
            ("der2_sssssssRefset_MRCMDomainSnapshot_INT_20190731.txt", format!("{member}\tdomainConstraint\tparentDomain\tproximalPrimitiveConstraint\tproximalPrimitiveRefinement\tdomainTemplateForPrecoordination\tdomainTemplateForPostcoordination\tguideURL")),
            ("der2_cissccRefset_MRCMAttributeDomainSnapshot_INT_20190731.txt", format!("{member}\tdomainId\tgrouped\tattributeCardinality\tattributeInGroupCardinality\truleStrengthId\tcontentTypeId")),
            ("der2_ssccRefset_MRCMAttributeRangeSnapshot_INT_20190731.txt", format!("{member}\trangeConstraint\tattributeRule\truleStrengthId\tcontentTypeId")),
            ("der2_cRefset_MRCMModuleScopeSnapshot_INT_20190731.txt", format!("{member}\tmrcmRuleRefsetId")),
            ("der2_iRefset_OrderedComponentSnapshot_INT_20190731.txt", format!("{member}\torder")),
            ("der2_ciRefset_OrderedAssociationSnapshot_INT_20190731.txt", format!("{member}\ttargetComponentId\torder")),
            ("der2_scsRefset_ComponentAnnotationStringValueSnapshot_INT_20190731.txt", format!("{member}\tlanguageDialectCode\ttypeId\tvalue")),
            ("der2_sscsRefset_MemberAnnotationStringValueSnapshot_INT_20190731.txt", format!("{member}\treferencedMemberId\tlanguageDialectCode\ttypeId\tvalue")),
        ];
        for (name, header) in cases {
            let valid_row = header
                .split('\t')
                .map(|column| match column {
                    "id" if name.starts_with("sct2_Concept") => "138875005".to_string(),
                    "id" if name.starts_with("sct2_Description") => {
                        SctId::compose(1001, snomed_core::sctid::ComponentType::Description, None)
                            .unwrap()
                            .to_string()
                    }
                    "id" if name.starts_with("sct2_") => {
                        SctId::compose(1001, snomed_core::sctid::ComponentType::Relationship, None)
                            .unwrap()
                            .to_string()
                    }
                    "id" => "80000000-0000-4000-8000-000000000001".to_string(),
                    "alternateIdentifier" => "CODE-1".to_string(),
                    "referencedMemberId" => "90000000-0000-4000-8000-000000000001".to_string(),
                    "effectiveTime" | "sourceEffectiveTime" | "targetEffectiveTime" => {
                        "20190731".to_string()
                    }
                    "active" | "grouped" => "1".to_string(),
                    "mapGroup" | "mapPriority" | "attributeOrder" | "descriptionLength"
                    | "order" | "relationshipGroup" => "1".to_string(),
                    "languageCode" => "en".to_string(),
                    "languageDialectCode" => "en-GB".to_string(),
                    "value" if name.contains("RelationshipConcreteValues") => "#1".to_string(),
                    "moduleId" => "900000000000207008".to_string(),
                    "definitionStatusId" => "900000000000074008".to_string(),
                    "caseSignificanceId" => "900000000000448009".to_string(),
                    "characteristicTypeId" => "900000000000011006".to_string(),
                    "modifierId" => "900000000000451002".to_string(),
                    "attributeDescription" | "attributeType" | "descriptionFormat" => {
                        "138875005".to_string()
                    }
                    column if column.ends_with("Id") => "138875005".to_string(),
                    _ => "x".to_string(),
                })
                .collect::<Vec<_>>()
                .join("\t");
            let invalid_fields = header
                .split('\t')
                .map(|_| "x")
                .collect::<Vec<_>>()
                .join("\t");
            let path = root.join(name);
            assert!(run(&args(&["export", path.to_str().unwrap()])).is_err());
            fs::write(&path, "").unwrap();
            assert!(run(&args(&["export", path.to_str().unwrap()])).is_err());
            fs::write(&path, "wrong\n").unwrap();
            assert!(run(&args(&["export", path.to_str().unwrap()])).is_err());
            fs::write(&path, format!("{header}\n{invalid_fields}\n")).unwrap();
            assert!(run(&args(&["export", path.to_str().unwrap()])).is_err());
            fs::write(&path, format!("{header}\n{valid_row}\n")).unwrap();
            assert!(!run(&args(&["export", path.to_str().unwrap()]))
                .unwrap()
                .is_empty());
        }
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn summary_writers_handle_empty_present_and_capped_lists() {
        let id = SctId::parse("138875005").unwrap();
        let mut out = String::new();
        let empty: &[SctId] = &[];
        write_ids(&mut out, "none", empty);
        assert!(out.is_empty());
        write_ids(&mut out, "roots", &[id]);
        assert!(out.contains("roots (1)"));

        let values = [1_i32, 2_i32, 3_i32, 4_i32, 5_i32, 6_i32];
        write_capped(&mut out, &values, |out, value| {
            let _ = writeln!(out, "  {value}");
        });
        assert!(out.contains("... and 1 more"));
        assert!(!out.contains("  6\n"));

        write_parse_failure(&mut out, &(id, "bad axiom".to_string()));
        assert!(out.contains("parse error on 138875005: bad axiom"));
        let skipped = [snomed_classify::SkippedConstruct::ReflexiveProperty(id); 6];
        write_capped(&mut out, &skipped, write_skipped_construct);
        assert!(out.contains("ReflexiveObjectProperty"));
        let failures = std::array::from_fn::<_, 6, _>(|_| (id, "bad axiom".to_string()));
        write_capped(&mut out, &failures, write_parse_failure);
        assert_eq!(concept_name(&SnapshotStore::builder().build(), id), "?");
    }

    #[test]
    fn streaming_export_propagates_write_and_flush_errors() {
        struct FailOnWrite;
        impl io::Write for FailOnWrite {
            fn write(&mut self, _buf: &[u8]) -> io::Result<usize> {
                Err(io::Error::other("write failed"))
            }
            fn flush(&mut self) -> io::Result<()> {
                Ok(())
            }
        }
        struct FailOnFlush;
        impl io::Write for FailOnFlush {
            fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
                Ok(buf.len())
            }
            fn flush(&mut self) -> io::Result<()> {
                Err(io::Error::other("flush failed"))
            }
        }

        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("snomed-cli-stream-{}-{nanos}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        let input = dir.join("sct2_Concept_Snapshot_INT_20190731.txt");
        fs::write(
            &input,
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
             138875005\t20190731\t1\t900000000000207008\t900000000000074008\n",
        )
        .unwrap();
        let reader =
            || Rf2Reader::<_, Concept>::new(BufReader::new(File::open(&input).unwrap())).unwrap();
        assert!(write_stream(reader(), &mut FailOnWrite, json::concept_to_json).is_err());
        assert!(write_stream(reader(), &mut FailOnFlush, json::concept_to_json).is_err());

        let bad_row = dir.join("sct2_Concept_Snapshot_INT_20190732.txt");
        fs::write(
            &bad_row,
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
             not-an-id\t20190731\t1\t900000000000207008\t900000000000074008\n",
        )
        .unwrap();
        let bad_reader =
            Rf2Reader::<_, Concept>::new(BufReader::new(File::open(&bad_row).unwrap())).unwrap();
        assert!(write_stream(bad_reader, &mut Vec::new(), json::concept_to_json).is_err());

        // `export --full` with a non-directory path still routes through directory export
        // (exercising the `--full` branch of `cmd_export`), and `lookup` skips inactive synonyms.
        let missing_dir = dir.join("does-not-exist");
        let out_dir = dir.join("out");
        assert!(run(&[
            "export".into(),
            "--full".into(),
            missing_dir.display().to_string(),
            out_dir.display().to_string(),
        ])
        .is_err());

        let desc_id =
            SctId::compose(9901, snomed_core::sctid::ComponentType::Description, None).unwrap();
        fs::write(
            dir.join("sct2_Description_Snapshot-en_INT_20190731.txt"),
            format!(
                "id\teffectiveTime\tactive\tmoduleId\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n\
                 {desc_id}\t20190731\t0\t900000000000207008\t138875005\ten\t900000000000013009\tRetired synonym\t900000000000448009\n"
            ),
        )
        .unwrap();
        let lookup_out = run(&[
            "lookup".into(),
            dir.display().to_string(),
            "138875005".into(),
        ])
        .unwrap();
        assert!(!lookup_out.contains("Retired synonym"));
        fs::remove_dir_all(&dir).unwrap();
    }
}

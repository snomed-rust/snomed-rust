//! Compare a private, normalized reference capture with a local Snapshot.
//! See spec/lessons/ferrohealth, spec/11 and docs/troubleshooting.md.
#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_fhir::{expand, lookup, subsumes, ExpandOptions, FhirError, SNOMED_CT_SYSTEM};
use snomed_rf2::filename::ReleaseFileName;
use snomed_rf2::release_type::ReleaseType;
use snomed_store::{SnapshotStore, SnapshotStoreBuilder};

const USAGE: &str = "usage: compare_release MODULE DATE DIALECT CAPTURE.tsv BASE [EXTENSION] [--module-version ID=YYYYMMDD]...";

#[derive(PartialEq, Eq)]
struct Context {
    module: SctId,
    date: EffectiveTime,
    dialect: SctId,
}

fn concept(text: &str) -> Result<SctId, &'static str> {
    let id = SctId::parse(text).map_err(|_| "invalid SCTID")?;
    if id.component_type() != Some(ComponentType::Concept) {
        return Err("expected a concept SCTID");
    }
    Ok(id)
}

impl Context {
    fn parse(module: &str, date: &str, dialect: &str) -> Result<Self, &'static str> {
        Ok(Self {
            module: concept(module)?,
            date: EffectiveTime::parse(date).map_err(|_| "invalid release date")?,
            dialect: concept(dialect)?,
        })
    }

    fn builder(&self, flags: &[String]) -> Result<SnapshotStoreBuilder, &'static str> {
        let (pairs, leftover) = flags.as_chunks::<2>();
        if !leftover.is_empty() {
            return Err(USAGE);
        }
        let mut builder = SnapshotStoreBuilder::new();
        for [flag, value] in pairs {
            if flag != "--module-version" {
                return Err(USAGE);
            }
            let (id, date) = value.split_once('=').ok_or(USAGE)?;
            let version = EffectiveTime::parse(date).map_err(|_| "invalid module version")?;
            if version > self.date {
                return Err("module version newer than the local release date");
            }
            builder.add_module_version(concept(id)?, version);
        }
        Ok(builder)
    }

    fn load(&self, inputs: &[String]) -> Result<SnapshotStore, &'static str> {
        let count = inputs
            .iter()
            .take_while(|s| *s != "--module-version")
            .count();
        if !(1..=2).contains(&count) {
            return Err(USAGE);
        }
        let (directories, flags) = inputs.split_at(count);
        let mut builder = self.builder(flags)?;
        let mut dirs = directories.iter().peekable();
        while let Some(dir) = dirs.next() {
            let report = builder
                .load_release_dir(Path::new(dir), ReleaseType::Snapshot)
                .map_err(|_| "Snapshot load failed, inspect the local import rehearsal")?;
            if report.module_effective_times.is_empty() || !report.skipped.is_empty() {
                return Err("empty or partial Snapshot, review the local input files");
            }
            if report
                .module_effective_times
                .values()
                .any(|date| *date > self.date)
            {
                return Err("Snapshot contains rows newer than the local release date");
            }
            // The base release can have a different date from the extension.
            if dirs.peek().is_none() {
                if !report.module_effective_times.contains_key(&self.module) {
                    return Err("edition module owns no rows in the selected Snapshot");
                }
                for path in report.loaded {
                    let file = path
                        .file_name()
                        .and_then(|name| name.to_str())
                        .ok_or("missing RF2 file name")?;
                    let name = ReleaseFileName::parse(file).map_err(|_| "invalid RF2 file name")?;
                    if name.version_date != self.date {
                        return Err("edition file date differs from local release date");
                    }
                }
            }
        }
        let store = builder.build();
        if !store.validate().is_clean() {
            return Err("Snapshot validation failed, review the local import rehearsal");
        }
        if !store.is_active(self.module) {
            return Err("edition module concept missing or inactive");
        }
        if !store.member_components(self.dialect).any(|id| {
            store.acceptability(self.dialect, id).is_some()
                && store
                    .description(id)
                    .is_some_and(|description| description.active)
        }) {
            return Err(
                "no active descriptions with active language membership for the local dialect",
            );
        }
        Ok(store)
    }
}

fn label(text: &str) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._+-".contains(&b))
}

// Consume exactly one expansion, rejecting gaps, repeats and partial captures
// before comparing sets. Never allocate based on the declared total.
fn pages<'a>(
    lines: &mut impl Iterator<Item = &'a str>,
    total: usize,
) -> Result<BTreeSet<SctId>, &'static str> {
    let mut codes = BTreeSet::new();
    while codes.len() < total {
        let mut fields = lines.next().ok_or("incomplete expansion")?.split('\t');
        if fields.next() != Some("page") {
            return Err("missing expansion page");
        }
        let start = fields
            .next()
            .and_then(|n| n.parse::<usize>().ok())
            .ok_or("invalid offset")?;
        if start != codes.len() {
            return Err("non-contiguous expansion pages");
        }
        for code in fields {
            if !codes.insert(concept(code)?) {
                return Err("duplicate expansion code");
            }
        }
        if codes.len() == start || codes.len() > total {
            return Err("empty or oversized expansion page");
        }
    }
    Ok(codes)
}

struct Report {
    lines: Vec<String>,
    differences: usize,
}

// FhirError's Display includes the submitted code, URL or ECL expression.
fn failure(error: FhirError) -> (bool, String) {
    let reason = match error {
        FhirError::UnknownCode(_) => "code absent from local snapshot",
        FhirError::InvalidEcl(_) => "local ECL parse failed",
        FhirError::UnsupportedSystem(_) => "unsupported system",
        FhirError::UnsupportedValueSet(_) => "unsupported implicit value set",
        FhirError::MalformedUrlEncoding(_) => "malformed URL encoding",
        _ => "local operation failed",
    };
    (false, reason.into())
}

fn compare(store: &SnapshotStore, local: &Context, capture: &str) -> Result<Report, String> {
    let mut lines = capture.lines();
    let header: Vec<_> = lines.next().ok_or("empty capture")?.split('\t').collect();
    let ["reference", server, module, date, dialect] = header.as_slice() else {
        return Err("expected reference header".into());
    };
    if !label(server) || Context::parse(module, date, dialect)? != *local {
        return Err("check server version, edition module, date and dialect".into());
    }
    let version = format!("{SNOMED_CT_SYSTEM}/{module}/version/{date}");
    let mut output = vec![format!(
        "snomed-fhir={} reference={server} edition={module} date={date} dialect={dialect}",
        env!("CARGO_PKG_VERSION")
    )];
    let mut names = BTreeSet::new();
    let mut differences = 0usize;
    while let Some(line) = lines.next() {
        let fields: Vec<_> = line.split('\t').collect();
        let [operation, name, args @ ..] = fields.as_slice() else {
            return Err("expected a named case".into());
        };
        if !label(name) || !names.insert(*name) {
            return Err("invalid or repeated case name".into());
        }
        let (matches, detail) = match (*operation, args) {
            ("lookup", [code, display]) => {
                let expected = (!display.is_empty()).then_some(*display);
                match lookup(
                    store,
                    SNOMED_CT_SYSTEM,
                    concept(code)?,
                    Some(&version),
                    Some(local.dialect),
                    &[],
                    None,
                ) {
                    Ok(result) if result.display.as_deref() == expected => (true, "display".into()),
                    Ok(_) => (false, "display differs".into()),
                    Err(error) => failure(error),
                }
            }
            ("subsumes", [a, b, expected]) => {
                if !matches!(
                    *expected,
                    "equivalent" | "subsumes" | "subsumed-by" | "not-subsumed"
                ) {
                    return Err(format!("{name} invalid subsumption outcome"));
                }
                match subsumes(store, SNOMED_CT_SYSTEM, concept(a)?, concept(b)?) {
                    Ok(outcome) => {
                        let actual = outcome.as_fhir_code();
                        (
                            actual == *expected,
                            format!("local={actual} reference={expected}"),
                        )
                    }
                    Err(error) => failure(error),
                }
            }
            ("expand", [url, active, total]) => {
                let total = total.parse().map_err(|_| "invalid expansion total")?;
                let expected = pages(&mut lines, total).map_err(|why| format!("{name} {why}"))?;
                let options = ExpandOptions {
                    active_only: active.parse().map_err(|_| "invalid activeOnly flag")?,
                    language_refset: Some(local.dialect),
                    ..ExpandOptions::default()
                };
                match expand(store, url, &options) {
                    Ok(result) => {
                        let actual: BTreeSet<_> =
                            result.contains.into_iter().map(|c| c.code).collect();
                        let missing = expected.difference(&actual).count();
                        let extra = actual.difference(&expected).count();
                        (
                            missing == 0 && extra == 0 && result.total == total,
                            format!(
                                "local={} reference={total} missing={missing} extra={extra}",
                                result.total
                            ),
                        )
                    }
                    Err(error) => failure(error),
                }
            }
            _ => return Err("unexpected operation or field count".into()),
        };
        let status = if matches {
            "match"
        } else {
            differences = differences.checked_add(1).ok_or("case count overflow")?;
            "difference"
        };
        output.push(format!("{name} {operation} {status} {detail}"));
    }
    if names.is_empty() {
        return Err("capture has no cases".into());
    }
    output.push(format!("cases={} differences={differences}", names.len()));
    Ok(Report {
        lines: output,
        differences,
    })
}

fn run() -> Result<Report, String> {
    let args: Vec<_> = std::env::args_os()
        .skip(1)
        .map(|s| s.into_string().map_err(|_| "expected UTF-8 arguments"))
        .collect::<Result<_, _>>()?;
    let [module, date, dialect, file, inputs @ ..] = args.as_slice() else {
        return Err(USAGE.into());
    };
    let ctx = Context::parse(module, date, dialect)?;
    let capture = std::fs::read_to_string(file).map_err(|_| "cannot read UTF-8 capture")?;
    let store = ctx.load(inputs)?;
    compare(&store, &ctx, &capture)
}

fn main() -> ExitCode {
    match run() {
        Ok(report) => {
            if writeln!(io::stdout().lock(), "{}", report.lines.join("\n")).is_err()
                || report.differences != 0
            {
                return ExitCode::FAILURE;
            }
            ExitCode::SUCCESS
        }
        Err(reason) => {
            let _ = writeln!(io::stderr().lock(), "comparison refused: {reason}");
            ExitCode::from(2)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::components::{Concept, Description};
    use snomed_core::constants::*;

    const HEADER: &str =
        "reference\tfictional-1.0\t900000000000207008\t20250801\t900000000000509007\n";
    const ALL: &str = "http://snomed.info/sct?fhir_vs";

    fn context() -> Context {
        Context {
            module: CORE_MODULE,
            date: EffectiveTime::new_unchecked(20250801),
            dialect: US_ENGLISH_LANGUAGE_REFSET,
        }
    }

    fn fixture() -> SnapshotStore {
        let mut builder = SnapshotStoreBuilder::new();
        for id in [ROOT_CONCEPT, CORE_MODULE] {
            builder.add_concept(Concept {
                id,
                effective_time: context().date,
                active: id == ROOT_CONCEPT,
                module_id: CORE_MODULE,
                definition_status_id: PRIMITIVE,
            });
        }
        builder.add_description(Description {
            id: SctId::compose(1000, ComponentType::Description, None).unwrap(),
            concept_id: ROOT_CONCEPT,
            effective_time: context().date,
            active: true,
            module_id: CORE_MODULE,
            language_code: "en".into(),
            type_id: FULLY_SPECIFIED_NAME,
            term: "Fictional label".into(),
            case_significance_id: CASE_INSENSITIVE,
        });
        builder.build()
    }

    #[test]
    fn reject_malformed_declarations_without_echoing_inputs() {
        let flag = "--module-version";
        let id = SctId::compose(1000, ComponentType::Description, None).unwrap();
        let wrong_kind = format!("{id}=20250101");
        for args in [
            &[flag][..],
            &["--other", "138875005=20250101"],
            &[flag, "private"],
            &[flag, "private=20250101"],
            &[flag, "138875005=private"],
            &[flag, &wrong_kind],
        ] {
            let inputs: Vec<_> = args.iter().map(|arg| arg.to_string()).collect();
            let result = context().builder(&inputs).map(|_| ());
            assert!(!result.unwrap_err().contains("private"));
        }
    }

    #[test]
    fn check_edition_ownership_dates_and_usable_dialect_before_comparison() {
        use std::fs;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("snomed-comparison-{}-{nonce}", std::process::id()));
        fs::create_dir(&dir).unwrap();
        let base = dir.join("base");
        let extension = dir.join("extension");
        fs::create_dir(&base).unwrap();
        fs::create_dir(&extension).unwrap();
        let dirs = [
            base.to_str().unwrap().to_owned(),
            extension.to_str().unwrap().to_owned(),
        ];
        let load = |ctx: Context, with_extension: bool| {
            ctx.load(if with_extension { &dirs } else { &dirs[..1] })
                .map(|_| ())
        };
        let header = "id\teffectiveTime\tactive\tmoduleId";
        let row = format!("20250101\t1\t{CORE_MODULE}");
        let concepts = format!("{header}\tdefinitionStatusId\n");
        let root = format!("{ROOT_CONCEPT}\t{row}\t{PRIMITIVE}\n");
        fs::write(
            base.join("sct2_Concept_Snapshot_INT_20250801.txt"),
            format!("{concepts}{root}{CORE_MODULE}\t{row}\t{PRIMITIVE}\n"),
        )
        .unwrap();
        let rel = SctId::compose(1000, ComponentType::Relationship, None).unwrap();
        fs::write(base.join("sct2_Relationship_Snapshot_INT_20250801.txt"),
            format!("{header}\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
                     {rel}\t{row}\t{CORE_MODULE}\t{ROOT_CONCEPT}\t0\t{IS_A}\t{INFERRED_RELATIONSHIP}\t{EXISTENTIAL_MODIFIER}\n")).unwrap();
        let id = SctId::compose(1000, ComponentType::Description, None).unwrap();
        fs::write(base.join("der2_cRefset_LanguageSnapshot-en_INT_20250801.txt"),
            format!("{header}\trefsetId\treferencedComponentId\tacceptabilityId\n\
                     80000000-0000-4000-8000-000000000001\t{row}\t{US_ENGLISH_LANGUAGE_REFSET}\t{id}\t{PREFERRED}\n")).unwrap();
        assert!(load(context(), false).is_err());
        for active in [0_u8, 1] {
            fs::write(base.join("sct2_Description_Snapshot-en_INT_20250801.txt"),
                format!("{header}\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n\
                         {id}\t20250101\t{active}\t{CORE_MODULE}\t{ROOT_CONCEPT}\ten\t{SYNONYM}\tFictional label\t{CASE_INSENSITIVE}\n")).unwrap();
            assert_eq!(load(context(), false).is_ok(), active == 1);
        }
        assert!(load(
            Context {
                module: ROOT_CONCEPT,
                ..context()
            },
            false
        )
        .is_err());

        let update = extension.join("sct2_Concept_Snapshot_INT_20250801.txt");
        fs::write(&update, &concepts).unwrap();
        assert!(load(context(), true).is_err());
        let valid = format!("{concepts}{root}");
        fs::write(&update, valid.replace("20250101", "20250901")).unwrap();
        assert!(load(context(), true).is_err());
        fs::write(
            &update,
            valid.replace(&CORE_MODULE.to_string(), &ROOT_CONCEPT.to_string()),
        )
        .unwrap();
        assert!(load(context(), true).is_err());
        fs::write(&update, valid).unwrap();
        assert_eq!(load(context(), true), Ok(()));

        // The base was released after its last row changed. Only explicit
        // version evidence can resolve this dependency (spec/08 rule 5).
        fs::write(extension.join("der2_ssRefset_ModuleDependencySnapshot_INT_20250801.txt"),
            format!("{header}\trefsetId\treferencedComponentId\tsourceEffectiveTime\ttargetEffectiveTime\n\
                     80000000-0000-4000-8000-000000000002\t20250801\t1\t{ROOT_CONCEPT}\t{MODULE_DEPENDENCY_REFSET}\t{CORE_MODULE}\t20250801\t20250701\n")).unwrap();
        let check = |dates: &[&str]| {
            let mut inputs = dirs.to_vec();
            for date in dates {
                inputs.extend([
                    "--module-version".to_owned(),
                    format!("{CORE_MODULE}={date}"),
                ]);
            }
            Context {
                module: ROOT_CONCEPT,
                ..context()
            }
            .load(&inputs)
            .map(|_| ())
        };
        assert!(check(&[]).is_err());
        assert!(check(&["20250101"]).is_err());
        assert_eq!(check(&["20250701"]), Ok(()));
        assert_eq!(check(&["20250801", "20250101"]), Ok(()));
        assert_eq!(check(&["20250101", "20250801"]), Ok(()));
        assert!(check(&["20250901", "20250801"]).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn compare_complete_pages_in_any_code_order_and_distinguish_absent_display() {
        let capture = format!(
            "{HEADER}lookup\ta\t{ROOT_CONCEPT}\tFictional label\n\
            lookup\tb\t{CORE_MODULE}\t\n\
            subsumes\tc\t{ROOT_CONCEPT}\t{ROOT_CONCEPT}\tequivalent\n\
            expand\td\t{ALL}\tfalse\t2\npage\t0\t{CORE_MODULE}\npage\t1\t{ROOT_CONCEPT}\n\
            expand\te\t{ALL}\ttrue\t1\npage\t0\t{ROOT_CONCEPT}\n\
            expand\tf\t{ALL}=refset\tfalse\t0\n"
        );
        let report = compare(&fixture(), &context(), &capture.replace('\n', "\r\n")).unwrap();
        assert_eq!(report.differences, 0);
        let output = report.lines.join("\n");
        assert!(output.contains("cases=6 differences=0"));
        assert!(!output.contains("Fictional label"));
    }

    #[test]
    fn count_set_differences_even_at_equal_totals_without_printing_case_data() {
        let capture = format!(
            "{HEADER}lookup\ta\t{ROOT_CONCEPT}\tPrivate label\n\
            subsumes\tb\t{ROOT_CONCEPT}\t{ROOT_CONCEPT}\tsubsumes\n\
            expand\tc\t{ALL}\ttrue\t1\npage\t0\t{CORE_MODULE}\n\
            expand\td\t{ALL}=ecl/PrivateInput!\ttrue\t0"
        );
        let report = compare(&fixture(), &context(), &capture).unwrap();
        assert_eq!(report.differences, 4);
        let output = report.lines.join("\n");
        assert!(output.contains("missing=1 extra=1"));
        assert!(output.contains("display differs"));
        assert!(output.contains("local=equivalent reference=subsumes"));
        assert!(!output.contains("Private"));
        assert!(!output.contains("Fictional"));
        assert!(!output.contains(&ROOT_CONCEPT.to_string()));
    }

    #[test]
    fn reject_wrong_context_and_unusable_cases() {
        let store = fixture();
        let case = format!("lookup\ta\t{ROOT_CONCEPT}\t");
        for header in [
            HEADER.replace("20250801", "20250802"),
            HEADER.replace(&CORE_MODULE.to_string(), &ROOT_CONCEPT.to_string()),
            HEADER.replace(
                &US_ENGLISH_LANGUAGE_REFSET.to_string(),
                &ROOT_CONCEPT.to_string(),
            ),
            HEADER.replace("20250801", "20250230"),
        ] {
            assert!(compare(&store, &context(), &format!("{header}{case}")).is_err());
        }
        for body in [
            "",
            "lookup\ta\tbogus\t",
            "page\t0",
            "lookup\tbad name\t138875005\t",
            &format!("{case}\n{case}"),
            &format!("expand\ta\t{ALL}\tmaybe\t0"),
        ] {
            assert!(compare(&store, &context(), &format!("{HEADER}{body}")).is_err());
        }
    }

    #[test]
    fn reject_partial_overlapping_duplicate_and_oversized_pages() {
        let store = fixture();
        let header = format!("{HEADER}expand\tset\t{ALL}\tfalse\t2\n");
        for pages in [
            String::new(),
            format!("page\t0\t{ROOT_CONCEPT}"),
            format!("page\t0\t{ROOT_CONCEPT}\npage\t0\t{CORE_MODULE}"),
            format!("page\t0\t{ROOT_CONCEPT}\npage\t2\t{CORE_MODULE}"),
            format!("page\t0\t{ROOT_CONCEPT}\npage\t1\t{ROOT_CONCEPT}"),
            format!("page\t0\t{ROOT_CONCEPT}\t{CORE_MODULE}\t{US_ENGLISH_LANGUAGE_REFSET}"),
            format!(
                "page\t0\t{ROOT_CONCEPT}\t{CORE_MODULE}\npage\t2\t{US_ENGLISH_LANGUAGE_REFSET}"
            ),
            "page\t0".into(),
        ] {
            assert!(compare(&store, &context(), &format!("{header}{pages}")).is_err());
        }
    }
}

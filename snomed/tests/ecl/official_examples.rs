//! Opt-in compatibility check against the pinned ECL examples (spec/10).
use snomed::core::SctIdError;
use snomed::ecl::{parse, EclError};
use std::path::PathBuf;
use std::process::Command;

const REVISION: &str = "b0e07105ae395821bcc953f3d6084b57dc7bef2c";

// Exercise the grammar shapes behind the four InvalidLength cases offline.
// Their six-digit placeholder has partition 11, which needs at least 11 digits.
#[test]
fn refinement_shapes_with_generated_concepts() -> Result<(), SctIdError> {
    use snomed::core::{ComponentType, SctId};
    let id = SctId::compose(7100, ComponentType::Concept, None)?;
    for input in [
        format!(r#"< * : {id} = "example""#),
        format!("< * : R {id} = {id}"),
        format!("< * : {id} = << {id}, {{ {id} = ({id} : {id} >= #5, {id} = {id}) }}"),
        format!("< * : {id} = << {id}, {{ {id} = ({id} : {id} >= #5, {id} <= #8, {id} = {id}) }}"),
    ] {
        assert!(parse(&input).is_ok(), "{input}");
    }
    Ok(())
}

#[test]
#[ignore = "requires ECL_GRAMMAR pointing to the pinned upstream Git checkout"]
fn official_ecl_examples() -> Result<(), Box<dyn std::error::Error>> {
    let root = PathBuf::from(std::env::var("ECL_GRAMMAR")?).canonicalize()?;
    let git = |args: &[&str]| -> std::io::Result<String> {
        let output = Command::new("git").current_dir(&root).args(args).output()?;
        assert!(
            output.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    };

    // Use the pinned Git tree as the exact path manifest. Reject local edits,
    // missing files, and extra examples, including untracked or ignored files.
    assert_eq!(git(&["rev-parse", "HEAD"])?.trim(), REVISION);
    let changes = git(&[
        "status",
        "--porcelain",
        "--untracked-files=all",
        "--ignored",
        "--",
        "examples",
    ])?;
    assert!(changes.is_empty(), "dirty example corpus:\n{changes}");
    let paths = git(&["ls-tree", "-r", "--name-only", REVISION, "--", "examples"])?;
    assert_eq!(paths.lines().count(), 121);

    let mut accepted = 0_i32;
    let mut mismatches = Vec::new();
    for path in paths.lines() {
        let input = std::fs::read_to_string(root.join(path))?;
        let result = parse(&input);
        let expected = match path {
            "examples/2_refinement/2.8_ConcreteValues.txt"
            | "examples/2_refinement/2.9_ConcreteValues.txt"
            | "examples/2_refinement/2.10_ConcreteValues.txt"
            | "examples/2_refinement/2.14_ReverseAttributes.txt" => matches!(
                &result,
                Err(EclError::InvalidSctId {
                    source: SctIdError::InvalidLength(6),
                    ..
                })
            ),
            "examples/8_description_filters/8.4.4_DialectFilter.txt" => matches!(
                &result, Err(EclError::UnknownDialectAlias { alias, .. }) if alias == "en-nhs-clinical"
            ),
            "examples/1_simple/1.10_AlternateIdentifier.txt" => matches!(
                &result,
                Err(EclError::NotYetImplemented {
                    feature: "alternate identifiers (`A#B`)",
                    ..
                })
            ),
            "examples/2_refinement/2.11_ConcreteValues.txt" => matches!(
                &result,
                Err(EclError::NotYetImplemented {
                    feature: "boolean concrete value comparisons",
                    ..
                })
            ),
            "examples/10_member_filters/10.1.4_MemberFilter.txt" => matches!(
                &result,
                Err(EclError::NotYetImplemented {
                    feature: "`^ [A, B]` (member of, with field selection)",
                    ..
                })
            ),
            _ => result.is_ok(),
        };
        if result.is_ok() {
            accepted += 1_i32;
        }
        if !expected {
            mismatches.push(format!("{path}: {:?}", result.err()));
        }
    }
    assert!(
        mismatches.is_empty(),
        "unexpected results (None means accepted):\n{}",
        mismatches.join("\n")
    );
    assert_eq!(accepted, 113_i32);
    Ok(())
}

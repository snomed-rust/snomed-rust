//! Integration tests: `load`/`lookup`/`ecl` against a synthetic release
//! directory, exercising the full path from RF2 text to CLI output.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use snomed_core::sctid::{ComponentType, SctId};

struct TempDir(PathBuf);

impl TempDir {
    #[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
    fn new(label: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "snomed-cli-test-{label}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(&dir).unwrap();
        TempDir(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn write(dir: &Path, relative: &str, contents: &str) {
    let path = dir.join(relative);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

/// A tiny Snapshot release: root -> finding -> disease, each with an FSN.
#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn write_synthetic_release(root: &Path) {
    write(
        root,
        "Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         138875005\t20190731\t1\t900000000000207008\t900000000000074008\n\
         404684003\t20190731\t1\t900000000000207008\t900000000000074008\n\
         64572001\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );
    let fsn = |item: u64| SctId::compose(item, ComponentType::Description, None).unwrap();
    write(
        root,
        "Snapshot/Terminology/sct2_Description_Snapshot-en_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n\
             {}\t20190731\t1\t900000000000207008\t138875005\ten\t900000000000003001\tSNOMED CT Concept (SNOMED RT+CTV3)\t900000000000448009\n\
             {}\t20190731\t1\t900000000000207008\t404684003\ten\t900000000000003001\tClinical finding (finding)\t900000000000448009\n\
             {}\t20190731\t1\t900000000000207008\t64572001\ten\t900000000000003001\tDisease (disorder)\t900000000000448009\n",
            fsn(1001),
            fsn(1002),
            fsn(1003),
        ),
    );
    let rel = |item: u64| SctId::compose(item, ComponentType::Relationship, None).unwrap();
    write(
        root,
        "Snapshot/Terminology/sct2_Relationship_Snapshot_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
             {}\t20190731\t1\t900000000000207008\t404684003\t138875005\t0\t116680003\t900000000000011006\t900000000000451002\n\
             {}\t20190731\t1\t900000000000207008\t64572001\t404684003\t0\t116680003\t900000000000011006\t900000000000451002\n",
            rel(2001),
            rel(2002),
        ),
    );
}

#[test]
#[cfg(any(unix, windows))]
fn binary_reports_position_of_non_unicode_argument() {
    #[cfg(unix)]
    let invalid = {
        use std::os::unix::ffi::OsStrExt;
        std::ffi::OsStr::from_bytes(b"release-\xff")
    };
    #[cfg(windows)]
    let invalid = {
        use std::os::windows::ffi::OsStringExt;
        std::ffi::OsString::from_wide(&[0xd800])
    };
    let output = Command::new(env!("CARGO_BIN_EXE_snomed"))
        .arg("load")
        .arg(invalid)
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1_i32));
    assert!(output.stdout.is_empty());
    assert_eq!(output.stderr, b"error: argument 2 is not valid Unicode\n");
}

#[test]
fn binary_entry_point_prints_success_and_error_results() {
    let binary = env!("CARGO_BIN_EXE_snomed");
    let help = Command::new(binary).arg("help").output().unwrap();
    assert!(help.status.success());
    assert!(String::from_utf8(help.stdout)
        .unwrap()
        .contains("Usage: snomed [COMMAND]"));

    let error = Command::new(binary).arg("not-a-command").output().unwrap();
    assert_eq!(error.status.code(), Some(1_i32));
    assert!(String::from_utf8(error.stderr).unwrap().contains("error:"));

    let sctid = Command::new(binary)
        .args(["sctid", "138875005"])
        .output()
        .unwrap();
    assert!(sctid.status.success());
    let extra = Command::new(binary)
        .args(["sctid", "138875005", "404684003"])
        .output()
        .unwrap();
    assert_eq!(extra.status.code(), Some(1_i32));
    assert!(extra.stdout.is_empty());
    let stderr = String::from_utf8(extra.stderr).unwrap();
    assert!(
        stderr.starts_with("error: unexpected argument '404684003'"),
        "{stderr}"
    );
    assert!(stderr.contains("Usage: snomed sctid <ID>"), "{stderr}");

    let tmp = TempDir::new("binary-classify-skipped");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000099\t20190731\t1\t900000000000207008\t733073007\t404684003\tReflexiveObjectProperty(:116680003)\n",
    );
    for command in ["classify", "nnf"] {
        let output = Command::new(binary)
            .args([command, tmp.path().to_str().unwrap()])
            .output()
            .unwrap();
        assert!(output.status.success(), "{command}: {output:?}");
        assert!(
            String::from_utf8(output.stdout)
                .unwrap()
                .contains("not modeled"),
            "{command}"
        );
    }
}

#[test]
fn load_reports_a_summary() {
    let tmp = TempDir::new("load");
    write_synthetic_release(tmp.path());

    let out =
        snomed_cli::run(&["load".to_string(), tmp.path().to_str().unwrap().to_string()]).unwrap();

    assert!(out.contains("concepts: 3 (3 active)"), "{out}");
    assert!(out.contains("loaded 3 file(s)"), "{out}");
}

#[test]
fn lookup_shows_fsn_and_hierarchy() {
    let tmp = TempDir::new("lookup");
    write_synthetic_release(tmp.path());

    let out = snomed_cli::run(&[
        "lookup".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "404684003".to_string(),
    ])
    .unwrap();

    assert!(out.contains("FSN: Clinical finding (finding)"), "{out}");
    assert!(out.contains("parents:"), "{out}");
    assert!(out.contains("138875005"), "{out}");
    assert!(out.contains("children:"), "{out}");
    assert!(out.contains("64572001"), "{out}");
}

#[test]
fn lookup_reports_unknown_concept() {
    let tmp = TempDir::new("lookup-unknown");
    write_synthetic_release(tmp.path());

    // A syntactically valid SCTID (real Verhoeff check digit) that simply
    // isn't in this release.
    let unknown = SctId::compose(9999, ComponentType::Concept, None).unwrap();
    let out = snomed_cli::run(&[
        "lookup".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        unknown.to_string(),
    ])
    .unwrap_err()
    .to_string();

    assert!(out.contains("not found"), "{out}");
}

#[test]
fn ecl_evaluates_against_a_loaded_release() {
    let tmp = TempDir::new("ecl");
    write_synthetic_release(tmp.path());

    let out = snomed_cli::run(&[
        "ecl".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "<< 404684003".to_string(),
    ])
    .unwrap();

    assert!(out.contains("2 match(es)"), "{out}");
    assert!(
        out.contains("404684003  Clinical finding (finding)"),
        "{out}"
    );
    assert!(out.contains("64572001  Disease (disorder)"), "{out}");
}

#[test]
fn ecl_exits_successfully_with_a_closed_stdout_pipe() {
    // Close before spawning so even the first write hits a broken pipe.
    let tmp = TempDir::new("ecl-closed-pipe");
    write_synthetic_release(tmp.path());
    let (reader, writer) = std::io::pipe().unwrap();
    drop(reader);
    let output = Command::new(env!("CARGO_BIN_EXE_snomed"))
        .arg("ecl")
        .arg(tmp.path())
        .arg("<< 404684003")
        .stdout(writer)
        .output()
        .unwrap();
    let err = String::from_utf8(output.stderr).unwrap();
    assert!(output.status.success(), "{err}");
    assert!(err.contains("loaded") && !err.contains("error:"), "{err}");
}

#[test]
fn ecl_rejects_malformed_expression() {
    let tmp = TempDir::new("ecl-bad");
    write_synthetic_release(tmp.path());

    let err = snomed_cli::run(&[
        "ecl".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "<<<".to_string(),
    ])
    .unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn export_writes_every_column_of_the_core_files() {
    let tmp = TempDir::new("export-core-files");
    write_synthetic_release(tmp.path());
    let dir = tmp.path().join("Snapshot/Terminology");
    for name in [
        "sct2_Concept_Snapshot_INT_20190731.txt",
        "sct2_Description_Snapshot-en_INT_20190731.txt",
        "sct2_Relationship_Snapshot_INT_20190731.txt",
    ] {
        let input = dir.join(name);
        let text = fs::read_to_string(&input).unwrap();
        let (header, rows) = text.split_once('\n').unwrap();
        let expected: String = rows.lines().map(|row| expected_json(header, row)).collect();
        assert_eq!(run(&["export", input.to_str().unwrap()]).unwrap(), expected);
    }
}

#[test]
fn export_writes_ndjson_to_stdout() {
    let tmp = TempDir::new("export-stdout");
    write_synthetic_release(tmp.path());
    let concept_file = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt");

    let out = snomed_cli::run(&[
        "export".to_string(),
        concept_file.to_str().unwrap().to_string(),
    ])
    .unwrap();

    let (status, streamed, _) = run_binary(&["export", concept_file.to_str().unwrap()]);
    assert_eq!(status, 0);
    assert_eq!(streamed, out);
    let lines: Vec<&str> = out.lines().collect();
    assert_eq!(lines.len(), 3, "{out}");
    assert!(lines[0].contains("\"id\":\"138875005\""), "{out}");
    assert!(lines[0].contains("\"active\":true"), "{out}");
    assert!(
        lines[0].contains("\"definitionStatusId\":\"900000000000074008\""),
        "{out}"
    );
}

#[test]
fn export_identifier_file_writes_typed_ndjson() {
    let tmp = TempDir::new("export-identifier");
    let scheme = SctId::compose(2001, ComponentType::Concept, None).unwrap();
    let component = SctId::compose(3001, ComponentType::Concept, None).unwrap();
    let file = tmp.path().join("sct2_Identifier_Snapshot_INT_20250321.txt");
    fs::write(
        &file,
        format!(
            "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId\n\
             CODE-1\t20250321\t1\t900000000000207008\t{scheme}\t{component}\n"
        ),
    )
    .unwrap();

    let out = snomed_cli::run(&["export".to_string(), file.to_str().unwrap().to_string()]).unwrap();
    let text = fs::read_to_string(&file).unwrap();
    let (header, row) = text.trim_end().split_once('\n').unwrap();
    assert_eq!(out, expected_json(header, row));
}

#[test]
fn export_writes_ndjson_to_an_output_file() {
    let tmp = TempDir::new("export-file");
    write_synthetic_release(tmp.path());
    let concept_file = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt");
    let out_file = tmp.path().join("concepts.ndjson");

    let summary = snomed_cli::run(&[
        "export".to_string(),
        concept_file.to_str().unwrap().to_string(),
        out_file.to_str().unwrap().to_string(),
    ])
    .unwrap();

    assert!(summary.contains("wrote 3 line(s)"), "{summary}");
    let written = fs::read_to_string(&out_file).unwrap();
    assert_eq!(written.lines().count(), 3);
    assert!(written.contains("\"id\":\"404684003\""));
}

#[test]
fn export_language_refset_includes_acceptability() {
    let tmp = TempDir::new("export-refset");
    write_synthetic_release(tmp.path());
    let language_file = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Description_Snapshot-en_INT_20190731.txt");

    // Descriptions export too, via the same dispatch as Concept.
    let out = snomed_cli::run(&[
        "export".to_string(),
        language_file.to_str().unwrap().to_string(),
    ])
    .unwrap();
    assert!(out.contains("\"typeId\":\"900000000000003001\""), "{out}");
    assert!(
        out.contains("\"term\":\"Clinical finding (finding)\""),
        "{out}"
    );
}

#[test]
fn export_dir_converts_every_file_in_a_release_directory() {
    let tmp = TempDir::new("export-dir");
    write_synthetic_release(tmp.path());
    let out_dir = tmp.path().join("ndjson-out");

    let summary = snomed_cli::run(&[
        "export".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        out_dir.to_str().unwrap().to_string(),
    ])
    .unwrap();

    assert!(
        summary.contains("exported 3 file(s), skipped 0"),
        "{summary}"
    );

    let concepts =
        fs::read_to_string(out_dir.join("sct2_Concept_Snapshot_INT_20190731.ndjson")).unwrap();
    assert_eq!(concepts.lines().count(), 3, "{concepts}");
    assert!(concepts.contains("\"id\":\"138875005\""));

    assert!(out_dir
        .join("sct2_Description_Snapshot-en_INT_20190731.ndjson")
        .exists());

    let relationships =
        fs::read_to_string(out_dir.join("sct2_Relationship_Snapshot_INT_20190731.ndjson")).unwrap();
    assert_eq!(relationships.lines().count(), 2, "{relationships}");
}

#[test]
fn export_errors_identify_files_and_destinations() {
    let tmp = TempDir::new("export-errors");
    let root = tmp.path().to_str().unwrap();
    let name = "der2_xRefset_ExtraSnapshot_INT_20250101.txt";
    write(tmp.path(), name, "unsupported\n");
    let (status, out, err) = run_binary(&["export", root, root]);
    assert_eq!(status, 1);
    assert!(out.is_empty());
    assert!(
        err.contains(name) && err.contains("not yet exportable") && err.contains("no exportable"),
        "{err}"
    );
    let (_, _, err) = run_binary(&["export", "readme.txt"]);
    assert!(err.contains("readme.txt"), "{err}");

    let src = tmp.path().join("sct2_Concept_Snapshot_INT_20250101.txt");
    fs::write(
        &src,
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n",
    )
    .unwrap();
    let dst = tmp.path().join("missing/output.ndjson");
    let (src, dst) = (src.to_str().unwrap(), dst.to_str().unwrap());
    let (status, _, err) = run_binary(&["export", src, dst]);
    assert_eq!(status, 1);
    assert!(err.contains(src) && err.contains(dst), "{err}");
    let (status, _, err) = run_binary(&["export", root, src]);
    assert_eq!(status, 1);
    assert!(err.contains(src), "{err}");
}

#[test]
fn fake_checks_every_requested_view_before_writing() {
    let tmp = TempDir::new("fake-existing");
    let root = tmp.path().to_str().unwrap();
    assert_eq!(run_binary(&["fake", root, "--concepts", "12"]).0, 0);
    let (status, _, err) = run_binary(&["fake", root, "--concepts", "22", "--releases", "2"]);
    assert_eq!(status, 1, "{err}");
    assert!(!tmp.path().join("Full").exists());
}

#[test]
fn export_dir_skips_content_it_cannot_export_and_reports_it() {
    let tmp = TempDir::new("export-dir-skip");
    let bad = "sct2_Description_Snapshot-en_INT_20250230.txt";
    write(tmp.path(), bad, "invalid date\n");
    write_synthetic_release(tmp.path());
    // A parseable name whose (content type, summary) combination has no
    // exporter: `cRefset` is a real pattern letter, but Ordered
    // Component's real pattern is `iRefset` (spec/08) — deliberately
    // mismatched, mirroring `snomed-store::load.rs`'s own test fixture
    // for the same "recognized name, unrecognized dispatch" shape.
    let name = "der2_cRefset_OrderedComponentSnapshot_INT_20190731.txt";
    let dirs = [tmp.path().join("A"), tmp.path().join("B")];
    for dir in &dirs {
        write(dir, name, "unsupported content\n");
    }
    let out_dir = tmp.path().join("ndjson-out");

    let (status, summary, err) = run_binary(&[
        "export",
        tmp.path().to_str().unwrap(),
        out_dir.to_str().unwrap(),
    ]);
    assert_eq!(status, 0, "{err}");
    assert_eq!(summary.lines().count(), 1);
    assert!(
        summary.contains("exported 3 file(s), skipped 3"),
        "{summary}"
    );
    let skipped: Vec<_> = err.lines().collect();
    assert_eq!(skipped.len(), 3);
    assert!(
        err.contains(bad) && err.contains("not an RF2 release file name"),
        "{err}"
    );
    let unsupported: Vec<_> = skipped.iter().filter(|line| line.contains(name)).collect();
    assert_eq!(unsupported.len(), dirs.len());
    for (line, dir) in unsupported.iter().zip(dirs) {
        assert!(line.contains(dir.join(name).to_str().unwrap()), "{line}");
        assert!(line.contains("is not yet exportable"), "{line}");
    }
    assert_eq!(fs::read_dir(out_dir).unwrap().count(), 3);
}

#[test]
fn export_covers_the_mrcm_and_ordered_annotation_refset_types() {
    // The 8 refset types added to snomed-rf2/snomed-store after `export`
    // first shipped (4 MRCM, 4 Ordered/Annotation) were never wired into
    // the CLI's export dispatch until now — this proves two of the
    // eight (one MRCM, one Ordered) actually export, not just parse.
    let tmp = TempDir::new("export-mrcm-ordered");
    let mrcm_file = tmp
        .path()
        .join("der2_cRefset_MRCMModuleScopeSnapshot_INT_20200731.txt");
    assert!(snomed_cli::run(&[
        "export".to_string(),
        mrcm_file.to_str().unwrap().to_string(),
    ])
    .is_err());
    fs::write(
        &mrcm_file,
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmrcmRuleRefsetId\n\
         80000000-0000-4000-8000-000000000071\t20200731\t1\t900000000000207008\t723563008\t900000000000207008\t723560006\n",
    )
    .unwrap();

    let out = snomed_cli::run(&[
        "export".to_string(),
        mrcm_file.to_str().unwrap().to_string(),
    ])
    .unwrap();
    assert!(out.contains("\"mrcmRuleRefsetId\":\"723560006\""), "{out}");
    for malformed in [
        String::new(),
        "wrong\n".to_string(),
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmrcmRuleRefsetId\nwrong\n".to_string(),
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmrcmRuleRefsetId\nx\tx\tx\tx\tx\tx\tx\n".to_string(),
    ] {
        fs::write(&mrcm_file, malformed).unwrap();
        assert!(snomed_cli::run(&["export".to_string(), mrcm_file.to_str().unwrap().to_string()]).is_err());
    }

    let ordered_file = tmp
        .path()
        .join("der2_iRefset_OrderedComponentSnapshot_INT_20200731.txt");
    assert!(snomed_cli::run(&[
        "export".to_string(),
        ordered_file.to_str().unwrap().to_string(),
    ])
    .is_err());
    fs::write(
        &ordered_file,
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\torder\n\
         80000000-0000-4000-8000-000000000072\t20200731\t1\t900000000000207008\t733619002\t404684003\t1\n",
    )
    .unwrap();

    let out = snomed_cli::run(&[
        "export".to_string(),
        ordered_file.to_str().unwrap().to_string(),
    ])
    .unwrap();
    assert!(out.contains("\"order\":1"), "{out}");
    for malformed in [
        String::new(),
        "wrong\n".to_string(),
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\torder\nwrong\n"
            .to_string(),
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\torder\nx\tx\tx\tx\tx\tx\tx\n"
            .to_string(),
    ] {
        fs::write(&ordered_file, malformed).unwrap();
        assert!(snomed_cli::run(&[
            "export".to_string(),
            ordered_file.to_str().unwrap().to_string()
        ])
        .is_err());
    }
}

/// The one line of JSON `export` must write for `row`: every column under its
/// RF2 name and in file order, flags as booleans, integers as numbers, and
/// everything else as a string.
fn expected_json(header: &str, row: &str) -> String {
    // Two columns holding one value could trade places unnoticed.
    let mut columns = BTreeMap::new();
    for (name, value) in header.split('\t').zip(row.split('\t')) {
        let other = columns.insert(value, name);
        assert!(
            other.is_none(),
            "{other:?} and {name} both hold {value}: a swap would pass"
        );
    }
    let fields = header
        .split('\t')
        .zip(row.split('\t'))
        .map(|(name, value)| {
            let value = match name {
                "active" | "grouped" => (value == "1").to_string(),
                "relationshipGroup" | "mapGroup" | "mapPriority" | "attributeOrder"
                | "descriptionLength" | "order" => value.to_string(),
                _ => format!("\"{value}\""),
            };
            format!("\"{name}\":{value}")
        });
    format!("{{{}}}\n", fields.collect::<Vec<_>>().join(","))
}

#[test]
fn export_covers_every_remaining_refset_shape() {
    let tmp = TempDir::new("export-all-refset-shapes");
    // A different value in every column, so that no two can trade places.
    let id = |item: u64| {
        SctId::compose(item, ComponentType::Concept, None)
            .unwrap()
            .to_string()
    };
    let common = format!(
        "80000000-0000-4000-8000-000000000081\t20190731\t1\t900000000000207008\t{}\t{}",
        id(8101),
        id(8102)
    );
    let (a, b, c) = (id(8103), id(8104), id(8105));
    let cases = [
        (
            "der2_Refset_SimpleSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId",
            common.clone(),
        ),
        (
            "der2_cRefset_LanguageSnapshot-en_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tacceptabilityId",
            format!("{common}\t900000000000548007"),
        ),
        (
            "der2_cRefset_AssociationSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\ttargetComponentId",
            format!("{common}\t{a}"),
        ),
        (
            "der2_cRefset_AttributeValueSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tvalueId",
            format!("{common}\t{a}"),
        ),
        (
            "der2_sRefset_SimpleMapSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmapTarget",
            format!("{common}\tMAP-1"),
        ),
        (
            "der2_iisssccRefset_ExtendedMapSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmapGroup\tmapPriority\tmapRule\tmapAdvice\tmapTarget\tcorrelationId\tmapCategoryId",
            format!("{common}\t2\t3\tRULE\tADVICE\tMAP-2\t{a}\t{b}"),
        ),
        (
            "der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression",
            format!("{common}\tSubClassOf(:138875005 :138875005)"),
        ),
        (
            "der2_ssRefset_ModuleDependencySnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tsourceEffectiveTime\ttargetEffectiveTime",
            format!("{common}\t20190131\t20180731"),
        ),
        (
            "der2_cciRefset_RefsetDescriptorSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tattributeDescription\tattributeType\tattributeOrder",
            format!("{common}\t{a}\t{b}\t3"),
        ),
        (
            "der2_ciRefset_DescriptionTypeSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tdescriptionFormat\tdescriptionLength",
            format!("{common}\t{a}\t255"),
        ),
        (
            "der2_sssssssRefset_MRCMDomainSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tdomainConstraint\tparentDomain\tproximalPrimitiveConstraint\tproximalPrimitiveRefinement\tdomainTemplateForPrecoordination\tdomainTemplateForPostcoordination\tguideURL",
            format!("{common}\t<< 138875005\tparent\tproximal\trefinement\tpre\tpost\thttps://example.test"),
        ),
        (
            "der2_cissccRefset_MRCMAttributeDomainSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tdomainId\tgrouped\tattributeCardinality\tattributeInGroupCardinality\truleStrengthId\tcontentTypeId",
            format!("{common}\t{a}\t0\t0..*\t0..1\t{b}\t{c}"),
        ),
        (
            "der2_ssccRefset_MRCMAttributeRangeSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\trangeConstraint\tattributeRule\truleStrengthId\tcontentTypeId",
            format!("{common}\t<< 138875005\trule\t{a}\t{b}"),
        ),
        (
            "der2_scsRefset_ComponentAnnotationStringValueSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tlanguageDialectCode\ttypeId\tvalue",
            format!("{common}\ten-GB\t{a}\tannotation"),
        ),
        (
            "der2_ciRefset_OrderedAssociationSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\ttargetComponentId\torder",
            format!("{common}\t{a}\t5"),
        ),
        (
            "der2_sscsRefset_MemberAnnotationStringValueSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\treferencedMemberId\tlanguageDialectCode\ttypeId\tvalue",
            format!("{common}\t90000000-0000-4000-8000-000000000001\ten-GB\t{a}\tmember annotation"),
        ),
        (
            "der2_cRefset_MRCMModuleScopeSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmrcmRuleRefsetId",
            format!("{common}\t{a}"),
        ),
        (
            "der2_iRefset_OrderedComponentSnapshot_INT_20190731.txt",
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\torder",
            format!("{common}\t7"),
        ),
    ];

    for (name, header, row) in cases {
        let path = tmp.path().join(name);
        assert!(
            snomed_cli::run(&["export".to_string(), path.to_str().unwrap().to_string()]).is_err()
        );
        fs::write(&path, format!("{header}\n{row}\n")).unwrap();
        let out = snomed_cli::run(&["export".to_string(), path.to_str().unwrap().to_string()])
            .unwrap_or_else(|error| panic!("{name}: {error}"));
        assert_eq!(out, expected_json(header, &row), "{name}");
        let invalid_fields = header
            .split('\t')
            .map(|_| "x")
            .collect::<Vec<_>>()
            .join("\t");
        for malformed in [
            String::new(),
            "wrong\n".to_string(),
            format!("{header}\nwrong\n"),
            format!("{header}\n{invalid_fields}\n"),
        ] {
            fs::write(&path, malformed).unwrap();
            assert!(
                snomed_cli::run(&["export".to_string(), path.to_str().unwrap().to_string()])
                    .is_err(),
                "export accepted malformed {name}"
            );
        }
    }

    let concrete = tmp
        .path()
        .join("sct2_RelationshipConcreteValues_Snapshot_INT_20190731.txt");
    assert!(
        snomed_cli::run(&["export".to_string(), concrete.to_str().unwrap().to_string(),]).is_err()
    );
    let relationship_id = SctId::compose(8081, ComponentType::Relationship, None).unwrap();
    fs::write(
        &concrete,
        format!(
            "id\teffectiveTime\tactive\tmoduleId\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
             {relationship_id}\t20190731\t1\t900000000000207008\t{a}\t#1.50\t0\t{b}\t{c}\t138875005\n"
        ),
    )
    .unwrap();
    let out =
        snomed_cli::run(&["export".to_string(), concrete.to_str().unwrap().to_string()]).unwrap();
    // The value's type is not a column: `#` or quotes mark it in the file.
    assert_eq!(
        out,
        format!(
            "{{\"id\":\"{relationship_id}\",\"effectiveTime\":\"20190731\",\"active\":true,\
             \"moduleId\":\"900000000000207008\",\"sourceId\":\"{a}\",\"valueType\":\"number\",\
             \"value\":\"1.50\",\"relationshipGroup\":0,\"typeId\":\"{b}\",\
             \"characteristicTypeId\":\"{c}\",\"modifierId\":\"138875005\"}}\n"
        )
    );
    let concrete_header = "id\teffectiveTime\tactive\tmoduleId\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId";
    let invalid_fields = concrete_header
        .split('\t')
        .map(|_| "x")
        .collect::<Vec<_>>()
        .join("\t");
    for malformed in [
        String::new(),
        "wrong\n".to_string(),
        format!("{concrete_header}\nwrong\n"),
        format!("{concrete_header}\n{invalid_fields}\n"),
    ] {
        fs::write(&concrete, malformed).unwrap();
        assert!(
            snomed_cli::run(&["export".to_string(), concrete.to_str().unwrap().to_string()])
                .is_err()
        );
    }
}

#[test]
fn export_propagates_errors_for_every_component_shape() {
    let tmp = TempDir::new("export-component-errors");
    let common = "id\teffectiveTime\tactive\tmoduleId";
    let cases = [
        ("sct2_Concept_Snapshot_INT_20190731.txt", format!("{common}\tdefinitionStatusId")),
        ("sct2_Description_Snapshot-en_INT_20190731.txt", format!("{common}\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId")),
        ("sct2_Relationship_Snapshot_INT_20190731.txt", format!("{common}\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId")),
        ("sct2_RelationshipConcreteValues_Snapshot_INT_20190731.txt", format!("{common}\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId")),
        ("sct2_Identifier_Snapshot_INT_20190731.txt", "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId".to_string()),
    ];
    for (name, header) in cases {
        let path = tmp.path().join(name);
        assert!(
            snomed_cli::run(&["export".to_string(), path.to_str().unwrap().to_string()]).is_err()
        );
        let invalid_fields = header
            .split('\t')
            .map(|_| "x")
            .collect::<Vec<_>>()
            .join("\t");
        for malformed in [
            String::new(),
            "wrong\n".to_string(),
            format!("{header}\nwrong\n"),
            format!("{header}\n{invalid_fields}\n"),
        ] {
            fs::write(&path, malformed).unwrap();
            assert!(
                snomed_cli::run(&["export".to_string(), path.to_str().unwrap().to_string()])
                    .is_err()
            );
        }
    }
}

#[test]
fn command_error_boundaries_propagate_in_the_integration_build() {
    let tmp = TempDir::new("command-error-boundaries");
    let dir = tmp.path().to_str().unwrap();

    for command in ["load", "validate"] {
        assert!(snomed_cli::run(&[command.to_string()]).is_err());
        assert!(
            snomed_cli::run(&[command.to_string(), dir.to_string(), "extra".to_string(),]).is_err()
        );
    }
    assert!(snomed_cli::run(&[
        "lookup".to_string(),
        dir.to_string(),
        "not-an-id".to_string(),
    ])
    .is_err());
    let absent = tmp.path().join("absent-release");
    let absent = absent.to_str().unwrap();
    let error = snomed_cli::run(&["ecl".into(), absent.into(), "<<<".into()]).unwrap_err();
    assert!(error.is::<snomed_ecl::EclError>(), "{error}");
    for command in ["classify", "nnf"] {
        let error = snomed_cli::run(&[
            command.into(),
            "--full".into(),
            absent.into(),
            "not-an-id".into(),
        ])
        .unwrap_err();
        assert!(error.is::<snomed_core::SctIdError>(), "{command}: {error}");
    }

    let missing = tmp.path().join("sct2_Concept_Snapshot_INT_20190731.txt");
    assert!(
        snomed_cli::run(&["export".to_string(), missing.to_str().unwrap().to_string(),]).is_err()
    );
}

#[test]
fn classification_summaries_cap_long_failure_and_skip_lists() {
    let tmp = TempDir::new("classification-capped-lists");
    let mut contents = String::from(
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n",
    );
    for index in 1_i32..=6_i32 {
        contents.push_str(&format!(
            "80000000-0000-4000-8000-{index:012}\t20190731\t1\t900000000000207008\t733073007\t138875005\tSubClassOf(:138875005 ObjectUnionOf(:138875005 :138875005))\n"
        ));
    }
    for index in 7_i32..=12_i32 {
        contents.push_str(&format!(
            "80000000-0000-4000-8000-{index:012}\t20190731\t1\t900000000000207008\t733073007\t138875005\tReflexiveObjectProperty(:116680003)\n"
        ));
    }
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        &contents,
    );

    for command in ["classify", "nnf"] {
        let output = snomed_cli::run(&[
            command.to_string(),
            tmp.path().to_str().unwrap().to_string(),
        ])
        .unwrap();
        assert!(output.contains("6 failed to parse"), "{command}: {output}");
        assert!(output.contains("... and 1 more"), "{command}: {output}");
    }
}

#[test]
fn export_dir_reads_the_full_view_with_the_full_flag() {
    let tmp = TempDir::new("export-dir-full");
    write(
        tmp.path(),
        "Full/Terminology/sct2_Concept_Full_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         138875005\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );
    let out_dir = tmp.path().join("ndjson-out");

    let summary = snomed_cli::run(&[
        "export".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        out_dir.to_str().unwrap().to_string(),
        "--full".to_string(),
    ])
    .unwrap();

    assert!(
        summary.contains("exported 1 file(s), skipped 0"),
        "{summary}"
    );
    assert!(out_dir
        .join("sct2_Concept_Full_INT_20190731.ndjson")
        .exists());

    // The first run's NDJSON is named like a release file and sits inside the
    // input tree, so the second run reports it (spec/02 rule 7).
    // Leading `--full` also routes to directory export, and unknown flags
    // fail cleanly without creating output directories named after the flag.
    let out_dir_leading = tmp.path().join("ndjson-leading");
    let leading = snomed_cli::run(&[
        "export".to_string(),
        "--full".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        out_dir_leading.to_str().unwrap().to_string(),
    ])
    .unwrap();
    assert!(
        leading.contains("exported 1 file(s), skipped 1"),
        "{leading}"
    );

    let err = snomed_cli::run(&[
        "export".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "--bogus".to_string(),
    ])
    .unwrap_err();
    assert!(
        err.to_string().contains("unexpected argument '--bogus'"),
        "{err}"
    );
    assert!(!Path::new("--bogus").exists());
    assert!(snomed_cli::run(&["load".to_string(), "--bogus".to_string()]).is_err());
    assert!(snomed_cli::run(&["classify".to_string(), "--bogus".to_string()]).is_err());
}

#[test]
fn classify_and_nnf_fail_a_release_with_no_owl_axioms() {
    // spec/16 rule 3.
    let tmp = TempDir::new("classify-none");
    write_synthetic_release(tmp.path());
    for command in ["classify", "nnf"] {
        let error = snomed_cli::run(&[command.into(), tmp.path().to_str().unwrap().into()])
            .unwrap_err()
            .to_string();
        assert!(error.contains("no OWL axioms loaded"), "{command}: {error}");
    }
}

#[test]
fn classify_shows_entailed_supertypes_for_a_concept() {
    let tmp = TempDir::new("classify-entailed");
    write_synthetic_release(tmp.path());
    // MI ⊑ Disease ⊑ Clinical finding, entirely via OWL axioms —
    // independent of the release's RF2 Relationship-derived hierarchy —
    // so seeing 404684003 in the output proves the completion algorithm
    // actually ran, not just that it echoed a stated axiom.
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000041\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 :64572001)\n\
         80000000-0000-4000-8000-000000000042\t20190731\t1\t900000000000207008\t733073007\t64572001\tSubClassOf(:64572001 :404684003)\n",
    );

    let out = snomed_cli::run(&[
        "classify".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "22298006".to_string(),
    ])
    .unwrap();

    assert!(
        out.contains("OWL axioms: 2 parsed, 0 failed to parse"),
        "{out}"
    );
    assert!(
        out.contains("22298006 is entailed to be subsumed by 2 concept(s):"),
        "{out}"
    );
    assert!(out.contains("64572001  Disease (disorder)"), "{out}");
    assert!(
        out.contains("404684003  Clinical finding (finding)"),
        "{out}"
    );
}

#[test]
fn classify_reports_parse_failures_without_aborting() {
    let tmp = TempDir::new("classify-parse-failure");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000043\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 :64572001)\n\
         80000000-0000-4000-8000-000000000044\t20190731\t1\t900000000000207008\t733073007\t64572001\tSubClassOf(:64572001 ObjectUnionOf(:404684003 :404684003))\n",
    );

    let out = snomed_cli::run(&[
        "classify".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ])
    .unwrap();

    assert!(
        out.contains("OWL axioms: 1 parsed, 1 failed to parse"),
        "{out}"
    );
    assert!(out.contains("parse error on 64572001"), "{out}");
}

#[test]
fn nnf_shows_proximal_parents_and_attributes_for_a_concept() {
    let tmp = TempDir::new("nnf-concept");
    write_synthetic_release(tmp.path());
    // MI ⊑ Disease ⊑ Clinical finding, plus an attribute on MI. Proximal-
    // parent reduction must keep only Disease (Clinical finding is
    // transitively redundant, implied by Disease) — proving the
    // redundancy elimination actually ran, not just echoed stated axioms.
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000051\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 :64572001)\n\
         80000000-0000-4000-8000-000000000052\t20190731\t1\t900000000000207008\t733073007\t64572001\tSubClassOf(:64572001 :404684003)\n\
         80000000-0000-4000-8000-000000000053\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 ObjectSomeValuesFrom(:116676008 :55641003))\n",
    );

    let out = snomed_cli::run(&[
        "nnf".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "22298006".to_string(),
    ])
    .unwrap();

    assert!(out.contains("22298006 necessary normal form:"), "{out}");
    assert!(out.contains("is-a (1):"), "{out}");
    assert!(out.contains("64572001  Disease (disorder)"), "{out}");
    assert!(
        !out.contains("404684003  Clinical finding (finding)"),
        "Clinical finding should be redundant (implied by Disease), not a proximal parent: {out}"
    );
    assert!(out.contains("attributes (1):"), "{out}");
    assert!(
        out.contains("group 0: 116676008 (?)  =  55641003 (?)"),
        "{out}"
    );
}

#[test]
fn nnf_reports_parse_failures_without_aborting() {
    let tmp = TempDir::new("nnf-parse-failure");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000054\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 :64572001)\n\
         80000000-0000-4000-8000-000000000055\t20190731\t1\t900000000000207008\t733073007\t64572001\tSubClassOf(:64572001 ObjectUnionOf(:404684003 :404684003))\n",
    );

    let out =
        snomed_cli::run(&["nnf".to_string(), tmp.path().to_str().unwrap().to_string()]).unwrap();

    assert!(
        out.contains("OWL axioms: 1 parsed, 1 failed to parse"),
        "{out}"
    );
    assert!(out.contains("parse error on 64572001"), "{out}");
}

#[test]
fn classify_and_nnf_skip_owl_ontology_header_rows() {
    let tmp = TempDir::new("owl-ontology-refset");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000061\t20190731\t1\t900000000000207008\t762103008\t900000000000207008\tPrefix(:=<http://snomed.info/id/>)\n\
         80000000-0000-4000-8000-000000000062\t20190731\t1\t900000000000207008\t762103008\t900000000000207008\tOntology(<http://snomed.info/sct/900000000000207008>)\n\
         80000000-0000-4000-8000-000000000063\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 :64572001)\n",
    );
    let dir = tmp.path().to_str().unwrap().to_string();

    for cmd in ["classify", "nnf"] {
        let out = snomed_cli::run(&[cmd.into(), dir.clone(), "22298006".into()]).unwrap();
        assert!(
            out.contains("OWL axioms: 1 parsed, 0 failed to parse"),
            "{cmd}: {out}"
        );
        assert!(out.contains("64572001  Disease (disorder)"), "{cmd}: {out}");
    }
}

#[test]
fn validate_reports_a_uuid_reused_by_another_member_type() {
    let tmp = TempDir::new("member-types");
    write_synthetic_release(tmp.path());
    let id = "80000000-0000-4000-8000-000000000001";
    let header = "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId";
    let fields = "900000000000207008\t900000000000534007\t138875005";
    write(
        tmp.path(),
        "der2_Refset_SimpleSnapshot_INT_20250801.txt",
        &format!("{header}\n{id}\t20250801\t1\t{fields}\n"),
    );
    write(
        tmp.path(),
        "der2_sRefset_SimpleMapSnapshot_INT_20260801.txt",
        &format!("{header}\tmapTarget\n{id}\t20260801\t0\t{fields}\tX\n"),
    );
    let root = tmp.path().to_str().unwrap();
    let (status, out, err) = run_binary(&["validate", root]);
    assert_eq!(status, 1, "{out} {err}");
    assert!(
        out.contains("multiple refset member types") && out.contains(id),
        "{out}"
    );
    for (query, count) in [
        ("^ 900000000000534007", "0"),
        ("^ 900000000000534007 {{ M active = false }}", "1"),
    ] {
        let (status, out, err) = run_binary(&["ecl", root, query]);
        assert_eq!(status, 0, "{err}");
        assert!(out.starts_with(count), "{out}");
    }
}

#[test]
fn validate_reports_a_clean_release() {
    let tmp = TempDir::new("validate-clean");
    write_synthetic_release(tmp.path());

    let out = snomed_cli::run(&[
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ])
    .unwrap();

    assert!(
        out.contains("no issues found (3 concepts checked)"),
        "{out}"
    );
}

#[test]
fn validate_reports_only_inactive_parents_separately() {
    let tmp = TempDir::new("inactive-parent");
    write_synthetic_release(tmp.path());
    let path = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt");
    let concepts = fs::read_to_string(&path).unwrap();
    fs::write(
        path,
        concepts.replace("404684003\t20190731\t1", "404684003\t20190731\t0"),
    )
    .unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_snomed"))
        .arg("validate")
        .arg(tmp.path())
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(1_i32));
    assert_eq!(String::from_utf8(result.stdout).unwrap(),
        "1 issue(s) found:\n  active concepts with only inactive IS-A parents (spec/07 rule 2) (1):\n    64572001\n");
}

#[test]
fn validate_detects_a_dangling_relationship_destination() {
    let tmp = TempDir::new("validate-dangling");
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         404684003\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );
    let rel = SctId::compose(3001, ComponentType::Relationship, None).unwrap();
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Relationship_Snapshot_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
             {rel}\t20190731\t1\t900000000000207008\t404684003\t138875005\t0\t116680003\t900000000000011006\t900000000000451002\n",
        ),
    );

    let err = snomed_cli::run(&[
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ])
    .unwrap_err();
    let out = &err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert_eq!(err.to_string(), "validation failed");

    assert!(out.contains("1 issue(s) found"), "{out}");
    assert!(
        out.contains("dangling relationship destination references (1):"),
        "{out}"
    );
    assert!(out.contains(&rel.to_string()), "{out}");
}

#[test]
fn export_rejects_unrecognized_file_name() {
    let tmp = TempDir::new("export-bad-name");
    write(tmp.path(), "not-an-rf2-file.txt", "hello\n");
    let err = snomed_cli::run(&[
        "export".to_string(),
        tmp.path()
            .join("not-an-rf2-file.txt")
            .to_str()
            .unwrap()
            .to_string(),
    ])
    .unwrap_err();
    assert!(!err.to_string().is_empty());
}

#[test]
fn cli_boundary_outputs_cover_skips_empty_relations_and_unsupported_exports() {
    let tmp = TempDir::new("cli-boundaries");
    write_synthetic_release(tmp.path());
    write(tmp.path(), "Snapshot/notes.txt", "ignored\n");
    let synonym_id = SctId::compose(8111, ComponentType::Description, None).unwrap();
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_TextDefinition_Snapshot-en_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n\
             {synonym_id}\t20190731\t1\t900000000000207008\t404684003\ten\t900000000000013009\tFinding synonym\t900000000000448009\n"
        ),
    );

    let load = snomed_cli::run(&["load".into(), tmp.path().to_str().unwrap().into()]).unwrap();
    assert!(load.contains("skipped"), "{load}");

    let lookup = snomed_cli::run(&[
        "lookup".into(),
        tmp.path().to_str().unwrap().into(),
        "404684003".into(),
    ])
    .unwrap();
    assert!(lookup.contains("synonym: Finding synonym"), "{lookup}");
    let root_lookup = snomed_cli::run(&[
        "lookup".into(),
        tmp.path().to_str().unwrap().into(),
        "138875005".into(),
    ])
    .unwrap();
    assert!(!root_lookup.contains("parents:"), "{root_lookup}");

    write_owl_axioms(tmp.path(), &["SubClassOf(:404684003 :138875005)"]);
    // Loaded, but named by no axiom.
    let nnf = snomed_cli::run(&[
        "nnf".into(),
        tmp.path().to_str().unwrap().into(),
        "64572001".into(),
    ])
    .unwrap();
    assert!(nnf.contains("no necessary normal form"), "{nnf}");

    let unsupported = tmp
        .path()
        .join("der2_cRefset_OrderedComponentSnapshot_INT_20190731.txt");
    fs::write(
        &unsupported,
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\torder\n",
    )
    .unwrap();
    let error =
        snomed_cli::run(&["export".into(), unsupported.to_str().unwrap().into()]).unwrap_err();
    assert!(error.to_string().contains("not yet exportable"));
    assert!(snomed_cli::run(&["export".into(), tmp.path().to_str().unwrap().into(),]).is_err());
}

#[test]
fn validate_fails_an_empty_release_directory() {
    let tmp = TempDir::new("validate-empty");
    let err = snomed_cli::run(&[
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ])
    .unwrap_err();
    let failed = err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("an empty release is a ValidationFailed");
    assert!(
        failed
            .report
            .contains("no concepts loaded: nothing to validate"),
        "{}",
        failed.report
    );
}

#[test]
fn validate_binary_exits_non_zero_on_findings_and_prints_the_report() {
    let tmp = TempDir::new("validate-binary-empty");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_snomed"))
        .args(["validate", tmp.path().to_str().unwrap()])
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1_i32));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("nothing to validate"), "{stdout}");
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert!(
        stderr.ends_with("loaded 0 file(s), skipped 0\nerror: validation failed\n"),
        "{stderr}"
    );
}

/// One OWL Expression row per axiom, all on `404684003`.
fn write_owl_axioms(root: &Path, axioms: &[&str]) {
    let mut rows = String::from(
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n",
    );
    for (index, axiom) in axioms.iter().enumerate() {
        rows += &format!(
            "80000000-0000-4000-8000-{index:012}\t20190731\t1\t900000000000207008\t733073007\t404684003\t{axiom}\n"
        );
    }
    write(
        root,
        "Snapshot/Terminology/sct2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        &rows,
    );
}

/// `run_binary`'s exit status, standard output, and standard error.
#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn run_binary(args: &[&str]) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let args = args.iter().map(std::ffi::OsString::from);
    let status = snomed_cli::run_binary(args, &mut out, &mut err);
    (
        status,
        String::from_utf8(out).unwrap(),
        String::from_utf8(err).unwrap(),
    )
}

#[test]
fn no_arguments_prints_help_and_exits_zero() {
    // spec/16 rule 10.
    let bare = run_binary(&[]);
    assert_eq!(bare, run_binary(&["--help"]));
    assert_eq!((bare.0, bare.2.as_str()), (0, ""));
    assert!(bare.1.contains("Usage: snomed [COMMAND]"), "{}", bare.1);
}

#[test]
fn commands_fail_a_directory_with_nothing_to_answer_from() {
    // spec/16 rule 3.
    let tmp = TempDir::new("nothing-loaded");
    let dir = tmp.path().to_str().unwrap();
    let out_dir = tmp.path().join("out");
    let out_dir = out_dir.to_str().unwrap();
    for (args, expected) in [
        (&["load", dir][..], "no Snapshot release files loaded from"),
        (
            &["load", dir, "--full"],
            "no Full release files loaded from",
        ),
        (&["lookup", dir, "138875005"], "no concepts loaded from"),
        (&["ecl", dir, "*"], "no concepts loaded from"),
        (&["classify", dir], "no OWL axioms loaded"),
        (&["nnf", dir], "no OWL axioms loaded"),
        (
            &["export", dir, out_dir],
            "no exportable Snapshot release files in",
        ),
    ] {
        let (status, out, err) = run_binary(args);
        assert_eq!((status, out.as_str()), (1, ""), "{args:?}");
        assert!(
            err.contains(&format!("error: {expected}")),
            "{args:?}: {err}"
        );
    }
    assert!(!Path::new(out_dir).exists());

    // A query that matches nothing in a loaded release is an answer.
    write_synthetic_release(tmp.path());
    let (status, out, _) = run_binary(&["ecl", dir, "< 64572001"]);
    assert_eq!((status, out.as_str()), (0, "0 match(es)\n"));

    // Axiom rows that all fail to parse leave nothing to answer from either.
    write_owl_axioms(tmp.path(), &["SubClassOf(", "NotAnAxiom(:404684003)"]);
    for command in ["classify", "nnf"] {
        let (status, out, err) = run_binary(&[command, dir]);
        assert_eq!((status, out.as_str()), (1, ""), "{command}");
        assert!(
            err.contains("error: none of the 2 OWL axiom(s) could be parsed; the first, on "),
            "{command}: {err}"
        );
    }
}

#[test]
fn skipped_files_are_named_and_answers_do_not_vary() {
    // spec/16 rules 1, 2 and 4.
    let tmp = TempDir::new("skipped-files");
    write_synthetic_release(tmp.path());
    write_owl_axioms(tmp.path(), &["SubClassOf(:404684003 :138875005)"]);
    write(tmp.path(), "Snapshot/notes.txt", "not a release file\n");
    let unread = "der2_cRefset_UnheardOfSnapshot_INT_20190731.txt";
    write(tmp.path(), &format!("Snapshot/Refset/{unread}"), "id\n");
    let dir = tmp.path().to_str().unwrap();

    for args in [
        &["lookup", dir, "138875005"][..],
        &["ecl", dir, "*"],
        &["validate", dir],
        &["classify", dir],
        &["nnf", dir],
    ] {
        let (status, out, err) = run_binary(args);
        assert_eq!(status, 0, "{args:?}: {err}");
        assert!(err.contains("skipped 2\n"), "{args:?}: {err}");
        assert!(
            err.contains("notes.txt") && err.contains(unread),
            "{args:?}: {err}"
        );
        assert!(!out.contains("notes.txt"), "{args:?}: {out}");
        assert_eq!(run_binary(args).1, out, "{args:?}");
    }

    let (_, loaded, _) = run_binary(&["load", dir]);
    assert!(
        loaded.contains("notes.txt") && loaded.contains(unread),
        "{loaded}"
    );
    assert_eq!(run_binary(&["load", dir]).1, loaded);

    let (_, report, _) = run_binary(&["validate", dir]);
    assert!(
        report.starts_with("1 release file(s) not checked:\n") && report.contains(unread),
        "{report}"
    );
    assert!(report.contains("no issues found"), "{report}");
}

#[test]
fn a_closed_output_ends_quietly_and_other_write_failures_do_not() {
    // spec/16 rule 6.
    struct Failing(std::io::ErrorKind);
    impl std::io::Write for Failing {
        fn write(&mut self, _: &[u8]) -> std::io::Result<usize> {
            Err(self.0.into())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let run = |id: &str, kind| {
        let mut err = Vec::new();
        let args = ["sctid", id].map(std::ffi::OsString::from);
        let status = snomed_cli::run_binary(args, &mut Failing(kind), &mut err);
        (status, String::from_utf8(err).unwrap())
    };
    let closed = std::io::ErrorKind::BrokenPipe;
    let tmp = TempDir::new("export-broken-pipe");
    write_synthetic_release(tmp.path());
    let file = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt");
    for (kind, expected) in [(closed, 0), (std::io::ErrorKind::StorageFull, 1)] {
        let args = [
            std::ffi::OsString::from("export"),
            file.clone().into_os_string(),
        ];
        let mut err = Vec::new();
        assert_eq!(
            snomed_cli::run_binary(args, &mut Failing(kind), &mut err),
            expected
        );
        assert_eq!(err.is_empty(), expected == 0);
    }
    assert_eq!(run("138875005", closed), (0, String::new()));
    let (status, err) = run("138875005", std::io::ErrorKind::StorageFull);
    assert_eq!(status, 1);
    assert!(err.starts_with("error: cannot write the output: "), "{err}");
}

#[test]
fn export_errors_name_the_file() {
    // spec/16 rule 5.
    let tmp = TempDir::new("export-names-file");
    write_synthetic_release(tmp.path());
    let bad = "sct2_Concept_Snapshot_INT_20190731.txt";
    write(
        tmp.path(),
        &format!("Snapshot/Terminology/{bad}"),
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\nmalformed\n",
    );
    let dir = tmp.path().to_str().unwrap();
    let file = tmp.path().join("Snapshot/Terminology").join(bad);
    let file = file.to_str().unwrap();
    let out = tmp.path().join("out");
    let out = out.to_str().unwrap();
    for args in [
        &["export", dir, out][..],
        &["export", file],
        &["export", file, out],
    ] {
        let args: Vec<String> = args.iter().map(|arg| arg.to_string()).collect();
        let error = snomed_cli::run(&args).unwrap_err();
        assert!(
            error.to_string().starts_with("exporting ") && error.to_string().contains(bad),
            "{args:?}: {error}"
        );
        assert!(error.source().is_some(), "{args:?}");
    }
}

#[test]
fn classification_summaries_add_up_every_concept() {
    let tmp = TempDir::new("classification-totals");
    write_synthetic_release(tmp.path());
    // Two parents and two attributes on one concept, one parent on another.
    write_owl_axioms(
        tmp.path(),
        &[
            "SubClassOf(:404684003 ObjectIntersectionOf(:138875005 :64572001 \
             ObjectSomeValuesFrom(:116676008 :55641003) ObjectSomeValuesFrom(:363698007 :55641003)))",
            "SubClassOf(:22298006 :138875005)",
        ],
    );
    let dir = tmp.path().to_str().unwrap();
    let summary = run(&["nnf", dir]).unwrap();
    assert!(
        summary.contains(" 3 proximal parent(s), 2 attribute(s) total"),
        "{summary}"
    );
    // A concept is not counted as its own supertype.
    let summary = run(&["classify", dir]).unwrap();
    assert!(
        summary.contains("5 concept(s) classified, 3 entailed subsumption pair(s) total"),
        "{summary}"
    );
}

#[test]
fn nnf_marks_forms_that_omit_part_of_a_definition() {
    // spec/14 rule 8.
    let tmp = TempDir::new("nnf-incomplete");
    write_synthetic_release(tmp.path());
    write_owl_axioms(
        tmp.path(),
        &["SubClassOf(:404684003 ObjectIntersectionOf(:138875005 DataHasValue(:64572001 \"5\"^^xsd:decimal)))"],
    );
    let dir = tmp.path().to_str().unwrap();
    let (_, form, _) = run_binary(&["nnf", dir, "404684003"]);
    assert!(form.contains("incomplete: this form omits"), "{form}");
    let (_, form, _) = run_binary(&["nnf", dir, "138875005"]);
    assert!(!form.contains("incomplete"), "{form}");
    let (_, summary, _) = run_binary(&["nnf", dir]);
    assert!(summary.contains("1 form(s) omit"), "{summary}");
}

#[test]
fn validate_binary_reports_dangling_sources_when_no_concepts_were_loaded() {
    let tmp = TempDir::new("validate-concrete-only");
    let id = SctId::compose(4001, ComponentType::Relationship, None).unwrap();
    write(
        tmp.path(),
        "sct2_RelationshipConcreteValues_Snapshot_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
             {id}\t20190731\t1\t900000000000207008\t138875005\t#1\t0\t404684003\t900000000000011006\t900000000000451002\n"
        ),
    );
    let output = Command::new(env!("CARGO_BIN_EXE_snomed"))
        .arg("validate")
        .arg(tmp.path())
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1_i32));
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(stdout.contains("1 issue(s) found"), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "dangling relationship source references (1):\n    {id}\n"
        )),
        "{stdout}"
    );
}

#[test]
fn export_dir_refuses_inputs_that_would_share_an_output_file() {
    let tmp = TempDir::new("export-dir-collision");
    let concept = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
                   138875005\t20190731\t1\t900000000000207008\t900000000000074008\n";
    write(
        tmp.path(),
        "a/sct2_Concept_Snapshot_INT_20190731.txt",
        concept,
    );
    write(
        tmp.path(),
        "b/sct2_Concept_Snapshot_INT_20190731.txt",
        concept,
    );
    let out_dir = tmp.path().join("ndjson-out");

    let err = snomed_cli::run(&[
        "export".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        out_dir.to_str().unwrap().to_string(),
    ])
    .unwrap_err()
    .to_string();

    assert!(
        err.contains("would both export to sct2_Concept_Snapshot_INT_20190731.ndjson"),
        "{err}"
    );
    assert!(!out_dir
        .join("sct2_Concept_Snapshot_INT_20190731.ndjson")
        .exists());
}

#[test]
fn validate_reports_an_unsatisfied_module_dependency() {
    // spec/08 rule 5: the core module depends on the model component
    // module at 20190731, but nothing from that module is loaded.
    let tmp = TempDir::new("validate-module-dependency");
    write_synthetic_release(tmp.path());
    let member = "80000000-0000-4000-8000-000000000501";
    write(
        tmp.path(),
        "Snapshot/Refset/Metadata/der2_ssRefset_ModuleDependencySnapshot_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tsourceEffectiveTime\ttargetEffectiveTime\n\
             {member}\t20190731\t1\t900000000000207008\t900000000000534007\t900000000000012004\t20190731\t20190731\n"
        ),
    );

    let err = snomed_cli::run(&[
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ])
    .unwrap_err();
    let out = &err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    // The module concept is not loaded either (spec/08 rule 6).
    assert!(out.contains("2 issue(s) found"), "{out}");
    assert!(
        out.contains("refset members naming a missing component (1):"),
        "{out}"
    );
    assert!(
        out.contains("not loaded at the required version (spec/08 rule 5) (1):"),
        "{out}"
    );
    assert!(out.contains(member), "{out}");
}

#[test]
fn validate_distinguishes_unverified_and_declared_module_versions() {
    let tmp = TempDir::new("validate-module-version-flags");
    // Core module's only concept changed in January; extension depends on
    // core at June 30. Without a declaration this is unverified, not
    // known-old; `--module-version` distinguishes old from current.
    let ext = SctId::compose(9900, ComponentType::Concept, Some(1000124)).unwrap();
    let member = "80000000-0000-4000-8000-000000000502";
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Concept_Snapshot_INT_20260630.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
             138875005\t20260131\t1\t900000000000207008\t900000000000074008\n\
             900000000000207008\t20260131\t0\t900000000000207008\t900000000000074008\n\
             {ext}\t20260630\t1\t{ext}\t900000000000074008\n"
        ),
    );
    let rel = SctId::compose(9901, ComponentType::Relationship, Some(1000124)).unwrap();
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Relationship_Snapshot_INT_20260630.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
             {rel}\t20260630\t1\t{ext}\t{ext}\t138875005\t0\t116680003\t900000000000011006\t900000000000451002\n"
        ),
    );
    write(
        tmp.path(),
        "Snapshot/Refset/Metadata/der2_ssRefset_ModuleDependencySnapshot_INT_20260630.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tsourceEffectiveTime\ttargetEffectiveTime\n\
             {member}\t20260630\t1\t{ext}\t900000000000534007\t900000000000207008\t20260630\t20260630\n"
        ),
    );
    let dir = tmp.path().to_str().unwrap().to_string();

    // No declaration -> unverified, exit failure.
    let err = snomed_cli::run(&["validate".into(), dir.clone()]).unwrap_err();
    let out = &err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert!(out.contains("1 issue(s) found"), "{out}");
    assert!(
        out.contains("version is not verified (spec/08 rule 5) (1):"),
        "{out}"
    );
    assert!(out.contains(member), "{out}");

    // Declared old -> unsatisfied, exit failure.
    let err_old = snomed_cli::run(&[
        "validate".into(),
        dir.clone(),
        "--module-version".into(),
        "900000000000207008=20260131".into(),
    ])
    .unwrap_err();
    let out_old = &err_old
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert!(
        out_old.contains("not loaded at the required version (spec/08 rule 5) (1):"),
        "{out_old}"
    );
    assert!(out_old.contains(member), "{out_old}");

    // Declared current -> clean.
    let ok = snomed_cli::run(&[
        "validate".into(),
        dir.clone(),
        "--module-version".into(),
        "900000000000207008=20260630".into(),
    ])
    .unwrap();
    assert!(ok.contains("no issues found (3 concepts checked)"), "{ok}");

    // `--full` reads no Full files here, so nothing is loaded: not the
    // findings the Snapshot has. Then bad `--module-version` flag shapes.
    let error = run(&["validate", "--full", &dir]).unwrap_err();
    let failed = error
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("an empty view is a ValidationFailed");
    assert_eq!(failed.report, "no concepts loaded: nothing to validate\n");
    for bad in [
        vec!["validate".into(), dir.clone(), "--module-version".into()],
        vec![
            "validate".into(),
            dir.clone(),
            "--module-version".into(),
            "missing-equals".into(),
        ],
        vec![
            "validate".into(),
            dir.clone(),
            "--module-version".into(),
            "bad=20260630".into(),
        ],
        vec![
            "validate".into(),
            dir.clone(),
            "--module-version".into(),
            "900000000000207008=bad".into(),
        ],
        vec!["validate".into(), dir.clone(), "--bogus".into()],
        vec!["validate".into(), dir.clone(), "extra-dir".into()],
    ] {
        assert!(snomed_cli::run(&bad).is_err(), "{bad:?}");
    }
}

#[test]
fn cli_usage_lookup_without_fsn_and_export_full_non_dir_errors() {
    let usage = snomed_cli::run(&[]).unwrap();
    assert!(usage.contains("Usage: snomed [COMMAND]"), "{usage}");

    let tmp = TempDir::new("cli-lookup-no-fsn");
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         138875005\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );
    let desc_id = SctId::compose(4010, ComponentType::Description, None).unwrap();
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Description_Snapshot-en_INT_20190731.txt",
        &format!(
            "id\teffectiveTime\tactive\tmoduleId\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n\
             {desc_id}\t20190731\t0\t900000000000207008\t138875005\ten\t900000000000013009\tRetired synonym\t900000000000448009\n"
        ),
    );

    let out = snomed_cli::run(&[
        "lookup".to_string(),
        tmp.path().to_str().unwrap().to_string(),
        "138875005".to_string(),
    ])
    .unwrap();
    assert!(out.contains("138875005  active=true"), "{out}");
    assert!(!out.contains("FSN:"), "{out}");
    assert!(!out.contains("Retired synonym"), "{out}");

    let concept_file = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20190731.txt");
    let out_dir = tmp.path().join("full-out");
    assert!(snomed_cli::run(&[
        "export".to_string(),
        "--full".to_string(),
        concept_file.to_str().unwrap().to_string(),
        out_dir.to_str().unwrap().to_string(),
    ])
    .is_err());
}

const ONE_CONCEPT: &str = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
                           138875005\t20190731\t1\t900000000000207008\t900000000000074008\n";
const CONCEPT_FILE: &str = "sct2_Concept_Snapshot_INT_20190731.txt";

fn export(input: &Path, output: &Path) -> Result<String, String> {
    snomed_cli::run(&[
        "export".to_string(),
        input.display().to_string(),
        output.display().to_string(),
    ])
    .map_err(|error| error.to_string())
}

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn names_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(dir)
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

#[test]
fn export_refuses_to_write_over_its_input() {
    let tmp = TempDir::new("export-onto-input");
    write(tmp.path(), CONCEPT_FILE, ONE_CONCEPT);
    let input = tmp.path().join(CONCEPT_FILE);

    #[cfg_attr(not(unix), expect(unused_mut, reason = "links are added on Unix"))]
    let mut destinations = vec![input.clone(), tmp.path().join(".").join(CONCEPT_FILE)];
    let hard = tmp.path().join("hard.ndjson");
    fs::hard_link(&input, &hard).unwrap();
    #[cfg(unix)]
    destinations.push(hard);
    #[cfg(unix)]
    {
        let soft = tmp.path().join("soft.ndjson");
        std::os::unix::fs::symlink(&input, &soft).unwrap();
        destinations.push(soft);
    }

    for destination in destinations {
        let error = export(&input, &destination).unwrap_err();
        assert!(error.contains("is an input file"), "{error}");
        assert_eq!(fs::read_to_string(&input).unwrap(), ONE_CONCEPT);
    }
}

#[test]
fn failed_export_leaves_the_destination_as_it_was() {
    let tmp = TempDir::new("export-failure");
    write(tmp.path(), CONCEPT_FILE, &format!("{ONE_CONCEPT}bad\n"));
    let input = tmp.path().join(CONCEPT_FILE);
    write(tmp.path(), "old.ndjson", "OLD\n");
    let old = tmp.path().join("old.ndjson");

    assert!(export(&input, &old).is_err());
    assert!(export(&input, &tmp.path().join("new.ndjson")).is_err());

    assert_eq!(fs::read_to_string(&old).unwrap(), "OLD\n");
    assert_eq!(names_in(tmp.path()), ["old.ndjson", CONCEPT_FILE]);
}

#[test]
fn export_reports_a_destination_it_cannot_write() {
    let tmp = TempDir::new("export-unwritable");
    write(tmp.path(), CONCEPT_FILE, ONE_CONCEPT);
    let input = tmp.path().join(CONCEPT_FILE);
    write(tmp.path(), "locked.ndjson", "OLD\n");
    let locked = tmp.path().join("locked.ndjson");
    let mut permissions = fs::metadata(&locked).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(&locked, permissions).unwrap();

    assert!(export(&input, &locked).is_err());
    assert!(export(&input, &tmp.path().join("absent/out.ndjson")).is_err());
    assert!(export(&input, tmp.path().parent().unwrap()).is_err());
    assert_eq!(fs::read_to_string(&locked).unwrap(), "OLD\n");
}

#[cfg(unix)]
#[test]
fn export_writes_through_a_link_whose_target_does_not_exist_yet() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new("export-dangling-link");
    write(tmp.path(), CONCEPT_FILE, ONE_CONCEPT);
    let input = tmp.path().join(CONCEPT_FILE);
    fs::create_dir(tmp.path().join("sub")).unwrap();
    // A chain: a relative link to another link, which names a new file.
    let outer = tmp.path().join("outer.ndjson");
    let inner = tmp.path().join("sub").join("inner.ndjson");
    symlink("sub/inner.ndjson", &outer).unwrap();
    symlink("real.ndjson", &inner).unwrap();

    export(&input, &outer).unwrap();
    for link in [&outer, &inner] {
        assert!(fs::symlink_metadata(link).unwrap().is_symlink(), "{link:?}");
    }
    let real = tmp.path().join("sub").join("real.ndjson");
    assert!(fs::read_to_string(real).unwrap().contains("138875005"));

    let cycle = tmp.path().join("cycle.ndjson");
    symlink("cycle.ndjson", &cycle).unwrap();
    assert!(export(&input, &cycle).is_err());
    assert!(fs::symlink_metadata(&cycle).unwrap().is_symlink());
}

#[cfg(unix)]
#[test]
fn export_keeps_a_destination_link_its_permissions_and_devices() {
    use std::os::unix::fs::PermissionsExt;

    let tmp = TempDir::new("export-through-link");
    write(tmp.path(), CONCEPT_FILE, ONE_CONCEPT);
    let input = tmp.path().join(CONCEPT_FILE);
    write(tmp.path(), "real.ndjson", "OLD\n");
    let real = tmp.path().join("real.ndjson");
    fs::set_permissions(&real, fs::Permissions::from_mode(0o640)).unwrap();
    let link = tmp.path().join("link.ndjson");
    std::os::unix::fs::symlink(&real, &link).unwrap();

    export(&input, &link).unwrap();
    export(&input, Path::new("/dev/null")).unwrap();

    assert!(fs::symlink_metadata(&link).unwrap().is_symlink());
    assert!(fs::read_to_string(&real).unwrap().contains("138875005"));
    assert_eq!(
        fs::metadata(&real).unwrap().permissions().mode() & 0o777,
        0o640
    );
}

#[cfg(unix)]
#[test]
fn directory_export_refuses_an_output_that_is_an_input_before_writing_any() {
    let tmp = TempDir::new("export-dir-onto-input");
    let release = tmp.path().join("release");
    write(&release, CONCEPT_FILE, ONE_CONCEPT);
    write(
        &release,
        "sct2_Concept_Snapshot_XX_20190731.txt",
        ONE_CONCEPT,
    );
    let out = tmp.path().join("out");
    fs::create_dir_all(&out).unwrap();
    // The second output is a link to the first input.
    std::os::unix::fs::symlink(
        release.join(CONCEPT_FILE),
        out.join("sct2_Concept_Snapshot_XX_20190731.ndjson"),
    )
    .unwrap();

    let error = export(&release, &out).unwrap_err();

    assert!(error.contains("is an input file"), "{error}");
    assert_eq!(
        fs::read_to_string(release.join(CONCEPT_FILE)).unwrap(),
        ONE_CONCEPT
    );
    assert_eq!(names_in(&out), ["sct2_Concept_Snapshot_XX_20190731.ndjson"]);
}

#[cfg(unix)]
#[test]
fn directory_export_protects_all_release_views_in_both_directions() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new("export-mixed-views");
    let release = tmp.path().join("release");
    let full_rel = "Full/sct2_Concept_Full_INT_20190731.txt";
    let snap_rel = "Snapshot/sct2_Concept_Snapshot_INT_20190731.txt";
    let full_body = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
                     138875005\t20180131\t1\t900000000000207008\t900000000000074008\n\
                     138875005\t20190731\t1\t900000000000207008\t900000000000074008\n";
    let snap_body = ONE_CONCEPT;
    write(&release, full_rel, full_body);
    write(&release, snap_rel, snap_body);

    // Snapshot export must refuse an output link targeting the Full input.
    let snap_out = tmp.path().join("snap-out");
    fs::create_dir_all(&snap_out).unwrap();
    symlink(
        release.join(full_rel),
        snap_out.join("sct2_Concept_Snapshot_INT_20190731.ndjson"),
    )
    .unwrap();
    let err = export(&release, &snap_out).unwrap_err();
    assert!(err.contains("is an input file"), "{err}");
    assert_eq!(
        fs::read_to_string(release.join(full_rel)).unwrap(),
        full_body
    );
    assert_eq!(
        fs::read_to_string(release.join(snap_rel)).unwrap(),
        snap_body
    );

    // Full export must refuse an output hard link targeting the Snapshot input.
    let full_out = tmp.path().join("full-out");
    fs::create_dir_all(&full_out).unwrap();
    fs::hard_link(
        release.join(snap_rel),
        full_out.join("sct2_Concept_Full_INT_20190731.ndjson"),
    )
    .unwrap();
    let err = snomed_cli::run(&[
        "export".to_string(),
        "--full".to_string(),
        release.display().to_string(),
        full_out.display().to_string(),
    ])
    .unwrap_err()
    .to_string();
    assert!(err.contains("is an input file"), "{err}");
    assert_eq!(
        fs::read_to_string(release.join(full_rel)).unwrap(),
        full_body
    );
    assert_eq!(
        fs::read_to_string(release.join(snap_rel)).unwrap(),
        snap_body
    );
}

#[cfg(unix)]
#[test]
fn directory_export_refuses_shared_publication_paths_including_dangling_links() {
    use std::os::unix::fs::symlink;

    let tmp = TempDir::new("export-shared-publication");
    let release = tmp.path().join("release");
    write(&release, CONCEPT_FILE, ONE_CONCEPT);
    write(
        &release,
        "sct2_Concept_Snapshot_US1000124_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         404684003\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );

    // Case A: two outputs linked to one existing regular file.
    let out_existing = tmp.path().join("out-existing");
    fs::create_dir_all(&out_existing).unwrap();
    let shared = tmp.path().join("shared.ndjson");
    fs::write(&shared, "PREVIOUS\n").unwrap();
    symlink(
        &shared,
        out_existing.join("sct2_Concept_Snapshot_INT_20190731.ndjson"),
    )
    .unwrap();
    symlink(
        &shared,
        out_existing.join("sct2_Concept_Snapshot_US1000124_20190731.ndjson"),
    )
    .unwrap();
    let err = export(&release, &out_existing).unwrap_err();
    assert!(err.contains("would both publish to"), "{err}");
    assert_eq!(fs::read_to_string(&shared).unwrap(), "PREVIOUS\n");

    // Case B: two outputs linked to a not-yet-created common target.
    let out_dangling = tmp.path().join("out-dangling");
    fs::create_dir_all(out_dangling.join("sub")).unwrap();
    symlink(
        "sub/future.ndjson",
        out_dangling.join("sct2_Concept_Snapshot_INT_20190731.ndjson"),
    )
    .unwrap();
    symlink(
        "sub/../sub/FUTURE.ndjson",
        out_dangling.join("sct2_Concept_Snapshot_US1000124_20190731.ndjson"),
    )
    .unwrap();
    let err = export(&release, &out_dangling).unwrap_err();
    assert!(err.contains("would both publish to"), "{err}");
    assert!(!out_dangling.join("sub/future.ndjson").exists());

    // Case C: destination symlink cycle is reported before writing.
    let out_cycle = tmp.path().join("out-cycle");
    fs::create_dir_all(&out_cycle).unwrap();
    symlink(
        "sct2_Concept_Snapshot_INT_20190731.ndjson",
        out_cycle.join("sct2_Concept_Snapshot_INT_20190731.ndjson"),
    )
    .unwrap();
    let err = export(&release, &out_cycle).unwrap_err();
    assert!(err.contains("too many symbolic links"), "{err}");
}

fn run(args: &[&str]) -> Result<String, Box<dyn std::error::Error>> {
    let args: Vec<String> = args.iter().map(|s| s.to_string()).collect();
    snomed_cli::run(&args)
}

#[test]
fn fake_writes_a_release_every_other_command_accepts() {
    // spec/15 rule 3, end to end through the command line.
    let tmp = TempDir::new("fake-release");
    let dir = tmp.path().join("release");
    let dir = dir.to_str().unwrap();
    let out = run(&["fake", dir, "--concepts", "300", "--seed", "9"]).unwrap();
    assert!(
        out.starts_with(&format!("wrote 6 file(s) to {dir}\n")),
        "{out}"
    );
    assert!(out.contains("  concepts:               329\n"), "{out}");

    let load = run(&["load", dir]).unwrap();
    assert!(load.contains("loaded 6 file(s), skipped 0"), "{load}");
    assert!(load.contains("concepts: 329 (329 active)"), "{load}");
    let validate = run(&["validate", dir]).unwrap();
    assert!(
        validate.contains("no issues found (329 concepts checked)"),
        "{validate}"
    );
    let classify = run(&["classify", dir]).unwrap();
    assert!(
        classify.contains("OWL axioms: 328 parsed, 0 failed to parse"),
        "{classify}"
    );
    assert!(!classify.contains("not modeled"), "{classify}");
    let ecl = run(&["ecl", dir, "<< 138875005"]).unwrap();
    assert!(ecl.starts_with("329 match(es)"), "{ecl}");
    let lookup = run(&["lookup", dir, "116680003"]).unwrap();
    assert!(lookup.contains("FSN: Is a (attribute)"), "{lookup}");

    // spec/15 rule 7: a second run into the same directory fails and
    // names the file it refused to replace.
    let again = run(&["fake", dir]).unwrap_err().to_string();
    assert!(
        again.contains("der2_Refset_SimpleSnapshot_INT_20250801.txt"),
        "{again}"
    );
}

#[test]
fn fake_with_several_releases_writes_all_three_views() {
    let tmp = TempDir::new("fake-releases");
    let dir = tmp.path().to_str().unwrap();
    let out = run(&["fake", dir, "--concepts", "300", "--releases", "3"]).unwrap();
    assert!(out.starts_with("wrote 18 file(s)"), "{out}");
    for view in ["Full", "Snapshot", "Delta"] {
        assert!(tmp.path().join(view).is_dir(), "{view}");
    }
    // A repeated flag is accepted.
    let validated = run(&["validate", dir, "--full", "--full"]).unwrap();
    assert!(validated.contains("no issues found"), "{validated}");
    let none = run(&["fake", dir, "--releases", "0"]).unwrap_err();
    assert!(none.to_string().contains("releases"), "{none}");
}

#[test]
fn fake_options_reach_the_generator_and_bad_ones_fail() {
    let tmp = TempDir::new("fake-options");
    let dir = tmp.path().join("release");
    let dir = dir.to_str().unwrap();
    let out = run(&[
        "fake",
        dir,
        "--seed",
        "3",
        "--concepts",
        "20",
        "--top-level",
        "2",
        "--attribute-types",
        "0",
        "--refsets",
        "1",
        "--attribute-percent",
        "100",
        "--defined-percent",
        "100",
        "--first-item",
        "7000",
        "--effective-time",
        "20240131",
    ])
    .unwrap();
    // 1 root + 14 metadata + 2 + 20 + 0 + 1; no attribute types means no
    // attributes, so no inferred relationship but IS-A.
    assert!(out.contains("  concepts:               38\n"), "{out}");
    assert!(out.contains("(37 IS-A)"), "{out}");
    assert!(Path::new(dir)
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20240131.txt")
        .is_file());

    let percent = run(&["fake", dir, "--defined-percent", "101"]).unwrap_err();
    assert!(
        percent.to_string().contains("`defined_percent` is 101"),
        "{percent}"
    );
    let date = run(&["fake", dir, "--effective-time", "20241301"]).unwrap_err();
    assert!(
        date.to_string().contains("invalid value '20241301'"),
        "{date}"
    );
}

/// Every file under `dir`, by its path inside it.
fn contents(dir: &Path) -> std::io::Result<BTreeMap<PathBuf, Vec<u8>>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in fs::read_dir(next)? {
            let path = entry?.path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let bytes = fs::read(&path)?;
                files.insert(path.strip_prefix(dir).unwrap_or(&path).into(), bytes);
            }
        }
    }
    Ok(files)
}

#[test]
fn fake_without_a_seed_is_new_each_time_and_can_be_repeated() {
    // spec/15 rule 10.
    let tmp = TempDir::new("fake-random-seed");
    let fake = |name: &str, seed: Option<&str>| {
        let dir = tmp.path().join(name);
        let mut args = vec!["fake", dir.to_str().unwrap(), "--concepts", "100"];
        args.extend(["--releases", "2"]);
        args.extend(seed.into_iter().flat_map(|seed| ["--seed", seed]));
        (run(&args).unwrap(), contents(&dir).unwrap())
    };
    let seed_of = |out: &str| {
        let line = out.lines().find_map(|line| line.strip_prefix("  seed:"));
        line.unwrap().trim().to_string()
    };

    let (first_out, first) = fake("first", None);
    let (second_out, second) = fake("second", None);
    let seed = seed_of(&first_out);
    assert_ne!(seed, seed_of(&second_out));
    assert_ne!(first, second);
    let hint = format!("to write this release again: the same options and --seed {seed}\n");
    assert!(first_out.ends_with(&hint), "{first_out}");

    let (again_out, again) = fake("again", Some(&seed));
    assert_eq!(first.len(), 18);
    assert!(first == again, "seed {seed} did not repeat the release");
    assert_eq!(seed_of(&again_out), seed);
    assert!(!again_out.contains("to write this release again"));
}

#[test]
fn fake_is_byte_identical_across_processes() {
    // spec/15 rule 1 and spec/09 rule 6: two separate processes, same
    // options, same bytes.
    let tmp = TempDir::new("fake-processes");
    let binary = env!("CARGO_BIN_EXE_snomed");
    let mut contents = Vec::new();
    for name in ["a", "b"] {
        let dir = tmp.path().join(name);
        let status = Command::new(binary)
            .args(["fake", dir.to_str().unwrap(), "--concepts", "200"])
            .args(["--seed", "4"])
            .output()
            .unwrap();
        assert!(status.status.success());
        let mut files = Vec::new();
        for file in [
            "Terminology/sct2_Concept_Snapshot_INT_20250801.txt",
            "Terminology/sct2_Description_Snapshot-en_INT_20250801.txt",
            "Terminology/sct2_Relationship_Snapshot_INT_20250801.txt",
            "Terminology/sct2_sRefset_OWLExpressionSnapshot_INT_20250801.txt",
            "Refset/Language/der2_cRefset_LanguageSnapshot-en_INT_20250801.txt",
            "Refset/Content/der2_Refset_SimpleSnapshot_INT_20250801.txt",
        ] {
            files.push(fs::read(dir.join("Snapshot").join(file)).unwrap());
        }
        contents.push(files);
    }
    assert_eq!(contents[0], contents[1]);
}

/// A release whose Snapshot and Full views hold different content, so that
/// each command shows which one it read.
fn write_two_views(root: &Path) {
    let concept = |id: &str| format!("{id}\t20190731\t1\t900000000000207008\t900000000000074008\n");
    let header = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n";
    let owl =
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n";
    let axiom = |parent: &str| {
        format!(
            "80000000-0000-4000-8000-000000000601\t20190731\t1\t900000000000207008\t\
             733073007\t22298006\tSubClassOf(:22298006 :{parent})\n"
        )
    };
    for (view, concepts, parent) in [
        ("Snapshot", vec!["138875005"], "64572001"),
        ("Full", vec!["138875005", "404684003"], "404684003"),
    ] {
        let rows: String = concepts.into_iter().map(concept).collect();
        // What the axiom row names, inactive so that it brings no finding.
        let named = "22298006\t20190731\t0\t900000000000207008\t900000000000074008\n";
        write(
            root,
            &format!("{view}/sct2_Concept_{view}_INT_20190731.txt"),
            &format!("{header}{rows}{named}"),
        );
        write(
            root,
            &format!("{view}/der2_sRefset_OWLExpression{view}_INT_20190731.txt"),
            &format!("{owl}{}", axiom(parent)),
        );
    }
}

#[test]
fn the_full_flag_selects_the_full_view_for_validate_classify_and_nnf(
) -> Result<(), Box<dyn std::error::Error>> {
    let tmp = TempDir::new("full-flag");
    write_two_views(tmp.path());
    let dir = tmp.path().to_str().unwrap();

    // `validate` finds the lone concept rootless unless it is the root.
    assert_eq!(
        run(&["validate", dir])?,
        "no issues found (2 concepts checked)\n"
    );
    let error = run(&["validate", dir, "--full"]).unwrap_err().to_string();
    assert_eq!(error, "validation failed");
    let report = snomed_cli::run(&["validate".into(), dir.into(), "--full".into()])
        .unwrap_err()
        .downcast::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert!(report.ends_with("    404684003\n"), "{report}");

    for command in ["classify", "nnf"] {
        let snapshot = run(&[command, dir, "22298006"])?;
        assert!(snapshot.contains("64572001"), "{command}: {snapshot}");
        assert!(!snapshot.contains("404684003"), "{command}: {snapshot}");
        let full = run(&[command, dir, "22298006", "--full"])?;
        assert!(full.contains("404684003"), "{command}: {full}");
        assert!(!full.contains("64572001"), "{command}: {full}");
    }
    Ok(())
}

/// Every list in a `validate` report names each id it counts, so each kind of
/// finding here has two.
#[test]
fn validate_reports_every_id_under_its_own_finding() {
    let tmp = TempDir::new("validate-lists");
    let sct = |item: u64, kind| SctId::compose(item, kind, None).unwrap().to_string();
    let concept = |item: u64| sct(item, ComponentType::Concept);
    let description = |item: u64| sct(item, ComponentType::Description);
    let relationship = |item: u64| sct(item, ComponentType::Relationship);
    let root = "138875005".to_string();
    let module = "900000000000207008";

    // Two of each: cyclic, parentless, retired, and orphaned by retirement.
    let cycle = [concept(7101), concept(7102)];
    let rootless = [concept(7103), concept(7104)];
    let retired = [concept(7105), concept(7106)];
    let orphaned = [concept(7107), concept(7108)];
    let mut concepts = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n".to_string();
    let active = [&cycle, &rootless, &orphaned].into_iter().flatten();
    for (id, flag) in active
        .chain([&root])
        .map(|id| (id, 1_u8))
        .chain(retired.iter().map(|id| (id, 0_u8)))
        // What the last two dependencies name.
        .chain([(&module.to_string(), 0_u8)])
    {
        concepts += &format!("{id}\t20190731\t{flag}\t{module}\t900000000000074008\n");
    }
    write(
        tmp.path(),
        "sct2_Concept_Snapshot_INT_20190731.txt",
        &concepts,
    );

    let descriptions = [description(7201), description(7202)];
    let mut text = "id\teffectiveTime\tactive\tmoduleId\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId\n".to_string();
    for (item, id) in (7901_u64..).zip(&descriptions) {
        let absent = concept(item);
        text += &format!("{id}\t20190731\t1\t{module}\t{absent}\ten\t900000000000013009\tOrphan\t900000000000448009\n");
    }
    write(
        tmp.path(),
        "sct2_Description_Snapshot-en_INT_20190731.txt",
        &text,
    );

    let sources = [relationship(7301), relationship(7302)];
    let destinations = [relationship(7303), relationship(7304)];
    let is_a = "116680003";
    let other = "116676008";
    let mut rows = vec![
        (&cycle[0], cycle[1].clone(), is_a),
        (&cycle[1], cycle[0].clone(), is_a),
        (&orphaned[0], retired[0].clone(), is_a),
        (&orphaned[1], retired[1].clone(), is_a),
        (&root, concept(7903), other),
        (&root, concept(7904), other),
    ]
    .into_iter()
    .zip(
        (7401..7405)
            .map(relationship)
            .chain(destinations.iter().cloned()),
    )
    .map(|((source, destination, kind), id)| (id, source.clone(), destination, kind))
    .collect::<Vec<_>>();
    for (item, id) in (7905_u64..).zip(&sources) {
        rows.push((id.clone(), concept(item), root.clone(), other));
    }
    let mut text = "id\teffectiveTime\tactive\tmoduleId\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n".to_string();
    for (id, source, destination, kind) in rows {
        text += &format!("{id}\t20190731\t1\t{module}\t{source}\t{destination}\t0\t{kind}\t900000000000011006\t900000000000451002\n");
    }
    write(
        tmp.path(),
        "sct2_Relationship_Snapshot_INT_20190731.txt",
        &text,
    );

    let conflicting = [
        "80000000-0000-4000-8000-000000000701",
        "80000000-0000-4000-8000-000000000702",
    ];
    let unsatisfied = [
        "80000000-0000-4000-8000-000000000703",
        "80000000-0000-4000-8000-000000000704",
    ];
    let unverified = [
        "80000000-0000-4000-8000-000000000705",
        "80000000-0000-4000-8000-000000000706",
    ];
    let header = "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId";
    let mut simple = format!("{header}\n");
    let mut maps = format!("{header}\tmapTarget\n");
    for id in conflicting {
        let fields = format!("{module}\t900000000000534007\t{root}");
        simple += &format!("{id}\t20190731\t1\t{fields}\n");
        maps += &format!("{id}\t20190731\t1\t{fields}\tX\n");
    }
    write(
        tmp.path(),
        "der2_Refset_SimpleSnapshot_INT_20190731.txt",
        &simple,
    );
    write(
        tmp.path(),
        "der2_sRefset_SimpleMapSnapshot_INT_20190731.txt",
        &maps,
    );
    // The model component module is not loaded; the core module is, at a
    // version nobody declares.
    let mut dependencies = format!("{header}\tsourceEffectiveTime\ttargetEffectiveTime\n");
    let targets = ["900000000000012004", "900000000000012004", module, module];
    for (id, target) in unsatisfied.iter().chain(&unverified).zip(targets) {
        dependencies += &format!(
            "{id}\t20190731\t1\t{module}\t900000000000534007\t{target}\t20190731\t20200131\n"
        );
    }
    write(
        tmp.path(),
        "der2_ssRefset_ModuleDependencySnapshot_INT_20190731.txt",
        &dependencies,
    );

    let orphan_notes = [
        "80000000-0000-4000-8000-000000000707",
        "80000000-0000-4000-8000-000000000708",
    ];
    let mut notes = format!("{header}\treferencedMemberId\tlanguageDialectCode\ttypeId\tvalue\n");
    for id in orphan_notes {
        notes += &format!(
            "{id}\t20190731\t1\t{module}\t900000000000534007\t{root}\t80000000-0000-4000-8000-000000000799\t\t{root}\tnote\n"
        );
    }
    write(
        tmp.path(),
        "der2_sscsRefset_MemberAnnotationStringValueSnapshot_INT_20190731.txt",
        &notes,
    );

    let report = snomed_cli::run(&["validate".into(), tmp.path().to_str().unwrap().into()])
        .unwrap_err()
        .downcast::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;

    let list = |label: &str, ids: &[String]| {
        let mut ids = ids.to_vec();
        ids.sort_by_key(|id| id.parse::<u64>().map_err(|_| id.clone()));
        let lines: String = ids.iter().map(|id| format!("    {id}\n")).collect();
        format!("  {label} ({}):\n{lines}", ids.len())
    };
    let uuids = |label: &str, ids: [&str; 2]| list(label, &ids.map(str::to_string));
    let expected = [
        "22 issue(s) found:\n".to_string(),
        list("dangling description concept references", &descriptions),
        list("dangling relationship source references", &sources),
        list("dangling relationship destination references", &destinations),
        list("concepts on a cyclic IS-A path", &cycle),
        list("active concepts with no IS-A parent (spec/07 rule 2)", &rootless),
        list(
            "active concepts with only inactive IS-A parents (spec/07 rule 2)",
            &orphaned,
        ),
        uuids("refset members naming a missing component", unsatisfied),
        uuids("member annotations naming a missing member", orphan_notes),
        uuids("UUIDs used by multiple refset member types", conflicting),
        uuids(
            "module dependencies whose target module is not loaded at the required version (spec/08 rule 5)",
            unsatisfied,
        ),
        uuids(
            "module dependencies whose target module version is not verified (spec/08 rule 5)",
            unverified,
        ),
    ]
    .concat();
    assert_eq!(report, expected);
}

fn answer(args: &[&str]) -> Result<String, String> {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    snomed_cli::run(&args).map_err(|e| e.to_string())
}

/// A release with one simple map member and one alternate identifier.
#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn write_map_release(root: &Path) -> String {
    write_synthetic_release(root);
    write(
        root,
        "Snapshot/Refset/Map/der2_sRefset_SimpleMapSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmapTarget\n\
         80000000-0000-4000-8000-000000000061\t20190731\t1\t900000000000207008\t447562003\t64572001\tI21.9\n",
    );
    let scheme = SctId::compose(2001, ComponentType::Concept, None).unwrap();
    write(
        root,
        "Snapshot/Terminology/sct2_Identifier_Snapshot_INT_20190731.txt",
        &format!(
            "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId\n\
             CODE-1\t20190731\t1\t900000000000207008\t{scheme}\t64572001\n"
        ),
    );
    scheme.to_string()
}

#[test]
fn ecl_prints_the_rows_of_a_field_selection_that_is_not_a_set_of_concepts() {
    // spec/16 rule 8.
    let tmp = TempDir::new("ecl-fields");
    write_map_release(tmp.path());
    let dir = tmp.path().to_str().unwrap();

    let out = answer(&["ecl", dir, "^ [mapTarget] 447562003"]);
    assert_eq!(out, Ok("1 row(s)\nmapTarget=I21.9\n".to_string()));
    // Columns come out in the order they were selected.
    let out = answer(&["ecl", dir, "^ [mapTarget, referencedComponentId] 447562003"]);
    assert_eq!(
        out,
        Ok("1 row(s)\nmapTarget=I21.9\treferencedComponentId=64572001\n".to_string())
    );
    let out = answer(&["ecl", dir, "^ [*] 447562003"]);
    assert_eq!(
        out,
        Ok("1 row(s)\nmapTarget=I21.9\treferencedComponentId=64572001\n".to_string())
    );
    // One concept-valued column is a set of concepts, printed like any other.
    let out = answer(&["ecl", dir, "^ [referencedComponentId] 447562003"]);
    assert_eq!(
        out,
        Ok("1 match(es)\n64572001  Disease (disorder)\n".to_string())
    );
    let err = answer(&["ecl", dir, "^ [mapTaget] 447562003"]);
    assert!(err.is_err_and(|e| e.contains("mapTaget")));
}

#[test]
fn ecl_resolves_alternate_identifiers_with_the_alias_option() {
    // spec/16 rule 9.
    let tmp = TempDir::new("ecl-alias");
    let scheme = write_map_release(tmp.path());
    let dir = tmp.path().to_str().unwrap();
    let alias = format!("loinc={scheme}");

    let out = answer(&["ecl", dir, "LOINC#CODE-1", "--alias", &alias]);
    assert_eq!(
        out,
        Ok("1 match(es)\n64572001  Disease (disorder)\n".to_string())
    );
    assert!(answer(&["ecl", dir, "LOINC#CODE-1"]).is_err());
    for bad in ["loinc", "=64572001", "loinc=abc"] {
        let err = answer(&["ecl", dir, "*", "--alias", bad]);
        assert!(err.is_err_and(|e| e.contains("--alias") && e.contains(bad)));
    }
}

#[test]
fn classify_and_nnf_fail_for_a_concept_the_release_does_not_have() {
    // spec/16 rule 3.
    let tmp = TempDir::new("absent-concept");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/OWL/der2_sRefset_OWLExpressionSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\towlExpression\n\
         80000000-0000-4000-8000-000000000071\t20190731\t1\t900000000000207008\t733073007\t64572001\tSubClassOf(:64572001 :404684003)\n\
         80000000-0000-4000-8000-000000000072\t20190731\t1\t900000000000207008\t733073007\t22298006\tSubClassOf(:22298006 :64572001)\n",
    );
    let dir = tmp.path().to_str().unwrap();

    for command in ["classify", "nnf"] {
        let err = answer(&[command, dir, "73211009"]);
        assert_eq!(
            err,
            Err("73211009: not in the release".to_string()),
            "{command}"
        );
        // Named by an axiom only, and loaded but named by none: both answer.
        assert!(answer(&[command, dir, "22298006"]).is_ok(), "{command}");
        assert!(answer(&[command, dir, "138875005"]).is_ok(), "{command}");
    }
}

#[test]
fn validate_lists_a_release_file_it_could_not_read_because_of_its_name() {
    // spec/16 rule 4.
    let tmp = TempDir::new("validate-misnamed");
    write_synthetic_release(tmp.path());
    for name in [
        "sct2_Description_Snapshot-fr_INT_20190731.TXT",
        "sct2_Concept_Snapshot_INT_20250832.txt",
    ] {
        write(tmp.path(), name, "not read");
    }
    write(tmp.path(), "notes.txt", "not a release file");
    let out = answer(&["validate", tmp.path().to_str().unwrap()]);
    let report = out.unwrap_or_else(|e| e);
    assert!(
        report.contains("2 release file(s) not checked:"),
        "{report}"
    );
    assert!(report.contains("-fr_INT_20190731.TXT"), "{report}");
    assert!(report.contains("20250832.txt"), "{report}");
    assert!(!report.contains("notes.txt"), "{report}");
}

#[test]
fn validate_reports_two_different_rows_for_one_version() {
    // spec/09 rule 5.
    let tmp = TempDir::new("validate-contradiction");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Concept_Snapshot_XX_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         64572001\t20190731\t0\t900000000000207008\t900000000000074008\n",
    );
    let args = [
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ];
    let err = snomed_cli::run(&args).unwrap_err();
    let report = &err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert!(
        report.contains("components with contradictory rows"),
        "{report}"
    );
    assert!(report.contains("64572001"), "{report}");
}

#[test]
fn validate_names_contradictory_members_and_identifiers() {
    // spec/09 rule 5.
    let tmp = TempDir::new("validate-contradiction-other");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/Map/der2_sRefset_SimpleMapSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmapTarget\n\
         80000000-0000-4000-8000-000000000081\t20190731\t1\t900000000000207008\t447562003\t64572001\tI21.9\n\
         80000000-0000-4000-8000-000000000081\t20190731\t1\t900000000000207008\t447562003\t64572001\tJ45.9\n",
    );
    write(
        tmp.path(),
        "Snapshot/Terminology/sct2_Identifier_Snapshot_INT_20190731.txt",
        "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId\n\
         CODE-1\t20190731\t1\t900000000000207008\t404684003\t64572001\n\
         CODE-1\t20190731\t1\t900000000000207008\t404684003\t138875005\n",
    );
    let args = [
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ];
    let err = snomed_cli::run(&args).unwrap_err();
    let report = &err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert!(
        report.contains("80000000-0000-4000-8000-000000000081"),
        "{report}"
    );
    assert!(report.contains("404684003#CODE-1"), "{report}");
}

#[test]
fn validate_reports_a_refset_member_that_points_at_nothing() {
    // spec/08 rule 6.
    let tmp = TempDir::new("validate-dangling-member");
    write_synthetic_release(tmp.path());
    write(
        tmp.path(),
        "Snapshot/Refset/Map/der2_sRefset_SimpleMapSnapshot_INT_20190731.txt",
        "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tmapTarget\n\
         80000000-0000-4000-8000-000000000091\t20190731\t1\t900000000000207008\t447562003\t22298006\tI21.9\n",
    );
    let args = [
        "validate".to_string(),
        tmp.path().to_str().unwrap().to_string(),
    ];
    let err = snomed_cli::run(&args).unwrap_err();
    let report = &err
        .downcast_ref::<snomed_cli::ValidationFailed>()
        .expect("findings are a ValidationFailed")
        .report;
    assert!(
        report.contains("refset members naming a missing component (1):"),
        "{report}"
    );
    assert!(
        report.contains("80000000-0000-4000-8000-000000000091"),
        "{report}"
    );
}

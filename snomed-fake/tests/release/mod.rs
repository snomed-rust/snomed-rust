//! A generated release meets every rule of spec/15 when written to disk
//! and read back through `snomed-store`.

use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use snomed_classify::{classify, necessary_normal_form};
use snomed_core::constants;
use snomed_core::time::EffectiveTime;
use snomed_fake::{generate, FakeError, FakeOptions, FakeRelease};
use snomed_owl::Axiom;
use snomed_rf2::release_type::ReleaseType;
use snomed_store::{HistoryStoreBuilder, SnapshotStore, SnapshotStoreBuilder};

struct TempDir(PathBuf);

impl TempDir {
    #[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
    fn new(label: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "snomed-fake-test-{label}-{}-{nanos}",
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

// spec/09 rule 4. Inactive components and the shared member columns
// survive, while typed member indexes expose only active rows.
fn check_snapshot(store: &SnapshotStore, release: &FakeRelease) {
    let validation = store.validate();
    assert!(validation.is_clean(), "{validation:?}");
    assert_eq!(store.concept_count(), release.concepts.len());
    for row in &release.concepts {
        assert_eq!(store.concept(row.id), Some(row));
    }
    for row in &release.descriptions {
        assert_eq!(store.description(row.id), Some(row));
    }
    for row in &release.relationships {
        assert_eq!(store.relationship(row.id), Some(row));
    }
    for core in release
        .owl_members
        .iter()
        .map(|row| &row.core)
        .chain(release.language_members.iter().map(|row| &row.core))
        .chain(release.simple_members.iter().map(|row| &row.core))
    {
        assert_eq!(
            store.member_rows(core.refset_id, core.referenced_component_id),
            std::slice::from_ref(core)
        );
    }
    for row in &release.language_members {
        let core = &row.core;
        assert_eq!(
            store.acceptability(core.refset_id, core.referenced_component_id),
            core.active.then_some(row.acceptability_id)
        );
    }
    for row in &release.simple_members {
        let core = &row.core;
        assert_eq!(
            store.is_member(core.refset_id, core.referenced_component_id),
            core.active
        );
    }
    for row in &release.owl_members {
        let core = &row.core;
        let members = store.owl_expression_members(core.refset_id, core.referenced_component_id);
        if core.active {
            assert_eq!(members, std::slice::from_ref(row));
        } else {
            assert!(members.is_empty());
        }
    }
}

#[test]
fn applying_delta_to_the_previous_snapshot_reconstructs_all_six_files() {
    // spec/15 rule 9 and spec/09 rules 2-3. Also replay the Delta and
    // reverse arrival order, so stale rows cannot resurrect retired members.
    let previous = TempDir::new("previous");
    let current = TempDir::new("delta");
    let mut history = options(71, 1500);
    history.releases = 3;
    let base = generate(&history).unwrap();
    base.write_snapshot(previous.path()).unwrap();
    history.releases = 4;
    let latest = generate(&history).unwrap();
    latest
        .write_view(current.path(), ReleaseType::Delta)
        .unwrap();
    assert!(
        base.concepts.iter().filter(|c| c.active).count()
            > latest.concepts.iter().filter(|c| c.active).count()
    );

    let snapshot = (previous.path(), ReleaseType::Snapshot);
    let delta = (current.path(), ReleaseType::Delta);
    for views in [
        &[snapshot, delta][..],
        &[delta, snapshot],
        &[snapshot, delta, delta],
    ] {
        let mut builder = SnapshotStoreBuilder::new();
        for &(path, view) in views {
            let report = builder.load_release_dir(path, view).unwrap();
            assert!(report.skipped.is_empty(), "{:?}", report.skipped);
            assert_eq!(report.loaded.len(), 6);
        }
        check_snapshot(&builder.build(), &latest);
    }
}

#[test]
fn history_loads_into_a_history_store_and_matches_snapshot_and_delta() {
    // spec/15 rule 9.
    let tmp = TempDir::new("history");
    let mut history = options(71, 1500);
    history.releases = 4;
    let release = generate(&history).unwrap();
    assert_eq!(release.effective_time.as_u32(), 20_280_801);
    for view in [ReleaseType::Full, ReleaseType::Snapshot, ReleaseType::Delta] {
        assert_eq!(release.write_view(tmp.path(), view).unwrap().len(), 6);
    }
    assert!(!release.superseded.concepts.is_empty());
    // Only defined concepts that share a normal form must stay active.
    assert!(release
        .superseded
        .concepts
        .iter()
        .any(|c| c.definition_status_id == constants::DEFINED));
    assert!(!release.superseded.descriptions.is_empty());
    assert!(!release.superseded.relationships.is_empty());
    assert!(!release.superseded.owl_members.is_empty());
    assert!(!release.superseded.simple_members.is_empty());

    let load = |view| {
        let mut builder = SnapshotStoreBuilder::new();
        let report = builder.load_release_dir(tmp.path(), view).unwrap();
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        builder.build()
    };
    let snapshot = load(ReleaseType::Snapshot);
    let full = load(ReleaseType::Full);
    for store in [&snapshot, &full] {
        check_snapshot(store, &release);
    }
    assert_eq!(
        snapshot.active_concepts().count(),
        release.concepts.iter().filter(|c| c.active).count()
    );

    let mut builder = HistoryStoreBuilder::new();
    let report = builder.load_release_dir(tmp.path()).unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    let store = builder.build();
    let first = EffectiveTime::new_unchecked(20_250_801);
    for old in &release.superseded.concepts {
        assert!(old.active);
        assert_eq!(store.concept_at(old.id, first), Some(old));
        assert_eq!(store.concept_history(old.id).len(), 2);
    }

    // The Delta is the rows of the latest version and nothing else.
    let delta = release.files_of(ReleaseType::Delta);
    let changed = release
        .concepts
        .iter()
        .filter(|c| c.effective_time == release.effective_time)
        .count();
    assert!(changed > 0);
    assert_eq!(delta[0].contents.lines().count(), changed + 1);

    // spec/15 rule 4 holds for the active axioms of the latest version.
    let active: Vec<Axiom> = release
        .owl_members
        .iter()
        .zip(&release.axioms)
        .filter(|(member, _)| member.core.active)
        .map(|(_, axiom)| axiom.clone())
        .collect();
    let forms = necessary_normal_form(&active).forms;
    let expected: usize = forms
        .values()
        .try_fold(0usize, |total, f| {
            total
                .checked_add(f.is_a.len())?
                .checked_add(f.attributes.len())
        })
        .unwrap();
    let relationships: Vec<_> = release.relationships.iter().filter(|r| r.active).collect();
    assert_eq!(relationships.len(), expected);
    for r in relationships {
        let form = &forms[&r.source_id];
        assert!(if r.type_id == constants::IS_A {
            form.is_a.contains(&r.destination_id)
        } else {
            form.attributes.iter().any(|a| {
                (a.group, a.type_id, a.destination_id)
                    == (r.relationship_group, r.type_id, r.destination_id)
            })
        });
    }
}

#[test]
fn more_versions_leave_the_first_one_alone() {
    // spec/15 rule 9.
    let one = release(81, 600);
    let mut more = options(81, 600);
    more.releases = 3;
    let more = generate(&more).unwrap();
    let first: Vec<_> = more
        .concepts
        .iter()
        .map(|c| {
            more.superseded
                .concepts
                .iter()
                .find(|old| old.id == c.id)
                .unwrap_or(c)
        })
        .collect();
    assert_eq!(first, one.concepts.iter().collect::<Vec<_>>());
}

/// spec/15 rules 4 and 9: the active relationship rows are the necessary
/// normal form of the active OWL axioms.
#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn assert_latest_is_normal_form(release: &FakeRelease, context: &str) {
    let axioms: Vec<Axiom> = release
        .owl_members
        .iter()
        .filter(|m| m.core.active)
        .map(|m| snomed_owl::parse(&m.owl_expression).unwrap())
        .collect();
    let mut expected = BTreeSet::new();
    for (&source, form) in &necessary_normal_form(&axioms).forms {
        expected.extend(form.is_a.iter().map(|&p| (source, 0, constants::IS_A, p)));
        expected.extend(
            form.attributes
                .iter()
                .map(|a| (source, a.group, a.type_id, a.destination_id)),
        );
    }
    let actual: BTreeSet<_> = release
        .relationships
        .iter()
        .filter(|r| r.active)
        .map(|r| {
            (
                r.source_id,
                r.relationship_group,
                r.type_id,
                r.destination_id,
            )
        })
        .collect();
    assert_eq!(actual, expected, "{context}");
}

#[test]
fn the_latest_version_stays_the_normal_form_of_its_axioms() {
    // spec/15 rules 4 and 9. One hierarchy and one attribute type, with every
    // concept defined, make equivalent concepts common; ten versions make it
    // likely that one of them is drawn to leave.
    for seed in 0..200 {
        let mut options = options(seed, 8);
        options.releases = 10;
        options.top_level = 1;
        options.attribute_types = 1;
        options.attribute_percent = 100;
        options.defined_percent = 100;
        let release = generate(&options).unwrap();
        assert_latest_is_normal_form(&release, &format!("seed {seed}"));
    }
}

#[test]
fn a_concept_equivalent_to_a_primitive_one_stays_active() {
    // spec/15 rule 9: here a fully defined concept, which nothing refers to,
    // is equivalent to its primitive parent, whose form rests on it.
    let mut options = options(1_075_680, 41);
    options.releases = 10;
    options.top_level = 1;
    options.attribute_types = 2;
    options.attribute_percent = 80;
    options.defined_percent = 32;
    let release = generate(&options).unwrap();
    assert_latest_is_normal_form(&release, "seed 1075680");
}

#[test]
fn version_options_out_of_range_are_typed_errors() {
    // spec/15 rule 6.
    let with = |releases, date| {
        let mut o = options(1, 1);
        o.releases = releases;
        o.effective_time = EffectiveTime::new_unchecked(date);
        generate(&o)
    };
    assert!(matches!(with(0, 20_250_801), Err(FakeError::NoReleases)));
    assert!(matches!(
        with(101, 20_250_801),
        Err(FakeError::TooLarge { .. })
    ));
    assert!(matches!(
        with(2, 99_990_101),
        Err(FakeError::DateOutOfRange)
    ));
    let leap = with(2, 20_240_229).unwrap();
    assert_eq!(leap.effective_time.as_u32(), 20_250_228);
    let february = with(2, 20_240_228).unwrap();
    assert_eq!(february.effective_time.as_u32(), 20_250_228);
}

fn options(seed: u64, concepts: u64) -> FakeOptions {
    FakeOptions {
        seed,
        concepts,
        ..FakeOptions::default()
    }
}

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn release(seed: u64, concepts: u64) -> FakeRelease {
    generate(&options(seed, concepts)).unwrap()
}

/// spec/15 rule 1: the same options give the same bytes on every platform and
/// in every later version. `golden.txt` is one small release with history. If
/// this fails on purpose, say so in CHANGELOG.md and replace the file with the
/// one the message names.
#[test]
fn a_release_is_the_recorded_one() {
    let mut options = options(4, 24);
    options.refsets = 1;
    options.attribute_types = 2;
    options.top_level = 2;
    options.releases = 4;
    let tmp = TempDir::new("golden");
    let mut written = String::new();
    for path in generate(&options)
        .unwrap()
        .write_view(tmp.path(), ReleaseType::Full)
        .unwrap()
    {
        let name = path.file_name().unwrap().to_str().unwrap();
        let contents = fs::read_to_string(&path).unwrap();
        written.push_str(&format!("== {name}\n{}", contents.replace("\r\n", "\n")));
    }
    if written != include_str!("golden.txt") {
        let actual = Path::new(env!("CARGO_TARGET_TMPDIR")).join("golden.txt");
        fs::write(&actual, &written).unwrap();
        panic!("the release differs from golden.txt: {}", actual.display());
    }
}

#[test]
fn same_options_same_bytes_and_a_new_seed_changes_them() {
    // spec/15 rule 1.
    let a = release(11, 300).files();
    let b = release(11, 300).files();
    let c = release(12, 300).files();
    assert_eq!(a, b);
    assert_ne!(a, c);
    let paths: Vec<&str> = a.iter().map(|f| f.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "Snapshot/Terminology/sct2_Concept_Snapshot_INT_20250801.txt",
            "Snapshot/Terminology/sct2_Description_Snapshot-en_INT_20250801.txt",
            "Snapshot/Terminology/sct2_Relationship_Snapshot_INT_20250801.txt",
            "Snapshot/Terminology/sct2_sRefset_OWLExpressionSnapshot_INT_20250801.txt",
            "Snapshot/Refset/Language/der2_cRefset_LanguageSnapshot-en_INT_20250801.txt",
            "Snapshot/Refset/Content/der2_Refset_SimpleSnapshot_INT_20250801.txt",
        ]
    );
    assert!(a.iter().all(|f| f.contents.ends_with("\r\n")));
}

#[test]
fn written_release_loads_and_validates_clean() {
    // spec/15 rule 3.
    let tmp = TempDir::new("load");
    let release = release(21, 2000);
    let written = release.write_snapshot(tmp.path()).unwrap();
    assert_eq!(written.len(), 6);

    let mut builder = SnapshotStoreBuilder::new();
    let report = builder
        .load_release_dir(tmp.path(), ReleaseType::Snapshot)
        .unwrap();
    assert!(report.skipped.is_empty(), "{:?}", report.skipped);
    assert_eq!(report.loaded.len(), 6);
    let store = builder.build();
    assert_eq!(store.concept_count(), release.concepts.len());
    let validation = store.validate();
    assert!(validation.is_clean(), "{validation:?}");
    assert_eq!(
        store.all_owl_expression_members().count(),
        release.owl_members.len()
    );
    for concept in &release.concepts {
        assert!(store.fsn(concept.id).is_some(), "{}", concept.id);
    }
    assert!(store.subsumes(constants::ROOT_CONCEPT, release.concepts[30].id));
}

#[test]
fn inferred_relationships_are_the_necessary_normal_form_of_the_owl_refset() {
    // spec/15 rules 4 and 5: the refset text parses to the axioms, the
    // axioms are inside the classifier's profile, and the relationship
    // file is their necessary normal form.
    let mut options = options(31, 1500);
    options.defined_percent = 40;
    let release = generate(&options).unwrap();
    let parsed: Vec<Axiom> = release
        .owl_members
        .iter()
        .map(|m| snomed_owl::parse(&m.owl_expression).unwrap())
        .collect();
    assert_eq!(parsed, release.axioms);
    assert!(classify(&parsed).skipped.is_empty());

    let report = necessary_normal_form(&parsed);
    assert!(report.skipped.is_empty());
    let mut expected = Vec::new();
    for (&source, form) in &report.forms {
        for &parent in &form.is_a {
            expected.push((source, 0, constants::IS_A, parent));
        }
        for a in &form.attributes {
            expected.push((source, a.group, a.type_id, a.destination_id));
        }
    }
    expected.sort();
    let mut actual: Vec<_> = release
        .relationships
        .iter()
        .map(|r| {
            (
                r.source_id,
                r.relationship_group,
                r.type_id,
                r.destination_id,
            )
        })
        .collect();
    actual.sort();
    assert_eq!(actual, expected);
    assert!(release
        .relationships
        .iter()
        .any(|r| r.type_id != constants::IS_A));

    // Fully defined concepts are exactly the EquivalentClasses axioms.
    let defined: HashSet<_> = release
        .concepts
        .iter()
        .filter(|c| c.definition_status_id == constants::DEFINED)
        .map(|c| c.id)
        .collect();
    let equivalent: HashSet<_> = release
        .owl_members
        .iter()
        .filter(|m| m.owl_expression.starts_with("EquivalentClasses("))
        .map(|m| m.core.referenced_component_id)
        .collect();
    assert!(!defined.is_empty());
    assert_eq!(defined, equivalent);
}

#[test]
fn every_concept_has_one_fsn_and_one_preferred_synonym() {
    // spec/15 rule 8.
    let release = release(41, 800);
    let mut names: BTreeMap<_, Vec<_>> = BTreeMap::new();
    for d in &release.descriptions {
        names.entry(d.concept_id).or_default().push(d);
    }
    assert_eq!(names.len(), release.concepts.len());
    let mut fsns = HashSet::new();
    for (concept, descriptions) in names {
        let fsn: Vec<_> = descriptions
            .iter()
            .filter(|d| d.type_id == constants::FULLY_SPECIFIED_NAME)
            .collect();
        let synonyms: Vec<_> = descriptions
            .iter()
            .filter(|d| d.type_id == constants::SYNONYM)
            .collect();
        assert_eq!((fsn.len(), synonyms.len()), (1, 1), "{concept}");
        assert!(fsn[0].term.ends_with(')'), "{}", fsn[0].term);
        assert!(fsn[0].term.starts_with(&synonyms[0].term));
        assert!(
            fsns.insert(fsn[0].term.clone()),
            "duplicate {}",
            fsn[0].term
        );
    }
    let preferred: HashSet<_> = release
        .language_members
        .iter()
        .filter(|m| m.acceptability_id == constants::PREFERRED)
        .map(|m| m.core.referenced_component_id)
        .collect();
    assert_eq!(preferred.len(), release.descriptions.len());
    let member_ids: HashSet<_> = release
        .language_members
        .iter()
        .map(|m| m.core.id)
        .chain(release.simple_members.iter().map(|m| m.core.id))
        .chain(release.owl_members.iter().map(|m| m.core.id))
        .collect();
    let rows =
        release.language_members.len() + release.simple_members.len() + release.owl_members.len();
    assert_eq!(member_ids.len(), rows);
    assert!(!release.simple_members.is_empty());
}

#[test]
fn case_significance_metadata_is_reserved_across_versions() {
    let mut settings = options(9, 300);
    settings.releases = 3;
    let release = generate(&settings).unwrap();
    let concepts: HashSet<_> = release.concepts.iter().map(|c| c.id).collect();
    assert!(release
        .descriptions
        .iter()
        .any(|d| d.case_significance_id == constants::CASE_SENSITIVE));
    for row in release
        .descriptions
        .iter()
        .chain(&release.superseded.descriptions)
    {
        assert!(concepts.contains(&row.case_significance_id));
    }
    settings.first_item = constants::CASE_SENSITIVE.item_identifier();
    assert!(
        matches!(generate(&settings), Err(FakeError::ReservedId(id)) if id == constants::CASE_SENSITIVE)
    );
}

#[test]
fn oversized_membership_product_is_rejected_before_generation() {
    let mut settings = options(9, 25_000);
    settings.refsets = 1_000;
    assert!(matches!(
        generate(&settings),
        Err(FakeError::TooLarge {
            option: "membership trials",
            ..
        })
    ));
}

#[test]
fn generated_ids_start_at_first_item() {
    // spec/15 rule 2.
    let mut options = options(51, 10);
    options.first_item = 5_000;
    let release = generate(&options).unwrap();
    // The root and the 14 metadata concepts keep their real ids; the 24
    // generated ones (8 top-level, 10 below, 4 attribute types, 2 refsets)
    // start at first_item.
    let generated = release
        .concepts
        .iter()
        .filter(|c| c.id.item_identifier() >= 5_000 && c.id.item_identifier() < 5_024)
        .count();
    assert_eq!((release.concepts.len(), generated), (39, 24));
    assert!(release
        .descriptions
        .iter()
        .all(|d| d.id.item_identifier() >= 5_000));
    assert!(release
        .relationships
        .iter()
        .all(|r| r.id.item_identifier() >= 5_000));
}

#[test]
fn writing_never_overwrites_and_reports_the_path() {
    // spec/15 rule 7.
    let tmp = TempDir::new("overwrite");
    let release = release(61, 5);
    release.write_snapshot(tmp.path()).unwrap();
    let concept_file = tmp
        .path()
        .join("Snapshot/Terminology/sct2_Concept_Snapshot_INT_20250801.txt");
    let first = tmp
        .path()
        .join("Snapshot/Refset/Content/der2_Refset_SimpleSnapshot_INT_20250801.txt");
    let before = fs::read_to_string(&concept_file).unwrap();
    let error = release.write_snapshot(tmp.path()).unwrap_err();
    match &error {
        FakeError::Io { path, source } => {
            assert_eq!(path, &first);
            assert_eq!(source.kind(), io::ErrorKind::AlreadyExists);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read_to_string(&concept_file).unwrap(), before);

    // Another release beside the first is refused before anything is written.
    let mut later = options(62, 5);
    later.effective_time = EffectiveTime::new_unchecked(20270101);
    let later_release = generate(&later).unwrap();
    match later_release.write_snapshot(tmp.path()) {
        Err(FakeError::Io { path, source }) => {
            assert_eq!(path, first);
            assert_eq!(source.kind(), io::ErrorKind::AlreadyExists);
        }
        other => panic!("{other:?}"),
    }
    let files = fs::read_dir(concept_file.parent().unwrap()).unwrap();
    assert_eq!(files.count(), 4);

    // So is one that holds only a reference set file, but not other files.
    let refsets = tmp.path().join("refsets");
    let member_file = refsets.join("Snapshot/Refset/der2_Refset_SimpleSnapshot_INT_20250801.txt");
    fs::create_dir_all(member_file.parent().unwrap()).unwrap();
    fs::write(member_file.with_file_name("notes.txt"), "").unwrap();
    release.write_snapshot(&refsets).unwrap();
    fs::remove_dir_all(refsets.join("Snapshot/Terminology")).unwrap();
    let refused = later_release.write_snapshot(&refsets);
    assert!(matches!(refused, Err(FakeError::Io { .. })), "{refused:?}");

    // A directory that cannot be created is an error too.
    let blocked = tmp.path().join("blocked");
    fs::create_dir(&blocked).unwrap();
    fs::write(blocked.join("Snapshot"), "").unwrap();
    assert!(matches!(
        release.write_snapshot(&blocked),
        Err(FakeError::Io { .. })
    ));

    let blocker = tmp.path().join("file");
    fs::write(&blocker, "").unwrap();
    assert!(matches!(
        release.write_snapshot(&blocker),
        Err(FakeError::Io { .. })
    ));
}

#[test]
fn preflight_checks_all_requested_views_recursively() {
    let tmp = TempDir::new("preflight");
    let release = release(3, 12);
    let nested = tmp.path().join("Snapshot/previous");
    release.write_snapshot(&nested).unwrap();
    let result = release.write_views(tmp.path(), &[ReleaseType::Full, ReleaseType::Snapshot]);
    assert!(matches!(result, Err(FakeError::Io { path, source })
            if path.starts_with(&nested) && source.kind() == io::ErrorKind::AlreadyExists));
    assert!(!tmp.path().join("Full").exists());
    let full = tmp.path().join("Full/Terminology");
    fs::create_dir_all(&full).unwrap();
    fs::write(full.join("sct2_notes.md"), "keep").unwrap();
    assert_eq!(
        release
            .write_views(tmp.path(), &[ReleaseType::Full, ReleaseType::Full])
            .unwrap()
            .len(),
        6
    );
    assert_eq!(
        fs::read_to_string(full.join("sct2_notes.md")).unwrap(),
        "keep"
    );
}

#[cfg(unix)]
#[test]
fn preflight_reports_unresolvable_links() {
    let tmp = TempDir::new("bad-link");
    std::os::unix::fs::symlink("missing", tmp.path().join("broken")).unwrap();
    let error = release(1, 2).write_snapshot(tmp.path()).unwrap_err();
    assert!(error.to_string().contains("broken"));
    assert!(!tmp.path().join("Snapshot").exists());
}

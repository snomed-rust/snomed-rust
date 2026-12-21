//! A generated release meets every rule of spec/15 when written to disk
//! and read back through `snomed-store`.

use std::collections::{BTreeMap, HashSet};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};

use snomed_classify::{classify, necessary_normal_form};
use snomed_core::constants;
use snomed_owl::Axiom;
use snomed_random::{generate, RandomError, RandomOptions, RandomRelease};
use snomed_rf2::release_type::ReleaseType;
use snomed_store::SnapshotStoreBuilder;

struct TempDir(PathBuf);

impl TempDir {
    #[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
    fn new(label: &str) -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "snomed-random-test-{label}-{}-{nanos}",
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

fn options(seed: u64, concepts: u64) -> RandomOptions {
    RandomOptions {
        seed,
        concepts,
        ..RandomOptions::default()
    }
}

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn release(seed: u64, concepts: u64) -> RandomRelease {
    generate(&options(seed, concepts)).unwrap()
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
fn generated_ids_start_at_first_item() {
    // spec/15 rule 2.
    let mut options = options(51, 10);
    options.first_item = 5_000;
    let release = generate(&options).unwrap();
    // The root and the 13 metadata concepts keep their real ids; the 24
    // generated ones (8 top-level, 10 below, 4 attribute types, 2 refsets)
    // start at first_item.
    let generated = release
        .concepts
        .iter()
        .filter(|c| c.id.item_identifier() >= 5_000 && c.id.item_identifier() < 5_024)
        .count();
    assert_eq!((release.concepts.len(), generated), (38, 24));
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
    let before = fs::read_to_string(&concept_file).unwrap();
    let error = release.write_snapshot(tmp.path()).unwrap_err();
    match &error {
        RandomError::Io { path, source } => {
            assert_eq!(path, &concept_file);
            assert_eq!(source.kind(), io::ErrorKind::AlreadyExists);
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(fs::read_to_string(&concept_file).unwrap(), before);

    // A directory that cannot be created is an error too.
    let blocker = tmp.path().join("file");
    fs::write(&blocker, "").unwrap();
    assert!(matches!(
        release.write_snapshot(&blocker),
        Err(RandomError::Io { .. })
    ));
}

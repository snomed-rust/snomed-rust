//! Cross-view release dispatch for every supported reference-set shape.

use std::fs;
use std::path::{Path, PathBuf};

use snomed_core::concrete_value::ConcreteValue;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_rf2::release_type::ReleaseType;
use snomed_store::{HistoryStore, SnapshotStore};

const ROOT: &str = "138875005";
const MODULE: &str = "900000000000207008";

struct TempDir(PathBuf);

impl TempDir {
    #[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
    fn new() -> Self {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = std::env::temp_dir().join(format!(
            "snomed-store-release-matrix-{}-{:?}-{nanos}",
            std::process::id(),
            std::thread::current().id()
        ));
        fs::create_dir_all(&path).unwrap();
        Self(path)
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
fn write(path: &Path, contents: &str) {
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, contents).unwrap();
}

fn member_id(index: usize) -> String {
    format!("80000000-0000-4000-8000-{index:012}")
}

#[test]
fn module_dates_describe_only_the_rows_read_in_this_call() {
    use snomed_core::constants::{CORE_MODULE, ROOT_CONCEPT};
    let release = TempDir::new();
    let headers = TempDir::new();
    let concept_header = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n";
    let views = [
        (ReleaseType::Snapshot, 20250401),
        (ReleaseType::Delta, 20250501),
        (ReleaseType::Full, 20250301),
    ];
    for (view, latest) in views {
        let name = format!("sct2_Concept_{view}_INT_20250801.txt");
        write(&headers.path().join(&name), concept_header);
        write(
            &release.path().join(name),
            &format!(
                "{concept_header}\
                 {ROOT}\t{latest}\t1\t{MODULE}\t{ROOT}\n\
                 {MODULE}\t20250101\t1\t{MODULE}\t{ROOT}\n"
            ),
        );
        // The inactive row is the only evidence for its owning module.
        // The dependency dates and filename date must not affect the result.
        write(
            &release.path().join(format!("der2_ssRefset_ModuleDependency{view}_INT_20250801.txt")),
            &format!(
                "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId\tsourceEffectiveTime\ttargetEffectiveTime\n\
                 {}\t20250201\t0\t{ROOT}\t{ROOT}\t{MODULE}\t20250601\t20250501\n",
                member_id(1)
            ),
        );
    }
    let expected = |latest| {
        std::collections::BTreeMap::from([
            (ROOT_CONCEPT, EffectiveTime::new_unchecked(20250201)),
            (CORE_MODULE, EffectiveTime::new_unchecked(latest)),
        ])
    };
    let mut snapshot = SnapshotStore::builder();
    // Load Full last. Its older concept rows lose to the Delta in the store.
    for (view, latest) in views {
        let report = snapshot.load_release_dir(release.path(), view).unwrap();
        assert_eq!(report.module_effective_times, expected(latest));
        let empty = snapshot.load_release_dir(headers.path(), view).unwrap();
        assert_eq!(empty.loaded.len(), 1);
        assert!(empty.module_effective_times.is_empty());
    }
    let mut history = HistoryStore::builder();
    let full = history.load_release_dir(release.path()).unwrap();
    assert_eq!(full.module_effective_times, expected(20250301));
    let empty = history.load_release_dir(headers.path()).unwrap();
    assert!(empty.module_effective_times.is_empty());
}

#[cfg(unix)]
#[test]
fn directory_aliases_and_cycles_select_each_release_file_once() {
    use std::os::unix::fs::symlink;

    let release = TempDir::new();
    let content = TempDir::new();
    let snapshot = "sct2_Concept_Snapshot_INT_20190731.txt";
    let full = "sct2_Concept_Full_INT_20190731.txt";
    for name in [snapshot, full] {
        write(
            &content.path().join(name),
            "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n",
        );
    }
    let root = release.path();
    symlink(content.path(), root.join("z-alias")).unwrap();
    let first = root.join("a-alias");
    symlink(content.path(), &first).unwrap();
    symlink(".", root.join("loop")).unwrap();

    let files = snomed_store::list_release_files(root, ReleaseType::Snapshot).unwrap();
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].0, first.join(snapshot));
    let report = SnapshotStore::builder()
        .load_release_dir(root, ReleaseType::Snapshot)
        .unwrap();
    assert_eq!(report.loaded, [first.join(snapshot)]);
    let history = HistoryStore::builder().load_release_dir(root).unwrap();
    assert_eq!(history.loaded, [first.join(full)]);

    // File-level symlink aliases to the same canonical `.txt` file are also
    // loaded once (preferring the lexicographically earlier path), so
    // `HistoryStore` never doubles rows.
    let alias_root = TempDir::new();
    let real_full = alias_root.path().join("z_dir").join(full);
    write(
        &real_full,
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         138875005\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );
    let earlier_link = alias_root.path().join("a_dir").join(full);
    fs::create_dir_all(earlier_link.parent().unwrap()).unwrap();
    symlink(&real_full, &earlier_link).unwrap();
    let mut history_builder = HistoryStore::builder();
    let history_report = history_builder.load_release_dir(alias_root.path()).unwrap();
    assert_eq!(history_report.loaded, [earlier_link]);
    let history_store = history_builder.build();
    assert_eq!(
        history_store
            .concept_history(SctId::parse(ROOT).unwrap())
            .len(),
        1
    );

    // A broken symlink reports an I/O error rather than silently yielding
    // an empty release.
    let broken_root = TempDir::new();
    symlink(
        broken_root.path().join("missing-target"),
        broken_root.path().join("Snapshot"),
    )
    .unwrap();
    assert!(snomed_store::list_release_files(broken_root.path(), ReleaseType::Snapshot).is_err());
}

#[test]
fn snapshot_and_full_loaders_dispatch_every_refset_shape() {
    let tmp = TempDir::new();
    let concrete_id = SctId::compose(3001, ComponentType::Relationship, None).unwrap();
    let cases = [
        ("der2_Refset_Simple{view}_INT_20190731.txt", "", ""),
        (
            "der2_cRefset_Language{view}-en_INT_20190731.txt",
            "acceptabilityId",
            "900000000000548007",
        ),
        (
            "der2_cRefset_Association{view}_INT_20190731.txt",
            "targetComponentId",
            ROOT,
        ),
        (
            "der2_cRefset_AttributeValue{view}_INT_20190731.txt",
            "valueId",
            ROOT,
        ),
        (
            "der2_sRefset_SimpleMap{view}_INT_20190731.txt",
            "mapTarget",
            "MAP-1",
        ),
        (
            "der2_iisssccRefset_ExtendedMap{view}_INT_20190731.txt",
            "mapGroup\tmapPriority\tmapRule\tmapAdvice\tmapTarget\tcorrelationId\tmapCategoryId",
            "1\t2\tRULE\tADVICE\tMAP-2\t138875005\t138875005",
        ),
        (
            "der2_sRefset_OWLExpression{view}_INT_20190731.txt",
            "owlExpression",
            "SubClassOf(:138875005 :138875005)",
        ),
        (
            "der2_ssRefset_ModuleDependency{view}_INT_20190731.txt",
            "sourceEffectiveTime\ttargetEffectiveTime",
            "20190131\t20180731",
        ),
        (
            "der2_cciRefset_RefsetDescriptor{view}_INT_20190731.txt",
            "attributeDescription\tattributeType\tattributeOrder",
            "138875005\t138875005\t3",
        ),
        (
            "der2_ciRefset_DescriptionType{view}_INT_20190731.txt",
            "descriptionFormat\tdescriptionLength",
            "138875005\t255",
        ),
        (
            "der2_sssssssRefset_MRCMDomain{view}_INT_20190731.txt",
            "domainConstraint\tparentDomain\tproximalPrimitiveConstraint\tproximalPrimitiveRefinement\tdomainTemplateForPrecoordination\tdomainTemplateForPostcoordination\tguideURL",
            "<< 138875005\tparent\tproximal\trefinement\tpre\tpost\thttps://example.test",
        ),
        (
            "der2_cissccRefset_MRCMAttributeDomain{view}_INT_20190731.txt",
            "domainId\tgrouped\tattributeCardinality\tattributeInGroupCardinality\truleStrengthId\tcontentTypeId",
            "138875005\t1\t0..*\t0..1\t138875005\t138875005",
        ),
        (
            "der2_ssccRefset_MRCMAttributeRange{view}_INT_20190731.txt",
            "rangeConstraint\tattributeRule\truleStrengthId\tcontentTypeId",
            "<< 138875005\trule\t138875005\t138875005",
        ),
        (
            "der2_cRefset_MRCMModuleScope{view}_INT_20190731.txt",
            "mrcmRuleRefsetId",
            ROOT,
        ),
        (
            "der2_iRefset_OrderedComponent{view}_INT_20190731.txt",
            "order",
            "1",
        ),
        (
            "der2_ciRefset_OrderedAssociation{view}_INT_20190731.txt",
            "targetComponentId\torder",
            "138875005\t1",
        ),
        (
            "der2_scsRefset_ComponentAnnotationStringValue{view}_INT_20190731.txt",
            "languageDialectCode\ttypeId\tvalue",
            "en-GB\t138875005\tannotation",
        ),
        (
            "der2_sscsRefset_MemberAnnotationStringValue{view}_INT_20190731.txt",
            "referencedMemberId\tlanguageDialectCode\ttypeId\tvalue",
            "90000000-0000-4000-8000-000000000001\ten-GB\t138875005\tmember annotation",
        ),
    ];

    for view in ["Full", "Snapshot"] {
        for (offset, (template, extra_header, extras)) in cases.iter().enumerate() {
            let id = member_id(offset + 1);
            let header_suffix = (!extra_header.is_empty()).then(|| format!("\t{extra_header}"));
            let row_suffix = (!extras.is_empty()).then(|| format!("\t{extras}"));
            let contents = format!(
                "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId{}\n\
                 {id}\t20190731\t1\t{MODULE}\t{ROOT}\t{ROOT}{}\n",
                header_suffix.unwrap_or_else(String::new),
                row_suffix.unwrap_or_else(String::new),
            );
            let name = template.replace("{view}", view);
            write(&tmp.path().join(view).join("Refset").join(name), &contents);
        }
        write(
            &tmp.path().join(view).join("Terminology").join(format!(
                "sct2_RelationshipConcreteValues_{view}_INT_20190731.txt"
            )),
            &format!(
                "id\teffectiveTime\tactive\tmoduleId\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId\n\
                 {concrete_id}\t20190731\t1\t{MODULE}\t{ROOT}\t#1.50\t0\t{ROOT}\t{ROOT}\t{ROOT}\n"
            ),
        );
    }

    let mut history_builder = HistoryStore::builder();
    let history_report = history_builder.load_release_dir(tmp.path()).unwrap();
    assert_eq!(history_report.loaded.len(), cases.len() + 1);
    assert!(history_report.skipped.is_empty());
    let history = history_builder.build();
    let ids: Vec<MemberId> = (1..=cases.len())
        .map(|index| MemberId::parse(&member_id(index)).unwrap())
        .collect();
    let at = EffectiveTime::new_unchecked(20200131);
    assert_eq!(
        history
            .relationship_concrete_value_at(concrete_id, at)
            .unwrap()
            .value,
        ConcreteValue::Number("1.50".to_string())
    );

    macro_rules! assert_history {
        ($history:ident, $at:ident, $index:expr) => {{
            assert_eq!(history.$history(ids[$index]).len(), 1);
            assert!(history.$at(ids[$index], at).is_some());
        }};
    }
    assert_history!(simple_member_history, simple_member_at, 0);
    assert_history!(language_member_history, language_member_at, 1);
    assert_history!(association_member_history, association_member_at, 2);
    assert_history!(attribute_value_member_history, attribute_value_member_at, 3);
    assert_history!(simple_map_member_history, simple_map_member_at, 4);
    assert_history!(extended_map_member_history, extended_map_member_at, 5);
    assert_history!(owl_expression_member_history, owl_expression_member_at, 6);
    assert_history!(
        module_dependency_member_history,
        module_dependency_member_at,
        7
    );
    assert_history!(
        refset_descriptor_member_history,
        refset_descriptor_member_at,
        8
    );
    assert_history!(
        description_type_member_history,
        description_type_member_at,
        9
    );
    assert_history!(mrcm_domain_member_history, mrcm_domain_member_at, 10);
    assert_history!(
        mrcm_attribute_domain_member_history,
        mrcm_attribute_domain_member_at,
        11
    );
    assert_history!(
        mrcm_attribute_range_member_history,
        mrcm_attribute_range_member_at,
        12
    );
    assert_history!(
        mrcm_module_scope_member_history,
        mrcm_module_scope_member_at,
        13
    );
    assert_history!(
        ordered_component_member_history,
        ordered_component_member_at,
        14
    );
    assert_history!(
        ordered_association_member_history,
        ordered_association_member_at,
        15
    );
    assert_history!(
        component_annotation_member_history,
        component_annotation_member_at,
        16
    );
    assert_history!(
        member_annotation_member_history,
        member_annotation_member_at,
        17
    );

    let mut snapshot_builder = SnapshotStore::builder();
    let snapshot_report = snapshot_builder
        .load_release_dir(tmp.path(), ReleaseType::Snapshot)
        .unwrap();
    assert_eq!(snapshot_report.loaded.len(), cases.len() + 1);
    assert!(snapshot_report.skipped.is_empty());
    let snapshot = snapshot_builder.build();
    let root = SctId::parse(ROOT).unwrap();
    assert_eq!(snapshot.member_rows(root, root).len(), cases.len());
    assert!(snapshot.relationship_concrete_value(concrete_id).is_some());
}

#[test]
fn every_release_shape_propagates_header_and_row_errors() {
    let tmp = TempDir::new();
    let common = "id\teffectiveTime\tactive\tmoduleId";
    let member = format!("{common}\trefsetId\treferencedComponentId");
    let cases = [
        ("sct2_Concept_{view}_INT_20190731.txt", format!("{common}\tdefinitionStatusId")),
        ("sct2_Description_{view}-en_INT_20190731.txt", format!("{common}\tconceptId\tlanguageCode\ttypeId\tterm\tcaseSignificanceId")),
        ("sct2_Relationship_{view}_INT_20190731.txt", format!("{common}\tsourceId\tdestinationId\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId")),
        ("sct2_RelationshipConcreteValues_{view}_INT_20190731.txt", format!("{common}\tsourceId\tvalue\trelationshipGroup\ttypeId\tcharacteristicTypeId\tmodifierId")),
        ("sct2_Identifier_{view}_INT_20190731.txt", "alternateIdentifier\teffectiveTime\tactive\tmoduleId\tidentifierSchemeId\treferencedComponentId".to_string()),
        ("der2_Refset_Simple{view}_INT_20190731.txt", member.clone()),
        ("der2_cRefset_Language{view}-en_INT_20190731.txt", format!("{member}\tacceptabilityId")),
        ("der2_cRefset_Association{view}_INT_20190731.txt", format!("{member}\ttargetComponentId")),
        ("der2_cRefset_AttributeValue{view}_INT_20190731.txt", format!("{member}\tvalueId")),
        ("der2_sRefset_SimpleMap{view}_INT_20190731.txt", format!("{member}\tmapTarget")),
        ("der2_iisssccRefset_ExtendedMap{view}_INT_20190731.txt", format!("{member}\tmapGroup\tmapPriority\tmapRule\tmapAdvice\tmapTarget\tcorrelationId\tmapCategoryId")),
        ("der2_sRefset_OWLExpression{view}_INT_20190731.txt", format!("{member}\towlExpression")),
        ("der2_ssRefset_ModuleDependency{view}_INT_20190731.txt", format!("{member}\tsourceEffectiveTime\ttargetEffectiveTime")),
        ("der2_cciRefset_RefsetDescriptor{view}_INT_20190731.txt", format!("{member}\tattributeDescription\tattributeType\tattributeOrder")),
        ("der2_ciRefset_DescriptionType{view}_INT_20190731.txt", format!("{member}\tdescriptionFormat\tdescriptionLength")),
        ("der2_sssssssRefset_MRCMDomain{view}_INT_20190731.txt", format!("{member}\tdomainConstraint\tparentDomain\tproximalPrimitiveConstraint\tproximalPrimitiveRefinement\tdomainTemplateForPrecoordination\tdomainTemplateForPostcoordination\tguideURL")),
        ("der2_cissccRefset_MRCMAttributeDomain{view}_INT_20190731.txt", format!("{member}\tdomainId\tgrouped\tattributeCardinality\tattributeInGroupCardinality\truleStrengthId\tcontentTypeId")),
        ("der2_ssccRefset_MRCMAttributeRange{view}_INT_20190731.txt", format!("{member}\trangeConstraint\tattributeRule\truleStrengthId\tcontentTypeId")),
        ("der2_cRefset_MRCMModuleScope{view}_INT_20190731.txt", format!("{member}\tmrcmRuleRefsetId")),
        ("der2_iRefset_OrderedComponent{view}_INT_20190731.txt", format!("{member}\torder")),
        ("der2_ciRefset_OrderedAssociation{view}_INT_20190731.txt", format!("{member}\ttargetComponentId\torder")),
        ("der2_scsRefset_ComponentAnnotationStringValue{view}_INT_20190731.txt", format!("{member}\tlanguageDialectCode\ttypeId\tvalue")),
        ("der2_sscsRefset_MemberAnnotationStringValue{view}_INT_20190731.txt", format!("{member}\treferencedMemberId\tlanguageDialectCode\ttypeId\tvalue")),
    ];

    for (template, header) in cases {
        let invalid_fields = header
            .split('\t')
            .map(|_| "x")
            .collect::<Vec<_>>()
            .join("\t");
        for contents in [
            String::new(),
            "wrong\n".to_string(),
            format!("{header}\nwrong\n"),
            format!("{header}\n{invalid_fields}\n"),
        ] {
            let snapshot_path = tmp.path().join(template.replace("{view}", "Snapshot"));
            write(&snapshot_path, &contents);
            assert!(
                SnapshotStore::builder()
                    .load_release_dir(tmp.path(), ReleaseType::Snapshot)
                    .is_err(),
                "snapshot loader accepted {template}"
            );
            fs::remove_file(&snapshot_path).unwrap();

            let full_path = tmp.path().join(template.replace("{view}", "Full"));
            write(&full_path, &contents);
            assert!(
                HistoryStore::builder()
                    .load_release_dir(tmp.path())
                    .is_err(),
                "history loader accepted {template}"
            );
            fs::remove_file(&full_path).unwrap();
        }
    }
}

#[test]
fn snapshot_concept_upsert_tie_breaks_equal_effective_time_deterministically() {
    use snomed_core::components::Concept;
    use snomed_core::constants;

    let id = SctId::new_unchecked(138875005);
    let time = EffectiveTime::new_unchecked(20190731);
    let inactive = Concept {
        id,
        effective_time: time,
        active: false,
        module_id: constants::CORE_MODULE,
        definition_status_id: constants::PRIMITIVE,
    };
    let active = Concept {
        active: true,
        ..inactive.clone()
    };

    let mut forward = SnapshotStore::builder();
    forward.add_concept(inactive.clone());
    forward.add_concept(active.clone());
    assert!(forward.build().concept(id).unwrap().active);

    let mut reverse = SnapshotStore::builder();
    reverse.add_concept(active);
    reverse.add_concept(inactive);
    assert!(reverse.build().concept(id).unwrap().active);
}

/// Names and headers that published editions use and the International
/// Edition does not (spec/07-identifier-file.md, spec/08). Header rows only:
/// they contain no release content.
#[test]
fn editions_with_their_own_names_and_headers_load_completely() {
    let common = "id\teffectiveTime\tactive\tmoduleId\trefsetId\treferencedComponentId";
    let files = [
        ("sct2_Identifier_{view}_1000230_20251211.txt", "identifierSchemeId\talternateIdentifier\teffectiveTime\tactive\tmoduleId\treferencedComponentId".to_string()),
        ("der2_cRefset_LanguageUKPC{view}-en_1000230_20251211.txt", format!("{common}\tacceptabilityId")),
        ("sct2_sRefset_OWLExpressionUKPC{view}_1000230_20251211.txt", format!("{common}\towlExpression")),
        ("der2_ssRefset_ModuleDependencyUKPC{view}_1000230_20251211.txt", format!("{common}\tsourceEffectiveTime\ttargetEffectiveTime")),
        ("der2_sRefset_SimpleMapUKPC{view}_1000230_20251211.txt", format!("{common}\tmapTarget")),
        ("der2_cRefset_MRCMModuleScopeUKPC{view}_1000230_20251211.txt", format!("{common}\tmrcmRuleRefsetId")),
        ("der2_scsRefset_ComponentAnnotationStringValue{view}_US1000124_20240301.txt", format!("{common}\tlanguageCode\ttypeId\tvalue")),
        ("der2_sscsRefset_MemberAnnotationStringValue{view}_US1000124_20240301.txt", format!("{common}\treferencedMemberId\tlanguageCode\ttypeId\tvalue")),
    ];
    let release = TempDir::new();
    for (template, header) in &files {
        for view in ["Full", "Snapshot"] {
            let name = template.replace("{view}", view);
            write(&release.path().join(name), &format!("{header}\r\n"));
        }
    }

    let snapshot = SnapshotStore::builder()
        .load_release_dir(release.path(), ReleaseType::Snapshot)
        .unwrap();
    let history = HistoryStore::builder()
        .load_release_dir(release.path())
        .unwrap();
    for report in [snapshot, history] {
        assert!(report.skipped.is_empty(), "{:?}", report.skipped);
        assert_eq!(report.loaded.len(), files.len());
    }
}

#[cfg(unix)]
#[test]
fn an_ineligible_alias_does_not_hide_a_release_file() {
    use std::os::unix::fs::symlink;

    let release = TempDir::new();
    let name = "sct2_Concept_Snapshot_INT_20190731.txt";
    let real = release.path().join(name);
    write(
        &real,
        "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
         138875005\t20190731\t1\t900000000000207008\t900000000000074008\n",
    );
    // Each sorts before the real name: unparseable, another release view,
    // and a content type that nothing dispatches.
    for alias in [
        "aaa.txt",
        "sct2_Concept_Full_INT_20190731.txt",
        "sct2_Bogus_Snapshot_INT_20190731.txt",
    ] {
        symlink(&real, release.path().join(alias)).unwrap();
    }

    let report = SnapshotStore::builder()
        .load_release_dir(release.path(), ReleaseType::Snapshot)
        .unwrap();
    assert_eq!(report.loaded, std::slice::from_ref(&real));
    assert_eq!(report.skipped.len(), 2);
    let files = snomed_store::list_release_files(release.path(), ReleaseType::Snapshot).unwrap();
    assert!(files.iter().any(|(path, _)| *path == real));

    // A loadable alias of the same content is still loaded once.
    let later = release.path().join("sct2_Concept_Snapshot_XX_20190731.txt");
    symlink(&real, later).unwrap();
    let report = SnapshotStore::builder()
        .load_release_dir(release.path(), ReleaseType::Snapshot)
        .unwrap();
    assert_eq!(report.loaded, std::slice::from_ref(&real));
    let again = snomed_store::list_release_files(release.path(), ReleaseType::Snapshot).unwrap();
    assert_eq!(again.len(), files.len());
}

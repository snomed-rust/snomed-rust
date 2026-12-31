//! Structural validation of a [`SnapshotStore`](crate::SnapshotStore):
//! dangling references and IS-A hierarchy cycles, per
//! `spec/07-relationship-file.md` rule 3 ("the hierarchy MUST be acyclic")
//! and general referential-integrity expectations RF2 doesn't enforce at
//! the file-format level.

use std::collections::{HashMap, HashSet};

use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::SctId;
use snomed_core::time::EffectiveTime;

use super::SnapshotStore;

/// Findings from [`SnapshotStore::validate`]. Every field lists the ids of
/// the *offending* component (not the missing target) — e.g.
/// `dangling_description_concepts` holds description ids whose
/// `conceptId` doesn't resolve, not the missing concept id itself.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct ValidationReport {
    /// UUIDs present in multiple member types, once each in UUID order (spec/09 rule 1).
    pub conflicting_member_ids: Vec<MemberId>,
    /// Ids of concepts, descriptions, and relationships given two different
    /// rows for the version that was kept (spec/09 rule 5).
    pub contradictory_component_ids: Vec<SctId>,
    /// Member ids given two different rows of one type for the version that
    /// was kept (spec/09 rule 5).
    pub contradictory_member_ids: Vec<MemberId>,
    /// `(identifierSchemeId, alternateIdentifier)` pairs given two different
    /// rows for the version that was kept (spec/09 rule 5).
    pub contradictory_alternate_identifiers: Vec<(SctId, String)>,
    /// Member ids, active or not, whose `referencedComponentId` isn't a loaded
    /// concept, description, or relationship (spec/08 rule 6).
    pub dangling_member_components: Vec<MemberId>,
    /// Member annotation ids whose `referencedMemberId` isn't a loaded member
    /// (spec/08 rule 6).
    pub dangling_annotation_members: Vec<MemberId>,
    /// Description ids whose `conceptId` isn't a known concept.
    pub dangling_description_concepts: Vec<SctId>,
    /// Relationship ids (including concrete-value relationships) whose
    /// `sourceId` isn't a known concept.
    pub dangling_relationship_sources: Vec<SctId>,
    /// Relationship ids whose `destinationId` isn't a known concept.
    pub dangling_relationship_destinations: Vec<SctId>,
    /// Concept ids that are members of a cycle in the active inferred IS-A
    /// graph. Only concepts genuinely *on* a cycle are listed — a concept
    /// whose only IS-A path merely leads into a cycle elsewhere is not
    /// itself cyclic and is not included.
    pub cyclic_concepts: Vec<SctId>,
    /// Active concept ids with no active inferred IS-A row of their own,
    /// excluding the root `138875005` (spec/07 rule 2).
    pub rootless_concepts: Vec<SctId>,
    /// Active non-root concepts with at least one inferred IS-A parent and
    /// every parent present and inactive, in ascending id order (spec/07 rule 2).
    pub concepts_with_only_inactive_parents: Vec<SctId>,
    /// Ids of active Module Dependency refset rows whose target module is
    /// absent from the store or has an authoritative declared version older
    /// than the row's `targetEffectiveTime` (spec/08 rule 5). A clean hierarchy
    /// does not rule this out — an extension loaded on the wrong (older) base
    /// can still be structurally consistent.
    pub unsatisfied_module_dependencies: Vec<MemberId>,
    /// Ids of active Module Dependency refset rows whose target module has
    /// loaded rows in the store, no authoritative module version declared, and
    /// an observed latest row date older than `targetEffectiveTime` (spec/08
    /// rule 5). An unchanged module can keep older row dates in a newer
    /// release, so this marks insufficient version evidence rather than a
    /// confirmed old base.
    pub unverified_module_dependencies: Vec<MemberId>,
}

impl ValidationReport {
    /// True when no findings were recorded.
    pub fn is_clean(&self) -> bool {
        self.dangling_description_concepts.is_empty()
            && self.dangling_relationship_sources.is_empty()
            && self.dangling_relationship_destinations.is_empty()
            && self.cyclic_concepts.is_empty()
            && self.rootless_concepts.is_empty()
            && self.concepts_with_only_inactive_parents.is_empty()
            && self.unsatisfied_module_dependencies.is_empty()
            && self.unverified_module_dependencies.is_empty()
            && self.conflicting_member_ids.is_empty()
            && self.contradictory_component_ids.is_empty()
            && self.contradictory_member_ids.is_empty()
            && self.contradictory_alternate_identifiers.is_empty()
            && self.dangling_member_components.is_empty()
            && self.dangling_annotation_members.is_empty()
    }

    /// Total finding count across every category.
    pub fn issue_count(&self) -> usize {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: the live vectors occupy disjoint memory and each id takes at least eight bytes"
        )]
        let total = self.dangling_description_concepts.len()
            + self.dangling_relationship_sources.len()
            + self.dangling_relationship_destinations.len()
            + self.cyclic_concepts.len()
            + self.rootless_concepts.len()
            + self.concepts_with_only_inactive_parents.len()
            + self.unsatisfied_module_dependencies.len()
            + self.unverified_module_dependencies.len()
            + self.conflicting_member_ids.len()
            + self.contradictory_component_ids.len()
            + self.contradictory_member_ids.len()
            + self.contradictory_alternate_identifiers.len()
            + self.dangling_member_components.len()
            + self.dangling_annotation_members.len();
        total
    }
}

impl SnapshotStore {
    /// Checks referential integrity (description → concept, relationship
    /// source/destination → concept), IS-A hierarchy acyclicity, and
    /// missing or exclusively inactive parents (spec/07 rule 2).
    ///
    /// The report covers only what is loaded: an empty store is clean, as is
    /// one containing just an inactive root. Check
    /// [`concept_count`](Self::concept_count) and
    /// [`is_active`](Self::is_active) first if that matters.
    ///
    /// Reference set members are checked too: each `referencedComponentId`,
    /// and each member annotation's `referencedMemberId` (spec/08 rule 6).
    /// Loading an extension without its base therefore reports the references
    /// into the base.
    pub fn validate(&self) -> ValidationReport {
        self.validate_with_module_versions(std::iter::empty())
    }

    /// Validates referential integrity, IS-A acyclicity, and module
    /// dependencies, overlaying caller-supplied authoritative per-module
    /// versions (`(module_id, version)`) onto any declared on the builder
    /// (spec/08 rule 5).
    pub fn validate_with_module_versions(
        &self,
        module_versions: impl IntoIterator<Item = (SctId, EffectiveTime)>,
    ) -> ValidationReport {
        let mut declared = self.module_versions.clone();
        let mut overrides: HashMap<SctId, EffectiveTime> = HashMap::new();
        for (module, version) in module_versions {
            overrides
                .entry(module)
                .and_modify(|existing| {
                    if version > *existing {
                        *existing = version;
                    }
                })
                .or_insert(version);
        }
        declared.extend(overrides);

        let mut report = ValidationReport {
            cyclic_concepts: self.find_cyclic_concepts(),
            conflicting_member_ids: self.conflicting_member_ids.clone(),
            contradictory_component_ids: self.contradictory_component_ids.clone(),
            contradictory_member_ids: self.contradictory_member_ids.clone(),
            contradictory_alternate_identifiers: self.contradictory_alternate_identifiers.clone(),
            ..Default::default()
        };

        for d in self.descriptions.values() {
            if !self.concepts.contains_key(&d.concept_id) {
                report.dangling_description_concepts.push(d.id);
            }
        }
        for r in self.relationships.values() {
            if !self.concepts.contains_key(&r.source_id) {
                report.dangling_relationship_sources.push(r.id);
            }
            if !self.concepts.contains_key(&r.destination_id) {
                report.dangling_relationship_destinations.push(r.id);
            }
        }
        for r in self.relationship_concrete_values.values() {
            if !self.concepts.contains_key(&r.source_id) {
                report.dangling_relationship_sources.push(r.id);
            }
        }

        self.find_dangling_members(&mut report);

        // spec/07 rule 2. Parent rows can be active even if their targets
        // are inactive. Missing targets have their own finding above.
        for child in self
            .active_concepts()
            .filter(|c| c.id != constants::ROOT_CONCEPT)
        {
            let parents = self.parents(child.id);
            if parents.is_empty() {
                report.rootless_concepts.push(child.id);
            } else if parents
                .iter()
                .all(|&id| self.concept(id).is_some_and(|c| !c.active))
            {
                report.concepts_with_only_inactive_parents.push(child.id);
            }
        }

        let (unsatisfied, unverified) = self.classify_module_dependencies(&declared);
        report.unsatisfied_module_dependencies = unsatisfied;
        report.unverified_module_dependencies = unverified;

        report.dangling_description_concepts.sort_unstable();
        report.dangling_relationship_sources.sort_unstable();
        report.dangling_relationship_sources.dedup();
        report.dangling_relationship_destinations.sort_unstable();
        report
    }

    /// spec/08 rule 6. The SCTID's partition says what a member names, so
    /// looking in every component map needs no rule per reference set type.
    fn find_dangling_members(&self, report: &mut ValidationReport) {
        for ((_, component), rows) in &self.member_rows {
            let loaded = self.concepts.contains_key(component)
                || self.descriptions.contains_key(component)
                || self.relationships.contains_key(component)
                || self.relationship_concrete_values.contains_key(component);
            if !loaded {
                let ids = rows.iter().map(|row| row.id);
                report.dangling_member_components.extend(ids);
            }
        }
        // Collecting every member id costs memory, so only when something
        // names one.
        if !self.member_annotation_member_rows.is_empty() {
            let members: HashSet<MemberId> = self
                .member_rows
                .values()
                .flatten()
                .map(|row| row.id)
                .collect();
            for row in self.member_annotation_member_rows.values().flatten() {
                if !members.contains(&row.referenced_member_id) {
                    report.dangling_annotation_members.push(row.core.id);
                }
            }
        }
        report.dangling_member_components.sort_unstable();
        report.dangling_annotation_members.sort_unstable();
    }

    /// Classifies active Module Dependency rows whose target module is not
    /// confirmed at the required version (spec/08 rule 5) into
    /// `(unsatisfied, unverified)`, each sorted by member id.
    fn classify_module_dependencies(
        &self,
        declared: &HashMap<SctId, EffectiveTime>,
    ) -> (Vec<MemberId>, Vec<MemberId>) {
        let mut loaded: HashMap<SctId, EffectiveTime> = HashMap::new();
        let mut note = |module: SctId, time: EffectiveTime| {
            let slot = loaded.entry(module).or_insert(time);
            if time > *slot {
                *slot = time;
            }
        };
        for c in self.concepts.values() {
            note(c.module_id, c.effective_time);
        }
        for d in self.descriptions.values() {
            note(d.module_id, d.effective_time);
        }
        for r in self.relationships.values() {
            note(r.module_id, r.effective_time);
        }
        for r in self.relationship_concrete_values.values() {
            note(r.module_id, r.effective_time);
        }
        for row in self.member_rows.values().flatten() {
            note(row.module_id, row.effective_time);
        }
        for by_id in self.alternate_identifiers.values() {
            for alt in by_id.values() {
                note(alt.module_id, alt.effective_time);
            }
        }
        for row in self.module_dependency_members.values().flatten() {
            note(row.core.module_id, row.source_effective_time);
        }
        let mut unsatisfied = Vec::new();
        let mut unverified = Vec::new();
        for row in self.module_dependency_members.values().flatten() {
            let target = row.core.referenced_component_id;
            let required = row.target_effective_time;
            let Some(&observed) = loaded.get(&target) else {
                unsatisfied.push(row.core.id);
                continue;
            };
            match declared.get(&target) {
                Some(&version) if version < required => unsatisfied.push(row.core.id),
                Some(_) => {}
                None if observed < required => unverified.push(row.core.id),
                None => {}
            }
        }
        unsatisfied.sort_unstable();
        unverified.sort_unstable();
        (unsatisfied, unverified)
    }

    /// Finds the strongly connected components of the active inferred IS-A
    /// graph (Kosaraju's algorithm, spec/07 rule 3). Both passes use explicit
    /// stacks or queues so release depth does not consume the call stack.
    fn find_cyclic_concepts(&self) -> Vec<SctId> {
        let mut visited = HashSet::new();
        let mut finished = Vec::new();
        let mut stack = Vec::new();
        for &start in self.parents.keys() {
            if !visited.insert(start) {
                continue;
            }
            stack.push((start, self.parents(start).iter()));
            while let Some((node, parents)) = stack.last_mut() {
                if let Some(&parent) = parents.next() {
                    if visited.insert(parent) {
                        stack.push((parent, self.parents(parent).iter()));
                    }
                } else {
                    finished.push(*node);
                    stack.pop();
                }
            }
        }

        // In reverse finish order, each walk over the reverse (children)
        // index reaches exactly one remaining strongly connected component.
        let mut cyclic = Vec::new();
        let mut component = Vec::new();
        for start in finished.into_iter().rev() {
            if !visited.remove(&start) {
                continue;
            }
            component.clear();
            component.push(start);
            let mut index = 0;
            while let Some(&node) = component.get(index) {
                for &child in self.children(node) {
                    if visited.remove(&child) {
                        component.push(child);
                    }
                }
                #[expect(
                    clippy::arithmetic_side_effects,
                    reason = "RCA-EXC-2: index < component.len() <= isize::MAX"
                )]
                {
                    index += 1;
                }
            }
            if component.len() > 1 || self.parents(start).binary_search(&start).is_ok() {
                cyclic.extend_from_slice(&component);
            }
        }
        cyclic.sort_unstable();
        cyclic
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::components::{Concept, Description, Relationship};
    use snomed_core::constants;
    use snomed_core::sctid::ComponentType;
    use snomed_core::time::EffectiveTime;

    const ROOT: SctId = constants::ROOT_CONCEPT;
    const FINDING: SctId = SctId::new_unchecked(404684003);
    const DISEASE: SctId = SctId::new_unchecked(64572001);
    const MI: SctId = SctId::new_unchecked(22298006);

    fn concept(id: SctId) -> Concept {
        Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        }
    }

    fn is_a(item: u64, source: SctId, destination: SctId) -> Relationship {
        Relationship {
            id: SctId::compose(
                1000_u64.checked_add(item).unwrap(),
                ComponentType::Relationship,
                None,
            )
            .unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: source,
            destination_id: destination,
            relationship_group: 0,
            type_id: constants::IS_A,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        }
    }

    #[test]
    fn issue_count_adds_up_every_category() {
        // Distinct powers of two, so no other combination gives the total.
        let ids = |n: usize| vec![ROOT; n];
        let members = |n: usize| vec![MemberId::from_u128(1); n];
        let report = ValidationReport {
            dangling_description_concepts: ids(1),
            dangling_relationship_sources: ids(2),
            dangling_relationship_destinations: ids(4),
            cyclic_concepts: ids(8),
            rootless_concepts: ids(16),
            unsatisfied_module_dependencies: members(32),
            unverified_module_dependencies: members(64),
            conflicting_member_ids: members(128),
            concepts_with_only_inactive_parents: ids(256),
            contradictory_component_ids: ids(512),
            contradictory_member_ids: members(1024),
            contradictory_alternate_identifiers: vec![(ROOT, "CODE-1".to_owned()); 2048],
            dangling_member_components: members(4096),
            dangling_annotation_members: members(8192),
        };
        assert_eq!(report.issue_count(), 16383);
        assert!(!report.is_clean());
    }

    #[test]
    fn clean_store_has_no_findings() {
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE] {
            b.add_concept(concept(c));
        }
        b.add_description(Description {
            id: SctId::compose(2000, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: ROOT,
            language_code: "en".to_string(),
            type_id: constants::FULLY_SPECIFIED_NAME,
            term: "SNOMED CT Concept (SNOMED RT+CTV3)".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        let report = b.build().validate();
        assert!(report.is_clean(), "{report:?}");
        assert_eq!(report.issue_count(), 0);
    }

    #[test]
    fn detects_dangling_description_concept() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_description(Description {
            id: SctId::compose(2001, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: FINDING, // never added as a concept
            language_code: "en".to_string(),
            type_id: constants::FULLY_SPECIFIED_NAME,
            term: "Orphaned description".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        let report = b.build().validate();
        assert!(!report.is_clean());
        assert_eq!(report.dangling_description_concepts.len(), 1);
        assert!(report.dangling_relationship_sources.is_empty());
        assert!(report.cyclic_concepts.is_empty());
    }

    #[test]
    fn detects_dangling_relationship_endpoints() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING));
        // ROOT is never added as a concept: both endpoints dangle here,
        // but only destination is missing since FINDING (source) exists.
        b.add_relationship(is_a(1, FINDING, ROOT));
        let report = b.build().validate();
        assert!(report.dangling_relationship_sources.is_empty());
        assert_eq!(report.dangling_relationship_destinations.len(), 1);
    }

    #[test]
    fn detects_a_dangling_relationship_source() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_relationship(is_a(1, FINDING, ROOT));
        let report = b.build().validate();
        assert!(!report.is_clean());
        assert_eq!(report.dangling_relationship_sources.len(), 1);
        assert!(report.dangling_relationship_destinations.is_empty());
    }

    #[test]
    fn concrete_relationships_supply_source_references_and_module_dates() {
        use snomed_core::components::RelationshipConcreteValue;
        use snomed_core::concrete_value::ConcreteValue;

        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        let valid = RelationshipConcreteValue {
            id: SctId::compose(3030, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20200131),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: ROOT,
            value: ConcreteValue::Number("1".into()),
            relationship_group: 0,
            type_id: MI,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        };
        let orphan = RelationshipConcreteValue {
            id: SctId::compose(3031, ComponentType::Relationship, None).unwrap(),
            active: false,
            source_id: FINDING,
            ..valid.clone()
        };
        let orphan_id = orphan.id;
        b.add_relationship_concrete_value(valid);
        b.add_relationship_concrete_value(orphan);
        // The module the dependency names.
        b.add_concept(Concept {
            active: false,
            ..concept(constants::CORE_MODULE)
        });
        let extension = SctId::new_unchecked(11000003104);
        b.add_module_dependency_member(dependency(1, extension, constants::CORE_MODULE, 20200131));
        let report = b.build().validate();
        assert_eq!(report.dangling_relationship_sources, vec![orphan_id]);
        assert!(report.unsatisfied_module_dependencies.is_empty());
        assert_eq!(report.issue_count(), 1);
    }

    #[test]
    fn detects_a_two_node_cycle() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING));
        b.add_concept(concept(DISEASE));
        b.add_relationship(is_a(1, FINDING, DISEASE));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        let report = b.build().validate();
        let mut expected = vec![FINDING, DISEASE];
        expected.sort_unstable();
        assert_eq!(report.cyclic_concepts, expected);
    }

    #[test]
    fn does_not_flag_a_concept_that_only_leads_into_a_cycle() {
        // MI -> DISEASE -> FINDING -> DISEASE (DISEASE/FINDING cycle; MI
        // merely leads into it and must not be reported as cyclic itself).
        let mut b = SnapshotStore::builder();
        for c in [MI, DISEASE, FINDING] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, MI, DISEASE));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, FINDING, DISEASE));
        let report = b.build().validate();
        assert!(
            !report.cyclic_concepts.contains(&MI),
            "{:?}",
            report.cyclic_concepts
        );
        assert!(report.cyclic_concepts.contains(&DISEASE));
        assert!(report.cyclic_concepts.contains(&FINDING));
    }

    #[test]
    fn overlapping_cycles_report_every_branch() {
        let [a, b, c, d] = [MI, DISEASE, ROOT, FINDING]; // ascending id order
        let mut builder = SnapshotStore::builder();
        builder.add_concepts([a, b, c, d].map(concept));
        // a <-> b, plus the return paths a -> c -> b and b -> d -> a.
        // Whichever vertex DFS starts at, one branch rejoins a finished path.
        for (i, (from, to)) in [(a, b), (a, c), (b, a), (b, d), (c, b), (d, a)]
            .into_iter()
            .enumerate()
        {
            builder.add_relationship(is_a(u64::try_from(i).unwrap(), from, to));
        }
        assert_eq!(builder.build().validate().cyclic_concepts, [a, b, c, d]);
    }

    #[test]
    fn self_loop_is_a_cycle_of_one() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING));
        b.add_relationship(is_a(1, FINDING, FINDING));
        let report = b.build().validate();
        assert_eq!(report.cyclic_concepts, vec![FINDING]);
    }

    #[test]
    fn rootless_active_concepts_are_reported() {
        // spec/07 rule 2: every active concept but the root has at least one
        // active inferred IS-A row.
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        // MI is deliberately left unattached.
        let report = b.build().validate();
        assert_eq!(report.rootless_concepts, vec![MI]);
        assert!(!report.is_clean());
        assert_eq!(report.issue_count(), 1);
    }

    #[test]
    fn only_inactive_parents_are_distinct_from_absent_or_missing_parents() {
        let mut b = SnapshotStore::builder();
        for id in [ROOT, DISEASE, MI] {
            b.add_concept(concept(id));
        }
        b.add_concept(Concept {
            active: false,
            ..concept(FINDING)
        });
        b.add_relationship(is_a(1, DISEASE, FINDING));
        b.add_relationship(is_a(2, MI, FINDING));
        b.add_relationship(is_a(3, FINDING, ROOT));
        let store = b.build();
        assert!(store.subsumes(ROOT, MI));
        let report = store.validate();
        assert!(report.rootless_concepts.is_empty());
        assert_eq!(report.concepts_with_only_inactive_parents, [MI, DISEASE]);
        assert_eq!(report.issue_count(), 2);
        assert!(!report.is_clean());
    }

    #[test]
    fn active_or_unknown_parent_precludes_inactive_only_finding() {
        for other in [ROOT, DISEASE] {
            let mut b = SnapshotStore::builder();
            b.add_concept(concept(ROOT));
            b.add_concept(concept(MI));
            b.add_concept(Concept {
                active: false,
                ..concept(FINDING)
            });
            b.add_relationship(is_a(1, MI, FINDING));
            b.add_relationship(is_a(2, MI, other));
            let report = b.build().validate();
            assert!(report.concepts_with_only_inactive_parents.is_empty());
            assert!(report.rootless_concepts.is_empty());
            assert_eq!(
                report.dangling_relationship_destinations.len(),
                usize::from(other == DISEASE)
            );
        }
    }

    #[test]
    fn the_root_and_inactive_concepts_are_not_rootless() {
        // The root legitimately has no parent, and an inactive concept is
        // outside the rule — spec/07 rule 2 scopes it to active concepts.
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(Concept {
            active: false,
            ..concept(MI)
        });
        let report = b.build().validate();
        assert!(report.rootless_concepts.is_empty());
        assert!(report.is_clean());
    }

    #[test]
    fn an_inactive_is_a_row_does_not_attach_a_concept() {
        // The hierarchy is active inferred IS-A rows only (spec/07), so an
        // inactivated parent link leaves the child rootless.
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT));
        b.add_concept(concept(MI));
        b.add_relationship(Relationship {
            active: false,
            ..is_a(1, MI, ROOT)
        });
        assert_eq!(b.build().validate().rootless_concepts, vec![MI]);
    }

    fn dependency(
        n: u8,
        source: SctId,
        target: SctId,
        target_time: u32,
    ) -> snomed_rf2::refset::ModuleDependencyRefsetMember {
        use snomed_rf2::refset::RefsetMemberCore;
        snomed_rf2::refset::ModuleDependencyRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse(&format!("80000000-0000-4000-8000-0000000000{n:02}")).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20200131),
                active: true,
                module_id: source,
                refset_id: SctId::new_unchecked(900000000000534007),
                referenced_component_id: target,
            },
            source_effective_time: EffectiveTime::new_unchecked(20200131),
            target_effective_time: EffectiveTime::new_unchecked(target_time),
        }
    }

    #[test]
    fn module_dependency_needs_the_target_loaded_at_the_required_version() {
        // spec/08 rule 5. An extension module requires the core module at
        // 20190731: a base at that date (or newer) satisfies it; an older
        // base, or no base at all, does not — though the hierarchy is clean.
        let ext = SctId::new_unchecked(11000003104);
        let build = |base_time: Option<u32>, required: u32| {
            let mut b = SnapshotStore::builder();
            b.add_concept(Concept {
                module_id: ext,
                ..concept(MI)
            });
            if let Some(t) = base_time {
                b.add_concept(Concept {
                    effective_time: EffectiveTime::new_unchecked(t),
                    ..concept(ROOT)
                });
            }
            b.add_module_dependency_member(dependency(1, ext, constants::CORE_MODULE, required));
            let report = b.build().validate();
            (
                report.unsatisfied_module_dependencies,
                report.unverified_module_dependencies,
            )
        };
        assert_eq!(build(Some(20190731), 20190731), (vec![], vec![]));
        assert_eq!(build(Some(20200131), 20190731), (vec![], vec![]));
        // Target loaded with older row date and no declared version -> unverified, not unsatisfied.
        let (_, unverified) = build(Some(20180131), 20190731);
        assert_eq!(unverified.len(), 1);
        // Absent target module -> unsatisfied.
        let (unsatisfied, _) = build(None, 20190731);
        assert_eq!(unsatisfied.len(), 1);

        // Same component rows (target at 20260131, dependency requires 20260630)
        // under old, current, and absent authoritative module-version declarations.
        let make_unchanged_module_store = |declared: Option<u32>| {
            let mut b = SnapshotStore::builder();
            b.add_concept(Concept {
                effective_time: EffectiveTime::new_unchecked(20260131),
                ..concept(ROOT)
            });
            b.add_concept(Concept {
                effective_time: EffectiveTime::new_unchecked(20260630),
                module_id: ext,
                ..concept(MI)
            });
            b.add_relationship(Relationship {
                effective_time: EffectiveTime::new_unchecked(20260630),
                module_id: ext,
                ..is_a(1, MI, ROOT)
            });
            b.add_module_dependency_member(dependency(10, ext, constants::CORE_MODULE, 20260630));
            b.add_concept(Concept {
                active: false,
                effective_time: EffectiveTime::new_unchecked(20260131),
                ..concept(constants::CORE_MODULE)
            });
            if let Some(v) = declared {
                b.add_module_versions([(constants::CORE_MODULE, EffectiveTime::new_unchecked(v))]);
            }
            b.build()
        };

        let store_no_decl = make_unchanged_module_store(None);
        assert_eq!(store_no_decl.module_version(constants::CORE_MODULE), None);
        let r_unverified = store_no_decl.validate();
        assert!(!r_unverified.is_clean());
        assert_eq!(r_unverified.issue_count(), 1);
        assert!(r_unverified.unsatisfied_module_dependencies.is_empty());
        assert_eq!(r_unverified.unverified_module_dependencies.len(), 1);

        // Overlay current vs old declaration via validate_with_module_versions,
        // including duplicate keys in both orders to verify max wins.
        let v_old = EffectiveTime::new_unchecked(20260131);
        let v_cur = EffectiveTime::new_unchecked(20260630);
        let r_current = store_no_decl.validate_with_module_versions([
            (constants::CORE_MODULE, v_old),
            (constants::CORE_MODULE, v_cur),
        ]);
        assert!(r_current.is_clean(), "{r_current:?}");
        let r_current_rev = store_no_decl.validate_with_module_versions([
            (constants::CORE_MODULE, v_cur),
            (constants::CORE_MODULE, v_old),
        ]);
        assert!(r_current_rev.is_clean(), "{r_current_rev:?}");

        let r_old_override =
            store_no_decl.validate_with_module_versions([(constants::CORE_MODULE, v_old)]);
        assert!(!r_old_override.is_clean());
        assert_eq!(r_old_override.unsatisfied_module_dependencies.len(), 1);
        assert!(r_old_override.unverified_module_dependencies.is_empty());

        let store_cur = make_unchanged_module_store(Some(20260630));
        assert_eq!(
            store_cur.module_version(constants::CORE_MODULE),
            Some(v_cur)
        );
        assert!(store_cur.validate().is_clean());

        let store_old = make_unchanged_module_store(Some(20260131));
        let r_old = store_old.validate();
        assert_eq!(r_old.unsatisfied_module_dependencies.len(), 1);
        assert!(r_old.unverified_module_dependencies.is_empty());

        // Builder add_module_version keeps the greater version regardless of call order.
        let mut order_a = SnapshotStore::builder();
        order_a
            .add_module_version(constants::CORE_MODULE, v_old)
            .add_module_version(constants::CORE_MODULE, v_cur);
        assert_eq!(
            order_a.build().module_version(constants::CORE_MODULE),
            Some(v_cur)
        );
        let mut order_b = SnapshotStore::builder();
        order_b
            .add_module_version(constants::CORE_MODULE, v_cur)
            .add_module_version(constants::CORE_MODULE, v_old);
        assert_eq!(
            order_b.build().module_version(constants::CORE_MODULE),
            Some(v_cur)
        );

        // Absent target module stays unsatisfied even with a declared version.
        let mut absent_with_decl = SnapshotStore::builder();
        absent_with_decl.add_concept(Concept {
            module_id: ext,
            ..concept(MI)
        });
        absent_with_decl.add_module_dependency_member(dependency(
            11,
            ext,
            constants::CORE_MODULE,
            20260630,
        ));
        absent_with_decl.add_module_version(constants::CORE_MODULE, v_cur);
        let r_absent = absent_with_decl.build().validate();
        assert_eq!(r_absent.unsatisfied_module_dependencies.len(), 1);
        assert!(r_absent.unverified_module_dependencies.is_empty());

        // Refset members and alternate identifiers also supply a target
        // module's loaded version (spec/08 rule 5).
        let mut refset_only = SnapshotStore::builder();
        refset_only.add_simple_member(snomed_rf2::refset::SimpleRefsetMember {
            core: snomed_rf2::refset::RefsetMemberCore {
                id: MemberId::from_u128(99),
                effective_time: EffectiveTime::new_unchecked(20250131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: ROOT,
                referenced_component_id: ROOT,
            },
        });
        refset_only.add_module_dependency_member(dependency(
            2,
            ext,
            constants::CORE_MODULE,
            20250131,
        ));
        assert!(refset_only
            .build()
            .validate()
            .unsatisfied_module_dependencies
            .is_empty());

        let mut alt_only = SnapshotStore::builder();
        alt_only.add_alternate_identifier(snomed_core::components::AlternateIdentifier {
            alternate_identifier: "ALT-1".to_string(),
            effective_time: EffectiveTime::new_unchecked(20250131),
            active: true,
            module_id: constants::CORE_MODULE,
            identifier_scheme_id: ROOT,
            referenced_component_id: ROOT,
        });
        alt_only.add_module_dependency_member(dependency(3, ext, constants::CORE_MODULE, 20250131));
        assert!(alt_only
            .build()
            .validate()
            .unsatisfied_module_dependencies
            .is_empty());

        // `is_clean` must detect a finding when only dangling destinations exist.
        let mut dest_only = SnapshotStore::builder();
        let src = SctId::compose(9301, ComponentType::Concept, None).unwrap();
        let missing = SctId::compose(9302, ComponentType::Concept, None).unwrap();
        dest_only.add_concept(concept(ROOT));
        dest_only.add_concept(concept(src));
        dest_only.add_relationship(is_a(1, src, ROOT));
        dest_only.add_relationship(Relationship {
            id: SctId::compose(9303, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: src,
            destination_id: missing,
            relationship_group: 0,
            type_id: SctId::compose(9304, ComponentType::Concept, None).unwrap(),
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let report = dest_only.build().validate();
        assert!(!report.is_clean());
        assert_eq!(report.issue_count(), 1);

        // `is_clean` when only cyclic_concepts is non-empty (both cycle nodes
        // still reach ROOT, so no dangling or rootless findings exist).
        let mut cycle_only = SnapshotStore::builder();
        cycle_only.add_concept(concept(ROOT));
        cycle_only.add_concept(concept(src));
        cycle_only.add_concept(concept(missing));
        cycle_only.add_relationship(is_a(10, src, ROOT));
        cycle_only.add_relationship(is_a(11, src, missing));
        cycle_only.add_relationship(is_a(12, missing, src));
        let cycle_report = cycle_only.build().validate();
        assert!(!cycle_report.is_clean());
        assert_eq!(cycle_report.cyclic_concepts, vec![src, missing]);
        assert!(cycle_report.rootless_concepts.is_empty());
    }
}

//! Snapshot store and builder.

mod validate;

pub use validate::ValidationReport;

use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet, VecDeque};

use snomed_core::components::{
    AlternateIdentifier, Concept, Description, Relationship, RelationshipConcreteValue,
};
use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_rf2::refset::{
    AssociationRefsetMember, AttributeValueRefsetMember, ComponentAnnotationRefsetMember,
    DescriptionTypeRefsetMember, ExtendedMapRefsetMember, LanguageRefsetMember,
    MemberAnnotationRefsetMember, ModuleDependencyRefsetMember, MrcmAttributeDomainRefsetMember,
    MrcmAttributeRangeRefsetMember, MrcmDomainRefsetMember, MrcmModuleScopeRefsetMember,
    OrderedAssociationRefsetMember, OrderedComponentRefsetMember, OwlExpressionRefsetMember,
    RefsetDescriptorRefsetMember, RefsetMember, RefsetMemberCore, SimpleMapRefsetMember,
    SimpleRefsetMember,
};

/// Accumulates RF2 rows (from any mix of Full, Snapshot, and Delta files)
/// and resolves each component to its latest version, per
/// `spec/09-versioning.md`: a row replaces the stored row for the same id
/// on a later date, with deterministic ties under spec/09 rule 5.
#[derive(Debug, Default)]
pub struct SnapshotStoreBuilder {
    concepts: HashMap<SctId, Concept>,
    descriptions: HashMap<SctId, Description>,
    relationships: HashMap<SctId, Relationship>,
    relationship_concrete_values: HashMap<SctId, RelationshipConcreteValue>,
    alternate_identifiers: HashMap<SctId, HashMap<String, AlternateIdentifier>>,
    module_versions: HashMap<SctId, EffectiveTime>,
    // Refset members, all keyed by member UUID (spec/08: versioning is
    // identical to components, keyed by the member UUID).
    simple_members: HashMap<MemberId, SimpleRefsetMember>,
    language_members: HashMap<MemberId, LanguageRefsetMember>,
    association_members: HashMap<MemberId, AssociationRefsetMember>,
    attribute_value_members: HashMap<MemberId, AttributeValueRefsetMember>,
    simple_map_members: HashMap<MemberId, SimpleMapRefsetMember>,
    extended_map_members: HashMap<MemberId, ExtendedMapRefsetMember>,
    owl_expression_members: HashMap<MemberId, OwlExpressionRefsetMember>,
    module_dependency_members: HashMap<MemberId, ModuleDependencyRefsetMember>,
    refset_descriptor_members: HashMap<MemberId, RefsetDescriptorRefsetMember>,
    description_type_members: HashMap<MemberId, DescriptionTypeRefsetMember>,
    mrcm_domain_members: HashMap<MemberId, MrcmDomainRefsetMember>,
    mrcm_attribute_domain_members: HashMap<MemberId, MrcmAttributeDomainRefsetMember>,
    mrcm_attribute_range_members: HashMap<MemberId, MrcmAttributeRangeRefsetMember>,
    mrcm_module_scope_members: HashMap<MemberId, MrcmModuleScopeRefsetMember>,
    ordered_component_members: HashMap<MemberId, OrderedComponentRefsetMember>,
    ordered_association_members: HashMap<MemberId, OrderedAssociationRefsetMember>,
    component_annotation_members: HashMap<MemberId, ComponentAnnotationRefsetMember>,
    member_annotation_members: HashMap<MemberId, MemberAnnotationRefsetMember>,
    /// Rows that contradicted another, with the date they share.
    contradictions: BTreeSet<(RowKey, u32)>,
}

/// Keeps the later of two rows contending for one slot, per spec/09 rules
/// 2 and 5.
///
/// The tie case is the subtle one: two rows with the *same* id and the
/// *same* `effectiveTime` but different content are contradictory input —
/// a real release never ships them, but nothing stops a caller from
/// loading two editions that disagree, or hand-building them. Keeping
/// whichever arrived first would make the store depend on arrival order,
/// which rule 3 forbids, so the tie is broken on the rows' own field
/// order: the greater row wins. The result is a pure function of the
/// *set* of rows, which is the strongest form of order independence and
/// the one a fuzzer can check.
///
/// Returns the date on which `value` contradicted the stored row, if it did:
/// the same date with different content.
fn upsert<K: std::hash::Hash + Eq, V: Ord, F: Fn(&V) -> u32>(
    map: &mut HashMap<K, V>,
    key: K,
    value: V,
    time_of: F,
) -> Option<u32> {
    match map.entry(key) {
        std::collections::hash_map::Entry::Vacant(e) => {
            e.insert(value);
            None
        }
        std::collections::hash_map::Entry::Occupied(mut e) => {
            let incoming = (time_of(&value), &value);
            let stored = (time_of(e.get()), e.get());
            let contradiction =
                (incoming.0 == stored.0 && incoming.1 != stored.1).then_some(incoming.0);
            if incoming > stored {
                e.insert(value);
            }
            contradiction
        }
    }
}

/// What two contradictory rows are rows of.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum RowKey {
    // One variant per component map: an id can name two types through this
    // API, and each type's contradictions are judged against its own row.
    Concept(SctId),
    Description(SctId),
    Relationship(SctId),
    ConcreteValue(SctId),
    Member(MemberId),
    AlternateIdentifier(SctId, String),
}

/// Generates a pair of `add_x`/`add_xs` methods for a refset member type
/// whose rows embed a `core: RefsetMemberCore` field, upserting by member
/// UUID per `spec/08-refset-files.md`.
macro_rules! refset_member_methods {
    ($add_one:ident, $add_many:ident, $field:ident, $ty:ty) => {
        pub fn $add_one(&mut self, row: $ty) -> &mut Self {
            let id = row.core.id;
            let contradiction = upsert(&mut self.$field, id, row, |m| {
                m.core.effective_time.as_u32()
            });
            self.note_contradiction(RowKey::Member(id), contradiction);
            self
        }

        pub fn $add_many(&mut self, rows: impl IntoIterator<Item = $ty>) -> &mut Self {
            rows.into_iter().for_each(|r| {
                self.$add_one(r);
            });
            self
        }
    };
}

/// Appends `row` to `key`'s group. Most groups only ever hold one row, and
/// `Vec::push` on an empty vector reserves room for four, so a new group
/// starts with room for exactly one (spec/09 rule 4).
pub(crate) fn push_grouped<K: std::hash::Hash + Eq, T>(
    groups: &mut HashMap<K, Vec<T>>,
    key: K,
    row: T,
) {
    groups
        .entry(key)
        .or_insert_with(|| Vec::with_capacity(1))
        .push(row);
}

/// Groups every refset member — active and inactive alike — by
/// `(refsetId, referencedComponentId)`, ordered by member UUID (spec/09
/// rule 6). Consumes `members` once into the all-inclusive grouping, so the
/// caller can borrow the result afterward (`active_only_group`) without a
/// second pass over the raw map.
fn group_by_refset_and_component<T>(
    members: HashMap<MemberId, T>,
    core_of: impl Fn(&T) -> &RefsetMemberCore,
) -> HashMap<(SctId, SctId), Vec<T>> {
    let mut grouped: HashMap<(SctId, SctId), Vec<T>> = HashMap::new();
    for member in members.into_values() {
        let core = core_of(&member);
        let key = (core.refset_id, core.referenced_component_id);
        push_grouped(&mut grouped, key, member);
    }
    // Members arrive in `HashMap` order, which differs between processes;
    // sorting by member UUID makes each group's order reproducible.
    for group in grouped.values_mut() {
        group.sort_by_key(|m| core_of(m).id);
        group.shrink_to_fit();
    }
    grouped
}

/// Derives an active-only grouping from an already-built all-inclusive one
/// (`group_by_refset_and_component`), so the sixteen existing per-type
/// accessors stay active-only and byte-for-byte unchanged (spec/09 rule 4)
/// while each type also gets full active-and-inactive retention for
/// `snomed-ecl`'s `{{ M ... }}` field filters (spec/10 rule 18) — decided
/// 2026-09-03, `plan.md`'s "Open decisions". This costs the active
/// subset's storage twice rather than changing the existing accessors'
/// `&[T]` return type into something that would have to filter (and
/// therefore allocate) on every call.
fn active_only_group<T: Clone>(
    all: &HashMap<(SctId, SctId), Vec<T>>,
    core_of: impl Fn(&T) -> &RefsetMemberCore,
) -> HashMap<(SctId, SctId), Vec<T>> {
    let mut active: HashMap<(SctId, SctId), Vec<T>> = HashMap::new();
    for (&key, rows) in all {
        let mut active_rows: Vec<T> = rows.iter().filter(|r| core_of(r).active).cloned().collect();
        if !active_rows.is_empty() {
            active_rows.shrink_to_fit();
            active.insert(key, active_rows);
        }
    }
    active
}

/// Generates the active-and-inactive counterpart of one of the sixteen
/// typed accessors on `SnapshotStore` (e.g. `association_members` ->
/// `association_member_rows`) — added 2026-09-03 (`plan.md`'s "Open
/// decisions") for `snomed-ecl`'s `{{ M ... }}` field filters (spec/10
/// rule 18), which need a member row's own type-specific columns
/// (`mapTarget`, `domainConstraint`, …), including inactive rows, unlike
/// every existing accessor. The type-specific counterpart to
/// `SnapshotStore::member_rows`, which reaches only the six columns every
/// refset type shares.
macro_rules! member_rows_accessor {
    ($name:ident, $ty:ty) => {
        pub fn $name(&self, refset_id: SctId, component_id: SctId) -> &[$ty] {
            self.$name
                .get(&(refset_id, component_id))
                .map(Vec::as_slice)
                .unwrap_or(&[])
        }
    };
}

/// Sorts and dedups every vector of a derived id index, so queries return
/// components in ascending id order rather than in `HashMap` order.
fn sort_index(index: &mut HashMap<SctId, Vec<SctId>>) {
    for ids in index.values_mut() {
        ids.sort_unstable();
        ids.dedup();
    }
}

/// A type contributes at most one row per UUID. A second occurrence therefore
/// means a cross-type conflict, even if one version is inactive (spec/09 rule 1).
fn find_conflicts<'a>(
    ids: impl Iterator<Item = &'a MemberId>,
    seen: &mut HashSet<&'a MemberId>,
    conflicts: &mut BTreeSet<MemberId>,
) {
    for id in ids {
        if !seen.insert(id) {
            conflicts.insert(*id);
        }
    }
}

fn member_version<T: RefsetMember>(
    rows: &HashMap<MemberId, T>,
    id: &MemberId,
    kind: &'static str,
) -> Option<(EffectiveTime, &'static str)> {
    rows.get(id).map(|row| (row.core().effective_time, kind))
}

/// Folds one refset type's members into the type-erased, active-and-inactive
/// `member_rows` index (spec/09 rule 4's second index): every member's
/// shared six columns, keyed by `(refsetId, referencedComponentId)`,
/// regardless of the type-specific columns the caller's `T` also carries.
/// Borrows rather than consumes `members`, so this runs before the
/// existing per-type reduction/grouping below, which still needs the map.
fn collect_member_rows<T: RefsetMember>(
    members: &HashMap<MemberId, T>,
    into: &mut HashMap<(SctId, SctId), Vec<RefsetMemberCore>>,
) {
    for member in members.values() {
        let core = member.core();
        let key = (core.refset_id, core.referenced_component_id);
        push_grouped(into, key, core.clone());
    }
}

impl SnapshotStoreBuilder {
    pub fn new() -> Self {
        Self::default()
    }

    fn note_contradiction(&mut self, key: RowKey, on: Option<u32>) {
        if let Some(date) = on {
            self.contradictions.insert((key, date));
        }
    }

    pub fn add_concept(&mut self, row: Concept) -> &mut Self {
        let id = row.id;
        let contradiction = upsert(&mut self.concepts, id, row, |c| c.effective_time.as_u32());
        self.note_contradiction(RowKey::Concept(id), contradiction);
        self
    }

    pub fn add_description(&mut self, row: Description) -> &mut Self {
        let id = row.id;
        let contradiction = upsert(&mut self.descriptions, id, row, |d| {
            d.effective_time.as_u32()
        });
        self.note_contradiction(RowKey::Description(id), contradiction);
        self
    }

    pub fn add_relationship(&mut self, row: Relationship) -> &mut Self {
        let id = row.id;
        let contradiction = upsert(&mut self.relationships, id, row, |r| {
            r.effective_time.as_u32()
        });
        self.note_contradiction(RowKey::Relationship(id), contradiction);
        self
    }

    pub fn add_relationship_concrete_value(&mut self, row: RelationshipConcreteValue) -> &mut Self {
        let id = row.id;
        let contradiction = upsert(&mut self.relationship_concrete_values, id, row, |r| {
            r.effective_time.as_u32()
        });
        self.note_contradiction(RowKey::ConcreteValue(id), contradiction);
        self
    }

    /// Adds an RF2 Identifier row, resolving versions by its composite
    /// `(identifierSchemeId, alternateIdentifier)` identity
    /// (spec/07-identifier-file.md rule 2).
    pub fn add_alternate_identifier(&mut self, row: AlternateIdentifier) -> &mut Self {
        let scheme = row.identifier_scheme_id;
        let by_id = self.alternate_identifiers.entry(scheme).or_default();
        let key = row.alternate_identifier.clone();
        let contradiction = upsert(by_id, key.clone(), row, |identifier| {
            identifier.effective_time.as_u32()
        });
        self.note_contradiction(RowKey::AlternateIdentifier(scheme, key), contradiction);
        self
    }

    /// Records an authoritative loaded version for `module_id` (spec/08 rule 5).
    /// When called more than once for the same module, the greater version wins
    /// regardless of call order (spec/09 rule 3).
    pub fn add_module_version(&mut self, module_id: SctId, version: EffectiveTime) -> &mut Self {
        self.module_versions
            .entry(module_id)
            .and_modify(|existing| {
                if version > *existing {
                    *existing = version;
                }
            })
            .or_insert(version);
        self
    }

    /// Records authoritative loaded versions for multiple modules (spec/08
    /// rule 5).
    pub fn add_module_versions(
        &mut self,
        versions: impl IntoIterator<Item = (SctId, EffectiveTime)>,
    ) -> &mut Self {
        versions.into_iter().for_each(|(module_id, version)| {
            self.add_module_version(module_id, version);
        });
        self
    }

    refset_member_methods!(
        add_simple_member,
        add_simple_members,
        simple_members,
        SimpleRefsetMember
    );
    refset_member_methods!(
        add_language_member,
        add_language_members,
        language_members,
        LanguageRefsetMember
    );
    refset_member_methods!(
        add_association_member,
        add_association_members,
        association_members,
        AssociationRefsetMember
    );
    refset_member_methods!(
        add_attribute_value_member,
        add_attribute_value_members,
        attribute_value_members,
        AttributeValueRefsetMember
    );
    refset_member_methods!(
        add_simple_map_member,
        add_simple_map_members,
        simple_map_members,
        SimpleMapRefsetMember
    );
    refset_member_methods!(
        add_extended_map_member,
        add_extended_map_members,
        extended_map_members,
        ExtendedMapRefsetMember
    );
    refset_member_methods!(
        add_owl_expression_member,
        add_owl_expression_members,
        owl_expression_members,
        OwlExpressionRefsetMember
    );
    refset_member_methods!(
        add_module_dependency_member,
        add_module_dependency_members,
        module_dependency_members,
        ModuleDependencyRefsetMember
    );
    refset_member_methods!(
        add_refset_descriptor_member,
        add_refset_descriptor_members,
        refset_descriptor_members,
        RefsetDescriptorRefsetMember
    );
    refset_member_methods!(
        add_description_type_member,
        add_description_type_members,
        description_type_members,
        DescriptionTypeRefsetMember
    );
    refset_member_methods!(
        add_mrcm_domain_member,
        add_mrcm_domain_members,
        mrcm_domain_members,
        MrcmDomainRefsetMember
    );
    refset_member_methods!(
        add_mrcm_attribute_domain_member,
        add_mrcm_attribute_domain_members,
        mrcm_attribute_domain_members,
        MrcmAttributeDomainRefsetMember
    );
    refset_member_methods!(
        add_mrcm_attribute_range_member,
        add_mrcm_attribute_range_members,
        mrcm_attribute_range_members,
        MrcmAttributeRangeRefsetMember
    );
    refset_member_methods!(
        add_mrcm_module_scope_member,
        add_mrcm_module_scope_members,
        mrcm_module_scope_members,
        MrcmModuleScopeRefsetMember
    );
    refset_member_methods!(
        add_ordered_component_member,
        add_ordered_component_members,
        ordered_component_members,
        OrderedComponentRefsetMember
    );
    refset_member_methods!(
        add_ordered_association_member,
        add_ordered_association_members,
        ordered_association_members,
        OrderedAssociationRefsetMember
    );
    refset_member_methods!(
        add_component_annotation_member,
        add_component_annotation_members,
        component_annotation_members,
        ComponentAnnotationRefsetMember
    );
    refset_member_methods!(
        add_member_annotation_member,
        add_member_annotation_members,
        member_annotation_members,
        MemberAnnotationRefsetMember
    );

    pub fn add_concepts(&mut self, rows: impl IntoIterator<Item = Concept>) -> &mut Self {
        rows.into_iter().for_each(|r| {
            self.add_concept(r);
        });
        self
    }

    pub fn add_descriptions(&mut self, rows: impl IntoIterator<Item = Description>) -> &mut Self {
        rows.into_iter().for_each(|r| {
            self.add_description(r);
        });
        self
    }

    pub fn add_relationships(&mut self, rows: impl IntoIterator<Item = Relationship>) -> &mut Self {
        rows.into_iter().for_each(|r| {
            self.add_relationship(r);
        });
        self
    }

    pub fn add_relationship_concrete_values(
        &mut self,
        rows: impl IntoIterator<Item = RelationshipConcreteValue>,
    ) -> &mut Self {
        rows.into_iter().for_each(|r| {
            self.add_relationship_concrete_value(r);
        });
        self
    }

    pub fn add_alternate_identifiers(
        &mut self,
        rows: impl IntoIterator<Item = AlternateIdentifier>,
    ) -> &mut Self {
        rows.into_iter().for_each(|row| {
            self.add_alternate_identifier(row);
        });
        self
    }

    /// Freezes the builder into a queryable store, computing the derived
    /// indexes of `spec/09-versioning.md`.
    pub fn build(mut self) -> SnapshotStore {
        // Resolve cross-type UUIDs before building any typed or shared index.
        // The temporary set holds only references. Only conflicting UUIDs
        // need date and type comparisons, or a lookup in another map.
        let mut member_rows = HashMap::new();
        let mut contradictory_member_ids = BTreeSet::new();
        macro_rules! resolve_members {
            ($($field:ident => $ty:ident),+ $(,)?) => {{
                let mut conflicts = BTreeSet::new();
                let mut seen = HashSet::new();
                $(find_conflicts(self.$field.keys(), &mut seen, &mut conflicts);)+
                drop(seen);
                for id in &conflicts {
                    let versions = [$(member_version(&self.$field, id, stringify!($ty))),+];
                    if let Some((_, winner)) = versions.into_iter().flatten().max() {
                        $(if winner != stringify!($ty) {
                            self.$field.remove(id);
                        })+
                    }
                }
                $(collect_member_rows(&self.$field, &mut member_rows);)+
                // A contradiction counts only if the date it happened on is
                // the one that won, so the answer ignores arrival order.
                for (key, date) in &self.contradictions {
                    if let RowKey::Member(id) = key {
                        let winners = [$(member_version(&self.$field, id, stringify!($ty))),+];
                        if winners.into_iter().flatten().any(|(time, _)| time.as_u32() == *date) {
                            contradictory_member_ids.insert(*id);
                        }
                    }
                }
                conflicts.into_iter().collect()
            }};
        }
        let conflicting_member_ids = resolve_members! {
            simple_members => SimpleRefsetMember,
            language_members => LanguageRefsetMember,
            association_members => AssociationRefsetMember,
            attribute_value_members => AttributeValueRefsetMember,
            simple_map_members => SimpleMapRefsetMember,
            extended_map_members => ExtendedMapRefsetMember,
            owl_expression_members => OwlExpressionRefsetMember,
            module_dependency_members => ModuleDependencyRefsetMember,
            refset_descriptor_members => RefsetDescriptorRefsetMember,
            description_type_members => DescriptionTypeRefsetMember,
            mrcm_domain_members => MrcmDomainRefsetMember,
            mrcm_attribute_domain_members => MrcmAttributeDomainRefsetMember,
            mrcm_attribute_range_members => MrcmAttributeRangeRefsetMember,
            mrcm_module_scope_members => MrcmModuleScopeRefsetMember,
            ordered_component_members => OrderedComponentRefsetMember,
            ordered_association_members => OrderedAssociationRefsetMember,
            component_annotation_members => ComponentAnnotationRefsetMember,
            member_annotation_members => MemberAnnotationRefsetMember,
        };
        // Deterministic order within a pair (spec/09 rule 6): ascending by
        // member UUID, same key `group_by_refset_and_component` sorts by.
        for rows in member_rows.values_mut() {
            rows.sort_by_key(|r| r.id);
            rows.shrink_to_fit();
        }
        // The candidate-set companion index: every component with at
        // least one row (active or inactive) in a refset, ascending —
        // `member_rows`'s key set, grouped by refset id.
        let mut member_components: BTreeMap<SctId, Vec<SctId>> = BTreeMap::new();
        for &(refset_id, component_id) in member_rows.keys() {
            member_components
                .entry(refset_id)
                .or_default()
                .push(component_id);
        }
        for components in member_components.values_mut() {
            components.sort_unstable();
        }
        // The reverse of `member_components`, restricted to Concept
        // referenced components (mirroring `refsets_containing`'s own
        // concept-only scope, spec/10 rule 17 — `^R` is defined only over
        // refsets whose referenced components are concepts). Unlike
        // `refsets_containing`, this is active-*and*-inactive: it backs
        // `^R X {{ M ... }}` (spec/10 rule 18), which — like `^ X {{ M
        // active = false }}` before it — needs a row `refsets_containing`
        // has already dropped.
        let mut member_refsets: BTreeMap<SctId, Vec<SctId>> = BTreeMap::new();
        for &(refset_id, component_id) in member_rows.keys() {
            if component_id.component_type() == Some(ComponentType::Concept) {
                member_refsets
                    .entry(component_id)
                    .or_default()
                    .push(refset_id);
            }
        }
        for refsets in member_refsets.values_mut() {
            refsets.sort_unstable();
            refsets.dedup();
        }

        let mut descriptions_by_concept: HashMap<SctId, Vec<SctId>> = HashMap::new();
        for d in self.descriptions.values() {
            descriptions_by_concept
                .entry(d.concept_id)
                .or_default()
                .push(d.id);
        }
        // Every index below is filled by iterating a `HashMap`, whose order
        // varies between processes. Sorting makes each index — and therefore
        // every query built on it — deterministic, which spec/09's
        // order-independence rule demands of results, not just of which
        // version wins.
        sort_index(&mut descriptions_by_concept);

        let mut relationships_by_source: HashMap<SctId, Vec<SctId>> = HashMap::new();
        let mut relationships_by_destination: HashMap<SctId, Vec<SctId>> = HashMap::new();
        let mut parents: HashMap<SctId, Vec<SctId>> = HashMap::new();
        let mut children: HashMap<SctId, Vec<SctId>> = HashMap::new();
        for r in self.relationships.values() {
            relationships_by_source
                .entry(r.source_id)
                .or_default()
                .push(r.id);
            relationships_by_destination
                .entry(r.destination_id)
                .or_default()
                .push(r.id);
            // Hierarchy edges: active, inferred, |is a|.
            if r.active && r.is_is_a() && r.is_inferred() {
                parents
                    .entry(r.source_id)
                    .or_default()
                    .push(r.destination_id);
                children
                    .entry(r.destination_id)
                    .or_default()
                    .push(r.source_id);
            }
        }
        sort_index(&mut relationships_by_source);
        sort_index(&mut relationships_by_destination);
        sort_index(&mut parents);
        sort_index(&mut children);

        let mut relationship_concrete_values_by_source: HashMap<SctId, Vec<SctId>> = HashMap::new();
        for r in self.relationship_concrete_values.values() {
            relationship_concrete_values_by_source
                .entry(r.source_id)
                .or_default()
                .push(r.id);
        }
        sort_index(&mut relationship_concrete_values_by_source);

        let mut contradictory_component_ids = BTreeSet::new();
        let mut contradictory_alternate_identifiers = BTreeSet::new();
        for (key, date) in &self.contradictions {
            let on_date = |time: Option<EffectiveTime>| time.is_some_and(|t| t.as_u32() == *date);
            match key {
                RowKey::Concept(id) => {
                    if on_date(self.concepts.get(id).map(|c| c.effective_time)) {
                        contradictory_component_ids.insert(*id);
                    }
                }
                RowKey::Description(id) => {
                    if on_date(self.descriptions.get(id).map(|d| d.effective_time)) {
                        contradictory_component_ids.insert(*id);
                    }
                }
                RowKey::Relationship(id) => {
                    if on_date(self.relationships.get(id).map(|r| r.effective_time)) {
                        contradictory_component_ids.insert(*id);
                    }
                }
                RowKey::ConcreteValue(id) => {
                    let kept = self.relationship_concrete_values.get(id);
                    if on_date(kept.map(|r| r.effective_time)) {
                        contradictory_component_ids.insert(*id);
                    }
                }
                RowKey::AlternateIdentifier(scheme, code) => {
                    let winner = self
                        .alternate_identifiers
                        .get(scheme)
                        .and_then(|by_code| by_code.get(code));
                    if winner.is_some_and(|row| row.effective_time.as_u32() == *date) {
                        contradictory_alternate_identifiers.insert((*scheme, code.clone()));
                    }
                }
                RowKey::Member(_) => {}
            }
        }

        // Acceptability by (language refset, description id), active members
        // only. Well-formed data has at most one member per pair, but nothing
        // in RF2 guarantees it; when two members collide, the later
        // `effectiveTime` wins and the member UUID breaks a remaining tie, so
        // the answer never depends on `HashMap` iteration order.
        let mut resolved: HashMap<(SctId, SctId), (EffectiveTime, MemberId, SctId)> =
            HashMap::new();
        for m in self.language_members.values() {
            if !m.core.active {
                continue;
            }
            let key = (m.core.refset_id, m.core.referenced_component_id);
            let candidate = (m.core.effective_time, m.core.id, m.acceptability_id);
            resolved
                .entry(key)
                .and_modify(|stored| *stored = std::cmp::max(*stored, candidate))
                .or_insert(candidate);
        }
        let acceptability: HashMap<(SctId, SctId), SctId> = resolved
            .into_iter()
            .map(|(key, (_, _, acceptability_id))| (key, acceptability_id))
            .collect();

        let simple_members: HashSet<(SctId, SctId)> = self
            .simple_members
            .into_values()
            .filter(|m| m.core.active)
            .map(|m| (m.core.refset_id, m.core.referenced_component_id))
            .collect();

        // Each of the sixteen typed refset kinds below gets both an
        // active-and-inactive grouping (`..._member_rows`, new 2026-09-03 —
        // `plan.md`'s "Open decisions") and the existing active-only one
        // (unchanged name and behavior) derived from it, rather than a
        // second scan of the raw builder map.
        macro_rules! grouped_with_inactive {
            ($field:ident) => {{
                let all = group_by_refset_and_component(self.$field, |m| &m.core);
                let active = active_only_group(&all, |m| &m.core);
                (all, active)
            }};
        }

        let (association_member_rows, association_members) =
            grouped_with_inactive!(association_members);
        // The reverse of the association index: `(refsetId, targetId) ->
        // the components whose association points there`. Historical
        // associations are written on the *inactive* component ("this was
        // replaced by that"), so the question a migration actually asks —
        // "what did this active concept replace?" — reads the other way
        // and had no index at all. Association refsets are small (tens of
        // thousands of rows in a release), so this costs little.
        let mut association_sources: HashMap<(SctId, SctId), Vec<SctId>> = HashMap::new();
        for ((refset_id, component_id), members) in &association_members {
            for member in members {
                association_sources
                    .entry((*refset_id, member.target_component_id))
                    .or_default()
                    .push(*component_id);
            }
        }
        for sources in association_sources.values_mut() {
            sources.sort_unstable();
            sources.dedup();
        }
        let (attribute_value_member_rows, attribute_value_members) =
            grouped_with_inactive!(attribute_value_members);
        let (simple_map_member_rows, simple_map_members) =
            grouped_with_inactive!(simple_map_members);
        let (extended_map_member_rows, extended_map_members) =
            grouped_with_inactive!(extended_map_members);
        let (owl_expression_member_rows, owl_expression_members) =
            grouped_with_inactive!(owl_expression_members);
        let (module_dependency_member_rows, module_dependency_members) =
            grouped_with_inactive!(module_dependency_members);
        let (refset_descriptor_member_rows, refset_descriptor_members) =
            grouped_with_inactive!(refset_descriptor_members);
        let (description_type_member_rows, description_type_members) =
            grouped_with_inactive!(description_type_members);
        let (mrcm_domain_member_rows, mrcm_domain_members) =
            grouped_with_inactive!(mrcm_domain_members);
        let (mrcm_attribute_domain_member_rows, mrcm_attribute_domain_members) =
            grouped_with_inactive!(mrcm_attribute_domain_members);
        let (mrcm_attribute_range_member_rows, mrcm_attribute_range_members) =
            grouped_with_inactive!(mrcm_attribute_range_members);
        let (mrcm_module_scope_member_rows, mrcm_module_scope_members) =
            grouped_with_inactive!(mrcm_module_scope_members);
        let (ordered_component_member_rows, ordered_component_members) =
            grouped_with_inactive!(ordered_component_members);
        let (ordered_association_member_rows, ordered_association_members) =
            grouped_with_inactive!(ordered_association_members);
        let (component_annotation_member_rows, component_annotation_members) =
            grouped_with_inactive!(component_annotation_members);
        let (member_annotation_member_rows, member_annotation_members) =
            grouped_with_inactive!(member_annotation_members);

        // Unified (refsetId -> referencedComponentIds) membership, spanning
        // every refset type: RF2 "membership" is refsetId +
        // referencedComponentId + active, independent of the refset's
        // structural pattern (spec/08). Built from each type's already-
        // filtered-to-active grouping keys, so this stays in sync with the
        // per-type indexes above by construction.
        let mut refset_memberships: BTreeMap<SctId, Vec<SctId>> = BTreeMap::new();
        for &(refset_id, component_id) in simple_members
            .iter()
            .chain(association_members.keys())
            .chain(attribute_value_members.keys())
            .chain(simple_map_members.keys())
            .chain(extended_map_members.keys())
            .chain(owl_expression_members.keys())
            .chain(module_dependency_members.keys())
            .chain(refset_descriptor_members.keys())
            .chain(description_type_members.keys())
            .chain(mrcm_domain_members.keys())
            .chain(mrcm_attribute_domain_members.keys())
            .chain(mrcm_attribute_range_members.keys())
            .chain(mrcm_module_scope_members.keys())
            .chain(ordered_component_members.keys())
            .chain(ordered_association_members.keys())
            .chain(component_annotation_members.keys())
            .chain(member_annotation_members.keys())
            .chain(acceptability.keys())
        {
            refset_memberships
                .entry(refset_id)
                .or_default()
                .push(component_id);
        }
        // Several rows, of one type or several, can name the same component.
        for components in refset_memberships.values_mut() {
            components.sort_unstable();
            components.dedup();
        }

        let mut refsets_by_concept: HashMap<SctId, Vec<SctId>> = HashMap::new();
        for (refset_id, components) in &refset_memberships {
            for component_id in components {
                if component_id.component_type() == Some(ComponentType::Concept) {
                    refsets_by_concept
                        .entry(*component_id)
                        .or_default()
                        .push(*refset_id);
                }
            }
        }
        let mut concept_ids: Vec<SctId> = self.concepts.keys().copied().collect();
        concept_ids.sort_unstable();

        SnapshotStore {
            concept_ids,
            member_rows,
            conflicting_member_ids,
            contradictory_component_ids: contradictory_component_ids.into_iter().collect(),
            contradictory_member_ids: contradictory_member_ids.into_iter().collect(),
            contradictory_alternate_identifiers: contradictory_alternate_identifiers
                .into_iter()
                .collect(),
            member_components,
            member_refsets,
            concepts: self.concepts,
            descriptions: self.descriptions,
            relationships: self.relationships,
            relationship_concrete_values: self.relationship_concrete_values,
            alternate_identifiers: self.alternate_identifiers,
            module_versions: self.module_versions,
            descriptions_by_concept,
            relationships_by_source,
            relationships_by_destination,
            relationship_concrete_values_by_source,
            parents,
            children,
            acceptability,
            language_members: self.language_members,
            refset_memberships,
            refsets_by_concept,
            association_members,
            association_member_rows,
            association_sources,
            attribute_value_members,
            attribute_value_member_rows,
            simple_map_members,
            simple_map_member_rows,
            extended_map_members,
            extended_map_member_rows,
            owl_expression_members,
            owl_expression_member_rows,
            module_dependency_members,
            module_dependency_member_rows,
            refset_descriptor_members,
            refset_descriptor_member_rows,
            description_type_members,
            description_type_member_rows,
            mrcm_domain_members,
            mrcm_domain_member_rows,
            mrcm_attribute_domain_members,
            mrcm_attribute_domain_member_rows,
            mrcm_attribute_range_members,
            mrcm_attribute_range_member_rows,
            mrcm_module_scope_members,
            mrcm_module_scope_member_rows,
            ordered_component_members,
            ordered_component_member_rows,
            ordered_association_members,
            ordered_association_member_rows,
            component_annotation_members,
            component_annotation_member_rows,
            member_annotation_members,
            member_annotation_member_rows,
        }
    }
}

/// A queryable snapshot: exactly one (latest) version per component.
#[derive(Debug)]
pub struct SnapshotStore {
    conflicting_member_ids: Vec<MemberId>,
    /// Findings for [`Self::validate`] (spec/09 rule 5), each ascending.
    contradictory_component_ids: Vec<SctId>,
    contradictory_member_ids: Vec<MemberId>,
    contradictory_alternate_identifiers: Vec<(SctId, String)>,
    /// Every refset member's shared six columns (`RefsetMemberCore`),
    /// active *and* inactive, across all eighteen refset types, keyed by
    /// `(refsetId, referencedComponentId)`. Unlike every other
    /// refset-member field below, not active-only, and not type-specific
    /// — see [`Self::member_rows`].
    member_rows: HashMap<(SctId, SctId), Vec<RefsetMemberCore>>,
    /// `member_rows`'s key set, grouped by refset id: every component
    /// with at least one row (active or inactive) in a refset, ascending.
    member_components: BTreeMap<SctId, Vec<SctId>>,
    /// The reverse of `member_components`, restricted to Concept
    /// referenced components: every refset with at least one row (active
    /// or inactive) referencing this concept, ascending. See
    /// [`Self::member_refsets`].
    member_refsets: BTreeMap<SctId, Vec<SctId>>,
    concepts: HashMap<SctId, Concept>,
    /// The keys of `concepts`, ascending, so iterating them is
    /// deterministic (spec/09 rule 6).
    concept_ids: Vec<SctId>,
    descriptions: HashMap<SctId, Description>,
    relationships: HashMap<SctId, Relationship>,
    relationship_concrete_values: HashMap<SctId, RelationshipConcreteValue>,
    alternate_identifiers: HashMap<SctId, HashMap<String, AlternateIdentifier>>,
    module_versions: HashMap<SctId, EffectiveTime>,
    descriptions_by_concept: HashMap<SctId, Vec<SctId>>,
    relationships_by_source: HashMap<SctId, Vec<SctId>>,
    relationships_by_destination: HashMap<SctId, Vec<SctId>>,
    relationship_concrete_values_by_source: HashMap<SctId, Vec<SctId>>,
    /// Active inferred IS-A edges: child -> parents.
    parents: HashMap<SctId, Vec<SctId>>,
    /// Active inferred IS-A edges: parent -> children.
    children: HashMap<SctId, Vec<SctId>>,
    /// (language refset id, description id) -> acceptability id.
    acceptability: HashMap<(SctId, SctId), SctId>,
    /// The resolved language refset rows, for [`Self::language_member`].
    language_members: HashMap<MemberId, LanguageRefsetMember>,
    /// Active refset memberships, any refset type: refsetId ->
    /// referencedComponentIds (spec/08: membership is refsetId +
    /// referencedComponentId + active, independent of refset pattern).
    refset_memberships: BTreeMap<SctId, Vec<SctId>>,
    /// The reverse of `refset_memberships`, restricted to referenced
    /// components in the Concept partition: conceptId -> the refsets with
    /// an active member referencing it, ascending.
    ///
    /// Concept-only is not an optimization that happens to be convenient
    /// — it is the scope of the question. ECL's `^R` is defined only over
    /// "reference sets whose referenced components are concepts"
    /// (spec/10 rule 17), and the excluded rows are precisely the
    /// Language refsets' millions of description memberships, which no
    /// caller can ask about through this index anyway.
    refsets_by_concept: HashMap<SctId, Vec<SctId>>,
    association_members: HashMap<(SctId, SctId), Vec<AssociationRefsetMember>>,
    /// (refsetId, targetComponentId) -> components whose association in
    /// that refset points at the target. The reverse of
    /// `association_members`.
    association_sources: HashMap<(SctId, SctId), Vec<SctId>>,
    attribute_value_members: HashMap<(SctId, SctId), Vec<AttributeValueRefsetMember>>,
    simple_map_members: HashMap<(SctId, SctId), Vec<SimpleMapRefsetMember>>,
    extended_map_members: HashMap<(SctId, SctId), Vec<ExtendedMapRefsetMember>>,
    owl_expression_members: HashMap<(SctId, SctId), Vec<OwlExpressionRefsetMember>>,
    module_dependency_members: HashMap<(SctId, SctId), Vec<ModuleDependencyRefsetMember>>,
    refset_descriptor_members: HashMap<(SctId, SctId), Vec<RefsetDescriptorRefsetMember>>,
    description_type_members: HashMap<(SctId, SctId), Vec<DescriptionTypeRefsetMember>>,
    mrcm_domain_members: HashMap<(SctId, SctId), Vec<MrcmDomainRefsetMember>>,
    mrcm_attribute_domain_members: HashMap<(SctId, SctId), Vec<MrcmAttributeDomainRefsetMember>>,
    mrcm_attribute_range_members: HashMap<(SctId, SctId), Vec<MrcmAttributeRangeRefsetMember>>,
    mrcm_module_scope_members: HashMap<(SctId, SctId), Vec<MrcmModuleScopeRefsetMember>>,
    ordered_component_members: HashMap<(SctId, SctId), Vec<OrderedComponentRefsetMember>>,
    ordered_association_members: HashMap<(SctId, SctId), Vec<OrderedAssociationRefsetMember>>,
    component_annotation_members: HashMap<(SctId, SctId), Vec<ComponentAnnotationRefsetMember>>,
    member_annotation_members: HashMap<(SctId, SctId), Vec<MemberAnnotationRefsetMember>>,
    // The active-and-inactive counterpart of each of the sixteen typed
    // maps above, added 2026-09-03 (`plan.md`'s "Open decisions") for
    // `snomed-ecl`'s `{{ M ... }}` field filters (spec/10 rule 18), which
    // need a member row's own type-specific columns (e.g. `mapTarget`),
    // including inactive rows, the same reason `member_rows` exists for
    // the shared `RefsetMemberCore` columns. Each accessor built on one of
    // these is documented at the accessor, not here.
    association_member_rows: HashMap<(SctId, SctId), Vec<AssociationRefsetMember>>,
    attribute_value_member_rows: HashMap<(SctId, SctId), Vec<AttributeValueRefsetMember>>,
    simple_map_member_rows: HashMap<(SctId, SctId), Vec<SimpleMapRefsetMember>>,
    extended_map_member_rows: HashMap<(SctId, SctId), Vec<ExtendedMapRefsetMember>>,
    owl_expression_member_rows: HashMap<(SctId, SctId), Vec<OwlExpressionRefsetMember>>,
    module_dependency_member_rows: HashMap<(SctId, SctId), Vec<ModuleDependencyRefsetMember>>,
    refset_descriptor_member_rows: HashMap<(SctId, SctId), Vec<RefsetDescriptorRefsetMember>>,
    description_type_member_rows: HashMap<(SctId, SctId), Vec<DescriptionTypeRefsetMember>>,
    mrcm_domain_member_rows: HashMap<(SctId, SctId), Vec<MrcmDomainRefsetMember>>,
    mrcm_attribute_domain_member_rows:
        HashMap<(SctId, SctId), Vec<MrcmAttributeDomainRefsetMember>>,
    mrcm_attribute_range_member_rows: HashMap<(SctId, SctId), Vec<MrcmAttributeRangeRefsetMember>>,
    mrcm_module_scope_member_rows: HashMap<(SctId, SctId), Vec<MrcmModuleScopeRefsetMember>>,
    ordered_component_member_rows: HashMap<(SctId, SctId), Vec<OrderedComponentRefsetMember>>,
    ordered_association_member_rows: HashMap<(SctId, SctId), Vec<OrderedAssociationRefsetMember>>,
    component_annotation_member_rows: HashMap<(SctId, SctId), Vec<ComponentAnnotationRefsetMember>>,
    member_annotation_member_rows: HashMap<(SctId, SctId), Vec<MemberAnnotationRefsetMember>>,
}

impl SnapshotStore {
    pub fn builder() -> SnapshotStoreBuilder {
        SnapshotStoreBuilder::new()
    }

    // -- Components -----------------------------------------------------

    pub fn concept(&self, id: SctId) -> Option<&Concept> {
        self.concepts.get(&id)
    }

    pub fn description(&self, id: SctId) -> Option<&Description> {
        self.descriptions.get(&id)
    }

    pub fn relationship(&self, id: SctId) -> Option<&Relationship> {
        self.relationships.get(&id)
    }

    pub fn relationship_concrete_value(&self, id: SctId) -> Option<&RelationshipConcreteValue> {
        self.relationship_concrete_values.get(&id)
    }

    /// The latest row for an alternate identifier, including an inactive
    /// row (spec/07-identifier-file.md rule 3).
    pub fn alternate_identifier(
        &self,
        identifier_scheme_id: SctId,
        alternate_identifier: &str,
    ) -> Option<&AlternateIdentifier> {
        self.alternate_identifiers
            .get(&identifier_scheme_id)
            .and_then(|by_id| by_id.get(alternate_identifier))
    }

    /// Resolves an active alternate identifier to its SNOMED CT component.
    /// Unknown and inactive identifiers return `None`
    /// (spec/07-identifier-file.md rule 3).
    pub fn resolve_alternate_identifier(
        &self,
        identifier_scheme_id: SctId,
        alternate_identifier: &str,
    ) -> Option<SctId> {
        self.alternate_identifier(identifier_scheme_id, alternate_identifier)
            .filter(|row| row.active)
            .map(|row| row.referenced_component_id)
    }

    /// True when the concept exists and its latest version is active.
    pub fn is_active(&self, id: SctId) -> bool {
        self.concepts.get(&id).map(|c| c.active).unwrap_or(false)
    }

    /// Authoritative version declared for `module_id` on the builder, if any
    /// (spec/08 rule 5).
    pub fn module_version(&self, module_id: SctId) -> Option<EffectiveTime> {
        self.module_versions.get(&module_id).copied()
    }

    pub fn concept_count(&self) -> usize {
        self.concepts.len()
    }

    /// Every concept, in ascending id order (spec/09 rule 6).
    pub fn concepts(&self) -> impl Iterator<Item = &Concept> {
        self.concept_ids
            .iter()
            .filter_map(|id| self.concepts.get(id))
    }

    /// The active concepts, in ascending id order (spec/09 rule 6).
    pub fn active_concepts(&self) -> impl Iterator<Item = &Concept> {
        self.concepts().filter(|c| c.active)
    }

    // -- Descriptions ------------------------------------------------------

    /// All (latest-version) descriptions of a concept, in ascending
    /// description id order (spec/09-versioning.md rule 6).
    pub fn descriptions_of(&self, concept_id: SctId) -> impl Iterator<Item = &Description> {
        self.descriptions_by_concept
            .get(&concept_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.descriptions.get(id))
    }

    /// The active fully specified name of a concept. A concept can have one
    /// per language (spec/06); this returns the one with the lowest
    /// description id. To choose by language, filter
    /// [`descriptions_of`](Self::descriptions_of) by `language_code` or
    /// [`acceptability`](Self::acceptability).
    pub fn fsn(&self, concept_id: SctId) -> Option<&Description> {
        self.descriptions_of(concept_id)
            .find(|d| d.active && d.is_fsn())
    }

    /// The active synonym marked preferred in the given language refset
    /// (e.g. [`constants::US_ENGLISH_LANGUAGE_REFSET`]).
    pub fn preferred_term(
        &self,
        concept_id: SctId,
        language_refset_id: SctId,
    ) -> Option<&Description> {
        self.descriptions_of(concept_id).find(|d| {
            d.active
                && d.is_synonym()
                && self.acceptability.get(&(language_refset_id, d.id))
                    == Some(&constants::PREFERRED)
        })
    }

    /// The `acceptabilityId` (e.g. [`constants::PREFERRED`] /
    /// [`constants::ACCEPTABLE`]) of `description_id` in
    /// `language_refset_id`, or `None` if that description isn't an
    /// active member of that language refset. Exposes the same index
    /// `preferred_term` uses internally, for callers (e.g. `snomed-fhir`'s
    /// `$lookup`) that need acceptability for *every* description of a
    /// concept, not just which one is preferred.
    pub fn acceptability(&self, language_refset_id: SctId, description_id: SctId) -> Option<SctId> {
        self.acceptability
            .get(&(language_refset_id, description_id))
            .copied()
    }

    // -- Relationships ---------------------------------------------------

    /// All (latest-version) relationships whose source is this concept, in
    /// ascending relationship id order (spec/09-versioning.md rule 6).
    pub fn relationships_of(&self, source_id: SctId) -> impl Iterator<Item = &Relationship> {
        self.relationships_by_source
            .get(&source_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.relationships.get(id))
    }

    /// All (latest-version) relationships whose destination is this
    /// concept — the mirror of [`relationships_of`](Self::relationships_of),
    /// for callers that need to search by destination rather than source
    /// (e.g. `snomed-ecl`'s reverse-flag attribute constraints, spec/10).
    pub fn relationships_to(&self, destination_id: SctId) -> impl Iterator<Item = &Relationship> {
        self.relationships_by_destination
            .get(&destination_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.relationships.get(id))
    }

    /// All (latest-version) concrete-value relationships whose source is
    /// this concept (spec/07's `RelationshipConcreteValues` file), in
    /// ascending relationship id order (spec/09-versioning.md rule 6).
    pub fn relationship_concrete_values_of(
        &self,
        source_id: SctId,
    ) -> impl Iterator<Item = &RelationshipConcreteValue> {
        self.relationship_concrete_values_by_source
            .get(&source_id)
            .into_iter()
            .flatten()
            .filter_map(|id| self.relationship_concrete_values.get(id))
    }

    // -- Hierarchy -------------------------------------------------------

    /// Direct supertypes via active inferred IS-A edges.
    pub fn parents(&self, id: SctId) -> &[SctId] {
        self.parents.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// Direct subtypes via active inferred IS-A edges.
    pub fn children(&self, id: SctId) -> &[SctId] {
        self.children.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }

    /// All transitive supertypes (excluding `id` itself). Breadth-first;
    /// terminates on cyclic data because visited nodes are never re-queued.
    pub fn ancestors(&self, id: SctId) -> HashSet<SctId> {
        self.closure(id, &self.parents)
    }

    /// All transitive subtypes (excluding `id` itself).
    pub fn descendants(&self, id: SctId) -> HashSet<SctId> {
        self.closure(id, &self.children)
    }

    /// Strict ancestry test: `a` is a transitive supertype of `b`.
    /// Equal identifiers return false even on a cyclic path (spec/07 rule 3).
    pub fn is_ancestor_of(&self, a: SctId, b: SctId) -> bool {
        if a == b {
            return false;
        }
        let mut queue: VecDeque<SctId> = VecDeque::from([b]);
        let mut seen: HashSet<SctId> = HashSet::from([b]);
        while let Some(node) = queue.pop_front() {
            for &p in self.parents(node) {
                if p == a {
                    return true;
                }
                if seen.insert(p) {
                    queue.push_back(p);
                }
            }
        }
        false
    }

    /// Reflexive subsumption: true when `a == b` or `a` is an ancestor of
    /// `b` (the sense of FHIR `$subsumes` / ECL `<<`).
    pub fn subsumes(&self, a: SctId, b: SctId) -> bool {
        a == b || self.is_ancestor_of(a, b)
    }

    fn closure(&self, start: SctId, edges: &HashMap<SctId, Vec<SctId>>) -> HashSet<SctId> {
        let mut out = HashSet::new();
        let mut queue = VecDeque::from([start]);
        while let Some(node) = queue.pop_front() {
            for &next in edges.get(&node).map(Vec::as_slice).unwrap_or(&[]) {
                if next != start && out.insert(next) {
                    queue.push_back(next);
                }
            }
        }
        out
    }

    // -- Reference sets (spec/08-refset-files.md) --------------------------

    /// True when `component_id` has an active membership in `refset_id`,
    /// of any refset type (Simple, Language, Association, …) — this is
    /// RF2 "membership" per spec/08, and what ECL's `^` (memberOf)
    /// operator queries.
    pub fn is_member(&self, refset_id: SctId, component_id: SctId) -> bool {
        self.refset_memberships
            .get(&refset_id)
            .is_some_and(|members| members.binary_search(&component_id).is_ok())
    }

    /// All components with an active membership in `refset_id`, of any
    /// refset type, in ascending id order (spec/09 rule 6).
    pub fn refset_members(&self, refset_id: SctId) -> impl Iterator<Item = SctId> + '_ {
        self.refset_memberships
            .get(&refset_id)
            .into_iter()
            .flatten()
            .copied()
    }

    /// The refsets with an active member referencing `concept_id`, in
    /// ascending id order (spec/09 rule 6) — the reverse of
    /// [`Self::refset_members`], backing ECL's `^R` (spec/10 rule 17).
    ///
    /// Only *concept* referenced components are indexed, which is the
    /// scope `^R` is defined over. Passing a description or relationship
    /// id returns nothing rather than an error: the id is well-formed,
    /// it just cannot have an answer here.
    pub fn refsets_containing(&self, concept_id: SctId) -> impl Iterator<Item = SctId> + '_ {
        self.refsets_by_concept
            .get(&concept_id)
            .into_iter()
            .flatten()
            .copied()
    }

    /// Every distinct `refsetId` with at least one active membership row,
    /// of any refset type — i.e. every concept that is itself a refset
    /// identifier with active content, in ascending id order (spec/09 rule
    /// 6). This is
    /// `refset_memberships`'s key set, already unified across every
    /// refset type at `build()` time (spec/08 rule 4) — no separate index
    /// needed.
    pub fn refset_ids(&self) -> impl Iterator<Item = SctId> + '_ {
        self.refset_memberships.keys().copied()
    }

    /// Every distinct `refsetId` with at least one membership row — active
    /// or inactive — of any refset type (spec/09 rule 4, spec/10 rule 18),
    /// in ascending id order (spec/09 rule 6). Unlike [`Self::refset_ids`], includes refsets
    /// whose only retained members are inactive, which `^ * {{ M active =
    /// false }}` needs to surface.
    pub fn member_refset_ids(&self) -> impl Iterator<Item = SctId> + '_ {
        self.member_components.keys().copied()
    }

    /// Every member row — active **and** inactive — for `(refset_id,
    /// component_id)`, across all eighteen refset types, ordered by
    /// member UUID (spec/09 rule 6). Unlike every other refset-member
    /// accessor here, this is not active-only and not type-specific: it
    /// exists for `snomed-ecl`'s `{{ M ... }}` member filter constraint
    /// (spec/10 rule 18), which can filter on a row's own `active` column
    /// and has no way to know statically which refset type `refset_id`
    /// names. Reaches only the six columns every member type shares
    /// (`RefsetMemberCore`) — a type-specific column (e.g. `mapTarget`)
    /// needs the per-type accessor instead (active-only
    /// [`Self::extended_map_members`], or active-and-inactive
    /// [`Self::extended_map_member_rows`]).
    pub fn member_rows(&self, refset_id: SctId, component_id: SctId) -> &[RefsetMemberCore] {
        self.member_rows
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The language reference set row with this member id, active or not.
    ///
    /// [`Self::acceptability`] answers for a description; this answers for
    /// one row, which is what differs when two rows name one description.
    pub fn language_member(&self, id: MemberId) -> Option<&LanguageRefsetMember> {
        self.language_members.get(&id)
    }

    /// Every component with at least one member row — active or inactive
    /// — in `refset_id`, across all eighteen refset types, in ascending id
    /// order (spec/09 rule 6).
    ///
    /// Unlike [`Self::refset_members`], includes components whose only
    /// membership in `refset_id` is inactive — the candidate set a
    /// `{{ M ... }}` block needs once it writes its own `active` filter
    /// (spec/10 rule 18), since `refset_members` alone could never
    /// surface a component `{{ M active = false }}` should match.
    pub fn member_components(&self, refset_id: SctId) -> impl Iterator<Item = SctId> + '_ {
        self.member_components
            .get(&refset_id)
            .into_iter()
            .flatten()
            .copied()
    }

    /// Every refset with at least one member row — active or inactive —
    /// referencing `concept_id`, ascending. The inactive-inclusive
    /// counterpart to [`Self::refsets_containing`], scoped the same way
    /// (Concept referenced components only, spec/10 rule 17) — backs
    /// `snomed-ecl`'s `^R X {{ M ... }}` (spec/10 rule 18), which needs a
    /// row `refsets_containing` has already dropped, the same reason
    /// [`Self::member_rows`] exists for `^`'s own `{{ M }}`.
    pub fn member_refsets(&self, concept_id: SctId) -> impl Iterator<Item = SctId> + '_ {
        self.member_refsets
            .get(&concept_id)
            .into_iter()
            .flatten()
            .copied()
    }

    /// Every concept with at least one refset member row — active or
    /// inactive — referencing it, i.e. `member_refsets`'s key set, in
    /// ascending id order (spec/09 rule 6). Backs `^R * {{ M ... }}` (spec/10 rule 18): the
    /// wildcard operand has no single concept to look `member_refsets` up
    /// by, so this is what lets the evaluator enumerate every candidate
    /// instead.
    pub fn all_member_concepts(&self) -> impl Iterator<Item = SctId> + '_ {
        self.member_refsets.keys().copied()
    }

    /// Active Association refset members for `component_id` in `refset_id`
    /// (e.g. historical SAME AS / REPLACED BY associations).
    pub fn association_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[AssociationRefsetMember] {
        self.association_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// The components whose association in `refset_id` points at
    /// `target_id`, in ascending id order — the reverse of
    /// [`association_members`](Self::association_members).
    ///
    /// Historical associations are written on the *inactive* component
    /// ("this was replaced by that"), so the forward index answers "what
    /// replaced this retired concept?". A data migration asks the
    /// opposite question — "which retired concepts point at this active
    /// one?" — and that is this accessor. Both are needed; neither is
    /// derivable from the other without scanning every member.
    pub fn association_sources(&self, refset_id: SctId, target_id: SctId) -> &[SctId] {
        self.association_sources
            .get(&(refset_id, target_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active AttributeValue refset members for `component_id` in
    /// `refset_id` (e.g. inactivation reasons).
    pub fn attribute_value_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[AttributeValueRefsetMember] {
        self.attribute_value_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active SimpleMap refset members for `component_id` in `refset_id`.
    pub fn simple_map_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[SimpleMapRefsetMember] {
        self.simple_map_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active ExtendedMap refset members for `component_id` in `refset_id`
    /// (e.g. the ICD-10 map).
    pub fn extended_map_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[ExtendedMapRefsetMember] {
        self.extended_map_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active OWLExpression refset members for `component_id` in
    /// `refset_id` (the stated axioms, since the 2019 releases).
    pub fn owl_expression_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[OwlExpressionRefsetMember] {
        self.owl_expression_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Every active OWLExpression refset member in the store, across
    /// every refset and component — the full stated-axiom content of a
    /// loaded release, for callers (e.g. `snomed classify`) that
    /// want to feed all of it to `snomed-owl`/`snomed-classify` rather
    /// than look up one `(refsetId, componentId)` pair at a time.
    pub fn all_owl_expression_members(&self) -> impl Iterator<Item = &OwlExpressionRefsetMember> {
        // Ordered by (refsetId, referencedComponentId) — and, within a
        // group, by member UUID — so callers that report or cap results
        // (e.g. the CLI's `classify`/`nnf` parse-failure list) see the same
        // rows in the same order on every run (spec/09 rule 6).
        let mut groups: Vec<_> = self.owl_expression_members.iter().collect();
        groups.sort_unstable_by_key(|&(key, _)| key);
        groups.into_iter().flat_map(|(_, members)| members)
    }

    /// Active ModuleDependency refset members for `module_id` in
    /// `refset_id`.
    pub fn module_dependency_members(
        &self,
        refset_id: SctId,
        module_id: SctId,
    ) -> &[ModuleDependencyRefsetMember] {
        self.module_dependency_members
            .get(&(refset_id, module_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active RefsetDescriptor members describing `described_refset_id`
    /// (`referencedComponentId` in the file), filed under `refset_id` (the
    /// refset descriptor refset itself).
    pub fn refset_descriptor_members(
        &self,
        refset_id: SctId,
        described_refset_id: SctId,
    ) -> &[RefsetDescriptorRefsetMember] {
        self.refset_descriptor_members
            .get(&(refset_id, described_refset_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active DescriptionType members for `description_type_id` (e.g.
    /// [`constants::SYNONYM`]) in `refset_id`.
    pub fn description_type_members(
        &self,
        refset_id: SctId,
        description_type_id: SctId,
    ) -> &[DescriptionTypeRefsetMember] {
        self.description_type_members
            .get(&(refset_id, description_type_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active MRCM Domain members for `domain_id` in `refset_id` (e.g.
    /// [`constants::MRCM_DOMAIN_REFERENCE_SET`]).
    pub fn mrcm_domain_members(
        &self,
        refset_id: SctId,
        domain_id: SctId,
    ) -> &[MrcmDomainRefsetMember] {
        self.mrcm_domain_members
            .get(&(refset_id, domain_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active MRCM Attribute Domain members for `attribute_id` in
    /// `refset_id` (e.g.
    /// [`constants::MRCM_ATTRIBUTE_DOMAIN_REFERENCE_SET`]).
    pub fn mrcm_attribute_domain_members(
        &self,
        refset_id: SctId,
        attribute_id: SctId,
    ) -> &[MrcmAttributeDomainRefsetMember] {
        self.mrcm_attribute_domain_members
            .get(&(refset_id, attribute_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active MRCM Attribute Range members for `attribute_id` in
    /// `refset_id` (e.g.
    /// [`constants::MRCM_ATTRIBUTE_RANGE_REFERENCE_SET`]).
    pub fn mrcm_attribute_range_members(
        &self,
        refset_id: SctId,
        attribute_id: SctId,
    ) -> &[MrcmAttributeRangeRefsetMember] {
        self.mrcm_attribute_range_members
            .get(&(refset_id, attribute_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active MRCM Module Scope members for `module_id` in `refset_id`
    /// (e.g. [`constants::MRCM_MODULE_SCOPE_REFERENCE_SET`]).
    pub fn mrcm_module_scope_members(
        &self,
        refset_id: SctId,
        module_id: SctId,
    ) -> &[MrcmModuleScopeRefsetMember] {
        self.mrcm_module_scope_members
            .get(&(refset_id, module_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active Ordered Component members for `component_id` in `refset_id`
    /// (e.g. [`constants::ORDERED_COMPONENT_TYPE_REFSET`]'s descendants).
    pub fn ordered_component_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[OrderedComponentRefsetMember] {
        self.ordered_component_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active Ordered Association members for `component_id` in
    /// `refset_id` (e.g.
    /// [`constants::ORDERED_ASSOCIATION_TYPE_REFSET`]'s descendants).
    pub fn ordered_association_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[OrderedAssociationRefsetMember] {
        self.ordered_association_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active Component Annotation members annotating `component_id` in
    /// `refset_id` (e.g. [`constants::COMPONENT_ANNOTATION_REFSET`]'s
    /// descendants).
    pub fn component_annotation_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[ComponentAnnotationRefsetMember] {
        self.component_annotation_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    /// Active Member Annotation members annotating `component_id` in
    /// `refset_id` (e.g. [`constants::MEMBER_ANNOTATION_REFSET`]'s
    /// descendants).
    pub fn member_annotation_members(
        &self,
        refset_id: SctId,
        component_id: SctId,
    ) -> &[MemberAnnotationRefsetMember] {
        self.member_annotation_members
            .get(&(refset_id, component_id))
            .map(Vec::as_slice)
            .unwrap_or(&[])
    }

    member_rows_accessor!(association_member_rows, AssociationRefsetMember);
    member_rows_accessor!(attribute_value_member_rows, AttributeValueRefsetMember);
    member_rows_accessor!(simple_map_member_rows, SimpleMapRefsetMember);
    member_rows_accessor!(extended_map_member_rows, ExtendedMapRefsetMember);
    member_rows_accessor!(owl_expression_member_rows, OwlExpressionRefsetMember);
    member_rows_accessor!(module_dependency_member_rows, ModuleDependencyRefsetMember);
    member_rows_accessor!(refset_descriptor_member_rows, RefsetDescriptorRefsetMember);
    member_rows_accessor!(description_type_member_rows, DescriptionTypeRefsetMember);
    member_rows_accessor!(mrcm_domain_member_rows, MrcmDomainRefsetMember);
    member_rows_accessor!(
        mrcm_attribute_domain_member_rows,
        MrcmAttributeDomainRefsetMember
    );
    member_rows_accessor!(
        mrcm_attribute_range_member_rows,
        MrcmAttributeRangeRefsetMember
    );
    member_rows_accessor!(mrcm_module_scope_member_rows, MrcmModuleScopeRefsetMember);
    member_rows_accessor!(ordered_component_member_rows, OrderedComponentRefsetMember);
    member_rows_accessor!(
        ordered_association_member_rows,
        OrderedAssociationRefsetMember
    );
    member_rows_accessor!(
        component_annotation_member_rows,
        ComponentAnnotationRefsetMember
    );
    member_rows_accessor!(member_annotation_member_rows, MemberAnnotationRefsetMember);
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::concrete_value::ConcreteValue;
    use snomed_core::sctid::ComponentType;
    use snomed_core::time::EffectiveTime;

    fn concept(id: SctId, time: u32, active: bool) -> Concept {
        Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(time),
            active,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        }
    }

    fn alternate_identifier(
        scheme: SctId,
        code: &str,
        component: SctId,
        time: u32,
        active: bool,
    ) -> AlternateIdentifier {
        AlternateIdentifier {
            alternate_identifier: code.to_owned(),
            effective_time: EffectiveTime::new_unchecked(time),
            active,
            module_id: constants::CORE_MODULE,
            identifier_scheme_id: scheme,
            referenced_component_id: component,
        }
    }

    /// The whole-store iterators are fed from hash maps, so they are sorted
    /// before they are exposed (spec/09 rule 6).
    #[test]
    fn whole_store_iterators_ascend_by_id() {
        let ids: Vec<SctId> = (0..32)
            .map(|n| SctId::compose(4000 + n, ComponentType::Concept, None).unwrap())
            .collect();
        let mut builder = SnapshotStore::builder();
        for (n, &id) in ids.iter().enumerate().rev() {
            builder.add_concept(concept(id, 20190731, n % 2 == 0));
            builder.add_simple_member(SimpleRefsetMember {
                core: core(
                    MemberId::parse(&format!("80000000-0000-4000-8000-0000000001{n:02}")).unwrap(),
                    20190731,
                    true,
                    id,
                    id,
                ),
            });
        }
        let store = builder.build();
        let active: Vec<SctId> = ids.iter().copied().step_by(2).collect();

        assert_eq!(store.concepts().map(|c| c.id).collect::<Vec<_>>(), ids);
        assert_eq!(
            store.active_concepts().map(|c| c.id).collect::<Vec<_>>(),
            active
        );
        assert_eq!(store.refset_ids().collect::<Vec<_>>(), ids);
        assert_eq!(store.member_refset_ids().collect::<Vec<_>>(), ids);
        assert_eq!(store.all_member_concepts().collect::<Vec<_>>(), ids);
    }

    /// Each refset's members ascend by id, once each, however many rows
    /// name them (spec/09 rule 6).
    #[test]
    fn refset_members_ascend_by_id_without_repeats() {
        let ids: Vec<SctId> = (0..32)
            .map(|n| SctId::compose(5000 + n, ComponentType::Concept, None).unwrap())
            .collect();
        let mut builder = SnapshotStore::builder();
        for (n, &id) in ids.iter().chain(&ids).rev().enumerate() {
            builder.add_simple_member(SimpleRefsetMember {
                core: core(
                    MemberId::parse(&format!("80000000-0000-4000-8000-0000000002{n:02}")).unwrap(),
                    20190731,
                    true,
                    ICD10_MAP,
                    id,
                ),
            });
        }
        let store = builder.build();

        assert_eq!(store.refset_members(ICD10_MAP).collect::<Vec<_>>(), ids);
        assert!(ids.iter().all(|&id| store.is_member(ICD10_MAP, id)));
        assert!(!store.is_member(ICD10_MAP, MI));
    }

    #[test]
    fn alternate_identifier_resolution_is_latest_active_and_scheme_scoped() {
        let scheme_a = SctId::compose(2001, ComponentType::Concept, None).unwrap();
        let scheme_b = SctId::compose(2002, ComponentType::Concept, None).unwrap();
        let component_a = SctId::compose(3001, ComponentType::Concept, None).unwrap();
        let component_b = SctId::compose(3002, ComponentType::Concept, None).unwrap();

        let mut builder = SnapshotStore::builder();
        builder.add_alternate_identifiers([
            alternate_identifier(scheme_a, "CODE-1", component_a, 20240131, true),
            alternate_identifier(scheme_a, "CODE-1", component_a, 20250131, false),
            alternate_identifier(scheme_b, "CODE-1", component_b, 20250131, true),
        ]);
        let store = builder.build();

        assert!(
            !store
                .alternate_identifier(scheme_a, "CODE-1")
                .unwrap()
                .active
        );
        assert_eq!(store.resolve_alternate_identifier(scheme_a, "CODE-1"), None);
        assert_eq!(
            store.resolve_alternate_identifier(scheme_b, "CODE-1"),
            Some(component_b)
        );
        assert!(store.alternate_identifier(scheme_a, "missing").is_none());
    }

    #[test]
    fn alternate_identifier_equal_time_conflicts_resolve_deterministically() {
        let scheme = SctId::compose(2001, ComponentType::Concept, None).unwrap();
        let first = SctId::compose(3001, ComponentType::Concept, None).unwrap();
        let second = SctId::compose(3002, ComponentType::Concept, None).unwrap();
        let inactive = alternate_identifier(scheme, "CODE-1", first, 20250131, false);
        let active = alternate_identifier(scheme, "CODE-1", second, 20250131, true);

        let build = |rows: [AlternateIdentifier; 2]| {
            let mut builder = SnapshotStore::builder();
            builder.add_alternate_identifiers(rows);
            builder.build()
        };
        let left = build([inactive.clone(), active.clone()]);
        let right = build([active, inactive]);
        assert_eq!(
            left.resolve_alternate_identifier(scheme, "CODE-1"),
            right.resolve_alternate_identifier(scheme, "CODE-1")
        );
        assert_eq!(
            left.resolve_alternate_identifier(scheme, "CODE-1"),
            Some(second)
        );
    }

    fn is_a(item: u64, source: SctId, destination: SctId) -> Relationship {
        // Offset keeps composed ids at the 6-digit SCTID minimum.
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

    const ROOT: SctId = constants::ROOT_CONCEPT;
    const FINDING: SctId = SctId::new_unchecked(404684003); // Clinical finding
    const DISEASE: SctId = SctId::new_unchecked(64572001); // Disease
    const MI: SctId = SctId::new_unchecked(22298006); // Myocardial infarction

    fn small_store() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c, 20190731, true));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_relationship(is_a(3, MI, DISEASE));
        b.build()
    }

    #[test]
    fn latest_effective_time_wins_regardless_of_order() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI, 20200131, false));
        b.add_concept(concept(MI, 20190731, true));
        let store = b.build();
        assert!(!store.is_active(MI), "the 2020 inactivation must win");

        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI, 20190731, true));
        b.add_concept(concept(MI, 20200131, false));
        assert!(!b.build().is_active(MI), "same result in arrival order");
    }

    #[test]
    fn contradictory_rows_at_one_effective_time_resolve_by_content() {
        // spec/09 rule 5: two rows claiming different content for the same
        // version of the same component are contradictory, but the store
        // must still be a pure function of the row *set* — found by the
        // `store_snapshot` fuzz target, which builds each input twice in
        // opposite orders and compares.
        let defined = Concept {
            definition_status_id: constants::DEFINED,
            ..concept(MI, 20190731, true)
        };
        let primitive = concept(MI, 20190731, true);
        assert_ne!(defined, primitive);

        let build = |rows: [Concept; 2]| {
            let mut b = SnapshotStore::builder();
            b.add_concepts(rows);
            b.build().concept(MI).cloned().expect("added")
        };
        assert_eq!(
            build([defined.clone(), primitive.clone()]),
            build([primitive, defined]),
            "the winner must not depend on arrival order"
        );
    }

    #[test]
    fn derived_indexes_are_ordered_by_id() {
        // spec/09 rule 6: results must be reproducible across processes, so
        // the indexes built by iterating hash maps are sorted by id.
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(MI, 20190731, true));
        let description_ids: Vec<SctId> = (0..8)
            .map(|i| SctId::compose(2000 + i, ComponentType::Description, None).unwrap())
            .collect();
        // Add them in an order that is neither ascending nor descending.
        for &id in [3, 0, 6, 1, 7, 4, 2, 5].iter() {
            b.add_description(Description {
                id: description_ids[id],
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                concept_id: MI,
                language_code: "en".to_string(),
                type_id: constants::SYNONYM,
                term: format!("term {id}"),
                case_significance_id: constants::CASE_INSENSITIVE,
            });
        }
        for (i, &destination) in [ROOT, FINDING, DISEASE].iter().enumerate() {
            b.add_relationship(is_a(100 - u64::try_from(i).unwrap(), MI, destination));
        }
        let store = b.build();

        let mut expected_descriptions = description_ids.clone();
        expected_descriptions.sort();
        let found: Vec<SctId> = store.descriptions_of(MI).map(|d| d.id).collect();
        assert_eq!(found, expected_descriptions);

        let relationship_ids: Vec<SctId> = store.relationships_of(MI).map(|r| r.id).collect();
        let mut sorted = relationship_ids.clone();
        sorted.sort();
        assert_eq!(relationship_ids, sorted);
    }

    #[test]
    fn duplicate_language_members_resolve_deterministically() {
        // spec/09 rule 5: two active members for the same (refset,
        // description) is malformed data, but the winner must still be the
        // later effectiveTime — not whichever the hash map yielded last.
        let description_id = SctId::compose(2000, ComponentType::Description, None).unwrap();
        let member = |uuid: MemberId, time: u32, acceptability: SctId| LanguageRefsetMember {
            core: RefsetMemberCore {
                id: uuid,
                effective_time: EffectiveTime::new_unchecked(time),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                referenced_component_id: description_id,
            },
            acceptability_id: acceptability,
        };
        let build = |rows: [LanguageRefsetMember; 2]| {
            let mut b = SnapshotStore::builder();
            let mut inactive = rows[0].clone();
            inactive.core.id = MemberId::parse("00000000-0000-4000-8000-00000000000c").unwrap();
            inactive.core.active = false;
            b.add_language_member(inactive);
            b.add_language_members(rows);
            b.build()
                .acceptability(constants::US_ENGLISH_LANGUAGE_REFSET, description_id)
        };
        // Give `older` a larger UUID than `newer` so this proves
        // `effectiveTime` wins before UUID tie-breaking (spec/09 rule 2).
        let older = member(
            MemberId::parse("00000000-0000-4000-8000-00000000000b").unwrap(),
            20190731,
            constants::ACCEPTABLE,
        );
        let newer = member(
            MemberId::parse("00000000-0000-4000-8000-00000000000a").unwrap(),
            20200131,
            constants::PREFERRED,
        );
        assert_eq!(
            build([older.clone(), newer.clone()]),
            Some(constants::PREFERRED)
        );
        assert_eq!(build([newer, older]), Some(constants::PREFERRED));

        // When `effectiveTime` ties, the larger member UUID breaks the tie
        // deterministically regardless of insertion order.
        let tie_low = member(
            MemberId::parse("00000000-0000-4000-8000-00000000000a").unwrap(),
            20200131,
            constants::ACCEPTABLE,
        );
        let tie_high = member(
            MemberId::parse("00000000-0000-4000-8000-00000000000b").unwrap(),
            20200131,
            constants::PREFERRED,
        );
        assert_eq!(
            build([tie_low.clone(), tie_high.clone()]),
            Some(constants::PREFERRED)
        );
        assert_eq!(build([tie_high, tie_low]), Some(constants::PREFERRED));
    }

    #[test]
    fn hierarchy_queries() {
        let store = small_store();
        assert_eq!(store.parents(MI), &[DISEASE]);
        assert_eq!(store.children(FINDING), &[DISEASE]);

        let ancestors = store.ancestors(MI);
        assert_eq!(ancestors, HashSet::from([DISEASE, FINDING, ROOT]));

        let descendants = store.descendants(FINDING);
        assert_eq!(descendants, HashSet::from([DISEASE, MI]));

        assert!(store.is_ancestor_of(ROOT, MI));
        assert!(!store.is_ancestor_of(MI, ROOT));
        assert!(store.subsumes(MI, MI));
        assert!(store.subsumes(FINDING, MI));
        assert!(!store.subsumes(MI, FINDING));
    }

    #[test]
    fn inactive_is_a_edges_are_not_hierarchy() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, 20190731, true));
        b.add_concept(concept(FINDING, 20190731, true));
        let mut edge = is_a(4, FINDING, ROOT);
        edge.active = false;
        b.add_relationship(edge);
        let store = b.build();
        assert!(store.parents(FINDING).is_empty());
        // The relationship itself is still queryable.
        assert_eq!(store.relationships_of(FINDING).count(), 1);
    }

    #[test]
    fn cyclic_data_terminates() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, 20190731, true));
        b.add_concept(concept(DISEASE, 20190731, true));
        b.add_relationship(is_a(5, FINDING, DISEASE));
        b.add_relationship(is_a(6, DISEASE, FINDING));
        b.add_concept(concept(MI, 20190731, true));
        b.add_relationship(is_a(7, MI, MI));
        let store = b.build();
        // A cycle is data corruption per spec/07, but queries must not hang.
        assert_eq!(store.ancestors(FINDING), HashSet::from([DISEASE]));
        assert!(store.ancestors(MI).is_empty());
        for id in [FINDING, DISEASE, MI] {
            let ancestors = store.ancestors(id);
            for candidate in [ROOT, FINDING, DISEASE, MI] {
                assert_eq!(
                    store.is_ancestor_of(candidate, id),
                    ancestors.contains(&candidate),
                    "strict ancestry of {candidate} and {id}"
                );
            }
            assert!(store.subsumes(id, id));
        }
    }

    #[test]
    fn component_bulk_adders_resolve_versions_and_empty_typed_accessors_are_total() {
        let description_id = SctId::compose(1010, ComponentType::Description, None).unwrap();
        let description = |time| Description {
            id: description_id,
            effective_time: EffectiveTime::new_unchecked(time),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id: MI,
            language_code: "en".into(),
            type_id: constants::SYNONYM,
            term: format!("term-{time}"),
            case_significance_id: constants::CASE_INSENSITIVE,
        };
        let mut old_relationship = is_a(90, MI, DISEASE);
        old_relationship.effective_time = EffectiveTime::new_unchecked(20200131);
        let mut new_relationship = old_relationship.clone();
        new_relationship.effective_time = EffectiveTime::new_unchecked(20210131);
        let concrete_id = SctId::compose(1091, ComponentType::Relationship, None).unwrap();
        let concrete = |time| RelationshipConcreteValue {
            id: concrete_id,
            effective_time: EffectiveTime::new_unchecked(time),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::Number(time.to_string()),
            relationship_group: 0,
            type_id: constants::IS_A,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        };

        let mut builder = SnapshotStore::builder();
        builder.add_descriptions([description(20200131), description(20210131)]);
        builder.add_relationships([old_relationship, new_relationship]);
        builder.add_relationship_concrete_values([concrete(20200131), concrete(20210131)]);
        let store = builder.build();

        assert_eq!(
            store
                .description(description_id)
                .unwrap()
                .effective_time
                .as_u32(),
            20210131
        );
        assert_eq!(
            store
                .relationship(is_a(90, MI, DISEASE).id)
                .unwrap()
                .effective_time
                .as_u32(),
            20210131
        );
        assert_eq!(
            store
                .relationship_concrete_value(concrete_id)
                .unwrap()
                .effective_time
                .as_u32(),
            20210131
        );
        assert!(store.attribute_value_members(ICD10_MAP, MI).is_empty());
        assert!(store.simple_map_members(ICD10_MAP, MI).is_empty());
        assert!(store.owl_expression_members(ICD10_MAP, MI).is_empty());
        assert!(store.module_dependency_members(ICD10_MAP, MI).is_empty());
    }

    fn core(
        uuid: MemberId,
        time: u32,
        active: bool,
        refset_id: SctId,
        component_id: SctId,
    ) -> RefsetMemberCore {
        RefsetMemberCore {
            id: uuid,
            effective_time: EffectiveTime::new_unchecked(time),
            active,
            module_id: constants::CORE_MODULE,
            refset_id,
            referenced_component_id: component_id,
        }
    }

    const ICD10_MAP: SctId = constants::ICD10_EXTENDED_MAP_REFSET;

    #[test]
    fn member_uuid_is_global_even_for_different_types_and_dates() {
        let id = MemberId::from_u128(1);
        let other = MemberId::from_u128(2);
        for reverse in [false, true] {
            for date in [20190731, 20250801] {
                let mut b = SnapshotStore::builder();
                let simple = SimpleRefsetMember {
                    core: core(id, 20190731, true, ICD10_MAP, MI),
                };
                let map = SimpleMapRefsetMember {
                    core: core(id, date, false, ICD10_MAP, MI),
                    map_target: "X".into(),
                };
                if reverse {
                    b.add_simple_map_member(map).add_simple_member(simple);
                } else {
                    b.add_simple_member(simple).add_simple_map_member(map);
                }
                b.add_simple_member(SimpleRefsetMember {
                    core: core(other, date, true, ICD10_MAP, ROOT),
                });
                // What the members name, inactive so it brings no finding.
                b.add_concepts([ROOT, MI].map(|id| concept(id, 20190731, false)));
                let store = b.build();
                let report = store.validate();
                assert_eq!(report.conflicting_member_ids, [id]);
                assert!(!report.is_clean());
                assert_eq!(report.issue_count(), 1);
                assert!(store.is_member(ICD10_MAP, ROOT));
                let tied = date == 20190731;
                assert_eq!(store.is_member(ICD10_MAP, MI), tied);
                assert_eq!(
                    store.member_rows(ICD10_MAP, MI),
                    [core(id, date, tied, ICD10_MAP, MI)]
                );
                assert_eq!(store.simple_map_member_rows(ICD10_MAP, MI).is_empty(), tied);
            }
        }
    }

    #[test]
    fn simple_refset_membership() {
        let mut b = SnapshotStore::builder();
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000010").unwrap(),
                20190731,
                true,
                ICD10_MAP,
                MI,
            ),
        });
        let store = b.build();
        assert!(store.is_member(ICD10_MAP, MI));
        assert!(!store.is_member(ICD10_MAP, ROOT));
        assert!(!store.is_member(constants::MODULE_DEPENDENCY_REFSET, MI));
    }

    #[test]
    fn extended_map_members_group_by_refset_and_component() {
        let mut b = SnapshotStore::builder();
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000011").unwrap(),
                20190731,
                true,
                ICD10_MAP,
                MI,
            ),
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE, // placeholder valid SCTID
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();
        let members = store.extended_map_members(ICD10_MAP, MI);
        assert_eq!(members.len(), 1);
        assert_eq!(members[0].map_target, "I21.9");
        assert!(store.extended_map_members(ICD10_MAP, ROOT).is_empty());
    }

    #[test]
    fn extended_map_member_rows_include_inactive_rows_unlike_extended_map_members() {
        // The typed counterpart of `member_rows_include_inactive_rows...`:
        // `extended_map_members` (active-only, unchanged) must not see an
        // inactive row, but `extended_map_member_rows` (added 2026-09-03
        // for {{ M }} field filters) must.
        let mut b = SnapshotStore::builder();
        b.add_extended_map_member(ExtendedMapRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000070").unwrap(),
                20200131,
                false,
                ICD10_MAP,
                MI,
            ),
            map_group: 1,
            map_priority: 1,
            map_rule: String::new(),
            map_advice: String::new(),
            map_target: "I21.9".to_string(),
            correlation_id: constants::CORE_MODULE,
            map_category_id: constants::CORE_MODULE,
        });
        let store = b.build();

        assert!(store.extended_map_members(ICD10_MAP, MI).is_empty());
        let rows = store.extended_map_member_rows(ICD10_MAP, MI);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].core.active);
        assert_eq!(rows[0].map_target, "I21.9");
        assert!(store.extended_map_member_rows(ICD10_MAP, ROOT).is_empty());
    }

    #[test]
    fn mrcm_domain_member_rows_include_inactive_rows_too() {
        // A second typed kind, to prove the pattern generalizes across
        // the macro rather than being special-cased for one type.
        let procedure = SctId::new_unchecked(71388002);
        let mut b = SnapshotStore::builder();
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000071").unwrap(),
                20200131,
                false,
                constants::MRCM_DOMAIN_REFERENCE_SET,
                procedure,
            ),
            domain_constraint: "<< 71388002".to_string(),
            parent_domain: String::new(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        let store = b.build();

        assert!(store
            .mrcm_domain_members(constants::MRCM_DOMAIN_REFERENCE_SET, procedure)
            .is_empty());
        let rows = store.mrcm_domain_member_rows(constants::MRCM_DOMAIN_REFERENCE_SET, procedure);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].core.active);
        assert_eq!(rows[0].domain_constraint, "<< 71388002");
    }

    #[test]
    fn inactive_refset_members_are_excluded() {
        let mut b = SnapshotStore::builder();
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000012").unwrap(),
                20190731,
                false,
                ICD10_MAP,
                MI,
            ),
        });
        let store = b.build();
        assert!(!store.is_member(ICD10_MAP, MI));
    }

    #[test]
    fn latest_version_wins_for_refset_members_too() {
        let mut b = SnapshotStore::builder();
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000013").unwrap(),
                20190731,
                true,
                ICD10_MAP,
                MI,
            ),
        });
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000013").unwrap(),
                20200131,
                false,
                ICD10_MAP,
                MI,
            ),
        });
        let store = b.build();
        assert!(
            !store.is_member(ICD10_MAP, MI),
            "the later inactivation must win"
        );
    }

    #[test]
    fn is_member_spans_every_refset_type() {
        // A description in the US English language refset must be visible
        // through is_member/refset_members even though it arrives via
        // add_language_member, not add_simple_member (spec/08: membership
        // is refsetId + referencedComponentId + active, regardless of the
        // refset's structural pattern).
        let fsn_id = SctId::compose(1001, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000014").unwrap(),
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        assert!(store.is_member(constants::US_ENGLISH_LANGUAGE_REFSET, fsn_id));
        let members: Vec<_> = store
            .refset_members(constants::US_ENGLISH_LANGUAGE_REFSET)
            .collect();
        assert_eq!(members, vec![fsn_id]);
        assert!(store.refset_members(ICD10_MAP).next().is_none());
    }

    #[test]
    fn refsets_containing_inverts_refset_members_for_concepts_only() {
        let refset_a = SctId::compose(9990, ComponentType::Concept, None).unwrap();
        let refset_b = SctId::compose(9991, ComponentType::Concept, None).unwrap();
        let fsn_id = SctId::compose(1003, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        // MI is in both refsets, and `refset_b` sorts after `refset_a`;
        // inserted in the other order so the ascending result is the
        // index's doing, not the input's (spec/09 rule 6).
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000021").unwrap(),
                20190731,
                true,
                refset_b,
                MI,
            ),
        });
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000022").unwrap(),
                20190731,
                true,
                refset_a,
                MI,
            ),
        });
        // Inactive: must not appear.
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000023").unwrap(),
                20190731,
                false,
                ICD10_MAP,
                MI,
            ),
        });
        // A description membership: indexed nowhere here, because `^R` is
        // defined only over concept-referencing refsets.
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000024").unwrap(),
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        assert_eq!(
            store.refsets_containing(MI).collect::<Vec<_>>(),
            vec![refset_a, refset_b]
        );
        assert!(store.refsets_containing(fsn_id).next().is_none());
        assert!(store.refsets_containing(refset_a).next().is_none());
    }

    #[test]
    fn refset_ids_lists_every_refset_with_active_content() {
        let fsn_id = SctId::compose(1002, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000017").unwrap(),
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000018").unwrap(),
                20190731,
                true,
                ICD10_MAP,
                MI,
            ),
        });
        // Inactive membership only: this refset's id must not appear.
        let never_active_refset = SctId::compose(9997, ComponentType::Concept, None).unwrap();
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000019").unwrap(),
                20190731,
                false,
                never_active_refset,
                MI,
            ),
        });
        let store = b.build();

        let mut ids: Vec<SctId> = store.refset_ids().collect();
        ids.sort();
        let mut expected = vec![constants::US_ENGLISH_LANGUAGE_REFSET, ICD10_MAP];
        expected.sort();
        assert_eq!(ids, expected);
        assert!(!ids.contains(&never_active_refset));
    }

    #[test]
    fn acceptability_exposes_the_index_preferred_term_uses_internally() {
        let fsn_id = SctId::compose(1001, ComponentType::Description, None).unwrap();
        let syn_id = SctId::compose(1002, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000015").unwrap(),
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::ACCEPTABLE,
        });
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000016").unwrap(),
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                syn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        assert_eq!(
            store.acceptability(constants::US_ENGLISH_LANGUAGE_REFSET, fsn_id),
            Some(constants::ACCEPTABLE)
        );
        assert_eq!(
            store.acceptability(constants::US_ENGLISH_LANGUAGE_REFSET, syn_id),
            Some(constants::PREFERRED)
        );
        assert_eq!(
            store.acceptability(constants::GB_ENGLISH_LANGUAGE_REFSET, fsn_id),
            None
        );
    }

    #[test]
    fn preferred_term_is_the_preferred_active_synonym() {
        let us = constants::US_ENGLISH_LANGUAGE_REFSET;
        let mut b = SnapshotStore::builder();
        // (item, type, active, acceptability): only the last one qualifies,
        // and each of the others fails exactly one condition.
        for (item, type_id, active, acceptability_id) in [
            (
                1001,
                constants::FULLY_SPECIFIED_NAME,
                true,
                constants::PREFERRED,
            ),
            (1002, constants::SYNONYM, false, constants::PREFERRED),
            (1003, constants::SYNONYM, true, constants::ACCEPTABLE),
            (1004, constants::SYNONYM, true, constants::PREFERRED),
        ] {
            let id = SctId::compose(item, ComponentType::Description, None).unwrap();
            b.add_description(Description {
                id,
                effective_time: EffectiveTime::new_unchecked(20190731),
                active,
                module_id: constants::CORE_MODULE,
                concept_id: MI,
                language_code: "en".to_string(),
                type_id,
                term: format!("Term {item}"),
                case_significance_id: constants::CASE_INSENSITIVE,
            });
            b.add_language_member(LanguageRefsetMember {
                core: core(MemberId::from_u128(item.into()), 20190731, true, us, id),
                acceptability_id,
            });
        }
        let store = b.build();
        let term = |refset| store.preferred_term(MI, refset).map(|d| d.term.as_str());
        assert_eq!(term(us), Some("Term 1004"));
        assert_eq!(term(constants::GB_ENGLISH_LANGUAGE_REFSET), None);
        assert_eq!(store.preferred_term(ROOT, us), None);
    }

    #[test]
    fn typed_member_accessors_return_the_rows_of_one_refset_and_component() {
        let refset = SctId::compose(9101, ComponentType::Concept, None).unwrap();
        let row =
            |n: u128, component| core(MemberId::from_u128(n), 20190731, true, refset, component);
        let time = EffectiveTime::new_unchecked(20190731);
        let mut b = SnapshotStore::builder();
        for (n, component) in [(1, MI), (2, FINDING)] {
            b.add_attribute_value_member(AttributeValueRefsetMember {
                core: row(n, component),
                value_id: ROOT,
            });
            b.add_simple_map_member(SimpleMapRefsetMember {
                core: row(10 + n, component),
                map_target: "I21.9".to_string(),
            });
            b.add_owl_expression_member(OwlExpressionRefsetMember {
                core: row(20 + n, component),
                owl_expression: "SubClassOf(:22298006 :64572001)".to_string(),
            });
            b.add_module_dependency_member(ModuleDependencyRefsetMember {
                core: row(30 + n, component),
                source_effective_time: time,
                target_effective_time: time,
            });
        }
        let store = b.build();
        macro_rules! check {
            ($accessor:ident, $member:expr) => {
                let members = store.$accessor(refset, MI);
                assert_eq!(members.len(), 1);
                assert_eq!(members[0].core, row($member, MI));
                assert!(store.$accessor(refset, ROOT).is_empty());
            };
        }
        check!(attribute_value_members, 1);
        check!(simple_map_members, 11);
        check!(owl_expression_members, 21);
        check!(module_dependency_members, 31);
    }

    #[test]
    fn relationship_concrete_values_by_source() {
        let mut b = SnapshotStore::builder();
        let id = SctId::compose(1001, ComponentType::Relationship, None).unwrap();
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: MI,
            value: ConcreteValue::Number("500".to_string()),
            relationship_group: 1,
            type_id: constants::IS_A, // placeholder attribute type
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let store = b.build();

        assert_eq!(
            store.relationship_concrete_value(id).unwrap().value,
            ConcreteValue::Number("500".to_string())
        );
        let values: Vec<_> = store.relationship_concrete_values_of(MI).collect();
        assert_eq!(values.len(), 1);
        assert!(store.relationship_concrete_values_of(ROOT).next().is_none());
    }

    #[test]
    fn relationships_to_finds_by_destination_not_source() {
        let mut b = SnapshotStore::builder();
        for c in [ROOT, FINDING, DISEASE, MI] {
            b.add_concept(concept(c, 20190731, true));
        }
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, ROOT));
        let store = b.build();

        let to_root: Vec<SctId> = store.relationships_to(ROOT).map(|r| r.source_id).collect();
        assert_eq!(to_root.len(), 2);
        assert!(to_root.contains(&FINDING));
        assert!(to_root.contains(&DISEASE));
        // Mirrors relationships_of, not aliases it.
        assert!(store.relationships_to(FINDING).next().is_none());
        assert!(store.relationships_to(MI).next().is_none());
    }

    #[test]
    fn refset_descriptor_and_description_type_members() {
        let mut b = SnapshotStore::builder();
        let descriptor_refset = SctId::compose(9002, ComponentType::Concept, None).unwrap();
        b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000020").unwrap(),
                20190731,
                true,
                descriptor_refset,
                constants::US_ENGLISH_LANGUAGE_REFSET,
            ),
            attribute_description_id: constants::CASE_SENSITIVE, // placeholder valid SCTID
            attribute_type_id: constants::FULLY_SPECIFIED_NAME,
            attribute_order: 0,
        });
        b.add_description_type_member(DescriptionTypeRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000021").unwrap(),
                20190731,
                true,
                descriptor_refset,
                constants::SYNONYM,
            ),
            description_format_id: constants::FULLY_SPECIFIED_NAME, // placeholder
            description_length: 255,
        });
        let store = b.build();

        let refset_descriptors = store
            .refset_descriptor_members(descriptor_refset, constants::US_ENGLISH_LANGUAGE_REFSET);
        assert_eq!(refset_descriptors.len(), 1);
        assert_eq!(refset_descriptors[0].attribute_order, 0);

        let description_types =
            store.description_type_members(descriptor_refset, constants::SYNONYM);
        assert_eq!(description_types.len(), 1);
        assert_eq!(description_types[0].description_length, 255);

        assert!(store
            .description_type_members(descriptor_refset, constants::TEXT_DEFINITION)
            .is_empty());
    }

    #[test]
    fn mrcm_refset_members_are_queryable_and_span_membership() {
        // 71388002 |Procedure| — real, well-known concept, used as an
        // MRCM domain.
        let procedure = SctId::new_unchecked(71388002);
        let attribute = SctId::new_unchecked(405815000); // |Procedure device|

        let mut b = SnapshotStore::builder();
        b.add_mrcm_domain_member(MrcmDomainRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000022").unwrap(),
                20200731,
                true,
                constants::MRCM_DOMAIN_REFERENCE_SET,
                procedure,
            ),
            domain_constraint: "<< 71388002".to_string(),
            parent_domain: String::new(),
            proximal_primitive_constraint: "<< 71388002".to_string(),
            proximal_primitive_refinement: String::new(),
            domain_template_for_precoordination: String::new(),
            domain_template_for_postcoordination: String::new(),
            guide_url: String::new(),
        });
        b.add_mrcm_attribute_domain_member(MrcmAttributeDomainRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000023").unwrap(),
                20200731,
                true,
                constants::MRCM_ATTRIBUTE_DOMAIN_REFERENCE_SET,
                attribute,
            ),
            domain_id: procedure,
            grouped: true,
            attribute_cardinality: "0..*".to_string(),
            attribute_in_group_cardinality: "0..*".to_string(),
            rule_strength_id: constants::CORE_MODULE, // placeholder valid SCTID
            content_type_id: constants::CORE_MODULE,  // placeholder valid SCTID
        });
        b.add_mrcm_attribute_range_member(MrcmAttributeRangeRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000024").unwrap(),
                20200731,
                true,
                constants::MRCM_ATTRIBUTE_RANGE_REFERENCE_SET,
                attribute,
            ),
            range_constraint: "<< 49062001".to_string(),
            attribute_rule: String::new(),
            rule_strength_id: constants::CORE_MODULE, // placeholder valid SCTID
            content_type_id: constants::CORE_MODULE,  // placeholder valid SCTID
        });
        b.add_mrcm_module_scope_member(MrcmModuleScopeRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000025").unwrap(),
                20200731,
                true,
                constants::MRCM_MODULE_SCOPE_REFERENCE_SET,
                constants::CORE_MODULE,
            ),
            mrcm_rule_refset_id: constants::MRCM_ATTRIBUTE_RANGE_REFERENCE_SET,
        });
        let store = b.build();

        let domains = store.mrcm_domain_members(constants::MRCM_DOMAIN_REFERENCE_SET, procedure);
        assert_eq!(domains.len(), 1);
        assert_eq!(domains[0].domain_constraint, "<< 71388002");

        let attribute_domains = store.mrcm_attribute_domain_members(
            constants::MRCM_ATTRIBUTE_DOMAIN_REFERENCE_SET,
            attribute,
        );
        assert_eq!(attribute_domains.len(), 1);
        assert!(attribute_domains[0].grouped);

        let attribute_ranges = store
            .mrcm_attribute_range_members(constants::MRCM_ATTRIBUTE_RANGE_REFERENCE_SET, attribute);
        assert_eq!(attribute_ranges.len(), 1);
        assert_eq!(attribute_ranges[0].range_constraint, "<< 49062001");

        let module_scopes = store.mrcm_module_scope_members(
            constants::MRCM_MODULE_SCOPE_REFERENCE_SET,
            constants::CORE_MODULE,
        );
        assert_eq!(module_scopes.len(), 1);
        assert_eq!(
            module_scopes[0].mrcm_rule_refset_id,
            constants::MRCM_ATTRIBUTE_RANGE_REFERENCE_SET
        );

        // Every MRCM refset participates in the unified membership index
        // (spec/08 rule 4), same as every other refset type.
        assert!(store.is_member(constants::MRCM_DOMAIN_REFERENCE_SET, procedure));
        assert!(store.is_member(constants::MRCM_ATTRIBUTE_DOMAIN_REFERENCE_SET, attribute));
        assert!(store.is_member(constants::MRCM_ATTRIBUTE_RANGE_REFERENCE_SET, attribute));
        assert!(store.is_member(
            constants::MRCM_MODULE_SCOPE_REFERENCE_SET,
            constants::CORE_MODULE
        ));
    }

    #[test]
    fn ordered_and_annotation_refset_members_are_queryable_and_span_membership() {
        let thumb = SctId::new_unchecked(127053016); // |Thumb|
        let all_fingers = SctId::new_unchecked(70327001); // |All fingers|

        let mut b = SnapshotStore::builder();
        b.add_ordered_component_member(OrderedComponentRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000026").unwrap(),
                20190731,
                true,
                constants::ORDERED_COMPONENT_TYPE_REFSET,
                thumb,
            ),
            order: 1,
        });
        b.add_ordered_association_member(OrderedAssociationRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000027").unwrap(),
                20190731,
                true,
                constants::ORDERED_ASSOCIATION_TYPE_REFSET,
                thumb,
            ),
            target_component_id: all_fingers,
            order: 1,
        });
        b.add_component_annotation_member(ComponentAnnotationRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000028").unwrap(),
                20190731,
                true,
                constants::COMPONENT_ANNOTATION_REFSET,
                MI,
            ),
            language_dialect_code: "en".to_string(),
            type_id: constants::CORE_MODULE, // placeholder valid SCTID
            value: "Inserm Orphanet".to_string(),
        });
        b.add_member_annotation_member(MemberAnnotationRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000029").unwrap(),
                20190731,
                true,
                constants::MEMBER_ANNOTATION_REFSET,
                MI,
            ),
            referenced_member_id: MemberId::parse("3ddfb6d2-0874-4916-8767-8d48c781d435").unwrap(),
            language_dialect_code: "en".to_string(),
            type_id: constants::CORE_MODULE, // placeholder valid SCTID
            value: "annotation text".to_string(),
        });
        let store = b.build();

        let ordered =
            store.ordered_component_members(constants::ORDERED_COMPONENT_TYPE_REFSET, thumb);
        assert_eq!(ordered.len(), 1);
        assert_eq!(ordered[0].order, 1);

        let associations =
            store.ordered_association_members(constants::ORDERED_ASSOCIATION_TYPE_REFSET, thumb);
        assert_eq!(associations.len(), 1);
        assert_eq!(associations[0].target_component_id, all_fingers);

        let component_annotations =
            store.component_annotation_members(constants::COMPONENT_ANNOTATION_REFSET, MI);
        assert_eq!(component_annotations.len(), 1);
        assert_eq!(component_annotations[0].value, "Inserm Orphanet");

        let member_annotations =
            store.member_annotation_members(constants::MEMBER_ANNOTATION_REFSET, MI);
        assert_eq!(member_annotations.len(), 1);
        assert_eq!(
            member_annotations[0].referenced_member_id,
            MemberId::parse("3ddfb6d2-0874-4916-8767-8d48c781d435").unwrap()
        );

        assert!(store.is_member(constants::ORDERED_COMPONENT_TYPE_REFSET, thumb));
        assert!(store.is_member(constants::ORDERED_ASSOCIATION_TYPE_REFSET, thumb));
        assert!(store.is_member(constants::COMPONENT_ANNOTATION_REFSET, MI));
        assert!(store.is_member(constants::MEMBER_ANNOTATION_REFSET, MI));
    }

    #[test]
    fn all_owl_expression_members_spans_every_refset_and_component() {
        let owl_refset = SctId::compose(9003, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000038").unwrap(),
                20190731,
                true,
                owl_refset,
                MI,
            ),
            owl_expression: "SubClassOf(:22298006 :64572001)".to_string(),
        });
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000039").unwrap(),
                20190731,
                true,
                owl_refset,
                FINDING,
            ),
            owl_expression: "SubClassOf(:404684003 :138875005)".to_string(),
        });
        // Inactive: must not appear.
        b.add_owl_expression_member(OwlExpressionRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000040").unwrap(),
                20190731,
                false,
                owl_refset,
                ROOT,
            ),
            owl_expression: "SubClassOf(:138875005 :138875005)".to_string(),
        });
        let store = b.build();

        let members: Vec<_> = store.all_owl_expression_members().collect();
        assert_eq!(members.len(), 2, "{members:?}");
        assert!(members
            .iter()
            .any(|m| m.owl_expression.contains("22298006")));
        assert!(members
            .iter()
            .any(|m| m.owl_expression.contains("404684003")));
    }

    #[test]
    fn association_sources_reverse_the_association_index() {
        // Historical associations are written on the inactive component,
        // so "what replaced this?" and "what did this replace?" are
        // different lookups. The reverse one had no index before.
        let same_as = SctId::compose(9500, ComponentType::Concept, None).unwrap();
        let retired_a = SctId::compose(9501, ComponentType::Concept, None).unwrap();
        let retired_b = SctId::compose(9502, ComponentType::Concept, None).unwrap();
        let current = SctId::compose(9503, ComponentType::Concept, None).unwrap();
        let other_refset = SctId::compose(9504, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        let association =
            |uuid: u128, refset: SctId, source: SctId, target: SctId, active: bool| {
                AssociationRefsetMember {
                    core: RefsetMemberCore {
                        id: MemberId::from_u128(uuid),
                        effective_time: EffectiveTime::new_unchecked(20190731),
                        active,
                        module_id: constants::CORE_MODULE,
                        refset_id: refset,
                        referenced_component_id: source,
                    },
                    target_component_id: target,
                }
            };
        b.add_association_member(association(1, same_as, retired_b, current, true));
        b.add_association_member(association(2, same_as, retired_a, current, true));
        // A different refset with the same target, and an inactive row.
        b.add_association_member(association(3, other_refset, retired_a, current, true));
        b.add_association_member(association(4, same_as, MI, current, false));
        let store = b.build();

        // Ascending id order, and scoped to the refset asked about.
        assert_eq!(
            store.association_sources(same_as, current),
            &[retired_a, retired_b]
        );
        assert_eq!(
            store.association_sources(other_refset, current),
            &[retired_a]
        );
        // Inactive members are dropped at build time (spec/09 rule 4), so
        // they are absent here exactly as they are from the forward index.
        assert!(!store.association_sources(same_as, current).contains(&MI));
        // The forward direction still answers its own question.
        assert_eq!(
            store.association_members(same_as, retired_a)[0].target_component_id,
            current
        );
        // A target nothing points at, and an unknown refset.
        assert!(store.association_sources(same_as, retired_a).is_empty());
        assert!(store.association_sources(MI, current).is_empty());
    }

    #[test]
    fn member_rows_include_inactive_rows_unlike_every_other_accessor() {
        // The whole point of `member_rows`/`member_components`: unlike
        // `is_member`/`refset_members`/every per-type accessor, an
        // inactive membership must still be visible here, since
        // `{{ M active = false }}` (spec/10 rule 18) has nothing to match
        // otherwise.
        let mut b = SnapshotStore::builder();
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000030").unwrap(),
                20200131,
                false,
                ICD10_MAP,
                MI,
            ),
        });
        let store = b.build();

        assert!(!store.is_member(ICD10_MAP, MI), "inactive: not a member");
        let rows = store.member_rows(ICD10_MAP, MI);
        assert_eq!(rows.len(), 1);
        assert!(!rows[0].active);
        assert_eq!(
            store.member_components(ICD10_MAP).collect::<Vec<_>>(),
            vec![MI],
            "the candidate set must include an inactive-only membership"
        );
    }

    #[test]
    fn member_rows_span_every_refset_type_and_stay_ordered_by_member_uuid() {
        // Two active rows for the same (refset, component) pair, inserted
        // out of UUID order, via a type that previously kept no rows at
        // all in a snapshot (Language) — proving both "every type" and
        // "ordered by member UUID" (spec/09 rule 6).
        let fsn_id = SctId::compose(1005, ComponentType::Description, None).unwrap();
        let later = MemberId::parse("80000000-0000-4000-8000-000000000032").unwrap();
        let earlier = MemberId::parse("80000000-0000-4000-8000-000000000031").unwrap();
        let mut b = SnapshotStore::builder();
        b.add_language_member(LanguageRefsetMember {
            core: core(
                later,
                20200131,
                true,
                constants::GB_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::ACCEPTABLE,
        });
        b.add_language_member(LanguageRefsetMember {
            core: core(
                earlier,
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        let rows = store.member_rows(constants::US_ENGLISH_LANGUAGE_REFSET, fsn_id);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].id, earlier);

        // A component with rows in two different refsets: each refset's
        // `member_rows` sees only its own row, not the other's.
        assert_eq!(
            store.member_rows(constants::GB_ENGLISH_LANGUAGE_REFSET, fsn_id)[0].id,
            later
        );
    }

    #[test]
    fn member_rows_and_member_components_are_empty_for_an_unknown_refset() {
        let store = SnapshotStore::builder().build();
        assert!(store.member_rows(ICD10_MAP, MI).is_empty());
        assert!(store.member_components(ICD10_MAP).next().is_none());
    }

    #[test]
    fn member_refsets_reaches_an_inactive_only_membership() {
        // The `^R` analogue of `member_rows_include_inactive_rows...`:
        // refsets_containing (active-only) must not see this membership,
        // but member_refsets (the index built for {{ M }} after ^R) must.
        let mut b = SnapshotStore::builder();
        b.add_simple_member(SimpleRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000050").unwrap(),
                20200131,
                false,
                ICD10_MAP,
                MI,
            ),
        });
        let store = b.build();

        assert!(store.refsets_containing(MI).next().is_none());
        assert_eq!(
            store.member_refsets(MI).collect::<Vec<_>>(),
            vec![ICD10_MAP]
        );
        assert_eq!(store.all_member_concepts().collect::<Vec<_>>(), vec![MI]);
    }

    #[test]
    fn member_refsets_is_scoped_to_concepts_only() {
        // Mirrors refsets_containing's own scope (spec/10 rule 17): a
        // description referenced component must not appear, even though
        // member_rows/member_components (the type-erased, non-concept-
        // scoped indexes) do see it.
        let fsn_id = SctId::compose(1006, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::parse("80000000-0000-4000-8000-000000000051").unwrap(),
                20190731,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                fsn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        let store = b.build();

        assert!(store.member_refsets(fsn_id).next().is_none());
        assert!(store.all_member_concepts().next().is_none());
        // The type-erased indexes still see it, for contrast.
        assert!(!store
            .member_rows(constants::US_ENGLISH_LANGUAGE_REFSET, fsn_id)
            .is_empty());
    }

    #[test]
    fn member_refsets_is_empty_for_a_concept_with_no_membership() {
        let store = SnapshotStore::builder().build();
        assert!(store.member_refsets(MI).next().is_none());
    }

    #[test]
    fn stated_is_a_and_inactive_descriptions_are_skipped_by_derived_queries() {
        let fsn_id = SctId::compose(8801, ComponentType::Description, None).unwrap();
        let syn_id = SctId::compose(8802, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, 20240101, true));
        b.add_concept(concept(MI, 20240101, true));
        // Stated IS-A must not enter the inferred hierarchy index.
        b.add_relationship(Relationship {
            characteristic_type_id: constants::STATED_RELATIONSHIP,
            ..is_a(1, MI, ROOT)
        });
        // Inactive FSN and inactive preferred synonym must be skipped by fsn()/preferred_term().
        b.add_description(Description {
            id: fsn_id,
            effective_time: EffectiveTime::new_unchecked(20240101),
            active: false,
            module_id: constants::CORE_MODULE,
            concept_id: MI,
            language_code: "en".to_string(),
            type_id: constants::FULLY_SPECIFIED_NAME,
            term: "Retired FSN (disorder)".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_description(Description {
            id: syn_id,
            effective_time: EffectiveTime::new_unchecked(20240101),
            active: false,
            module_id: constants::CORE_MODULE,
            concept_id: MI,
            language_code: "en".to_string(),
            type_id: constants::SYNONYM,
            term: "Retired preferred".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        b.add_language_member(LanguageRefsetMember {
            core: core(
                MemberId::from_u128(8801),
                20240101,
                true,
                constants::US_ENGLISH_LANGUAGE_REFSET,
                syn_id,
            ),
            acceptability_id: constants::PREFERRED,
        });
        // Self-loop IS-A exercises `next != start` in closure(); diamond
        // MI -> {FINDING, DISEASE} -> ROOT exercises `out.insert(next) == false`.
        b.add_concept(concept(FINDING, 20240101, true));
        b.add_concept(concept(DISEASE, 20240101, true));
        b.add_relationship(is_a(2, ROOT, ROOT));
        b.add_relationship(is_a(3, FINDING, ROOT));
        b.add_relationship(is_a(4, DISEASE, ROOT));
        b.add_relationship(is_a(5, MI, FINDING));
        b.add_relationship(is_a(6, MI, DISEASE));
        let store = b.build();

        assert_eq!(store.parents(MI), &[DISEASE, FINDING]);
        assert_eq!(store.ancestors(MI), HashSet::from([DISEASE, FINDING, ROOT]));
        assert!(store.fsn(MI).is_none());
        assert!(store
            .preferred_term(MI, constants::US_ENGLISH_LANGUAGE_REFSET)
            .is_none());
        assert!(store.ancestors(ROOT).is_empty());
    }
}

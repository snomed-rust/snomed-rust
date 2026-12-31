//! Fuzzes snapshot construction from arbitrary row sets
//! (`spec/09-versioning.md`).
//!
//! Unlike the text targets, the input here is decoded into RF2 *rows*, so
//! what gets exercised is the builder's version resolution and its derived
//! indexes — the part of the workspace every query is built on. The
//! properties asserted are spec/09's own rules, not incidental behavior.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::collections::{BTreeSet, HashMap};

use libfuzzer_sys::fuzz_target;
use snomed_core::constants::ROOT_CONCEPT;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_fuzz::{canonical_dump, snapshot_from, RowSpec};

fuzz_target!(|rows: Vec<RowSpec>| {
    if rows.is_empty() {
        return;
    }
    let store = snapshot_from(&rows);

    // Rule 2: the retained version of each concept is the one with the
    // greatest effectiveTime among the rows carrying that id.
    let mut latest: HashMap<SctId, EffectiveTime> = HashMap::new();
    for spec in &rows {
        if let Some(c) = spec.concept() {
            let slot = latest.entry(c.id).or_insert(c.effective_time);
            if c.effective_time > *slot {
                *slot = c.effective_time;
            }
        }
    }
    for (id, time) in &latest {
        let kept = store.concept(*id).expect("every added concept is present");
        assert_eq!(kept.effective_time, *time, "latest effectiveTime must win");
    }
    assert_eq!(store.concept_count(), latest.len());

    // Rule 3: insertion order must not affect the result — and rule 6
    // makes that testable as string equality, since every sequence the
    // store exposes is ordered.
    let mut reversed: Vec<RowSpec> = rows.clone();
    reversed.reverse();
    let reversed_store = snapshot_from(&reversed);
    assert_eq!(
        canonical_dump(&store),
        canonical_dump(&reversed_store),
        "snapshot construction must be insertion-order independent"
    );

    // Rule 1: all member types share one UUID space.
    let mut seen = BTreeSet::new();
    for rid in store.member_refset_ids() {
        for cid in store.member_components(rid) {
            for row in store.member_rows(rid, cid) {
                assert!(seen.insert(row.id));
            }
        }
    }
    // Every finding, not only the ids, ignores arrival order (spec/09 rule 6).
    assert_eq!(store.validate(), reversed_store.validate());

    // Rule 6: global derived id sequences ascend.
    let active_ids: Vec<SctId> = store.active_concepts().map(|c| c.id).collect();
    assert!(
        active_ids.windows(2).all(|w| w[0] < w[1]),
        "active_concepts ascend"
    );
    let refset_ids: Vec<SctId> = store.refset_ids().collect();
    assert!(
        refset_ids.windows(2).all(|w| w[0] < w[1]),
        "refset_ids ascend"
    );
    let member_refset_ids: Vec<SctId> = store.member_refset_ids().collect();
    assert!(
        member_refset_ids.windows(2).all(|w| w[0] < w[1]),
        "member_refset_ids ascend"
    );
    let all_member_concepts: Vec<SctId> = store.all_member_concepts().collect();
    assert!(
        all_member_concepts.windows(2).all(|w| w[0] < w[1]),
        "all_member_concepts ascend"
    );

    // ^ (refset_members) and ^R (refsets_containing) agree with is_member
    // (spec/08 rule 4, spec/10 rule 17).
    for &rid in &refset_ids {
        let members: Vec<SctId> = store.refset_members(rid).collect();
        assert!(
            members.windows(2).all(|w| w[0] < w[1]),
            "refset_members ascend"
        );
        for cid in members {
            assert!(store.is_member(rid, cid));
            if cid.component_type() == Some(ComponentType::Concept) {
                assert!(store.refsets_containing(cid).any(|r| r == rid));
            }
        }
    }

    // spec/07-identifier-file rules 2-3: latest effectiveTime wins per
    // (identifierSchemeId, alternateIdentifier), inactive stays stored but
    // does not resolve, and insertion order does not matter.
    let mut alt_latest: HashMap<(SctId, String), EffectiveTime> = HashMap::new();
    for spec in &rows {
        if let Some(a) = spec.alternate_identifier() {
            let key = (a.identifier_scheme_id, a.alternate_identifier);
            let slot = alt_latest.entry(key).or_insert(a.effective_time);
            if a.effective_time > *slot {
                *slot = a.effective_time;
            }
        }
    }
    for ((scheme, code), time) in &alt_latest {
        let kept = store
            .alternate_identifier(*scheme, code)
            .expect("added alternate identifier is present");
        assert_eq!(kept.effective_time, *time, "latest effectiveTime must win");
        assert_eq!(
            store.alternate_identifier(*scheme, code),
            reversed_store.alternate_identifier(*scheme, code),
            "alternate identifier tie-break must be insertion-order independent"
        );
        assert_eq!(
            store.resolve_alternate_identifier(*scheme, code),
            kept.active.then_some(kept.referenced_component_id)
        );
    }

    for spec in &rows {
        if let Some(m) = spec.language_member() {
            assert_eq!(
                store.acceptability(m.core.refset_id, m.core.referenced_component_id),
                reversed_store.acceptability(m.core.refset_id, m.core.referenced_component_id),
                "language acceptability must be insertion-order independent"
            );
        }
    }

    for id in latest.keys().copied() {
        // Rule 6: id sequences ascend.
        let parents = store.parents(id);
        assert!(parents.windows(2).all(|w| w[0] < w[1]), "parents ascend");
        assert!(
            store.children(id).windows(2).all(|w| w[0] < w[1]),
            "children ascend"
        );
        let description_ids: Vec<SctId> = store.descriptions_of(id).map(|d| d.id).collect();
        assert!(description_ids.windows(2).all(|w| w[0] < w[1]));

        // spec/07: hierarchy edges are exactly active + inferred + IS-A.
        for &parent in parents {
            assert!(store.relationships_of(id).any(|r| {
                r.active && r.is_inferred() && r.is_is_a() && r.destination_id == parent
            }));
            // The reverse index agrees with the forward one.
            assert!(store.children(parent).contains(&id));
        }

        // Traversal terminates on any shape, cycles included, and agrees
        // with the pairwise test.
        for ancestor in store.ancestors(id) {
            assert_ne!(ancestor, id);
            assert!(store.is_ancestor_of(ancestor, id));
            assert!(store.subsumes(ancestor, id));
        }
        assert!(
            !store.is_ancestor_of(id, id),
            "strict ancestry excludes self"
        );
        assert!(store.subsumes(id, id), "subsumption is reflexive");
    }

    // Validation runs over anything the builder accepted, and its report
    // is self-consistent.
    let report = store.validate();
    assert_eq!(report.is_clean(), report.issue_count() == 0);
    let mut sources: Vec<_> = rows
        .iter()
        .filter_map(|row| {
            row.relationship()
                .map(|r| r.source_id)
                .or_else(|| row.concrete_value().map(|r| r.source_id))
        })
        .collect();
    sources.sort_unstable();
    sources.dedup();
    // Both relationship shapes require a loaded source (spec/07 rule 5).
    // Query the source indexes so superseded row versions do not count.
    let mut dangling = BTreeSet::new();
    for &source in &sources {
        if !latest.contains_key(&source) {
            dangling.extend(store.relationships_of(source).map(|r| r.id));
            dangling.extend(store.relationship_concrete_values_of(source).map(|r| r.id));
        }
    }
    assert_eq!(
        report.dangling_relationship_sources,
        Vec::from_iter(dangling)
    );

    // An independent reachability check on the bounded synthetic id space:
    // a cycle starts with a parent edge and has a path back (spec/07 rule 3).
    sources.retain(|&id| {
        store
            .parents(id)
            .iter()
            .any(|&p| p == id || store.is_ancestor_of(id, p))
    });
    assert_eq!(report.cyclic_concepts, sources);
    // Reconstruct both categories from the relationship rows (spec/07 rule 2).
    let mut rootless = Vec::new();
    let mut inactive_only = Vec::new();
    for id in active_ids.into_iter().filter(|&id| id != ROOT_CONCEPT) {
        let parents: Vec<_> = store
            .relationships_of(id)
            .filter(|r| r.active && r.is_inferred() && r.is_is_a())
            .map(|r| r.destination_id)
            .collect();
        if parents.is_empty() {
            rootless.push(id);
        } else if parents
            .iter()
            .all(|p| latest.contains_key(p) && !store.is_active(*p))
        {
            inactive_only.push(id);
        }
    }
    assert_eq!(report.rootless_concepts, rootless);
    assert_eq!(report.concepts_with_only_inactive_parents, inactive_only);
});

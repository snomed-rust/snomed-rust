//! Fuzzes `HistoryStore` over arbitrary row sets (`spec/09-versioning.md`'s
//! History construction rules).
//!
//! History keeps *every* version rather than resolving one, so its rules
//! are the mirror image of the snapshot target's: versions come back
//! sorted ascending (rule 3), and point-in-time reconstruction returns the
//! greatest version at or before the asked-for date (rule 4).
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::SctId;
use snomed_core::time::EffectiveTime;
use snomed_fuzz::{history_from, RowSpec};

fn check_timeline<T: PartialEq + std::fmt::Debug>(
    history: &[T],
    reversed_history: &[T],
    at: EffectiveTime,
    at_fn: impl Fn(EffectiveTime) -> Option<T>,
    reversed_at_fn: impl Fn(EffectiveTime) -> Option<T>,
    time_of: impl Fn(&T) -> EffectiveTime,
) {
    assert!(!history.is_empty(), "an added row has history");
    assert_eq!(
        history, reversed_history,
        "history ordering must be independent of insertion order (spec/09 rules 3 and 5)"
    );
    assert!(
        history.windows(2).all(|w| time_of(&w[0]) <= time_of(&w[1])),
        "versions are sorted ascending"
    );
    let expected = history.iter().rfind(|row| time_of(row) <= at);
    let found = at_fn(at);
    assert_eq!(
        found.as_ref(),
        expected,
        "point-in-time picks the greatest <= at"
    );
    assert_eq!(
        reversed_at_fn(at).as_ref(),
        expected,
        "point-in-time must be independent of insertion order"
    );

    let newest = history.last().expect("non-empty");
    let after = EffectiveTime::new_unchecked(time_of(newest).as_u32() + 1);
    assert_eq!(at_fn(after).as_ref(), Some(newest));
}

fuzz_target!(|input: (Vec<RowSpec>, u8)| {
    let (rows, at_day) = input;
    if rows.is_empty() {
        return;
    }
    let store = history_from(&rows);
    let mut reversed_rows = rows.clone();
    reversed_rows.reverse();
    let reversed_store = history_from(&reversed_rows);
    let at = EffectiveTime::new_unchecked(20200100 + u32::from(at_day % 32));

    let concept_ids: Vec<SctId> = rows
        .iter()
        .filter_map(|r| r.concept().map(|c| c.id))
        .collect();
    for id in concept_ids {
        check_timeline(
            store.concept_history(id),
            reversed_store.concept_history(id),
            at,
            |t| store.concept_at(id, t).cloned(),
            |t| reversed_store.concept_at(id, t).cloned(),
            |c| c.effective_time,
        );
        // Component types keep separate histories (spec/09 rule 5): a
        // concept id never answers for a relationship id, and vice versa.
        assert!(store.relationship_concrete_value_history(id).is_empty());
    }

    let description_ids: Vec<SctId> = rows
        .iter()
        .filter_map(|r| r.description().map(|d| d.id))
        .collect();
    for id in description_ids {
        check_timeline(
            store.description_history(id),
            reversed_store.description_history(id),
            at,
            |t| store.description_at(id, t).cloned(),
            |t| reversed_store.description_at(id, t).cloned(),
            |d| d.effective_time,
        );
    }

    let relationship_ids: Vec<SctId> = rows
        .iter()
        .filter_map(|r| r.relationship().map(|r| r.id))
        .collect();
    for id in relationship_ids {
        check_timeline(
            store.relationship_history(id),
            reversed_store.relationship_history(id),
            at,
            |t| store.relationship_at(id, t).cloned(),
            |t| reversed_store.relationship_at(id, t).cloned(),
            |r| r.effective_time,
        );
    }

    let concrete_ids: Vec<SctId> = rows
        .iter()
        .filter_map(|r| r.concrete_value().map(|v| v.id))
        .collect();
    for id in concrete_ids {
        check_timeline(
            store.relationship_concrete_value_history(id),
            reversed_store.relationship_concrete_value_history(id),
            at,
            |t| store.relationship_concrete_value_at(id, t).cloned(),
            |t| {
                reversed_store
                    .relationship_concrete_value_at(id, t)
                    .cloned()
            },
            |v| v.effective_time,
        );
    }

    let member_ids: Vec<MemberId> = rows
        .iter()
        .filter_map(|r| r.simple_member().map(|m| m.core.id))
        .collect();
    for id in member_ids {
        check_timeline(
            store.simple_member_history(id),
            reversed_store.simple_member_history(id),
            at,
            |t| store.simple_member_at(id, t).cloned(),
            |t| reversed_store.simple_member_at(id, t).cloned(),
            |m| m.core.effective_time,
        );
    }

    let language_member_ids: Vec<MemberId> = rows
        .iter()
        .filter_map(|r| r.language_member().map(|m| m.core.id))
        .collect();
    for id in language_member_ids {
        check_timeline(
            store.language_member_history(id),
            reversed_store.language_member_history(id),
            at,
            |t| store.language_member_at(id, t).cloned(),
            |t| reversed_store.language_member_at(id, t).cloned(),
            |m| m.core.effective_time,
        );
    }

    // spec/07-identifier-file rule 4: alternate identifiers keep full history
    // keyed by (identifierSchemeId, alternateIdentifier).
    let alternate_keys: Vec<(SctId, String)> = rows
        .iter()
        .filter_map(|r| {
            r.alternate_identifier()
                .map(|a| (a.identifier_scheme_id, a.alternate_identifier))
        })
        .collect();
    for (scheme, code) in alternate_keys {
        check_timeline(
            store.alternate_identifier_history(scheme, &code),
            reversed_store.alternate_identifier_history(scheme, &code),
            at,
            |t| store.alternate_identifier_at(scheme, &code, t).cloned(),
            |t| {
                reversed_store
                    .alternate_identifier_at(scheme, &code, t)
                    .cloned()
            },
            |a| a.effective_time,
        );
    }
});

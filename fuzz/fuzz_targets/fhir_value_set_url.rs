//! Fuzzes FHIR implicit value set URL parsing, including its
//! percent-decoding (`spec/11-fhir.md`).
//!
//! The decoder walks raw bytes and reassembles a `String`, so the
//! properties worth asserting are that it never panics on a truncated or
//! non-hex escape, never produces invalid UTF-8, and is deterministic.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::{constants, Concept, EffectiveTime, MemberId};
use snomed_fhir::{expand, parse_implicit_value_set, ExpandOptions, ImplicitValueSet};
use snomed_rf2::refset::{RefsetDescriptorRefsetMember, RefsetMemberCore};
use snomed_store::SnapshotStore;
use std::sync::OnceLock;

static STORE: OnceLock<SnapshotStore> = OnceLock::new();

fn empty_refset_store() -> SnapshotStore {
    let id = snomed_fuzz::concept_id(7100);
    let mut builder = SnapshotStore::builder();
    let effective_time = EffectiveTime::new_unchecked(20240101);
    builder.add_concept(Concept {
        id,
        effective_time,
        active: true,
        module_id: constants::CORE_MODULE,
        definition_status_id: constants::PRIMITIVE,
    });
    builder.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
        core: RefsetMemberCore {
            id: MemberId::from_u128(1),
            effective_time,
            active: true,
            module_id: constants::CORE_MODULE,
            refset_id: constants::REFSET_DESCRIPTOR,
            referenced_component_id: id,
        },
        attribute_description_id: constants::ROOT_CONCEPT,
        attribute_type_id: constants::ROOT_CONCEPT,
        attribute_order: 0,
    });
    builder.build()
}

fuzz_target!(|data: &str| {
    let first = parse_implicit_value_set(data);
    let second = parse_implicit_value_set(data);
    assert_eq!(first, second, "parsing must be deterministic");

    let Ok(value_set) = first else { return };
    match value_set {
        // A decoded payload is a `String`, so it is UTF-8 by construction;
        // what matters is that decoding never invented a delimiter — the
        // `?`/`fhir_vs=` splits happen before it.
        ImplicitValueSet::Ecl(_) => {
            // Only the `?` and `fhir_vs=` splits happen on the raw text;
            // the `ecl/` sub-form prefix is matched *after* decoding by
            // deliberate, unit-tested design (`isa%2f...` parses — see
            // `percent_encoded_urls_decode`), so `fhir_vs=ecl%2F...` is
            // legitimately accepted and the raw text need not contain
            // `fhir_vs=ecl/` literally. Asserting that it did was an
            // oracle bug this target tripped in CI on 2026-08-26.
            assert!(data.contains("fhir_vs="));
        }
        ImplicitValueSet::IsA(id) | ImplicitValueSet::Refset(id) => {
            // An accepted id is a fully valid SCTID (spec/04), whether it
            // arrived encoded or not.
            assert!(matches!(id.partition(), 0..=2 | 10..=12));
        }
        ImplicitValueSet::AllRefsets => {
            // Every accepted encoding lists the empty refset once, while
            // the descriptor refset itself has no concept (spec/11 rules 6 and 8).
            let store = STORE.get_or_init(empty_refset_store);
            let page = expand(store, data, &ExpandOptions::default()).unwrap();
            assert_eq!(page.total, 1);
            assert_eq!(page.contains.len(), 1);
            assert_eq!(page.contains[0].code, snomed_fuzz::concept_id(7100));
        }
        ImplicitValueSet::AllConcepts => {}
    }
});

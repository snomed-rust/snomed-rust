//! Fuzzes the RF2 streaming reader (`spec/05`..`spec/08`) over arbitrary
//! bytes: a malformed file must surface as a typed error on the offending
//! row, never a panic, and never a silently accepted row.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use libfuzzer_sys::fuzz_target;
use snomed_core::components::{
    AlternateIdentifier, Concept, Description, Relationship, RelationshipConcreteValue,
};
use snomed_core::member_id::MemberId;
use snomed_core::sctid::ComponentType;
use snomed_rf2::refset::{
    AssociationRefsetMember, AttributeValueRefsetMember, ComponentAnnotationRefsetMember,
    DescriptionTypeRefsetMember, ExtendedMapRefsetMember, LanguageRefsetMember,
    MemberAnnotationRefsetMember, ModuleDependencyRefsetMember, MrcmAttributeDomainRefsetMember,
    MrcmAttributeRangeRefsetMember, MrcmDomainRefsetMember, MrcmModuleScopeRefsetMember,
    OrderedAssociationRefsetMember, OrderedComponentRefsetMember, OwlExpressionRefsetMember,
    RefsetDescriptorRefsetMember, SimpleMapRefsetMember, SimpleRefsetMember,
};
use snomed_rf2::{Rf2Error, Rf2Reader, Rf2Record};

/// Feeds `data` to `T` two ways — as a whole file through [`Rf2Reader`],
/// and as one tab-split row straight into the public
/// [`Rf2Record::parse_fields`] — running `check` on every accepted row.
fn drain<T: Rf2Record>(data: &[u8], check: fn(&T)) {
    // `parse_fields` is public, so it owns its own column-count check
    // rather than trusting a reader to have made it (spec/08 rule 2).
    if let Ok(text) = std::str::from_utf8(data) {
        let fields: Vec<&str> = text.split('\t').collect();
        if let Ok(record) = T::parse_fields(&fields) {
            assert_eq!(fields.len(), T::HEADER.len());
            check(&record);
        }
    }

    let Ok(reader) = Rf2Reader::<_, T>::new(data) else {
        return;
    };
    for row in reader {
        match row {
            Ok(record) => check(&record),
            Err(Rf2Error::Field { line, column, .. }) => {
                assert!(line >= 2);
                assert!(T::HEADER.contains(&column));
            }
            Err(Rf2Error::ColumnCount {
                line,
                expected,
                found,
            }) => {
                assert!(line >= 2);
                assert_eq!(expected, T::HEADER.len());
                assert_ne!(found, expected);
            }
            _ => {}
        }
    }
}

/// Component files: the `id` carries the partition of the component type
/// the file holds (spec/05 rule 1, spec/06 rule 1, spec/07 rule 1).
fn concept(c: &Concept) {
    assert_eq!(c.id.component_type(), Some(ComponentType::Concept));
}
fn description(d: &Description) {
    assert_eq!(d.id.component_type(), Some(ComponentType::Description));
    assert!(!d.term.is_empty() && !d.language_code.is_empty());
}
fn relationship(r: &Relationship) {
    assert_eq!(r.id.component_type(), Some(ComponentType::Relationship));
}
fn concrete(r: &RelationshipConcreteValue) {
    assert_eq!(r.id.component_type(), Some(ComponentType::Relationship));
}
/// spec/07-identifier-file rule 1: the identifier itself is never empty.
fn alternate(a: &AlternateIdentifier) {
    assert!(!a.alternate_identifier.is_empty());
}
/// Refset members: the id renders canonically (spec/08 rule 1).
fn member(id: &MemberId) {
    let rendered = id.to_string();
    assert_eq!(rendered, rendered.to_ascii_lowercase());
    assert_eq!(MemberId::parse(&rendered), Ok(*id));
}

fuzz_target!(|data: &[u8]| {
    // The header decides which record type a file is; feed each candidate the
    // same bytes so one corpus exercises every parser.
    drain::<Concept>(data, concept);
    drain::<Description>(data, description);
    drain::<Relationship>(data, relationship);
    drain::<RelationshipConcreteValue>(data, concrete);
    drain::<AlternateIdentifier>(data, alternate);
    macro_rules! members {
        ($($t:ty),* $(,)?) => {$(
            drain::<$t>(data, |m: &$t| member(&m.core.id));
        )*};
    }
    members!(
        SimpleRefsetMember,
        LanguageRefsetMember,
        AssociationRefsetMember,
        AttributeValueRefsetMember,
        SimpleMapRefsetMember,
        ExtendedMapRefsetMember,
        OwlExpressionRefsetMember,
        ModuleDependencyRefsetMember,
        RefsetDescriptorRefsetMember,
        DescriptionTypeRefsetMember,
        MrcmDomainRefsetMember,
        MrcmAttributeDomainRefsetMember,
        MrcmAttributeRangeRefsetMember,
        MrcmModuleScopeRefsetMember,
        OrderedComponentRefsetMember,
        OrderedAssociationRefsetMember,
        ComponentAnnotationRefsetMember,
        MemberAnnotationRefsetMember,
    );

    // An arbitrary body may contain blank, malformed, or non-UTF-8 rows.
    // The final one-column row must still report its physical line number,
    // unless `data` contains a single line over the 16 MiB cap (`spec/01`),
    // in which case reading stops early with `LineTooLong`.
    let mut file = Concept::HEADER.join("\t").into_bytes();
    file.push(b'\n');
    file.extend_from_slice(data);
    file.extend_from_slice(b"\nwrong count");
    let expected_line = 3 + data.iter().filter(|&&b| b == b'\n').count();
    let last = Rf2Reader::<_, Concept>::new(file.as_slice())
        .unwrap()
        .last();
    assert!(
        matches!(
            last,
            Some(Err(Rf2Error::ColumnCount { line, .. }))
                if usize::try_from(line) == Ok(expected_line)
        ) || matches!(
            last,
            Some(Err(Rf2Error::LineTooLong { limit, .. })) if file.len() > limit
        )
    );
});

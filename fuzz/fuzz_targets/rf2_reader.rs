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
use snomed_rf2::refset::{
    AssociationRefsetMember, AttributeValueRefsetMember, ComponentAnnotationRefsetMember,
    DescriptionTypeRefsetMember, ExtendedMapRefsetMember, LanguageRefsetMember,
    MemberAnnotationRefsetMember, ModuleDependencyRefsetMember, MrcmAttributeDomainRefsetMember,
    MrcmAttributeRangeRefsetMember, MrcmDomainRefsetMember, MrcmModuleScopeRefsetMember,
    OrderedAssociationRefsetMember, OrderedComponentRefsetMember, OwlExpressionRefsetMember,
    RefsetDescriptorRefsetMember, SimpleMapRefsetMember, SimpleRefsetMember,
};
use snomed_rf2::{Rf2Error, Rf2Reader, Rf2Record};

fn drain<T: Rf2Record>(data: &[u8]) {
    let Ok(reader) = Rf2Reader::<_, T>::new(data) else {
        return;
    };
    for row in reader {
        match row {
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

fuzz_target!(|data: &[u8]| {
    // The header decides which record type a file is; feed each candidate the
    // same bytes so one corpus exercises every parser.
    drain::<Concept>(data);
    drain::<Description>(data);
    drain::<Relationship>(data);
    drain::<RelationshipConcreteValue>(data);
    drain::<AlternateIdentifier>(data);
    drain::<SimpleRefsetMember>(data);
    drain::<LanguageRefsetMember>(data);
    drain::<AssociationRefsetMember>(data);
    drain::<AttributeValueRefsetMember>(data);
    drain::<SimpleMapRefsetMember>(data);
    drain::<ExtendedMapRefsetMember>(data);
    drain::<OwlExpressionRefsetMember>(data);
    drain::<ModuleDependencyRefsetMember>(data);
    drain::<RefsetDescriptorRefsetMember>(data);
    drain::<DescriptionTypeRefsetMember>(data);
    drain::<MrcmDomainRefsetMember>(data);
    drain::<MrcmAttributeDomainRefsetMember>(data);
    drain::<MrcmAttributeRangeRefsetMember>(data);
    drain::<MrcmModuleScopeRefsetMember>(data);
    drain::<OrderedComponentRefsetMember>(data);
    drain::<OrderedAssociationRefsetMember>(data);
    drain::<ComponentAnnotationRefsetMember>(data);
    drain::<MemberAnnotationRefsetMember>(data);

    // An arbitrary body may contain blank, malformed, or non-UTF-8 rows.
    // The final one-column row must still report its physical line number.
    let mut file = Concept::HEADER.join("\t").into_bytes();
    file.push(b'\n');
    file.extend_from_slice(data);
    file.extend_from_slice(b"\nwrong count");
    let expected_line = 3 + data.iter().filter(|&&b| b == b'\n').count();
    let last = Rf2Reader::<_, Concept>::new(file.as_slice())
        .unwrap()
        .last();
    assert!(matches!(last, Some(Err(Rf2Error::ColumnCount { line, .. }))
        if usize::try_from(line) == Ok(expected_line)));
});

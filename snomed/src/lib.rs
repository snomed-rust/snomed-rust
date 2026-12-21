//! SNOMED CT for Rust — facade crate.
//!
//! Re-exports the workspace crates under one roof:
//!
//! - [`core`] ([`snomed_core`]) — SCTIDs, components, constants;
//! - [`rf2`] ([`snomed_rf2`]) — RF2 release file parsing;
//! - [`store`] ([`snomed_store`]) — snapshot store, history/audit queries,
//!   and hierarchy queries;
//! - [`ecl`] ([`snomed_ecl`]) — Expression Constraint Language
//!   (hierarchy/refset/set operators, refinements, concrete values,
//!   `{{ C }}`/`{{ D }}`/`{{ M }}` filters, and history supplements);
//! - [`fhir`] ([`snomed_fhir`]) — FHIR terminology service building blocks:
//!   `$subsumes`, `$lookup`, `$expand`;
//! - [`owl`] ([`snomed_owl`]) — parser for the OWL 2 functional-syntax
//!   subset used in the OWL Expression reference set;
//! - [`classify`] ([`snomed_classify`]) — EL-profile subsumption
//!   classifier over `snomed_owl::Axiom`s, plus necessary normal form
//!   (RF2 relationship) generation on top of it;
//! - [`random`] ([`snomed_random`]) — seeded, fictional random releases
//!   for demos, tests, and benchmarks (spec/15).
//!
//! ```
//! use snomed::prelude::*;
//!
//! let concepts = "id\teffectiveTime\tactive\tmoduleId\tdefinitionStatusId\n\
//!     138875005\t20190731\t1\t900000000000207008\t900000000000074008\n";
//! let mut builder = SnapshotStore::builder();
//! builder.add_concepts(read_all::<_, Concept>(concepts.as_bytes()).unwrap());
//! let store = builder.build();
//! assert!(store.is_active(constants::ROOT_CONCEPT));
//! ```
//!
//! # Trademarks
//!
//! SNOMED®, SNOMED CT®, and IHTSDO® are registered trademarks of
//! International Health Terminology Standards Development Organisation
//! (IHTSDO). Use of the trademarks does not constitute endorsement of this
//! product by IHTSDO. This project is an independent work: it is not
//! affiliated with, endorsed by, or certified by SNOMED International, and it
//! ships no SNOMED CT content.

#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md: this workspace contains no `unsafe`, and
// the compiler enforces that rather than a grep.

pub use snomed_classify as classify;
pub use snomed_core as core;
pub use snomed_ecl as ecl;
pub use snomed_fhir as fhir;
pub use snomed_owl as owl;
pub use snomed_random as random;
pub use snomed_rf2 as rf2;
pub use snomed_store as store;

/// The commonly needed names in one import.
pub mod prelude {
    pub use snomed_core::components::{
        AlternateIdentifier, Concept, Description, Relationship, RelationshipConcreteValue,
    };
    pub use snomed_core::concrete_value::{ConcreteValue, ConcreteValueError};
    pub use snomed_core::constants;
    pub use snomed_core::member_id::{MemberId, MemberIdError};
    pub use snomed_core::sctid::{ComponentType, SctId, SctIdError};
    pub use snomed_core::time::{EffectiveTime, EffectiveTimeError};
    pub use snomed_rf2::error::Rf2Error;
    pub use snomed_rf2::filename::ReleaseFileName;
    pub use snomed_rf2::reader::{read_all, Rf2Reader};
    pub use snomed_rf2::refset::{
        AssociationRefsetMember, AttributeValueRefsetMember, ComponentAnnotationRefsetMember,
        DescriptionTypeRefsetMember, ExtendedMapRefsetMember, LanguageRefsetMember,
        MemberAnnotationRefsetMember, ModuleDependencyRefsetMember,
        MrcmAttributeDomainRefsetMember, MrcmAttributeRangeRefsetMember, MrcmDomainRefsetMember,
        MrcmModuleScopeRefsetMember, OrderedAssociationRefsetMember, OrderedComponentRefsetMember,
        OwlExpressionRefsetMember, RefsetDescriptorRefsetMember, RefsetMemberCore,
        SimpleMapRefsetMember, SimpleRefsetMember,
    };
    pub use snomed_rf2::release_type::ReleaseType;
    pub use snomed_store::{
        list_release_files, HistoryStore, HistoryStoreBuilder, LoadError, LoadReport,
        SnapshotStore, SnapshotStoreBuilder, ValidationReport,
    };

    pub use snomed_ecl::{
        evaluate as evaluate_ecl, parse as parse_ecl, AttributeConstraint, EclError,
        ExpressionConstraint, FocusConcept, HierarchyOp, HistorySupplement, RefinementConstraint,
        RefsetOperand, SimpleExpressionConstraint,
    };

    pub use snomed_fhir::{
        expand, lookup, parse_implicit_value_set, subsumes, Designation, DesignationUse,
        ExpandOptions, Expansion, ExpansionContains, FhirError, ImplicitValueSet, LookupProperty,
        LookupResult, SubsumeOutcome, SNOMED_CT_SYSTEM,
    };

    pub use snomed_owl::{
        parse as parse_owl, Axiom, ClassExpression, Literal as OwlLiteral,
        ObjectPropertyExpression, OwlError,
    };

    pub use snomed_classify::{
        classify, necessary_normal_form, Attribute as NnfAttribute, Classification,
        ClassificationReport, NecessaryNormalForm, NecessaryNormalFormReport, SkippedConstruct,
    };
}

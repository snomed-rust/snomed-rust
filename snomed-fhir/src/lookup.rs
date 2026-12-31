//! `CodeSystem/$lookup` (Concept Look Up & Decomposition), per
//! `spec/11-fhir.md`.

use std::collections::HashSet;

use snomed_classify::{NecessaryNormalForm, NecessaryNormalFormReport};
use snomed_core::concrete_value::ConcreteValue;
use snomed_core::constants;
use snomed_core::sctid::SctId;
use snomed_store::SnapshotStore;

use crate::error::FhirError;
use crate::normal_form;
use crate::SNOMED_CT_SYSTEM;

/// The `$lookup` output, mapped onto what a `SnapshotStore` can answer
/// (spec/11's `$lookup` table). Not a FHIR `Parameters` resource — a
/// hosting server builds that from these fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LookupResult {
    /// Display identifier for the code system: always `"SNOMED CT"`.
    pub name: &'static str,
    /// Passed through from the caller-supplied version, if given — a
    /// `SnapshotStore` doesn't track its own release provenance.
    pub version: Option<String>,
    /// The preferred term in `language_refset` if one was given and
    /// found, else the active FSN, else `None` if this concept has no
    /// locatable description at all (a real code, just description-less
    /// data — distinct from `FhirError::UnknownCode`, which means the
    /// code itself doesn't resolve to a concept).
    pub display: Option<String>,
    /// The active `TextDefinition` description term, if one is loaded
    /// (spec/06) — SNOMED CT text definitions are optional, sparse
    /// licensed content.
    pub definition: Option<String>,
    /// Every active FSN/synonym description, each with its
    /// preferred/acceptable/unspecified use in `language_refset`.
    /// `TextDefinition` rows are excluded here — they're already covered
    /// by `definition`.
    pub designation: Vec<Designation>,
    /// The requested (or, if none were requested, the default) set of
    /// properties this crate can compute.
    pub property: Vec<LookupProperty>,
}

/// One `$lookup` `designation` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Designation {
    /// The description's `typeId`: [`constants::FULLY_SPECIFIED_NAME`] or
    /// [`constants::SYNONYM`] (spec/11 rule 10).
    pub type_id: SctId,
    pub language_code: String,
    pub value: String,
    pub use_: DesignationUse,
}

/// Where a designation's acceptability came from `language_refset`, per
/// the RF2 Language reference set's `acceptabilityId` (spec/08).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DesignationUse {
    Preferred,
    Acceptable,
    /// No `language_refset` was given, or this description isn't an
    /// active member of it.
    Unspecified,
}

/// A `$lookup` `property` this crate can compute, with its value.
#[derive(Debug, Clone, PartialEq, Eq)]
/// `#[non_exhaustive]` per `spec/rust-api-stability.md`: spec/11's
/// "Not yet implemented" property list is expected to shrink into new
/// variants here, and a caller renders whatever it is handed.
#[non_exhaustive]
pub enum LookupProperty {
    Inactive(bool),
    ModuleId(SctId),
    SufficientlyDefined(bool),
    /// One entry per direct supertype, from FHIR's standard `parent`
    /// property (spec/11). The IS-A relationships this reports are also
    /// reachable by asking for `116680003` as a property code, which
    /// returns them as ordinary concept model attributes instead.
    Parent(SctId),
    /// One entry per direct subtype, FHIR's standard `child` property.
    Child(SctId),
    /// A concept model attribute: the FHIR property *code* is the
    /// attribute type's own SCTID (spec/11), and the value is the target
    /// concept. One entry per matching active inferred relationship.
    ConceptModelAttribute {
        type_id: SctId,
        value: SctId,
    },
    /// A concept model attribute whose value is a literal rather than a
    /// concept — spec/07's `RelationshipConcreteValues` rows (a drug
    /// strength, say). Reported under the same property code as
    /// [`LookupProperty::ConceptModelAttribute`]; the two differ only in
    /// what kind of value the release states.
    ConceptModelConcreteValue {
        type_id: SctId,
        value: ConcreteValue,
    },
    /// SNOMED CT Compositional Grammar text for the concept's necessary
    /// normal form, with `|term|` labels (spec/11, `crate::normal_form`).
    /// Only returned when `lookup`'s `nnf_report` parameter is `Some`.
    NormalForm(String),
    /// Same as `NormalForm`, without `|term|` labels or whitespace.
    NormalFormTerse(String),
}

impl LookupProperty {
    /// The FHIR property `code` this value would be reported under.
    ///
    /// Returns an owned `String` because concept model attribute codes
    /// are SCTIDs, decided by the release rather than by this crate
    /// (spec/11) — the fixed property names are still fixed, they just
    /// share one return type with the dynamic ones.
    pub fn code(&self) -> String {
        match self {
            LookupProperty::Inactive(_) => "inactive".to_string(),
            LookupProperty::ModuleId(_) => "moduleId".to_string(),
            LookupProperty::SufficientlyDefined(_) => "sufficientlyDefined".to_string(),
            LookupProperty::NormalForm(_) => "normalForm".to_string(),
            LookupProperty::NormalFormTerse(_) => "normalFormTerse".to_string(),
            LookupProperty::Parent(_) => "parent".to_string(),
            LookupProperty::Child(_) => "child".to_string(),
            LookupProperty::ConceptModelAttribute { type_id, .. }
            | LookupProperty::ConceptModelConcreteValue { type_id, .. } => type_id.to_string(),
        }
    }
}

const DEFAULT_PROPERTIES: [&str; 3] = ["inactive", "moduleId", "sufficientlyDefined"];

/// Looks up `code`, per spec/11's `$lookup` section.
///
/// `language_refset` stands in for FHIR's `displayLanguage` (spec/11's
/// "Dialect instead of `displayLanguage`" note — SNOMED CT has no BCP-47
/// tags, only language refset ids). `properties` names which `property`
/// values to return; an empty slice returns this crate's default set
/// (`inactive`, `moduleId`, `sufficientlyDefined`) rather than nothing,
/// mirroring "if no properties are specified, the server chooses what to
/// return". Any requested name this crate can't compute is rejected with
/// [`FhirError::UnsupportedProperty`] (spec/11 rule 4) rather than
/// silently omitted.
///
/// `nnf_report` supplies `normalForm`/`normalFormTerse`: a
/// `NecessaryNormalFormReport` computed *once*, by the caller, over the
/// whole release's OWL axioms (`snomed_classify::necessary_normal_form`)
/// — `lookup` never computes classification itself, since doing so per
/// call would mean re-running full DL saturation on every request (see
/// `agents/fhir-engineer.md`). Requesting either property with
/// `nnf_report: None` is rejected with
/// [`FhirError::MissingClassification`], distinct from
/// `UnsupportedProperty`: the property *is* supported, this call just
/// didn't supply what it needs. A concept whose form omits part of its
/// definition is rejected with [`FhirError::IncompleteNormalForm`]. A concept absent from
/// `nnf_report.forms` (never named in the classified axioms) renders as
/// an empty expression, not an error — mirroring `display: None` for a
/// description-less concept: a legitimate absence of data, not a
/// lookup failure.
pub fn lookup(
    store: &SnapshotStore,
    system: &str,
    code: SctId,
    version: Option<&str>,
    language_refset: Option<SctId>,
    properties: &[&str],
    nnf_report: Option<&NecessaryNormalFormReport>,
) -> Result<LookupResult, FhirError> {
    if system != SNOMED_CT_SYSTEM {
        return Err(FhirError::UnsupportedSystem(system.to_string()));
    }
    let concept = store.concept(code).ok_or(FhirError::UnknownCode(code))?;

    let display = display_for(store, language_refset, code);

    let definition =
        preferred_description_by_type(store, language_refset, code, constants::TEXT_DEFINITION)
            .map(|d| d.term.clone());

    let designation = designations_for(store, language_refset, code);

    let requested: &[&str] = if properties.is_empty() {
        &DEFAULT_PROPERTIES
    } else {
        properties
    };
    // A requested name can yield zero, one, or many entries: `parent` has
    // one per direct supertype, a concept model attribute one per matching
    // relationship, and a concept that simply lacks the attribute yields
    // none (a legitimate absence, like `display: None` — not an error).
    let mut property = Vec::with_capacity(requested.len());
    let mut seen_properties = HashSet::with_capacity(requested.len());
    for &name in requested {
        if !seen_properties.insert(name) {
            continue;
        }
        match name {
            // Standard names for output fields that are filled on every
            // call, so they select no `property` entry (spec/11 rule 9).
            "display" | "designation" | "definition" => {}
            "inactive" => property.push(LookupProperty::Inactive(!concept.active)),
            "moduleId" => property.push(LookupProperty::ModuleId(concept.module_id)),
            "sufficientlyDefined" => property.push(LookupProperty::SufficientlyDefined(
                concept.is_sufficiently_defined(),
            )),
            "normalForm" => property.push(LookupProperty::NormalForm(normal_form_property(
                store,
                language_refset,
                code,
                nnf_report,
                name,
                false,
            )?)),
            "child" => property.extend(
                store
                    .children(code)
                    .iter()
                    .copied()
                    .map(LookupProperty::Child),
            ),
            "parent" => property.extend(
                store
                    .parents(code)
                    .iter()
                    .copied()
                    .map(LookupProperty::Parent),
            ),
            "normalFormTerse" => property.push(LookupProperty::NormalFormTerse(
                normal_form_property(store, language_refset, code, nnf_report, name, true)?,
            )),
            // Anything else must be a concept model attribute, whose FHIR
            // property code *is* the attribute type's SCTID (spec/11). A
            // name that isn't a valid SCTID is a property this crate can't
            // compute, rejected by name as ever (spec/11 rule 4).
            other => {
                let type_id = SctId::parse(other)
                    .ok()
                    .filter(|id| {
                        id.component_type() == Some(snomed_core::sctid::ComponentType::Concept)
                    })
                    .ok_or_else(|| FhirError::UnsupportedProperty(other.to_string()))?;
                property.extend(concept_model_attributes(store, code, type_id));
            }
        }
    }

    Ok(LookupResult {
        name: "SNOMED CT",
        version: version.map(str::to_string),
        display,
        definition,
        designation,
        property,
    })
}

/// Every active inferred relationship of `concept` whose `typeId` is
/// `type_id`, as `property` entries — both concept-valued (spec/07's
/// Relationship file) and literal-valued (`RelationshipConcreteValues`).
///
/// Values are deduplicated and ordered: the same attribute stated in two
/// role groups says the same thing about the concept at `$lookup`'s level
/// of detail, where role grouping isn't represented at all (`normalForm`
/// is where grouping survives).
fn concept_model_attributes(
    store: &SnapshotStore,
    concept: SctId,
    type_id: SctId,
) -> Vec<LookupProperty> {
    let mut values: Vec<SctId> = store
        .relationships_of(concept)
        .filter(|r| r.active && r.is_inferred() && r.type_id == type_id)
        .map(|r| r.destination_id)
        .collect();
    values.sort_unstable();
    values.dedup();

    let mut out: Vec<LookupProperty> = values
        .into_iter()
        .map(|value| LookupProperty::ConceptModelAttribute { type_id, value })
        .collect();

    // Concrete values keep the store's (id-ordered) sequence rather than
    // lexicographical `ConcreteValue` order so numeric literals like "500"
    // and "1000" stay in deterministic RF2 relationship-id order.
    let mut seen: Vec<&ConcreteValue> = Vec::new();
    for row in store.relationship_concrete_values_of(concept) {
        if row.active && row.is_inferred() && row.type_id == type_id && !seen.contains(&&row.value)
        {
            seen.push(&row.value);
            out.push(LookupProperty::ConceptModelConcreteValue {
                type_id,
                value: row.value.clone(),
            });
        }
    }
    out
}

/// Renders `code`'s necessary normal form as compositional grammar text
/// (`crate::normal_form`), or rejects with
/// [`FhirError::MissingClassification`] if `nnf_report` wasn't supplied, and
/// with [`FhirError::IncompleteNormalForm`] if the form omits something.
/// A concept `nnf_report` never named (no entry in `forms`) renders as
/// an empty `NecessaryNormalForm` — see `lookup`'s own doc comment for
/// why that's not an error.
fn normal_form_property(
    store: &SnapshotStore,
    language_refset: Option<SctId>,
    code: SctId,
    nnf_report: Option<&NecessaryNormalFormReport>,
    property_name: &str,
    terse: bool,
) -> Result<String, FhirError> {
    let report =
        nnf_report.ok_or_else(|| FhirError::MissingClassification(property_name.to_string()))?;
    if report.incomplete.contains(&code) {
        return Err(FhirError::IncompleteNormalForm(code));
    }
    let empty = NecessaryNormalForm::default();
    let nnf = report.forms.get(&code).unwrap_or(&empty);
    Ok(normal_form::render(store, language_refset, nnf, terse))
}

/// Picks the best active description of `type_id` for `concept_id`: when
/// `language_refset` is given, prefers a description marked `PREFERRED` in
/// that refset, then `ACCEPTABLE`, then falls back to the first active
/// description of that type (lowest description ID).
fn preferred_description_by_type(
    store: &SnapshotStore,
    language_refset: Option<SctId>,
    concept_id: SctId,
    type_id: SctId,
) -> Option<&snomed_core::components::Description> {
    let mut first = None;
    let mut acceptable = None;
    for d in store
        .descriptions_of(concept_id)
        .filter(|d| d.active && d.type_id == type_id)
    {
        if first.is_none() {
            first = Some(d);
        }
        if let Some(refset) = language_refset {
            match store.acceptability(refset, d.id) {
                Some(id) if id == constants::PREFERRED => return Some(d),
                Some(id) if id == constants::ACCEPTABLE && acceptable.is_none() => {
                    acceptable = Some(d);
                }
                _ => {}
            }
        }
    }
    acceptable.or(first)
}

/// The preferred term in `language_refset` if one was given and found,
/// else the active FSN (preferring `language_refset` when provided), else
/// `None`. Shared by `lookup`'s `display` and `expand`'s per-`contains`-entry
/// display (spec/11).
pub(crate) fn display_for(
    store: &SnapshotStore,
    language_refset: Option<SctId>,
    concept_id: SctId,
) -> Option<String> {
    language_refset
        .and_then(|refset| store.preferred_term(concept_id, refset))
        .or_else(|| {
            preferred_description_by_type(
                store,
                language_refset,
                concept_id,
                constants::FULLY_SPECIFIED_NAME,
            )
        })
        .map(|d| d.term.clone())
}

/// Every active FSN/synonym description of `concept_id` (`TextDefinition`
/// rows excluded — `lookup`'s `definition` field covers those), each with
/// its use in `language_refset`. Shared by `lookup` and `expand`'s
/// `includeDesignations` (spec/11).
pub(crate) fn designations_for(
    store: &SnapshotStore,
    language_refset: Option<SctId>,
    concept_id: SctId,
) -> Vec<Designation> {
    store
        .descriptions_of(concept_id)
        .filter(|d| d.active && (d.is_fsn() || d.is_synonym()))
        .map(|d| Designation {
            type_id: d.type_id,
            language_code: d.language_code.clone(),
            value: d.term.clone(),
            use_: designation_use(store, language_refset, d.id),
        })
        .collect()
}

fn designation_use(
    store: &SnapshotStore,
    language_refset: Option<SctId>,
    description_id: SctId,
) -> DesignationUse {
    let Some(refset) = language_refset else {
        return DesignationUse::Unspecified;
    };
    match store.acceptability(refset, description_id) {
        Some(id) if id == constants::PREFERRED => DesignationUse::Preferred,
        Some(id) if id == constants::ACCEPTABLE => DesignationUse::Acceptable,
        _ => DesignationUse::Unspecified,
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::components::{Concept, Description};
    use snomed_core::member_id::MemberId;
    use snomed_core::sctid::ComponentType;
    use snomed_core::time::EffectiveTime;
    use snomed_rf2::refset::{LanguageRefsetMember, RefsetMemberCore};

    const FINDING: SctId = constants::ROOT_CONCEPT;

    fn concept(id: SctId, active: bool) -> Concept {
        Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        }
    }

    fn description(id: u64, concept_id: SctId, type_id: SctId, term: &str) -> Description {
        Description {
            id: SctId::compose(id, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id,
            language_code: "en".to_string(),
            type_id,
            term: term.to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        }
    }

    fn language_member(
        uuid: MemberId,
        description_id: SctId,
        acceptability_id: SctId,
    ) -> LanguageRefsetMember {
        LanguageRefsetMember {
            core: RefsetMemberCore {
                id: uuid,
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                referenced_component_id: description_id,
            },
            acceptability_id,
        }
    }

    fn fixture() -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        let fsn = description(
            2001,
            FINDING,
            constants::FULLY_SPECIFIED_NAME,
            "SNOMED CT Concept (SNOMED RT+CTV3)",
        );
        let syn = description(2002, FINDING, constants::SYNONYM, "SNOMED CT Concept");
        let def = description(
            2003,
            FINDING,
            constants::TEXT_DEFINITION,
            "The root concept of SNOMED CT.",
        );
        b.add_language_member(language_member(
            MemberId::parse("80000000-0000-4000-8000-000000000021").unwrap(),
            syn.id,
            constants::PREFERRED,
        ));
        b.add_description(fsn);
        b.add_description(syn);
        b.add_description(def);
        let custom_type = SctId::compose(7001, ComponentType::Concept, None).unwrap();
        b.add_description(description(
            2004,
            FINDING,
            custom_type,
            "Custom description",
        ));
        let mut retired = description(2005, FINDING, constants::SYNONYM, "Retired synonym");
        retired.active = false;
        b.add_description(retired);
        b.build()
    }

    #[test]
    fn rejects_a_non_snomed_system() {
        let store = fixture();
        let err = lookup(&store, "http://loinc.org", FINDING, None, None, &[], None).unwrap_err();
        assert!(matches!(err, FhirError::UnsupportedSystem(s) if s == "http://loinc.org"));
    }

    #[test]
    fn rejects_an_unknown_code() {
        let store = fixture();
        let unknown = SctId::compose(9999, ComponentType::Concept, None).unwrap();
        let err = lookup(&store, SNOMED_CT_SYSTEM, unknown, None, None, &[], None).unwrap_err();
        assert_eq!(err, FhirError::UnknownCode(unknown));
    }

    #[test]
    fn display_falls_back_to_fsn_without_a_language_refset() {
        let store = fixture();
        let result = lookup(&store, SNOMED_CT_SYSTEM, FINDING, None, None, &[], None).unwrap();
        assert_eq!(
            result.display.as_deref(),
            Some("SNOMED CT Concept (SNOMED RT+CTV3)")
        );
    }

    #[test]
    fn display_prefers_the_preferred_term_in_the_given_refset() {
        let store = fixture();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            Some(constants::US_ENGLISH_LANGUAGE_REFSET),
            &[],
            None,
        )
        .unwrap();
        assert_eq!(result.display.as_deref(), Some("SNOMED CT Concept"));
    }

    #[test]
    fn definition_reads_the_text_definition_row() {
        let store = fixture();
        let result = lookup(&store, SNOMED_CT_SYSTEM, FINDING, None, None, &[], None).unwrap();
        assert_eq!(
            result.definition.as_deref(),
            Some("The root concept of SNOMED CT.")
        );
    }

    #[test]
    fn lookup_and_expand_return_only_active_fsn_and_synonym_designations() {
        let store = fixture();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            Some(constants::US_ENGLISH_LANGUAGE_REFSET),
            &[],
            None,
        )
        .unwrap();
        assert_eq!(result.designation.len(), 2, "{:?}", result.designation);
        let syn = result
            .designation
            .iter()
            .find(|d| d.value == "SNOMED CT Concept")
            .unwrap();
        assert_eq!(syn.use_, DesignationUse::Preferred);
        let fsn = result
            .designation
            .iter()
            .find(|d| d.value.starts_with("SNOMED CT Concept ("))
            .unwrap();
        assert_eq!(fsn.use_, DesignationUse::Unspecified);

        let expansion = crate::expand(
            &store,
            &format!("{SNOMED_CT_SYSTEM}?fhir_vs"),
            &crate::ExpandOptions {
                include_designations: true,
                language_refset: Some(constants::US_ENGLISH_LANGUAGE_REFSET),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(expansion.contains.len(), 1);
        assert_eq!(expansion.contains[0].designation, result.designation);
    }

    #[test]
    fn default_properties_are_returned_when_none_requested() {
        let store = fixture();
        let result = lookup(&store, SNOMED_CT_SYSTEM, FINDING, None, None, &[], None).unwrap();
        let codes: Vec<String> = result.property.iter().map(|p| p.code()).collect();
        assert_eq!(codes, vec!["inactive", "moduleId", "sufficientlyDefined"]);
        assert!(result.property.contains(&LookupProperty::Inactive(false)));
    }

    #[test]
    fn every_lookup_property_reports_its_fhir_code() {
        let dynamic = SctId::compose(9100, ComponentType::Concept, None).unwrap();
        let cases = [
            (LookupProperty::Inactive(false), "inactive".to_string()),
            (LookupProperty::ModuleId(dynamic), "moduleId".to_string()),
            (
                LookupProperty::SufficientlyDefined(false),
                "sufficientlyDefined".to_string(),
            ),
            (
                LookupProperty::NormalForm(String::new()),
                "normalForm".to_string(),
            ),
            (
                LookupProperty::NormalFormTerse(String::new()),
                "normalFormTerse".to_string(),
            ),
            (LookupProperty::Parent(dynamic), "parent".to_string()),
            (LookupProperty::Child(dynamic), "child".to_string()),
            (
                LookupProperty::ConceptModelAttribute {
                    type_id: dynamic,
                    value: dynamic,
                },
                dynamic.to_string(),
            ),
            (
                LookupProperty::ConceptModelConcreteValue {
                    type_id: dynamic,
                    value: snomed_core::ConcreteValue::Number("1".to_string()),
                },
                dynamic.to_string(),
            ),
        ];
        for (property, expected) in cases {
            assert_eq!(property.code(), expected);
        }
    }

    #[test]
    fn acceptable_designation_is_distinct_from_preferred() {
        let description_id = SctId::compose(2999, ComponentType::Description, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_language_member(language_member(
            MemberId::parse("80000000-0000-4000-8000-000000000022").unwrap(),
            description_id,
            constants::ACCEPTABLE,
        ));
        assert_eq!(
            designation_use(
                &b.build(),
                Some(constants::US_ENGLISH_LANGUAGE_REFSET),
                description_id,
            ),
            DesignationUse::Acceptable
        );
    }

    #[test]
    fn a_specific_property_can_be_requested() {
        let store = fixture();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["moduleId"],
            None,
        )
        .unwrap();
        assert_eq!(
            result.property,
            vec![LookupProperty::ModuleId(constants::CORE_MODULE)]
        );
    }

    #[test]
    fn rejects_an_unsupported_property() {
        let store = fixture();
        let err = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["notARealProperty"],
            None,
        )
        .unwrap_err();
        assert_eq!(
            err,
            FhirError::UnsupportedProperty("notARealProperty".to_string())
        );
    }

    #[test]
    fn rejects_normal_form_without_a_report() {
        let store = fixture();
        for name in ["normalForm", "normalFormTerse"] {
            let err =
                lookup(&store, SNOMED_CT_SYSTEM, FINDING, None, None, &[name], None).unwrap_err();
            assert_eq!(err, FhirError::MissingClassification(name.to_string()));
        }
    }

    #[test]
    fn normal_form_properties_render_when_a_report_is_supplied() {
        use std::collections::HashMap;

        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        let parent = SctId::compose(9101, ComponentType::Concept, None).unwrap();
        b.add_concept(concept(parent, true));
        b.add_description(description(
            2010,
            parent,
            constants::FULLY_SPECIFIED_NAME,
            "Parent concept (finding)",
        ));
        let store = b.build();

        let mut forms = HashMap::new();
        forms.insert(
            FINDING,
            snomed_classify::NecessaryNormalForm {
                is_a: vec![parent],
                attributes: vec![],
            },
        );
        let mut report = NecessaryNormalFormReport {
            forms,
            skipped: Vec::new(),
            incomplete: HashSet::new(),
        };

        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["normalForm", "normalFormTerse"],
            Some(&report),
        )
        .unwrap();
        assert_eq!(
            result.property,
            vec![
                LookupProperty::NormalForm(format!("{parent} |Parent concept (finding)|")),
                LookupProperty::NormalFormTerse(parent.to_string()),
            ]
        );

        // A form that omits something is refused by name (spec/11).
        report.incomplete.insert(FINDING);
        for name in ["normalForm", "normalFormTerse"] {
            assert_eq!(
                lookup(
                    &store,
                    SNOMED_CT_SYSTEM,
                    FINDING,
                    None,
                    None,
                    &[name],
                    Some(&report),
                ),
                Err(FhirError::IncompleteNormalForm(FINDING))
            );
        }

        // A concept the report never named renders as an empty
        // expression, not an error.
        let unnamed = SctId::compose(9102, ComponentType::Concept, None).unwrap();
        let mut store2 = SnapshotStore::builder();
        store2.add_concept(concept(unnamed, true));
        let store2 = store2.build();
        let result = lookup(
            &store2,
            SNOMED_CT_SYSTEM,
            unnamed,
            None,
            None,
            &["normalForm"],
            Some(&report),
        )
        .unwrap();
        assert_eq!(
            result.property,
            vec![LookupProperty::NormalForm(String::new())]
        );
    }

    #[test]
    fn version_is_passed_through_verbatim() {
        let store = fixture();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            Some("http://snomed.info/sct/900000000000207008/version/20250801"),
            None,
            &[],
            None,
        )
        .unwrap();
        assert_eq!(
            result.version.as_deref(),
            Some("http://snomed.info/sct/900000000000207008/version/20250801")
        );
        assert_eq!(result.name, "SNOMED CT");
    }

    #[test]
    fn parent_and_child_properties() {
        // FHIR's standard `parent`/`child` properties, one entry each per
        // direct supertype/subtype (spec/11).
        use snomed_core::components::Relationship;
        let child_id = SctId::compose(3001, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(child_id, true));
        b.add_relationship(Relationship {
            id: SctId::compose(3101, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: child_id,
            destination_id: FINDING,
            relationship_group: 0,
            type_id: constants::IS_A,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let store = b.build();

        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            child_id,
            None,
            None,
            &["parent"],
            None,
        )
        .unwrap();
        assert_eq!(result.property, vec![LookupProperty::Parent(FINDING)]);

        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["child"],
            None,
        )
        .unwrap();
        assert_eq!(result.property, vec![LookupProperty::Child(child_id)]);

        // A concept with no parent yields no entries — an absence, not an
        // error (same convention as `display: None`).
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["parent"],
            None,
        )
        .unwrap();
        assert!(result.property.is_empty());
    }

    #[test]
    fn concept_model_attributes_are_requested_by_their_sctid() {
        // spec/11: a concept model attribute's FHIR property code is the
        // attribute type's own SCTID, and the value is the target concept.
        use snomed_core::components::{Relationship, RelationshipConcreteValue};
        use snomed_core::concrete_value::ConcreteValue;

        let finding_site = SctId::compose(3010, ComponentType::Concept, None).unwrap();
        let strength = SctId::compose(3011, ComponentType::Concept, None).unwrap();
        let bone = SctId::compose(3012, ComponentType::Concept, None).unwrap();
        let joint = SctId::compose(3013, ComponentType::Concept, None).unwrap();

        let mut b = SnapshotStore::builder();
        for c in [FINDING, finding_site, strength, bone, joint] {
            b.add_concept(concept(c, true));
        }
        let attribute = |item: u64, type_id: SctId, value: SctId, group: u32| Relationship {
            id: SctId::compose(item, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: FINDING,
            destination_id: value,
            relationship_group: group,
            type_id,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        };
        b.add_relationship(attribute(3110, finding_site, joint, 1));
        b.add_relationship(attribute(3111, finding_site, bone, 2));
        // The same attribute repeated in another role group says nothing
        // new at $lookup's level of detail, where grouping isn't reported.
        b.add_relationship(attribute(3112, finding_site, bone, 3));
        // A stated row must not surface (spec/07's inferred-only convention).
        b.add_relationship(Relationship {
            characteristic_type_id: constants::STATED_RELATIONSHIP,
            ..attribute(3113, finding_site, FINDING, 4)
        });
        b.add_relationship_concrete_value(RelationshipConcreteValue {
            id: SctId::compose(3120, ComponentType::Relationship, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            source_id: FINDING,
            value: ConcreteValue::Number("500".to_string()),
            relationship_group: 1,
            type_id: strength,
            characteristic_type_id: constants::INFERRED_RELATIONSHIP,
            modifier_id: constants::EXISTENTIAL_MODIFIER,
        });
        let store = b.build();

        let code = finding_site.to_string();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &[&code],
            None,
        )
        .unwrap();
        assert_eq!(
            result.property,
            vec![
                LookupProperty::ConceptModelAttribute {
                    type_id: finding_site,
                    value: bone,
                },
                LookupProperty::ConceptModelAttribute {
                    type_id: finding_site,
                    value: joint,
                },
            ],
            "values are deduplicated and ordered, and the stated row is excluded"
        );
        assert_eq!(result.property[0].code(), finding_site.to_string());

        // A literal-valued attribute comes back under the same code.
        let code = strength.to_string();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &[&code],
            None,
        )
        .unwrap();
        assert_eq!(
            result.property,
            vec![LookupProperty::ConceptModelConcreteValue {
                type_id: strength,
                value: ConcreteValue::Number("500".to_string()),
            }]
        );

        // An attribute the concept doesn't have: no entries, no error.
        let code = joint.to_string();
        let result = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &[&code],
            None,
        )
        .unwrap();
        assert!(result.property.is_empty());

        // A name that is neither a known property nor an SCTID is still
        // rejected by name (spec/11 rule 4).
        let err = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["definitionStatus"],
            None,
        )
        .unwrap_err();
        assert_eq!(
            err,
            FhirError::UnsupportedProperty("definitionStatus".to_string())
        );

        // A valid SCTID from a non-concept partition (e.g. description) is
        // not a concept model attribute type and is rejected as unsupported.
        let desc_id = SctId::compose(4001, ComponentType::Description, None)
            .unwrap()
            .to_string();
        let err = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &[&desc_id],
            None,
        )
        .unwrap_err();
        assert_eq!(err, FhirError::UnsupportedProperty(desc_id));
    }

    #[test]
    fn multilingual_definition_and_fsn_fallback_prefer_requested_language_refset() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        // Lower IDs in French; higher IDs in US English.
        let fr_fsn = SctId::compose(1001, ComponentType::Description, None).unwrap();
        let en_fsn = SctId::compose(1002, ComponentType::Description, None).unwrap();
        let fr_def = SctId::compose(1003, ComponentType::Description, None).unwrap();
        let en_def_acc = SctId::compose(1004, ComponentType::Description, None).unwrap();
        let en_def_pref = SctId::compose(1005, ComponentType::Description, None).unwrap();
        let add_desc = |b: &mut snomed_store::SnapshotStoreBuilder,
                        id: SctId,
                        lang: &str,
                        type_id: SctId,
                        term: &str| {
            b.add_description(Description {
                id,
                effective_time: EffectiveTime::new_unchecked(20240101),
                active: true,
                module_id: constants::CORE_MODULE,
                concept_id: FINDING,
                language_code: lang.to_string(),
                type_id,
                term: term.to_string(),
                case_significance_id: constants::CASE_INSENSITIVE,
            });
        };
        add_desc(
            &mut b,
            fr_fsn,
            "fr",
            constants::FULLY_SPECIFIED_NAME,
            "Résultat clinique (résultat)",
        );
        add_desc(
            &mut b,
            en_fsn,
            "en",
            constants::FULLY_SPECIFIED_NAME,
            "Clinical finding (finding)",
        );
        add_desc(
            &mut b,
            fr_def,
            "fr",
            constants::TEXT_DEFINITION,
            "Définition FR",
        );
        add_desc(
            &mut b,
            en_def_acc,
            "en",
            constants::TEXT_DEFINITION,
            "Acceptable EN definition",
        );
        add_desc(
            &mut b,
            en_def_pref,
            "en",
            constants::TEXT_DEFINITION,
            "Preferred EN definition",
        );
        let add_lang = |b: &mut snomed_store::SnapshotStoreBuilder,
                        uuid: u128,
                        desc_id: SctId,
                        acceptability_id: SctId| {
            b.add_language_member(LanguageRefsetMember {
                core: RefsetMemberCore {
                    id: MemberId::from_u128(uuid),
                    effective_time: EffectiveTime::new_unchecked(20240101),
                    active: true,
                    module_id: constants::CORE_MODULE,
                    refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                    referenced_component_id: desc_id,
                },
                acceptability_id,
            });
        };
        add_lang(&mut b, 1, en_fsn, constants::ACCEPTABLE);
        add_lang(&mut b, 2, en_def_acc, constants::ACCEPTABLE);
        add_lang(&mut b, 3, en_def_pref, constants::PREFERRED);
        let store = b.build();

        let res = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            Some(constants::US_ENGLISH_LANGUAGE_REFSET),
            &[],
            None,
        )
        .unwrap();
        assert_eq!(res.display.as_deref(), Some("Clinical finding (finding)"));
        assert_eq!(res.definition.as_deref(), Some("Preferred EN definition"));
    }

    #[test]
    fn duplicate_requested_properties_are_emitted_once() {
        let store = fixture();
        let res = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            None,
            &["inactive", "moduleId", "inactive", "moduleId"],
            None,
        )
        .unwrap();
        assert_eq!(
            res.property,
            vec![
                LookupProperty::Inactive(false),
                LookupProperty::ModuleId(constants::CORE_MODULE),
            ]
        );
    }

    #[test]
    fn concept_model_attributes_skip_inactive_stated_and_deduplicate_concrete_values() {
        use snomed_core::components::{Relationship, RelationshipConcreteValue};
        use snomed_core::concrete_value::ConcreteValue;

        let attr = SctId::compose(7701, ComponentType::Concept, None).unwrap();
        let target = SctId::compose(7702, ComponentType::Concept, None).unwrap();
        let unknown_acc = SctId::compose(7703, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(target, true));

        // Two ACCEPTABLE FSNs + one FSN and one synonym with an unknown acceptability id.
        let fsn_unknown = description(
            7710,
            FINDING,
            constants::FULLY_SPECIFIED_NAME,
            "Unknown acc (finding)",
        );
        let fsn_a = description(
            7711,
            FINDING,
            constants::FULLY_SPECIFIED_NAME,
            "First (finding)",
        );
        let fsn_b = description(
            7712,
            FINDING,
            constants::FULLY_SPECIFIED_NAME,
            "Second (finding)",
        );
        let syn_other = description(7713, FINDING, constants::SYNONYM, "Other syn");
        b.add_language_member(language_member(
            MemberId::from_u128(7700),
            fsn_unknown.id,
            unknown_acc,
        ));
        b.add_language_member(language_member(
            MemberId::from_u128(7701),
            fsn_a.id,
            constants::ACCEPTABLE,
        ));
        b.add_language_member(language_member(
            MemberId::from_u128(7702),
            fsn_b.id,
            constants::ACCEPTABLE,
        ));
        b.add_language_member(language_member(
            MemberId::from_u128(7703),
            syn_other.id,
            unknown_acc,
        ));
        b.add_description(fsn_unknown);
        b.add_description(fsn_a);
        b.add_description(fsn_b);
        b.add_description(syn_other);

        // Active inferred + inactive + stated relationships.
        for (item, active, char_type) in [
            (7721, true, constants::INFERRED_RELATIONSHIP),
            (7722, false, constants::INFERRED_RELATIONSHIP),
            (7723, true, constants::STATED_RELATIONSHIP),
        ] {
            b.add_relationship(Relationship {
                id: SctId::compose(item, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active,
                module_id: constants::CORE_MODULE,
                source_id: FINDING,
                destination_id: target,
                relationship_group: 1,
                type_id: attr,
                characteristic_type_id: char_type,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        }
        // Duplicate active inferred concrete values + inactive + stated.
        for (item, active, char_type) in [
            (7731, true, constants::INFERRED_RELATIONSHIP),
            (7732, true, constants::INFERRED_RELATIONSHIP),
            (7733, false, constants::INFERRED_RELATIONSHIP),
            (7734, true, constants::STATED_RELATIONSHIP),
        ] {
            b.add_relationship_concrete_value(RelationshipConcreteValue {
                id: SctId::compose(item, ComponentType::Relationship, None).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20240101),
                active,
                module_id: constants::CORE_MODULE,
                source_id: FINDING,
                value: ConcreteValue::Number("500".to_string()),
                relationship_group: 1,
                type_id: attr,
                characteristic_type_id: char_type,
                modifier_id: constants::EXISTENTIAL_MODIFIER,
            });
        }
        let store = b.build();

        let attr_str = attr.to_string();
        let res = lookup(
            &store,
            SNOMED_CT_SYSTEM,
            FINDING,
            None,
            Some(constants::US_ENGLISH_LANGUAGE_REFSET),
            &[attr_str.as_str()],
            None,
        )
        .unwrap();
        assert_eq!(res.display.as_deref(), Some("First (finding)"));
        assert_eq!(
            res.property,
            vec![
                LookupProperty::ConceptModelAttribute {
                    type_id: attr,
                    value: target,
                },
                LookupProperty::ConceptModelConcreteValue {
                    type_id: attr,
                    value: ConcreteValue::Number("500".to_string()),
                },
            ]
        );
        assert!(res
            .designation
            .iter()
            .any(|d| d.value == "Other syn" && d.use_ == DesignationUse::Unspecified));
    }

    #[test]
    fn standard_property_names_for_always_returned_fields_are_accepted() {
        // spec/11 rule 9.
        let store = fixture();
        let ask = |properties: &[&str]| {
            lookup(
                &store,
                SNOMED_CT_SYSTEM,
                FINDING,
                None,
                None,
                properties,
                None,
            )
        };
        let all = ask(&["display", "designation", "definition"]).unwrap();
        let default = ask(&[]).unwrap();
        // Naming them selects no `property` entries, and the fields stay filled.
        assert!(all.property.is_empty(), "{:?}", all.property);
        assert_eq!(all.display, default.display);
        assert_eq!(all.definition, default.definition);
        assert_eq!(all.designation, default.designation);
        assert!(all.display.is_some() && !all.designation.is_empty());
        assert_eq!(
            ask(&["display", "inactive"]).unwrap().property,
            vec![LookupProperty::Inactive(false)]
        );
        for name in ["name", "version", "lang.en", "Display"] {
            assert_eq!(
                ask(&[name]).unwrap_err(),
                FhirError::UnsupportedProperty(name.to_string())
            );
        }
    }
    #[test]
    fn designations_tell_a_fully_specified_name_from_a_synonym() {
        let result = lookup(&fixture(), SNOMED_CT_SYSTEM, FINDING, None, None, &[], None).unwrap();
        let mut types: Vec<SctId> = result.designation.iter().map(|d| d.type_id).collect();
        types.sort_unstable();
        types.dedup();
        let mut expected = vec![constants::FULLY_SPECIFIED_NAME, constants::SYNONYM];
        expected.sort_unstable();
        assert_eq!(types, expected);
    }
}

//! [`Rf2Record`] implementations for the core component files
//! (`spec/05-concept-file.md`, `spec/06-description-file.md`,
//! `spec/07-relationship-file.md`, `spec/07-identifier-file.md`).

use snomed_core::components::{
    AlternateIdentifier, Concept, Description, Relationship, RelationshipConcreteValue,
};
use snomed_core::sctid::ComponentType;

use crate::error::FieldError;
use crate::record::{
    columns, parse_active, parse_component_sctid, parse_concrete_value, parse_effective_time,
    parse_nonempty, parse_sctid, parse_u32, HeaderVariant, Rf2Record,
};

impl Rf2Record for AlternateIdentifier {
    const HEADER: &'static [&'static str] = &[
        "alternateIdentifier",
        "effectiveTime",
        "active",
        "moduleId",
        "identifierSchemeId",
        "referencedComponentId",
    ];

    // The order older releases use (spec/07-identifier-file.md).
    const HEADER_VARIANTS: &'static [HeaderVariant] = &[HeaderVariant {
        header: &[
            "identifierSchemeId",
            "alternateIdentifier",
            "effectiveTime",
            "active",
            "moduleId",
            "referencedComponentId",
        ],
        order: &[1, 2, 3, 4, 0, 5],
    }];

    fn parse_fields(f: &[&str]) -> Result<Self, FieldError> {
        let [alternate_identifier, effective_time, active, module_id, identifier_scheme_id, referenced_component_id] =
            *columns(f)?;
        Ok(AlternateIdentifier {
            alternate_identifier: parse_nonempty(alternate_identifier, "alternateIdentifier")?,
            effective_time: parse_effective_time(effective_time, "effectiveTime")?,
            active: parse_active(active, "active")?,
            module_id: parse_sctid(module_id, "moduleId")?,
            identifier_scheme_id: parse_sctid(identifier_scheme_id, "identifierSchemeId")?,
            referenced_component_id: parse_sctid(referenced_component_id, "referencedComponentId")?,
        })
    }
}

impl Rf2Record for Concept {
    const HEADER: &'static [&'static str] = &[
        "id",
        "effectiveTime",
        "active",
        "moduleId",
        "definitionStatusId",
    ];

    fn parse_fields(f: &[&str]) -> Result<Self, FieldError> {
        let [id, effective_time, active, module_id, definition_status_id] = *columns(f)?;
        Ok(Concept {
            id: parse_component_sctid(id, "id", ComponentType::Concept)?,
            effective_time: parse_effective_time(effective_time, "effectiveTime")?,
            active: parse_active(active, "active")?,
            module_id: parse_sctid(module_id, "moduleId")?,
            definition_status_id: parse_sctid(definition_status_id, "definitionStatusId")?,
        })
    }
}

impl Rf2Record for Description {
    const HEADER: &'static [&'static str] = &[
        "id",
        "effectiveTime",
        "active",
        "moduleId",
        "conceptId",
        "languageCode",
        "typeId",
        "term",
        "caseSignificanceId",
    ];

    fn parse_fields(f: &[&str]) -> Result<Self, FieldError> {
        let [id, effective_time, active, module_id, concept_id, language_code, type_id, term, case_significance_id] =
            *columns(f)?;
        Ok(Description {
            id: parse_component_sctid(id, "id", ComponentType::Description)?,
            effective_time: parse_effective_time(effective_time, "effectiveTime")?,
            active: parse_active(active, "active")?,
            module_id: parse_sctid(module_id, "moduleId")?,
            concept_id: parse_sctid(concept_id, "conceptId")?,
            language_code: parse_nonempty(language_code, "languageCode")?,
            type_id: parse_sctid(type_id, "typeId")?,
            term: parse_nonempty(term, "term")?,
            case_significance_id: parse_sctid(case_significance_id, "caseSignificanceId")?,
        })
    }
}

impl Rf2Record for Relationship {
    const HEADER: &'static [&'static str] = &[
        "id",
        "effectiveTime",
        "active",
        "moduleId",
        "sourceId",
        "destinationId",
        "relationshipGroup",
        "typeId",
        "characteristicTypeId",
        "modifierId",
    ];

    fn parse_fields(f: &[&str]) -> Result<Self, FieldError> {
        let [id, effective_time, active, module_id, source_id, destination_id, relationship_group, type_id, characteristic_type_id, modifier_id] =
            *columns(f)?;
        Ok(Relationship {
            id: parse_component_sctid(id, "id", ComponentType::Relationship)?,
            effective_time: parse_effective_time(effective_time, "effectiveTime")?,
            active: parse_active(active, "active")?,
            module_id: parse_sctid(module_id, "moduleId")?,
            source_id: parse_sctid(source_id, "sourceId")?,
            destination_id: parse_sctid(destination_id, "destinationId")?,
            relationship_group: parse_u32(relationship_group, "relationshipGroup")?,
            type_id: parse_sctid(type_id, "typeId")?,
            characteristic_type_id: parse_sctid(characteristic_type_id, "characteristicTypeId")?,
            modifier_id: parse_sctid(modifier_id, "modifierId")?,
        })
    }
}

impl Rf2Record for RelationshipConcreteValue {
    const HEADER: &'static [&'static str] = &[
        "id",
        "effectiveTime",
        "active",
        "moduleId",
        "sourceId",
        "value",
        "relationshipGroup",
        "typeId",
        "characteristicTypeId",
        "modifierId",
    ];

    fn parse_fields(f: &[&str]) -> Result<Self, FieldError> {
        let [id, effective_time, active, module_id, source_id, value, relationship_group, type_id, characteristic_type_id, modifier_id] =
            *columns(f)?;
        Ok(RelationshipConcreteValue {
            id: parse_component_sctid(id, "id", ComponentType::Relationship)?,
            effective_time: parse_effective_time(effective_time, "effectiveTime")?,
            active: parse_active(active, "active")?,
            module_id: parse_sctid(module_id, "moduleId")?,
            source_id: parse_sctid(source_id, "sourceId")?,
            value: parse_concrete_value(value, "value")?,
            relationship_group: parse_u32(relationship_group, "relationshipGroup")?,
            type_id: parse_sctid(type_id, "typeId")?,
            characteristic_type_id: parse_sctid(characteristic_type_id, "characteristicTypeId")?,
            modifier_id: parse_sctid(modifier_id, "modifierId")?,
        })
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use snomed_core::sctid::SctId;

    fn assert_each_field_error<T: Rf2Record>(row: &[String]) {
        let fields: Vec<&str> = row.iter().map(String::as_str).collect();
        T::parse_fields(&fields).unwrap();
        assert!(T::parse_fields(&[]).is_err());
        let mut extra = fields.clone();
        extra.push("extra");
        assert!(T::parse_fields(&extra).is_err());
        for index in 0..row.len() {
            let mut malformed = row.to_vec();
            malformed[index].clear();
            let fields: Vec<&str> = malformed.iter().map(String::as_str).collect();
            assert!(
                T::parse_fields(&fields).is_err(),
                "{} accepted an empty required field at index {index}",
                std::any::type_name::<T>()
            );
        }
    }

    #[test]
    fn every_component_field_propagates_parse_errors() {
        let module = "900000000000207008";
        let concept = "404684003";
        let description = SctId::compose(1001, ComponentType::Description, None)
            .unwrap()
            .to_string();
        let relationship = SctId::compose(1001, ComponentType::Relationship, None)
            .unwrap()
            .to_string();

        assert_each_field_error::<AlternateIdentifier>(&[
            "local-code".into(),
            "20190731".into(),
            "1".into(),
            module.into(),
            concept.into(),
            concept.into(),
        ]);
        assert_each_field_error::<Concept>(&[
            concept.into(),
            "20190731".into(),
            "1".into(),
            module.into(),
            "900000000000074008".into(),
        ]);
        assert_each_field_error::<Description>(&[
            description,
            "20190731".into(),
            "1".into(),
            module.into(),
            concept.into(),
            "en".into(),
            "900000000000003001".into(),
            "Example term (finding)".into(),
            "900000000000448009".into(),
        ]);
        let relationship_row = [
            relationship.clone(),
            "20190731".into(),
            "1".into(),
            module.into(),
            concept.into(),
            "138875005".into(),
            "0".into(),
            "116680003".into(),
            "900000000000011006".into(),
            "900000000000451002".into(),
        ];
        assert_each_field_error::<Relationship>(&relationship_row);

        let mut concrete_row = relationship_row;
        concrete_row[5] = "#1.5".into();
        assert_each_field_error::<RelationshipConcreteValue>(&concrete_row);
    }
}

//! Planning and building a random release (spec/15).

use snomed_classify::necessary_normal_form;
use snomed_core::components::{Concept, Description, Relationship};
use snomed_core::constants;
use snomed_core::member_id::MemberId;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_owl::{Axiom, ClassExpression};
use snomed_rf2::refset::{
    LanguageRefsetMember, OwlExpressionRefsetMember, RefsetMemberCore, SimpleRefsetMember,
};

use crate::error::RandomError;
use crate::rng::Rng;
use crate::terms;

/// The most generated concepts one release may ask for (spec/15 rule 6).
pub const MAX_CONCEPTS: u64 = 10_000_000;
/// The most top-level hierarchies, attribute types, or simple refsets one
/// release may ask for (spec/15 rule 6).
pub const MAX_METADATA: u64 = 1_000;
/// The largest item identifier a short-format SCTID can carry: 15 digits,
/// leaving the partition and check digits within 18 (spec/04).
pub const MAX_ITEM: u64 = 999_999_999_999_999;
/// The default first item identifier: a high range, so generated SCTIDs are
/// unlikely to coincide with real ones. Unlikely is not never — spec/15
/// rule 2 — so choose your own range with [`RandomOptions::first_item`] when
/// a release will sit beside real content.
pub const DEFAULT_FIRST_ITEM: u64 = 10_000_000_000;

/// What to generate. Start from [`RandomOptions::default`] and set the
/// fields you need; every combination either generates or returns a typed
/// [`RandomError`] (spec/15 rule 6).
///
/// ```
/// use snomed_random::{generate, RandomOptions};
/// use snomed_core::time::EffectiveTime;
///
/// let options = RandomOptions {
///     seed: 2026,
///     concepts: 200,
///     top_level: 3,
///     attribute_percent: 80,
///     defined_percent: 25,
///     first_item: 77_000,
///     effective_time: EffectiveTime::parse("20260131").unwrap(),
///     ..RandomOptions::default()
/// };
/// let release = generate(&options).unwrap();
/// // root + 13 metadata + 3 top-level + 200 + 4 attribute types + 2 refsets
/// assert_eq!(release.concepts.len(), 223);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RandomOptions {
    /// The seed. The same options generate byte-identical files (spec/15
    /// rule 1). Default `1`.
    pub seed: u64,
    /// Generated concepts below the top-level hierarchies, at most
    /// [`MAX_CONCEPTS`]. Default `1000`.
    pub concepts: u64,
    /// Top-level hierarchies under the root, at most [`MAX_METADATA`] and at
    /// least 1 when `concepts` is not 0. Default `8`.
    pub top_level: u64,
    /// Fictional attribute types, at most [`MAX_METADATA`]. Default `4`.
    pub attribute_types: u64,
    /// Fictional simple refsets, at most [`MAX_METADATA`]. Default `2`.
    pub refsets: u64,
    /// Percentage of generated concepts with a role group of one or two
    /// attributes, 0 to 100. Default `50`.
    pub attribute_percent: u8,
    /// Percentage of concepts with attributes that are fully defined
    /// (`EquivalentClasses`), 0 to 100. Default `10`.
    pub defined_percent: u8,
    /// The first item identifier of every generated SCTID, per component
    /// type (spec/04). Default [`DEFAULT_FIRST_ITEM`].
    pub first_item: u64,
    /// The `effectiveTime` of every row and the version date in every file
    /// name. Default `20250801`.
    pub effective_time: EffectiveTime,
}

impl Default for RandomOptions {
    fn default() -> Self {
        RandomOptions {
            seed: 1,
            concepts: 1000,
            top_level: 8,
            attribute_types: 4,
            refsets: 2,
            attribute_percent: 50,
            defined_percent: 10,
            first_item: DEFAULT_FIRST_ITEM,
            effective_time: EffectiveTime::new_unchecked(20250801),
        }
    }
}

/// A generated release: the rows of every file, plus the parsed OWL axioms
/// the inferred relationships were computed from (spec/15 rule 4).
///
/// Every row is active, in the core module `900000000000207008`, at
/// [`RandomRelease::effective_time`]. Render it with
/// [`RandomRelease::files`] or write it with [`RandomRelease::write_snapshot`].
///
/// ```
/// use snomed_core::constants;
/// use snomed_random::{generate, RandomOptions};
///
/// let release = generate(&RandomOptions::default()).unwrap();
/// // One OWL axiom per concept but the root, in the same order as `axioms`.
/// assert_eq!(release.owl_members.len(), release.concepts.len() - 1);
/// assert_eq!(release.axioms.len(), release.owl_members.len());
/// // Every concept but the root has at least one inferred IS-A.
/// let is_a = release.relationships.iter().filter(|r| r.type_id == constants::IS_A);
/// assert!(is_a.count() >= release.concepts.len() - 1);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct RandomRelease {
    /// The `effectiveTime` of every row.
    pub effective_time: EffectiveTime,
    /// The root, the metadata concepts, and every generated concept.
    pub concepts: Vec<Concept>,
    /// One fully specified name and one synonym per concept (spec/15 rule 8).
    pub descriptions: Vec<Description>,
    /// The inferred relationships: exactly the necessary normal form of
    /// [`RandomRelease::axioms`] (spec/15 rule 4).
    pub relationships: Vec<Relationship>,
    /// US English language refset members: every description preferred.
    pub language_members: Vec<LanguageRefsetMember>,
    /// Members of the generated simple refsets.
    pub simple_members: Vec<SimpleRefsetMember>,
    /// OWL axiom refset members, one per concept but the root.
    pub owl_members: Vec<OwlExpressionRefsetMember>,
    /// The axioms `owl_members` spell, in the same order (spec/15 rule 5).
    pub axioms: Vec<Axiom>,
}

/// The validated counts, as `usize`.
struct Counts {
    concepts: usize,
    top_level: usize,
    attribute_types: usize,
    refsets: usize,
}

impl Counts {
    fn new(options: &RandomOptions) -> Result<Self, RandomError> {
        let concepts = bounded("concepts", options.concepts, MAX_CONCEPTS)?;
        let top_level = bounded("top_level", options.top_level, MAX_METADATA)?;
        let attribute_types = bounded("attribute_types", options.attribute_types, MAX_METADATA)?;
        let refsets = bounded("refsets", options.refsets, MAX_METADATA)?;
        for (option, value) in [
            ("attribute_percent", options.attribute_percent),
            ("defined_percent", options.defined_percent),
        ] {
            if value > 100 {
                return Err(RandomError::Percent { option, value });
            }
        }
        if top_level == 0 && concepts != 0 {
            return Err(RandomError::NoTopLevel);
        }
        Ok(Counts {
            concepts,
            top_level,
            attribute_types,
            refsets,
        })
    }

    fn generated(&self) -> usize {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: Counts::new bounds each count, so the sum is below 2^24"
        )]
        let total = self.top_level + self.concepts + self.attribute_types + self.refsets;
        total
    }
}

/// `value` as a `usize`, when it is at most `max`.
fn bounded(option: &'static str, value: u64, max: u64) -> Result<usize, RandomError> {
    Some(value)
        .filter(|&value| value <= max)
        .and_then(|value| usize::try_from(value).ok())
        .ok_or(RandomError::TooLarge { option, value, max })
}

/// `count` consecutive SCTIDs of one component type from `first_item`.
///
/// Built from combinators so that the only failure path is `compose`'s own
/// (item 0, or more than 15 digits): `take` over the inclusive range cannot
/// overflow, and `collect` stops at the first error.
fn ids(first_item: u64, count: usize, kind: ComponentType) -> Result<Vec<SctId>, RandomError> {
    (first_item..=u64::MAX)
        .take(count)
        .map(|item| SctId::compose(item, kind, None))
        .collect::<Result<Vec<_>, _>>()
        .map_err(RandomError::Id)
}

/// The metadata concepts every generated release carries: the real,
/// well-known ids its rows refer to (spec/15 rule 2), with short descriptive
/// labels rather than terms copied from a release.
const METADATA: [(SctId, &str, &str); 13] = [
    (constants::IS_A, "Is a", "attribute"),
    (constants::ROLE_GROUP, "Role group", "attribute"),
    (
        constants::CORE_MODULE,
        "Core module",
        "core metadata concept",
    ),
    (constants::PRIMITIVE, "Primitive", "core metadata concept"),
    (constants::DEFINED, "Defined", "core metadata concept"),
    (
        constants::FULLY_SPECIFIED_NAME,
        "Fully specified name",
        "core metadata concept",
    ),
    (constants::SYNONYM, "Synonym", "core metadata concept"),
    (
        constants::CASE_INSENSITIVE,
        "Case insensitive",
        "core metadata concept",
    ),
    (
        constants::INFERRED_RELATIONSHIP,
        "Inferred relationship",
        "core metadata concept",
    ),
    (
        constants::EXISTENTIAL_MODIFIER,
        "Existential modifier",
        "core metadata concept",
    ),
    (
        constants::US_ENGLISH_LANGUAGE_REFSET,
        "US English language reference set",
        "foundation metadata concept",
    ),
    (
        constants::PREFERRED,
        "Preferred",
        "foundation metadata concept",
    ),
    (
        constants::OWL_AXIOM_REFSET,
        "OWL axiom reference set",
        "foundation metadata concept",
    ),
];

/// One concept's stated definition: a parent, and an optional role group.
struct Definition {
    parent: SctId,
    attributes: Vec<(SctId, SctId)>,
    defined: bool,
}

/// Where a planned concept sits in the release.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    /// The root, and the metadata concepts.
    Fixed,
    /// A top-level hierarchy, or a concept below one: what simple refsets
    /// draw their members from.
    Content,
    /// A fictional attribute type.
    Attribute,
    /// A fictional simple refset.
    Refset,
}

/// One concept before its rows are built.
struct Planned {
    id: SctId,
    term: String,
    tag: &'static str,
    role: Role,
    definition: Option<Definition>,
}

impl Definition {
    fn under(parent: SctId) -> Self {
        Definition {
            parent,
            attributes: Vec::new(),
            defined: false,
        }
    }

    /// The axiom for `id` (spec/12's AST).
    fn axiom(&self, id: SctId) -> Axiom {
        let parent = ClassExpression::Concept(self.parent);
        let sup = if self.attributes.is_empty() {
            parent
        } else {
            let mut restrictions: Vec<ClassExpression> = self
                .attributes
                .iter()
                .map(
                    |&(attribute, value)| ClassExpression::ObjectSomeValuesFrom {
                        attribute,
                        filler: Box::new(ClassExpression::Concept(value)),
                    },
                )
                .collect();
            let group = if restrictions.len() == 1 {
                restrictions.remove(0)
            } else {
                ClassExpression::ObjectIntersectionOf(restrictions)
            };
            ClassExpression::ObjectIntersectionOf(vec![
                parent,
                ClassExpression::ObjectSomeValuesFrom {
                    attribute: constants::ROLE_GROUP,
                    filler: Box::new(group),
                },
            ])
        };
        let sub = ClassExpression::Concept(id);
        if self.defined {
            Axiom::EquivalentClasses(vec![sub, sup])
        } else {
            Axiom::SubClassOf { sub, sup }
        }
    }

    /// The same axiom in OWL 2 functional syntax (spec/12), as the OWL
    /// refset's `owlExpression` column spells it.
    fn text(&self, id: SctId) -> String {
        let sup = if self.attributes.is_empty() {
            format!(":{}", self.parent)
        } else {
            let restrictions: Vec<String> = self
                .attributes
                .iter()
                .map(|(attribute, value)| format!("ObjectSomeValuesFrom(:{attribute} :{value})"))
                .collect();
            let group = if restrictions.len() == 1 {
                restrictions.concat()
            } else {
                format!("ObjectIntersectionOf({})", restrictions.join(" "))
            };
            format!(
                "ObjectIntersectionOf(:{} ObjectSomeValuesFrom(:{} {group}))",
                self.parent,
                constants::ROLE_GROUP
            )
        };
        if self.defined {
            format!("EquivalentClasses(:{id} {sup})")
        } else {
            format!("SubClassOf(:{id} {sup})")
        }
    }
}

/// Generates a random release (spec/15).
///
/// The steps, in order: validate the options; allocate concept ids; plan
/// every concept (term, semantic tag, stated definition) drawing from one
/// [`crate::Rng`]; build the concept, description, language, OWL, and simple
/// refset rows; compute the necessary normal form of the axioms (spec/14);
/// and write that form out as the inferred relationships.
///
/// ```
/// use snomed_random::{generate, RandomOptions};
///
/// let mut options = RandomOptions::default();
/// options.concepts = 50;
/// let a = generate(&options).unwrap();
/// let b = generate(&options).unwrap();
/// assert_eq!(a, b); // spec/15 rule 1: same options, same release
///
/// options.seed += 1;
/// assert_ne!(a, generate(&options).unwrap());
/// ```
///
/// # Errors
///
/// [`RandomError::TooLarge`], [`RandomError::Percent`], or
/// [`RandomError::NoTopLevel`] for an option out of range, and
/// [`RandomError::Id`] when `first_item` is zero or the ids needed run past
/// [`MAX_ITEM`].
pub fn generate(options: &RandomOptions) -> Result<RandomRelease, RandomError> {
    let counts = Counts::new(options)?;
    let concept_ids = ids(
        options.first_item,
        counts.generated(),
        ComponentType::Concept,
    )?;
    let mut rng = Rng::new(options.seed);
    let planned = plan(&mut rng, options, &counts, &concept_ids);

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: at most ~10^7 planned concepts, doubled, fits in usize"
    )]
    let description_count = planned.len() * 2;
    let description_ids = ids(
        options.first_item,
        description_count,
        ComponentType::Description,
    )?;
    let mut release = rows(&mut rng, options, &planned, &description_ids);

    // spec/15 rule 4: the inferred relationships are the necessary normal
    // form of the stated axioms. `forms` is a HashMap, so sort before use
    // (spec/09 rule 6); within a form, parents and attributes are sorted too.
    let report = necessary_normal_form(&release.axioms);
    let mut forms: Vec<_> = report.forms.iter().collect();
    forms.sort_by_key(|(id, _)| **id);
    let mut edges: Vec<(SctId, u32, SctId, SctId)> = Vec::new();
    for (&source, form) in forms {
        let mut parents = form.is_a.clone();
        parents.sort();
        edges.extend(
            parents
                .into_iter()
                .map(|parent| (source, 0, constants::IS_A, parent)),
        );
        let mut attributes: Vec<_> = form
            .attributes
            .iter()
            .map(|a| (source, a.group, a.type_id, a.destination_id))
            .collect();
        attributes.sort();
        edges.extend(attributes);
    }
    ids(options.first_item, edges.len(), ComponentType::Relationship).map(|relationship_ids| {
        release.relationships = relationship_ids
            .into_iter()
            .zip(edges)
            .map(
                |(id, (source_id, relationship_group, type_id, destination_id))| Relationship {
                    id,
                    effective_time: options.effective_time,
                    active: true,
                    module_id: constants::CORE_MODULE,
                    source_id,
                    destination_id,
                    relationship_group,
                    type_id,
                    characteristic_type_id: constants::INFERRED_RELATIONSHIP,
                    modifier_id: constants::EXISTENTIAL_MODIFIER,
                },
            )
            .collect();
        release
    })
}

/// Every concept: the root, the metadata, then the generated ids in order —
/// top-level hierarchies, the hierarchy below them, attribute types, and
/// simple refsets.
fn plan(rng: &mut Rng, options: &RandomOptions, counts: &Counts, ids: &[SctId]) -> Vec<Planned> {
    let mut planned = vec![Planned {
        id: constants::ROOT_CONCEPT,
        term: "SNOMED CT Concept".to_string(),
        tag: "SNOMED RT+CTV3",
        role: Role::Fixed,
        definition: None,
    }];
    planned.extend(METADATA.iter().map(|&(id, term, tag)| Planned {
        id,
        term: term.to_string(),
        tag,
        role: Role::Fixed,
        definition: Some(Definition::under(constants::ROOT_CONCEPT)),
    }));

    // A distinct serial per generated concept keeps every term unique.
    let mut serial = 0u64;
    let mut next_serial = || {
        let current = serial;
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: one serial per generated concept, at most ~10^7"
        )]
        {
            serial += 1;
        }
        current
    };

    // The generated ids are consumed in order: top-level hierarchies first,
    // then the concepts below them, then attribute types, then refsets.
    let mut ids = ids.iter().copied();
    // (id, tag index) of every concept a generated concept may descend from.
    // It starts with the top-level hierarchies and grows by one per concept,
    // so a parent is always an earlier concept and the stated hierarchy is
    // acyclic by construction.
    let mut pool: Vec<(SctId, usize)> = Vec::new();
    for (id, (index, &tag)) in ids
        .by_ref()
        .take(counts.top_level)
        .zip(terms::TAGS.iter().enumerate().cycle())
    {
        planned.push(Planned {
            id,
            term: terms::clinical(rng, next_serial()),
            tag,
            role: Role::Content,
            definition: Some(Definition::under(constants::ROOT_CONCEPT)),
        });
        pool.push((id, index));
    }

    let generated: Vec<SctId> = ids.by_ref().take(counts.concepts).collect();
    let attribute_types: Vec<SctId> = ids.by_ref().take(counts.attribute_types).collect();
    for id in generated {
        // The pool always holds the top-level hierarchies (Counts::new
        // refuses concepts without one), so the root fallback is never used.
        let (parent, tag) = rng.pick(&pool).unwrap_or((constants::ROOT_CONCEPT, 0));
        let mut definition = Definition::under(parent);
        if rng.chance(options.attribute_percent) {
            let group_size = if rng.chance(50) { 2 } else { 1 };
            for _ in 0..group_size {
                if let Some(attribute) = rng.pick(&attribute_types) {
                    let value = rng.pick(&pool).map_or(parent, |(value, _)| value);
                    definition.attributes.push((attribute, value));
                }
            }
        }
        // Only a concept with attributes may be fully defined: `C ≡ P` alone
        // would make C and its parent equivalent.
        definition.defined =
            !definition.attributes.is_empty() && rng.chance(options.defined_percent);
        planned.push(Planned {
            id,
            term: terms::clinical(rng, next_serial()),
            tag: terms::TAGS[tag],
            role: Role::Content,
            definition: Some(definition),
        });
        pool.push((id, tag));
    }

    for id in attribute_types {
        let stem = terms::stem(rng, next_serial());
        planned.push(Planned {
            id,
            term: format!("Has {stem}"),
            tag: "attribute",
            role: Role::Attribute,
            definition: Some(Definition::under(constants::ROOT_CONCEPT)),
        });
    }
    for id in ids {
        let stem = terms::stem(rng, next_serial());
        planned.push(Planned {
            id,
            term: format!("Random {stem} reference set"),
            tag: "foundation metadata concept",
            role: Role::Refset,
            definition: Some(Definition::under(constants::ROOT_CONCEPT)),
        });
    }
    planned
}

/// Every row but the relationships, which come from the axioms.
fn rows(
    rng: &mut Rng,
    options: &RandomOptions,
    planned: &[Planned],
    description_ids: &[SctId],
) -> RandomRelease {
    let effective_time = options.effective_time;
    let core = |rng: &mut Rng, refset_id: SctId, referenced_component_id: SctId| RefsetMemberCore {
        id: MemberId::from_u128(rng.uuid()),
        effective_time,
        active: true,
        module_id: constants::CORE_MODULE,
        refset_id,
        referenced_component_id,
    };
    let mut release = RandomRelease {
        effective_time,
        concepts: Vec::with_capacity(planned.len()),
        descriptions: Vec::with_capacity(description_ids.len()),
        relationships: Vec::new(),
        language_members: Vec::with_capacity(description_ids.len()),
        simple_members: Vec::new(),
        owl_members: Vec::with_capacity(planned.len()),
        axioms: Vec::with_capacity(planned.len()),
    };
    for (concept, pair) in planned.iter().zip(description_ids.as_chunks::<2>().0) {
        let defined = concept.definition.as_ref().is_some_and(|d| d.defined);
        release.concepts.push(Concept {
            id: concept.id,
            effective_time,
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: if defined {
                constants::DEFINED
            } else {
                constants::PRIMITIVE
            },
        });
        let names = [
            (
                format!("{} ({})", concept.term, concept.tag),
                constants::FULLY_SPECIFIED_NAME,
            ),
            (concept.term.clone(), constants::SYNONYM),
        ];
        for (&id, (term, type_id)) in pair.iter().zip(names) {
            release.descriptions.push(Description {
                id,
                effective_time,
                active: true,
                module_id: constants::CORE_MODULE,
                concept_id: concept.id,
                language_code: "en".to_string(),
                type_id,
                term,
                case_significance_id: constants::CASE_INSENSITIVE,
            });
            release.language_members.push(LanguageRefsetMember {
                core: core(rng, constants::US_ENGLISH_LANGUAGE_REFSET, id),
                acceptability_id: constants::PREFERRED,
            });
        }
        if let Some(definition) = &concept.definition {
            release.owl_members.push(OwlExpressionRefsetMember {
                core: core(rng, constants::OWL_AXIOM_REFSET, concept.id),
                owl_expression: definition.text(concept.id),
            });
            release.axioms.push(definition.axiom(concept.id));
        }
    }

    // Refset membership: each top-level or generated concept joins each
    // simple refset with probability one in four.
    let refset_ids: Vec<SctId> = planned
        .iter()
        .filter(|p| p.role == Role::Refset)
        .map(|p| p.id)
        .collect();
    for concept in planned.iter().filter(|p| p.role == Role::Content) {
        for &refset_id in &refset_ids {
            if rng.chance(25) {
                release.simple_members.push(SimpleRefsetMember {
                    core: core(rng, refset_id, concept.id),
                });
            }
        }
    }
    release
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_out_of_range_are_typed_errors() {
        let base = RandomOptions::default();
        let cases = [
            RandomOptions {
                concepts: MAX_CONCEPTS + 1,
                ..base.clone()
            },
            RandomOptions {
                top_level: MAX_METADATA + 1,
                ..base.clone()
            },
            RandomOptions {
                attribute_types: MAX_METADATA + 1,
                ..base.clone()
            },
            RandomOptions {
                refsets: MAX_METADATA + 1,
                ..base.clone()
            },
        ];
        for options in cases {
            assert!(matches!(
                generate(&options),
                Err(RandomError::TooLarge { .. })
            ));
        }
        for options in [
            RandomOptions {
                attribute_percent: 101,
                ..base.clone()
            },
            RandomOptions {
                defined_percent: 255,
                ..base.clone()
            },
        ] {
            assert!(matches!(
                generate(&options),
                Err(RandomError::Percent { .. })
            ));
        }
        let no_top = RandomOptions {
            top_level: 0,
            ..base.clone()
        };
        assert!(matches!(generate(&no_top), Err(RandomError::NoTopLevel)));
    }

    #[test]
    fn item_ranges_that_cannot_compose_are_typed_errors() {
        let zero = RandomOptions {
            first_item: 0,
            ..RandomOptions::default()
        };
        assert!(matches!(generate(&zero), Err(RandomError::Id(_))));
        // Concept ids fit but the (twice as many) description ids do not.
        let options = RandomOptions {
            concepts: 10,
            first_item: MAX_ITEM - 30,
            ..RandomOptions::default()
        };
        assert!(matches!(generate(&options), Err(RandomError::Id(_))));
    }

    #[test]
    fn an_empty_generation_is_the_root_and_metadata_only() {
        let options = RandomOptions {
            concepts: 0,
            top_level: 0,
            attribute_types: 0,
            refsets: 0,
            ..RandomOptions::default()
        };
        let release = generate(&options).unwrap();
        assert_eq!(release.concepts.len(), METADATA.len() + 1);
        assert_eq!(release.relationships.len(), METADATA.len());
        assert!(release.simple_members.is_empty());
    }

    #[test]
    fn attributes_without_attribute_types_are_skipped() {
        let options = RandomOptions {
            concepts: 50,
            attribute_types: 0,
            attribute_percent: 100,
            ..RandomOptions::default()
        };
        let release = generate(&options).unwrap();
        assert!(release
            .relationships
            .iter()
            .all(|r| r.type_id == constants::IS_A));
        assert!(release
            .concepts
            .iter()
            .all(|c| c.definition_status_id == constants::PRIMITIVE));
    }
}

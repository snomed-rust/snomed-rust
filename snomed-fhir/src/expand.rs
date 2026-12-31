//! `ValueSet/$expand` (Value Set Expansion), per `spec/11-fhir.md`.

use std::collections::HashSet;

use snomed_core::sctid::SctId;
use snomed_ecl::SchemeAliasMap;
use snomed_store::SnapshotStore;

use crate::error::FhirError;
use crate::lookup::{designations_for, display_for};
use crate::{Designation, SNOMED_CT_SYSTEM};

/// One of SNOMED CT's implicit value set forms
/// ([hl7.org/fhir/R4/snomedct.html](https://www.hl7.org/fhir/R4/snomedct.html)),
/// parsed from a `$expand` `url`. Exposed publicly since knowing which
/// form a `url` parsed to is independently useful to a hosting server
/// (e.g. for logging or caching), not just an internal detail of
/// [`expand`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImplicitValueSet {
    /// `?fhir_vs` — every concept.
    AllConcepts,
    /// `?fhir_vs=isa/[sctid]` — the concept and its descendants.
    IsA(SctId),
    /// `?fhir_vs=refset/[sctid]` — members of the named refset.
    Refset(SctId),
    /// `?fhir_vs=ecl/[ecl]` — an arbitrary ECL expression, evaluated via
    /// `snomed-ecl`. Holds the UTF-8 ECL text after the URL parser decodes it.
    Ecl(String),
    /// `?fhir_vs=refset` — refsets with active members or an active
    /// order-zero descriptor, including empty refsets (spec/11 rule 8).
    AllRefsets,
}

/// A FHIR `ValueSet.compose.include` or `exclude` filter over SNOMED CT
/// ([spec/11-fhir.md](../../spec/11-fhir.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ComposeFilter {
    /// `property = "concept"`, `op = "is-a"` — the concept and its descendants.
    IsA(SctId),
    /// `property = "concept"`, `op = "descendent-of"` — strict descendants.
    DescendentOf(SctId),
    /// `property = "concept"`, `op = "is-not-a"` — all loaded concepts outside `is-a`.
    IsNotA(SctId),
    /// `property = "concept"`, `op = "in"` — active members of the named refset.
    InRefset(SctId),
    /// `property = "concept"`, `op = "not-in"` — all loaded concepts not in the named refset.
    NotInRefset(SctId),
    /// `property = "constraint"`, `op = "="` — an ECL expression.
    Ecl(String),
}

/// One `ValueSet.compose.include` or `ValueSet.compose.exclude` criterion
/// ([spec/11-fhir.md](../../spec/11-fhir.md)).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ComposeCriterion {
    /// Code system URI; MUST equal [`SNOMED_CT_SYSTEM`] (spec/11 rule 1).
    pub system: String,
    /// Explicit enumerated concept codes (`concept`).
    pub concepts: Vec<SctId>,
    /// Property filters (`filter`), intersected (AND'd) together.
    pub filters: Vec<ComposeFilter>,
}

/// A typed FHIR `ValueSet.compose` model for inline `$expand`
/// ([spec/11-fhir.md](../../spec/11-fhir.md)).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ValueSetCompose {
    /// `compose.inactive`: `Some(false)` excludes inactive concepts even when
    /// `ExpandOptions::active_only` is `false`.
    pub inactive: Option<bool>,
    /// Criteria whose matched sets are unioned (OR'd).
    pub include: Vec<ComposeCriterion>,
    /// Criteria subtracted from the included union.
    pub exclude: Vec<ComposeCriterion>,
}

/// Options for [`expand`] and [`expand_value_set`], mirroring `$expand`'s
/// optional input parameters this crate supports (spec/11).
#[derive(Debug, Clone, Copy, Default)]
pub struct ExpandOptions<'a> {
    /// `activeOnly` — exclude inactive concepts when `true`.
    pub active_only: bool,
    /// `includeDesignations` — populate each `contains` entry's
    /// `designation` list when `true`.
    pub include_designations: bool,
    /// Stands in for `displayLanguage`/designation language, same
    /// rationale as `lookup`'s `language_refset` (spec/11's "Dialect
    /// instead of `displayLanguage`" note).
    pub language_refset: Option<SctId>,
    /// `filter` — case-insensitive substring match against each
    /// candidate's active description terms. A deliberate simplification
    /// versus FHIR's "server decides, ideally with relevance ranking"
    /// latitude (spec/11).
    pub filter: Option<&'a str>,
    /// `count` — maximum number of `contains` entries to return. `None`
    /// returns every match after `offset`.
    pub count: Option<usize>,
    /// `offset` — how many matches (after filtering) to skip. An offset
    /// greater than `total` is rejected with [`FhirError::InvalidPaging`];
    /// an offset equal to `total` is an empty last page.
    pub offset: usize,
    /// The identifier schemes that `NAME#code` in an ECL expression may name
    /// (spec/11 rule 13). `None` resolves no alias.
    pub scheme_aliases: Option<&'a SchemeAliasMap>,
}

/// One `ValueSet.expansion.contains` entry.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpansionContains {
    pub system: &'static str,
    pub code: SctId,
    /// Same fallback rule as `lookup`'s `display` (spec/11): preferred
    /// term in `language_refset` if given and found, else the FSN, else
    /// `None` for a description-less concept.
    pub display: Option<String>,
    /// Populated only when `ExpandOptions::include_designations` is set;
    /// otherwise always empty.
    pub designation: Vec<Designation>,
    /// `ValueSet.expansion.contains.inactive`: `true` when the concept is
    /// inactive in the snapshot. Always `false` under
    /// `ExpandOptions::active_only` (spec/11 rule 7).
    pub inactive: bool,
}

/// The result of [`expand`]. Not a FHIR `ValueSet` resource — a hosting
/// server builds `ValueSet.expansion` from these fields.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Expansion {
    /// Total matches after `activeOnly`/`filter`, before `offset`/`count`
    /// pagination — i.e. how many there would be with no paging at all.
    pub total: usize,
    /// The `offset` as supplied; never greater than `total` (a larger offset
    /// is an error, not clamped).
    pub offset: usize,
    pub contains: Vec<ExpansionContains>,
}

/// Parses a `$expand` `url` into the [`ImplicitValueSet`] form it
/// describes, per spec/11's five-row table — all five are recognized.
/// Returns [`FhirError::UnsupportedSystem`] when the URL's base isn't
/// [`SNOMED_CT_SYSTEM`], and [`FhirError::UnsupportedValueSet`] for any
/// query shape that isn't one of the five (or an `isa/`/`refset/` id
/// that isn't a syntactically valid SCTID).
///
/// Pass the original URL. After splitting the query, the parser decodes
/// the `fhir_vs` value once as UTF-8 and preserves literal `+` characters
/// (spec/11). Invalid escapes return [`FhirError::MalformedUrlEncoding`].
pub fn parse_implicit_value_set(url: &str) -> Result<ImplicitValueSet, FhirError> {
    // The system is judged first: a foreign URL is foreign with or without
    // a query.
    let (base, query) = match url.split_once('?') {
        Some((base, query)) => (base, Some(query)),
        None => (url, None),
    };
    // Text with no scheme names no system at all.
    if base != SNOMED_CT_SYSTEM && (query.is_some() || base.contains(':')) {
        return Err(FhirError::UnsupportedSystem(base.to_string()));
    }
    let Some(query) = query else {
        return Err(FhirError::UnsupportedValueSet(url.to_string()));
    };

    if query == "fhir_vs" {
        return Ok(ImplicitValueSet::AllConcepts);
    }
    let Some(value) = query.strip_prefix("fhir_vs=") else {
        return Err(FhirError::UnsupportedValueSet(url.to_string()));
    };
    // A URL is percent-encoded by definition (RFC 3986), and the forms
    // that carry ECL are unusable without decoding: FHIR's own published
    // example is `?fhir_vs=ecl/%3C%3C%2027624003`. Decoding happens after
    // the `?` and `fhir_vs=` splits, so an encoded `%3F`/`%3D` in the
    // payload can never be mistaken for a real delimiter (spec/11).
    let value = &percent_decode(value, url)?;
    if value == "refset" {
        return Ok(ImplicitValueSet::AllRefsets);
    }
    if let Some(id) = value.strip_prefix("isa/") {
        return SctId::parse(id)
            .map(ImplicitValueSet::IsA)
            .map_err(|_| FhirError::UnsupportedValueSet(url.to_string()));
    }
    if let Some(id) = value.strip_prefix("refset/") {
        return SctId::parse(id)
            .map(ImplicitValueSet::Refset)
            .map_err(|_| FhirError::UnsupportedValueSet(url.to_string()));
    }
    if let Some(ecl) = value.strip_prefix("ecl/") {
        return Ok(ImplicitValueSet::Ecl(ecl.to_string()));
    }
    Err(FhirError::UnsupportedValueSet(url.to_string()))
}

/// The exclusive end of the page that starts at `offset`, which is `total` or less.
///
/// A `count` that runs past the end of the result is a normal short last page, cut at `total`
/// (FHIR `$expand` paging, spec/11). An `offset + count` that overflows `usize` is a
/// malformed paging request and is rejected rather than replaced (RCA-IN-1).
fn page_end(offset: usize, count: Option<usize>, total: usize) -> Result<usize, FhirError> {
    match count {
        Some(count) => {
            offset
                .checked_add(count)
                .map(|end| end.min(total))
                .ok_or(FhirError::InvalidPaging(format!(
                    "offset {offset} plus count {count} overflows"
                )))
        }
        None => Ok(total),
    }
}

/// Expands the implicit value set named by `url`, per spec/11's
/// `$expand` section. See [`parse_implicit_value_set`] for the URL forms
/// understood and [`ExpandOptions`] for the supported optional
/// parameters.
///
/// # Errors
///
/// [`FhirError::InvalidPaging`] (a client error) if `offset` is greater than
/// the total number of matches, or `offset + count` overflows `usize`. An
/// `offset` equal to the total is valid and gives an empty page.
pub fn expand(
    store: &SnapshotStore,
    url: &str,
    options: &ExpandOptions,
) -> Result<Expansion, FhirError> {
    let value_set = parse_implicit_value_set(url)?;
    let candidates = candidate_ids(store, &value_set, options.scheme_aliases)?;
    finalize_expansion(store, candidates, options)
}

/// Expands an inline FHIR `ValueSet.compose` model, per spec/11's `$expand`
/// section. Separate `include` criteria are unioned, multiple `filters`
/// within one criterion are intersected, and `exclude` criteria are
/// subtracted from the union before applying `activeOnly`, `filter`, and
/// paging (spec/11 rules 1, 5, 6, and 7).
///
/// # Errors
///
/// Returns [`FhirError::UnsupportedSystem`] if any `include` or `exclude`
/// criterion names a system other than [`SNOMED_CT_SYSTEM`],
/// [`FhirError::UnknownRefset`] if an [`ComposeFilter::InRefset`] or
/// [`ComposeFilter::NotInRefset`] names a reference set the snapshot holds
/// nothing about,
/// [`FhirError::InvalidEcl`] if an [`ComposeFilter::Ecl`] fails to parse, or
/// [`FhirError::InvalidPaging`] if paging parameters are invalid.
pub fn expand_value_set(
    store: &SnapshotStore,
    compose: &ValueSetCompose,
    options: &ExpandOptions,
) -> Result<Expansion, FhirError> {
    let mut candidates = HashSet::new();
    for criterion in &compose.include {
        candidates.extend(evaluate_criterion(
            store,
            criterion,
            options.scheme_aliases,
        )?);
    }
    for criterion in &compose.exclude {
        let excluded = evaluate_criterion(store, criterion, options.scheme_aliases)?;
        candidates.retain(|id| !excluded.contains(id));
    }
    let mut effective = *options;
    if compose.inactive == Some(false) {
        effective.active_only = true;
    }
    finalize_expansion(store, candidates.into_iter().collect(), &effective)
}

/// Rejects a hierarchy filter on a concept the snapshot does not have
/// (spec/11 rule 12).
fn require_known_concept(store: &SnapshotStore, filter: &ComposeFilter) -> Result<(), FhirError> {
    match filter {
        ComposeFilter::IsA(id) | ComposeFilter::DescendentOf(id) | ComposeFilter::IsNotA(id)
            if store.concept(*id).is_none() =>
        {
            Err(FhirError::UnknownCode(*id))
        }
        _ => Ok(()),
    }
}

fn evaluate_criterion(
    store: &SnapshotStore,
    criterion: &ComposeCriterion,
    aliases: Option<&SchemeAliasMap>,
) -> Result<HashSet<SctId>, FhirError> {
    if criterion.system != SNOMED_CT_SYSTEM {
        return Err(FhirError::UnsupportedSystem(criterion.system.clone()));
    }
    let mut result: Option<HashSet<SctId>> = if criterion.concepts.is_empty() {
        None
    } else {
        Some(criterion.concepts.iter().copied().collect())
    };
    for filter in &criterion.filters {
        require_known_refset(store, filter)?;
        require_known_concept(store, filter)?;
        let matched = evaluate_compose_filter(store, filter, aliases)?;
        result = Some(match result {
            Some(mut current) => {
                current.retain(|id| matched.contains(id));
                current
            }
            None => matched,
        });
    }
    Ok(result.unwrap_or_else(|| store.concepts().map(|c| c.id).collect()))
}

/// Rejects an `in`/`not-in` filter on a reference set the snapshot holds no
/// member row for, active or not, and no active order-zero descriptor of
/// (spec/11 rule 11).
fn require_known_refset(store: &SnapshotStore, filter: &ComposeFilter) -> Result<(), FhirError> {
    let (ComposeFilter::InRefset(id) | ComposeFilter::NotInRefset(id)) = filter else {
        return Ok(());
    };
    if store.member_refset_ids().any(|known| known == *id) || is_described_refset(store, *id) {
        Ok(())
    } else {
        Err(FhirError::UnknownRefset(*id))
    }
}

/// Whether an active descriptor defines `id` as a reference set, members or
/// none (spec/11 rule 8).
fn is_described_refset(store: &SnapshotStore, id: SctId) -> bool {
    store
        .refset_descriptor_members(snomed_core::constants::REFSET_DESCRIPTOR, id)
        .iter()
        .any(|row| row.attribute_order == 0)
}

fn evaluate_compose_filter(
    store: &SnapshotStore,
    filter: &ComposeFilter,
    aliases: Option<&SchemeAliasMap>,
) -> Result<HashSet<SctId>, FhirError> {
    Ok(match filter {
        ComposeFilter::IsA(id) => store.descendants(*id).into_iter().chain([*id]).collect(),
        ComposeFilter::DescendentOf(id) => store.descendants(*id),
        ComposeFilter::IsNotA(id) => {
            let mut excluded = store.descendants(*id);
            excluded.insert(*id);
            store
                .concepts()
                .map(|c| c.id)
                .filter(|cid| !excluded.contains(cid))
                .collect()
        }
        ComposeFilter::InRefset(id) => store.refset_members(*id).collect(),
        ComposeFilter::NotInRefset(id) => {
            let members: HashSet<SctId> = store.refset_members(*id).collect();
            store
                .concepts()
                .map(|c| c.id)
                .filter(|cid| !members.contains(cid))
                .collect()
        }
        ComposeFilter::Ecl(text) => ecl_concepts(store, text, aliases)?,
    })
}

fn finalize_expansion(
    store: &SnapshotStore,
    mut filtered: Vec<SctId>,
    options: &ExpandOptions,
) -> Result<Expansion, FhirError> {
    filtered.sort_unstable();
    // A populated refset can also have an explicit descriptor (spec/11 rule 8).
    filtered.dedup();
    // An empty filter restricts nothing (spec/11).
    let needle = options
        .filter
        .filter(|text| !text.is_empty())
        .map(str::to_lowercase);
    // Hierarchy, membership, and ECL queries can yield ids without a loaded
    // concept row. Resolve them before counting or paging (spec/11 rule 6).
    filtered.retain(|&id| {
        store
            .concept(id)
            .is_some_and(|c| !options.active_only || c.active)
            && needle
                .as_ref()
                .is_none_or(|text| matches_filter(store, id, text))
    });

    let total = filtered.len();
    let offset = options.offset;
    if offset > total {
        return Err(FhirError::InvalidPaging(format!(
            "offset {offset} is past the end of the {total} matches"
        )));
    }
    let end = page_end(offset, options.count, total)?;

    let contains = filtered
        .into_iter()
        .take(end)
        .skip(offset)
        .map(|code| ExpansionContains {
            system: SNOMED_CT_SYSTEM,
            code,
            inactive: !store.is_active(code),
            display: display_for(store, options.language_refset, code),
            designation: if options.include_designations {
                designations_for(store, options.language_refset, code)
            } else {
                Vec::new()
            },
        })
        .collect();

    Ok(Expansion {
        total,
        offset,
        contains,
    })
}

/// Decodes `%XX` escapes in one query-parameter value.
///
/// `+` is left alone: that spelling of a space belongs to
/// `application/x-www-form-urlencoded` form bodies, not to URI query
/// syntax (RFC 3986), and ECL uses `+` in its own right — decoding it
/// would corrupt a concrete numeric value like `#+5`.
fn percent_decode(value: &str, url: &str) -> Result<String, FhirError> {
    if !value.contains('%') {
        return Ok(value.to_string());
    }
    let malformed = || FhirError::MalformedUrlEncoding(url.to_string());
    let bytes = value.as_bytes();
    let mut out: Vec<u8> = Vec::with_capacity(bytes.len());
    let mut i = 0;
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: i < bytes.len() <= isize::MAX, so i + 1 and i + 3 cannot overflow"
    )]
    while let Some(&byte) = bytes.get(i) {
        if byte != b'%' {
            out.push(byte);
            i += 1;
            continue;
        }
        let Some(&[hi, lo]) = bytes.get(i + 1..i + 3).and_then(<[u8]>::first_chunk::<2>) else {
            return Err(malformed());
        };
        let digit = |b: u8| char::from(b).to_digit(16).ok_or_else(malformed);
        let byte = digit(hi)?
            .checked_mul(16)
            .and_then(|high| high.checked_add(digit(lo).ok()?))
            .and_then(|n| u8::try_from(n).ok())
            .ok_or_else(malformed)?;
        out.push(byte);
        i += 3;
    }
    String::from_utf8(out).map_err(|_| malformed())
}

/// The concepts an ECL expression selects, resolving `NAME#code` through the
/// caller's aliases (spec/11 rule 13).
fn ecl_concepts(
    store: &SnapshotStore,
    text: &str,
    aliases: Option<&SchemeAliasMap>,
) -> Result<HashSet<SctId>, FhirError> {
    let expr = match aliases {
        Some(aliases) => snomed_ecl::parse_with_aliases(text, aliases),
        None => snomed_ecl::parse(text),
    }
    .map_err(|e| FhirError::InvalidEcl(e.to_string()))?;
    snomed_ecl::evaluate_concepts(&expr, store).map_err(|e| FhirError::InvalidEcl(e.to_string()))
}

fn candidate_ids(
    store: &SnapshotStore,
    value_set: &ImplicitValueSet,
    aliases: Option<&SchemeAliasMap>,
) -> Result<Vec<SctId>, FhirError> {
    Ok(match value_set {
        ImplicitValueSet::AllConcepts => store.concepts().map(|c| c.id).collect(),
        ImplicitValueSet::IsA(id) => store.descendants(*id).into_iter().chain([*id]).collect(),
        ImplicitValueSet::Refset(id) => store.refset_members(*id).collect(),
        ImplicitValueSet::Ecl(text) => ecl_concepts(store, text, aliases)?.into_iter().collect(),
        ImplicitValueSet::AllRefsets => {
            use snomed_core::constants::REFSET_DESCRIPTOR;
            let described = store
                .refset_members(REFSET_DESCRIPTOR)
                .filter(|&id| is_described_refset(store, id));
            store.refset_ids().chain(described).collect()
        }
    })
}

/// `filter` arrives already lowercased — once for the whole expansion,
/// not once per candidate concept. Lowercasing it inside would be the
/// per-candidate mistake spec/10 rule 0 names for ECL; the same reasoning
/// applies to any predicate run across a result set.
fn matches_filter(store: &SnapshotStore, id: SctId, needle: &str) -> bool {
    store
        .descriptions_of(id)
        .any(|d| d.active && d.term.to_lowercase().contains(needle))
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_end_rejects_overflow() {
        assert_eq!(page_end(3, Some(2), 10), Ok(5));
        assert_eq!(page_end(3, Some(7), 10), Ok(10)); // last count that fits exactly
        assert_eq!(page_end(3, Some(8), 10), Ok(10)); // first count past the end
        assert!(matches!(
            page_end(1, Some(usize::MAX), 10),
            Err(FhirError::InvalidPaging(_))
        ));
        assert_eq!(page_end(3, None, 10), Ok(10));
    }

    #[test]
    fn percent_decoding_rejects_bad_escapes() {
        assert_eq!(percent_decode("a%41b", "u").ok().as_deref(), Some("aAb"));
        assert!(percent_decode("a%4", "u").is_err());
        assert!(percent_decode("a%zz", "u").is_err());
    }
    use snomed_core::components::{Concept, Description, Relationship};
    use snomed_core::constants;
    use snomed_core::member_id::MemberId;
    use snomed_core::sctid::ComponentType;
    use snomed_core::time::EffectiveTime;

    const ROOT: SctId = constants::ROOT_CONCEPT;
    const FINDING: SctId = SctId::new_unchecked(404684003);
    const DISEASE: SctId = SctId::new_unchecked(64572001);

    fn concept(id: SctId, active: bool) -> Concept {
        Concept {
            id,
            effective_time: EffectiveTime::new_unchecked(20190731),
            active,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        }
    }

    fn fsn(id: u64, concept_id: SctId, term: &str) -> Description {
        Description {
            id: SctId::compose(id, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            concept_id,
            language_code: "en".to_string(),
            type_id: constants::FULLY_SPECIFIED_NAME,
            term: term.to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        }
    }

    fn is_a(item: u64, source: SctId, destination: SctId) -> Relationship {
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

    // ROOT <- FINDING <- DISEASE, all active with FSNs, DISEASE inactive
    // in one variant used by the activeOnly test.
    fn fixture(disease_active: bool) -> SnapshotStore {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, true));
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(DISEASE, disease_active));
        b.add_description(fsn(2001, ROOT, "SNOMED CT Concept (SNOMED RT+CTV3)"));
        b.add_description(fsn(2002, FINDING, "Clinical finding (finding)"));
        b.add_description(fsn(2003, DISEASE, "Disease (disorder)"));
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.build()
    }

    #[test]
    fn parses_all_five_documented_url_forms() {
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs").unwrap(),
            ImplicitValueSet::AllConcepts
        );
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=isa/404684003").unwrap(),
            ImplicitValueSet::IsA(FINDING)
        );
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=refset/404684003").unwrap(),
            ImplicitValueSet::Refset(FINDING)
        );
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=ecl/<< 404684003").unwrap(),
            ImplicitValueSet::Ecl("<< 404684003".to_string())
        );
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=refset").unwrap(),
            ImplicitValueSet::AllRefsets
        );
    }

    #[test]
    fn rejects_a_genuinely_unrecognized_query_shape() {
        for url in [
            "http://snomed.info/sct?not_fhir_vs=nonsense",
            "http://snomed.info/sct?fhir_vs=nonsense",
            "http://snomed.info/sct?fhir_vs=isa/not-an-sctid",
            "http://snomed.info/sct?fhir_vs=refset/not-an-sctid",
        ] {
            let err = parse_implicit_value_set(url).unwrap_err();
            assert!(matches!(err, FhirError::UnsupportedValueSet(_)));
        }
    }

    #[test]
    fn rejects_a_non_snomed_system_url() {
        let err = parse_implicit_value_set("http://loinc.org?fhir_vs").unwrap_err();
        assert!(matches!(err, FhirError::UnsupportedSystem(s) if s == "http://loinc.org"));
    }

    #[test]
    fn rejects_an_unrecognized_url() {
        let err = parse_implicit_value_set("not a url at all").unwrap_err();
        assert!(matches!(err, FhirError::UnsupportedValueSet(_)));
    }

    #[test]
    fn all_concepts_expands_every_concept_sorted() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs",
            &ExpandOptions::default(),
        )
        .unwrap();
        assert_eq!(result.total, 3);
        let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
        assert_eq!(codes, {
            let mut v = vec![ROOT, FINDING, DISEASE];
            v.sort();
            v
        });
    }

    #[test]
    fn isa_expands_self_and_descendants() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs=isa/404684003",
            &ExpandOptions::default(),
        )
        .unwrap();
        let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
        let mut expected = vec![FINDING, DISEASE];
        expected.sort();
        assert_eq!(codes, expected);
    }

    #[test]
    fn isa_of_an_unknown_concept_is_empty_not_an_error() {
        let store = fixture(true);
        let unknown = SctId::compose(9999, ComponentType::Concept, None).unwrap();
        let result = expand(
            &store,
            &format!("http://snomed.info/sct?fhir_vs=isa/{unknown}"),
            &ExpandOptions::default(),
        )
        .unwrap();
        assert_eq!(result.total, 0);
    }

    #[test]
    fn isa_pages_only_loaded_concepts_across_a_missing_intermediate() {
        let mut builder = SnapshotStore::builder();
        builder.add_concept(concept(ROOT, true));
        builder.add_concept(concept(FINDING, false));
        builder.add_relationship(is_a(1, DISEASE, ROOT));
        builder.add_relationship(is_a(2, FINDING, DISEASE));
        let store = builder.build();

        let url = format!("{SNOMED_CT_SYSTEM}?fhir_vs=isa/{ROOT}");
        let page = expand(
            &store,
            &url,
            &ExpandOptions {
                offset: 1,
                count: Some(1),
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(page.total, 2);
        assert_eq!(page.contains.len(), 1);
        assert_eq!(page.contains[0].code, FINDING);
        assert!(page.contains[0].inactive);
    }

    #[test]
    fn ecl_form_evaluates_via_snomed_ecl() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs=ecl/<< 404684003 MINUS << 64572001",
            &ExpandOptions::default(),
        )
        .unwrap();
        let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
        assert_eq!(codes, vec![FINDING]);
    }

    #[test]
    fn invalid_ecl_is_reported_not_panicked() {
        let store = fixture(true);
        let err = expand(
            &store,
            "http://snomed.info/sct?fhir_vs=ecl/<<<",
            &ExpandOptions::default(),
        )
        .unwrap_err();
        assert!(matches!(err, FhirError::InvalidEcl(_)));
    }

    #[test]
    fn active_only_excludes_inactive_concepts() {
        let store = fixture(false); // DISEASE inactive
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs",
            &ExpandOptions {
                active_only: true,
                ..Default::default()
            },
        )
        .unwrap();
        let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
        assert!(!codes.contains(&DISEASE), "{codes:?}");
        assert_eq!(result.total, 2);
    }

    #[test]
    fn filter_matches_description_text_case_insensitively() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs",
            &ExpandOptions {
                filter: Some("disease"),
                ..Default::default()
            },
        )
        .unwrap();
        let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
        assert_eq!(codes, vec![DISEASE]);
    }

    #[test]
    fn count_and_offset_paginate_after_total_is_computed() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs",
            &ExpandOptions {
                count: Some(1),
                offset: 1,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(result.total, 3, "total reflects all matches, not the page");
        assert_eq!(result.offset, 1);
        assert_eq!(result.contains.len(), 1);
    }

    #[test]
    fn overflowing_paging_and_offset_past_end_are_rejected() {
        let store = fixture(true);
        let url = "http://snomed.info/sct?fhir_vs";
        let err = expand(
            &store,
            url,
            &ExpandOptions {
                count: Some(usize::MAX),
                offset: 1,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(matches!(err, FhirError::InvalidPaging(_)));
        let err = expand(
            &store,
            url,
            &ExpandOptions {
                offset: 4,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(matches!(&err, FhirError::InvalidPaging(m) if m.contains('4') && m.contains('3')));
        let end = expand(
            &store,
            url,
            &ExpandOptions {
                offset: 3,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!((end.total, end.offset, end.contains.len()), (3, 3, 0));
    }

    #[test]
    fn display_and_designations_follow_lookup_semantics() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs=isa/404684003",
            &ExpandOptions {
                include_designations: true,
                ..Default::default()
            },
        )
        .unwrap();
        let finding = result.contains.iter().find(|c| c.code == FINDING).unwrap();
        assert_eq!(
            finding.display.as_deref(),
            Some("Clinical finding (finding)")
        );
        assert_eq!(finding.designation.len(), 1);
    }

    #[test]
    fn designations_are_empty_when_not_requested() {
        let store = fixture(true);
        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs=isa/404684003",
            &ExpandOptions::default(),
        )
        .unwrap();
        assert!(result.contains.iter().all(|c| c.designation.is_empty()));
    }

    #[test]
    fn bare_refset_form_expands_every_refset_identifier() {
        use snomed_rf2::refset::{RefsetMemberCore, SimpleRefsetMember};

        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(DISEASE, true));
        // DISEASE is used as a refset identifier (has one active member);
        // FINDING is a plain concept, never a refset identifier.
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000031").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: DISEASE,
                referenced_component_id: FINDING,
            },
        });
        let store = b.build();

        let result = expand(
            &store,
            "http://snomed.info/sct?fhir_vs=refset",
            &ExpandOptions::default(),
        )
        .unwrap();
        let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
        assert_eq!(codes, vec![DISEASE]);
    }

    #[test]
    fn bare_refsets_include_explicit_definitions_independently_of_members() {
        use snomed_rf2::refset::{
            RefsetDescriptorRefsetMember, RefsetMemberCore, SimpleRefsetMember,
        };

        let [empty, retired_members, populated, missing, inactive, extra_only, withdrawn, historical] =
            [7100, 7101, 7102, 7103, 7104, 7105, 7106, 7107]
                .map(|item| SctId::compose(item, ComponentType::Concept, None).unwrap());
        let mut b = SnapshotStore::builder();
        for id in [
            empty,
            retired_members,
            populated,
            extra_only,
            withdrawn,
            historical,
            FINDING,
        ] {
            b.add_concept(concept(id, true));
        }
        b.add_concept(concept(inactive, false));
        let core = |uuid, refset_id, referenced_component_id, active| RefsetMemberCore {
            id: MemberId::from_u128(uuid),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active,
            module_id: constants::CORE_MODULE,
            refset_id,
            referenced_component_id,
        };
        for (uuid, id, active, attribute_order) in [
            (1, empty, true, 0),
            (2, retired_members, true, 0),
            (3, populated, true, 0),
            (4, missing, true, 0),
            (5, inactive, true, 0),
            (6, extra_only, true, 1),
            (7, withdrawn, false, 0),
        ] {
            b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
                core: core(uuid, constants::REFSET_DESCRIPTOR, id, active),
                attribute_description_id: ROOT,
                attribute_type_id: ROOT,
                attribute_order,
            });
        }
        for (uuid, id, active) in [
            (8, retired_members, false),
            (9, populated, true),
            (10, historical, false),
        ] {
            b.add_simple_member(SimpleRefsetMember {
                core: core(uuid, id, FINDING, active),
            });
        }
        let store = b.build();
        let bare = "http://snomed.info/sct?fhir_vs=refset";
        let codes = |url: &str, options: ExpandOptions| {
            let page = expand(&store, url, &options).unwrap();
            (
                page.total,
                page.contains
                    .into_iter()
                    .map(|c| c.code)
                    .collect::<Vec<_>>(),
            )
        };
        assert_eq!(
            codes(bare, ExpandOptions::default()),
            (4, vec![empty, retired_members, populated, inactive])
        );
        assert_eq!(
            codes(
                bare,
                ExpandOptions {
                    active_only: true,
                    offset: 1,
                    count: Some(2),
                    ..Default::default()
                }
            ),
            (3, vec![retired_members, populated])
        );
        for id in [empty, retired_members] {
            assert_eq!(
                codes(&format!("{bare}/{id}"), ExpandOptions::default()),
                (0, vec![])
            );
        }
        assert_eq!(
            codes(&format!("{bare}/{populated}"), ExpandOptions::default()),
            (1, vec![FINDING])
        );
        assert_eq!(
            store.refset_ids().collect::<Vec<_>>(),
            vec![populated, constants::REFSET_DESCRIPTOR]
        );
    }

    #[test]
    fn bare_refset_form_drops_a_refset_id_with_no_concept_row() {
        use snomed_rf2::refset::{RefsetMemberCore, SimpleRefsetMember};

        // spec/11 rule 6: a refset whose own concept is not loaded must not
        // be emitted as an (apparently inactive) code.
        let unloaded = SctId::compose(7003, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000032").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: unloaded,
                referenced_component_id: FINDING,
            },
        });
        let result = expand(
            &b.build(),
            "http://snomed.info/sct?fhir_vs=refset",
            &ExpandOptions::default(),
        )
        .unwrap();
        assert_eq!(result.total, 0);
        assert!(result.contains.is_empty());
    }

    #[test]
    fn a_specific_refset_form_returns_its_members() {
        use snomed_core::member_id::MemberId;
        use snomed_rf2::refset::{RefsetMemberCore, SimpleRefsetMember};

        let refset = SctId::compose(7001, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse("80000000-0000-4000-8000-000000000041").unwrap(),
                effective_time: EffectiveTime::new_unchecked(20260131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: FINDING,
            },
        });
        let result = expand(
            &b.build(),
            &format!("http://snomed.info/sct?fhir_vs=refset/{refset}"),
            &ExpandOptions::default(),
        )
        .unwrap();
        assert_eq!(result.contains.len(), 1);
        assert_eq!(result.contains[0].code, FINDING);
    }

    #[test]
    fn refset_and_ecl_expansion_drop_non_concept_members() {
        use snomed_core::member_id::MemberId;
        use snomed_rf2::refset::{RefsetMemberCore, SimpleRefsetMember};

        // spec/11 rule 6: a refset naming a description yields no code for it.
        let refset = SctId::compose(7002, ComponentType::Concept, None).unwrap();
        let desc = SctId::compose(1200, ComponentType::Description, None).unwrap();
        let member = |n: u8, component: SctId| SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::parse(&format!("80000000-0000-4000-8000-0000000000{n:02}")).unwrap(),
                effective_time: EffectiveTime::new_unchecked(20260131),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: component,
            },
        };
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(DISEASE, false)); // inactive stays eligible
        b.add_simple_member(member(51, FINDING));
        b.add_simple_member(member(52, DISEASE));
        b.add_simple_member(member(53, desc));
        let store = b.build();
        for url in [
            format!("http://snomed.info/sct?fhir_vs=refset/{refset}"),
            format!("http://snomed.info/sct?fhir_vs=ecl/%5E%20{refset}"),
        ] {
            let result = expand(&store, &url, &ExpandOptions::default()).unwrap();
            let codes: Vec<SctId> = result.contains.iter().map(|c| c.code).collect();
            assert_eq!(result.total, 2, "{url}");
            assert!(!codes.contains(&desc), "{url}");
            assert!(
                codes.contains(&FINDING) && codes.contains(&DISEASE),
                "{url}"
            );
        }

        // A description-only refset contributes zero codes.
        let mut b = SnapshotStore::builder();
        b.add_simple_member(member(54, desc));
        let result = expand(
            &b.build(),
            &format!("http://snomed.info/sct?fhir_vs=refset/{refset}"),
            &ExpandOptions::default(),
        )
        .unwrap();
        assert_eq!(result.total, 0);
        assert!(result.contains.is_empty());
    }

    #[test]
    fn expansion_entries_flag_inactive_concepts() {
        // spec/11 rule 7.
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(DISEASE, false));
        let store = b.build();
        let all = expand(
            &store,
            "http://snomed.info/sct?fhir_vs",
            &ExpandOptions::default(),
        )
        .unwrap();
        let flags: Vec<(SctId, bool)> = all.contains.iter().map(|c| (c.code, c.inactive)).collect();
        assert_eq!(flags, vec![(DISEASE, true), (FINDING, false)]);
        let active = expand(
            &store,
            "http://snomed.info/sct?fhir_vs",
            &ExpandOptions {
                active_only: true,
                ..ExpandOptions::default()
            },
        )
        .unwrap();
        assert!(active.contains.iter().all(|c| !c.inactive));
    }

    #[test]
    fn percent_encoded_urls_decode() {
        // FHIR's own published example spelling of the ECL form, from the
        // R4 SNOMED CT page: the operators and spaces arrive encoded.
        let expected = ImplicitValueSet::Ecl("<< 27624003".to_string());
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=ecl/%3C%3C%2027624003"),
            Ok(expected.clone())
        );
        // Lowercase hex digits are equally valid (RFC 3986).
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=ecl/%3c%3c%2027624003"),
            Ok(expected)
        );
        // An already-decoded url still works — decoding is idempotent for
        // payloads that contain no `%`.
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=ecl/<< 27624003"),
            Ok(ImplicitValueSet::Ecl("<< 27624003".to_string()))
        );
        // Non-ECL forms decode the same way.
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=isa%2f138875005"),
            Ok(ImplicitValueSet::IsA(constants::ROOT_CONCEPT))
        );
    }

    #[test]
    fn plus_is_a_literal_plus_not_a_space() {
        // `+` for space is form-encoding, not URI syntax — and ECL uses
        // `+` in concrete numeric values, so decoding it would corrupt
        // the expression rather than merely alter it.
        assert_eq!(
            parse_implicit_value_set("http://snomed.info/sct?fhir_vs=ecl/*:1142135004=%23+5"),
            Ok(ImplicitValueSet::Ecl("*:1142135004=#+5".to_string()))
        );
    }

    #[test]
    fn malformed_percent_encoding_is_its_own_error() {
        // A truncated or non-hex escape is a malformed *url*, which a
        // hosting server reports differently from an unsupported value set.
        for url in [
            "http://snomed.info/sct?fhir_vs=ecl/%",
            "http://snomed.info/sct?fhir_vs=ecl/%3",
            "http://snomed.info/sct?fhir_vs=ecl/%zz",
            "http://snomed.info/sct?fhir_vs=ecl/%0z",
            "http://snomed.info/sct?fhir_vs=ecl/%ff%fe",
        ] {
            assert_eq!(
                parse_implicit_value_set(url),
                Err(FhirError::MalformedUrlEncoding(url.to_string())),
                "{url} should be rejected as malformed percent-encoding"
            );
        }

        let store = SnapshotStore::builder().build();
        let url = "http://example.test/not-snomed";
        assert!(matches!(
            expand(&store, url, &ExpandOptions::default()),
            Err(FhirError::UnsupportedSystem(value)) if value == url
        ));
    }

    #[test]
    fn an_empty_filter_is_no_filter() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, true));
        let store = b.build(); // no descriptions at all
        let total = |filter| {
            let options = ExpandOptions {
                filter,
                ..Default::default()
            };
            expand(&store, "http://snomed.info/sct?fhir_vs", &options)
                .unwrap()
                .total
        };
        assert_eq!(total(None), 1);
        assert_eq!(total(Some("")), 1);
        assert_eq!(total(Some("x")), 0);
    }

    #[test]
    fn text_filter_ignores_inactive_descriptions() {
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, true));
        b.add_description(Description {
            id: SctId::compose(9801, ComponentType::Description, None).unwrap(),
            effective_time: EffectiveTime::new_unchecked(20240101),
            active: false,
            module_id: constants::CORE_MODULE,
            concept_id: ROOT,
            language_code: "en".to_string(),
            type_id: constants::SYNONYM,
            term: "Retired match".to_string(),
            case_significance_id: constants::CASE_INSENSITIVE,
        });
        let store = b.build();
        let res = expand(
            &store,
            &format!("{SNOMED_CT_SYSTEM}?fhir_vs"),
            &ExpandOptions {
                filter: Some("retired"),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(res.contains.is_empty());
    }
    #[test]
    fn a_url_without_a_query_is_judged_by_its_system_first() {
        assert!(matches!(
            parse_implicit_value_set("http://loinc.org"),
            Err(FhirError::UnsupportedSystem(system)) if system == "http://loinc.org"
        ));
        assert!(matches!(
            parse_implicit_value_set(SNOMED_CT_SYSTEM),
            Err(FhirError::UnsupportedValueSet(_))
        ));
    }

    #[test]
    fn expand_value_set_handles_concepts_filters_exclude_and_inactive() {
        use snomed_rf2::refset::{RefsetMemberCore, SimpleRefsetMember};

        let refset = SctId::compose(8201, ComponentType::Concept, None).unwrap();
        let unknown = SctId::compose(8202, ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, true));
        b.add_concept(concept(FINDING, true));
        b.add_concept(concept(DISEASE, false));
        b.add_concept(concept(refset, true));
        b.add_description(fsn(2001, ROOT, "SNOMED CT Concept (SNOMED RT+CTV3)"));
        b.add_description(fsn(2002, FINDING, "Clinical finding (finding)"));
        b.add_description(fsn(2003, DISEASE, "Disease (disorder)"));
        b.add_relationship(is_a(1, FINDING, ROOT));
        b.add_relationship(is_a(2, DISEASE, FINDING));
        b.add_simple_member(SimpleRefsetMember {
            core: RefsetMemberCore {
                id: MemberId::from_u128(42),
                effective_time: EffectiveTime::new_unchecked(20190731),
                active: true,
                module_id: constants::CORE_MODULE,
                refset_id: refset,
                referenced_component_id: DISEASE,
            },
        });
        let store = b.build();

        let sct = |concepts: Vec<SctId>, filters: Vec<ComposeFilter>| ComposeCriterion {
            system: SNOMED_CT_SYSTEM.to_string(),
            concepts,
            filters,
        };
        let codes = |compose: &ValueSetCompose, options: &ExpandOptions| {
            expand_value_set(&store, compose, options)
                .unwrap()
                .contains
                .into_iter()
                .map(|c| c.code)
                .collect::<Vec<_>>()
        };

        // Empty criterion matches every loaded concept; compose.inactive=Some(false) excludes DISEASE.
        let all_active = ValueSetCompose {
            inactive: Some(false),
            include: vec![sct(vec![], vec![])],
            exclude: vec![],
        };
        assert_eq!(
            codes(&all_active, &ExpandOptions::default()),
            vec![refset, ROOT, FINDING]
        );

        // Enumerated concepts intersected with a filter, unioned with another include, minus exclude.
        // Unknown concepts are omitted per spec/11 rule 6.
        let composed = ValueSetCompose {
            inactive: None,
            include: vec![
                sct(
                    vec![FINDING, DISEASE, unknown],
                    vec![ComposeFilter::IsA(FINDING)],
                ),
                sct(vec![], vec![ComposeFilter::DescendentOf(ROOT)]),
            ],
            exclude: vec![sct(vec![], vec![ComposeFilter::InRefset(refset)])],
        };
        assert_eq!(codes(&composed, &ExpandOptions::default()), vec![FINDING]);

        // Multiple filters within one criterion are AND'd: IsNotA + NotInRefset + Ecl.
        let multi = ValueSetCompose {
            inactive: None,
            include: vec![sct(
                vec![],
                vec![
                    ComposeFilter::IsNotA(DISEASE),
                    ComposeFilter::NotInRefset(refset),
                    ComposeFilter::Ecl(format!("<< {ROOT}")),
                ],
            )],
            exclude: vec![],
        };
        assert_eq!(
            codes(&multi, &ExpandOptions::default()),
            vec![ROOT, FINDING]
        );

        // Foreign system in include or exclude returns UnsupportedSystem (spec/11 rule 1).
        let foreign_inc = ValueSetCompose {
            include: vec![ComposeCriterion {
                system: "http://loinc.org".to_string(),
                concepts: vec![],
                filters: vec![],
            }],
            ..Default::default()
        };
        assert!(matches!(
            expand_value_set(&store, &foreign_inc, &ExpandOptions::default()),
            Err(FhirError::UnsupportedSystem(s)) if s == "http://loinc.org"
        ));
        let foreign_exc = ValueSetCompose {
            include: vec![sct(vec![ROOT], vec![])],
            exclude: vec![ComposeCriterion {
                system: "http://loinc.org".to_string(),
                concepts: vec![],
                filters: vec![],
            }],
            ..Default::default()
        };
        assert!(matches!(
            expand_value_set(&store, &foreign_exc, &ExpandOptions::default()),
            Err(FhirError::UnsupportedSystem(s)) if s == "http://loinc.org"
        ));

        // Invalid ECL in a ComposeFilter::Ecl returns InvalidEcl (spec/11 rule 5).
        let bad_ecl = ValueSetCompose {
            include: vec![sct(vec![], vec![ComposeFilter::Ecl("<<<".to_string())])],
            ..Default::default()
        };
        assert!(matches!(
            expand_value_set(&store, &bad_ecl, &ExpandOptions::default()),
            Err(FhirError::InvalidEcl(_))
        ));
    }
    /// ROOT <- FINDING <- DISEASE, and ROOT <- site <- retired (inactive).
    /// `refset` is a loaded concept whose one active member is DISEASE.
    struct Compose {
        store: SnapshotStore,
        site: SctId,
        retired: SctId,
        refset: SctId,
    }

    impl Compose {
        fn new() -> Self {
            use snomed_rf2::refset::{RefsetMemberCore, SimpleRefsetMember};

            let [site, retired, refset] = [8301, 8302, 8303]
                .map(|item| SctId::compose(item, ComponentType::Concept, None).unwrap());
            let mut b = SnapshotStore::builder();
            for id in [ROOT, FINDING, DISEASE, site, refset] {
                b.add_concept(concept(id, true));
            }
            b.add_concept(concept(retired, false));
            b.add_description(fsn(8311, FINDING, "Alpha finding"));
            b.add_description(fsn(8312, DISEASE, "Alpha disease"));
            b.add_description(fsn(8313, site, "Site"));
            b.add_description(fsn(8314, retired, "Retired alpha"));
            b.add_relationship(is_a(1, FINDING, ROOT));
            b.add_relationship(is_a(2, DISEASE, FINDING));
            b.add_relationship(is_a(3, site, ROOT));
            b.add_relationship(is_a(4, retired, site));
            b.add_simple_member(SimpleRefsetMember {
                core: RefsetMemberCore {
                    id: MemberId::from_u128(8321),
                    effective_time: EffectiveTime::new_unchecked(20190731),
                    active: true,
                    module_id: constants::CORE_MODULE,
                    refset_id: refset,
                    referenced_component_id: DISEASE,
                },
            });
            Self {
                store: b.build(),
                site,
                retired,
                refset,
            }
        }

        fn expand(&self, include: Vec<ComposeCriterion>, options: &ExpandOptions) -> Expansion {
            let compose = ValueSetCompose {
                include,
                ..Default::default()
            };
            expand_value_set(&self.store, &compose, options).unwrap()
        }

        fn codes(&self, include: Vec<ComposeCriterion>) -> Vec<SctId> {
            codes_of(&self.expand(include, &ExpandOptions::default()))
        }
    }

    fn codes_of(expansion: &Expansion) -> Vec<SctId> {
        expansion.contains.iter().map(|c| c.code).collect()
    }

    fn sorted(mut ids: Vec<SctId>) -> Vec<SctId> {
        ids.sort_unstable();
        ids
    }

    fn criterion(concepts: Vec<SctId>, filters: Vec<ComposeFilter>) -> ComposeCriterion {
        ComposeCriterion {
            system: SNOMED_CT_SYSTEM.to_string(),
            concepts,
            filters,
        }
    }

    #[test]
    fn compose_includes_are_unioned() {
        let f = Compose::new();
        let include = vec![
            criterion(vec![FINDING], vec![]),
            criterion(vec![f.site], vec![]),
        ];
        assert_eq!(f.codes(include), sorted(vec![FINDING, f.site]));
        let include = vec![
            criterion(vec![], vec![ComposeFilter::IsA(FINDING)]),
            criterion(vec![], vec![ComposeFilter::IsA(f.site)]),
        ];
        assert_eq!(
            f.codes(include),
            sorted(vec![FINDING, DISEASE, f.site, f.retired])
        );
    }

    #[test]
    fn compose_enumerated_concepts_are_intersected_with_filters() {
        let f = Compose::new();
        let include = vec![criterion(
            vec![FINDING, f.site],
            vec![ComposeFilter::IsA(FINDING)],
        )];
        assert_eq!(f.codes(include), vec![FINDING]);
    }

    #[test]
    fn compose_each_filter_selects_its_own_set() {
        let f = Compose::new();
        for (filter, expected) in [
            (ComposeFilter::IsA(FINDING), vec![FINDING, DISEASE]),
            (ComposeFilter::DescendentOf(FINDING), vec![DISEASE]),
            (
                ComposeFilter::IsNotA(FINDING),
                vec![ROOT, f.site, f.retired, f.refset],
            ),
            (ComposeFilter::InRefset(f.refset), vec![DISEASE]),
            (
                ComposeFilter::NotInRefset(f.refset),
                vec![ROOT, FINDING, f.site, f.retired, f.refset],
            ),
            (ComposeFilter::Ecl(format!("<! {FINDING}")), vec![DISEASE]),
        ] {
            let include = vec![criterion(vec![], vec![filter.clone()])];
            assert_eq!(f.codes(include), sorted(expected), "{filter:?}");
        }
    }

    #[test]
    fn compose_expansion_honors_the_callers_options() {
        let f = Compose::new();
        let all = || vec![criterion(vec![], vec![])];
        let every = f.codes(all());
        assert_eq!(every.len(), 6);

        let active = f.expand(
            all(),
            &ExpandOptions {
                active_only: true,
                ..Default::default()
            },
        );
        assert_eq!(
            codes_of(&active),
            sorted(vec![ROOT, FINDING, DISEASE, f.site, f.refset])
        );

        let matching = f.expand(
            all(),
            &ExpandOptions {
                filter: Some("alpha"),
                include_designations: true,
                ..Default::default()
            },
        );
        assert_eq!(
            codes_of(&matching),
            sorted(vec![FINDING, DISEASE, f.retired])
        );
        assert!(matching.contains.iter().all(|c| c.designation.len() == 1));

        let page = f.expand(
            all(),
            &ExpandOptions {
                offset: 1,
                count: Some(2),
                ..Default::default()
            },
        );
        assert_eq!((page.total, page.offset), (6, 1));
        assert_eq!(codes_of(&page), every[1..3]);
    }

    #[test]
    fn compose_refset_filters_reject_a_refset_the_snapshot_does_not_know() {
        // spec/11 rule 11.
        let f = Compose::new();
        let unknown = SctId::compose(8399, ComponentType::Concept, None).unwrap();
        for filter in [
            ComposeFilter::InRefset(unknown),
            ComposeFilter::NotInRefset(unknown),
        ] {
            let naming = criterion(vec![], vec![filter.clone()]);
            for compose in [
                ValueSetCompose {
                    include: vec![naming.clone()],
                    ..Default::default()
                },
                ValueSetCompose {
                    include: vec![criterion(vec![], vec![])],
                    exclude: vec![naming.clone()],
                    ..Default::default()
                },
            ] {
                assert_eq!(
                    expand_value_set(&f.store, &compose, &ExpandOptions::default()),
                    Err(FhirError::UnknownRefset(unknown)),
                    "{filter:?}"
                );
            }
        }
    }

    #[test]
    fn compose_refset_filters_accept_a_loaded_but_empty_refset() {
        use snomed_rf2::refset::{
            RefsetDescriptorRefsetMember, RefsetMemberCore, SimpleRefsetMember,
        };

        // spec/11 rule 11: inactive rows, or an active order-zero descriptor,
        // show that the set exists and is empty.
        let [retired_rows, defined, column_only] = [8401, 8402, 8403]
            .map(|item| SctId::compose(item, ComponentType::Concept, None).unwrap());
        let core = |uuid, refset_id, referenced_component_id, active| RefsetMemberCore {
            id: MemberId::from_u128(uuid),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active,
            module_id: constants::CORE_MODULE,
            refset_id,
            referenced_component_id,
        };
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(FINDING, true));
        b.add_simple_member(SimpleRefsetMember {
            core: core(1, retired_rows, FINDING, false),
        });
        for (uuid, described, attribute_order) in [(2, defined, 0), (3, column_only, 1)] {
            b.add_refset_descriptor_member(RefsetDescriptorRefsetMember {
                core: core(uuid, constants::REFSET_DESCRIPTOR, described, true),
                attribute_description_id: ROOT,
                attribute_type_id: ROOT,
                attribute_order,
            });
        }
        let store = b.build();
        let not_in = |refset| {
            let compose = ValueSetCompose {
                include: vec![criterion(vec![], vec![ComposeFilter::NotInRefset(refset)])],
                ..Default::default()
            };
            expand_value_set(&store, &compose, &ExpandOptions::default()).map(|e| e.total)
        };
        assert_eq!(not_in(retired_rows), Ok(1));
        assert_eq!(not_in(defined), Ok(1));
        assert_eq!(
            not_in(column_only),
            Err(FhirError::UnknownRefset(column_only))
        );
    }

    #[test]
    fn expanding_a_field_selection_that_is_not_a_set_of_concepts_is_an_error() {
        let store = fixture(true);
        let query = "^ [mapTarget] 447562003";
        let url = format!("http://snomed.info/sct?fhir_vs=ecl/{query}");
        let composed = ValueSetCompose {
            include: vec![ComposeCriterion {
                system: SNOMED_CT_SYSTEM.to_string(),
                concepts: Vec::new(),
                filters: vec![ComposeFilter::Ecl(query.to_string())],
            }],
            ..Default::default()
        };
        let options = ExpandOptions::default();
        for result in [
            expand(&store, &url, &options),
            expand_value_set(&store, &composed, &options),
        ] {
            assert!(
                matches!(&result, Err(FhirError::InvalidEcl(message)) if message.contains("concept-valued")),
                "{result:?}"
            );
        }
    }

    #[test]
    fn a_hierarchy_filter_rejects_a_concept_the_snapshot_does_not_have() {
        // spec/11 rule 12: `is-not-a` of an unknown concept, or excluding
        // `is-a` it, would otherwise widen the set without saying so.
        let store = fixture(true);
        let unknown =
            SctId::compose(9999, snomed_core::sctid::ComponentType::Concept, None).unwrap();
        for filter in [
            ComposeFilter::IsA(unknown),
            ComposeFilter::DescendentOf(unknown),
            ComposeFilter::IsNotA(unknown),
        ] {
            for exclude in [false, true] {
                let bad = criterion(Vec::new(), vec![filter.clone()]);
                let mut compose = ValueSetCompose {
                    include: vec![criterion(Vec::new(), vec![ComposeFilter::IsA(ROOT)])],
                    ..Default::default()
                };
                if exclude {
                    compose.exclude.push(bad);
                } else {
                    compose.include.push(bad);
                }
                assert_eq!(
                    expand_value_set(&store, &compose, &ExpandOptions::default()),
                    Err(FhirError::UnknownCode(unknown)),
                    "{filter:?} exclude={exclude}"
                );
            }
        }
    }

    #[test]
    fn ecl_in_an_expansion_resolves_the_callers_scheme_aliases() {
        // spec/11 rule 13.
        let scheme =
            SctId::compose(2001, snomed_core::sctid::ComponentType::Concept, None).unwrap();
        let mut b = SnapshotStore::builder();
        b.add_concept(concept(ROOT, true));
        b.add_alternate_identifier(snomed_core::components::AlternateIdentifier {
            alternate_identifier: "CODE-1".to_owned(),
            effective_time: snomed_core::time::EffectiveTime::new_unchecked(20240131),
            active: true,
            module_id: snomed_core::constants::CORE_MODULE,
            identifier_scheme_id: scheme,
            referenced_component_id: ROOT,
        });
        let store = b.build();
        let mut aliases = SchemeAliasMap::new();
        aliases.insert("LOINC", scheme);
        let options = ExpandOptions {
            scheme_aliases: Some(&aliases),
            ..Default::default()
        };
        let compose = ValueSetCompose {
            include: vec![criterion(
                Vec::new(),
                vec![ComposeFilter::Ecl("LOINC#CODE-1".to_owned())],
            )],
            ..Default::default()
        };
        let url = "http://snomed.info/sct?fhir_vs=ecl/LOINC%23CODE-1";
        for result in [
            expand_value_set(&store, &compose, &options),
            expand(&store, url, &options),
        ] {
            let codes: Vec<SctId> = result.unwrap().contains.iter().map(|c| c.code).collect();
            assert_eq!(codes, [ROOT]);
        }
        let without = expand(&store, url, &ExpandOptions::default());
        assert!(
            matches!(without, Err(FhirError::InvalidEcl(_))),
            "{without:?}"
        );
    }
}

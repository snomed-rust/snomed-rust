//! Random queries: how each is written, and what it means.

use std::collections::BTreeSet;

use snomed_core::components::{Concept, Description};
use snomed_core::concrete_value::ConcreteValue;
use snomed_core::constants;
use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;
use snomed_rf2::refset::RefsetMemberCore;

use super::world::{id, Random, World, DATES, NUMBERS, STRINGS};

type Set = BTreeSet<SctId>;

pub enum Query {
    Concept(SctId),
    Any,
    /// A hierarchy operator, `!!>`, or `!!<`, as written.
    Operator(&'static str, Box<Query>),
    /// `^` and `^R`, with the filters of any `{{ M }}` blocks.
    MemberOf(Box<Query>, Vec<Filter>),
    RefsetContaining(Box<Query>, Vec<Filter>),
    And(Vec<Query>),
    Or(Vec<Query>),
    Minus(Box<Query>, Box<Query>),
    Dotted(Box<Query>, Box<Query>),
    Refined(Box<Query>, Refinement),
    ConceptFilter(Box<Query>, Vec<Filter>),
    DescriptionFilter(Box<Query>, Vec<Filter>),
    History(Box<Query>, History),
}

pub enum History {
    Minimum,
    Moderate,
    Maximum(&'static str),
    Refsets(Box<Query>),
}

pub enum Refinement {
    Attribute {
        cardinality: Cardinality,
        reverse: bool,
        name: Box<Query>,
        negated: bool,
        value: Value,
    },
    Group(Cardinality, Box<Refinement>),
    And(Vec<Refinement>),
    Or(Vec<Refinement>),
}

/// None is the default, `[1..*]`.
type Cardinality = Option<(usize, Option<usize>)>;

pub enum Value {
    Concepts(Box<Query>),
    /// An order (`<=`) and a number, as written and times ten.
    Number(&'static str, (&'static str, i64)),
    Strings(Vec<&'static str>),
}

/// One filter in `{{ }}`. `negated` is `!=`; Time carries its own operator.
pub enum Filter {
    Active(bool, &'static str),
    /// moduleId, definitionStatusId, typeId, or targetComponentId.
    Column(&'static str, bool, Query),
    Time(&'static str, Vec<u32>),
    /// definitionStatus, type, or language, and the words listed.
    Words(&'static str, bool, Vec<&'static str>),
    DescriptionIds(bool, Vec<SctId>),
    Terms(bool, Vec<(&'static str, &'static str)>),
    Dialect(bool, SctId, Vec<&'static str>),
}

const OPERATORS: [&str; 10] = ["<", "<<", "<!", "<<!", ">", ">>", ">!", ">>!", "!!>", "!!<"];
const ORDERS: [&str; 6] = ["=", "!=", "<=", "<", ">=", ">"];

// -- Random queries --------------------------------------------------------

fn several<T>(random: &mut Random, most: usize, mut make: impl FnMut(&mut Random) -> T) -> Vec<T> {
    (0..1 + random.below(most)).map(|_| make(random)).collect()
}

fn cardinality(random: &mut Random) -> Cardinality {
    random.pick(&[
        None,
        None,
        None,
        Some((0, Some(0))),
        Some((0, Some(1))),
        Some((1, Some(1))),
        Some((1, Some(2))),
        Some((0, None)),
        Some((2, None)),
    ])
}

impl Query {
    pub fn random(random: &mut Random, world: &World, depth: usize) -> Self {
        if depth == 0 {
            return if random.one_in(6) {
                Query::Any
            } else {
                Query::Concept(random.pick(&world.ids))
            };
        }
        let sub = |random: &mut Random| Box::new(Query::random(random, world, depth - 1));
        match random.below(16) {
            0 | 1 => *sub(random),
            2..=4 => Query::Operator(random.pick(&OPERATORS), sub(random)),
            5 => Query::MemberOf(
                Self::refsets(random, world, depth),
                member_filters(random, world),
            ),
            6 => Query::RefsetContaining(sub(random), member_filters(random, world)),
            7 => Query::And(vec![*sub(random), *sub(random)]),
            8 => Query::Or(
                several(random, 2, |random| *sub(random))
                    .into_iter()
                    .chain([*sub(random)])
                    .collect(),
            ),
            9 => Query::Minus(sub(random), sub(random)),
            10 => Query::Dotted(sub(random), Box::new(Self::attribute(random, world))),
            11 | 12 => Query::Refined(sub(random), Refinement::random(random, world, 2, true)),
            13 => Query::ConceptFilter(
                sub(random),
                several(random, 2, |random| concept_filter(random, world)),
            ),
            14 => Query::DescriptionFilter(
                sub(random),
                several(random, 2, |random| description_filter(random, world)),
            ),
            _ => {
                let supplement = match random.below(5) {
                    0 => History::Minimum,
                    1 => History::Moderate,
                    2 | 3 => History::Maximum(random.pick(&["", "-MAX", " (*)"])),
                    _ => match Self::refsets(random, world, 1) {
                        // Written `HISTORY (*)`, which is the maximum.
                        refsets if matches!(*refsets, Query::Any) => History::Maximum(" (*)"),
                        refsets => History::Refsets(refsets),
                    },
                };
                Query::History(sub(random), supplement)
            }
        }
    }

    fn refsets(random: &mut Random, world: &World, depth: usize) -> Box<Self> {
        Box::new(match random.below(6) {
            0 => Query::Any,
            1 => Query::random(random, world, depth - 1),
            _ => Query::Concept(random.pick(&world.refsets)),
        })
    }

    fn attribute(random: &mut Random, world: &World) -> Self {
        let name = Query::Concept(random.pick(&world.attributes));
        match random.below(6) {
            0 => Query::Any,
            1 => Query::Operator("<<", Box::new(name)),
            2 => Query::Or(vec![name, Query::Concept(random.pick(&world.attributes))]),
            _ => name,
        }
    }
}

impl Refinement {
    fn random(random: &mut Random, world: &World, depth: usize, groups: bool) -> Self {
        let kind = if depth == 0 { 9 } else { random.below(10) };
        match kind {
            0 | 1 => Refinement::And(
                (0..2)
                    .map(|_| Self::random(random, world, depth - 1, groups))
                    .collect(),
            ),
            2 | 3 => Refinement::Or(
                (0..2)
                    .map(|_| Self::random(random, world, depth - 1, groups))
                    .collect(),
            ),
            4 | 5 if groups => Refinement::Group(
                cardinality(random),
                Box::new(Self::random(random, world, depth - 1, false)),
            ),
            _ => {
                let value = match random.below(6) {
                    0 => Value::Number(random.pick(&ORDERS), random.pick(&NUMBERS)),
                    1 => Value::Strings(several(random, 2, |random| random.pick(&STRINGS))),
                    2 | 3 => Value::Concepts(Box::new(Query::Any)),
                    _ => Value::Concepts(Box::new(Query::random(random, world, 1))),
                };
                Refinement::Attribute {
                    cardinality: cardinality(random),
                    reverse: matches!(value, Value::Concepts(_)) && random.one_in(4),
                    name: Box::new(Query::attribute(random, world)),
                    negated: !matches!(value, Value::Number(..)) && random.one_in(4),
                    value,
                }
            }
        }
    }
}

fn active(random: &mut Random) -> Filter {
    Filter::Active(
        random.one_in(4),
        random.pick(&["true", "false", "1", "0", "*"]),
    )
}

fn time(random: &mut Random) -> Filter {
    Filter::Time(
        random.pick(&ORDERS),
        several(random, 2, |random| random.pick(&DATES)),
    )
}

fn column(random: &mut Random, name: &'static str, values: [SctId; 2]) -> Filter {
    let value = match random.below(4) {
        0 => Query::Any,
        1 => Query::Or(values.map(Query::Concept).into()),
        _ => Query::Concept(random.pick(&values)),
    };
    Filter::Column(name, random.one_in(4), value)
}

fn module(random: &mut Random) -> Filter {
    let modules = [constants::CORE_MODULE, constants::MODEL_COMPONENT_MODULE];
    column(random, "moduleId", modules)
}

fn concept_filter(random: &mut Random, _: &World) -> Filter {
    match random.below(5) {
        0 => active(random),
        1 => time(random),
        2 => module(random),
        3 => {
            let statuses = [constants::PRIMITIVE, constants::DEFINED];
            column(random, "definitionStatusId", statuses)
        }
        _ => Filter::Words(
            "definitionStatus",
            random.one_in(4),
            several(random, 2, |random| random.pick(&["primitive", "defined"])),
        ),
    }
}

fn member_filters(random: &mut Random, world: &World) -> Vec<Filter> {
    (0..random.below(3))
        .map(|_| match random.below(4) {
            0 => active(random),
            1 => time(random),
            2 => module(random),
            _ => Filter::Column(
                "targetComponentId",
                random.one_in(4),
                Query::random(random, world, 1),
            ),
        })
        .collect()
}

fn description_filter(random: &mut Random, world: &World) -> Filter {
    let negated = random.one_in(4);
    match random.below(9) {
        0 => active(random),
        1 => time(random),
        2 => module(random),
        3 => {
            let types = [constants::FULLY_SPECIFIED_NAME, constants::SYNONYM];
            column(random, "typeId", types)
        }
        4 => Filter::Words(
            "type",
            negated,
            several(random, 2, |random| random.pick(&["fsn", "syn", "def"])),
        ),
        5 => Filter::Words(
            "language",
            negated,
            several(random, 2, |random| random.pick(&["en", "FR", "or"])),
        ),
        6 => Filter::DescriptionIds(
            negated,
            several(random, 3, |random| {
                id(
                    1000 + random.below(world.ids.len()),
                    ComponentType::Description,
                )
            }),
        ),
        7 => Filter::Dialect(
            negated,
            random.pick(&[
                constants::US_ENGLISH_LANGUAGE_REFSET,
                constants::GB_ENGLISH_LANGUAGE_REFSET,
            ]),
            random.pick(&[
                vec![],
                vec!["preferred"],
                vec!["accept"],
                vec!["prefer", "acceptable"],
            ]),
        ),
        _ => Filter::Terms(
            negated,
            several(random, 2, |random| {
                random.pick(&[
                    ("", "heart"),
                    ("", "att HEART"),
                    ("match:", "eart"),
                    ("match:", "right-hand"),
                    ("", "é"),
                    ("", " - "),
                    ("wild:", "*attack*"),
                    ("wild:", "HEART*k"),
                    ("wild:", "heart"),
                    ("wild:", "*a*a*a*"),
                    ("wild:", "*"),
                    ("exact:", "Left/right hand"),
                    ("exact:", "left/right hand"),
                ])
            }),
        ),
    }
}

// -- How a query is written ------------------------------------------------

fn listed(items: impl IntoIterator<Item = String>) -> String {
    let items: Vec<String> = items.into_iter().collect();
    match items.as_slice() {
        [one] => one.clone(),
        many => format!("({})", many.join(" ")),
    }
}

fn block(kind: &str, filters: &[Filter]) -> String {
    let filters: Vec<String> = filters.iter().map(Filter::text).collect();
    format!("{{{{ {kind} {} }}}}", filters.join(", "))
}

fn joined(parts: Vec<String>, word: &str) -> String {
    parts.join(&format!(" {word} "))
}

fn bounds(cardinality: Cardinality) -> String {
    match cardinality {
        None => String::new(),
        Some((min, None)) => format!("[{min}..*] "),
        Some((min, Some(max))) => format!("[{min}..{max}] "),
    }
}

fn equals(negated: bool) -> &'static str {
    if negated {
        "!="
    } else {
        "="
    }
}

impl Query {
    pub fn text(&self) -> String {
        match self {
            Query::Concept(id) => format!("{id} |term|"),
            Query::Any => "*".to_owned(),
            Query::Operator(op, inner) => format!("{op} {}", inner.operand()),
            Query::MemberOf(inner, filters) => Self::members("^", inner, filters),
            Query::RefsetContaining(inner, filters) => Self::members("^R", inner, filters),
            Query::And(parts) => joined(parts.iter().map(Self::part).collect(), "AND"),
            Query::Or(parts) => joined(parts.iter().map(Self::part).collect(), "OR"),
            Query::Minus(left, right) => format!("{} MINUS {}", left.part(), right.part()),
            Query::Dotted(focus, attribute) => {
                let focus = match **focus {
                    Query::Dotted(..) => focus.text(),
                    _ => focus.part(),
                };
                format!("{focus} . {}", attribute.part())
            }
            Query::Refined(focus, refinement) => {
                format!("{} : {}", focus.part(), refinement.text())
            }
            Query::ConceptFilter(inner, filters) => {
                format!("{} {}", inner.part(), block("C", filters))
            }
            Query::DescriptionFilter(inner, filters) => {
                format!("{} {}", inner.part(), block("D", filters))
            }
            Query::History(inner, supplement) => {
                let profile = match supplement {
                    History::Minimum => "-MIN".to_owned(),
                    History::Moderate => "-MOD".to_owned(),
                    History::Maximum(spelling) => (*spelling).to_owned(),
                    History::Refsets(refsets) => format!(" ({})", refsets.text()),
                };
                format!("{} {{{{ + HISTORY{profile} }}}}", inner.part())
            }
        }
    }

    /// As a sub-expression: in parentheses when it would not stand alone.
    fn part(&self) -> String {
        match self {
            Query::And(_)
            | Query::Or(_)
            | Query::Minus(..)
            | Query::Dotted(..)
            | Query::Refined(..) => format!("({})", self.text()),
            _ => self.text(),
        }
    }

    /// After an operator. A trailing filter would apply to the operator's
    /// result, not to this, so filtered sets need parentheses too.
    fn operand(&self) -> String {
        match self {
            Query::Concept(_) | Query::Any | Query::MemberOf(..) | Query::RefsetContaining(..) => {
                self.text()
            }
            _ => format!("({})", self.text()),
        }
    }

    /// One filter per block: chained blocks narrow the same rows (rule 18).
    fn members(symbol: &str, inner: &Query, filters: &[Filter]) -> String {
        let operand = match inner {
            Query::Concept(_) | Query::Any => inner.text(),
            _ => format!("({})", inner.text()),
        };
        let blocks: String = filters
            .chunks(1)
            .map(|filters| format!(" {}", block("M", filters)))
            .collect();
        format!("{symbol} {operand}{blocks}")
    }
}

impl Refinement {
    fn text(&self) -> String {
        match self {
            Refinement::Attribute {
                cardinality,
                reverse,
                name,
                negated,
                value,
            } => {
                let comparison = match value {
                    Value::Concepts(query) => format!("{} {}", equals(*negated), query.part()),
                    Value::Number(order, (number, _)) => format!("{order} #{number}"),
                    Value::Strings(strings) => format!(
                        "{} {}",
                        equals(*negated),
                        listed(strings.iter().map(|s| format!("\"{s}\"")))
                    ),
                };
                format!(
                    "{}{}{} {comparison}",
                    bounds(*cardinality),
                    if *reverse { "R " } else { "" },
                    name.part()
                )
            }
            Refinement::Group(cardinality, inner) => {
                format!("{}{{ {} }}", bounds(*cardinality), inner.text())
            }
            Refinement::And(parts) => joined(parts.iter().map(Self::part).collect(), "AND"),
            Refinement::Or(parts) => joined(parts.iter().map(Self::part).collect(), "OR"),
        }
    }

    fn part(&self) -> String {
        match self {
            Refinement::And(_) | Refinement::Or(_) => format!("({})", self.text()),
            _ => self.text(),
        }
    }
}

impl Filter {
    fn text(&self) -> String {
        match self {
            Filter::Active(negated, value) => format!("active {} {value}", equals(*negated)),
            Filter::Column(name, negated, value) => {
                format!("{name} {} {}", equals(*negated), value.part())
            }
            Filter::Time(order, dates) => {
                let dates = dates.iter().map(|date| format!("\"{date}\""));
                format!("effectiveTime {order} {}", listed(dates))
            }
            Filter::Words(name, negated, words) => {
                let words = words.iter().map(|&word| word.to_owned());
                format!("{name} {} {}", equals(*negated), listed(words))
            }
            Filter::DescriptionIds(negated, ids) => {
                let ids = ids.iter().map(ToString::to_string);
                format!("id {} {}", equals(*negated), listed(ids))
            }
            Filter::Terms(negated, terms) => {
                let terms = terms.iter().map(|(kind, text)| format!("{kind}\"{text}\""));
                format!("term {} {}", equals(*negated), listed(terms))
            }
            Filter::Dialect(negated, refset, words) => {
                let accepted = match words.as_slice() {
                    [] => String::new(),
                    words => format!(" ({})", words.join(" ")),
                };
                format!("dialectId {} {refset}{accepted}", equals(*negated))
            }
        }
    }
}

// -- What a query means ----------------------------------------------------

impl World {
    fn concept(&self, id: SctId) -> Option<&Concept> {
        self.concepts.iter().find(|concept| concept.id == id)
    }

    /// spec/07: active, inferred IS-A rows, read up or down.
    fn step(&self, id: SctId, up: bool) -> Set {
        let is_a = self.relationships.iter().filter(|row| {
            row.active
                && row.type_id == constants::IS_A
                && row.characteristic_type_id == constants::INFERRED_RELATIONSHIP
        });
        if up {
            is_a.filter(|row| row.source_id == id)
                .map(|row| row.destination_id)
                .collect()
        } else {
            is_a.filter(|row| row.destination_id == id)
                .map(|row| row.source_id)
                .collect()
        }
    }

    /// Everything above or below `id`, without `id`, on a cycle too.
    fn reach(&self, id: SctId, up: bool) -> Set {
        let mut reached = self.step(id, up);
        loop {
            let further: Set = reached
                .iter()
                .flat_map(|&next| self.step(next, up))
                .collect();
            let before = reached.len();
            reached.extend(further);
            if reached.len() == before {
                reached.remove(&id);
                return reached;
            }
        }
    }

    fn operate(&self, op: &str, set: &Set) -> Set {
        if let "!!>" | "!!<" = op {
            let up = op == "!!>";
            return set
                .iter()
                .copied()
                .filter(|&id| self.reach(id, up).is_disjoint(set))
                .collect();
        }
        let up = op.starts_with('>');
        let mut out = Set::new();
        for &id in set {
            out.extend(if op.ends_with('!') {
                self.step(id, up)
            } else {
                self.reach(id, up)
            });
            let or_self = op.starts_with("<<") || op.starts_with(">>");
            if or_self && self.concept(id).is_some() {
                out.insert(id);
            }
        }
        out
    }

    /// Every member row, with its association target if it has one.
    fn member_rows(&self) -> Vec<(&RefsetMemberCore, Option<SctId>)> {
        let simple = self.simple.iter().map(|row| (&row.core, None));
        let languages = self.languages.iter().map(|row| (&row.core, None));
        let associations = self
            .associations
            .iter()
            .map(|row| (&row.core, Some(row.target_component_id)));
        simple.chain(languages).chain(associations).collect()
    }

    /// The rows `{{ M }}` lets through: active ones, unless it asks.
    fn members(&self, filters: &[Filter]) -> Vec<&RefsetMemberCore> {
        let asks = filters.iter().any(|f| matches!(f, Filter::Active(..)));
        let prepared = prepare(self, filters);
        self.member_rows()
            .into_iter()
            .filter(|(row, target)| {
                (asks || row.active)
                    && prepared.iter().all(|(filter, concepts)| match filter {
                        Filter::Active(negated, value) => {
                            active_matches(row.active, value) != *negated
                        }
                        Filter::Time(order, dates) => {
                            time_matches(row.effective_time, order, dates)
                        }
                        Filter::Column("moduleId", negated, _) => {
                            concepts.contains(&row.module_id) != *negated
                        }
                        Filter::Column("targetComponentId", negated, _) => {
                            target.is_some_and(|target| concepts.contains(&target) != *negated)
                        }
                        _ => unreachable!("not a member filter"),
                    })
            })
            .map(|(row, _)| row)
            .collect()
    }
}

/// Each filter with the concepts its operand means, if it has one.
fn prepare<'a>(world: &World, filters: &'a [Filter]) -> Vec<(&'a Filter, Set)> {
    filters
        .iter()
        .map(|filter| match filter {
            Filter::Column(_, _, query) => (filter, query.answer(world)),
            _ => (filter, Set::new()),
        })
        .collect()
}

fn active_matches(active: bool, value: &str) -> bool {
    match value {
        "true" | "1" => active,
        "false" | "0" => !active,
        _ => true,
    }
}

fn time_matches(time: EffectiveTime, order: &str, dates: &[u32]) -> bool {
    let time = time.as_u32();
    match order {
        "=" => dates.contains(&time),
        "!=" => !dates.contains(&time),
        "<=" => dates.iter().any(|&date| time <= date),
        "<" => dates.iter().any(|&date| time < date),
        ">=" => dates.iter().any(|&date| time >= date),
        _ => dates.iter().any(|&date| time > date),
    }
}

fn words(text: &str) -> Vec<String> {
    text.to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_owned)
        .collect()
}

fn wild(pattern: &[char], term: &[char]) -> bool {
    match (pattern, term) {
        ([], _) => term.is_empty(),
        (['*', rest @ ..], _) => (0..=term.len()).any(|n| wild(rest, &term[n..])),
        ([p, rest @ ..], [t, after @ ..]) => p == t && wild(rest, after),
        _ => false,
    }
}

fn term_matches(term: &str, kind: &str, search: &str) -> bool {
    let characters = |text: &str| text.to_lowercase().chars().collect::<Vec<char>>();
    match kind {
        "wild:" => wild(&characters(search), &characters(term)),
        "exact:" => term == search,
        _ => {
            let (sought, present) = (words(search), words(term));
            !sought.is_empty()
                && sought
                    .iter()
                    .all(|s| present.iter().any(|word| word.starts_with(s)))
        }
    }
}

fn concept_matches(concept: &Concept, filter: &Filter, concepts: &Set) -> bool {
    match filter {
        Filter::Active(negated, value) => active_matches(concept.active, value) != *negated,
        Filter::Time(order, dates) => time_matches(concept.effective_time, order, dates),
        Filter::Column("moduleId", negated, _) => concepts.contains(&concept.module_id) != *negated,
        Filter::Column("definitionStatusId", negated, _) => {
            concepts.contains(&concept.definition_status_id) != *negated
        }
        Filter::Words("definitionStatus", negated, words) => {
            words.iter().any(|&word| {
                concept.definition_status_id
                    == if word == "primitive" {
                        constants::PRIMITIVE
                    } else {
                        constants::DEFINED
                    }
            }) != *negated
        }
        _ => unreachable!("not a concept filter"),
    }
}

fn description_matches(
    world: &World,
    description: &Description,
    filter: &Filter,
    concepts: &Set,
) -> bool {
    match filter {
        Filter::Active(negated, value) => active_matches(description.active, value) != *negated,
        Filter::Time(order, dates) => time_matches(description.effective_time, order, dates),
        Filter::Column("moduleId", negated, _) => {
            concepts.contains(&description.module_id) != *negated
        }
        Filter::Column("typeId", negated, _) => concepts.contains(&description.type_id) != *negated,
        Filter::Words("type", negated, words) => {
            words.iter().any(|&word| {
                description.type_id
                    == match word {
                        "fsn" => constants::FULLY_SPECIFIED_NAME,
                        "syn" => constants::SYNONYM,
                        _ => constants::TEXT_DEFINITION,
                    }
            }) != *negated
        }
        Filter::Words("language", negated, words) => {
            words
                .iter()
                .any(|word| word.eq_ignore_ascii_case(&description.language_code))
                != *negated
        }
        Filter::DescriptionIds(negated, ids) => ids.contains(&description.id) != *negated,
        Filter::Terms(negated, terms) => {
            terms
                .iter()
                .any(|(kind, search)| term_matches(&description.term, kind, search))
                != *negated
        }
        Filter::Dialect(negated, refset, words) => {
            world.languages.iter().any(|row| {
                row.core.active
                    && row.core.refset_id == *refset
                    && row.core.referenced_component_id == description.id
                    && (words.is_empty()
                        || words.iter().any(|word| {
                            row.acceptability_id
                                == if word.starts_with("prefer") {
                                    constants::PREFERRED
                                } else {
                                    constants::ACCEPTABLE
                                }
                        }))
            }) != *negated
        }
        _ => unreachable!("not a description filter"),
    }
}

impl Query {
    pub fn answer(&self, world: &World) -> Set {
        match self {
            Query::Concept(id) => world
                .concept(*id)
                .map(|concept| concept.id)
                .into_iter()
                .collect(),
            Query::Any => world.concepts.iter().map(|concept| concept.id).collect(),
            Query::Operator(op, inner) => world.operate(op, &inner.answer(world)),
            Query::MemberOf(refsets, filters) => {
                let wanted = refsets.keys(world);
                world
                    .members(filters)
                    .into_iter()
                    .filter(|row| {
                        wanted
                            .as_ref()
                            .is_none_or(|ids| ids.contains(&row.refset_id))
                    })
                    .map(|row| row.referenced_component_id)
                    .collect()
            }
            Query::RefsetContaining(components, filters) => {
                let wanted = components.keys(world);
                world
                    .members(filters)
                    .into_iter()
                    .filter(|row| {
                        let component = row.referenced_component_id;
                        component.component_type() == Some(ComponentType::Concept)
                            && wanted.as_ref().is_none_or(|ids| ids.contains(&component))
                    })
                    .map(|row| row.refset_id)
                    .collect()
            }
            Query::And(parts) => parts
                .iter()
                .map(|part| part.answer(world))
                .reduce(|a, b| &a & &b)
                .unwrap(),
            Query::Or(parts) => parts.iter().flat_map(|part| part.answer(world)).collect(),
            Query::Minus(left, right) => &left.answer(world) - &right.answer(world),
            // spec/10 rule 15: the same as `* : R attribute = focus`.
            Query::Dotted(focus, attribute) => {
                let (sources, types) = (focus.answer(world), attribute.answer(world));
                world
                    .relationships
                    .iter()
                    .filter(|row| {
                        row.active
                            && row.characteristic_type_id == constants::INFERRED_RELATIONSHIP
                            && sources.contains(&row.source_id)
                            && types.contains(&row.type_id)
                            && world.concept(row.destination_id).is_some()
                    })
                    .map(|row| row.destination_id)
                    .collect()
            }
            Query::Refined(focus, refinement) => {
                let focus: Vec<(SctId, Option<u32>)> = focus
                    .answer(world)
                    .into_iter()
                    .map(|id| (id, None))
                    .collect();
                let kept = refinement.satisfied(world, &focus);
                focus
                    .iter()
                    .zip(kept)
                    .filter(|(_, kept)| *kept)
                    .map(|((id, _), _)| *id)
                    .collect()
            }
            Query::ConceptFilter(inner, filters) => {
                let prepared = prepare(world, filters);
                inner
                    .answer(world)
                    .into_iter()
                    .filter(|&id| {
                        world.concept(id).is_some_and(|concept| {
                            prepared.iter().all(|(filter, concepts)| {
                                concept_matches(concept, filter, concepts)
                            })
                        })
                    })
                    .collect()
            }
            Query::DescriptionFilter(inner, filters) => {
                let asks = filters.iter().any(|f| matches!(f, Filter::Active(..)));
                let prepared = prepare(world, filters);
                let matching: Set = world
                    .descriptions
                    .iter()
                    .filter(|description| {
                        (asks || description.active)
                            && prepared.iter().all(|(filter, concepts)| {
                                description_matches(world, description, filter, concepts)
                            })
                    })
                    .map(|description| description.concept_id)
                    .collect();
                &inner.answer(world) & &matching
            }
            Query::History(inner, supplement) => {
                let mut set = inner.answer(world);
                let mut refsets = match supplement {
                    History::Minimum => Set::from([constants::SAME_AS_ASSOCIATION_REFSET]),
                    History::Moderate => Set::from([
                        constants::SAME_AS_ASSOCIATION_REFSET,
                        constants::REPLACED_BY_ASSOCIATION_REFSET,
                        constants::WAS_A_ASSOCIATION_REFSET,
                        constants::PARTIALLY_EQUIVALENT_TO_ASSOCIATION_REFSET,
                    ]),
                    History::Maximum(_) => {
                        world.reach(constants::HISTORICAL_ASSOCIATION_REFSET, false)
                    }
                    History::Refsets(refsets) => refsets.answer(world),
                };
                refsets.remove(&constants::MOVED_TO_ASSOCIATION_REFSET);
                let added: Set = world
                    .associations
                    .iter()
                    .filter(|row| {
                        row.core.active
                            && refsets.contains(&row.core.refset_id)
                            && set.contains(&row.target_component_id)
                    })
                    .map(|row| row.core.referenced_component_id)
                    .collect();
                set.extend(added);
                set
            }
        }
    }

    /// The operand of `^` or `^R`. None is every one. An id written alone
    /// is a key, so it needs no concept row (rule 16).
    fn keys(&self, world: &World) -> Option<Set> {
        match self {
            Query::Any => None,
            Query::Concept(id) => Some(Set::from([*id])),
            _ => Some(self.answer(world)),
        }
    }
}

/// The rows of a concept, within a role group or all of them, that match.
type Matcher<'a> = Box<dyn Fn(SctId, Option<u32>) -> Vec<(SctId, u32)> + 'a>;

fn within(cardinality: Cardinality, count: usize) -> bool {
    let (min, max) = cardinality.unwrap_or((1, None));
    count >= min && max.is_none_or(|max| count <= max)
}

impl Refinement {
    /// Whether each candidate, or one role group of it, meets this.
    fn satisfied(&self, world: &World, candidates: &[(SctId, Option<u32>)]) -> Vec<bool> {
        match self {
            Refinement::And(parts) => (parts.iter())
                .map(|part| part.satisfied(world, candidates))
                .reduce(|a, b| a.into_iter().zip(b).map(|(a, b)| a && b).collect())
                .unwrap(),
            Refinement::Or(parts) => (parts.iter())
                .map(|part| part.satisfied(world, candidates))
                .reduce(|a, b| a.into_iter().zip(b).map(|(a, b)| a || b).collect())
                .unwrap(),
            Refinement::Group(cardinality, inner) => candidates
                .iter()
                .map(|&(id, _)| {
                    let groups: Vec<(SctId, Option<u32>)> = role_groups(world, id)
                        .into_iter()
                        .map(|group| (id, Some(group)))
                        .collect();
                    let meeting = inner.satisfied(world, &groups);
                    let met = groups.iter().zip(meeting).filter(|(_, met)| *met);
                    let counted = met.filter(|((_, group), _)| {
                        !counting(*cardinality) || !covered_group(world, id, group.unwrap())
                    });
                    within(*cardinality, counted.count())
                })
                .collect(),
            Refinement::Attribute {
                cardinality,
                reverse,
                name,
                negated,
                value,
            } => {
                let types = name.answer(world);
                let in_group = |group: Option<u32>, of_row: u32| group.is_none_or(|g| g == of_row);
                // Each match as its row id and role group.
                let matches: Matcher = match value {
                    Value::Concepts(query) => {
                        let values = query.answer(world);
                        Box::new(move |id, group| {
                            (world.relationships.iter())
                                .filter(|row| {
                                    let (from, to) = if *reverse {
                                        (row.destination_id, row.source_id)
                                    } else {
                                        (row.source_id, row.destination_id)
                                    };
                                    row.active
                                        && row.characteristic_type_id
                                            == constants::INFERRED_RELATIONSHIP
                                        && from == id
                                        && types.contains(&row.type_id)
                                        && in_group(group, row.relationship_group)
                                        && values.contains(&to) != *negated
                                })
                                .map(|row| (row.id, row.relationship_group))
                                .collect()
                        })
                    }
                    _ => Box::new(move |id, group| {
                        (world.values.iter())
                            .filter(|row| {
                                row.active
                                    && row.characteristic_type_id
                                        == constants::INFERRED_RELATIONSHIP
                                    && row.source_id == id
                                    && types.contains(&row.type_id)
                                    && in_group(group, row.relationship_group)
                                    && value_matches(&row.value, value, *negated)
                            })
                            .map(|row| (row.id, row.relationship_group))
                            .collect()
                    }),
                };
                candidates
                    .iter()
                    .map(|&(id, group)| {
                        let found = matches(id, group);
                        let count = if *reverse && matches!(value, Value::Concepts(_)) {
                            sources(world, &found).len()
                        } else if counting(*cardinality) {
                            let rows = rows_of(world, id);
                            found
                                .iter()
                                .filter(|&&(row, in_group)| {
                                    !repeated(world, &rows, row)
                                        && (group.is_some()
                                            || in_group == 0
                                            || !covered_group(world, id, in_group))
                                })
                                .count()
                        } else {
                            found.len()
                        };
                        within(*cardinality, count)
                    })
                    .collect()
            }
        }
    }
}

/// spec/10 rule 24: `[0..0]`, `[0..*]` and `[1..*]` ask only whether a row
/// exists.
fn counting(cardinality: Cardinality) -> bool {
    let (min, max) = cardinality.unwrap_or((1, None));
    min > 1 || max.is_some_and(|max| max > 0)
}

fn sources(world: &World, rows: &[(SctId, u32)]) -> BTreeSet<SctId> {
    (world.relationships.iter())
        .filter(|row| rows.iter().any(|&(id, _)| id == row.id))
        .map(|row| row.source_id)
        .collect()
}

/// One active inferred attribute: row id, group, type, and value.
struct Stated<'a> {
    id: SctId,
    group: u32,
    kind: SctId,
    value: Result<SctId, &'a ConcreteValue>,
}

fn rows_of(world: &World, id: SctId) -> Vec<Stated<'_>> {
    let inferred = constants::INFERRED_RELATIONSHIP;
    let relationships = (world.relationships.iter())
        .filter(|r| r.active && r.source_id == id && r.characteristic_type_id == inferred)
        .map(|r| Stated {
            id: r.id,
            group: r.relationship_group,
            kind: r.type_id,
            value: Ok(r.destination_id),
        });
    let values = (world.values.iter())
        .filter(|r| r.active && r.source_id == id && r.characteristic_type_id == inferred)
        .map(|r| Stated {
            id: r.id,
            group: r.relationship_group,
            kind: r.type_id,
            value: Err(&r.value),
        });
    relationships.chain(values).collect()
}

fn covers(world: &World, mine: &Stated, theirs: &Stated) -> bool {
    let under = |low: SctId, high: SctId| low == high || world.reach(low, true).contains(&high);
    let number = |text: &str| NUMBERS.iter().find(|(known, _)| *known == text).unwrap().1;
    under(mine.kind, theirs.kind)
        && match (mine.value, theirs.value) {
            (Ok(a), Ok(b)) => under(a, b),
            (Err(ConcreteValue::Number(a)), Err(ConcreteValue::Number(b))) => {
                number(a) == number(b)
            }
            (Err(a), Err(b)) => a == b,
            _ => false,
        }
}

/// Whether another row of the same group says at least as much.
fn repeated(world: &World, rows: &[Stated], id: SctId) -> bool {
    let row = rows.iter().find(|row| row.id == id).unwrap();
    rows.iter().any(|other| {
        other.id != id
            && other.group == row.group
            && covers(world, other, row)
            && (!covers(world, row, other) || other.id < id)
    })
}

/// Whether another role group says everything `group` says.
fn covered_group(world: &World, id: SctId, group: u32) -> bool {
    let rows = rows_of(world, id);
    let within_group = |g: u32| rows.iter().filter(move |row| row.group == g);
    let all_of = |outer: u32, inner: u32| {
        within_group(inner).all(|row| within_group(outer).any(|by| covers(world, by, row)))
    };
    rows.iter().any(|row| {
        let other = row.group;
        other != 0
            && other != group
            && all_of(other, group)
            && (!all_of(group, other) || other < group)
    })
}

/// spec/10 rule 8: not group 0, and rows of either kind count.
fn role_groups(world: &World, id: SctId) -> BTreeSet<u32> {
    let relationships = (world.relationships.iter())
        .filter(|row| {
            row.active
                && row.source_id == id
                && row.characteristic_type_id == constants::INFERRED_RELATIONSHIP
        })
        .map(|row| row.relationship_group);
    let values = (world.values.iter())
        .filter(|row| {
            row.active
                && row.source_id == id
                && row.characteristic_type_id == constants::INFERRED_RELATIONSHIP
        })
        .map(|row| row.relationship_group);
    relationships
        .chain(values)
        .filter(|&group| group != 0)
        .collect()
}

fn value_matches(found: &ConcreteValue, value: &Value, negated: bool) -> bool {
    match (found, value) {
        (ConcreteValue::Number(found), Value::Number(order, (_, wanted))) => {
            let found = NUMBERS.iter().find(|(text, _)| text == found).unwrap().1;
            match *order {
                "=" => found == *wanted,
                "!=" => found != *wanted,
                "<=" => found <= *wanted,
                "<" => found < *wanted,
                ">=" => found >= *wanted,
                _ => found > *wanted,
            }
        }
        (ConcreteValue::String(found), Value::Strings(strings)) => {
            strings.contains(&found.as_str()) != negated
        }
        _ => false,
    }
}

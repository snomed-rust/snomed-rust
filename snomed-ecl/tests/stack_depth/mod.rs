//! spec/10 rule 19: every recursive shape, at the deepest nesting the parser
//! accepts, parses, evaluates, and drops inside a 2 MiB thread (Rust's default
//! for a spawned thread) in an unoptimized build.

use snomed_core::components::Concept;
use snomed_core::constants;
use snomed_core::sctid::SctId;
use snomed_core::time::EffectiveTime;
use snomed_ecl::{evaluate, evaluate_fields, parse, EclError};
use snomed_store::SnapshotStore;

const STACK: usize = 2 * 1024 * 1024;
/// Far more repetitions than the parser accepts.
const MAX_TRIED: usize = 200;
const X: &str = "64572001";

/// `head`, then `open` repeated, then `core`, then `close` repeated.
type Shape = (&'static str, &'static str, &'static str, &'static str);

/// Member filters whose value is an expression, so they nest.
const CONCEPT_FIELDS: [&str; 14] = [
    "moduleId",
    "referencedComponentId",
    "correlationId",
    "mapCategoryId",
    "targetComponentId",
    "valueId",
    "mrcmRuleRefsetId",
    "attributeDescription",
    "attributeType",
    "descriptionFormat",
    "domainId",
    "ruleStrengthId",
    "contentTypeId",
    "typeId",
];

#[rustfmt::skip]
const SHAPES: &[Shape] = &[
    ("", "(", X, ")"),
    ("", "< (", X, ")"),
    ("", "!!> (", X, ")"),
    ("", "!!< (", X, ")"),
    ("", "^ (", X, ")"),
    ("", "^R (", X, ")"),
    ("", "< ^ (", X, ")"),
    ("", "^ [referencedComponentId] (", X, ")"),
    ("", "(* AND ", X, ")"),
    ("", "(* OR ", X, ")"),
    ("", "(* MINUS ", X, ")"),
    ("", "(", X, " AND *)"),
    ("", "* : 116676008 = (", X, ")"),
    ("", "* : 116676008 != (", X, ")"),
    ("", "* : 116676008 = ", X, ""),
    ("", "* : (", X, ") = *"),
    ("", "* : { 116676008 = (", X, ") }"),
    ("", "* : [1..*] { [0..1] 116676008 = ", X, " }"),
    ("* : ", "(", "116676008 = *", ")"),
    ("* : ", "(116676008 = * AND ", "116676008 = *", ")"),
    ("* : { ", "(", "116676008 = *", ")"),
    ("* : { ", "(116676008 = * OR ", "116676008 = *", ")"),
    ("", "(* . ", X, ")"),
    ("", "(", X, " . 116676008)"),
    ("", "", X, " . 116676008"),
    ("", "", X, " {{ C active = true }}"),
    ("", "", X, " {{ D term = \"a\" }}"),
    ("", "", X, " {{ +HISTORY }}"),
    ("", "", "^ 447562003", " {{ M active = true }}"),
    ("", "", "^R 64572001", " {{ M active = true }}"),
    ("", "* {{ C moduleId = (", X, ") }}"),
    ("", "* {{ C moduleId = ", X, " }}"),
    ("", "* {{ C definitionStatusId = (", X, ") }}"),
    ("", "* {{ D moduleId = (", X, ") }}"),
    ("", "* {{ D moduleId = ", X, " }}"),
    ("", "* {{ D typeId = (", X, ") }}"),
    ("", "^ * {{ M moduleId = ", X, " }}"),
    ("", "^R * {{ M moduleId = (", X, ") }}"),
    ("", "^ [referencedComponentId] * {{ M moduleId = (", X, ") }}"),
    ("", "* {{ +HISTORY (", X, ") }}"),
];

fn store() -> SnapshotStore {
    let mut b = SnapshotStore::builder();
    for id in [64572001, 404684003, 116676008] {
        b.add_concept(Concept {
            id: SctId::new_unchecked(id),
            effective_time: EffectiveTime::new_unchecked(20190731),
            active: true,
            module_id: constants::CORE_MODULE,
            definition_status_id: constants::PRIMITIVE,
        });
    }
    b.build()
}

/// Parses deeper and deeper until the parser refuses, evaluating and dropping
/// everything it accepted. Returns the deepest accepted repetition count.
#[expect(clippy::panic, reason = "RCA-EXC-5: integration test helper")]
fn climb(head: &str, open: &str, core: &str, close: &str) -> usize {
    let store = store();
    // A head that opens an attribute group is closed after the nesting.
    let tail = if head.contains('{') { " }" } else { "" };
    let text = |n: usize| format!("{head}{}{core}{}{tail}", open.repeat(n), close.repeat(n));
    let mut accepted = 0;
    for n in 1..=MAX_TRIED {
        match parse(&text(n)) {
            Ok(expr) => {
                let _ = evaluate(&expr, &store);
                let _ = evaluate_fields(&expr, &store);
                accepted = n;
            }
            Err(EclError::MaxNestingDepthExceeded { .. }) => break,
            Err(other) => panic!("{open}{core}{close} at {n}: {other}"),
        }
    }
    // Far past the limit must be refused just as cleanly.
    assert!(matches!(
        parse(&text(5_000)),
        Err(EclError::MaxNestingDepthExceeded { .. })
    ));
    accepted
}

#[expect(clippy::unwrap_used, reason = "RCA-EXC-5: integration test helper")]
fn on_a_2_mib_thread((head, open, core, close): (String, String, String, String)) -> usize {
    let name = format!("{head}{open}..{core}..{close}");
    std::thread::Builder::new()
        .name(name)
        .stack_size(STACK)
        .spawn(move || climb(&head, &open, &core, &close))
        .unwrap()
        .join()
        .unwrap()
}

#[test]
fn every_recursive_shape_fits_a_2_mib_stack_at_the_limit() {
    let member_filters = CONCEPT_FIELDS.map(|field| {
        (
            String::new(),
            format!("^ * {{{{ M {field} = ("),
            X.to_string(),
            ") }}".to_string(),
        )
    });
    let fixed = SHAPES
        .iter()
        .map(|&(head, open, core, close)| (head.into(), open.into(), core.into(), close.into()));
    for shape in fixed.chain(member_filters) {
        let label = format!("{shape:?}");
        // No level costs more than four of the 100.
        assert!(on_a_2_mib_thread(shape) >= 24, "{label}");
    }
}

/// The documented limit itself is unchanged: 99 parentheses, not 100.
#[test]
fn one_hundred_levels_are_still_accepted() {
    let shape = ("".into(), "(".into(), X.into(), ")".into());
    assert_eq!(on_a_2_mib_thread(shape), 99);
}

//! Fuzzes the ECL lexer and parser (`spec/10-ecl.md`).
//!
//! The normative property here is the one CLAUDE.md calls out: unsupported
//! or malformed syntax MUST come back as a typed error naming what is
//! missing — never a panic, and never a silent misparse. Generated
//! queries also cover language codes, concept-reference sets, and the
//! string-shaped UUID member field documented by spec/10 rule 18.
#![no_main]
#![forbid(unsafe_code)]
// Per spec/rust-no-unsafe/index.md.

use std::sync::Once;

use libfuzzer_sys::fuzz_target;
use snomed_core::{ComponentType, SctId};
use snomed_ecl::{parse, parse_with_aliases, EclError, ExpressionConstraint, SchemeAliasMap};

static STATIC_CHECKS: Once = Once::new();

fuzz_target!(|data: &str| {
    STATIC_CHECKS.call_once(|| {
        for op in ["AND", "OR", "MINUS"] {
            assert!(parse(&format!("* {op}(*)")).is_err());
            assert!(parse(&format!("* {op}/*ok*/(*)")).is_ok());
        }
        assert!(parse("*,(*)").is_ok());
        for alias_query in [
            "* {{ D dialect = en-us }}",
            "* {{ D dialect = (en-us (preferred) en-gb) (preferred acceptable) }}",
            "* {{ D dialect = fr-ca }}",
        ] {
            assert!(parse(alias_query).is_ok(), "{alias_query}");
        }
        assert!(matches!(
            parse("* {{ D dialect = en-unknown }}"),
            Err(EclError::UnknownDialectAlias { .. })
        ));
        // Every fixed history profile is implemented; Boolean concrete values
        // remain a named unavailable capability (spec/10 rules 9 and 21).
        for query in [
            "404684003 {{+HISTORY}}",
            "404684003 {{+HISTORY-MIN}}",
            "404684003 {{+HISTORY-MOD}}",
            "404684003 {{+HISTORY-MAX}}",
            "404684003 {{+HISTORY (*)}}",
            "404684003 {{+HISTORY (900000000000527005)}}",
        ] {
            assert!(matches!(
                parse(query),
                Ok(ExpressionConstraint::History { .. })
            ));
        }
        for query in [
            "404684003 : 116676008 = true",
            "404684003 : 116676008 != false",
        ] {
            assert!(matches!(
                parse(query),
                Err(EclError::NotYetImplemented { .. })
            ));
        }
        // Top and bottom are real ECL 2.2 constraint operators (spec/10 rule 20).
        for query in [
            "!!> 404684003",
            "!!< (138875005 OR 64572001)",
            "!!> ^ 447562003 {{ M active = true }}",
        ] {
            assert!(matches!(
                parse(query),
                Ok(ExpressionConstraint::Top(_) | ExpressionConstraint::Bottom(_))
            ));
        }
        // Only activeValue permits digits, not booleanValue (spec/10 rule 11).
        for (digit, word) in [("0", "false"), ("1", "true")] {
            for op in ["=", "!="] {
                for prefix in ["* {{ C", "* {{ D", "^ * {{ M", "^R * {{ M"] {
                    let query = |value: &str| format!("{prefix} active {op} {value} }}}}");
                    assert_eq!(parse(&query(digit)).unwrap(), parse(&query(word)).unwrap());
                }
                assert!(parse(&format!("^ * {{{{ M grouped {op} {digit} }}}}")).is_err());
            }
        }
        // Successive quoted values, dialects, and acceptability concept
        // references require mws (whitespace or comment); acceptability sets
        // may not mix tokens and concept references.
        for bad in [
            r#"* : 363698007 = ("a""b")"#,
            r#"* {{ C effectiveTime = ("""20190731") }}"#,
            "* {{ D term = (\"a\"\"b\") }}",
            "^ 447562003 {{ M mapTarget = (\"a\"\"b\") }}",
            "* {{ D dialectId = (900000000000509007|US|900000000000508004) }}",
            "* {{ D dialectId = (900000000000509007(preferred)900000000000508004) }}",
            "* {{ D dialect = (en-us(preferred)en-gb) }}",
            "* {{ D dialectId = 900000000000509007 (900000000000548007|Pref|900000000000549004) }}",
            "* {{ D dialectId = 900000000000509007 (preferred 900000000000549004) }}",
            "* {{ D dialectId = 900000000000509007 (900000000000548007 acceptable) }}",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        for good in [
            r#"* : 363698007 = ("a"/*or*/"b")"#,
            r#"* {{ C effectiveTime = (""/*or*/"20190731") }}"#,
            "* {{ D term = (\"a\" \"b\") }}",
            "* {{ D term = (\"a\"/*c*/\"b\") }}",
            "^ 447562003 {{ M mapTarget = (\"a\" \"b\") }}",
            "^ 447562003 {{ M mapTarget = (\"a\"/*c*/\"b\") }}",
            "* {{ D dialectId = (900000000000509007|US|/*c*/900000000000508004) }}",
            "* {{ D dialectId = (900000000000509007(preferred)/*c*/900000000000508004) }}",
            "* {{ D dialect = (en-us(preferred)/*c*/en-gb) }}",
            "* {{ D dialectId = 900000000000509007 (900000000000548007|Pref|/*c*/900000000000549004) }}",
            "^ [targetComponentId, mapTarget] 447562003 {{ M active = true }}",
            "^ [*] 447562003",
        ] {
            assert!(parse(good).is_ok(), "{good}");
        }
        // Alternate identifiers require a caller-supplied alias map; unknown
        // aliases return a typed error (spec/10).
        assert!(matches!(
            parse("EXT#DIS-1"),
            Err(EclError::UnknownAlternateIdentifierScheme { .. })
        ));
        let mut aliases = SchemeAliasMap::new();
        aliases.insert("EXT", SctId::new_unchecked(900000000000002006));
        assert!(parse_with_aliases("<< ext#DIS-1 |Disease|", &aliases).is_ok());
        assert!(parse_with_aliases("^ EXT#REF-1", &aliases).is_ok());
    });

    if data.len() <= 18 && data.bytes().all(|b| b.is_ascii_digit()) {
        let valid = SctId::parse(data)
            .is_ok_and(|id| id.component_type() == Some(ComponentType::Description));
        assert_eq!(parse(&format!("* {{{{ D id = {data} }}}}")).is_ok(), valid);
        assert_eq!(
            parse(&format!("* {{{{ C active = {data} }}}}")).is_ok(),
            matches!(data, "0" | "1")
        );
    }
    // Check the language-code production independently of whether the
    // same input is a complete expression (spec/10). Bound the generated
    // query and keep delimiters out of the candidate token.
    if data.len() <= 8 && data.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-') {
        let query = format!("* {{{{ D language = {data} }}}}");
        let valid = data.len() == 2 && data.bytes().all(|b| b.is_ascii_alphabetic());
        assert_eq!(parse(&query).is_ok(), valid, "{query}");
    }
    if !data.is_empty() && data.len() <= 16 && data.bytes().all(|b| b.is_ascii_alphabetic()) {
        let references = format!("404684003 |{data}|/*separator*/64572001");
        let disjunction = format!("404684003 |{data}| OR 64572001");
        let query = |operand: &str| format!("* {{{{ C moduleId = ({operand}) }}}}");
        assert_eq!(
            parse(&query(&references)).unwrap(),
            parse(&query(&disjunction)).unwrap()
        );
    }
    // A UUID-valued RF2 member field uses ECL's string comparison form
    // (spec/10 rule 18). Any delimiter-safe search text is syntactically
    // valid; UUID validity affects matching, not parsing.
    if data.len() <= 36 && data.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-') {
        let query = format!("^ 1292992004 {{{{ M referencedMemberId = exact:\"{data}\" }}}}");
        assert!(parse(&query).is_ok(), "{query}");
    }
    // The official dialectIdSet permits per-entry and trailing shared
    // acceptability sets (spec/10). Vary both operators and token forms.
    if data.len() <= 8 {
        let operator = if data.len().is_multiple_of(2) {
            "="
        } else {
            "!="
        };
        let token = if data.len().is_multiple_of(3) {
            "preferred"
        } else {
            "acceptable"
        };
        let query = format!(
            "* {{{{ D dialectId {operator} (900000000000509007 ({token}) 900000000000508004) (preferred acceptable) }}}}"
        );
        assert!(parse(&query).is_ok(), "{query}");
    }
    let Ok(expr) = parse(data) else { return };
    // Parsing is deterministic: the same text yields the same tree.
    let again = parse(data).expect("parse is deterministic");
    assert_eq!(expr, again);
});

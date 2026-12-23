//! Tokenizer for OWL 2 functional syntax, per `spec/12-owl.md`.
//!
//! Unlike `snomed-ecl`'s lexer, this one tokenizes the whole input
//! eagerly rather than pulling tokens on demand. ECL's pull-based design
//! exists because a context-sensitive construct later in the string
//! (e.g. a refinement's `=`) could otherwise mask a more specific
//! "not yet implemented" error behind a generic lex failure. OWL
//! functional syntax doesn't have that problem: it's a fully bracketed,
//! keyword-then-parens grammar. The one thing eagerness could mask, an
//! unknown keyword ahead of text this lexer rejects, is handled by keeping the
//! tokens before the error for the parser to read. Don't "fix" this to match
//! ECL's style without a further reason.

use snomed_core::sctid::SctId;

use crate::error::OwlError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TokenKind {
    LParen,
    RParen,
    /// A bare keyword, e.g. `SubClassOf`, `ObjectIntersectionOf`.
    Ident(String),
    /// `:404684003` — a concept reference (SNOMED CT's default-prefix
    /// abbreviation for `http://snomed.info/id/404684003`).
    ConceptRef(SctId),
    /// `xsd:integer` — a prefixed name, used only for literal datatypes.
    PrefixedName(String),
    /// A quoted string literal's content, unescaped as-is (no backslash
    /// escape processing — SNOMED CT's concrete values in practice are
    /// plain numbers/simple strings, so this is a deliberate
    /// simplification, not a silent correctness gap for real data).
    Str(String),
    /// `^^`, separating a literal's value from its datatype.
    Caret2,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Token {
    pub kind: TokenKind,
    pub pos: usize,
}

/// Returns every token before the first lexical error, and that error.
pub(crate) fn tokenize(input: &str) -> (Vec<Token>, Option<OwlError>) {
    let mut tokens = Vec::new();
    let error = tokenize_into(input, &mut tokens).err();
    (tokens, error)
}

fn tokenize_into(input: &str, tokens: &mut Vec<Token>) -> Result<(), OwlError> {
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: cursor i < chars.len() <= isize::MAX, so i + 1 and i + 2 cannot overflow"
    )]
    while let Some(&ch) = chars.get(i) {
        match ch {
            c if c.is_whitespace() => i += 1,
            '(' => {
                tokens.push(Token {
                    kind: TokenKind::LParen,
                    pos: i,
                });
                i += 1;
            }
            ')' => {
                tokens.push(Token {
                    kind: TokenKind::RParen,
                    pos: i,
                });
                i += 1;
            }
            ':' => {
                let start = i;
                i += 1;
                let digits = take_run(&chars, &mut i, |c| c.is_ascii_digit());
                if digits.is_empty() {
                    return Err(OwlError::UnexpectedChar {
                        pos: start,
                        ch: ':',
                    });
                }
                let id = SctId::parse(&digits)
                    .map_err(|source| OwlError::InvalidSctId { pos: start, source })?;
                tokens.push(Token {
                    kind: TokenKind::ConceptRef(id),
                    pos: start,
                });
            }
            '"' => {
                let start = i;
                i += 1;
                let text = take_run(&chars, &mut i, |c| c != '"');
                if chars.get(i).is_none() {
                    return Err(OwlError::UnterminatedString { pos: start });
                }
                i += 1; // closing quote
                tokens.push(Token {
                    kind: TokenKind::Str(text),
                    pos: start,
                });
            }
            '^' if chars.get(i + 1) == Some(&'^') => {
                tokens.push(Token {
                    kind: TokenKind::Caret2,
                    pos: i,
                });
                i += 2;
            }
            c if c.is_ascii_alphabetic() => {
                let start = i;
                let word = take_run(&chars, &mut i, is_word);
                if chars.get(i) == Some(&':')
                    && chars.get(i + 1).is_some_and(|c| c.is_ascii_alphabetic())
                {
                    i += 1; // ':'
                    let local = take_run(&chars, &mut i, is_word);
                    tokens.push(Token {
                        kind: TokenKind::PrefixedName(format!("{word}:{local}")),
                        pos: start,
                    });
                } else {
                    tokens.push(Token {
                        kind: TokenKind::Ident(word),
                        pos: start,
                    });
                }
            }
            other => return Err(OwlError::UnexpectedChar { pos: i, ch: other }),
        }
    }
    Ok(())
}

/// Whether `c` belongs in an identifier word: a letter, digit, or underscore.
fn is_word(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The run of characters from the cursor that `keep` accepts, leaving the
/// cursor on the first one after it.
fn take_run(chars: &[char], cursor: &mut usize, keep: impl Fn(char) -> bool) -> String {
    let mut run = String::new();
    while let Some(&c) = chars.get(*cursor).filter(|&&c| keep(c)) {
        run.push(c);
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: *cursor < chars.len() <= isize::MAX"
        )]
        {
            *cursor += 1;
        }
    }
    run
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    fn lex(input: &str) -> Result<Vec<Token>, OwlError> {
        match tokenize(input) {
            (tokens, None) => Ok(tokens),
            (_, Some(error)) => Err(error),
        }
    }

    fn kinds(input: &str) -> Vec<TokenKind> {
        lex(input).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn tokenizes_a_simple_subclassof() {
        assert_eq!(
            kinds("SubClassOf(:404684003 :138875005)"),
            vec![
                TokenKind::Ident("SubClassOf".to_string()),
                TokenKind::LParen,
                TokenKind::ConceptRef(SctId::parse("404684003").unwrap()),
                TokenKind::ConceptRef(SctId::parse("138875005").unwrap()),
                TokenKind::RParen,
            ]
        );
    }

    #[test]
    fn tokenizes_a_typed_literal() {
        assert_eq!(
            kinds("\"2.5\"^^xsd:decimal"),
            vec![
                TokenKind::Str("2.5".to_string()),
                TokenKind::Caret2,
                TokenKind::PrefixedName("xsd:decimal".to_string()),
            ]
        );
    }

    #[test]
    fn a_colon_joins_a_prefixed_name_only_before_a_letter() {
        assert_eq!(
            kinds("SubClassOf:404684003"),
            vec![
                TokenKind::Ident("SubClassOf".to_string()),
                TokenKind::ConceptRef(SctId::parse("404684003").unwrap()),
            ]
        );
    }

    #[test]
    fn rejects_a_single_caret() {
        for (input, pos) in [("^", 0), ("\"1\"^xsd:integer", 3)] {
            assert_eq!(
                lex(input),
                Err(OwlError::UnexpectedChar { pos, ch: '^' }),
                "{input}"
            );
        }
    }

    #[test]
    fn whitespace_between_tokens_is_insignificant() {
        assert_eq!(
            kinds("SubClassOf( :404684003\t\n:138875005 )"),
            kinds("SubClassOf(:404684003 :138875005)")
        );
    }

    #[test]
    fn rejects_a_bare_colon_with_no_digits() {
        let err = lex(":abc").unwrap_err();
        assert!(
            matches!(err, OwlError::UnexpectedChar { ch: ':', .. }),
            "{err:?}"
        );
    }

    #[test]
    fn rejects_an_unterminated_string() {
        let err = lex("\"unterminated").unwrap_err();
        assert!(
            matches!(err, OwlError::UnterminatedString { pos: 0 }),
            "{err:?}"
        );
    }

    #[test]
    fn rejects_an_invalid_sctid_check_digit() {
        let err = lex(":1").unwrap_err();
        assert!(matches!(err, OwlError::InvalidSctId { .. }), "{err:?}");
    }

    #[test]
    fn rejects_an_unrecognized_character() {
        let err = lex("SubClassOf(#404684003)").unwrap_err();
        assert!(
            matches!(err, OwlError::UnexpectedChar { ch: '#', .. }),
            "{err:?}"
        );
    }
}

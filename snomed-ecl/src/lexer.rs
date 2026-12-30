//! Tokenizer for the ECL subset in `spec/10-ecl.md`.
//!
//! [`Lexer`] pulls one token at a time rather than tokenizing the whole
//! input upfront. This matters for error quality: the parser stops asking
//! for tokens as soon as it hits unsupported syntax (e.g. `^ [` starting
//! a member field selection, which this version doesn't parse further), so it
//! never lexes — and never chokes on — the unsupported content past that
//! point.

use crate::error::EclError;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Lt,
    LtLt,
    LtBang,
    LtLtBang,
    Gt,
    GtGt,
    GtBang,
    GtGtBang,
    Caret,
    Star,
    LParen,
    RParen,
    And,
    Or,
    Minus,
    /// `:` — starts a refinement.
    Colon,
    /// `{{` — a filter constraint: `{{ C ... }}` concept filters,
    /// `{{ D ... }}` description filters, and `{{ M ... }}` member
    /// filters (directly after `^`) are all implemented (spec/10).
    LBrace2,
    /// `{` alone — starts an attribute group.
    LBrace,
    /// `}` — ends an attribute group.
    RBrace,
    /// `[` — starts a cardinality.
    LBracket,
    /// `]` — ends a cardinality.
    RBracket,
    /// `..` — separates a cardinality's min and max.
    DotDot,
    /// `.` alone — a `dottedExpressionAttribute` separator (spec/10
    /// rule 15). Distinct from [`Self::DotDot`], the cardinality range.
    Dot,
    /// `!!>` — `top` of the constrained set.
    Top,
    /// `!!<` — `bottom` of the constrained set.
    Bottom,
    /// `R` — the reverse-attribute flag.
    ReverseFlag,
    /// `=` — attribute-value comparison.
    Eq,
    /// `!=` — negated attribute-value comparison.
    NotEq,
    /// `<=` — numeric concrete-value comparison (never a hierarchy
    /// prefix — the official grammar's `constraintOperator` has no
    /// `<=`, only `numericComparisonOperator` does).
    LtEq,
    /// `>=` — numeric concrete-value comparison.
    GtEq,
    /// `#` — marks a numeric concrete value (`#10`, `#-2.5`).
    Hash,
    /// `-` — a numeric concrete value's optional leading sign.
    Dash,
    /// `+` — a numeric concrete value's optional leading sign.
    Plus,
    Digits(String),
    /// The text between a pair of `|`, exclusive.
    Term(String),
    /// The text between a pair of `"`, exclusive, with `\"`/`\\`
    /// unescaped — a `concreteString` (spec/10).
    QuotedString(String),
    /// `C`/`c` immediately after `{{` — a concept filter constraint.
    ConceptFilterMarker,
    /// `D`/`d` immediately after `{{` — a description filter constraint.
    /// Also the default when no marker is written, per the grammar.
    DescriptionFilterMarker,
    /// `M`/`m` immediately after `{{` — a member filter constraint,
    /// implemented directly after `^` (spec/10 rule 18).
    MemberFilterMarker,
    /// `active` — a concept/description/member filter's `activeFilter`.
    ActiveKeyword,
    /// `true` — an `activeValue`/`booleanValue`.
    True,
    /// `false` — an `activeValue`/`booleanValue`.
    False,
    /// `definitionStatus` — a concept filter's `definitionStatusTokenFilter`.
    DefinitionStatusKeyword,
    /// `definitionStatusId` — a concept filter's `definitionStatusIdFilter`,
    /// which takes a concept expression rather than a keyword token.
    DefinitionStatusIdKeyword,
    /// `primitive` — a `definitionStatusToken`.
    PrimitiveToken,
    /// `defined` — a `definitionStatusToken`.
    DefinedToken,
    /// `moduleId` — a concept/description/member filter's `moduleFilter`.
    ModuleIdKeyword,
    /// `effectiveTime` — a concept/description/member filter's
    /// `effectiveTimeFilter`.
    EffectiveTimeKeyword,
    /// `term` — a description filter's `termFilter`.
    TermKeyword,
    /// `type` — a description filter's `typeTokenFilter`.
    TypeKeyword,
    /// `language` — a description filter's `languageFilter`.
    LanguageKeyword,
    /// `dialectId` — a description filter's `dialectIdFilter`.
    DialectIdKeyword,
    /// `dialect` — a description filter's `dialectAliasFilter`.
    DialectKeyword,
    /// `preferred` / `prefer` — an `acceptabilityToken`.
    PreferredToken,
    /// `acceptable` / `accept` — an `acceptabilityToken`.
    AcceptableToken,
    /// `typeId` — a description filter's `typeIdFilter`, which takes a
    /// concept expression rather than an `fsn`/`syn`/`def` token.
    TypeIdKeyword,
    /// An alphanumeric run this grammar has no keyword for. Only some
    /// positions accept one (a `languageFilter`'s code); everywhere else
    /// the parser rejects it as an unknown keyword.
    Word(String),
    /// An alternate identifier `schemeAlias#code` (spec/10).
    AltIdentifier {
        scheme_alias: String,
        code: String,
    },
    /// `fsn` — a `typeToken` (fully specified name).
    FsnToken,
    /// `syn` — a `typeToken` (synonym).
    SynToken,
    /// `def` — a `typeToken` (text definition).
    DefToken,
    Eof,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    /// 0-based character index of the token's first character.
    pub pos: usize,
}

/// Human-readable description of a token kind, for error messages.
pub fn describe(kind: &TokenKind) -> String {
    match kind {
        TokenKind::Lt => "`<`".to_string(),
        TokenKind::LtLt => "`<<`".to_string(),
        TokenKind::LtBang => "`<!`".to_string(),
        TokenKind::LtLtBang => "`<<!`".to_string(),
        TokenKind::Gt => "`>`".to_string(),
        TokenKind::GtGt => "`>>`".to_string(),
        TokenKind::GtBang => "`>!`".to_string(),
        TokenKind::GtGtBang => "`>>!`".to_string(),
        TokenKind::Caret => "`^`".to_string(),
        TokenKind::Star => "`*`".to_string(),
        TokenKind::LParen => "`(`".to_string(),
        TokenKind::RParen => "`)`".to_string(),
        TokenKind::And => "AND".to_string(),
        TokenKind::Or => "OR".to_string(),
        TokenKind::Minus => "MINUS".to_string(),
        TokenKind::Colon => "`:`".to_string(),
        TokenKind::LBrace2 => "`{{`".to_string(),
        TokenKind::LBrace => "`{`".to_string(),
        TokenKind::RBrace => "`}`".to_string(),
        TokenKind::LBracket => "`[`".to_string(),
        TokenKind::RBracket => "`]`".to_string(),
        TokenKind::DotDot => "`..`".to_string(),
        TokenKind::Dot => "`.`".to_string(),
        TokenKind::Top => "`!!>`".to_string(),
        TokenKind::Bottom => "`!!<`".to_string(),
        TokenKind::ReverseFlag => "`R`".to_string(),
        TokenKind::Eq => "`=`".to_string(),
        TokenKind::NotEq => "`!=`".to_string(),
        TokenKind::LtEq => "`<=`".to_string(),
        TokenKind::GtEq => "`>=`".to_string(),
        TokenKind::Hash => "`#`".to_string(),
        TokenKind::Dash => "`-`".to_string(),
        TokenKind::Plus => "`+`".to_string(),
        TokenKind::Digits(d) => format!("`{d}`"),
        TokenKind::Term(t) => format!("`|{t}|`"),
        TokenKind::QuotedString(s) => format!("`\"{s}\"`"),
        TokenKind::ConceptFilterMarker => "`C`".to_string(),
        TokenKind::DescriptionFilterMarker => "`D`".to_string(),
        TokenKind::MemberFilterMarker => "`M`".to_string(),
        TokenKind::ActiveKeyword => "`active`".to_string(),
        TokenKind::True => "`true`".to_string(),
        TokenKind::False => "`false`".to_string(),
        TokenKind::DefinitionStatusKeyword => "`definitionStatus`".to_string(),
        TokenKind::DefinitionStatusIdKeyword => "`definitionStatusId`".to_string(),
        TokenKind::PrimitiveToken => "`primitive`".to_string(),
        TokenKind::DefinedToken => "`defined`".to_string(),
        TokenKind::ModuleIdKeyword => "`moduleId`".to_string(),
        TokenKind::EffectiveTimeKeyword => "`effectiveTime`".to_string(),
        TokenKind::TermKeyword => "`term`".to_string(),
        TokenKind::TypeKeyword => "`type`".to_string(),
        TokenKind::TypeIdKeyword => "`typeId`".to_string(),
        TokenKind::LanguageKeyword => "`language`".to_string(),
        TokenKind::DialectIdKeyword => "`dialectId`".to_string(),
        TokenKind::DialectKeyword => "`dialect`".to_string(),
        TokenKind::PreferredToken => "`preferred`".to_string(),
        TokenKind::AcceptableToken => "`acceptable`".to_string(),
        TokenKind::Word(w) => format!("`{w}`"),
        TokenKind::AltIdentifier { scheme_alias, code } => format!("`{scheme_alias}#{code}`"),
        TokenKind::FsnToken => "`fsn`".to_string(),
        TokenKind::SynToken => "`syn`".to_string(),
        TokenKind::DefToken => "`def`".to_string(),
        TokenKind::Eof => "end of input".to_string(),
    }
}

/// Pull-based tokenizer: call [`Lexer::next_token`] to advance one token at
/// a time. Calling it again after [`TokenKind::Eof`] keeps returning `Eof`.
pub struct Lexer {
    chars: Vec<char>,
    pos: usize,
}

impl Lexer {
    pub fn new(input: &str) -> Self {
        Lexer {
            chars: input.chars().collect(),
            pos: 0,
        }
    }

    /// Probe after an opening parenthesis. A second bare id selects the
    /// reference-set production. On success, return the first token and
    /// leave the cursor immediately after it; otherwise restore the cursor.
    pub(crate) fn take_concept_reference_set_start(&mut self) -> Result<Option<Token>, EclError> {
        let saved = self.pos;
        let probe = (|| {
            let first = self.next_token()?;
            if !matches!(first.kind, TokenKind::Digits(_)) {
                return Ok(None);
            }
            let after_first = self.pos;
            let mut next = self.next_token()?;
            if matches!(next.kind, TokenKind::Term(_)) {
                next = self.next_token()?;
            }
            Ok::<_, EclError>(
                matches!(next.kind, TokenKind::Digits(_)).then_some((first, after_first)),
            )
        })();
        match probe {
            Ok(Some((first, after_first))) => {
                self.pos = after_first;
                Ok(Some(first))
            }
            Ok(None) => {
                self.pos = saved;
                Ok(None)
            }
            Err(error) => {
                self.pos = saved;
                Err(error)
            }
        }
    }

    /// Probe after an opening parenthesis in a refinement, where it may hold
    /// a refinement or an attribute name: `(a = x OR b = y)` or
    /// `(a OR b) = x`. Only a name is followed by a comparison or a filter.
    /// The cursor does not move.
    pub(crate) fn parenthesis_holds_a_name(&mut self) -> bool {
        let saved = self.pos;
        let after = self.token_after_the_closing_parenthesis();
        self.pos = saved;
        matches!(
            after,
            Some(
                TokenKind::Eq
                    | TokenKind::NotEq
                    | TokenKind::Lt
                    | TokenKind::LtEq
                    | TokenKind::Gt
                    | TokenKind::GtEq
                    | TokenKind::LBrace2
            )
        )
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: at most one per character read, and zero ends the loop"
    )]
    fn token_after_the_closing_parenthesis(&mut self) -> Option<TokenKind> {
        let mut open = 1_usize;
        while open > 0 {
            match self.next_token().ok()?.kind {
                TokenKind::LParen => open += 1,
                TokenKind::RParen => open -= 1,
                TokenKind::Eof => return None,
                _ => {}
            }
        }
        Some(self.next_token().ok()?.kind)
    }

    /// The source text, escapes intact, between the quotes of the string
    /// token starting at `pos`. The token has already lexed, so it closes.
    pub(crate) fn raw_string_body(&self, pos: usize) -> String {
        let mut body = String::new();
        let mut escaped = false;
        for &c in self.chars.iter().skip(pos).skip(1) {
            if c == '"' && !escaped {
                break;
            }
            escaped = c == '\\' && !escaped;
            body.push(c);
        }
        body
    }

    /// A comma shares the AND token but requires no following separator.
    pub(crate) fn is_comma(&self, pos: usize) -> bool {
        self.chars.get(pos) == Some(&',')
    }

    /// A separator is whitespace or a comment skipped by `next_token`.
    pub(crate) fn has_separator_before(&self, pos: usize) -> bool {
        let mut before = self.chars.iter().take(pos).rev();
        match before.next() {
            Some(' ' | '\t' | '\r' | '\n') => true,
            Some('/') => before.next() == Some(&'*'),
            _ => false,
        }
    }

    #[expect(
        clippy::arithmetic_side_effects,
        reason = "RCA-EXC-2: cursor self.pos < self.chars.len() <= isize::MAX"
    )]
    pub fn next_token(&mut self) -> Result<Token, EclError> {
        let c = loop {
            match self.chars.get(self.pos) {
                None => {
                    return Ok(Token {
                        kind: TokenKind::Eof,
                        pos: self.chars.len(),
                    })
                }
                Some(' ' | '\t' | '\r' | '\n') => self.pos += 1,
                Some('/') if self.chars.get(self.pos + 1) == Some(&'*') => {
                    let start = self.pos;
                    self.pos += 2;
                    loop {
                        match (self.chars.get(self.pos), self.chars.get(self.pos + 1)) {
                            (_, None) => return Err(EclError::UnterminatedComment { pos: start }),
                            (Some('*'), Some('/')) => {
                                self.pos += 2;
                                break;
                            }
                            _ => self.pos += 1,
                        }
                    }
                }
                Some(&c) => break c,
            }
        };

        let start = self.pos;
        let kind = match c {
            '(' => {
                self.pos += 1;
                TokenKind::LParen
            }
            ')' => {
                self.pos += 1;
                TokenKind::RParen
            }
            '^' => {
                self.pos += 1;
                TokenKind::Caret
            }
            '*' => {
                self.pos += 1;
                TokenKind::Star
            }
            ':' => {
                self.pos += 1;
                TokenKind::Colon
            }
            // `,` is an alternate spelling for `AND` (the official grammar's
            // `conjunction` rule: `("and" mws) / ","`).
            ',' => {
                self.pos += 1;
                TokenKind::And
            }
            '{' if self.chars.get(self.pos + 1) == Some(&'{') => {
                self.pos += 2;
                TokenKind::LBrace2
            }
            '{' => {
                self.pos += 1;
                TokenKind::LBrace
            }
            '}' => {
                self.pos += 1;
                TokenKind::RBrace
            }
            '[' => {
                self.pos += 1;
                TokenKind::LBracket
            }
            ']' => {
                self.pos += 1;
                TokenKind::RBracket
            }
            '.' if self.chars.get(self.pos + 1) == Some(&'.') => {
                self.pos += 2;
                TokenKind::DotDot
            }
            '.' => {
                self.pos += 1;
                TokenKind::Dot
            }
            '=' => {
                self.pos += 1;
                TokenKind::Eq
            }
            '!' if self.chars.get(self.pos + 1) == Some(&'=') => {
                self.pos += 2;
                TokenKind::NotEq
            }
            '!' if self.chars.get(self.pos + 1) == Some(&'!')
                && self.chars.get(self.pos + 2) == Some(&'>') =>
            {
                self.pos += 3;
                TokenKind::Top
            }
            '!' if self.chars.get(self.pos + 1) == Some(&'!')
                && self.chars.get(self.pos + 2) == Some(&'<') =>
            {
                self.pos += 3;
                TokenKind::Bottom
            }
            '<' => {
                if self.chars.get(self.pos + 1) == Some(&'<')
                    && self.chars.get(self.pos + 2) == Some(&'!')
                {
                    self.pos += 3;
                    TokenKind::LtLtBang
                } else if self.chars.get(self.pos + 1) == Some(&'<') {
                    self.pos += 2;
                    TokenKind::LtLt
                } else if self.chars.get(self.pos + 1) == Some(&'!') {
                    self.pos += 2;
                    TokenKind::LtBang
                } else if self.chars.get(self.pos + 1) == Some(&'=') {
                    // Never a hierarchy prefix — only
                    // numericComparisonOperator has `<=`.
                    self.pos += 2;
                    TokenKind::LtEq
                } else {
                    self.pos += 1;
                    TokenKind::Lt
                }
            }
            '>' => {
                if self.chars.get(self.pos + 1) == Some(&'>')
                    && self.chars.get(self.pos + 2) == Some(&'!')
                {
                    self.pos += 3;
                    TokenKind::GtGtBang
                } else if self.chars.get(self.pos + 1) == Some(&'>') {
                    self.pos += 2;
                    TokenKind::GtGt
                } else if self.chars.get(self.pos + 1) == Some(&'!') {
                    self.pos += 2;
                    TokenKind::GtBang
                } else if self.chars.get(self.pos + 1) == Some(&'=') {
                    self.pos += 2;
                    TokenKind::GtEq
                } else {
                    self.pos += 1;
                    TokenKind::Gt
                }
            }
            '#' => {
                self.pos += 1;
                TokenKind::Hash
            }
            '-' => {
                self.pos += 1;
                TokenKind::Dash
            }
            '+' => {
                self.pos += 1;
                TokenKind::Plus
            }
            '"' => {
                self.pos += 1;
                let mut s = String::new();
                loop {
                    match self.chars.get(self.pos) {
                        None => return Err(EclError::UnterminatedString { pos: start }),
                        Some('"') => {
                            self.pos += 1;
                            break;
                        }
                        Some('\\') => match self.chars.get(self.pos + 1) {
                            // escapedChar = BS QM / BS BS, and escapedWildChar
                            // adds BS star. A `wild:` term, where an escaped
                            // star differs from a bare one, reads the source
                            // through `raw_string_body` instead.
                            Some(&escaped @ ('"' | '\\' | '*')) => {
                                s.push(escaped);
                                self.pos += 2;
                            }
                            // No other backslash is in the grammar.
                            _ => {
                                return Err(EclError::UnexpectedChar {
                                    pos: self.pos,
                                    ch: '\\',
                                })
                            }
                        },
                        Some(&c) => {
                            s.push(c);
                            self.pos += 1;
                        }
                    }
                }
                TokenKind::QuotedString(s)
            }
            '|' => {
                self.pos += 1;
                let mut s = String::new();
                loop {
                    let next = self.chars.get(self.pos);
                    let &c = next.ok_or(EclError::UnterminatedTerm { pos: start })?;
                    self.pos += 1;
                    if c == '|' {
                        break;
                    }
                    s.push(c);
                }
                TokenKind::Term(s)
            }
            '0'..='9' => {
                let mut s = String::new();
                while let Some(c) = self.chars.get(self.pos).filter(|c| c.is_ascii_digit()) {
                    s.push(*c);
                    self.pos += 1;
                }
                TokenKind::Digits(s)
            }
            // Keywords are case-insensitive per the official grammar (each
            // letter of `conjunction`/`disjunction`/`exclusion` is an
            // upper/lower alternation, e.g. `("a"/"A")` for the first
            // letter of AND) — "and", "AND", and "And" all lex the same.
            'A'..='Z' | 'a'..='z' => {
                // Scan the full identifier run (letters, digits, hyphens)
                // before matching keywords so hyphenated dialect aliases
                // like `or-in`, alternate identifiers like `C1#123`, and
                // missing-whitespace runs like `OR404684003` are never split
                // on a keyword prefix.
                let mut s = String::new();
                let in_run = |c: &&char| c.is_ascii_alphanumeric() || **c == '-';
                while let Some(c) = self.chars.get(self.pos).filter(in_run) {
                    s.push(*c);
                    self.pos += 1;
                }
                if self.chars.get(self.pos) == Some(&'#') {
                    let hash_pos = self.pos;
                    self.pos += 1;
                    let mut code = String::new();
                    while let Some(&ch) = self.chars.get(self.pos) {
                        let is_delimiter = matches!(
                            ch,
                            ' ' | '\t'
                                | '\r'
                                | '\n'
                                | '|'
                                | '('
                                | ')'
                                | '{'
                                | '}'
                                | '['
                                | ']'
                                | ','
                                | ':'
                                | '='
                                | '!'
                                | '<'
                                | '>'
                                | '*'
                                | '"'
                                | '#'
                        );
                        let is_comment = ch == '/' && self.chars.get(self.pos + 1) == Some(&'*');
                        let is_dot_dot = ch == '.' && self.chars.get(self.pos + 1) == Some(&'.');
                        if is_delimiter || is_comment || is_dot_dot {
                            break;
                        }
                        code.push(ch);
                        self.pos += 1;
                    }
                    if code.is_empty() {
                        return Err(EclError::UnexpectedChar {
                            pos: hash_pos,
                            ch: '#',
                        });
                    }
                    return Ok(Token {
                        kind: TokenKind::AltIdentifier {
                            scheme_alias: s,
                            code,
                        },
                        pos: start,
                    });
                }
                match s.to_ascii_uppercase().as_str() {
                    "AND" => TokenKind::And,
                    "OR" => TokenKind::Or,
                    "MINUS" => TokenKind::Minus,
                    "R" => TokenKind::ReverseFlag,
                    "C" => TokenKind::ConceptFilterMarker,
                    "D" => TokenKind::DescriptionFilterMarker,
                    "M" => TokenKind::MemberFilterMarker,
                    "ACTIVE" => TokenKind::ActiveKeyword,
                    "TRUE" => TokenKind::True,
                    "FALSE" => TokenKind::False,
                    "DEFINITIONSTATUS" => TokenKind::DefinitionStatusKeyword,
                    "DEFINITIONSTATUSID" => TokenKind::DefinitionStatusIdKeyword,
                    "PRIMITIVE" => TokenKind::PrimitiveToken,
                    "DEFINED" => TokenKind::DefinedToken,
                    "MODULEID" => TokenKind::ModuleIdKeyword,
                    "EFFECTIVETIME" => TokenKind::EffectiveTimeKeyword,
                    "TERM" => TokenKind::TermKeyword,
                    "TYPE" => TokenKind::TypeKeyword,
                    "TYPEID" => TokenKind::TypeIdKeyword,
                    "LANGUAGE" => TokenKind::LanguageKeyword,
                    "DIALECTID" => TokenKind::DialectIdKeyword,
                    "DIALECT" => TokenKind::DialectKeyword,
                    "PREFERRED" | "PREFER" => TokenKind::PreferredToken,
                    "ACCEPTABLE" | "ACCEPT" => TokenKind::AcceptableToken,
                    "FSN" => TokenKind::FsnToken,
                    "SYN" => TokenKind::SynToken,
                    "DEF" => TokenKind::DefToken,
                    _ => TokenKind::Word(s),
                }
            }
            other => {
                return Err(EclError::UnexpectedChar {
                    pos: start,
                    ch: other,
                })
            }
        };
        Ok(Token { kind, pos: start })
    }
}

/// Tokenizes the entire `input` eagerly. Convenience for tests/tooling that
/// want the full token stream; the parser uses [`Lexer`] directly instead,
/// so an error partway through unsupported trailing syntax doesn't mask a
/// more specific parse error (see the module docs).
pub fn lex(input: &str) -> Result<Vec<Token>, EclError> {
    let mut lexer = Lexer::new(input);
    let mut tokens = Vec::new();
    loop {
        let tok = lexer.next_token()?;
        let is_eof = matches!(tok.kind, TokenKind::Eof);
        tokens.push(tok);
        if is_eof {
            break;
        }
    }
    Ok(tokens)
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(input: &str) -> Vec<TokenKind> {
        lex(input).unwrap().into_iter().map(|t| t.kind).collect()
    }

    #[test]
    fn a_token_is_described_as_it_is_written() {
        for text in [
            "<",
            "<<",
            "<!",
            "<<!",
            ">",
            ">>",
            ">!",
            ">>!",
            "^",
            "*",
            "(",
            ")",
            ":",
            "{{",
            "{",
            "}",
            "[",
            "]",
            "..",
            ".",
            "!!>",
            "!!<",
            "R",
            "=",
            "!=",
            "<=",
            ">=",
            "#",
            "-",
            "+",
            "42",
            "|a term|",
            "\"text\"",
            "C",
            "D",
            "M",
            "active",
            "true",
            "false",
            "definitionStatus",
            "definitionStatusId",
            "primitive",
            "defined",
            "moduleId",
            "effectiveTime",
            "term",
            "type",
            "typeId",
            "language",
            "dialectId",
            "dialect",
            "preferred",
            "acceptable",
            "someWord",
            "fsn",
            "syn",
            "def",
        ] {
            assert_eq!(describe(&kinds(text)[0]), format!("`{text}`"));
        }
        for (text, name) in [
            ("AND", "AND"),
            (",", "AND"),
            ("OR", "OR"),
            ("MINUS", "MINUS"),
            ("", "end of input"),
        ] {
            assert_eq!(describe(&kinds(text)[0]), name);
        }
    }

    #[test]
    fn operators_need_every_one_of_their_characters() {
        // One wrong character inside each run: the lexer must not take the
        // whole run for the operator.
        for (input, pos, ch) in [
            ("!1>", 0, '!'),
            ("!1<", 0, '!'),
            ("!!1", 0, '!'),
            ("!", 0, '!'),
            ("<1!", 2, '!'),
            (">1!", 2, '!'),
        ] {
            assert_eq!(
                lex(input),
                Err(EclError::UnexpectedChar { pos, ch }),
                "{input}"
            );
        }
        assert_eq!(kinds("!!>"), [TokenKind::Top, TokenKind::Eof]);
        assert_eq!(kinds("!!<"), [TokenKind::Bottom, TokenKind::Eof]);
    }

    #[test]
    fn concept_reference_set_probe_restores_position_on_non_id_and_lexer_error() {
        let mut non_id = Lexer::new("true");
        assert_eq!(non_id.take_concept_reference_set_start(), Ok(None));
        assert_eq!(non_id.pos, 0);

        let mut invalid = Lexer::new("@");
        assert!(invalid.take_concept_reference_set_start().is_err());
        assert_eq!(invalid.pos, 0);

        let mut set = Lexer::new("404684003 138875005");
        assert!(matches!(
            set.take_concept_reference_set_start().unwrap(),
            Some(Token {
                kind: TokenKind::Digits(_),
                ..
            })
        ));
        assert!(matches!(
            set.next_token().unwrap().kind,
            TokenKind::Digits(_)
        ));
    }

    #[test]
    fn every_token_kind_has_a_description() {
        let kinds = vec![
            TokenKind::Lt,
            TokenKind::LtLt,
            TokenKind::LtBang,
            TokenKind::LtLtBang,
            TokenKind::Gt,
            TokenKind::GtGt,
            TokenKind::GtBang,
            TokenKind::GtGtBang,
            TokenKind::Caret,
            TokenKind::Star,
            TokenKind::LParen,
            TokenKind::RParen,
            TokenKind::And,
            TokenKind::Or,
            TokenKind::Minus,
            TokenKind::Colon,
            TokenKind::LBrace2,
            TokenKind::LBrace,
            TokenKind::RBrace,
            TokenKind::LBracket,
            TokenKind::RBracket,
            TokenKind::DotDot,
            TokenKind::Dot,
            TokenKind::Top,
            TokenKind::Bottom,
            TokenKind::ReverseFlag,
            TokenKind::Eq,
            TokenKind::NotEq,
            TokenKind::LtEq,
            TokenKind::GtEq,
            TokenKind::Hash,
            TokenKind::Dash,
            TokenKind::Plus,
            TokenKind::Digits("123".to_string()),
            TokenKind::Term("term".to_string()),
            TokenKind::QuotedString("text".to_string()),
            TokenKind::ConceptFilterMarker,
            TokenKind::DescriptionFilterMarker,
            TokenKind::MemberFilterMarker,
            TokenKind::ActiveKeyword,
            TokenKind::True,
            TokenKind::False,
            TokenKind::DefinitionStatusKeyword,
            TokenKind::DefinitionStatusIdKeyword,
            TokenKind::PrimitiveToken,
            TokenKind::DefinedToken,
            TokenKind::ModuleIdKeyword,
            TokenKind::EffectiveTimeKeyword,
            TokenKind::TermKeyword,
            TokenKind::TypeKeyword,
            TokenKind::TypeIdKeyword,
            TokenKind::LanguageKeyword,
            TokenKind::DialectIdKeyword,
            TokenKind::DialectKeyword,
            TokenKind::PreferredToken,
            TokenKind::AcceptableToken,
            TokenKind::Word("en-gb".to_string()),
            TokenKind::FsnToken,
            TokenKind::SynToken,
            TokenKind::DefToken,
            TokenKind::Eof,
        ];

        for kind in kinds {
            assert!(
                !describe(&kind).is_empty(),
                "missing description for {kind:?}"
            );
        }
    }

    #[test]
    fn lexes_all_filter_keywords_and_aliases_case_insensitively() {
        assert_eq!(
            kinds(
                "c d m active true false definitionStatus definitionStatusId primitive defined \
                 moduleId effectiveTime term type typeId language dialectId dialect preferred \
                 prefer acceptable accept fsn syn def unknown-code"
            ),
            vec![
                TokenKind::ConceptFilterMarker,
                TokenKind::DescriptionFilterMarker,
                TokenKind::MemberFilterMarker,
                TokenKind::ActiveKeyword,
                TokenKind::True,
                TokenKind::False,
                TokenKind::DefinitionStatusKeyword,
                TokenKind::DefinitionStatusIdKeyword,
                TokenKind::PrimitiveToken,
                TokenKind::DefinedToken,
                TokenKind::ModuleIdKeyword,
                TokenKind::EffectiveTimeKeyword,
                TokenKind::TermKeyword,
                TokenKind::TypeKeyword,
                TokenKind::TypeIdKeyword,
                TokenKind::LanguageKeyword,
                TokenKind::DialectIdKeyword,
                TokenKind::DialectKeyword,
                TokenKind::PreferredToken,
                TokenKind::PreferredToken,
                TokenKind::AcceptableToken,
                TokenKind::AcceptableToken,
                TokenKind::FsnToken,
                TokenKind::SynToken,
                TokenKind::DefToken,
                TokenKind::Word("unknown-code".to_string()),
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lexes_hierarchy_operators() {
        assert_eq!(kinds("<"), vec![TokenKind::Lt, TokenKind::Eof]);
        assert_eq!(kinds("<<"), vec![TokenKind::LtLt, TokenKind::Eof]);
        assert_eq!(kinds("<!"), vec![TokenKind::LtBang, TokenKind::Eof]);
        assert_eq!(kinds("<<!"), vec![TokenKind::LtLtBang, TokenKind::Eof]);
        assert_eq!(kinds(">"), vec![TokenKind::Gt, TokenKind::Eof]);
        assert_eq!(kinds(">>"), vec![TokenKind::GtGt, TokenKind::Eof]);
        assert_eq!(kinds(">!"), vec![TokenKind::GtBang, TokenKind::Eof]);
        assert_eq!(kinds(">>!"), vec![TokenKind::GtGtBang, TokenKind::Eof]);
    }

    #[test]
    fn lexes_concept_reference_with_term() {
        assert_eq!(
            kinds("73211009 |Diabetes mellitus|"),
            vec![
                TokenKind::Digits("73211009".to_string()),
                TokenKind::Term("Diabetes mellitus".to_string()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn skips_whitespace_and_comments() {
        assert_eq!(
            kinds("  < /* comment */ 123  "),
            vec![
                TokenKind::Lt,
                TokenKind::Digits("123".to_string()),
                TokenKind::Eof
            ]
        );
    }

    #[test]
    fn lexes_keywords_and_symbols() {
        assert_eq!(
            kinds("(1 AND 2) OR 3 MINUS 4 ^ 5 * : {{"),
            vec![
                TokenKind::LParen,
                TokenKind::Digits("1".to_string()),
                TokenKind::And,
                TokenKind::Digits("2".to_string()),
                TokenKind::RParen,
                TokenKind::Or,
                TokenKind::Digits("3".to_string()),
                TokenKind::Minus,
                TokenKind::Digits("4".to_string()),
                TokenKind::Caret,
                TokenKind::Digits("5".to_string()),
                TokenKind::Star,
                TokenKind::Colon,
                TokenKind::LBrace2,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn comma_lexes_as_and() {
        assert_eq!(
            kinds("1, 2"),
            vec![
                TokenKind::Digits("1".to_string()),
                TokenKind::And,
                TokenKind::Digits("2".to_string()),
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lexes_refinement_tokens() {
        assert_eq!(
            kinds(": = != [ ] { } {{"),
            vec![
                TokenKind::Colon,
                TokenKind::Eq,
                TokenKind::NotEq,
                TokenKind::LBracket,
                TokenKind::RBracket,
                TokenKind::LBrace,
                TokenKind::RBrace,
                TokenKind::LBrace2,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lexes_cardinality_and_reverse_flag_tokens() {
        assert_eq!(
            kinds("[0..1] R"),
            vec![
                TokenKind::LBracket,
                TokenKind::Digits("0".to_string()),
                TokenKind::DotDot,
                TokenKind::Digits("1".to_string()),
                TokenKind::RBracket,
                TokenKind::ReverseFlag,
                TokenKind::Eof,
            ]
        );
        // Case-insensitive, matching AND/OR/MINUS's convention.
        assert_eq!(kinds("r"), vec![TokenKind::ReverseFlag, TokenKind::Eof]);
        // `*` as an unbounded max reuses the existing Star token.
        assert_eq!(
            kinds("[1..*]"),
            vec![
                TokenKind::LBracket,
                TokenKind::Digits("1".to_string()),
                TokenKind::DotDot,
                TokenKind::Star,
                TokenKind::RBracket,
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lone_dot_lexes_as_its_own_token() {
        // A single `.` (dot notation, dottedExpressionConstraint) lexes
        // successfully — the parser rejects it with a named
        // NotYetImplemented error (see parser.rs tests), not the lexer
        // with a generic UnexpectedChar. Only `..` (the cardinality
        // separator) lexes differently.
        assert_eq!(kinds("."), vec![TokenKind::Dot, TokenKind::Eof]);
    }

    #[test]
    fn lexes_top_and_bottom_tokens() {
        assert_eq!(kinds("!!>"), vec![TokenKind::Top, TokenKind::Eof]);
        assert_eq!(kinds("!!<"), vec![TokenKind::Bottom, TokenKind::Eof]);
    }

    #[test]
    fn lexes_numeric_comparison_tokens() {
        assert_eq!(kinds("<="), vec![TokenKind::LtEq, TokenKind::Eof]);
        assert_eq!(kinds(">="), vec![TokenKind::GtEq, TokenKind::Eof]);
        // `<`/`>` alone are still the plain hierarchy tokens.
        assert_eq!(kinds("<"), vec![TokenKind::Lt, TokenKind::Eof]);
        assert_eq!(kinds(">"), vec![TokenKind::Gt, TokenKind::Eof]);
        assert_eq!(
            kinds("#-2.5"),
            vec![
                TokenKind::Hash,
                TokenKind::Dash,
                TokenKind::Digits("2".to_string()),
                TokenKind::Dot,
                TokenKind::Digits("5".to_string()),
                TokenKind::Eof,
            ]
        );
        assert_eq!(
            kinds("#+10"),
            vec![
                TokenKind::Hash,
                TokenKind::Plus,
                TokenKind::Digits("10".to_string()),
                TokenKind::Eof,
            ]
        );
    }

    #[test]
    fn lexes_quoted_strings_with_escapes() {
        assert_eq!(
            kinds("\"plain\""),
            vec![TokenKind::QuotedString("plain".to_string()), TokenKind::Eof]
        );
        assert_eq!(
            kinds("\"a \\\"quoted\\\" word\""),
            vec![
                TokenKind::QuotedString("a \"quoted\" word".to_string()),
                TokenKind::Eof
            ]
        );
        assert_eq!(
            kinds("\"back\\\\slash\""),
            vec![
                TokenKind::QuotedString("back\\slash".to_string()),
                TokenKind::Eof
            ]
        );
        assert_eq!(
            lex("\"unterminated"),
            Err(EclError::UnterminatedString { pos: 0 })
        );
    }

    #[test]
    fn alternate_identifier_shape_lexes_as_alt_identifier_token() {
        // `A#B`: an alpha run followed by `#` and a code lexes as a single
        // AltIdentifier token; missing code after `#` is an error.
        assert_eq!(
            kinds("ICD10#E10.9"),
            vec![
                TokenKind::AltIdentifier {
                    scheme_alias: "ICD10".to_string(),
                    code: "E10.9".to_string(),
                },
                TokenKind::Eof,
            ]
        );
        // Keyword prefixes inside hyphenated/alphanumeric aliases must not
        // split the identifier (e.g. `C1#123`, `or-in`, `OR404684003`).
        assert_eq!(
            kinds("C1#123"),
            vec![
                TokenKind::AltIdentifier {
                    scheme_alias: "C1".to_string(),
                    code: "123".to_string(),
                },
                TokenKind::Eof,
            ]
        );
        assert_eq!(
            lex("C1#"),
            Err(EclError::UnexpectedChar { pos: 2, ch: '#' })
        );
        assert_eq!(
            kinds("C1#123/*comment*/"),
            vec![
                TokenKind::AltIdentifier {
                    scheme_alias: "C1".to_string(),
                    code: "123".to_string(),
                },
                TokenKind::Eof,
            ]
        );
        assert_eq!(
            kinds("C1#A..B"),
            vec![
                TokenKind::AltIdentifier {
                    scheme_alias: "C1".to_string(),
                    code: "A".to_string(),
                },
                TokenKind::DotDot,
                TokenKind::Word("B".to_string()),
                TokenKind::Eof,
            ]
        );
        assert_eq!(
            kinds("or-in"),
            vec![TokenKind::Word("or-in".to_string()), TokenKind::Eof]
        );
        assert_eq!(
            kinds("OR404684003"),
            vec![TokenKind::Word("OR404684003".to_string()), TokenKind::Eof]
        );
        // A word with no `#` after it is not the lexer's problem: it
        // becomes a `Word` token, and the parser decides whether the
        // position accepts one (`crate::parser::Parser::unexpected`).
        assert_eq!(
            lex("XOR").map(|tokens| tokens.into_iter().map(|t| t.kind).collect::<Vec<_>>()),
            Ok(vec![TokenKind::Word("XOR".to_string()), TokenKind::Eof])
        );
    }

    #[test]
    fn keywords_are_case_insensitive() {
        for text in ["AND", "and", "And", "aNd"] {
            assert_eq!(
                kinds(text),
                vec![TokenKind::And, TokenKind::Eof],
                "for `{text}`"
            );
        }
        for text in ["MINUS", "minus", "Minus"] {
            assert_eq!(
                kinds(text),
                vec![TokenKind::Minus, TokenKind::Eof],
                "for `{text}`"
            );
        }
    }

    #[test]
    fn rejects_bad_input() {
        assert_eq!(lex("@"), Err(EclError::UnexpectedChar { pos: 0, ch: '@' }));
        assert_eq!(
            lex("|unterminated"),
            Err(EclError::UnterminatedTerm { pos: 0 })
        );
        assert_eq!(
            lex("/* unterminated"),
            Err(EclError::UnterminatedComment { pos: 0 })
        );
        assert_eq!(
            lex("404684003 @"),
            Err(EclError::UnexpectedChar { pos: 10, ch: '@' })
        );
        assert_eq!(
            lex("404684003 / 64572001"),
            Err(EclError::UnexpectedChar { pos: 10, ch: '/' })
        );
        let tokens: Vec<TokenKind> = lex("/* * */ 404684003")
            .unwrap()
            .into_iter()
            .map(|t| t.kind)
            .collect();
        assert_eq!(
            tokens,
            vec![TokenKind::Digits("404684003".to_string()), TokenKind::Eof]
        );
        // An unknown word is a token, not a lex error — see
        // `alternate_identifier_shape_is_a_named_not_yet_implemented_error`.
    }

    #[test]
    fn concept_reference_set_probe_handles_an_error_after_a_term() {
        let mut lexer = Lexer::new("404684003 |Finding| @");
        assert!(lexer.take_concept_reference_set_start().is_err());
        assert_eq!(lexer.pos, 0);
        assert!(matches!(
            lexer.next_token().unwrap().kind,
            TokenKind::Digits(_)
        ));
    }

    #[test]
    fn incremental_lexer_stops_where_asked() {
        // The parser relies on this: after pulling only the first token, a
        // later unlexable character (e.g. `@`) must not have been visited.
        let mut lexer = Lexer::new("< 123 @");
        assert_eq!(lexer.next_token().unwrap().kind, TokenKind::Lt);
        assert_eq!(
            lexer.next_token().unwrap().kind,
            TokenKind::Digits("123".to_string())
        );
        // Only now does the lexer reach (and reject) `@`.
        assert_eq!(
            lexer.next_token(),
            Err(EclError::UnexpectedChar { pos: 6, ch: '@' })
        );
    }
}

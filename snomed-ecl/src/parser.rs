//! Recursive-descent parser for the ECL subset in `spec/10-ecl.md`.

use snomed_core::sctid::{ComponentType, SctId};
use snomed_core::time::EffectiveTime;

use crate::ast::{
    AcceptabilityValue, ActiveFilter, ActiveValue, AttributeComparison, AttributeConstraint,
    AttributeGroup, BooleanFieldFilter, Cardinality, ConceptFilterKind, DefinitionStatusFilter,
    DefinitionStatusValue, DescriptionFilterKind, DescriptionTypeValue, DialectEntry,
    DialectFilter, EffectiveTimeFilter, ExpressionConstraint, FieldSelection, FocusConcept,
    HierarchyOp, HistorySupplement, LanguageFilter, MemberFilterKind, ModuleFilter,
    NumericComparisonOp, NumericFieldFilter, RefinementConstraint, RefsetOperand, SchemeAliasMap,
    SearchTerm, SearchType, SimpleExpressionConstraint, TermFilter, TimeComparisonOp, TypeFilter,
};
use crate::error::EclError;
use crate::lexer::{describe, Lexer, Token, TokenKind};

/// Official ECL Appendix C dialect aliases. Aliases are compared
/// case-insensitively; the canonical lowercase spelling is retained here.
const DIALECT_ALIASES: &[(&str, SctId)] = &[
    ("da-dk", SctId::new_unchecked(554461000005103)),
    ("en-au", SctId::new_unchecked(32570271000036106)),
    ("en-ca", SctId::new_unchecked(19491000087109)),
    ("en-gb", SctId::new_unchecked(900000000000508004)),
    ("en-ie", SctId::new_unchecked(21000220103)),
    ("en-nz", SctId::new_unchecked(271000210107)),
    ("en-nz-x-pat", SctId::new_unchecked(281000210109)),
    ("en-us", SctId::new_unchecked(900000000000509007)),
    ("en-x-gmdn", SctId::new_unchecked(608771002)),
    (
        "en-x-nhs-clinical",
        SctId::new_unchecked(999001261000000100),
    ),
    ("en-x-nhs-dmd", SctId::new_unchecked(999000671000001103)),
    (
        "en-x-nhs-pharmacy",
        SctId::new_unchecked(999000691000001104),
    ),
    ("en-gb-x-drug", SctId::new_unchecked(999000681000001101)),
    ("en-gb-x-ext", SctId::new_unchecked(999001251000000103)),
    ("es", SctId::new_unchecked(450828004)),
    ("es-uy", SctId::new_unchecked(5641000179103)),
    ("et-ee", SctId::new_unchecked(71000181105)),
    ("de", SctId::new_unchecked(722130004)),
    ("fr", SctId::new_unchecked(722131000)),
    ("fr-be", SctId::new_unchecked(21000172104)),
    ("fr-ca", SctId::new_unchecked(20581000087109)),
    ("ja", SctId::new_unchecked(722129009)),
    ("mi", SctId::new_unchecked(291000210106)),
    ("nl-be", SctId::new_unchecked(31000172101)),
    ("nl-nl", SctId::new_unchecked(31000146106)),
    ("nb-no", SctId::new_unchecked(61000202103)),
    ("nn-no", SctId::new_unchecked(91000202106)),
    ("sv-se", SctId::new_unchecked(46011000052107)),
    ("zh", SctId::new_unchecked(722128001)),
];

/// The official long forms of the operators this parser reads as symbols
/// (spec/10-ecl-set-operators.md). Case-insensitive.
const LONG_FORM_OPERATORS: [&str; 11] = [
    "descendantOf",
    "descendantOrSelfOf",
    "childOf",
    "childOrSelfOf",
    "ancestorOf",
    "ancestorOrSelfOf",
    "parentOf",
    "parentOrSelfOf",
    "memberOf",
    "top",
    "bottom",
];

/// Parses a complete ECL expression constraint.
///
/// Alternate identifiers (`A#B`) require a caller-supplied [`SchemeAliasMap`];
/// calling `parse` on a query containing one returns
/// [`EclError::UnknownAlternateIdentifierScheme`]. Use
/// [`parse_with_aliases`] to resolve scheme aliases.
pub fn parse(input: &str) -> Result<ExpressionConstraint, EclError> {
    parse_with_aliases(input, &SchemeAliasMap::new())
}

/// Parses a complete ECL expression constraint, resolving alternate-identifier
/// scheme aliases (`A` in `A#B`) through `aliases` (spec/10). An alias absent
/// from `aliases` returns [`EclError::UnknownAlternateIdentifierScheme`].
pub fn parse_with_aliases(
    input: &str,
    aliases: &SchemeAliasMap,
) -> Result<ExpressionConstraint, EclError> {
    let mut lexer = Lexer::new(input);
    let current = lexer.next_token()?;
    let mut parser = Parser {
        lexer,
        current,
        aliases,
        depth: 0,
        deepest: 0,
    };
    let expr = parser.parse_expression_constraint()?;
    parser.expect_eof()?;
    Ok(expr)
}

/// Pulls tokens from `lexer` lazily — see the lexer module docs for why
/// that matters for error quality.
struct Parser<'a> {
    lexer: Lexer,
    current: Token,
    aliases: &'a SchemeAliasMap,
    /// Shared recursive-descent nesting counter — see [`Parser::enter_nesting`].
    depth: u32,
    /// The deepest level the tree built so far reaches, on the same scale as
    /// `depth`. A chain nests its focus deeper without recursing here, so
    /// `depth` alone would miss it — see [`Parser::measured`].
    deepest: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ConstraintOperator {
    None,
    Hierarchy(HierarchyOp),
    Top,
    Bottom,
}

/// Every grammar production with a `"(" ... ")"` recursive alternative
/// (`subExpressionConstraint`, `subRefinement`, `subAttributeSet`) funnels
/// back through [`Parser::parse_sub_expression_constraint`],
/// [`Parser::parse_sub_refinement`], or [`Parser::parse_sub_attribute_set`]
/// respectively, so one shared counter bounds recursion across all three —
/// pathologically deep input (`((((((...`, or the refinement/attribute-set
/// equivalents) rejects with a typed error instead of exhausting the call
/// stack (spec/10 rule 19). 100 is far beyond any real ECL expression's
/// nesting while staying well inside a thread's default stack budget even
/// under the fuzz targets' AddressSanitizer instrumentation, which is what
/// first caught the unbounded case (`fuzz/fuzz_targets/ecl_parse.rs`).
///
/// The same limit bounds the depth of the *tree*, because
/// [`crate::evaluate`] recurses over it: a dotted or `{{ }}` chain is parsed
/// by a loop but still nests its focus one level deeper per link.
const MAX_NESTING_DEPTH: u32 = 100;

impl Parser<'_> {
    fn peek(&self) -> &Token {
        &self.current
    }

    /// Increments the shared nesting counter, or rejects with
    /// [`EclError::MaxNestingDepthExceeded`] before it would exceed
    /// [`MAX_NESTING_DEPTH`]. Paired with a matching `self.depth -= 1`
    /// once the recursive call returns (see the three callers).
    fn enter_nesting(&mut self) -> Result<(), EclError> {
        if self.depth >= MAX_NESTING_DEPTH {
            return Err(EclError::MaxNestingDepthExceeded {
                pos: self.peek().pos,
            });
        }
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: self.depth < MAX_NESTING_DEPTH = 100 checked above"
        )]
        {
            self.depth += 1;
        }
        self.deepest = self.deepest.max(self.depth);
        Ok(())
    }

    /// Runs `parse` and also returns the height of what it built: how many
    /// levels below the current `depth` it reaches.
    fn measured<T>(
        &mut self,
        parse: impl FnOnce(&mut Self) -> Result<T, EclError>,
    ) -> Result<(T, u32), EclError> {
        let outer = std::mem::replace(&mut self.deepest, self.depth);
        let parsed = parse(self)?;
        let height = self.deepest.abs_diff(self.depth);
        self.deepest = self.deepest.max(outer);
        Ok((parsed, height))
    }

    /// The height of a chain link wrapped around operands of at most
    /// `operand_height`, or [`EclError::MaxNestingDepthExceeded`] when that
    /// would put the operands past [`MAX_NESTING_DEPTH`] (spec/10 rule 19).
    fn wrap_chain_link(&mut self, operand_height: u32) -> Result<u32, EclError> {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: both terms are at most MAX_NESTING_DEPTH = 100"
        )]
        let (height, deepest) = (operand_height + 1, self.depth + operand_height + 1);
        if deepest > MAX_NESTING_DEPTH {
            return Err(EclError::MaxNestingDepthExceeded {
                pos: self.peek().pos,
            });
        }
        self.deepest = self.deepest.max(deepest);
        Ok(height)
    }

    fn exit_nesting(&mut self) {
        #[expect(
            clippy::arithmetic_side_effects,
            reason = "RCA-EXC-2: exit_nesting is only called after a matching enter_nesting"
        )]
        {
            self.depth -= 1;
        }
    }

    /// Returns the current token and pulls the next one into place.
    fn advance(&mut self) -> Result<Token, EclError> {
        let next = self.lexer.next_token()?;
        Ok(std::mem::replace(&mut self.current, next))
    }

    /// The error for a token that doesn't belong where the parser is.
    ///
    /// A `Word` — an alphanumeric run this grammar has no keyword for —
    /// reports as [`EclError::UnexpectedKeyword`], the error the *lexer*
    /// used to raise before words became tokens. The lexer can't make
    /// that call any more: some positions legitimately take an arbitrary
    /// word (a `languageFilter`'s code), and only the parser knows which
    /// position it is in.
    ///
    /// A long-form operator name is a valid way to write ECL that this crate
    /// does not read, so it is named as such (spec/10 rule 9).
    fn unexpected(tok: &Token, expected: &'static str) -> EclError {
        match &tok.kind {
            TokenKind::Word(found)
                if LONG_FORM_OPERATORS
                    .iter()
                    .any(|name| name.eq_ignore_ascii_case(found)) =>
            {
                EclError::NotYetImplemented {
                    pos: tok.pos,
                    feature: "the long form of operators (write `<` for `descendantOf`, and so on)",
                }
            }
            TokenKind::Word(found) => EclError::UnexpectedKeyword {
                pos: tok.pos,
                found: found.clone(),
                expected,
            },
            other => EclError::UnexpectedToken {
                pos: tok.pos,
                found: describe(other),
                expected,
            },
        }
    }

    fn expect(&mut self, kind: TokenKind, expected: &'static str) -> Result<(), EclError> {
        if self.peek().kind == kind {
            self.advance()?;
            Ok(())
        } else {
            let tok = self.peek().clone();
            Err(EclError::UnexpectedToken {
                pos: tok.pos,
                found: describe(&tok.kind),
                expected,
            })
        }
    }

    fn expect_eof(&mut self) -> Result<(), EclError> {
        if matches!(self.peek().kind, TokenKind::Eof) {
            Ok(())
        } else {
            let tok = self.peek().clone();
            Err(Self::unexpected(&tok, "end of input"))
        }
    }

    /// The official grammar (`compoundExpressionConstraint`) is one of
    /// three shapes, not a single precedence-climbing rule: a chain of one
    /// or more `AND`s, a chain of one or more `OR`s, or exactly one
    /// `MINUS` pair — never a free mix, and `MINUS` never chains (spec/10
    /// rule 5). `,` lexes as `AND` (an alternate spelling in the official
    /// grammar).
    fn parse_expression_constraint(&mut self) -> Result<ExpressionConstraint, EclError> {
        let (first, mut height) = self.measured(Self::parse_sub_expression_constraint)?;

        // `dottedExpressionConstraint = subExpressionConstraint
        // 1*(ws dottedExpressionAttribute)` — an alternative to
        // `compoundExpressionConstraint`, not a suffix of one, so a dotted
        // chain ends the expression: `A . x AND B` needs parentheses, and
        // falls out here as a leftover `AND` for `expect_eof` to name.
        if matches!(self.peek().kind, TokenKind::Dot) {
            let mut expr = first;
            while matches!(self.peek().kind, TokenKind::Dot) {
                self.advance()?;
                let (attribute, attribute_height) =
                    self.measured(Self::parse_sub_expression_constraint)?;
                height = self.wrap_chain_link(height.max(attribute_height))?;
                expr = ExpressionConstraint::Dotted {
                    focus: Box::new(expr),
                    attribute: Box::new(attribute),
                };
            }
            return Ok(expr);
        }

        match &self.peek().kind {
            TokenKind::And => {
                let mut items = vec![first];
                while matches!(self.peek().kind, TokenKind::And) {
                    self.advance_boolean()?;
                    items.push(self.parse_sub_expression_constraint()?);
                }
                self.reject_trailing_compound_operator("AND")?;
                Ok(ExpressionConstraint::And(items))
            }
            TokenKind::Or => {
                let mut items = vec![first];
                while matches!(self.peek().kind, TokenKind::Or) {
                    self.advance_boolean()?;
                    items.push(self.parse_sub_expression_constraint()?);
                }
                self.reject_trailing_compound_operator("OR")?;
                Ok(ExpressionConstraint::Or(items))
            }
            TokenKind::Minus => {
                self.advance_boolean()?;
                let second = self.parse_sub_expression_constraint()?;
                if matches!(
                    self.peek().kind,
                    TokenKind::And | TokenKind::Or | TokenKind::Minus
                ) {
                    return Err(EclError::ExclusionTakesTwoOperands {
                        pos: self.peek().pos,
                    });
                }
                Ok(ExpressionConstraint::Minus(
                    Box::new(first),
                    Box::new(second),
                ))
            }
            _ => Ok(first),
        }
    }

    /// After an `AND`/`OR` chain ends, a *different* compound operator
    /// immediately following needs parentheses to disambiguate (spec/10
    /// rule 5) — e.g. `A AND B OR C`.
    fn reject_trailing_compound_operator(&self, first_op: &'static str) -> Result<(), EclError> {
        let found = match &self.peek().kind {
            TokenKind::And => "AND",
            TokenKind::Or => "OR",
            TokenKind::Minus => "MINUS",
            _ => return Ok(()),
        };
        Err(EclError::MixedOperators {
            pos: self.peek().pos,
            first: first_op,
            found,
        })
    }

    /// `subExpressionConstraint := (simpleExpressionConstraint | memberOf |
    /// "(" expressionConstraint ")") *(conceptFilterConstraint)`, and the
    /// outer `refinedExpressionConstraint` alternative that wraps the
    /// *whole* `subExpressionConstraint` (spec/10's grammar). All three
    /// focus forms (parenthesized, `^ memberOf`, and a plain hierarchy
    /// expression) go through the same trailing `{{ }}`/`:` handling
    /// below — they aren't special-cased per branch, since neither piece
    /// of trailing syntax is specific to one focus shape.
    ///
    /// A trailing `.` is deliberately *not* consumed here.
    /// `dottedExpressionConstraint` sits one level up, in
    /// [`Self::parse_expression_constraint`], because
    /// `eclAttributeName = subExpressionConstraint`: if this function ate
    /// dots, the attribute name in `A . x . y` would swallow `. y` and
    /// the chain would associate right instead of left (spec/10 rule 15).
    fn parse_sub_expression_constraint(&mut self) -> Result<ExpressionConstraint, EclError> {
        self.enter_nesting()?;
        let result = self.parse_sub_expression_constraint_inner();
        self.exit_nesting();
        result
    }

    fn parse_sub_expression_constraint_inner(&mut self) -> Result<ExpressionConstraint, EclError> {
        let ((expr, allow_member_filter), height) = self.measured(Self::parse_operated_focus)?;
        self.parse_sub_expression_constraint_tail(expr, height, allow_member_filter)
    }

    /// The filters and refinement after a focus of the given `height`.
    fn parse_sub_expression_constraint_tail(
        &mut self,
        mut expr: ExpressionConstraint,
        mut height: u32,
        allow_member_filter: bool,
    ) -> Result<ExpressionConstraint, EclError> {
        // `*(ws (descriptionFilterConstraint / conceptFilterConstraint))`
        // — filters apply to the focus concept itself, before any `:`
        // refinement wraps the result (they're part of
        // subExpressionConstraint, not eclRefinement).
        while matches!(self.peek().kind, TokenKind::LBrace2) {
            let (filtered, filter_height) =
                self.measured(|parser| parser.parse_filter_constraint(expr, allow_member_filter))?;
            expr = filtered;
            height = self.wrap_chain_link(height.max(filter_height))?;
        }
        if matches!(self.peek().kind, TokenKind::Colon) {
            self.advance()?;
            let refinement = self.parse_refinement()?;
            return Ok(ExpressionConstraint::Refined {
                focus: Box::new(expr),
                refinement,
            });
        }
        Ok(expr)
    }

    /// `[constraintOperator ws] [refsetOperator ws] (eclFocusConcept /
    /// "(" ws expressionConstraint ws ")")` — the head of a
    /// `subExpressionConstraint`, before any trailing filters or
    /// refinement. Returns `(expr, allow_member_filter)`, where
    /// `allow_member_filter` is `true` only when the focus was an
    /// unparenthesized `^`/`^R` expression (spec/10 rule 18).
    ///
    /// The constraint operator is parsed *first* and applied to whatever
    /// follows, which is the official grammar's own order and the reason
    /// `< ^ X` means "the descendants of the members of X" rather than
    /// "the members of the descendants of X" — the latter is spelled
    /// `^ ( < X )` (spec/10 rule 16).
    fn parse_operated_focus(&mut self) -> Result<(ExpressionConstraint, bool), EclError> {
        let op = self.parse_optional_constraint_operator()?;

        // `refsetOperator = memberOf / refsetContainingAny`. `^R` lexes as
        // `Caret` then `ReverseFlag`, so the two share this branch.
        if matches!(self.peek().kind, TokenKind::Caret) {
            self.advance()?;
            let containing = matches!(self.peek().kind, TokenKind::ReverseFlag);
            if containing {
                let flag = self.advance()?;
                self.reject_separator_before(flag.pos, "an unbroken `^R`")?;
                let operand = self.parse_refset_operand()?;
                let expr = ExpressionConstraint::RefsetContaining { concepts: operand };
                return Ok((Self::apply_operator(op, expr), true));
            }
            let fields = if matches!(self.peek().kind, TokenKind::LBracket) {
                Some(self.parse_field_selection()?)
            } else {
                None
            };
            let operand = self.parse_refset_operand()?;
            let expr = match fields {
                Some(fields) => ExpressionConstraint::MemberFieldSelection {
                    fields,
                    refsets: operand,
                    filters: Vec::new(),
                },
                None => ExpressionConstraint::MemberOf { refsets: operand },
            };
            return Ok((Self::apply_operator(op, expr), true));
        }
        if matches!(self.peek().kind, TokenKind::LParen) {
            self.advance()?;
            let inner = self.parse_parenthesized_expression_constraint_tail()?;
            return Ok((Self::apply_operator(op, inner), false));
        }
        let expr = match op {
            // A hierarchy operator on a plain focus has its canonical,
            // compact representation inside `Simple`; wrapping it in
            // `Operated` as well would apply the operator twice.
            ConstraintOperator::Hierarchy(op) => {
                ExpressionConstraint::Simple(self.parse_focus_concept(op)?)
            }
            ConstraintOperator::None => {
                ExpressionConstraint::Simple(self.parse_focus_concept(HierarchyOp::SelfOnly)?)
            }
            ConstraintOperator::Top | ConstraintOperator::Bottom => {
                let inner =
                    ExpressionConstraint::Simple(self.parse_focus_concept(HierarchyOp::SelfOnly)?);
                Self::apply_operator(op, inner)
            }
        };
        Ok((expr, false))
    }

    /// Wraps `inner` in the constraint operator, if there was one.
    /// `SelfOnly` is the absence of an operator, not an operator that
    /// happens to be the identity, so it produces no node — otherwise
    /// every `^ X` in the AST would gain a redundant `Operated` layer.
    fn apply_operator(op: ConstraintOperator, inner: ExpressionConstraint) -> ExpressionConstraint {
        match op {
            ConstraintOperator::None => inner,
            ConstraintOperator::Hierarchy(op) => ExpressionConstraint::Operated {
                op,
                inner: Box::new(inner),
            },
            ConstraintOperator::Top => ExpressionConstraint::Top(Box::new(inner)),
            ConstraintOperator::Bottom => ExpressionConstraint::Bottom(Box::new(inner)),
        }
    }

    /// `"[" ws (wildCard / refsetFieldName *(ws "," ws refsetFieldName)) ws "]"`
    /// — the field selection of `memberOf` (`^ [A, B]`, `^ [*]`, spec/10).
    fn parse_field_selection(&mut self) -> Result<FieldSelection, EclError> {
        self.advance()?; // consume `[`
        if matches!(self.peek().kind, TokenKind::Star) {
            self.advance()?;
            self.expect(TokenKind::RBracket, "`]` after `*` in field selection")?;
            return Ok(FieldSelection::Wildcard);
        }
        let mut names = vec![self.parse_refset_field_name()?];
        while matches!(self.peek().kind, TokenKind::And) {
            self.advance()?;
            names.push(self.parse_refset_field_name()?);
        }
        self.expect(TokenKind::RBracket, "`]` after field selection")?;
        Ok(FieldSelection::Fields(names))
    }

    fn parse_refset_field_name(&mut self) -> Result<String, EclError> {
        let tok = self.advance()?;
        match tok.kind {
            TokenKind::Word(name) => Ok(name),
            TokenKind::ActiveKeyword => Ok("active".to_owned()),
            TokenKind::ModuleIdKeyword => Ok("moduleId".to_owned()),
            TokenKind::EffectiveTimeKeyword => Ok("effectiveTime".to_owned()),
            TokenKind::TypeIdKeyword => Ok("typeId".to_owned()),
            _ => Err(Self::unexpected(&tok, "a reference set field name")),
        }
    }

    /// The operand of `^`/`^R`: `eclFocusConcept / "("
    /// expressionConstraint ")"`, the same choice a plain focus takes.
    fn parse_refset_operand(&mut self) -> Result<RefsetOperand, EclError> {
        if matches!(self.peek().kind, TokenKind::LParen) {
            self.advance()?;
            let inner = self.parse_parenthesized_expression_constraint_tail()?;
            return Ok(RefsetOperand::Expression(Box::new(inner)));
        }
        if matches!(self.peek().kind, TokenKind::Star) {
            self.advance()?;
            return Ok(RefsetOperand::Wildcard);
        }
        if let TokenKind::AltIdentifier { scheme_alias, code } = self.peek().kind.clone() {
            let pos = self.peek().pos;
            self.advance()?;
            let (scheme_id, code, term) = self.finish_alt_identifier(pos, scheme_alias, code)?;
            return Ok(RefsetOperand::AlternateIdentifier {
                scheme_id,
                code,
                term,
            });
        }
        let (id, term) = self.parse_concept_reference()?;
        Ok(RefsetOperand::Id { id, term })
    }

    /// Parses one `{{ ... }}` filter constraint applied to `inner`.
    /// `conceptFilterConstraint` (`{{ C ... }}`), `descriptionFilterConstraint`
    /// (`{{ D ... }}`, or a bare `{{ ... }}` — the marker is optional and
    /// defaults to a description filter per the grammar), and
    /// `memberFilterConstraint` (`{{ M ... }}`) are all recognized here —
    /// but a member filter is legal only where the official grammar puts
    /// it: directly on `inner` when `inner` is a `^` (`MemberOf`) or `^R`
    /// (`RefsetContaining`) that hasn't yet been wrapped by a
    /// `constraintOperator`, or a *further* `{{ M }}` chained onto a
    /// previous one (spec/10 rule 18, `EclError::UnexpectedToken`
    /// otherwise — see [`Self::apply_member_filter`]).
    fn parse_filter_constraint(
        &mut self,
        inner: ExpressionConstraint,
        allow_member_filter: bool,
    ) -> Result<ExpressionConstraint, EclError> {
        let brace_pos = self.peek().pos;
        self.advance()?; // consume `{{`
        match &self.peek().kind {
            // `historySupplement = "{{" ws "+" ws historyProfileSuffix
            // ws "}}"` (spec/10 rule 21).
            TokenKind::Plus => {
                self.advance()?;
                self.parse_history_supplement(inner)
            }
            TokenKind::ConceptFilterMarker => {
                self.advance()?;
                let filters = self.parse_concept_filter_list()?;
                self.expect_closing_braces()?;
                Ok(ExpressionConstraint::ConceptFilter {
                    inner: Box::new(inner),
                    filters,
                })
            }
            TokenKind::DescriptionFilterMarker => {
                self.advance()?;
                self.parse_description_filter_tail(inner)
            }
            TokenKind::MemberFilterMarker => {
                self.advance()?;
                let filters = self.parse_member_filter_list()?;
                self.expect_closing_braces()?;
                Self::apply_member_filter(inner, filters, brace_pos, allow_member_filter)
            }
            // No marker: the grammar's `descriptionFilterConstraint` has
            // an *optional* `D`, so an unmarked block is a description
            // filter (spec/10) — not an error, and not a concept filter.
            _ => self.parse_description_filter_tail(inner),
        }
    }

    /// Parses a history supplement after its leading `{{ +` (spec/10
    /// rule 21), including the two closing braces.
    fn parse_history_supplement(
        &mut self,
        inner: ExpressionConstraint,
    ) -> Result<ExpressionConstraint, EclError> {
        let token = self.peek().clone();
        let TokenKind::Word(word) = &token.kind else {
            return Err(Self::unexpected(
                &token,
                "`HISTORY`, `HISTORY-MIN`, `HISTORY-MOD`, or `HISTORY-MAX`",
            ));
        };
        let profile = word.to_ascii_uppercase();
        self.advance()?;
        let supplement = match profile.as_str() {
            "HISTORY-MIN" => HistorySupplement::Minimum,
            "HISTORY-MOD" => HistorySupplement::Moderate,
            "HISTORY-MAX" => HistorySupplement::Maximum,
            "HISTORY" if matches!(self.peek().kind, TokenKind::LParen) => {
                self.advance()?;
                let refsets = self.parse_parenthesized_expression_constraint_tail()?;
                match refsets {
                    ExpressionConstraint::Simple(SimpleExpressionConstraint {
                        op: HierarchyOp::SelfOnly,
                        focus: FocusConcept::Wildcard,
                    }) => HistorySupplement::Maximum,
                    other => HistorySupplement::Refsets(Box::new(other)),
                }
            }
            "HISTORY" => HistorySupplement::Maximum,
            _ => {
                return Err(Self::unexpected(
                    &token,
                    "`HISTORY`, `HISTORY-MIN`, `HISTORY-MOD`, or `HISTORY-MAX`",
                ));
            }
        };
        self.expect_closing_braces()?;
        Ok(ExpressionConstraint::History {
            inner: Box::new(inner),
            supplement,
        })
    }

    /// Attaches a parsed `{{ M ... }}` filter list to whatever
    /// `parse_operated_focus` already built as `inner`.
    ///
    /// The official grammar recognizes `memberFilterConstraint` only
    /// inside `subExpressionConstraint`'s `refsetOperator` branch, before
    /// any `constraintOperator` wraps the result — see
    /// [`ExpressionConstraint::MemberFilter`]'s own doc for why. Since
    /// `parse_operated_focus` parses the `constraintOperator` *before*
    /// `^`'s operand and wraps immediately (rule 16: `< ^ X` is
    /// `Operated { op: <, inner: MemberOf { X } }` by the time this
    /// function runs), a `{{ M }}` reaching here through one or more
    /// `Operated` layers still means "filter member rows first, then
    /// apply the hierarchy operator" — so this recurses through
    /// `Operated` and rebuilds it around the filtered result, rather than
    /// wrapping outside it.
    ///
    /// `^R` (`RefsetContaining`) shares the same grammar branch as `^`,
    /// and — since `spec/10 rule 18` was extended to cover it — builds
    /// [`ExpressionConstraint::RefsetContainingFilter`] the same way this
    /// builds `MemberFilter`: a fresh `^R` becomes one, a further
    /// `{{ M }}` on an existing `RefsetContainingFilter` merges into it.
    /// Anything else (a plain focus, a `{{ C }}`/`{{ D }}` result, a
    /// parenthesized expression, …) is not a `memberFilterConstraint`
    /// position at all per the grammar — a syntax error, not a missing
    /// capability.
    fn apply_member_filter(
        mut inner: ExpressionConstraint,
        filters: Vec<MemberFilterKind>,
        brace_pos: usize,
        allow_member_filter: bool,
    ) -> Result<ExpressionConstraint, EclError> {
        enum Wrapper {
            Operated(HierarchyOp),
            Top,
            Bottom,
        }

        let mut wrappers = Vec::new();
        loop {
            match inner {
                ExpressionConstraint::Operated { op, inner: nested } => {
                    wrappers.push(Wrapper::Operated(op));
                    inner = *nested;
                }
                ExpressionConstraint::Top(nested) => {
                    wrappers.push(Wrapper::Top);
                    inner = *nested;
                }
                ExpressionConstraint::Bottom(nested) => {
                    wrappers.push(Wrapper::Bottom);
                    inner = *nested;
                }
                _ => break,
            }
        }

        let filtered = if allow_member_filter {
            match inner {
                ExpressionConstraint::MemberOf { refsets } => {
                    Some(ExpressionConstraint::MemberFilter { refsets, filters })
                }
                ExpressionConstraint::MemberFilter {
                    refsets,
                    filters: mut existing,
                } => {
                    existing.extend(filters);
                    Some(ExpressionConstraint::MemberFilter {
                        refsets,
                        filters: existing,
                    })
                }
                ExpressionConstraint::MemberFieldSelection {
                    fields,
                    refsets,
                    filters: mut existing,
                } => {
                    existing.extend(filters);
                    Some(ExpressionConstraint::MemberFieldSelection {
                        fields,
                        refsets,
                        filters: existing,
                    })
                }
                ExpressionConstraint::RefsetContaining { concepts } => {
                    Some(ExpressionConstraint::RefsetContainingFilter { concepts, filters })
                }
                ExpressionConstraint::RefsetContainingFilter {
                    concepts,
                    filters: mut existing,
                } => {
                    existing.extend(filters);
                    Some(ExpressionConstraint::RefsetContainingFilter {
                        concepts,
                        filters: existing,
                    })
                }
                _ => None,
            }
        } else {
            None
        };
        let mut filtered = filtered.ok_or_else(|| EclError::UnexpectedToken {
            pos: brace_pos,
            found: "`{{ M`".to_string(),
            expected: "`{{ M ... }}` directly after `^` or `^R`, per spec/10 rule 18",
        })?;

        for wrapper in wrappers.into_iter().rev() {
            filtered = match wrapper {
                Wrapper::Operated(op) => ExpressionConstraint::Operated {
                    op,
                    inner: Box::new(filtered),
                },
                Wrapper::Top => ExpressionConstraint::Top(Box::new(filtered)),
                Wrapper::Bottom => ExpressionConstraint::Bottom(Box::new(filtered)),
            };
        }
        Ok(filtered)
    }

    /// `memberFilter *(ws "," ws memberFilter)` — `,` lexes as
    /// `TokenKind::And`, the same alternate-AND-spelling token the
    /// concept/description filter lists use.
    fn parse_member_filter_list(&mut self) -> Result<Vec<MemberFilterKind>, EclError> {
        let mut filters = vec![self.parse_member_filter_kind()?];
        while matches!(self.peek().kind, TokenKind::And) {
            self.advance_boolean()?;
            filters.push(self.parse_member_filter_kind()?);
        }
        Ok(filters)
    }

    /// A single `memberFilter`: `moduleFilter`, `effectiveTimeFilter`, or
    /// `activeFilter` — three of the four grammar alternatives, already
    /// tokenized for `{{ C }}`, so no new lexer keywords were needed for
    /// them. The fourth, `memberFieldFilter`, is `refsetFieldName` —
    /// `1*alpha` in the official grammar, not a fixed keyword list, so it
    /// lexes as a plain `TokenKind::Word` (plus `typeId`, which already
    /// lexes as `TokenKind::TypeIdKeyword`) — and the thirty-eight
    /// spellings documented in `spec/10-ecl-member-filters.md`
    /// (spec/10 rule 18) are recognized here; any other word falls
    /// through to the generic "unexpected keyword"
    /// bucket rule 9 describes rather than being named. Concept-reference
    /// fields (`correlationId`, `mapCategoryId`, `targetComponentId`,
    /// `valueId`, `mrcmRuleRefsetId`, `attributeDescription`,
    /// `attributeType`, `descriptionFormat`, `domainId`, `ruleStrengthId`,
    /// `contentTypeId`, `typeId`) reuse `subExpressionConstraint`, string
    /// fields reuse `typedSearchTerm` sets, numeric fields reuse
    /// `parse_numeric_field_filter`, `grouped` uses `booleanValue`, and
    /// `sourceEffectiveTime`/`targetEffectiveTime` reuse
    /// `EffectiveTimeFilter`.
    fn parse_member_filter_kind(&mut self) -> Result<MemberFilterKind, EclError> {
        match &self.peek().kind {
            TokenKind::ModuleIdKeyword => {
                Ok(MemberFilterKind::Module(self.parse_reference_filter()?))
            }
            TokenKind::EffectiveTimeKeyword => {
                self.advance()?;
                let operator = self.parse_time_comparison_operator()?;
                let values = self.parse_time_value_set()?;
                Ok(MemberFilterKind::EffectiveTime(EffectiveTimeFilter {
                    operator,
                    values,
                }))
            }
            TokenKind::ActiveKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_active_value()?;
                Ok(MemberFilterKind::Active(ActiveFilter { negated, value }))
            }
            TokenKind::Word(word) if word == "mapTarget" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::MapTarget(TermFilter { negated, values }))
            }
            TokenKind::Word(word) if word == "correlationId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::CorrelationId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "mapGroup" => {
                self.advance()?;
                let filter = self.parse_numeric_field_filter()?;
                Ok(MemberFilterKind::MapGroup(filter))
            }
            TokenKind::Word(word) if word == "mapPriority" => {
                self.advance()?;
                let filter = self.parse_numeric_field_filter()?;
                Ok(MemberFilterKind::MapPriority(filter))
            }
            TokenKind::Word(word) if word == "mapRule" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::MapRule(TermFilter { negated, values }))
            }
            TokenKind::Word(word) if word == "mapAdvice" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::MapAdvice(TermFilter { negated, values }))
            }
            TokenKind::Word(word) if word == "mapCategoryId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::MapCategoryId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "targetComponentId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::TargetComponentId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "valueId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::ValueId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "owlExpression" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::OwlExpression(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "order" => {
                self.advance()?;
                let filter = self.parse_numeric_field_filter()?;
                Ok(MemberFilterKind::Order(filter))
            }
            TokenKind::Word(word) if word == "mrcmRuleRefsetId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::MrcmRuleRefsetId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "attributeDescription" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::AttributeDescription(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "attributeType" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::AttributeType(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "attributeOrder" => {
                self.advance()?;
                let filter = self.parse_numeric_field_filter()?;
                Ok(MemberFilterKind::AttributeOrder(filter))
            }
            TokenKind::Word(word) if word == "descriptionFormat" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::DescriptionFormat(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "descriptionLength" => {
                self.advance()?;
                let filter = self.parse_numeric_field_filter()?;
                Ok(MemberFilterKind::DescriptionLength(filter))
            }
            TokenKind::Word(word) if word == "domainConstraint" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::DomainConstraint(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "parentDomain" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::ParentDomain(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "proximalPrimitiveConstraint" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::ProximalPrimitiveConstraint(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "proximalPrimitiveRefinement" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::ProximalPrimitiveRefinement(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "domainTemplateForPrecoordination" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::DomainTemplateForPrecoordination(
                    TermFilter { negated, values },
                ))
            }
            TokenKind::Word(word) if word == "domainTemplateForPostcoordination" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::DomainTemplateForPostcoordination(
                    TermFilter { negated, values },
                ))
            }
            TokenKind::Word(word) if word == "guideURL" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::GuideUrl(TermFilter { negated, values }))
            }
            TokenKind::Word(word) if word == "domainId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::DomainId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "ruleStrengthId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::RuleStrengthId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "contentTypeId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::ContentTypeId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "grouped" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_boolean_field_value()?;
                Ok(MemberFilterKind::Grouped(BooleanFieldFilter {
                    negated,
                    value,
                }))
            }
            TokenKind::Word(word) if word == "attributeCardinality" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::AttributeCardinality(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "attributeInGroupCardinality" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::AttributeInGroupCardinality(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "sourceEffectiveTime" => {
                self.advance()?;
                let operator = self.parse_time_comparison_operator()?;
                let values = self.parse_time_value_set()?;
                Ok(MemberFilterKind::SourceEffectiveTime(EffectiveTimeFilter {
                    operator,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "targetEffectiveTime" => {
                self.advance()?;
                let operator = self.parse_time_comparison_operator()?;
                let values = self.parse_time_value_set()?;
                Ok(MemberFilterKind::TargetEffectiveTime(EffectiveTimeFilter {
                    operator,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "rangeConstraint" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::RangeConstraint(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "attributeRule" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::AttributeRule(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "languageDialectCode" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::LanguageDialectCode(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::Word(word) if word == "referencedMemberId" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::ReferencedMemberId(TermFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::TypeIdKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_sub_expression_constraint()?;
                Ok(MemberFilterKind::TypeId(ModuleFilter {
                    negated,
                    value: Box::new(value),
                }))
            }
            TokenKind::Word(word) if word == "value" => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(MemberFilterKind::Value(TermFilter { negated, values }))
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(
                    &tok,
                    "`moduleId`, `effectiveTime`, `active`, `mapTarget`, `correlationId`, `mapGroup`, `mapPriority`, `mapRule`, `mapAdvice`, `mapCategoryId`, `targetComponentId`, `valueId`, `owlExpression`, `order`, `mrcmRuleRefsetId`, `attributeDescription`, `attributeType`, `attributeOrder`, `descriptionFormat`, `descriptionLength`, `domainConstraint`, `parentDomain`, `proximalPrimitiveConstraint`, `proximalPrimitiveRefinement`, `domainTemplateForPrecoordination`, `domainTemplateForPostcoordination`, `guideURL`, `domainId`, `ruleStrengthId`, `contentTypeId`, `grouped`, `attributeCardinality`, `attributeInGroupCardinality`, `sourceEffectiveTime`, `targetEffectiveTime`, `rangeConstraint`, `attributeRule`, `languageDialectCode`, `referencedMemberId`, `typeId`, or `value`",
                ))
            }
        }
    }

    /// `numericComparisonOperator ws "#" numericValue` — a
    /// `memberFieldFilter` value form (spec/10 rule 18). Parses the full
    /// six-symbol `numericComparisonOperator` set directly, unlike
    /// `parse_attribute_comparison`'s split across two match arms — that
    /// split exists only because `=`/`!=` there must also disambiguate a
    /// string or expression comparison, an ambiguity `memberFieldFilter`
    /// never has once a specific numeric field name (`mapGroup`) has
    /// already selected this branch.
    fn parse_numeric_field_filter(&mut self) -> Result<NumericFieldFilter, EclError> {
        let operator = match &self.peek().kind {
            TokenKind::Eq => NumericComparisonOp::Eq,
            TokenKind::NotEq => NumericComparisonOp::NotEq,
            TokenKind::LtEq => NumericComparisonOp::Le,
            TokenKind::Lt => NumericComparisonOp::Lt,
            TokenKind::GtEq => NumericComparisonOp::Ge,
            TokenKind::Gt => NumericComparisonOp::Gt,
            _ => {
                let tok = self.peek().clone();
                return Err(Self::unexpected(&tok, "`=`, `!=`, `<=`, `<`, `>=`, or `>`"));
            }
        };
        self.advance()?;
        self.expect(TokenKind::Hash, "`#`")?;
        let value = self.parse_numeric_value()?;
        Ok(NumericFieldFilter { operator, value })
    }

    /// `activeValue = activeTrueValue / activeFalseValue / wildCard` —
    /// shared by concept, description, and member filters (spec/10 rule 11).
    fn parse_active_value(&mut self) -> Result<ActiveValue, EclError> {
        let value = match &self.peek().kind {
            TokenKind::True => ActiveValue::True,
            TokenKind::False => ActiveValue::False,
            TokenKind::Digits(s) if s == "1" => ActiveValue::True,
            TokenKind::Digits(s) if s == "0" => ActiveValue::False,
            TokenKind::Star => ActiveValue::Wildcard,
            _ => {
                let tok = self.peek().clone();
                return Err(Self::unexpected(&tok, "`true`, `false`, `1`, `0`, or `*`"));
            }
        };
        self.advance()?;
        Ok(value)
    }

    /// `booleanValue = true / false` — a `memberFieldFilter` value form
    /// (spec/10 rule 18), confirmed against the official ABNF. Reuses
    /// the same `TokenKind::True`/`TokenKind::False` tokens
    /// [`Self::parse_active_value`] consumes, without its digits or wildcard.
    fn parse_boolean_field_value(&mut self) -> Result<bool, EclError> {
        let value = match &self.peek().kind {
            TokenKind::True => true,
            TokenKind::False => false,
            _ => {
                let tok = self.peek().clone();
                return Err(Self::unexpected(&tok, "`true` or `false`"));
            }
        };
        self.advance()?;
        Ok(value)
    }

    /// `typedSearchTerm / typedSearchTermSet` — one quoted search term,
    /// optionally prefixed with its search type (`match:"heart"`), or a
    /// parenthesized set of them, each with its own prefix.
    ///
    /// The prefix is a `Word` followed by `:` — recognizable only here,
    /// which is the same reason language codes needed words to be tokens.
    fn parse_typed_search_term_set(&mut self) -> Result<Vec<SearchTerm>, EclError> {
        self.parse_value_or_set(Self::parse_typed_search_term)
    }

    /// One value or a nonempty parenthesized list separated by `mws`
    /// (spec/10 grammar). The callback consumes exactly one value.
    fn parse_value_or_set<T>(
        &mut self,
        parse_one: fn(&mut Self) -> Result<T, EclError>,
    ) -> Result<Vec<T>, EclError> {
        if !matches!(self.peek().kind, TokenKind::LParen) {
            return Ok(vec![parse_one(self)?]);
        }
        self.advance()?;
        let mut values = vec![parse_one(self)?];
        while !matches!(self.peek().kind, TokenKind::RParen) {
            self.require_separator()?;
            values.push(parse_one(self)?);
        }
        self.advance()?;
        Ok(values)
    }

    fn require_separator(&self) -> Result<(), EclError> {
        if self.lexer.has_separator_before(self.peek().pos) {
            Ok(())
        } else {
            Err(Self::unexpected(
                self.peek(),
                "whitespace or a comment before the next value",
            ))
        }
    }

    fn parse_typed_search_term(&mut self) -> Result<SearchTerm, EclError> {
        let search_type = match &self.peek().kind {
            TokenKind::Word(word) => {
                let word = word.to_ascii_lowercase();
                let ty = match word.as_str() {
                    "match" => SearchType::Match,
                    "wild" => SearchType::Wild,
                    "exact" => SearchType::Exact,
                    #[cfg(feature = "regex")]
                    "regex" => SearchType::Regex,
                    #[cfg(not(feature = "regex"))]
                    "regex" => {
                        return Err(EclError::NotYetImplemented {
                            pos: self.peek().pos,
                            feature: "`regex:` search terms (enable the opt-in `regex` Cargo \
                                      feature on `snomed-ecl`)",
                        })
                    }
                    _ => {
                        let tok = self.peek().clone();
                        return Err(Self::unexpected(&tok, "a search type or a quoted term"));
                    }
                };
                self.advance()?;
                self.expect(TokenKind::Colon, "`:` after a search type")?;
                ty
            }
            // No prefix: the grammar's default.
            _ => SearchType::Match,
        };
        let tok = self.advance()?;
        match tok.kind {
            // A wildcard pattern keeps its escapes: `\*` is not `*`.
            TokenKind::QuotedString(text) => {
                #[cfg(feature = "regex")]
                if search_type == SearchType::Regex {
                    if let Err(err) = regex::Regex::new(&text) {
                        return Err(EclError::InvalidRegex {
                            pos: tok.pos,
                            message: err.to_string(),
                        });
                    }
                }
                Ok(SearchTerm {
                    search_type,
                    text: if search_type == SearchType::Wild {
                        self.lexer.raw_string_body(tok.pos)
                    } else {
                        text
                    },
                })
            }
            _ => Err(Self::unexpected(&tok, "a quoted search term")),
        }
    }

    /// The body of a `{{ [D] ... }}` block, after any marker: a
    /// comma-separated `descriptionFilter` list and the closing braces.
    fn parse_description_filter_tail(
        &mut self,
        inner: ExpressionConstraint,
    ) -> Result<ExpressionConstraint, EclError> {
        let filters = self.parse_description_filter_list()?;
        self.expect_closing_braces()?;
        Ok(ExpressionConstraint::DescriptionFilter {
            inner: Box::new(inner),
            filters,
        })
    }

    /// `descriptionFilter *(ws "," ws descriptionFilter)` — `,` lexes as
    /// `TokenKind::And`, exactly as in the concept filter list.
    fn parse_description_filter_list(&mut self) -> Result<Vec<DescriptionFilterKind>, EclError> {
        let mut filters = vec![self.parse_description_filter_kind()?];
        while matches!(self.peek().kind, TokenKind::And) {
            self.advance_boolean()?;
            filters.push(self.parse_description_filter_kind()?);
        }
        Ok(filters)
    }

    /// A single implemented `descriptionFilter`, including dialect ids and
    /// official Appendix C aliases (spec/10 rule 14).
    fn parse_description_filter_kind(&mut self) -> Result<DescriptionFilterKind, EclError> {
        match &self.peek().kind {
            TokenKind::Word(word) if word.eq_ignore_ascii_case("id") => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_value_or_set(Self::parse_description_id)?;
                Ok(DescriptionFilterKind::Id { negated, values })
            }
            TokenKind::TermKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_typed_search_term_set()?;
                Ok(DescriptionFilterKind::Term(TermFilter { negated, values }))
            }
            TokenKind::TypeKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_description_type_set()?;
                Ok(DescriptionFilterKind::Type(TypeFilter { negated, values }))
            }
            TokenKind::DialectIdKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let dialects = self.parse_dialect_id_set()?;
                let acceptability = self.parse_acceptability_set()?;
                Ok(DescriptionFilterKind::Dialect(DialectFilter {
                    negated,
                    dialects,
                    acceptability,
                }))
            }
            TokenKind::DialectKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let dialects = self.parse_dialect_alias_set()?;
                let acceptability = self.parse_acceptability_set()?;
                Ok(DescriptionFilterKind::Dialect(DialectFilter {
                    negated,
                    dialects,
                    acceptability,
                }))
            }
            TokenKind::LanguageKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = self.parse_language_code_set()?;
                Ok(DescriptionFilterKind::Language(LanguageFilter {
                    negated,
                    values,
                }))
            }
            TokenKind::TypeIdKeyword => Ok(DescriptionFilterKind::TypeId(
                self.parse_reference_filter()?,
            )),
            TokenKind::ActiveKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_active_value()?;
                Ok(DescriptionFilterKind::Active(ActiveFilter {
                    negated,
                    value,
                }))
            }
            TokenKind::ModuleIdKeyword => Ok(DescriptionFilterKind::Module(
                self.parse_reference_filter()?,
            )),
            TokenKind::EffectiveTimeKeyword => {
                self.advance()?;
                let operator = self.parse_time_comparison_operator()?;
                let values = self.parse_time_value_set()?;
                Ok(DescriptionFilterKind::EffectiveTime(EffectiveTimeFilter {
                    operator,
                    values,
                }))
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(
                    &tok,
                    "`id`, `term`, `type`, `typeId`, `language`, `dialect`, `dialectId`, `active`, `moduleId`, or `effectiveTime`",
                ))
            }
        }
    }

    fn parse_description_id(&mut self) -> Result<SctId, EclError> {
        let pos = self.peek().pos;
        let id = self.parse_sctid()?;
        if id.component_type() != Some(ComponentType::Description) {
            return Err(EclError::UnexpectedToken {
                pos,
                found: id.to_string(),
                expected: "a description SCTID",
            });
        }
        Ok(id)
    }

    /// Published RF2 dates never match an unassigned time. Removing those
    /// operands preserves both any-match and none-match semantics (spec/10).
    fn parse_time_value_set(&mut self) -> Result<Vec<EffectiveTime>, EclError> {
        Ok(self
            .parse_value_or_set(Self::parse_time_value)?
            .into_iter()
            .flatten()
            .collect())
    }

    /// `eclConceptReference / dialectIdSet`. Each set entry can carry its
    /// own acceptability set; the caller parses the optional set applying
    /// to the whole dialect filter afterward.
    fn parse_dialect_id_set(&mut self) -> Result<Vec<DialectEntry>, EclError> {
        if !matches!(self.peek().kind, TokenKind::LParen) {
            let (refset_id, _term) = self.parse_concept_reference()?;
            return Ok(vec![DialectEntry {
                refset_id,
                acceptability: Vec::new(),
            }]);
        }

        self.advance()?;
        let mut dialects = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RParen) {
            if !dialects.is_empty() {
                self.require_separator()?;
            }
            let (refset_id, _term) = self.parse_concept_reference()?;
            let acceptability = self.parse_acceptability_set()?;
            dialects.push(DialectEntry {
                refset_id,
                acceptability,
            });
        }
        if dialects.is_empty() {
            let tok = self.peek().clone();
            return Err(Self::unexpected(&tok, "a dialect concept reference"));
        }
        self.expect(TokenKind::RParen, "`)`")?;
        Ok(dialects)
    }

    /// `dialectAlias / dialectAliasSet`, resolved through the official ECL
    /// Appendix C table (spec/10 rule 14). Each set entry may carry its own
    /// acceptability set; the caller parses the optional shared set.
    fn parse_dialect_alias_set(&mut self) -> Result<Vec<DialectEntry>, EclError> {
        let take_one = |parser: &mut Self| -> Result<DialectEntry, EclError> {
            let token = parser.advance()?;
            let TokenKind::Word(alias) = &token.kind else {
                return Err(Self::unexpected(&token, "a dialect alias"));
            };
            let lowercase = alias.to_ascii_lowercase();
            let Some((_, refset_id)) = DIALECT_ALIASES
                .iter()
                .find(|(known, _)| *known == lowercase)
            else {
                return Err(EclError::UnknownDialectAlias {
                    pos: token.pos,
                    alias: alias.clone(),
                });
            };
            Ok(DialectEntry {
                refset_id: *refset_id,
                acceptability: Vec::new(),
            })
        };

        if !matches!(self.peek().kind, TokenKind::LParen) {
            return Ok(vec![take_one(self)?]);
        }
        self.advance()?;
        let mut dialects = Vec::new();
        while !matches!(self.peek().kind, TokenKind::RParen) {
            if !dialects.is_empty() {
                self.require_separator()?;
            }
            let mut dialect = take_one(self)?;
            dialect.acceptability = self.parse_acceptability_set()?;
            dialects.push(dialect);
        }
        if dialects.is_empty() {
            let token = self.peek().clone();
            return Err(Self::unexpected(&token, "a dialect alias"));
        }
        self.expect(TokenKind::RParen, "`)`")?;
        Ok(dialects)
    }

    /// An optional `acceptabilitySet` following a dialect: `(preferred)`,
    /// `(preferred acceptable)`, an explicit concept-reference set, or
    /// absent for "any acceptability".
    ///
    /// No lookahead is needed to spot it, unlike `concreteStringSet`: a
    /// filter is followed only by `,` or `}}`, so a `(` in this position
    /// can be nothing else.
    fn parse_acceptability_set(&mut self) -> Result<Vec<AcceptabilityValue>, EclError> {
        if !matches!(self.peek().kind, TokenKind::LParen) {
            return Ok(Vec::new());
        }
        self.advance()?; // `(`
        let values = match &self.peek().kind {
            TokenKind::PreferredToken | TokenKind::AcceptableToken => {
                let mut values = vec![self.parse_acceptability_token()?];
                while !matches!(self.peek().kind, TokenKind::RParen) {
                    values.push(self.parse_acceptability_token()?);
                }
                values
            }
            TokenKind::Digits(_) => {
                let (first, _term) = self.parse_concept_reference()?;
                let mut values = vec![AcceptabilityValue::Concept(first)];
                while !matches!(self.peek().kind, TokenKind::RParen) {
                    self.require_separator()?;
                    let (id, _term) = self.parse_concept_reference()?;
                    values.push(AcceptabilityValue::Concept(id));
                }
                values
            }
            _ => {
                // `dialectId = X ()` says nothing; the grammar requires at
                // least one token or concept reference, and silently reading
                // it as "any" would accept a query that means nothing.
                let tok = self.peek().clone();
                return Err(Self::unexpected(
                    &tok,
                    "`preferred`, `acceptable`, or an acceptability concept reference",
                ));
            }
        };
        self.advance()?; // `)`
        Ok(values)
    }

    fn parse_acceptability_token(&mut self) -> Result<AcceptabilityValue, EclError> {
        let value = match &self.peek().kind {
            TokenKind::PreferredToken => AcceptabilityValue::Preferred,
            TokenKind::AcceptableToken => AcceptabilityValue::Acceptable,
            _ => {
                let tok = self.peek().clone();
                return Err(Self::unexpected(&tok, "`preferred` or `acceptable`"));
            }
        };
        self.advance()?;
        Ok(value)
    }

    /// `languageCode / languageCodeSet` — one bare code (`en`), or a
    /// parenthesized set. Each value is two ASCII letters (spec/10).
    fn parse_language_code_set(&mut self) -> Result<Vec<String>, EclError> {
        let take_one = |p: &mut Self| -> Result<String, EclError> {
            let tok = p.advance()?;
            match &tok.kind {
                TokenKind::Word(code)
                    if code.len() == 2 && code.bytes().all(|byte| byte.is_ascii_alphabetic()) =>
                {
                    Ok(code.to_ascii_lowercase())
                }
                // The two-letter code for Odia also spells the OR operator.
                TokenKind::Or => Ok("or".to_owned()),
                _ => Err(Self::unexpected(&tok, "a two-letter language code")),
            }
        };
        if matches!(self.peek().kind, TokenKind::LParen) {
            self.advance()?;
            let mut values = vec![take_one(self)?];
            while !matches!(self.peek().kind, TokenKind::RParen) {
                values.push(take_one(self)?);
            }
            self.expect(TokenKind::RParen, "`)`")?;
            Ok(values)
        } else {
            Ok(vec![take_one(self)?])
        }
    }

    /// `typeToken / typeTokenSet` — one `fsn`/`syn`/`def`, or a
    /// parenthesized set of them, OR'd.
    fn parse_description_type_set(&mut self) -> Result<Vec<DescriptionTypeValue>, EclError> {
        if matches!(self.peek().kind, TokenKind::LParen) {
            self.advance()?;
            let mut values = vec![self.parse_description_type_token()?];
            while !matches!(self.peek().kind, TokenKind::RParen) {
                values.push(self.parse_description_type_token()?);
            }
            self.expect(TokenKind::RParen, "`)`")?;
            Ok(values)
        } else {
            Ok(vec![self.parse_description_type_token()?])
        }
    }

    fn parse_description_type_token(&mut self) -> Result<DescriptionTypeValue, EclError> {
        let value = match &self.peek().kind {
            TokenKind::FsnToken => DescriptionTypeValue::Fsn,
            TokenKind::SynToken => DescriptionTypeValue::Synonym,
            TokenKind::DefToken => DescriptionTypeValue::Definition,
            _ => {
                let tok = self.peek().clone();
                return Err(Self::unexpected(&tok, "`fsn`, `syn`, or `def`"));
            }
        };
        self.advance()?;
        Ok(value)
    }

    /// `conceptFilter *(ws "," ws conceptFilter)` — `,` lexes as
    /// `TokenKind::And` (the same alternate-AND-spelling token used at
    /// expression/refinement level), so no new separator token is needed.
    fn parse_concept_filter_list(&mut self) -> Result<Vec<ConceptFilterKind>, EclError> {
        let mut filters = vec![self.parse_concept_filter_kind()?];
        while matches!(self.peek().kind, TokenKind::And) {
            self.advance_boolean()?;
            filters.push(self.parse_concept_filter_kind()?);
        }
        Ok(filters)
    }

    /// A single `conceptFilter`: `activeFilter`,
    /// `definitionStatusTokenFilter`, `definitionStatusIdFilter`,
    /// `moduleFilter` (`subExpressionConstraint` form), or
    /// `effectiveTimeFilter` — spec/10's five implemented kinds.
    fn parse_concept_filter_kind(&mut self) -> Result<ConceptFilterKind, EclError> {
        match &self.peek().kind {
            TokenKind::ActiveKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let value = self.parse_active_value()?;
                Ok(ConceptFilterKind::Active(ActiveFilter { negated, value }))
            }
            TokenKind::DefinitionStatusKeyword => {
                self.advance()?;
                let negated = self.parse_boolean_comparison_operator()?;
                let values = match &self.peek().kind {
                    TokenKind::PrimitiveToken | TokenKind::DefinedToken => {
                        vec![self.parse_definition_status_token()?]
                    }
                    TokenKind::LParen => {
                        self.advance()?;
                        let mut values = vec![self.parse_definition_status_token()?];
                        while matches!(
                            self.peek().kind,
                            TokenKind::PrimitiveToken | TokenKind::DefinedToken
                        ) {
                            values.push(self.parse_definition_status_token()?);
                        }
                        self.expect(TokenKind::RParen, "`)`")?;
                        values
                    }
                    _ => {
                        let tok = self.peek().clone();
                        return Err(Self::unexpected(&tok, "`primitive`, `defined`, or `(`"));
                    }
                };
                Ok(ConceptFilterKind::DefinitionStatus(
                    DefinitionStatusFilter { negated, values },
                ))
            }
            TokenKind::DefinitionStatusIdKeyword => Ok(ConceptFilterKind::DefinitionStatusId(
                self.parse_reference_filter()?,
            )),
            TokenKind::ModuleIdKeyword => {
                Ok(ConceptFilterKind::Module(self.parse_reference_filter()?))
            }
            TokenKind::EffectiveTimeKeyword => {
                self.advance()?;
                let operator = self.parse_time_comparison_operator()?;
                let values = self.parse_time_value_set()?;
                Ok(ConceptFilterKind::EffectiveTime(EffectiveTimeFilter {
                    operator,
                    values,
                }))
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(
                    &tok,
                    "a supported concept filter (`active`, `definitionStatus`, `definitionStatusId`, `moduleId`, `effectiveTime`)",
                ))
            }
        }
    }

    /// `timeComparisonOperator = "=" / "!=" / "<=" / "<" / ">=" / ">"`.
    fn parse_time_comparison_operator(&mut self) -> Result<TimeComparisonOp, EclError> {
        match &self.peek().kind {
            TokenKind::Eq => {
                self.advance()?;
                Ok(TimeComparisonOp::Eq)
            }
            TokenKind::NotEq => {
                self.advance()?;
                Ok(TimeComparisonOp::NotEq)
            }
            TokenKind::LtEq => {
                self.advance()?;
                Ok(TimeComparisonOp::Le)
            }
            TokenKind::Lt => {
                self.advance()?;
                Ok(TimeComparisonOp::Lt)
            }
            TokenKind::GtEq => {
                self.advance()?;
                Ok(TimeComparisonOp::Ge)
            }
            TokenKind::Gt => {
                self.advance()?;
                Ok(TimeComparisonOp::Gt)
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(&tok, "`=`, `!=`, `<=`, `<`, `>=`, or `>`"))
            }
        }
    }

    /// `timeValue = QM [ year month day ] QM` — a quoted `YYYYMMDD` date,
    /// validated the same way RF2 `effectiveTime` columns are (spec/09).
    fn parse_time_value(&mut self) -> Result<Option<EffectiveTime>, EclError> {
        let tok = self.peek().clone();
        let TokenKind::QuotedString(s) = &tok.kind else {
            return Err(EclError::UnexpectedToken {
                pos: tok.pos,
                found: describe(&tok.kind),
                expected: "a quoted `\"YYYYMMDD\"` date",
            });
        };
        let value = if s.is_empty() {
            None
        } else {
            Some(
                EffectiveTime::parse(s).map_err(|source| EclError::InvalidEffectiveTime {
                    pos: tok.pos,
                    source,
                })?,
            )
        };
        self.advance()?;
        Ok(value)
    }

    /// `booleanComparisonOperator = "=" / "!="`, returning `true` for `!=`.
    fn parse_boolean_comparison_operator(&mut self) -> Result<bool, EclError> {
        match &self.peek().kind {
            TokenKind::Eq => {
                self.advance()?;
                Ok(false)
            }
            TokenKind::NotEq => {
                self.advance()?;
                Ok(true)
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(&tok, "`=` or `!=`"))
            }
        }
    }

    fn parse_definition_status_token(&mut self) -> Result<DefinitionStatusValue, EclError> {
        match &self.peek().kind {
            TokenKind::PrimitiveToken => {
                self.advance()?;
                Ok(DefinitionStatusValue::Primitive)
            }
            TokenKind::DefinedToken => {
                self.advance()?;
                Ok(DefinitionStatusValue::Defined)
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(&tok, "`primitive` or `defined`"))
            }
        }
    }

    /// Parses an ID filter whose grammar allows a subexpression or a
    /// complete concept-reference set. Lower the set to the same AST as
    /// an explicit disjunction (spec/10).
    fn parse_reference_filter(&mut self) -> Result<ModuleFilter, EclError> {
        self.advance()?;
        let negated = self.parse_boolean_comparison_operator()?;
        let set_start = if matches!(self.peek().kind, TokenKind::LParen) {
            self.lexer.take_concept_reference_set_start()?
        } else {
            None
        };
        let value = if let Some(first) = set_start {
            self.current = first;
            let mut items = Vec::new();
            loop {
                items.push(ExpressionConstraint::Simple(
                    self.parse_focus_concept(HierarchyOp::SelfOnly)?,
                ));
                if !matches!(self.peek().kind, TokenKind::Digits(_)) {
                    break;
                }
                if !self.lexer.has_separator_before(self.peek().pos) {
                    return Err(Self::unexpected(
                        self.peek(),
                        "whitespace or a comment before the next concept reference",
                    ));
                }
            }
            self.expect(TokenKind::RParen, "`)`")?;
            ExpressionConstraint::Or(items)
        } else {
            self.parse_sub_expression_constraint()?
        };
        Ok(ModuleFilter {
            negated,
            value: Box::new(value),
        })
    }

    /// Parses `expressionConstraint ")"` — the part of a parenthesized
    /// `subExpressionConstraint` after its opening `(` has already been
    /// consumed by the caller. Factored out so [`Self::parse_attribute_comparison`]
    /// can consume `(` itself first (to peek at what follows and decide
    /// between this and a `concreteStringSet`) and still reuse this body.
    fn parse_parenthesized_expression_constraint_tail(
        &mut self,
    ) -> Result<ExpressionConstraint, EclError> {
        let inner = self.parse_expression_constraint()?;
        self.expect(TokenKind::RParen, "`)`")?;
        Ok(inner)
    }

    /// `subRefinement (("AND" | "OR") subRefinement)*` — only AND or only
    /// OR at one level (no `MINUS` at refinement level; the official
    /// grammar's `eclRefinement` doesn't define one — spec/10).
    fn parse_refinement(&mut self) -> Result<RefinementConstraint, EclError> {
        let first = self.parse_sub_refinement()?;

        match &self.peek().kind {
            TokenKind::And => {
                let mut items = vec![first];
                while matches!(self.peek().kind, TokenKind::And) {
                    self.advance_boolean()?;
                    items.push(self.parse_sub_refinement()?);
                }
                self.reject_trailing_refinement_operator("AND")?;
                Ok(RefinementConstraint::And(items))
            }
            TokenKind::Or => {
                let mut items = vec![first];
                while matches!(self.peek().kind, TokenKind::Or) {
                    self.advance_boolean()?;
                    items.push(self.parse_sub_refinement()?);
                }
                self.reject_trailing_refinement_operator("OR")?;
                Ok(RefinementConstraint::Or(items))
            }
            _ => Ok(first),
        }
    }

    fn reject_trailing_refinement_operator(&self, first_op: &'static str) -> Result<(), EclError> {
        let found = match &self.peek().kind {
            TokenKind::And => "AND",
            TokenKind::Or => "OR",
            _ => return Ok(()),
        };
        Err(EclError::MixedOperators {
            pos: self.peek().pos,
            first: first_op,
            found,
        })
    }

    /// `eclAttributeSet / eclAttributeGroup / "(" eclRefinement ")"`. A
    /// leading `[cardinality]` is shared by the group and plain-attribute
    /// shapes (the lexer only tells us `{` follows *after* the cardinality
    /// is already consumed, since it has one token of lookahead), so it's
    /// parsed once here and handed to whichever shape follows.
    fn parse_sub_refinement(&mut self) -> Result<RefinementConstraint, EclError> {
        self.enter_nesting()?;
        let result = self.parse_sub_refinement_inner();
        self.exit_nesting();
        result
    }

    fn parse_sub_refinement_inner(&mut self) -> Result<RefinementConstraint, EclError> {
        if matches!(self.peek().kind, TokenKind::LParen) && !self.lexer.parenthesis_holds_a_name() {
            self.advance()?;
            let inner = self.parse_refinement()?;
            self.expect(TokenKind::RParen, "`)`")?;
            return Ok(inner);
        }

        let cardinality = self.parse_optional_cardinality()?;

        if matches!(self.peek().kind, TokenKind::LBrace) {
            self.advance()?;
            let attributes = self.parse_attribute_set()?;
            self.expect(TokenKind::RBrace, "`}`")?;
            return Ok(RefinementConstraint::Group(AttributeGroup {
                // RCA-IN-3: absent only; ECL grammar default cardinality `[1..*]` when none is written (spec/10 rule 7).
                cardinality: cardinality.unwrap_or(Cardinality { min: 1, max: None }),
                attributes: Box::new(attributes),
            }));
        }

        Ok(RefinementConstraint::Attribute(
            self.parse_attribute_constraint(cardinality)?,
        ))
    }

    /// `eclAttributeSet = subAttributeSet [conjunctionAttributeSet /
    /// disjunctionAttributeSet]` — the body of an attribute group
    /// (spec/10). Structurally mirrors [`Self::parse_refinement`], minus
    /// the `eclAttributeGroup` alternative: the official grammar never
    /// nests a group inside a group.
    fn parse_attribute_set(&mut self) -> Result<RefinementConstraint, EclError> {
        let first = self.parse_sub_attribute_set()?;

        match &self.peek().kind {
            TokenKind::And => {
                let mut items = vec![first];
                while matches!(self.peek().kind, TokenKind::And) {
                    self.advance_boolean()?;
                    items.push(self.parse_sub_attribute_set()?);
                }
                self.reject_trailing_refinement_operator("AND")?;
                Ok(RefinementConstraint::And(items))
            }
            TokenKind::Or => {
                let mut items = vec![first];
                while matches!(self.peek().kind, TokenKind::Or) {
                    self.advance_boolean()?;
                    items.push(self.parse_sub_attribute_set()?);
                }
                self.reject_trailing_refinement_operator("OR")?;
                Ok(RefinementConstraint::Or(items))
            }
            _ => Ok(first),
        }
    }

    /// `subAttributeSet = eclAttribute / "(" eclAttributeSet ")"`.
    fn parse_sub_attribute_set(&mut self) -> Result<RefinementConstraint, EclError> {
        self.enter_nesting()?;
        let result = self.parse_sub_attribute_set_inner();
        self.exit_nesting();
        result
    }

    fn parse_sub_attribute_set_inner(&mut self) -> Result<RefinementConstraint, EclError> {
        if matches!(self.peek().kind, TokenKind::LParen) && !self.lexer.parenthesis_holds_a_name() {
            self.advance()?;
            let inner = self.parse_attribute_set()?;
            self.expect(TokenKind::RParen, "`)`")?;
            return Ok(inner);
        }
        let cardinality = self.parse_optional_cardinality()?;
        Ok(RefinementConstraint::Attribute(
            self.parse_attribute_constraint(cardinality)?,
        ))
    }

    fn parse_optional_cardinality(&mut self) -> Result<Option<Cardinality>, EclError> {
        if matches!(self.peek().kind, TokenKind::LBracket) {
            Ok(Some(self.parse_cardinality()?))
        } else {
            Ok(None)
        }
    }

    /// `"[" minValue ".." maxValue "]"`; `maxValue` is a non-negative
    /// integer or `*` (unbounded — `many` in the official grammar).
    fn parse_cardinality(&mut self) -> Result<Cardinality, EclError> {
        let open_pos = self.peek().pos;
        self.expect(TokenKind::LBracket, "`[`")?;
        let min = self.parse_nonneg_integer()?;
        self.expect(TokenKind::DotDot, "`..`")?;
        let max = if matches!(self.peek().kind, TokenKind::Star) {
            self.advance()?;
            None
        } else {
            Some(self.parse_nonneg_integer()?)
        };
        self.expect(TokenKind::RBracket, "`]`")?;
        // RCA-IN-2: a minimum above the maximum can never match; reject it.
        if let Some(max) = max.filter(|&m| min > m) {
            return Err(EclError::InvalidCardinality {
                pos: open_pos,
                min,
                max,
            });
        }
        Ok(Cardinality { min, max })
    }

    fn parse_nonneg_integer(&mut self) -> Result<u32, EclError> {
        let tok = self.advance()?;
        match tok.kind {
            // The grammar's `nonNegativeIntegerValue` has no leading zero.
            TokenKind::Digits(s) if s.len() > 1 && s.starts_with('0') => {
                Err(EclError::UnexpectedToken {
                    pos: tok.pos,
                    found: format!("`{s}`"),
                    expected: "a cardinality bound without a leading zero",
                })
            }
            TokenKind::Digits(s) => s.parse::<u32>().map_err(|_| EclError::UnexpectedToken {
                pos: tok.pos,
                found: format!("`{s}`"),
                expected: "a cardinality bound that fits in a 32-bit integer",
            }),
            other => Err(EclError::UnexpectedToken {
                pos: tok.pos,
                found: describe(&other),
                expected: "a cardinality bound (digits)",
            }),
        }
    }

    /// `[reverseFlag] attributeName (comparison)`. `cardinality` is
    /// pre-parsed by the caller (see [`Self::parse_sub_refinement`]).
    fn parse_attribute_constraint(
        &mut self,
        cardinality: Option<Cardinality>,
    ) -> Result<AttributeConstraint, EclError> {
        let reverse_pos = if matches!(self.peek().kind, TokenKind::ReverseFlag) {
            let pos = self.peek().pos;
            self.advance()?;
            Some(pos)
        } else {
            None
        };
        let reverse = reverse_pos.is_some();
        // `eclAttributeName = subExpressionConstraint` per the official
        // grammar — any hierarchy expression, not just a plain concept
        // reference (spec/10). Reuses the same parser entry point a
        // top-level focus concept uses; nothing about that function
        // assumes it's parsing a query root rather than an attribute
        // name.
        let attribute = self.parse_sub_expression_constraint()?;
        let comparison = self.parse_attribute_comparison()?;
        if let Some(pos) = reverse_pos {
            if !matches!(comparison, AttributeComparison::Expression { .. }) {
                // Grammatically legal (reverseFlag precedes the whole
                // comparison choice, not just the expression form) but
                // semantically empty: a concrete value has no "other
                // concept" for R to reverse the source/destination roles
                // of. Rejected explicitly rather than silently evaluating
                // to an empty/wrong result.
                return Err(EclError::NotYetImplemented {
                    pos,
                    feature: "`R` combined with a numeric or string concrete value comparison",
                });
            }
        }
        Ok(AttributeConstraint {
            attribute: Box::new(attribute),
            // RCA-IN-3: absent only; ECL grammar default cardinality `[1..*]` when none is written (spec/10 rule 7).
            cardinality: cardinality.unwrap_or(Cardinality { min: 1, max: None }),
            reverse,
            comparison,
        })
    }

    /// `(expressionComparisonOperator subExpressionConstraint) /
    /// (numericComparisonOperator "#" numericValue) / (stringComparisonOperator
    /// (concreteString / concreteStringSet))` — spec/10. Disambiguating a
    /// `concreteStringSet` (`("a" "b")`, an OR'd set of strings) from a
    /// parenthesized `subExpressionConstraint` (which also starts with `(`
    /// right after `=`/`!=`) doesn't need real backtracking: once `(` is
    /// consumed, the very next token settles it — a `concreteStringSet`
    /// always starts with a `concreteString`, and a parenthesized
    /// expression never does (its first token is a hierarchy prefix, an
    /// SCTID, `*`, or `^`). Boolean comparisons remain entirely out of
    /// scope: `ConcreteValue` has no boolean variant (see
    /// `AttributeComparison`'s own doc).
    fn parse_attribute_comparison(&mut self) -> Result<AttributeComparison, EclError> {
        match &self.peek().kind {
            TokenKind::LtEq => self.parse_ordered_numeric_attribute(NumericComparisonOp::Le),
            TokenKind::Lt => self.parse_ordered_numeric_attribute(NumericComparisonOp::Lt),
            TokenKind::GtEq => self.parse_ordered_numeric_attribute(NumericComparisonOp::Ge),
            TokenKind::Gt => self.parse_ordered_numeric_attribute(NumericComparisonOp::Gt),
            TokenKind::Eq | TokenKind::NotEq => {
                let negated = matches!(self.peek().kind, TokenKind::NotEq);
                self.advance()?;
                match &self.peek().kind {
                    TokenKind::Hash => {
                        self.advance()?;
                        let value = self.parse_numeric_value()?;
                        let operator = if negated {
                            NumericComparisonOp::NotEq
                        } else {
                            NumericComparisonOp::Eq
                        };
                        Ok(AttributeComparison::Numeric { operator, value })
                    }
                    TokenKind::QuotedString(s) => {
                        let s = s.clone();
                        self.advance()?;
                        Ok(AttributeComparison::String {
                            negated,
                            values: vec![s],
                        })
                    }
                    TokenKind::True | TokenKind::False => Err(EclError::NotYetImplemented {
                        pos: self.peek().pos,
                        feature: "boolean concrete value comparisons",
                    }),
                    TokenKind::LParen => {
                        self.advance()?;
                        if matches!(self.peek().kind, TokenKind::QuotedString(_)) {
                            let mut values = Vec::new();
                            while let TokenKind::QuotedString(s) = &self.peek().kind {
                                if !values.is_empty() {
                                    self.require_separator()?;
                                }
                                let s = s.clone();
                                self.advance()?;
                                values.push(s);
                            }
                            self.expect(TokenKind::RParen, "`)`")?;
                            Ok(AttributeComparison::String { negated, values })
                        } else {
                            let (value, height) = self
                                .measured(Self::parse_parenthesized_expression_constraint_tail)?;
                            let value =
                                self.parse_sub_expression_constraint_tail(value, height, false)?;
                            Ok(AttributeComparison::Expression {
                                negated,
                                value: Box::new(value),
                            })
                        }
                    }
                    _ => {
                        let value = self.parse_sub_expression_constraint()?;
                        Ok(AttributeComparison::Expression {
                            negated,
                            value: Box::new(value),
                        })
                    }
                }
            }
            _ => {
                let tok = self.peek().clone();
                Err(Self::unexpected(&tok, "`=`, `!=`, `<=`, `<`, `>=`, or `>`"))
            }
        }
    }

    fn parse_ordered_numeric_attribute(
        &mut self,
        operator: NumericComparisonOp,
    ) -> Result<AttributeComparison, EclError> {
        self.advance()?;
        self.expect(TokenKind::Hash, "`#`")?;
        let value = self.parse_numeric_value()?;
        Ok(AttributeComparison::Numeric { operator, value })
    }

    /// The `}}` that closes a filter or history block is one terminal, so no
    /// space or comment may split it.
    fn expect_closing_braces(&mut self) -> Result<(), EclError> {
        self.expect(TokenKind::RBrace, "`}`")?;
        let second = self.peek().pos;
        self.expect(TokenKind::RBrace, "`}`")?;
        self.reject_separator_before(second, "an unbroken `}}`")
    }

    /// The ABNF requires mws after a word operator. Check here because
    /// "or" in a language filter is a code and can precede a closing delimiter.
    fn advance_boolean(&mut self) -> Result<(), EclError> {
        let op = self.advance()?;
        if !self.lexer.is_comma(op.pos) && !self.lexer.has_separator_before(self.peek().pos) {
            return Err(Self::unexpected(
                self.peek(),
                "whitespace or a comment after a Boolean operator",
            ));
        }
        Ok(())
    }

    fn reject_separator_before(&self, pos: usize, expected: &'static str) -> Result<(), EclError> {
        if self.lexer.has_separator_before(pos) {
            return Err(EclError::UnexpectedToken {
                pos,
                found: "a space or comment".to_string(),
                expected,
            });
        }
        Ok(())
    }

    /// Consumes the next token of a literal that `#` opened, which no space
    /// or comment may break (spec/10, `numericValue`).
    fn advance_unbroken(&mut self) -> Result<Token, EclError> {
        let tok = self.advance()?;
        self.reject_separator_before(tok.pos, "an unbroken numeric value")?;
        Ok(tok)
    }

    /// `["-" / "+"] (decimalValue / integerValue)` — the literal is kept
    /// exactly as written (sign included, if any), matching
    /// `ConcreteValue::Number`'s own "preserve precision and trailing
    /// zeros" convention.
    fn parse_numeric_value(&mut self) -> Result<String, EclError> {
        let mut s = String::new();
        match &self.peek().kind {
            TokenKind::Dash => {
                self.advance_unbroken()?;
                s.push('-');
            }
            TokenKind::Plus => {
                self.advance_unbroken()?;
                s.push('+');
            }
            _ => {}
        }
        let tok = self.advance_unbroken()?;
        match tok.kind {
            // `integerValue = digitNonZero *digit / zero`.
            TokenKind::Digits(d) if d.len() > 1 && d.starts_with('0') => {
                return Err(EclError::UnexpectedToken {
                    pos: tok.pos,
                    found: format!("`{d}`"),
                    expected: "a number without a leading zero",
                })
            }
            TokenKind::Digits(d) => s.push_str(&d),
            other => {
                return Err(EclError::UnexpectedToken {
                    pos: tok.pos,
                    found: describe(&other),
                    expected: "a numeric value",
                })
            }
        }
        if matches!(self.peek().kind, TokenKind::Dot) {
            self.advance_unbroken()?;
            s.push('.');
            let tok = self.advance_unbroken()?;
            match tok.kind {
                TokenKind::Digits(d) => s.push_str(&d),
                other => {
                    return Err(EclError::UnexpectedToken {
                        pos: tok.pos,
                        found: describe(&other),
                        expected: "digits after `.`",
                    })
                }
            }
        }
        Ok(s)
    }

    /// `[constraintOperator ws]` — `HierarchyOp::SelfOnly` when absent.
    fn parse_optional_constraint_operator(&mut self) -> Result<ConstraintOperator, EclError> {
        let op = match &self.peek().kind {
            TokenKind::LtLtBang => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::ChildOrSelfOf)
            }
            TokenKind::LtLt => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::DescendantOrSelfOf)
            }
            TokenKind::LtBang => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::ChildOf)
            }
            TokenKind::Lt => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::DescendantOf)
            }
            TokenKind::GtGtBang => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::ParentOrSelfOf)
            }
            TokenKind::GtGt => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::AncestorOrSelfOf)
            }
            TokenKind::GtBang => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::ParentOf)
            }
            TokenKind::Gt => {
                self.advance()?;
                ConstraintOperator::Hierarchy(HierarchyOp::AncestorOf)
            }
            TokenKind::Top => {
                self.advance()?;
                ConstraintOperator::Top
            }
            TokenKind::Bottom => {
                self.advance()?;
                ConstraintOperator::Bottom
            }
            _ => ConstraintOperator::None,
        };
        Ok(op)
    }

    /// `eclFocusConcept = eclConceptReference / wildCard / altIdentifier`,
    /// carrying the constraint operator its caller already parsed.
    fn parse_focus_concept(
        &mut self,
        op: HierarchyOp,
    ) -> Result<SimpleExpressionConstraint, EclError> {
        if matches!(self.peek().kind, TokenKind::Star) {
            // `< *`, `<< *`, etc. are valid per the official grammar
            // (`eclFocusConcept` includes `wildCard` alongside a concept
            // reference) — evaluated in eval.rs.
            self.advance()?;
            return Ok(SimpleExpressionConstraint {
                op,
                focus: FocusConcept::Wildcard,
            });
        }

        if let TokenKind::AltIdentifier { scheme_alias, code } = self.peek().kind.clone() {
            let pos = self.peek().pos;
            self.advance()?;
            let (scheme_id, code, term) = self.finish_alt_identifier(pos, scheme_alias, code)?;
            return Ok(SimpleExpressionConstraint {
                op,
                focus: FocusConcept::AlternateIdentifier {
                    scheme_id,
                    code,
                    term,
                },
            });
        }

        let (id, term) = self.parse_concept_reference()?;
        Ok(SimpleExpressionConstraint {
            op,
            focus: FocusConcept::Concept { id, term },
        })
    }

    fn finish_alt_identifier(
        &mut self,
        pos: usize,
        scheme_alias: String,
        code: String,
    ) -> Result<(SctId, String, Option<String>), EclError> {
        let scheme_id =
            self.aliases
                .get(&scheme_alias)
                .ok_or(EclError::UnknownAlternateIdentifierScheme {
                    pos,
                    alias: scheme_alias,
                })?;
        let term = if let TokenKind::Term(t) = &self.peek().kind {
            let t = t.clone();
            self.advance()?;
            Some(t)
        } else {
            None
        };
        Ok((scheme_id, code, term))
    }

    fn parse_sctid(&mut self) -> Result<SctId, EclError> {
        let tok = self.advance()?;
        let TokenKind::Digits(digits) = &tok.kind else {
            return Err(Self::unexpected(&tok, "an SCTID"));
        };
        SctId::parse(digits).map_err(|source| EclError::InvalidSctId {
            pos: tok.pos,
            source,
        })
    }

    fn parse_concept_reference(&mut self) -> Result<(SctId, Option<String>), EclError> {
        let id = self.parse_sctid()?;
        let term = if let TokenKind::Term(t) = &self.peek().kind {
            let t = t.clone();
            self.advance()?;
            Some(t)
        } else {
            None
        };
        Ok((id, term))
    }
}

#[cfg_attr(coverage_nightly, coverage(off))]
#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::ExpressionConstraint as EC;
    use snomed_core::constants;

    fn concept(digits: &str) -> SctId {
        SctId::parse(digits).unwrap()
    }

    #[test]
    fn parses_bare_concept_as_self() {
        let expr = parse("404684003").unwrap();
        assert_eq!(
            expr,
            EC::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::SelfOnly,
                focus: FocusConcept::Concept {
                    id: concept("404684003"),
                    term: None
                },
            })
        );
    }

    #[test]
    fn parses_concept_with_term() {
        let expr = parse("73211009 |Diabetes mellitus|").unwrap();
        assert_eq!(
            expr,
            EC::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::SelfOnly,
                focus: FocusConcept::Concept {
                    id: concept("73211009"),
                    term: Some("Diabetes mellitus".to_string()),
                },
            })
        );
    }

    #[test]
    fn parses_all_hierarchy_operators() {
        let cases = [
            ("< 404684003", HierarchyOp::DescendantOf),
            ("<< 404684003", HierarchyOp::DescendantOrSelfOf),
            ("<! 404684003", HierarchyOp::ChildOf),
            ("<<! 404684003", HierarchyOp::ChildOrSelfOf),
            ("> 404684003", HierarchyOp::AncestorOf),
            (">> 404684003", HierarchyOp::AncestorOrSelfOf),
            (">! 404684003", HierarchyOp::ParentOf),
            (">>! 404684003", HierarchyOp::ParentOrSelfOf),
        ];
        for (input, op) in cases {
            let expr = parse(input).unwrap();
            match expr {
                EC::Simple(s) => assert_eq!(s.op, op, "for input `{input}`"),
                other => panic!("expected Simple for `{input}`, got {other:?}"),
            }
        }
    }

    #[test]
    fn parses_wildcard() {
        assert_eq!(
            parse("*").unwrap(),
            EC::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::SelfOnly,
                focus: FocusConcept::Wildcard,
            })
        );
    }

    #[test]
    fn parses_member_of() {
        assert_eq!(
            parse("^ 447562003").unwrap(),
            EC::MemberOf {
                refsets: RefsetOperand::Id {
                    id: SctId::parse("447562003").unwrap(),
                    term: None,
                },
            }
        );
    }

    /// `memberOf` takes the same `eclFocusConcept / "(" ... ")"` a plain
    /// focus does (spec/10 rule 16), so a wildcard is a refset *set*, not
    /// a special form.
    #[test]
    fn parses_member_of_wildcard() {
        assert_eq!(
            parse("^ *").unwrap(),
            EC::MemberOf {
                refsets: RefsetOperand::Wildcard,
            }
        );
    }

    #[test]
    fn parses_member_of_a_parenthesized_expression() {
        let EC::MemberOf { refsets } = parse("^ (< 450973005)").unwrap() else {
            panic!("expected a memberOf");
        };
        let RefsetOperand::Expression(inner) = refsets else {
            panic!("expected a computed refset set");
        };
        assert!(matches!(
            *inner,
            EC::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::DescendantOf,
                ..
            })
        ));
    }

    /// The constraint operator binds *outside* the `^`, which is the
    /// official grammar's own order: `< ^ X` is the descendants of the
    /// members, and `^ ( < X )` is the other reading.
    #[test]
    fn parses_a_hierarchy_prefix_combined_with_member_of() {
        let EC::Operated { op, inner } = parse("<< ^ 447562003").unwrap() else {
            panic!("expected an operated expression");
        };
        assert_eq!(op, HierarchyOp::DescendantOrSelfOf);
        assert!(matches!(*inner, EC::MemberOf { .. }));
    }

    #[test]
    fn parses_a_member_filter_constraint() {
        let EC::MemberFilter { refsets, filters } =
            parse("^ 447562003 {{ M active = true }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(
            refsets,
            RefsetOperand::Id {
                id: SctId::parse("447562003").unwrap(),
                term: None,
            }
        );
        assert_eq!(filters.len(), 1);
        assert!(matches!(
            filters[0],
            crate::ast::MemberFilterKind::Active(crate::ast::ActiveFilter {
                negated: false,
                value: ActiveValue::True,
            })
        ));
    }

    /// `moduleId`/`effectiveTime` (spec/10 rule 18) — the same
    /// tokens/shapes `{{ C }}` already has, applied to a member row's own
    /// columns instead of a concept's.
    #[test]
    fn parses_member_filter_module_and_effective_time() {
        let EC::MemberFilter { filters, .. } = parse(
            "^ 447562003 {{ M moduleId = 900000000000207008, effectiveTime >= \"20240101\" }}",
        )
        .unwrap() else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 2);
        assert!(matches!(
            filters[0],
            crate::ast::MemberFilterKind::Module(_)
        ));
        assert!(matches!(
            filters[1],
            crate::ast::MemberFilterKind::EffectiveTime(_)
        ));
    }

    /// `mapTarget` (spec/10 rule 18) — the first `memberFieldFilter`
    /// column implemented, `refsetFieldName` lexing as a plain `Word`
    /// (`1*alpha` in the official grammar, not a fixed keyword) rather
    /// than needing a new lexer token.
    #[test]
    fn parses_member_filter_map_target() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 447562003 {{ M mapTarget = \"22.9\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MapTarget(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected a MapTarget filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "22.9");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `correlationId` (spec/10 rule 18) — the second `memberFieldFilter`
    /// column implemented, and the first to use the "concept reference"
    /// grammar shape (`expressionComparisonOperator ws
    /// subExpressionConstraint`, the same two symbols and the same
    /// production `moduleId`'s own filter uses) rather than `mapTarget`'s
    /// string-search shape.
    #[test]
    fn parses_member_filter_correlation_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 447562003 {{ M correlationId = 900000000000207008 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::CorrelationId(crate::ast::ModuleFilter {
            negated, ..
        }) = &filters[0]
        else {
            panic!("expected a CorrelationId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `mapCategoryId` (spec/10 rule 18) — the seventh and last
    /// `memberFieldFilter` column, completing `ExtendedMapRefsetMember`'s
    /// column coverage. Reuses `correlationId`'s exact concept-reference
    /// shape.
    #[test]
    fn parses_member_filter_map_category_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 447562003 {{ M mapCategoryId = 900000000000207008 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MapCategoryId(crate::ast::ModuleFilter {
            negated, ..
        }) = &filters[0]
        else {
            panic!("expected a MapCategoryId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `targetComponentId` (spec/10 rule 18) — the eighth
    /// `memberFieldFilter` column, and the first outside the two map
    /// types (`AssociationRefsetMember`). Reuses `correlationId`/
    /// `mapCategoryId`'s exact concept-reference shape.
    #[test]
    fn parses_member_filter_target_component_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000527005 {{ M targetComponentId = 22298006 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::TargetComponentId(crate::ast::ModuleFilter {
            negated,
            ..
        }) = &filters[0]
        else {
            panic!("expected a TargetComponentId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `valueId` (spec/10 rule 18) — the ninth `memberFieldFilter`
    /// column, and the second outside the two map types
    /// (`AttributeValueRefsetMember`). Reuses `correlationId`/
    /// `mapCategoryId`/`targetComponentId`'s exact concept-reference
    /// shape.
    #[test]
    fn parses_member_filter_value_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000527005 {{ M valueId = 22298006 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::ValueId(crate::ast::ModuleFilter { negated, .. }) =
            &filters[0]
        else {
            panic!("expected a ValueId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `owlExpression` (spec/10 rule 18) — the tenth `memberFieldFilter`
    /// column, and the third outside the two map types
    /// (`OwlExpressionRefsetMember`) — the first of those three to use
    /// the string-search shape. Reuses `mapTarget`/`mapRule`/
    /// `mapAdvice`'s exact grammar.
    #[test]
    fn parses_member_filter_owl_expression() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 733073007 {{ M owlExpression = \"SubClassOf\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::OwlExpression(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected an OwlExpression filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "SubClassOf");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `order` (spec/10 rule 18) — the eleventh `memberFieldFilter`
    /// column, and the fourth outside the two map types
    /// (`OrderedComponentRefsetMember`) — the first of those four to use
    /// the numeric shape. Reuses `mapGroup`/`mapPriority`'s exact
    /// grammar and `parse_numeric_field_filter` verbatim.
    #[test]
    fn parses_member_filter_order() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000538005 {{ M order = #2 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::Order(crate::ast::NumericFieldFilter { operator, value }) =
            &filters[0]
        else {
            panic!("expected an Order filter, got {:?}", filters[0]);
        };
        assert_eq!(*operator, crate::ast::NumericComparisonOp::Eq);
        assert_eq!(value, "2");
    }

    /// `mrcmRuleRefsetId` (spec/10 rule 18) — the twelfth
    /// `memberFieldFilter` column, and the sixth outside the two map
    /// types (`MrcmModuleScopeRefsetMember`). Unlike
    /// `targetComponentId`/`order`, no implemented column shares this
    /// RF2 field name, so it's a genuinely new variant, though it
    /// reuses `correlationId`/`mapCategoryId`/`targetComponentId`/
    /// `valueId`'s exact concept-reference shape.
    #[test]
    fn parses_member_filter_mrcm_rule_refset_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000527005 {{ M mrcmRuleRefsetId = 22298006 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MrcmRuleRefsetId(crate::ast::ModuleFilter {
            negated,
            ..
        }) = &filters[0]
        else {
            panic!("expected an MrcmRuleRefsetId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `attributeDescription` (spec/10 rule 18) — the thirteenth
    /// `memberFieldFilter` column, and the seventh outside the two map
    /// types (`RefsetDescriptorRefsetMember`). Like `mrcmRuleRefsetId`,
    /// no implemented column shares this RF2 field name, so it's a
    /// genuinely new variant, though it reuses `correlationId`/
    /// `mapCategoryId`/`targetComponentId`/`valueId`/`mrcmRuleRefsetId`'s
    /// exact concept-reference shape.
    #[test]
    fn parses_member_filter_attribute_description() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000456007 {{ M attributeDescription = 449608002 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::AttributeDescription(crate::ast::ModuleFilter {
            negated,
            ..
        }) = &filters[0]
        else {
            panic!(
                "expected an AttributeDescription filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
    }

    /// `attributeType` (spec/10 rule 18) — the fourteenth
    /// `memberFieldFilter` column, and `RefsetDescriptorRefsetMember`'s
    /// second (after `attributeDescription`). Like
    /// `attributeDescription`/`mrcmRuleRefsetId`, no implemented column
    /// shares this RF2 field name, so it's a genuinely new variant,
    /// though it reuses the same concept-reference shape.
    #[test]
    fn parses_member_filter_attribute_type() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000456007 {{ M attributeType = 449608002 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::AttributeType(crate::ast::ModuleFilter {
            negated, ..
        }) = &filters[0]
        else {
            panic!("expected an AttributeType filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `attributeOrder` (spec/10 rule 18) — the fifteenth
    /// `memberFieldFilter` column, and `RefsetDescriptorRefsetMember`'s
    /// third and last (after `attributeDescription`/`attributeType`).
    /// Back on the numeric shape, reusing `mapGroup`/`mapPriority`/
    /// `order`'s exact grammar and `numeric_matches`.
    #[test]
    fn parses_member_filter_attribute_order() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000456007 {{ M attributeOrder = #1 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::AttributeOrder(crate::ast::NumericFieldFilter {
            operator,
            value,
        }) = &filters[0]
        else {
            panic!("expected an AttributeOrder filter, got {:?}", filters[0]);
        };
        assert_eq!(*operator, crate::ast::NumericComparisonOp::Eq);
        assert_eq!(value, "1");
    }

    /// `descriptionFormat` (spec/10 rule 18) — the sixteenth
    /// `memberFieldFilter` column, and the first on
    /// `DescriptionTypeRefsetMember`. Back on the concept-reference
    /// shape, reusing `correlationId`/`mrcmRuleRefsetId`/
    /// `attributeDescription`/`attributeType`'s exact grammar. No other
    /// implemented column shares this RF2 field name, so it's a
    /// genuinely new variant.
    #[test]
    fn parses_member_filter_description_format() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000456007 {{ M descriptionFormat = 900000000000540000 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::DescriptionFormat(crate::ast::ModuleFilter {
            negated,
            ..
        }) = &filters[0]
        else {
            panic!("expected a DescriptionFormat filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `descriptionLength` (spec/10 rule 18) — the seventeenth
    /// `memberFieldFilter` column, and `DescriptionTypeRefsetMember`'s
    /// second and last. Back on the numeric shape, reusing
    /// `mapGroup`/`mapPriority`/`order`/`attributeOrder`'s exact
    /// grammar and `numeric_matches`.
    #[test]
    fn parses_member_filter_description_length() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000456007 {{ M descriptionLength = #255 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::DescriptionLength(crate::ast::NumericFieldFilter {
            operator,
            value,
        }) = &filters[0]
        else {
            panic!("expected a DescriptionLength filter, got {:?}", filters[0]);
        };
        assert_eq!(*operator, crate::ast::NumericComparisonOp::Eq);
        assert_eq!(value, "255");
    }

    /// `domainConstraint` (spec/10 rule 18) — the eighteenth
    /// `memberFieldFilter` column, and the first on
    /// `MrcmDomainRefsetMember`. String-search shape, reusing
    /// `mapTarget`/`mapRule`/`mapAdvice`/`owlExpression`'s exact
    /// grammar. No other implemented column shares this RF2 field
    /// name, so it's a genuinely new variant.
    #[test]
    fn parses_member_filter_domain_constraint() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M domainConstraint = \"<< 404684003\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::DomainConstraint(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!("expected a DomainConstraint filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "<< 404684003");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `parentDomain` (spec/10 rule 18) — the nineteenth
    /// `memberFieldFilter` column, and `MrcmDomainRefsetMember`'s
    /// second column (after `domainConstraint`). String-search shape,
    /// reusing `mapTarget`/`domainConstraint`'s exact grammar. No
    /// other implemented column shares this RF2 field name, so it's a
    /// genuinely new variant.
    #[test]
    fn parses_member_filter_parent_domain() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M parentDomain = \"<< 138875005\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::ParentDomain(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected a ParentDomain filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "<< 138875005");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `proximalPrimitiveConstraint` (spec/10 rule 18) — the twentieth
    /// `memberFieldFilter` column, and `MrcmDomainRefsetMember`'s
    /// third column (after `domainConstraint`/`parentDomain`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar. No other implemented column shares this RF2
    /// field name, so it's a genuinely new variant.
    #[test]
    fn parses_member_filter_proximal_primitive_constraint() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M proximalPrimitiveConstraint = \"<< 404684003\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::ProximalPrimitiveConstraint(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected a ProximalPrimitiveConstraint filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "<< 404684003");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `proximalPrimitiveRefinement` (spec/10 rule 18) — the
    /// twenty-first `memberFieldFilter` column, and
    /// `MrcmDomainRefsetMember`'s fourth column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar. No other implemented column shares this RF2
    /// field name, so it's a genuinely new variant.
    #[test]
    fn parses_member_filter_proximal_primitive_refinement() {
        let EC::MemberFilter { filters, .. } = parse(
            "^ 723592007 {{ M proximalPrimitiveRefinement = \"{ 116676008 = 415582006 }\" }}",
        )
        .unwrap() else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::ProximalPrimitiveRefinement(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected a ProximalPrimitiveRefinement filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "{ 116676008 = 415582006 }");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `domainTemplateForPrecoordination` (spec/10 rule 18) — the
    /// twenty-second `memberFieldFilter` column, and
    /// `MrcmDomainRefsetMember`'s fifth column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement`). String-search shape, reusing
    /// `mapTarget`/`domainConstraint`'s exact grammar. No other
    /// implemented column shares this RF2 field name, so it's a
    /// genuinely new variant.
    #[test]
    fn parses_member_filter_domain_template_for_precoordination() {
        let EC::MemberFilter { filters, .. } = parse(
            "^ 723592007 {{ M domainTemplateForPrecoordination = \"[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }\" }}",
        )
        .unwrap() else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::DomainTemplateForPrecoordination(
            crate::ast::TermFilter { negated, values },
        ) = &filters[0]
        else {
            panic!(
                "expected a DomainTemplateForPrecoordination filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(
            values[0].text,
            "[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }"
        );
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `domainTemplateForPostcoordination` (spec/10 rule 18) — the
    /// twenty-third `memberFieldFilter` column, and
    /// `MrcmDomainRefsetMember`'s sixth column (after
    /// `domainConstraint`/`parentDomain`/`proximalPrimitiveConstraint`/
    /// `proximalPrimitiveRefinement`/`domainTemplateForPrecoordination`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar. No other implemented column shares this RF2
    /// field name, so it's a genuinely new variant.
    #[test]
    fn parses_member_filter_domain_template_for_postcoordination() {
        let EC::MemberFilter { filters, .. } = parse(
            "^ 723592007 {{ M domainTemplateForPostcoordination = \"[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }\" }}",
        )
        .unwrap() else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::DomainTemplateForPostcoordination(
            crate::ast::TermFilter { negated, values },
        ) = &filters[0]
        else {
            panic!(
                "expected a DomainTemplateForPostcoordination filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(
            values[0].text,
            "[[+id(<< 71388002)]]: [[0..*]] { [[0..1]] 405815000 = [[+id]] }"
        );
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `guideURL` (spec/10 rule 18) — the twenty-fourth `memberFieldFilter`
    /// column, and `MrcmDomainRefsetMember`'s seventh and last column
    /// (after `domainConstraint`/`parentDomain`/
    /// `proximalPrimitiveConstraint`/`proximalPrimitiveRefinement`/
    /// `domainTemplateForPrecoordination`/`domainTemplateForPostcoordination`).
    /// String-search shape, reusing `mapTarget`/`domainConstraint`'s
    /// exact grammar. No other implemented column shares this RF2
    /// field name, so it's a genuinely new variant. Completes
    /// `MrcmDomainRefsetMember`'s column coverage.
    #[test]
    fn parses_member_filter_guide_url() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M guideURL = \"http://snomed.org/dom71388002\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::GuideUrl(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected a GuideUrl filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "http://snomed.org/dom71388002");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `domainId` (spec/10 rule 18) — the twenty-fifth `memberFieldFilter`
    /// column, and the first on `MrcmAttributeDomainRefsetMember`, a
    /// tenth refset type outside the two map types. Concept-reference
    /// shape, reusing `correlationId`/`descriptionFormat`'s exact
    /// grammar. No other implemented column shares this RF2 field
    /// name, so it's a genuinely new variant, and — since this is
    /// `MrcmAttributeDomainRefsetMember`'s first filterable column — a
    /// genuinely new row-set check too.
    #[test]
    fn parses_member_filter_domain_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M domainId = 404684003 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::DomainId(crate::ast::ModuleFilter { negated, .. }) =
            &filters[0]
        else {
            panic!("expected a DomainId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `ruleStrengthId` (spec/10 rule 18) — the twenty-sixth
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// second column (after `domainId`). Concept-reference shape,
    /// reusing `correlationId`/`domainId`'s exact grammar. No other
    /// implemented column shares this RF2 field name, so it's a
    /// genuinely new variant, but — since both columns share one row
    /// — no new row-set check.
    #[test]
    fn parses_member_filter_rule_strength_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M ruleStrengthId = 723589008 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::RuleStrengthId(crate::ast::ModuleFilter {
            negated, ..
        }) = &filters[0]
        else {
            panic!("expected a RuleStrengthId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `contentTypeId` (spec/10 rule 18) — the twenty-seventh
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// third column (after `domainId`/`ruleStrengthId`).
    /// Concept-reference shape, reusing `correlationId`/`domainId`'s
    /// exact grammar. No other implemented column shares this RF2
    /// field name, so it's a genuinely new variant, but — since all
    /// three columns share one row — no new row-set check.
    #[test]
    fn parses_member_filter_content_type_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M contentTypeId = 723596005 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::ContentTypeId(crate::ast::ModuleFilter {
            negated, ..
        }) = &filters[0]
        else {
            panic!("expected a ContentTypeId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `grouped` (spec/10 rule 18) — the twenty-eighth
    /// `memberFieldFilter` column, and the first to use the boolean
    /// grammar shape (`booleanComparisonOperator ws booleanValue`,
    /// confirmed against the official ABNF). `MrcmAttributeDomainRefsetMember`'s
    /// fourth column (after `domainId`/`ruleStrengthId`/`contentTypeId`).
    /// No other implemented column shares this RF2 field name, so it's
    /// a genuinely new variant, but — since all four columns share one
    /// row — no new row-set check.
    #[test]
    fn parses_member_filter_grouped() {
        let EC::MemberFilter { filters, .. } = parse("^ 723592007 {{ M grouped = true }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::Grouped(crate::ast::BooleanFieldFilter {
            negated,
            value,
        }) = &filters[0]
        else {
            panic!("expected a Grouped filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert!(value);
    }

    /// `attributeCardinality` (spec/10 rule 18) — the twenty-ninth
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// fifth column (after `domainId`/`ruleStrengthId`/`contentTypeId`/
    /// `grouped`). Back on the string-search shape, reusing
    /// `mapTarget`/`domainConstraint`'s exact grammar. No other
    /// implemented column shares this RF2 field name, so it's a
    /// genuinely new variant, but — since all five columns share one
    /// row — no new row-set check.
    #[test]
    fn parses_member_filter_attribute_cardinality() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M attributeCardinality = \"0..1\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::AttributeCardinality(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected an AttributeCardinality filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "0..1");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `attributeInGroupCardinality` (spec/10 rule 18) — the thirtieth
    /// `memberFieldFilter` column, and `MrcmAttributeDomainRefsetMember`'s
    /// sixth and last column (after `domainId`/`ruleStrengthId`/
    /// `contentTypeId`/`grouped`/`attributeCardinality`). Still the
    /// string-search shape, reusing `mapTarget`/`attributeCardinality`'s
    /// exact grammar. No other implemented column shares this RF2 field
    /// name, so it's a genuinely new variant, but — since all six
    /// columns share one row — no new row-set check. Completes
    /// `MrcmAttributeDomainRefsetMember`'s column coverage.
    #[test]
    fn parses_member_filter_attribute_in_group_cardinality() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723592007 {{ M attributeInGroupCardinality = \"0..1\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::AttributeInGroupCardinality(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected an AttributeInGroupCardinality filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "0..1");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `sourceEffectiveTime` (spec/10 rule 18) — the thirty-first
    /// `memberFieldFilter` column, and the time shape's first
    /// implemented column (`timeComparisonOperator ws (timeValue |
    /// timeValueSet)`, confirmed against the official ABNF). Reuses
    /// `parse_time_comparison_operator`/`parse_time_value_set`
    /// verbatim — the same parsing `{{ M effectiveTime }}`'s
    /// shared-column filter already has.
    /// `ModuleDependencyRefsetMember`'s first filterable column, an
    /// eleventh refset type outside the two map types. No implemented
    /// column shares this RF2 field name, so it's a genuinely new
    /// variant, but the store's `module_dependency_member_rows`
    /// accessor was already present — no `snomed-store` change
    /// needed.
    #[test]
    fn parses_member_filter_source_effective_time() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000534007 {{ M sourceEffectiveTime >= \"20240101\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::SourceEffectiveTime(crate::ast::EffectiveTimeFilter {
            operator,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected a SourceEffectiveTime filter, got {:?}",
                filters[0]
            );
        };
        assert!(matches!(operator, crate::ast::TimeComparisonOp::Ge));
        assert_eq!(values, &[EffectiveTime::new_unchecked(20240101)]);
    }

    /// `targetEffectiveTime` (spec/10 rule 18) — the thirty-second
    /// `memberFieldFilter` column, and `ModuleDependencyRefsetMember`'s
    /// second and last column. Still the time shape, reusing
    /// `parse_time_comparison_operator`/`parse_time_value_set`
    /// verbatim — the same parsing `sourceEffectiveTime` already has.
    /// Completes `ModuleDependencyRefsetMember`'s column coverage: no
    /// new row-set check needed since both columns share one row.
    #[test]
    fn parses_member_filter_target_effective_time() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 900000000000534007 {{ M targetEffectiveTime >= \"20240101\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::TargetEffectiveTime(crate::ast::EffectiveTimeFilter {
            operator,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected a TargetEffectiveTime filter, got {:?}",
                filters[0]
            );
        };
        assert!(matches!(operator, crate::ast::TimeComparisonOp::Ge));
        assert_eq!(values, &[EffectiveTime::new_unchecked(20240101)]);
    }

    /// `rangeConstraint` (spec/10 rule 18) — the thirty-third
    /// `memberFieldFilter` column, back on the string-search shape,
    /// reusing `mapTarget`/`attributeCardinality`'s exact grammar.
    /// `MrcmAttributeRangeRefsetMember`'s first column of its own
    /// (after `ruleStrengthId`/`contentTypeId` extended to it) — no
    /// new row-set check since all four columns implemented so far
    /// share one row.
    #[test]
    fn parses_member_filter_range_constraint() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 723562003 {{ M rangeConstraint = \"<< 27113001\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::RangeConstraint(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!("expected a RangeConstraint filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "<< 27113001");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `attributeRule` (spec/10 rule 18) — the thirty-fourth
    /// `memberFieldFilter` column, still the string-search shape,
    /// reusing `mapTarget`/`rangeConstraint`'s exact grammar.
    /// `MrcmAttributeRangeRefsetMember`'s second and last column — no
    /// new row-set check since all five columns implemented so far
    /// share one row. Completes `MrcmAttributeRangeRefsetMember`'s
    /// column coverage.
    #[test]
    fn parses_member_filter_attribute_rule() {
        let EC::MemberFilter { filters, .. } = parse(
            "^ 723562003 {{ M attributeRule = \"116680003 |Is a| = 404684003 |Clinical finding|\" }}",
        )
        .unwrap() else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::AttributeRule(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected an AttributeRule filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(
            values[0].text,
            "116680003 |Is a| = 404684003 |Clinical finding|"
        );
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `languageDialectCode` (spec/10 rule 18) — the thirty-fifth
    /// `memberFieldFilter` column, still the string-search shape,
    /// reusing `mapTarget`/`attributeRule`'s exact grammar.
    /// `ComponentAnnotationRefsetMember`'s first column — a
    /// thirteenth refset type outside the two map types, needing a
    /// genuinely new row-set check.
    #[test]
    fn parses_member_filter_language_dialect_code() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 1292992004 {{ M languageDialectCode = \"en-GB\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::LanguageDialectCode(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!(
                "expected a LanguageDialectCode filter, got {:?}",
                filters[0]
            );
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "en-GB");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `referencedMemberId` (spec/10 rule 18) uses the string-search
    /// shape: RF2 declares the value as a UUID, not an SCTID concept
    /// reference, so the grammar accepts a typed search term.
    #[test]
    fn parses_member_filter_referenced_member_id() {
        let EC::MemberFilter { filters, .. } = parse(
            "^ 1292992004 {{ M referencedMemberId = exact:\"80000000-0000-4000-8000-000000000194\" }}",
        )
        .unwrap()
        else {
            panic!("expected a member filter");
        };
        let crate::ast::MemberFilterKind::ReferencedMemberId(crate::ast::TermFilter {
            negated,
            values,
        }) = &filters[0]
        else {
            panic!("expected a ReferencedMemberId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values[0].text, "80000000-0000-4000-8000-000000000194");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Exact);
    }

    /// `typeId` (spec/10 rule 18) — `ComponentAnnotationRefsetMember`'s
    /// second column, back on the concept-reference shape. `typeId`
    /// already lexes as a dedicated `TokenKind::TypeIdKeyword` (from
    /// `{{ D typeId = ... }}`), so this exercises the parser arm that
    /// matches that token kind directly rather than
    /// `Word(word) if word == "..."`.
    #[test]
    fn parses_member_filter_type_id() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 1292992004 {{ M typeId = 116680003 |Is a| }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::TypeId(crate::ast::ModuleFilter { negated, .. }) =
            &filters[0]
        else {
            panic!("expected a TypeId filter, got {:?}", filters[0]);
        };
        assert!(!negated);
    }

    /// `value` (spec/10 rule 18) — `ComponentAnnotationRefsetMember`'s
    /// third and last column, back on the string-search shape,
    /// completing that type's column coverage.
    #[test]
    fn parses_member_filter_value() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 1292992004 {{ M value = \"free text\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::Value(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected a Value filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "free text");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Match);
    }

    /// `mapGroup` (spec/10 rule 18) — the third `memberFieldFilter`
    /// column implemented, and the first to use the numeric grammar
    /// shape (`numericComparisonOperator ws "#" numericValue`, the same
    /// value form `eclAttribute`'s own numeric concrete value comparison
    /// uses) rather than `mapTarget`'s string search or `correlationId`'s
    /// concept reference. Also exercises every comparison operator, not
    /// just `=`, since `parse_numeric_field_filter` parses the full
    /// six-symbol set directly rather than splitting `=`/`!=` out the way
    /// `parse_attribute_comparison` has to.
    #[test]
    fn parses_member_filter_map_group() {
        let EC::MemberFilter { filters, .. } = parse("^ 447562003 {{ M mapGroup >= #1 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MapGroup(crate::ast::NumericFieldFilter {
            operator,
            value,
        }) = &filters[0]
        else {
            panic!("expected a MapGroup filter, got {:?}", filters[0]);
        };
        assert_eq!(*operator, crate::ast::NumericComparisonOp::Ge);
        assert_eq!(value, "1");
    }

    /// `mapPriority` (spec/10 rule 18) — the fourth `memberFieldFilter`
    /// column implemented, and the second to use the numeric grammar
    /// shape (the same one `mapGroup` uses, reusing
    /// `parse_numeric_field_filter` verbatim — a different RF2 column,
    /// not a different production).
    #[test]
    fn parses_member_filter_map_priority() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 447562003 {{ M mapPriority = #2 }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MapPriority(crate::ast::NumericFieldFilter {
            operator,
            value,
        }) = &filters[0]
        else {
            panic!("expected a MapPriority filter, got {:?}", filters[0]);
        };
        assert_eq!(*operator, crate::ast::NumericComparisonOp::Eq);
        assert_eq!(value, "2");
    }

    /// `mapRule` (spec/10 rule 18) — the fifth `memberFieldFilter` column
    /// implemented, and the second to use the string-search grammar
    /// shape (the same one `mapTarget` uses, reusing
    /// `parse_typed_search_term_set` verbatim — a different RF2 column,
    /// not a different production).
    #[test]
    fn parses_member_filter_map_rule() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 447562003 {{ M mapRule = \"TRUE\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MapRule(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected a MapRule filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "TRUE");
    }

    /// `mapAdvice` (spec/10 rule 18) — the sixth `memberFieldFilter`
    /// column implemented, and the third to use the string-search
    /// grammar shape (the same one `mapTarget`/`mapRule` use, reusing
    /// `parse_typed_search_term_set` verbatim — a different RF2 column,
    /// not a different production).
    #[test]
    fn parses_member_filter_map_advice() {
        let EC::MemberFilter { filters, .. } =
            parse("^ 447562003 {{ M mapAdvice = wild:\"ALWAYS*\" }}").unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(filters.len(), 1);
        let crate::ast::MemberFilterKind::MapAdvice(crate::ast::TermFilter { negated, values }) =
            &filters[0]
        else {
            panic!("expected a MapAdvice filter, got {:?}", filters[0]);
        };
        assert!(!negated);
        assert_eq!(values.len(), 1);
        assert_eq!(values[0].text, "ALWAYS*");
        assert_eq!(values[0].search_type, crate::ast::SearchType::Wild);
    }

    /// A field name this crate doesn't recognize (`futureField`, say)
    /// falls to the generic bucket, not `NotYetImplemented` — the same "genuinely
    /// unimplemented" distinction rule 9 draws elsewhere. Not `typeId`
    /// or `value` any more: both used to be good examples of a
    /// lexer-keyword collision (`typeId` is `TokenKind::TypeIdKeyword`,
    /// from `{{ D typeId = ... }}`) or were simply unimplemented, but
    /// `ComponentAnnotationRefsetMember`'s column coverage is complete
    /// now — every column that type has is a recognized
    /// `memberFieldFilter` kind. Kept as a cautionary note here: check
    /// any future placeholder column name against
    /// `spec/10-ecl-unimplemented.md` and the lexer's keyword list
    /// before picking it.
    #[test]
    fn rejects_an_unrecognized_member_field_filter_generically() {
        assert!(matches!(
            parse("^ 447562003 {{ M futureField = \"x\" }}"),
            Err(EclError::UnexpectedKeyword { .. })
        ));
    }

    /// Chained `{{ M }} {{ M }}` blocks (the grammar's `*(ws
    /// memberFilterConstraint)`) merge into one filter list against the
    /// same `refsets`, rather than nesting or losing the first block.
    #[test]
    fn chained_member_filter_blocks_merge_against_the_same_refsets() {
        let EC::MemberFilter { refsets, filters } =
            parse("^ 447562003 {{ M active = true }} {{ M moduleId = 900000000000207008 }}")
                .unwrap()
        else {
            panic!("expected a member filter");
        };
        assert_eq!(
            refsets,
            RefsetOperand::Id {
                id: SctId::parse("447562003").unwrap(),
                term: None,
            }
        );
        assert_eq!(filters.len(), 2);
    }

    /// A `constraintOperator` before `^` wraps *outside* the member
    /// filter, matching how it already wraps outside a plain `memberOf`
    /// (rule 16): `{{ M }}` filters the raw members first, and `<<` then
    /// applies to that filtered set.
    #[test]
    fn a_hierarchy_prefix_wraps_outside_a_member_filter() {
        let EC::Operated { op, inner } = parse("<< ^ 447562003 {{ M active = true }}").unwrap()
        else {
            panic!("expected an operated expression");
        };
        assert_eq!(op, HierarchyOp::DescendantOrSelfOf);
        assert!(matches!(*inner, EC::MemberFilter { .. }));
    }

    /// `{{ M }}` chains before `{{ C }}`/`{{ D }}` in the grammar, never
    /// after: it belongs to the `refsetOperator` branch specifically,
    /// while `{{ C }}`/`{{ D }}` belong to the shared trailing loop every
    /// `subExpressionConstraint` has.
    #[test]
    fn member_filter_after_a_concept_filter_is_a_syntax_error() {
        assert!(matches!(
            parse("^ 447562003 {{ C active = true }} {{ M active = true }}"),
            Err(EclError::UnexpectedToken { .. })
        ));
    }

    /// `{{ M }}` is only a `memberFilterConstraint` position directly
    /// after `^` (memberOf) — after a plain focus it is a grammar
    /// violation, not a missing capability, so it is `UnexpectedToken`
    /// rather than `NotYetImplemented`.
    #[test]
    fn member_filter_after_a_plain_focus_is_a_syntax_error() {
        assert!(matches!(
            parse("404684003 {{ M active = true }}"),
            Err(EclError::UnexpectedToken { .. })
        ));
    }

    #[test]
    fn parses_a_hierarchy_prefix_on_a_parenthesized_expression() {
        let EC::Operated { op, inner } = parse("< (404684003 OR 64572001)").unwrap() else {
            panic!("expected an operated expression");
        };
        assert_eq!(op, HierarchyOp::DescendantOf);
        assert!(matches!(*inner, EC::Or(_)));
    }

    /// No operator means no `Operated` node — otherwise every `^ X` and
    /// every parenthesized group would carry a redundant identity layer.
    #[test]
    fn no_constraint_operator_means_no_operated_node() {
        assert!(matches!(parse("^ 447562003").unwrap(), EC::MemberOf { .. }));
        assert!(matches!(
            parse("(404684003 OR 64572001)").unwrap(),
            EC::Or(_)
        ));
    }

    #[test]
    fn parses_uniform_and_or_chains() {
        assert!(
            matches!(parse("404684003 AND 64572001 AND 22298006").unwrap(), EC::And(v) if v.len() == 3)
        );
        assert!(matches!(parse("404684003 OR 64572001").unwrap(), EC::Or(v) if v.len() == 2));
    }

    #[test]
    fn parses_minus_as_exactly_two_operands() {
        assert!(matches!(
            parse("404684003 MINUS 64572001").unwrap(),
            EC::Minus(..)
        ));
    }

    #[test]
    fn comma_is_an_alternate_spelling_for_and() {
        assert_eq!(
            parse("404684003, 64572001").unwrap(),
            parse("404684003 AND 64572001").unwrap()
        );
    }

    #[test]
    fn keywords_are_case_insensitive() {
        assert_eq!(
            parse("404684003 and 64572001").unwrap(),
            parse("404684003 AND 64572001").unwrap()
        );
        assert_eq!(
            parse("404684003 minus 64572001").unwrap(),
            parse("404684003 MINUS 64572001").unwrap()
        );
    }

    #[test]
    fn rejects_minus_chain_without_parens() {
        let err = parse("404684003 MINUS 64572001 MINUS 22298006").unwrap_err();
        assert!(
            matches!(err, EclError::ExclusionTakesTwoOperands { .. }),
            "{err}"
        );
        // Parenthesizing fixes it.
        assert!(parse("(404684003 MINUS 64572001) MINUS 22298006").is_ok());
    }

    /// Regression test for a stack overflow the `ecl_parse` fuzz target
    /// found on `main` (deeply nested `((((((...`): parsing MUST reject
    /// pathologically deep nesting with a typed error rather than
    /// recursing until the call stack is exhausted (spec/10 rule 19).
    #[test]
    fn rejects_expression_nesting_beyond_the_limit() {
        let n = usize::try_from(MAX_NESTING_DEPTH).unwrap() + 1;
        let expr = format!("{}404684003{}", "(".repeat(n), ")".repeat(n));
        let err = parse(&expr).unwrap_err();
        assert!(
            matches!(err, EclError::MaxNestingDepthExceeded { .. }),
            "{err}"
        );
    }

    /// Nesting exactly at the limit still parses — the guard rejects
    /// *beyond* [`MAX_NESTING_DEPTH`], not at it.
    #[test]
    fn parses_expression_nesting_at_the_limit() {
        let n = usize::try_from(MAX_NESTING_DEPTH).unwrap() - 1;
        let expr = format!("{}404684003{}", "(".repeat(n), ")".repeat(n));
        assert!(parse(&expr).is_ok());
    }

    /// The same guard applies to refinement nesting (`subRefinement`'s
    /// `"(" eclRefinement ")"` alternative), a second recursive path that
    /// doesn't go through [`Parser::parse_sub_expression_constraint`].
    #[test]
    fn rejects_refinement_nesting_beyond_the_limit() {
        let n = usize::try_from(MAX_NESTING_DEPTH).unwrap() + 1;
        let expr = format!("404684003: {}116676008 = 1{}", "(".repeat(n), ")".repeat(n));
        let err = parse(&expr).unwrap_err();
        assert!(
            matches!(err, EclError::MaxNestingDepthExceeded { .. }),
            "{err}"
        );
    }

    /// And to attribute-set nesting (`subAttributeSet`'s `"("
    /// eclAttributeSet ")"` alternative), the third recursive path.
    #[test]
    fn rejects_attribute_set_nesting_beyond_the_limit() {
        let n = usize::try_from(MAX_NESTING_DEPTH).unwrap() + 1;
        let expr = format!(
            "404684003: {{ {}116676008 = 1{} }}",
            "(".repeat(n),
            ")".repeat(n)
        );
        let err = parse(&expr).unwrap_err();
        assert!(
            matches!(err, EclError::MaxNestingDepthExceeded { .. }),
            "{err}"
        );
    }

    #[test]
    fn parentheses_group_mixed_operators() {
        let expr = parse("(404684003 AND 64572001) OR 22298006").unwrap();
        match expr {
            EC::Or(items) => {
                assert_eq!(items.len(), 2);
                assert!(matches!(&items[0], EC::And(v) if v.len() == 2));
            }
            other => panic!("expected Or, got {other:?}"),
        }
    }

    #[test]
    fn mixed_operator_errors_name_both_operators() {
        // spec/10 rule 5.
        for (first, found) in [
            ("AND", "OR"),
            ("AND", "MINUS"),
            ("OR", "AND"),
            ("OR", "MINUS"),
        ] {
            let input = format!("404684003 {first} 64572001 {found} 22298006");
            let pos = 20 + first.len();
            assert_eq!(
                parse(&input),
                Err(EclError::MixedOperators { pos, first, found }),
                "{input}"
            );
        }
    }

    #[test]
    fn unexpected_words_in_a_description_filter_are_named() {
        for (filter, word) in [
            // Not a filter keyword; only `id` is lexed as a plain word.
            ("colour = 1", "`colour`"),
            // A language code is exactly two letters.
            ("language = eng", "`eng`"),
            ("language = e1", "`e1`"),
            ("language = (en eng)", "`eng`"),
        ] {
            let error = parse(&format!("404684003 {{{{ D {filter} }}}}")).unwrap_err();
            assert!(
                error
                    .to_string()
                    .starts_with(&format!("unexpected keyword {word} ")),
                "{filter}: {error}"
            );
        }
    }

    #[test]
    fn rejects_mixed_operators_without_parens() {
        let err = parse("404684003 AND 64572001 OR 22298006").unwrap_err();
        assert!(
            matches!(
                err,
                EclError::MixedOperators {
                    first: "AND",
                    found: "OR",
                    ..
                }
            ),
            "{err}"
        );
    }

    #[test]
    fn parses_description_filters_with_and_without_the_d_marker() {
        // The grammar's `D` is optional, and an unmarked block is a
        // description filter — so both spellings parse to the same tree.
        let marked = parse("404684003 {{ D term = \"heart\" }}").unwrap();
        let unmarked = parse("404684003 {{ term = \"heart\" }}").unwrap();
        assert_eq!(marked, unmarked);
        match marked {
            EC::DescriptionFilter { filters, .. } => assert_eq!(
                filters,
                vec![DescriptionFilterKind::Term(TermFilter {
                    negated: false,
                    values: vec![SearchTerm {
                        search_type: SearchType::Match,
                        text: "heart".to_string(),
                    }],
                })]
            ),
            other => panic!("expected a description filter, got {other:?}"),
        }
    }

    #[test]
    fn parses_description_filter_type_and_sets() {
        let expr =
            parse("404684003 {{ D type = (fsn syn), term != (\"old\" \"legacy\"), active = * }}")
                .unwrap();
        match expr {
            EC::DescriptionFilter { filters, .. } => assert_eq!(
                filters,
                vec![
                    DescriptionFilterKind::Type(TypeFilter {
                        negated: false,
                        values: vec![DescriptionTypeValue::Fsn, DescriptionTypeValue::Synonym],
                    }),
                    DescriptionFilterKind::Term(TermFilter {
                        negated: true,
                        values: ["old", "legacy"]
                            .map(|text| SearchTerm {
                                search_type: SearchType::Match,
                                text: text.to_string(),
                            })
                            .to_vec(),
                    }),
                    DescriptionFilterKind::Active(ActiveFilter {
                        negated: false,
                        value: ActiveValue::Wildcard,
                    }),
                ]
            ),
            other => panic!("expected a description filter, got {other:?}"),
        }
    }

    /// The official `dialectIdSet` grammar permits an acceptability set
    /// on each dialect plus one applying to the whole filter (spec/10).
    #[test]
    fn parses_dialect_id_set_with_local_and_shared_acceptability() {
        let us = SctId::parse("900000000000509007").unwrap();
        let gb = SctId::parse("900000000000508004").unwrap();
        let preferred = SctId::parse("900000000000548007").unwrap();
        let expr = parse(
            "404684003 {{ D dialectId != (900000000000509007 (preferred) 900000000000508004 (900000000000548007 |Preferred|)) (acceptable preferred) }}",
        )
        .unwrap();
        let EC::DescriptionFilter { filters, .. } = expr else {
            panic!("expected a description filter");
        };
        assert_eq!(
            filters,
            vec![DescriptionFilterKind::Dialect(DialectFilter {
                negated: true,
                dialects: vec![
                    DialectEntry {
                        refset_id: us,
                        acceptability: vec![AcceptabilityValue::Preferred],
                    },
                    DialectEntry {
                        refset_id: gb,
                        acceptability: vec![AcceptabilityValue::Concept(preferred)],
                    },
                ],
                acceptability: vec![
                    AcceptabilityValue::Acceptable,
                    AcceptabilityValue::Preferred,
                ],
            })]
        );

        assert!(parse("404684003 {{ D dialectId = () }}").is_err());
    }

    #[test]
    fn dialect_and_acceptability_sets_require_separators_and_stay_unmixed() {
        let us = SctId::parse("900000000000509007").unwrap();
        let gb = SctId::parse("900000000000508004").unwrap();
        let preferred = SctId::parse("900000000000548007").unwrap();
        let acceptable = SctId::parse("900000000000549004").unwrap();

        for bad in [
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
            "* {{ D dialectId = (900000000000509007|US|/*c*/900000000000508004) }}",
            "* {{ D dialectId = (900000000000509007(preferred)/*c*/900000000000508004) }}",
            "* {{ D dialect = (en-us(preferred)/*c*/en-gb) }}",
        ] {
            let EC::DescriptionFilter { filters, .. } = parse(good).unwrap() else {
                panic!("expected description filter for {good}");
            };
            assert!(matches!(
                filters.as_slice(),
                [DescriptionFilterKind::Dialect(DialectFilter { dialects, .. })]
                    if dialects.len() == 2 && dialects[0].refset_id == us && dialects[1].refset_id == gb
            ));
        }

        let EC::DescriptionFilter { filters, .. } = parse(
            "* {{ D dialectId = 900000000000509007 (900000000000548007|Pref|/*c*/900000000000549004) }}",
        )
        .unwrap() else {
            panic!("expected description filter");
        };
        assert_eq!(
            filters,
            vec![DescriptionFilterKind::Dialect(DialectFilter {
                negated: false,
                dialects: vec![DialectEntry {
                    refset_id: us,
                    acceptability: Vec::new(),
                }],
                acceptability: vec![
                    AcceptabilityValue::Concept(preferred),
                    AcceptabilityValue::Concept(acceptable),
                ],
            })]
        );

        let EC::DescriptionFilter { filters, .. } =
            parse("* {{ D dialectId = 900000000000509007 (preferred/*c*/acceptable) }}").unwrap()
        else {
            panic!("expected description filter");
        };
        assert_eq!(
            filters,
            vec![DescriptionFilterKind::Dialect(DialectFilter {
                negated: false,
                dialects: vec![DialectEntry {
                    refset_id: us,
                    acceptability: Vec::new(),
                }],
                acceptability: vec![
                    AcceptabilityValue::Preferred,
                    AcceptabilityValue::Acceptable
                ],
            })]
        );
    }

    #[test]
    fn parses_official_dialect_aliases_and_acceptability_sets() {
        for &(alias, refset_id) in DIALECT_ALIASES {
            assert_eq!(SctId::parse(&refset_id.to_string()).unwrap(), refset_id);
            let query = format!("404684003 {{{{ D dialect = {alias} }}}}");
            let EC::DescriptionFilter { filters, .. } = parse(&query).unwrap() else {
                panic!("expected a description filter for {alias}");
            };
            assert!(matches!(
                filters.as_slice(),
                [DescriptionFilterKind::Dialect(DialectFilter { dialects, .. })]
                    if dialects[0].refset_id == refset_id
            ));
        }

        let EC::DescriptionFilter { filters, .. } =
            parse("404684003 {{ D dialect != (EN-US (preferred) en-gb) (acceptable preferred) }}")
                .unwrap()
        else {
            panic!("expected a description filter");
        };
        assert_eq!(
            filters,
            vec![DescriptionFilterKind::Dialect(DialectFilter {
                negated: true,
                dialects: vec![
                    DialectEntry {
                        refset_id: constants::US_ENGLISH_LANGUAGE_REFSET,
                        acceptability: vec![AcceptabilityValue::Preferred],
                    },
                    DialectEntry {
                        refset_id: constants::GB_ENGLISH_LANGUAGE_REFSET,
                        acceptability: Vec::new(),
                    },
                ],
                acceptability: vec![
                    AcceptabilityValue::Acceptable,
                    AcceptabilityValue::Preferred,
                ],
            })]
        );
        assert!(matches!(
            parse("404684003 {{ D dialect = en-unknown }}"),
            Err(EclError::UnknownDialectAlias { alias, .. }) if alias == "en-unknown"
        ));
        for invalid in ["()", "123", "en-us (bogus)"] {
            let query = format!("404684003 {{{{ D dialect = {invalid} }}}}");
            assert!(parse(&query).is_err(), "{query}");
        }
    }

    #[test]
    fn rejects_unimplemented_filter_kinds_by_name() {
        // `moduleId`/`effectiveTime` inside `{{ D }}` are implemented now:
        // they filter the *description's* own columns, which the store has.
        for input in [
            "404684003 {{ D moduleId = 900000000000207008 }}",
            "404684003 {{ D effectiveTime >= \"20240101\" }}",
        ] {
            assert!(parse(input).is_ok(), "{input} should parse");
        }
        // `language` is implemented, but its code is a bare word, not a
        // quoted string — the quoted form is rejected by name.
        assert!(matches!(
            parse("404684003 {{ D language = \"en\" }}"),
            Err(EclError::UnexpectedToken { .. })
        ));
        assert!(parse("404684003 {{ D language = en }}").is_ok());
        assert!(parse("404684003 {{ D dialect = en-us }}").is_ok());
        // A filter keyword this lexer doesn't tokenize is a `Word`, and
        // the parser rejects it as an unknown keyword — the same error
        // the lexer used to raise, from the place that can tell.
        assert!(matches!(
            parse("404684003 {{ D caseSignificance = ci }}"),
            Err(EclError::UnexpectedKeyword { .. })
        ));
    }

    #[test]
    fn parses_concept_filter_active() {
        let expr = parse("<< 404684003 {{ C active = true }}").unwrap();
        match expr {
            EC::ConceptFilter { inner, filters } => {
                assert_eq!(
                    *inner,
                    EC::Simple(SimpleExpressionConstraint {
                        op: HierarchyOp::DescendantOrSelfOf,
                        focus: FocusConcept::Concept {
                            id: concept("404684003"),
                            term: None
                        },
                    })
                );
                assert_eq!(filters.len(), 1);
                assert!(matches!(
                    filters[0],
                    crate::ast::ConceptFilterKind::Active(crate::ast::ActiveFilter {
                        negated: false,
                        value: crate::ast::ActiveValue::True,
                    })
                ));
            }
            other => panic!("expected ConceptFilter, got {other:?}"),
        }

        // `!=`, `false`, and `*` all parse too.
        let expr = parse("404684003 {{ C active != false }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => assert!(matches!(
                filters[0],
                crate::ast::ConceptFilterKind::Active(crate::ast::ActiveFilter {
                    negated: true,
                    value: crate::ast::ActiveValue::False,
                })
            )),
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
        let expr = parse("404684003 {{ C active = * }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => assert!(matches!(
                filters[0],
                crate::ast::ConceptFilterKind::Active(crate::ast::ActiveFilter {
                    negated: false,
                    value: crate::ast::ActiveValue::Wildcard,
                })
            )),
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
    }

    #[test]
    fn concept_filter_applies_before_refinement_and_supports_chaining() {
        // `{{ }}` binds to the focus concept before `:` wraps the result
        // in a refinement — the refinement's focus should be the
        // filtered expression, not the other way around.
        let expr = parse("404684003 {{ C active = true }} : 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined { focus, .. } => {
                assert!(matches!(*focus, EC::ConceptFilter { .. }));
            }
            other => panic!("expected Refined, got {other:?}"),
        }

        // Multiple `{{ C ... }}` blocks chain, each wrapping the last.
        let expr = parse("404684003 {{ C active = true }} {{ C active != false }}").unwrap();
        match expr {
            EC::ConceptFilter { inner, .. } => {
                assert!(matches!(*inner, EC::ConceptFilter { .. }));
            }
            other => panic!("expected ConceptFilter, got {other:?}"),
        }

        // A comma-separated list of filters ANDs together (`,` is an
        // alternate spelling for AND everywhere in this lexer).
        let expr = parse("404684003 {{ C active = true, active != false }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => assert_eq!(filters.len(), 2),
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
    }

    #[test]
    fn parses_concept_filter_definition_status() {
        let expr = parse("404684003 {{ C definitionStatus = primitive }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => {
                assert_eq!(filters.len(), 1);
                assert!(matches!(
                    filters[0],
                    crate::ast::ConceptFilterKind::DefinitionStatus(
                        crate::ast::DefinitionStatusFilter {
                            negated: false,
                            ref values,
                        }
                    ) if values == &[crate::ast::DefinitionStatusValue::Primitive]
                ));
            }
            other => panic!("expected ConceptFilter, got {other:?}"),
        }

        // `!=` negates.
        let expr = parse("404684003 {{ C definitionStatus != defined }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => assert!(matches!(
                filters[0],
                crate::ast::ConceptFilterKind::DefinitionStatus(
                    crate::ast::DefinitionStatusFilter { negated: true, .. }
                )
            )),
            other => panic!("expected ConceptFilter, got {other:?}"),
        }

        // `definitionStatusTokenSet`: a parenthesized list of both tokens.
        let expr = parse("404684003 {{ C definitionStatus = (primitive defined) }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => match &filters[0] {
                crate::ast::ConceptFilterKind::DefinitionStatus(
                    crate::ast::DefinitionStatusFilter { values, .. },
                ) => assert_eq!(
                    values,
                    &[
                        crate::ast::DefinitionStatusValue::Primitive,
                        crate::ast::DefinitionStatusValue::Defined
                    ]
                ),
                other => panic!("expected DefinitionStatus, got {other:?}"),
            },
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
    }

    #[test]
    fn parses_concept_filter_module() {
        let expr = parse("404684003 {{ C moduleId = 900000000000207008 }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => match &filters[0] {
                crate::ast::ConceptFilterKind::Module(crate::ast::ModuleFilter {
                    negated,
                    value,
                }) => {
                    assert!(!negated);
                    assert_eq!(
                        **value,
                        EC::Simple(SimpleExpressionConstraint {
                            op: HierarchyOp::SelfOnly,
                            focus: FocusConcept::Concept {
                                id: concept("900000000000207008"),
                                term: None
                            },
                        })
                    );
                }
                other => panic!("expected Module, got {other:?}"),
            },
            other => panic!("expected ConceptFilter, got {other:?}"),
        }

        // `!=`, and a full hierarchy expression as the value (not just a
        // plain concept reference — same `subExpressionConstraint`
        // treatment as attribute names/values).
        let expr = parse("404684003 {{ C moduleId != << 900000000000207008 }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => match &filters[0] {
                crate::ast::ConceptFilterKind::Module(crate::ast::ModuleFilter {
                    negated,
                    value,
                }) => {
                    assert!(negated);
                    assert!(matches!(
                        **value,
                        EC::Simple(SimpleExpressionConstraint {
                            op: HierarchyOp::DescendantOrSelfOf,
                            ..
                        })
                    ));
                }
                other => panic!("expected Module, got {other:?}"),
            },
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
    }

    #[test]
    fn parses_concept_filter_effective_time() {
        let expr = parse("404684003 {{ C effectiveTime = \"20190731\" }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => match &filters[0] {
                crate::ast::ConceptFilterKind::EffectiveTime(crate::ast::EffectiveTimeFilter {
                    operator,
                    values,
                }) => {
                    assert!(matches!(operator, crate::ast::TimeComparisonOp::Eq));
                    assert_eq!(values, &[EffectiveTime::parse("20190731").unwrap()]);
                }
                other => panic!("expected EffectiveTime, got {other:?}"),
            },
            other => panic!("expected ConceptFilter, got {other:?}"),
        }

        // All six comparison operators parse.
        for (src, expect_op) in [
            ("!=", crate::ast::TimeComparisonOp::NotEq),
            ("<=", crate::ast::TimeComparisonOp::Le),
            ("<", crate::ast::TimeComparisonOp::Lt),
            (">=", crate::ast::TimeComparisonOp::Ge),
            (">", crate::ast::TimeComparisonOp::Gt),
        ] {
            let expr = parse(&format!(
                "404684003 {{{{ C effectiveTime {src} \"20190731\" }}}}"
            ))
            .unwrap();
            match expr {
                EC::ConceptFilter { filters, .. } => match &filters[0] {
                    crate::ast::ConceptFilterKind::EffectiveTime(
                        crate::ast::EffectiveTimeFilter { operator, .. },
                    ) => assert_eq!(*operator, expect_op, "operator for {src}"),
                    other => panic!("expected EffectiveTime, got {other:?}"),
                },
                other => panic!("expected ConceptFilter, got {other:?}"),
            }
        }

        // A `timeValueSet`.
        let expr = parse("404684003 {{ C effectiveTime >= (\"20190731\" \"20200131\") }}").unwrap();
        match expr {
            EC::ConceptFilter { filters, .. } => match &filters[0] {
                crate::ast::ConceptFilterKind::EffectiveTime(crate::ast::EffectiveTimeFilter {
                    values,
                    ..
                }) => assert_eq!(
                    values,
                    &[
                        EffectiveTime::parse("20190731").unwrap(),
                        EffectiveTime::parse("20200131").unwrap()
                    ]
                ),
                other => panic!("expected EffectiveTime, got {other:?}"),
            },
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
    }

    #[test]
    fn rejects_malformed_effective_time_filter_value() {
        assert!(matches!(
            parse("404684003 {{ C effectiveTime = \"2019073\" }}"),
            Err(EclError::InvalidEffectiveTime { .. })
        ));
        assert!(matches!(
            parse("404684003 {{ C effectiveTime = \"20191331\" }}"),
            Err(EclError::InvalidEffectiveTime { .. })
        ));
        assert!(matches!(
            parse("404684003 {{ C effectiveTime = \"21000229\" }}"),
            Err(EclError::InvalidEffectiveTime {
                source: snomed_core::EffectiveTimeError::Range,
                ..
            })
        ));
    }

    #[test]
    fn parses_refset_containing_any() {
        assert_eq!(
            parse("^R 73211009").unwrap(),
            EC::RefsetContaining {
                concepts: RefsetOperand::Id {
                    id: SctId::parse("73211009").unwrap(),
                    term: None,
                },
            }
        );
        assert_eq!(
            parse("^R *").unwrap(),
            EC::RefsetContaining {
                concepts: RefsetOperand::Wildcard,
            }
        );
        assert!(matches!(
            parse("^R (< 73211009)").unwrap(),
            EC::RefsetContaining {
                concepts: RefsetOperand::Expression(_),
            }
        ));
    }

    /// `refsetOperator` sits inside `constraintOperator`, so `^R` takes a
    /// hierarchy prefix like `^` does.
    #[test]
    fn parses_a_hierarchy_prefix_on_refset_containing_any() {
        let EC::Operated { op, inner } = parse("< ^R 73211009").unwrap() else {
            panic!("expected an operated expression");
        };
        assert_eq!(op, HierarchyOp::DescendantOf);
        assert!(matches!(*inner, EC::RefsetContaining { .. }));
    }

    #[test]
    fn parses_a_member_filter_constraint_after_refset_containing_any() {
        let EC::RefsetContainingFilter { concepts, filters } =
            parse("^R 73211009 {{ M active = true }}").unwrap()
        else {
            panic!("expected a refset-containing filter");
        };
        assert_eq!(
            concepts,
            RefsetOperand::Id {
                id: SctId::parse("73211009").unwrap(),
                term: None,
            }
        );
        assert_eq!(filters.len(), 1);
        assert!(matches!(
            filters[0],
            crate::ast::MemberFilterKind::Active(crate::ast::ActiveFilter {
                negated: false,
                value: ActiveValue::True,
            })
        ));
    }

    /// Chained `{{ M }} {{ M }}` after `^R`, mirroring
    /// `chained_member_filter_blocks_merge_against_the_same_refsets`.
    #[test]
    fn chained_member_filter_blocks_merge_after_refset_containing_any() {
        let EC::RefsetContainingFilter { concepts, filters } =
            parse("^R 73211009 {{ M active = true }} {{ M moduleId = 900000000000207008 }}")
                .unwrap()
        else {
            panic!("expected a refset-containing filter");
        };
        assert_eq!(
            concepts,
            RefsetOperand::Id {
                id: SctId::parse("73211009").unwrap(),
                term: None,
            }
        );
        assert_eq!(filters.len(), 2);
    }

    /// A `constraintOperator` before `^R` wraps *outside* the member
    /// filter, mirroring `a_hierarchy_prefix_wraps_outside_a_member_filter`.
    #[test]
    fn a_hierarchy_prefix_wraps_outside_a_refset_containing_filter() {
        let EC::Operated { op, inner } = parse("< ^R 73211009 {{ M active = true }}").unwrap()
        else {
            panic!("expected an operated expression");
        };
        assert_eq!(op, HierarchyOp::DescendantOf);
        assert!(matches!(*inner, EC::RefsetContainingFilter { .. }));
    }

    /// `memberOf = "^" [ ws "[" ... "]" ]` parses named and wildcard field
    /// selections, with optional trailing `{{ M ... }}` filters (spec/10).
    #[test]
    fn parses_member_of_field_selection() {
        assert_eq!(
            parse("^ [targetComponentId, mapTarget] 734138000").unwrap(),
            ExpressionConstraint::MemberFieldSelection {
                fields: FieldSelection::Fields(vec![
                    "targetComponentId".to_owned(),
                    "mapTarget".to_owned(),
                ]),
                refsets: RefsetOperand::Id {
                    id: SctId::parse("734138000").unwrap(),
                    term: None,
                },
                filters: Vec::new(),
            }
        );
        assert_eq!(
            parse("^ [*] 734138000").unwrap(),
            ExpressionConstraint::MemberFieldSelection {
                fields: FieldSelection::Wildcard,
                refsets: RefsetOperand::Id {
                    id: SctId::parse("734138000").unwrap(),
                    term: None,
                },
                filters: Vec::new(),
            }
        );
        assert!(matches!(
            parse("^ [active, moduleId, effectiveTime, typeId] 734138000 {{ M active = true }}")
                .unwrap(),
            ExpressionConstraint::MemberFieldSelection { filters, .. } if filters.len() == 1
        ));
        assert!(parse("^ [] 734138000").is_err());
        assert!(parse("^R [targetComponentId] 734138000").is_err());
    }

    #[test]
    fn parses_dot_notation() {
        let Ok(ExpressionConstraint::Dotted { focus, attribute }) = parse("404684003 . 363698007")
        else {
            panic!("expected a dotted expression");
        };
        assert!(matches!(
            *focus,
            ExpressionConstraint::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::SelfOnly,
                focus: FocusConcept::Concept { .. },
            })
        ));
        assert!(matches!(
            *attribute,
            ExpressionConstraint::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::SelfOnly,
                focus: FocusConcept::Concept { .. },
            })
        ));
    }

    /// `eclAttributeName = subExpressionConstraint`, so the attribute may
    /// carry a hierarchy prefix and a term — same as a refinement's.
    #[test]
    fn parses_dot_notation_with_a_hierarchy_prefixed_attribute() {
        let Ok(ExpressionConstraint::Dotted { attribute, .. }) =
            parse("< 19829001 . << 116676008 |Associated morphology|")
        else {
            panic!("expected a dotted expression");
        };
        assert!(matches!(
            *attribute,
            ExpressionConstraint::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::DescendantOrSelfOf,
                focus: FocusConcept::Concept { .. },
            })
        ));
    }

    /// spec/10 rule 15: `A . x . y` is `(A . x) . y`. The inner `Dotted`
    /// must be the *focus* of the outer one, never its attribute — which
    /// is what would happen if `parse_sub_expression_constraint` consumed
    /// dots while parsing the attribute name.
    #[test]
    fn a_dotted_chain_associates_left() {
        let Ok(ExpressionConstraint::Dotted { focus, attribute }) =
            parse("404684003 . 363698007 . 116676008")
        else {
            panic!("expected a dotted expression");
        };
        assert!(matches!(*focus, ExpressionConstraint::Dotted { .. }));
        assert!(matches!(*attribute, ExpressionConstraint::Simple(_)));
    }

    /// A dotted chain is an alternative to `compoundExpressionConstraint`,
    /// not an operand of one; parentheses make the intent explicit.
    #[test]
    fn a_dotted_chain_does_not_combine_with_and_without_parentheses() {
        assert!(matches!(
            parse("404684003 . 363698007 AND 404684003"),
            Err(EclError::UnexpectedToken {
                expected: "end of input",
                ..
            })
        ));
        assert!(matches!(
            parse("(404684003 . 363698007) AND 404684003"),
            Ok(ExpressionConstraint::And(_))
        ));
    }

    /// A `.` where no production expects one still fails, and it fails at
    /// the `.` rather than being absorbed into an attribute name.
    #[test]
    fn rejects_a_dot_inside_an_attribute_name() {
        assert!(parse("< 404684003 : 363698007 . 116676008 = *").is_err());
    }

    #[test]
    fn parses_top_and_bottom_over_every_focus_shape() {
        assert!(matches!(
            parse("!!> 404684003"),
            Ok(ExpressionConstraint::Top(inner))
                if matches!(*inner, ExpressionConstraint::Simple(_))
        ));
        assert!(matches!(
            parse("!!< (404684003 OR 64572001)"),
            Ok(ExpressionConstraint::Bottom(inner))
                if matches!(*inner, ExpressionConstraint::Or(_))
        ));

        let ExpressionConstraint::Top(inner) =
            parse("!!> ^ 447562003 {{ M active = true }}").unwrap()
        else {
            panic!("expected top-of-set wrapper");
        };
        assert!(matches!(*inner, ExpressionConstraint::MemberFilter { .. }));

        let ExpressionConstraint::Bottom(inner) =
            parse("!!< ^R 73211009 {{ M active = true }}").unwrap()
        else {
            panic!("expected bottom-of-set wrapper");
        };
        assert!(matches!(
            *inner,
            ExpressionConstraint::RefsetContainingFilter { .. }
        ));

        assert!(matches!(
            parse("!!>"),
            Err(EclError::UnexpectedToken { .. })
        ));
    }

    #[test]
    fn parses_history_supplement_profiles_and_explicit_refsets() {
        for (suffix, expected) in [
            ("", HistorySupplement::Maximum),
            ("-MIN", HistorySupplement::Minimum),
            ("-MOD", HistorySupplement::Moderate),
            ("-MAX", HistorySupplement::Maximum),
        ] {
            let query = format!("404684003 {{{{+HISTORY{suffix}}}}}");
            let ExpressionConstraint::History { supplement, .. } = parse(&query).unwrap() else {
                panic!("expected history supplement for {query}");
            };
            assert_eq!(supplement, expected);
        }
        assert!(matches!(
            parse("404684003 {{+HISTORY (*)}}"),
            Ok(ExpressionConstraint::History {
                supplement: HistorySupplement::Maximum,
                ..
            })
        ));
        assert!(matches!(
            parse("404684003 {{+HISTORY (900000000000527005 OR 900000000000526001)}}"),
            Ok(ExpressionConstraint::History {
                supplement: HistorySupplement::Refsets(_),
                ..
            })
        ));
        for malformed in [
            "404684003 {{+HISTORY-BOGUS}}",
            "404684003 {{+123}}",
            "404684003 {{+HISTORY ()}}",
        ] {
            assert!(parse(malformed).is_err(), "{malformed}");
        }
        assert!(parse("404684003 {{+HISTORY-MIN (*)}}").is_err());
    }

    /// RF2 concrete values have numeric and string wire forms only. ECL's
    /// boolean form is therefore rejected explicitly rather than being
    /// mistaken for a concept expression (spec/10 rule 9).
    #[test]
    fn rejects_boolean_concrete_values_with_a_named_error() {
        for comparison in ["= true", "!= false"] {
            let query = format!("404684003 : 116676008 {comparison}");
            assert!(matches!(
                parse(&query),
                Err(EclError::NotYetImplemented {
                    feature: "boolean concrete value comparisons",
                    ..
                })
            ));
        }
    }

    #[test]
    fn parses_numeric_concrete_value_comparisons() {
        let cases: &[(&str, crate::ast::NumericComparisonOp, &str)] = &[
            (
                "404684003 : 116676008 = #10",
                crate::ast::NumericComparisonOp::Eq,
                "10",
            ),
            (
                "404684003 : 116676008 != #10",
                crate::ast::NumericComparisonOp::NotEq,
                "10",
            ),
            (
                "404684003 : 116676008 <= #10",
                crate::ast::NumericComparisonOp::Le,
                "10",
            ),
            (
                "404684003 : 116676008 < #10",
                crate::ast::NumericComparisonOp::Lt,
                "10",
            ),
            (
                "404684003 : 116676008 >= #10",
                crate::ast::NumericComparisonOp::Ge,
                "10",
            ),
            (
                "404684003 : 116676008 > #10",
                crate::ast::NumericComparisonOp::Gt,
                "10",
            ),
            (
                "404684003 : 116676008 >= #-2.5",
                crate::ast::NumericComparisonOp::Ge,
                "-2.5",
            ),
        ];
        for (expr, expected_op, expected_value) in cases {
            match parse(expr).unwrap() {
                EC::Refined {
                    refinement: crate::ast::RefinementConstraint::Attribute(a),
                    ..
                } => match a.comparison {
                    crate::ast::AttributeComparison::Numeric { operator, value } => {
                        assert_eq!(operator, *expected_op, "for `{expr}`");
                        assert_eq!(value, *expected_value, "for `{expr}`");
                    }
                    other => panic!("expected Numeric for `{expr}`, got {other:?}"),
                },
                other => panic!("expected Refined for `{expr}`, got {other:?}"),
            }
        }
    }

    #[test]
    fn parses_string_concrete_value_comparisons() {
        let expr = parse("404684003 : 116676008 = \"250mg\"").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => match a.comparison {
                crate::ast::AttributeComparison::String { negated, values } => {
                    assert!(!negated);
                    assert_eq!(values, vec!["250mg".to_string()]);
                }
                other => panic!("expected String, got {other:?}"),
            },
            other => panic!("expected Refined, got {other:?}"),
        }

        let expr = parse("404684003 : 116676008 != \"250mg\"").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => match a.comparison {
                crate::ast::AttributeComparison::String { negated, .. } => assert!(negated),
                other => panic!("expected String, got {other:?}"),
            },
            other => panic!("expected Refined, got {other:?}"),
        }
    }

    #[test]
    fn rejects_reverse_flag_combined_with_a_concrete_value_comparison() {
        assert!(matches!(
            parse("404684003 : R 116676008 = #10"),
            Err(EclError::NotYetImplemented { .. })
        ));
        assert!(matches!(
            parse("404684003 : R 116676008 = \"250mg\""),
            Err(EclError::NotYetImplemented { .. })
        ));
        // Reverse still works fine with a plain expression comparison.
        assert!(parse("404684003 : R 116676008 = 79654002").is_ok());
    }

    #[test]
    fn parses_concrete_string_set() {
        let expr = parse("404684003 : 116676008 = (\"a\" \"b\" \"c\")").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => match a.comparison {
                crate::ast::AttributeComparison::String { negated, values } => {
                    assert!(!negated);
                    assert_eq!(
                        values,
                        vec!["a".to_string(), "b".to_string(), "c".to_string()]
                    );
                }
                other => panic!("expected String, got {other:?}"),
            },
            other => panic!("expected Refined, got {other:?}"),
        }

        // `!=` and a single-element set both work too.
        let expr = parse("404684003 : 116676008 != (\"a\")").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => match a.comparison {
                crate::ast::AttributeComparison::String { negated, values } => {
                    assert!(negated);
                    assert_eq!(values, vec!["a".to_string()]);
                }
                other => panic!("expected String, got {other:?}"),
            },
            other => panic!("expected Refined, got {other:?}"),
        }
    }

    #[test]
    fn concrete_string_set_still_allows_a_parenthesized_expression_value() {
        // `(` right after `=` is only a concreteStringSet when the very
        // next token is a quoted string — otherwise it's the existing
        // parenthesized-subExpressionConstraint case, unaffected by this
        // feature (a regression check for the shared `LParen` branch).
        let expr = parse("404684003 : 116676008 = (<< 79654002)").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => assert!(matches!(
                a.comparison,
                crate::ast::AttributeComparison::Expression { .. }
            )),
            other => panic!("expected Refined, got {other:?}"),
        }
    }

    #[test]
    fn parses_a_single_attribute_refinement() {
        let expr = parse("< 404684003 : 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined { focus, refinement } => {
                assert_eq!(
                    *focus,
                    EC::Simple(SimpleExpressionConstraint {
                        op: HierarchyOp::DescendantOf,
                        focus: FocusConcept::Concept {
                            id: concept("404684003"),
                            term: None
                        },
                    })
                );
                match refinement {
                    crate::ast::RefinementConstraint::Attribute(a) => {
                        assert_eq!(
                            *a.attribute,
                            EC::Simple(SimpleExpressionConstraint {
                                op: HierarchyOp::SelfOnly,
                                focus: FocusConcept::Concept {
                                    id: concept("116676008"),
                                    term: None
                                },
                            })
                        );
                        match &a.comparison {
                            crate::ast::AttributeComparison::Expression { negated, value } => {
                                assert!(!negated);
                                assert_eq!(
                                    **value,
                                    EC::Simple(SimpleExpressionConstraint {
                                        op: HierarchyOp::SelfOnly,
                                        focus: FocusConcept::Concept {
                                            id: concept("79654002"),
                                            term: None
                                        },
                                    })
                                );
                            }
                            other => panic!("expected Expression, got {other:?}"),
                        }
                    }
                    other => panic!("expected Attribute, got {other:?}"),
                }
            }
            other => panic!("expected Refined, got {other:?}"),
        }
    }

    #[test]
    fn parses_negated_attribute_refinement() {
        let expr = parse("404684003 : 116676008 != 79654002").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => match &a.comparison {
                crate::ast::AttributeComparison::Expression { negated, .. } => {
                    assert!(negated);
                }
                other => panic!("expected Expression, got {other:?}"),
            },
            other => panic!("expected a negated Attribute refinement, got {other:?}"),
        }
    }

    #[test]
    fn parses_and_or_refinement_chains() {
        assert!(matches!(
            parse("404684003 : 116676008 = 79654002 AND 363698007 = 39057004").unwrap(),
            EC::Refined { refinement: crate::ast::RefinementConstraint::And(v), .. } if v.len() == 2
        ));
        assert!(matches!(
            parse("404684003 : 116676008 = 79654002 OR 116676008 = 4147007").unwrap(),
            EC::Refined { refinement: crate::ast::RefinementConstraint::Or(v), .. } if v.len() == 2
        ));
    }

    #[test]
    fn parses_hierarchy_prefixed_attribute_value() {
        let expr = parse("404684003 : 116676008 = << 79654002").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => match &a.comparison {
                crate::ast::AttributeComparison::Expression { value, .. } => {
                    assert_eq!(
                        **value,
                        EC::Simple(SimpleExpressionConstraint {
                            op: HierarchyOp::DescendantOrSelfOf,
                            focus: FocusConcept::Concept {
                                id: concept("79654002"),
                                term: None
                            },
                        })
                    );
                }
                other => panic!("expected Expression, got {other:?}"),
            },
            other => panic!("expected an Attribute refinement, got {other:?}"),
        }
    }

    #[test]
    fn parenthesized_refinement_groups() {
        let expr = parse(
            "404684003 : (116676008 = 79654002 OR 116676008 = 4147007) AND 363698007 = 39057004",
        )
        .unwrap();
        assert!(matches!(
            expr,
            EC::Refined { refinement: crate::ast::RefinementConstraint::And(v), .. } if v.len() == 2
        ));
    }

    /// `(` starts a refinement or an attribute name; what follows the
    /// matching `)` tells which (spec/10-ecl-refinements.md).
    #[test]
    fn an_attribute_name_may_be_in_parentheses() {
        fn only_attribute(refinement: RefinementConstraint) -> AttributeConstraint {
            match refinement {
                RefinementConstraint::Attribute(attribute) => attribute,
                RefinementConstraint::Group(group) => only_attribute(*group.attributes),
                other => panic!("expected one attribute, got {other:?}"),
            }
        }
        let name = "(116676008 OR (363698007 AND <<116676008))";
        for (name, rest) in [
            (name, "= 79654002"),
            (name, "!= 79654002"),
            (name, "< #5"),
            (name, "<= #5"),
            (name, "> #5"),
            (name, ">= #5"),
            ("(116676008 OR 363698007) {{ C active = true }}", "= *"),
        ] {
            for text in [
                format!("404684003 : {name} {rest}"),
                format!("404684003 : ({name} {rest})"),
                format!("404684003 : {{ {name} {rest} }}"),
                format!("404684003 : {{ ({name} {rest}) }}"),
            ] {
                let EC::Refined { refinement, .. } = parse(&text).unwrap() else {
                    panic!("not refined: {text}");
                };
                assert_eq!(
                    *only_attribute(refinement).attribute,
                    parse(name).unwrap(),
                    "{text}"
                );
            }
        }
        for unfinished in [
            "404684003 : (116676008 = 79654002",
            "404684003 : (116676008 = @",
            "404684003 : (116676008 = 79654002) @",
            "404684003 : (116676008 OR 363698007)",
        ] {
            assert!(parse(unfinished).is_err(), "{unfinished}");
        }
    }

    #[test]
    fn rejects_mixed_refinement_operators_without_parens() {
        let err = parse(
            "404684003 : 116676008 = 79654002 AND 363698007 = 39057004 OR 116676008 = 4147007",
        )
        .unwrap_err();
        assert!(
            matches!(
                err,
                EclError::MixedOperators {
                    first: "AND",
                    found: "OR",
                    ..
                }
            ),
            "{err}"
        );
    }

    #[test]
    fn parses_attribute_cardinality() {
        let expr = parse("404684003 : [0..1] 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => {
                assert_eq!(
                    a.cardinality,
                    crate::ast::Cardinality {
                        min: 0,
                        max: Some(1)
                    }
                );
            }
            other => panic!("expected an Attribute refinement, got {other:?}"),
        }
    }

    /// RCA-TEST-8: `min > max` is a parse error naming the bounds and
    /// pointing at the `[`; equal bounds, `0..0` and `*` stay valid.
    #[test]
    fn rejects_cardinality_min_above_max() {
        for (src, pos, min, max) in [
            ("404684003 : [3..1] 116676008 = 79654002", 12, 3, 1),
            ("404684003 : [1..0] 116676008 = 79654002", 12, 1, 0),
            ("404684003 : { [2..1] 116676008 = 79654002 }", 14, 2, 1),
        ] {
            let err = parse(src).unwrap_err();
            assert_eq!(err, EclError::InvalidCardinality { pos, min, max }, "{src}");
            let msg = err.to_string();
            assert!(msg.contains(&format!("[{min}..{max}]")), "{msg}");
            assert!(msg.contains(&format!("position {pos}")), "{msg}");
        }
    }

    #[test]
    fn rejects_cardinality_bounds_with_a_leading_zero() {
        for bad in ["[01..2]", "[1..02]", "[00..1]"] {
            let error = parse(&format!("404684003 : {bad} 363698007 = *")).unwrap_err();
            assert!(
                error.to_string().contains("without a leading zero"),
                "{bad}"
            );
        }
        assert!(parse("404684003 : [0..10] 363698007 = *").is_ok());
    }

    #[test]
    fn an_unknown_word_reports_what_was_expected_there() {
        let message = |input: &str| parse(input).unwrap_err().to_string();
        assert!(message("404684003 XOR 64572001").contains("`XOR`"));
        let filter = message("404684003 {{ C colour = 1 }}");
        assert!(
            filter.contains("`colour`") && !filter.contains("MINUS"),
            "{filter}"
        );
        for long in LONG_FORM_OPERATORS {
            let message = message(&format!("{long} 404684003"));
            assert!(message.contains("long form"), "{long}: {message}");
        }
    }

    #[test]
    fn accepts_cardinality_min_not_above_max() {
        for (src, min, max) in [
            ("[1..1]", 1, Some(1)),
            ("[2..2]", 2, Some(2)),
            ("[0..0]", 0, Some(0)),
            ("[0..*]", 0, None),
            ("[5..*]", 5, None),
        ] {
            let expr = parse(&format!("404684003 : {src} 116676008 = 79654002")).unwrap();
            match expr {
                EC::Refined {
                    refinement: crate::ast::RefinementConstraint::Attribute(a),
                    ..
                } => assert_eq!(a.cardinality, crate::ast::Cardinality { min, max }, "{src}"),
                other => panic!("expected an Attribute refinement, got {other:?}"),
            }
        }
    }

    #[test]
    fn parses_unbounded_cardinality_max() {
        let expr = parse("404684003 : [2..*] 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => {
                assert_eq!(a.cardinality, crate::ast::Cardinality { min: 2, max: None });
            }
            other => panic!("expected an Attribute refinement, got {other:?}"),
        }
    }

    #[test]
    fn attribute_without_cardinality_defaults_to_one_to_many() {
        let expr = parse("404684003 : 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => {
                assert_eq!(a.cardinality, crate::ast::Cardinality::default());
                assert_eq!(a.cardinality, crate::ast::Cardinality { min: 1, max: None });
            }
            other => panic!("expected an Attribute refinement, got {other:?}"),
        }
    }

    #[test]
    fn parses_reverse_flag() {
        let expr = parse("< 91723000 : R 363698007 = < 125605004").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => {
                assert!(a.reverse);
                assert_eq!(
                    *a.attribute,
                    EC::Simple(SimpleExpressionConstraint {
                        op: HierarchyOp::SelfOnly,
                        focus: FocusConcept::Concept {
                            id: concept("363698007"),
                            term: None
                        },
                    })
                );
            }
            other => panic!("expected an Attribute refinement, got {other:?}"),
        }
    }

    #[test]
    fn parses_hierarchy_prefixed_attribute_name() {
        // `eclAttributeName = subExpressionConstraint` per the official
        // grammar: the attribute name itself can carry a hierarchy prefix,
        // not just the value side.
        let expr = parse("404684003 : << 363698007 = 125605004").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Attribute(a),
                ..
            } => {
                assert_eq!(
                    *a.attribute,
                    EC::Simple(SimpleExpressionConstraint {
                        op: HierarchyOp::DescendantOrSelfOf,
                        focus: FocusConcept::Concept {
                            id: concept("363698007"),
                            term: None
                        },
                    })
                );
            }
            other => panic!("expected an Attribute refinement, got {other:?}"),
        }
    }

    #[test]
    fn parses_attribute_group_with_default_cardinality() {
        let expr = parse("404684003 : { 116676008 = 79654002 }").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Group(g),
                ..
            } => {
                assert_eq!(g.cardinality, crate::ast::Cardinality::default());
                assert!(matches!(
                    *g.attributes,
                    crate::ast::RefinementConstraint::Attribute(_)
                ));
            }
            other => panic!("expected a Group refinement, got {other:?}"),
        }
    }

    #[test]
    fn parses_attribute_group_with_explicit_cardinality_and_and_or_body() {
        let expr =
            parse("404684003 : [1..2] { 116676008 = 79654002 AND 363698007 = 4147007 }").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Group(g),
                ..
            } => {
                assert_eq!(
                    g.cardinality,
                    crate::ast::Cardinality {
                        min: 1,
                        max: Some(2)
                    }
                );
                assert!(matches!(
                    *g.attributes,
                    crate::ast::RefinementConstraint::And(ref v) if v.len() == 2
                ));
            }
            other => panic!("expected a Group refinement, got {other:?}"),
        }
    }

    #[test]
    fn parses_attribute_level_cardinality_inside_a_group() {
        let expr = parse("404684003 : { [2..*] 116676008 = 79654002 }").unwrap();
        match expr {
            EC::Refined {
                refinement: crate::ast::RefinementConstraint::Group(g),
                ..
            } => match *g.attributes {
                crate::ast::RefinementConstraint::Attribute(a) => {
                    assert_eq!(a.cardinality, crate::ast::Cardinality { min: 2, max: None });
                }
                other => panic!("expected an Attribute, got {other:?}"),
            },
            other => panic!("expected a Group refinement, got {other:?}"),
        }
    }

    #[test]
    fn rejects_malformed_cardinality() {
        // A single `.` lexes as its own token (it separates a
        // `dottedExpressionAttribute`), but `..` is required here. A
        // cardinality is not a position where a dotted expression can
        // start, so this is a plain unexpected token.
        assert!(matches!(
            parse("404684003 : [0.1] 116676008 = 79654002"),
            Err(EclError::UnexpectedToken { .. })
        ));
        assert!(matches!(
            parse("404684003 : [0..1 116676008 = 79654002"),
            Err(EclError::UnexpectedToken { .. })
        ));
    }

    #[test]
    fn parses_hierarchy_prefixed_wildcard() {
        // `< *` is valid per the official grammar; see eval.rs for semantics.
        assert_eq!(
            parse("< *").unwrap(),
            EC::Simple(SimpleExpressionConstraint {
                op: HierarchyOp::DescendantOf,
                focus: FocusConcept::Wildcard,
            })
        );
    }

    #[test]
    fn refinement_and_concept_filter_apply_after_parenthesized_or_member_of_focus() {
        // `refinedExpressionConstraint`/`{{ }}` filters wrap the *whole*
        // subExpressionConstraint, not just a plain focus concept — a
        // parenthesized expression or `^ memberOf` are equally valid
        // bases for a trailing `:` refinement or `{{ C ... }}` filter.
        let expr = parse("(<< 404684003) : 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined { focus, .. } => {
                assert!(matches!(*focus, EC::Simple(_)));
            }
            other => panic!("expected Refined, got {other:?}"),
        }

        let expr = parse("^ 447562003 : 116676008 = 79654002").unwrap();
        match expr {
            EC::Refined { focus, .. } => {
                assert!(matches!(*focus, EC::MemberOf { .. }));
            }
            other => panic!("expected Refined, got {other:?}"),
        }

        let expr = parse("(<< 404684003) {{ C active = true }}").unwrap();
        assert!(matches!(expr, EC::ConceptFilter { .. }));

        let expr = parse("^ 447562003 {{ C active = true }}").unwrap();
        match expr {
            EC::ConceptFilter { inner, .. } => assert!(matches!(*inner, EC::MemberOf { .. })),
            other => panic!("expected ConceptFilter, got {other:?}"),
        }
    }

    #[test]
    fn rejects_malformed_sctid() {
        let err = parse("< 123").unwrap_err();
        assert!(matches!(err, EclError::InvalidSctId { .. }), "{err}");
    }

    #[test]
    fn rejects_trailing_garbage() {
        let err = parse("404684003 )").unwrap_err();
        assert!(
            matches!(
                err,
                EclError::UnexpectedToken {
                    expected: "end of input",
                    ..
                }
            ),
            "{err}"
        );
    }

    #[test]
    fn malformed_grammar_boundaries_return_errors_without_panicking() {
        let malformed = [
            "404684003 AND 64572001 MINUS 138875005",
            "404684003 OR 64572001 AND 138875005",
            "^ 447562003 {{ M mapGroup true }}",
            "* {{ C active = primitive }}",
            "^ 447562003 {{ M grouped = * }}",
            "* {{ D term = bogus:\"x\" }}",
            "* {{ D term = match:123 }}",
            "* {{ C effectiveTime = true }}",
            "* {{ D dialectId = 900000000000509007 () }}",
            "* {{ D type = primitive }}",
            "* {{ C definitionStatus = true }}",
            "* {{ C term = \"x\" }}",
            "* {{ C effectiveTime true \"20200131\" }}",
            "* {{ C effectiveTime = (true) }}",
            "* {{ C active < true }}",
            "* {{ C definitionStatus = () }}",
            "* : 116676008 = 79654002 AND 363698007 = 91723000 OR 272741003 = 7771000",
            "* : 116676008 = 79654002 OR 363698007 = 91723000 AND 272741003 = 7771000",
            "* : [4294967296..*] 116676008 = 79654002",
            "* : [*..*] 116676008 = 79654002",
            "* : 116676008 = #true",
            "* : 116676008 = #1.",
        ];
        for input in malformed {
            let _ = parse(input).unwrap_err();
        }
    }

    #[test]
    fn less_common_valid_grammar_paths_parse() {
        for input in [
            "* {{ D type = def }}",
            "* : { 116676008 = 79654002 OR 363698007 = 91723000 }",
            "* : { (116676008 = 79654002 OR 363698007 = 91723000) }",
            "* : 1142135004 = #+5",
        ] {
            let _ = parse(input).unwrap();
        }
    }

    #[test]
    fn lexer_failures_at_every_valid_grammar_boundary_are_propagated() {
        // These are deliberately dense, synthetic expressions: together
        // they traverse every implemented filter family and the recursive
        // expression/refinement shapes. Appending an illegal character at
        // every UTF-8 boundary verifies that a lexer failure is propagated
        // from each parser state rather than panicking or being swallowed.
        let valid = [
            r#"^ 447562003 {{ M moduleId = 900000000000207008, effectiveTime >= ("20190731" "20200131"), active != false, mapTarget = (match:"a" wild:"b*" exact:"C"), correlationId != << 900000000000207008, mapGroup >= #1, mapPriority < #-2.5, mapRule = "TRUE", mapAdvice != "none", mapCategoryId = 900000000000207008, targetComponentId != 404684003, valueId = 900000000000548007, owlExpression = wild:"SubClassOf(*)", order <= #3, mrcmRuleRefsetId = 900000000000445007, attributeDescription = 900000000000550004, attributeType = 900000000000461009, attributeOrder > #0, descriptionFormat = 900000000000446008, descriptionLength != #20, domainConstraint = "<< 404684003", parentDomain != "*", proximalPrimitiveConstraint = exact:"< 138875005", proximalPrimitiveRefinement = "*", domainTemplateForPrecoordination = "template", domainTemplateForPostcoordination != "template", guideURL = wild:"https://*", domainId = 404684003, ruleStrengthId != 723597001, contentTypeId = 723596005, grouped != true, attributeCardinality = "1..*", attributeInGroupCardinality != "0..1", sourceEffectiveTime > "20190731", targetEffectiveTime < ("20200131" "20210131"), rangeConstraint = "int(>#0)", attributeRule != "rule", languageDialectCode = "en-GB", referencedMemberId = "00000000-0000-0000-0000-000000000000", typeId = 900000000000461009, value != "annotation" }}"#,
            r#"* {{ D term = (match:"heart" wild:"cardi*" exact:"Heart"), type != (fsn syn def), dialectId = (900000000000509007 (preferred acceptable) 900000000000508004 (900000000000548007)) (acceptable), dialect = (en-gb (preferred) en-us (acceptable)) (preferred acceptable), language = (en or sv), typeId = (900000000000003001 OR 900000000000013009), active != *, moduleId = 900000000000207008, effectiveTime <= ("20190731" "20200131") }}"#,
            r#"* {{ C active != *, definitionStatus = (primitive defined), definitionStatusId != (900000000000074008 OR 900000000000073002), moduleId = 900000000000207008, effectiveTime > ("20190731" "20200131") }}"#,
            r#"< 404684003 : [1..*] { [0..1] R (<< 116676008) != (<< 79654002) AND 363698007 = #1 } OR ([1..2] 1142135004 >= #-2.5 AND 3311487004 != ("a" "b"))"#,
            r#"(!!> (404684003 OR 64572001) AND !!< (^ 447562003 {{ M active = true }})) MINUS ((< 19829001 . << 116676008) OR ^R (< 73211009) {{ M moduleId != 900000000000207008 }})"#,
            r#"404684003 {{+HISTORY-MAX}}"#,
            r#"404684003 {{+HISTORY (900000000000527005 OR 900000000000526001)}}"#,
            r#"^ [mapTarget, active] 447562003 {{ M active = true }}"#,
            r#"^ [*] 447562003"#,
        ];

        for input in valid {
            parse(input).unwrap_or_else(|error| panic!("invalid fixture `{input}`: {error}"));
            for boundary in 1..input.chars().count() {
                let malformed: String = input.chars().take(boundary).chain(['@']).collect();
                assert!(
                    parse(&malformed).is_err(),
                    "illegal suffix unexpectedly parsed at character {boundary}: `{malformed}`"
                );
            }
            assert!(parse(&format!("{input}@")).is_err());
        }

        let mut aliases = SchemeAliasMap::new();
        aliases.insert("EXT", SctId::new_unchecked(900000000000002006));
        for malformed in [
            "^ EXT#REF @",
            "^ EXT#REF |Ref| @",
            "EXT#DIS @",
            "EXT#DIS |Dis| @",
        ] {
            assert!(parse_with_aliases(malformed, &aliases).is_err());
        }
        assert!(parse("404684003 EXT#1").is_err());
    }

    #[test]
    fn lexer_failures_propagate_from_less_common_token_boundaries() {
        for input in [
            "@",
            "^*@",
            "404684003 {{+HISTORY (*@",
            "404684003 {{+HISTORY (*)@",
            "* {{ D dialectId = fsn }}",
            "* {{ C definitionStatus = primitive@",
            "* {{ C effectiveTime =@",
            "* {{ C effectiveTime !=@",
            "* {{ C moduleId = (@",
            "* {{ C moduleId = (404684003 @",
            "* : 116676008 = 79654002 AND @",
            "* : 116676008 = 79654002 OR @",
            "* : (@",
            "* : (116676008 = 79654002)@",
            "* : 3311487004 = \"value\"@",
            "* : 116676008 = @",
            "* : 1142135004 = #+@",
            "<<!@ 404684003",
            "<<@ 404684003",
            "<!@ 404684003",
            "<@ 404684003",
            ">>!@ 404684003",
            ">>@ 404684003",
            ">!@ 404684003",
            ">@ 404684003",
            "!!>@ 404684003",
            "!!<@ 404684003",
            "404684003 |term|@",
            "< 404684003 {{ M active = true }}",
            "!!> 404684003 {{ M active = true }}",
            "!!< 404684003 {{ M active = true }}",
            "* {{ C moduleId = (1 404684003) }}",
            "* : 116676008 = 79654002 AND 363698007 = 91723000 OR 272741003 = 7771000",
            "* : 116676008 = 79654002 OR@",
            "* : 116676008 = 79654002 OR )",
            "* : 116676008 = 79654002 OR 363698007 = 91723000 AND 272741003 = 7771000",
            "* : 116676008 = }",
        ] {
            assert!(parse(input).is_err(), "malformed ECL parsed: `{input}`");
        }
    }

    #[test]
    fn internal_refinement_and_member_filter_errors_propagate() {
        let empty = SchemeAliasMap::new();
        let parser = |input: &str| {
            let mut lexer = Lexer::new(input);
            let current = lexer.next_token().unwrap();
            Parser {
                lexer,
                current,
                aliases: &empty,
                depth: 0,
                deepest: 0,
            }
        };

        let operated_plain_focus = parse("< 404684003").unwrap();
        assert!(Parser::apply_member_filter(operated_plain_focus, Vec::new(), 0, true).is_err());
        for wrapped in [
            ExpressionConstraint::Top(Box::new(parse("404684003").unwrap())),
            ExpressionConstraint::Bottom(Box::new(parse("404684003").unwrap())),
        ] {
            assert!(Parser::apply_member_filter(wrapped, Vec::new(), 0, true).is_err());
        }

        for input in [
            "116676008 = 79654002 AND 363698007 = 91723000 OR 272741003 = 7771000",
            "116676008 = 79654002 OR@",
            "116676008 = 79654002 OR )",
            "116676008 = 79654002 OR 363698007 = 91723000 AND 272741003 = 7771000",
        ] {
            assert!(parser(input).parse_attribute_set().is_err(), "`{input}`");
        }
        for input in ["(@", "(116676008 = 79654002)@"] {
            assert!(
                parser(input).parse_sub_attribute_set().is_err(),
                "`{input}`"
            );
        }
    }

    #[test]
    fn iterative_dotted_and_filter_chains_respect_nesting_limit() {
        let limit = usize::try_from(MAX_NESTING_DEPTH).unwrap();
        let dotted = format!("138875005{}", " . 138875005".repeat(limit));
        assert!(matches!(
            parse(&dotted),
            Err(EclError::MaxNestingDepthExceeded { .. })
        ));

        let filtered = format!("138875005{}", " {{ C active = true }}".repeat(limit));
        assert!(matches!(
            parse(&filtered),
            Err(EclError::MaxNestingDepthExceeded { .. })
        ));
    }

    /// Wraps a chain in parentheses at every level the parser allows, so
    /// each level could once start a fresh chain on top of the last one.
    fn parenthesized_chains(link: &str, levels: usize, links: usize) -> String {
        (0..levels).fold("138875005".to_string(), |inner, _| {
            format!("({inner}{})", link.repeat(links))
        })
    }

    /// A chain nests its focus one level deeper per link, so closing a
    /// parenthesis must not hand that depth back (spec/10 rule 19).
    #[test]
    fn a_parenthesized_chain_keeps_the_depth_it_used() {
        for link in [
            " . 138875005",
            " {{ C active = true }}",
            " {{ D active = true }}",
            " {{ + HISTORY }}",
        ] {
            assert!(
                matches!(
                    parse(&parenthesized_chains(link, 10, 10)),
                    Err(EclError::MaxNestingDepthExceeded { .. })
                ),
                "10 levels of 10 links of `{link}` nest more than 100 deep"
            );
            assert!(
                parse(&parenthesized_chains(link, 5, 10)).is_ok(),
                "5 levels of 10 links of `{link}` fit"
            );
        }
    }

    /// Depth hidden in a chain's operand counts too: in an attribute, in a
    /// filter's own expression, and in a history supplement.
    #[test]
    fn a_chain_counts_the_depth_of_its_operands() {
        let deep = parenthesized_chains(" . 138875005", 1, 96);
        for template in [
            "138875005 . @",
            "138875005 {{ C moduleId = @ }}",
            "138875005 {{ + HISTORY @ }}",
        ] {
            let fits = template.replace('@', &deep);
            assert!(parse(&fits).is_ok(), "{template}: {:?}", parse(&fits));
            let too_deep = format!("({fits}){}", " . 138875005".repeat(2));
            assert!(
                matches!(
                    parse(&too_deep),
                    Err(EclError::MaxNestingDepthExceeded { .. })
                ),
                "{template}"
            );
        }
    }

    /// The cap is on depth, not on how much a query says: siblings each
    /// get the whole budget.
    #[test]
    fn sibling_chains_do_not_share_a_depth_budget() {
        let chain = format!("(138875005{})", " . 138875005".repeat(60));
        for operator in [" AND ", " OR ", " MINUS "] {
            let siblings = [chain.as_str(), chain.as_str()].join(operator);
            assert!(parse(&siblings).is_ok(), "{operator}");
        }
        let refined = format!("* : 363698007 = {chain}, 116676008 = {chain}");
        assert!(parse(&refined).is_ok());
    }

    #[test]
    fn parenthesized_attribute_value_accepts_trailing_filters_and_refinements() {
        assert!(parse("<< 404684003 : 363698007 = (<< 123037004) {{ C active = true }}").is_ok());
        assert!(
            parse("<< 404684003 : 363698007 = (<< 123037004 OR << 91723000) {{ + HISTORY }}")
                .is_ok()
        );
        assert!(parse("<< 404684003 : 363698007 = (<< 123037004) : 272741003 = 7771000").is_ok());
        assert!(matches!(
            parse("<< 404684003 : 363698007 = (<< 123037004) {{ M active = true }}"),
            Err(EclError::UnexpectedToken { .. })
        ));
    }

    #[test]
    fn history_custom_refsets_accept_wildcard_expressions() {
        let parsed = parse("138875005 {{ + HISTORY (* MINUS 900000000000527005) }}").unwrap();
        assert!(matches!(
            parsed,
            ExpressionConstraint::History {
                supplement: HistorySupplement::Refsets(_),
                ..
            }
        ));
    }

    #[test]
    fn member_filter_rejected_after_parenthesized_refset_expressions() {
        for bad in [
            "(^ 447562003) {{ M active = true }}",
            "(< ^ 447562003) {{ M active = true }}",
            "< (^ 447562003) {{ M active = true }}",
            "(^R 447562003) {{ M active = true }}",
        ] {
            assert!(
                matches!(parse(bad), Err(EclError::UnexpectedToken { .. })),
                "`{bad}` must fail per spec/10 rule 18"
            );
        }
    }
    #[test]
    fn a_numeric_value_is_one_unbroken_literal() {
        for good in ["#1.25", "#-1.25", "#+10", "#0"] {
            assert!(parse(&format!("* : 363698007 = {good}")).is_ok(), "{good}");
        }
        for bad in [
            "#1 . 25",
            "#1. 25",
            "#1 .25",
            "# 1",
            "#+ 1.25",
            "# -1",
            "#- 1",
            "#1/* c */.25",
            "#1./* c */25",
        ] {
            assert!(parse(&format!("* : 363698007 = {bad}")).is_err(), "{bad}");
        }
    }
    #[test]
    fn multi_character_terminals_and_string_escapes_follow_the_grammar() {
        for good in [
            "^R 73211009",
            "* {{ C active = true }}",
            "* {{ term = match : \"x\" }}",
            r#"* {{ term = wild:"a\*b" }}"#,
            r#"* : 363698007 = "a\"b\\c""#,
        ] {
            assert!(parse(good).is_ok(), "{good}");
        }
        for bad in [
            "^ R 73211009",
            "^/* c */R 73211009",
            "* {{ C active = true } }",
            "* {{ term = \"x\" } }",
            "* {{ + HISTORY } }",
            "^ 447562003 {{ M active = true } }",
            r#"* {{ term = "a\q" }}"#,
            r#"* : 363698007 = "a\q""#,
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
    #[test]
    fn an_integer_part_has_no_leading_zero() {
        for good in ["#0", "#0.5", "#10", "#1.007", "#-0"] {
            assert!(parse(&format!("* : 363698007 = {good}")).is_ok(), "{good}");
        }
        for bad in ["#007", "#00", "#-01", "#01.5"] {
            assert!(parse(&format!("* : 363698007 = {bad}")).is_err(), "{bad}");
        }
    }

    #[test]
    fn active_digits_are_exact_and_specific_to_active_filters() {
        for prefix in ["* {{ C", "* {{ D", "^ * {{ M", "^R * {{ M"] {
            for value in ["2", "00", "01", "10", "#1", "\"0\""] {
                let query = format!("{prefix} active = {value} }}}}");
                assert!(
                    matches!(parse(&query), Err(EclError::UnexpectedToken { .. })),
                    "{query}"
                );
            }
        }
        for digit in ["1", "0"] {
            assert!(matches!(
                parse(&format!("^ * {{{{ M grouped != {digit} }}}}")),
                Err(EclError::UnexpectedToken { .. })
            ));
        }
    }

    #[test]
    fn description_ids_are_validated_without_accepting_concept_expressions() {
        let short = SctId::compose(5001, ComponentType::Description, None).unwrap();
        let long = SctId::compose(5002, ComponentType::Description, Some(1234567)).unwrap();
        let query = |value: &str| parse(&format!("* {{{{ D id != {value} }}}}"));
        let EC::DescriptionFilter { filters, .. } = query(&format!("({short} {long})")).unwrap()
        else {
            panic!("expected a description filter")
        };
        assert_eq!(
            filters,
            vec![DescriptionFilterKind::Id {
                negated: true,
                values: vec![short, long]
            }]
        );
        for value in [
            "()",
            "*",
            "138875005",
            &format!("({short} 138875005)"),
            &format!("({short}, {long})"),
            &format!("{short} |label|"),
        ] {
            assert!(
                matches!(query(value), Err(EclError::UnexpectedToken { .. })),
                "{value}"
            );
        }
        assert!(matches!(
            query(&format!("({short} 123)")),
            Err(EclError::InvalidSctId {
                source: snomed_core::SctIdError::InvalidLength(3),
                ..
            })
        ));
        assert!(matches!(
            parse("* {{ C id = 138875005 }}"),
            Err(EclError::UnexpectedKeyword { .. })
        ));
        assert!(parse("* {{ D language = id }}").is_ok());
        assert!(matches!(
            parse("* {{ D id @ }}"),
            Err(EclError::UnexpectedChar { ch: '@', .. })
        ));
        assert!(matches!(
            parse("* {{ D id < 138875005 }}"),
            Err(EclError::UnexpectedToken { .. })
        ));
    }

    #[test]
    fn word_operators_require_a_trailing_separator() {
        for bad in [
            "138875005 AND(*)",
            "138875005 OR<138875005",
            "* MINUS(138875005)",
            "* and*",
            "* : 363698007 = * OR(363698007 = *)",
        ] {
            assert!(
                matches!(parse(bad), Err(EclError::UnexpectedToken { .. })),
                "{bad}"
            );
        }
        for good in [
            "* AND/*ok*/(*)",
            "* or *",
            "* MINUS/*ok*/*",
            "*,(*)",
            "* {{ D language = (en or) }}",
        ] {
            assert!(parse(good).is_ok(), "{good}");
        }
    }

    #[test]
    fn quoted_set_values_require_separators_even_for_empty_times() {
        for prefix in [
            "* {{ C effectiveTime = ",
            "* {{ D effectiveTime = ",
            "^ * {{ M sourceEffectiveTime = ",
        ] {
            for value in [r#"("20190731""20200101")"#, r#"("""20190731")"#, "()"] {
                assert!(matches!(
                    parse(&format!("{prefix}{value} }}}}")),
                    Err(EclError::UnexpectedToken { .. })
                ));
            }
            assert!(matches!(
                parse(&format!(r#"{prefix}("" " ") }}}}"#)),
                Err(EclError::InvalidEffectiveTime { .. })
            ));
        }
        assert!(matches!(
            parse(r#"* : 363698007 = ("a""b")"#),
            Err(EclError::UnexpectedToken { .. })
        ));
        assert!(parse(r#"* : 363698007 = ("a"/*or*/"b")"#).is_ok());
    }

    #[test]
    fn typed_search_term_sets_require_a_separator_between_terms() {
        for good in [
            r#"* {{ D term = ("red" "blue") }}"#,
            r#"* {{ D term = ("red"/*c*/"blue") }}"#,
            r#"* {{ D term = ("red"/*c*/exact:"blue") }}"#,
            r#"^ 447562003 {{ M mapTarget = ("A" "B") }}"#,
            r#"^ 447562003 {{ M mapTarget = ("A"/*c*/wild:"B*") }}"#,
        ] {
            assert!(parse(good).is_ok(), "{good}");
        }
        for bad in [
            r#"* {{ D term = ("red""blue") }}"#,
            r#"* {{ D term = ("red"exact:"blue") }}"#,
            r#"* {{ D term = (match:"red""blue") }}"#,
            r#"^ 447562003 {{ M mapTarget = ("A""B") }}"#,
            r#"^ 447562003 {{ M mapTarget = ("A"exact:"B") }}"#,
            r#"^ 447562003 {{ M mapTarget = (match:"A""B") }}"#,
        ] {
            assert!(
                matches!(
                    parse(bad),
                    Err(EclError::UnexpectedToken { .. } | EclError::UnexpectedKeyword { .. })
                ),
                "{bad}: {:?}",
                parse(bad)
            );
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The grammar of `sce:present-if` (docs/adr/0100 §1.3), read into a
//! [`PresentIfPredicate`]:
//!
//! ```text
//! predicate  := disjunct ( "||" disjunct )*
//! disjunct   := unary ( "&&" unary )*
//! unary      := "!" unary | primary
//! primary    := "(" predicate ")" | comparison | atom
//! comparison := operand ( "==" | "!=" ) integer
//! atom       := carrier "." flag | input | chain ".has(" integer ")"
//! operand    := carrier "." flag | input
//! ```
//!
//! `!` binds tightest, then a comparison, then `&&`, then `||`; integers are
//! decimal, `0x` or `0b`, as elsewhere in a codec, and whitespace between
//! tokens is not significant. Each sentence of the grammar before this one, a
//! disjunction of atoms each negated or not, reads as the clauses it did
//! ([`PresentIfPredicate::clauses`]): a conjunction and a disjunction are kept
//! flat, and a double negation is what it negates.
//!
//! This module reads the text alone. What an atom names, and whether it is
//! one bit wide where it is a truth value and wider where it is compared, is
//! judged against the codec by the parser (`validate_codec_present_if_predicates`).

use crate::forge::model::{PresentIfAtom, PresentIfComparison, PresentIfOp, PresentIfPredicate};
use crate::nesting::{too_deep, Depth};
use crate::scxml_identifier::is_code_identifier;

/// The formula `raw` states, or why it states none.
pub fn parse(raw: &str) -> Result<PresentIfPredicate, String> {
    let tokens = tokens(raw)?;
    let mut reader = Reader {
        tokens: &tokens,
        at: 0,
        depth: Depth::default(),
    };
    let formula = reader.disjunction()?;
    match reader.peek() {
        None => Ok(formula),
        Some(token) => Err(format!(
            "'{}' follows a whole formula where the attribute should end",
            token.spelled()
        )),
    }
}

/// A token of the grammar.
#[derive(Debug, Clone, Copy)]
enum Token<'a> {
    Or,
    And,
    Not,
    Open,
    Close,
    Eq,
    Ne,
    /// An identifier, a dotted reference or an integer, as written.
    Word(&'a str),
    /// `<chain>.has(<value>)`: the chain and the value, as written.
    Has(&'a str, &'a str),
}

impl Token<'_> {
    /// The token as the author wrote it.
    fn spelled(&self) -> String {
        match self {
            Token::Or => "||".to_string(),
            Token::And => "&&".to_string(),
            Token::Not => "!".to_string(),
            Token::Open => "(".to_string(),
            Token::Close => ")".to_string(),
            Token::Eq => "==".to_string(),
            Token::Ne => "!=".to_string(),
            Token::Word(word) => (*word).to_string(),
            Token::Has(chain, value) => format!("{chain}.has({value})"),
        }
    }
}

/// Whether `c` is a character of a word: an identifier, a dotted reference
/// or an integer.
fn word_char(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_' || c == '.'
}

/// The tokens of `raw`, or the first character no token begins with.
fn tokens(raw: &str) -> Result<Vec<Token<'_>>, String> {
    let mut out = Vec::new();
    let mut at = 0;
    while let Some(c) = raw[at..].chars().next() {
        let rest = &raw[at..];
        if c.is_whitespace() {
            at += c.len_utf8();
            continue;
        }
        let (token, len) = if rest.starts_with("||") {
            (Token::Or, 2)
        } else if rest.starts_with("&&") {
            (Token::And, 2)
        } else if rest.starts_with("==") {
            (Token::Eq, 2)
        } else if rest.starts_with("!=") {
            (Token::Ne, 2)
        } else if c == '!' {
            (Token::Not, 1)
        } else if c == '(' {
            (Token::Open, 1)
        } else if c == ')' {
            (Token::Close, 1)
        } else if word_char(c) {
            let len = rest.find(|c: char| !word_char(c)).unwrap_or(rest.len());
            let word = &rest[..len];
            match word.strip_suffix(".has") {
                Some(chain) if rest[len..].starts_with('(') => {
                    let close = rest[len..]
                        .find(')')
                        .ok_or_else(|| format!("'{word}(' is not closed by a ')'"))?;
                    (
                        Token::Has(chain, rest[len + 1..len + close].trim()),
                        len + close + 1,
                    )
                }
                _ => (Token::Word(word), len),
            }
        } else {
            return Err(format!("'{c}' begins no token of the grammar"));
        };
        out.push(token);
        at += len;
    }
    Ok(out)
}

/// A reading of a sequence of tokens, by recursive descent over the grammar.
struct Reader<'t, 'a> {
    tokens: &'t [Token<'a>],
    at: usize,
    /// How many `!` and `(` it is inside of.
    depth: Depth,
}

impl<'a> Reader<'_, 'a> {
    fn peek(&self) -> Option<Token<'a>> {
        self.tokens.get(self.at).copied()
    }

    /// `predicate := disjunct ( "||" disjunct )*`
    fn disjunction(&mut self) -> Result<PresentIfPredicate, String> {
        let mut each = vec![self.conjunction()?];
        while matches!(self.peek(), Some(Token::Or)) {
            self.at += 1;
            each.push(self.conjunction()?);
        }
        Ok(flat(each, true))
    }

    /// `disjunct := unary ( "&&" unary )*`
    fn conjunction(&mut self) -> Result<PresentIfPredicate, String> {
        let mut each = vec![self.unary()?];
        while matches!(self.peek(), Some(Token::And)) {
            self.at += 1;
            each.push(self.unary()?);
        }
        Ok(flat(each, false))
    }

    /// The reader goes into what a `!` or a `(` holds.
    fn enter(&mut self) -> Result<(), String> {
        self.depth
            .enter()
            .map_err(|_| too_deep("the formula nests"))
    }

    /// `unary := "!" unary | primary`
    fn unary(&mut self) -> Result<PresentIfPredicate, String> {
        if matches!(self.peek(), Some(Token::Not)) {
            self.at += 1;
            self.enter()?;
            let negated = self.unary()?.negation();
            self.depth.leave();
            return Ok(negated);
        }
        self.primary()
    }

    /// `primary := "(" predicate ")" | comparison | atom`
    fn primary(&mut self) -> Result<PresentIfPredicate, String> {
        let Some(token) = self.peek() else {
            return Err("the formula ends where an atom, a '!' or a '(' is read".to_string());
        };
        self.at += 1;
        match token {
            Token::Open => {
                self.enter()?;
                let inner = self.disjunction()?;
                self.depth.leave();
                if !matches!(self.peek(), Some(Token::Close)) {
                    return Err("a '(' is not closed by a ')'".to_string());
                }
                self.at += 1;
                Ok(inner)
            }
            Token::Has(chain, value) => {
                if !is_code_identifier(chain) {
                    return Err(format!("'{chain}' is not the identifier of a chain"));
                }
                let id = integer(value)?;
                if matches!(self.peek(), Some(Token::Eq | Token::Ne)) {
                    return Err(format!(
                        "'{chain}.has({value})' is a truth value, and only a flag or an input \
                         is compared"
                    ));
                }
                Ok(PresentIfPredicate::Atom(PresentIfAtom::chain(
                    chain, id, value,
                )))
            }
            Token::Word(word) => {
                let atom = match word.split_once('.') {
                    Some((carrier, flag))
                        if is_code_identifier(carrier) && is_code_identifier(flag) =>
                    {
                        PresentIfAtom::local(carrier, flag)
                    }
                    None if is_code_identifier(word) => PresentIfAtom::input(word),
                    _ => {
                        return Err(format!(
                            "'{word}' is neither '<carrier>.<flag>' nor the name of a flag input"
                        ))
                    }
                };
                let op = match self.peek() {
                    Some(Token::Eq) => PresentIfOp::Eq,
                    Some(Token::Ne) => PresentIfOp::Ne,
                    _ => return Ok(PresentIfPredicate::Atom(atom)),
                };
                self.at += 1;
                let Some(Token::Word(text)) = self.peek() else {
                    return Err(format!(
                        "'{word} {}' is compared with no integer",
                        op.spelled()
                    ));
                };
                self.at += 1;
                Ok(PresentIfPredicate::Cmp(PresentIfComparison {
                    operand: atom,
                    op,
                    value: integer(text)?,
                    value_text: text.to_string(),
                }))
            }
            other => Err(format!(
                "'{}' stands where an atom, a '!' or a '(' is read",
                other.spelled()
            )),
        }
    }
}

/// The unsigned integer `text` spells, decimal, `0x` or `0b`.
fn integer(text: &str) -> Result<u64, String> {
    crate::forge::model::parse_int_literal(text.trim())
        .and_then(|n| u64::try_from(n).ok())
        .ok_or_else(|| format!("'{text}' is not an unsigned integer (decimal, 0x or 0b)"))
}

/// The disjunction (`any`) or the conjunction of `each`, an operand of the
/// same operator read as its own operands, and one operand as itself.
fn flat(each: Vec<PresentIfPredicate>, any: bool) -> PresentIfPredicate {
    let mut operands = Vec::new();
    for p in each {
        match p {
            PresentIfPredicate::Or(inner) if any => operands.extend(inner),
            PresentIfPredicate::And(inner) if !any => operands.extend(inner),
            other => operands.push(other),
        }
    }
    if operands.len() == 1 {
        if let Some(only) = operands.pop() {
            return only;
        }
    }
    if any {
        PresentIfPredicate::Or(operands)
    } else {
        PresentIfPredicate::And(operands)
    }
}

#[cfg(test)]
mod tests {
    use super::parse;
    use crate::forge::model::{PresentIfAtom, PresentIfOp, PresentIfPredicate};

    fn local(carrier: &str, flag: &str) -> PresentIfPredicate {
        PresentIfPredicate::Atom(PresentIfAtom::local(carrier, flag))
    }

    #[test]
    fn a_disjunction_of_clauses_reads_as_its_clauses() {
        let gate = parse("!h.a || h.b || ext.has(0x2) || urgent").expect("parses");
        let clauses = gate.clauses().expect("a disjunction of clauses");
        let read: Vec<(String, bool)> = clauses
            .iter()
            .map(|c| (c.atom.to_string(), c.negate))
            .collect();
        assert_eq!(
            read,
            [
                ("h.a".to_string(), true),
                ("h.b".to_string(), false),
                ("ext.has(0x2)".to_string(), false),
                ("urgent".to_string(), false),
            ]
        );
        assert_eq!(gate.to_string(), "!h.a || h.b || ext.has(0x2) || urgent");
    }

    #[test]
    fn and_binds_tighter_than_or_and_not_tighter_than_and() {
        let gate = parse("h.a && !h.b || h.c").expect("parses");
        assert_eq!(
            gate,
            PresentIfPredicate::Or(vec![
                PresentIfPredicate::And(vec![local("h", "a"), local("h", "b").negation()]),
                local("h", "c"),
            ])
        );
        assert!(gate.clauses().is_none());
        assert_eq!(gate.to_string(), "h.a && !h.b || h.c");
    }

    #[test]
    fn a_group_is_read_whole_and_kept_where_it_is_negated() {
        let gate = parse("!(h.a || h.b) && (h.c || h.d)").expect("parses");
        assert_eq!(gate.to_string(), "!(h.a || h.b) && (h.c || h.d)");
        let flat = parse("(h.a || h.b) || h.c").expect("parses");
        assert_eq!(flat.to_string(), "h.a || h.b || h.c");
        assert!(flat.is_clause_list());
        assert_eq!(parse("!!h.a").expect("parses"), local("h", "a"));
    }

    #[test]
    fn a_comparison_keeps_its_constant_as_written() {
        let gate = parse("header.enc == 0b10 && mode != 3").expect("parses");
        let comparisons = gate.comparisons();
        assert_eq!(comparisons.len(), 2);
        assert_eq!(comparisons[0].op, PresentIfOp::Eq);
        assert_eq!(comparisons[0].value, 2);
        assert_eq!(comparisons[1].operand, PresentIfAtom::input("mode"));
        assert_eq!(comparisons[1].op, PresentIfOp::Ne);
        assert_eq!(gate.to_string(), "header.enc == 0b10 && mode != 3");
    }

    #[test]
    fn what_is_not_a_sentence_of_the_grammar_is_refused_with_why() {
        for (raw, why) in [
            ("", "ends where"),
            ("h.a ||", "ends where"),
            ("h.a && && h.b", "'&&' stands where"),
            ("(h.a || h.b", "not closed"),
            ("h.a)", "follows a whole formula"),
            ("h.a.b", "neither"),
            ("ext.has(x)", "not an unsigned integer"),
            ("ext.has(2) == 1", "truth value"),
            ("h.a == ", "compared with no integer"),
            ("h.a == -1", "begins no token"),
            ("h.a | h.b", "begins no token"),
        ] {
            let refused = parse(raw).expect_err(raw);
            assert!(refused.contains(why), "{raw}: {refused}");
        }
    }

    #[test]
    fn two_formulas_of_one_truth_table_mean_the_same() {
        let same = |a: &str, b: &str| {
            parse(a)
                .expect("parses")
                .same_meaning(&parse(b).expect("parses"))
        };
        assert!(same("h.a || h.b", "h.b || h.a"));
        assert!(same("!(h.a || h.b)", "!h.a && !h.b"));
        assert!(same("h.e == 2 || h.e == 3", "h.e == 3 || h.e == 2"));
        assert!(same("!(h.e != 2)", "h.e == 2"));
        assert!(!same("h.a || h.b", "h.a && h.b"));
        assert!(!same("h.e == 2", "h.e == 3"));
        assert!(!same("h.a", "h.b"));
    }
}

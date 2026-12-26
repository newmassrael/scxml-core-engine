// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
//! Recursive-descent parser for the W3C SCXML ECMAScript subset.
//!
//! Reads the token stream [`crate::forge::expr::tokenize_spanned`] produces
//! in [`LexMode::EcmaScript`], so the two dialects cannot disagree about
//! what a string literal, a numeric literal or an identifier is — nor about
//! the range of the source each one was read from.
//!
//! Precedence follows ECMA-262 §11 (lowest binding first):
//!
//! ```text
//!   assignment    =  +=  -=  *=  /=  %=        (right-associative)
//!   conditional   ? :
//!   logical or    ||
//!   logical and   &&
//!   bitwise       |  ^  &
//!   equality      ===  !==  ==  !=
//!   relational    <  >  <=  >=  instanceof  in
//!   shift         <<  >>  >>>
//!   additive      +  -
//!   multiplicative *  /  %
//!   unary         -  +  !  ~  typeof  ++  --
//!   postfix       .  []  ()  ++  --
//!   primary       literals, identifiers, this, ( ), [ ], { }, function, new
//! ```

use super::{BinOp, Expr, ExprKind, LogicalOp, Name, Refusal, Span, Stmt, UnaryOp, UpdateOp};
use crate::forge::error::ExprError;
use crate::forge::expr::{tokenize_spanned, LexMode, Token};
use crate::nesting::Depth;

/// Parse a single ECMAScript expression — the whole input must be consumed.
///
/// Every node carries the range of `source`, TRIMMED, it was read from, and
/// a refusal the range it was raised at ([`super::Span`]).
pub fn parse_expression(source: &str) -> Result<Expr, Refusal> {
    // §scxml-B-2: the accepted language is ECMAScript, so this reads the
    // ECMAScript grammar rather than pattern-matching the shapes the W3C
    // test corpus happens to use.
    let trimmed = source.trim();
    if trimmed.is_empty() {
        return Err(ExprError::Empty { what: "expression" }.at(None));
    }
    let (tokens, spans) = tokenize_spanned(trimmed, LexMode::EcmaScript)?;
    let mut parser = Parser::new(&tokens, &spans);
    let expr = parser.assignment()?;
    // A trailing `;` is what `<data expr="new testobject();">` writes: the
    // author copied a statement into an attribute that takes an expression.
    // W3C's own corpus does it, so it is accepted and dropped rather than
    // rejected.
    if parser.at(&Token::Semi) {
        parser.advance();
    }
    parser.expect_end()?;
    Ok(expr)
}

/// Parse a `<script>` body — a statement list, its ranges indexing `source`
/// as given.
pub fn parse_script(source: &str) -> Result<Vec<Stmt>, Refusal> {
    let (tokens, spans) = tokenize_spanned(source, LexMode::EcmaScript)?;
    let mut parser = Parser::new(&tokens, &spans);
    let stmts = parser.parse_statements_until(&Token::Eof)?;
    parser.expect_end()?;
    Ok(stmts)
}

struct Parser<'a> {
    tokens: &'a [Token],
    /// One range per token, `Eof` taking the empty range at the end.
    spans: &'a [Span],
    pos: usize,
    /// How deep what is read nests, which is held to
    /// [`crate::nesting::DEEPEST`].
    depth: Depth,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token], spans: &'a [Span]) -> Self {
        Self {
            tokens,
            spans,
            pos: 0,
            depth: Depth::default(),
        }
    }

    fn peek(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&Token::Eof)
    }

    fn peek_at(&self, ahead: usize) -> &Token {
        self.tokens.get(self.pos + ahead).unwrap_or(&Token::Eof)
    }

    fn at(&self, token: &Token) -> bool {
        self.peek() == token
    }

    fn at_word(&self, word: &str) -> bool {
        matches!(self.peek(), Token::Ident(s) if s == word)
    }

    fn advance(&mut self) -> Token {
        let token = self.tokens.get(self.pos).cloned().unwrap_or(Token::Eof);
        self.pos += 1;
        token
    }

    fn eat(&mut self, token: &Token) -> bool {
        if self.at(token) {
            self.pos += 1;
            return true;
        }
        false
    }

    fn eat_word(&mut self, word: &str) -> bool {
        if self.at_word(word) {
            self.pos += 1;
            return true;
        }
        false
    }

    /// The range of the token at `index` — past the last token, the end of
    /// the input, where `Eof` stands.
    fn span_at(&self, index: usize) -> Span {
        self.spans
            .get(index)
            .or(self.spans.last())
            .cloned()
            .unwrap_or(0..0)
    }

    /// Where the next token starts: the first byte of a node about to be
    /// read.
    fn start(&self) -> usize {
        self.span_at(self.pos).start
    }

    /// The range from `start` to the end of the last token consumed.
    fn since(&self, start: usize) -> Span {
        let end = match self.pos.checked_sub(1) {
            Some(last) => self.span_at(last).end,
            None => start,
        };
        start..end.max(start)
    }

    /// `error`, raised at the next token.
    fn refuse_next(&self, error: ExprError) -> Refusal {
        error.at(Some(self.span_at(self.pos)))
    }

    /// `error`, raised at the token just consumed.
    fn refuse_last(&self, error: ExprError) -> Refusal {
        error.at(Some(self.span_at(self.pos.saturating_sub(1))))
    }

    /// The reader goes into what one construct holds. Refused where it is as
    /// deep as it goes, at the token that would take it deeper.
    fn enter(&mut self) -> Result<(), Refusal> {
        self.depth
            .enter()
            .map_err(|_| self.refuse_next(ExprError::TooDeep))
    }

    /// The construct whose parts were read since `mark`, read whole. Refused
    /// where it nests deeper than a script is read.
    fn close(&mut self, mark: usize) -> Result<(), Refusal> {
        self.depth
            .close(mark)
            .map_err(|_| self.refuse_last(ExprError::TooDeep))
    }

    /// A node of `kind`, holding every operand read since `mark`.
    fn node(&mut self, mark: usize, kind: ExprKind, span: Span) -> Result<Expr, Refusal> {
        self.close(mark)?;
        Ok(Expr::new(kind, span))
    }

    /// `left op right`, read from the first byte of `left` to the last of
    /// `right`.
    fn binary(&mut self, mark: usize, op: BinOp, left: Expr, right: Expr) -> Result<Expr, Refusal> {
        let span = left.span.start..right.span.end;
        self.node(
            mark,
            ExprKind::Binary {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            span,
        )
    }

    /// `left && right` / `left || right`, spanned as [`Self::binary`] spans.
    fn logical(
        &mut self,
        mark: usize,
        op: LogicalOp,
        left: Expr,
        right: Expr,
    ) -> Result<Expr, Refusal> {
        let span = left.span.start..right.span.end;
        self.node(
            mark,
            ExprKind::Logical {
                op,
                left: Box::new(left),
                right: Box::new(right),
            },
            span,
        )
    }

    fn expect(&mut self, expected: &Token) -> Result<(), Refusal> {
        let got = self.advance();
        if &got == expected {
            return Ok(());
        }
        Err(self.refuse_last(ExprError::ParseMismatch {
            expected: format!("'{expected}'"),
            got: got.to_string(),
        }))
    }

    fn expect_ident(&mut self) -> Result<Name, Refusal> {
        let span = self.span_at(self.pos);
        match self.advance() {
            Token::Ident(text) => Ok(Name { text, span }),
            other => Err(ExprError::ParseMismatch {
                expected: "identifier".into(),
                got: other.to_string(),
            }
            .at(Some(span))),
        }
    }

    fn expect_end(&mut self) -> Result<(), Refusal> {
        if self.at(&Token::Eof) {
            return Ok(());
        }
        Err(self.refuse_next(ExprError::UnexpectedToken {
            token: self.peek().to_string(),
        }))
    }

    // ── Statements ──────────────────────────────────────────────────

    fn parse_statements_until(&mut self, end: &Token) -> Result<Vec<Stmt>, Refusal> {
        let mut stmts = Vec::new();
        while !self.at(end) && !self.at(&Token::Eof) {
            stmts.push(self.parse_statement()?);
        }
        Ok(stmts)
    }

    /// One statement, or a braced block flattened into the caller's list. A
    /// statement holds statements, and the reader is a level deeper within it.
    fn parse_statement(&mut self) -> Result<Stmt, Refusal> {
        self.enter()?;
        let mark = self.depth.mark();
        let statement = self.statement()?;
        self.close(mark)?;
        self.depth.leave();
        Ok(statement)
    }

    fn statement(&mut self) -> Result<Stmt, Refusal> {
        if self.eat(&Token::Semi) {
            return Ok(Stmt::Empty);
        }
        if self.at(&Token::LBrace) {
            // A bare block. ECMAScript scopes `var` to the function, and so
            // does the Lua this emits (the body is spliced inline), so the
            // braces carry no meaning of their own here.
            let start = self.start();
            self.advance();
            let body = self.parse_statements_until(&Token::RBrace)?;
            self.expect(&Token::RBrace)?;
            return Ok(Stmt::If {
                // No source spells this condition; the block it stands for
                // is where it was read from.
                condition: Expr::new(ExprKind::Bool(true), self.since(start)),
                consequent: body,
                alternate: Vec::new(),
            });
        }
        if self.at_word("var") || self.at_word("let") || self.at_word("const") {
            self.advance();
            let mut bindings = Vec::new();
            loop {
                let name = self.expect_ident()?;
                let init = if self.eat(&Token::Assign) {
                    Some(self.parse_assignment()?)
                } else {
                    None
                };
                bindings.push((name, init));
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
            self.eat(&Token::Semi);
            return Ok(Stmt::VarDecl(bindings));
        }
        if self.at_word("if") {
            self.advance();
            self.expect(&Token::LParen)?;
            let condition = self.parse_assignment()?;
            self.expect(&Token::RParen)?;
            let consequent = self.parse_block_or_statement()?;
            let alternate = if self.eat_word("else") {
                self.parse_block_or_statement()?
            } else {
                Vec::new()
            };
            return Ok(Stmt::If {
                condition,
                consequent,
                alternate,
            });
        }
        if self.at_word("while") {
            self.advance();
            self.expect(&Token::LParen)?;
            let condition = self.parse_assignment()?;
            self.expect(&Token::RParen)?;
            let body = self.parse_block_or_statement()?;
            return Ok(Stmt::While { condition, body });
        }
        if self.at_word("for") {
            return self.parse_for();
        }
        if self.at_word("return") {
            self.advance();
            let value = if self.at(&Token::Semi) || self.at(&Token::RBrace) || self.at(&Token::Eof)
            {
                None
            } else {
                Some(self.parse_assignment()?)
            };
            self.eat(&Token::Semi);
            return Ok(Stmt::Return(value));
        }
        if self.at_word("break") {
            self.advance();
            self.eat(&Token::Semi);
            return Ok(Stmt::Break);
        }
        if self.at_word("continue") {
            self.advance();
            self.eat(&Token::Semi);
            return Ok(Stmt::Continue);
        }
        // A named function *declaration*; `function (…)` with no name is an
        // expression and falls through to the expression statement below.
        if self.at_word("function") && matches!(self.peek_at(1), Token::Ident(_)) {
            self.advance();
            let name = self.expect_ident()?;
            let params = self.parse_params()?;
            let body = self.parse_braced_body()?;
            return Ok(Stmt::FunctionDecl { name, params, body });
        }
        let expr = self.parse_assignment()?;
        self.eat(&Token::Semi);
        Ok(Stmt::Expr(expr))
    }

    /// The body of an `if`/`while`/`for`: either a braced block or the
    /// single statement ECMAScript allows in its place.
    fn parse_block_or_statement(&mut self) -> Result<Vec<Stmt>, Refusal> {
        if self.at(&Token::LBrace) {
            self.advance();
            let body = self.parse_statements_until(&Token::RBrace)?;
            self.expect(&Token::RBrace)?;
            return Ok(body);
        }
        Ok(vec![self.parse_statement()?])
    }

    fn parse_for(&mut self) -> Result<Stmt, Refusal> {
        self.advance(); // `for`
        self.expect(&Token::LParen)?;

        // `for (var k in o)` / `for (k in o)` — decided by looking for the
        // `in` that follows the binding rather than by parsing the init and
        // backtracking, so the two forms never half-consume each other.
        let declares = self.at_word("var") || self.at_word("let") || self.at_word("const");
        let name_at = if declares { 1 } else { 0 };
        if matches!(self.peek_at(name_at), Token::Ident(_))
            && matches!(self.peek_at(name_at + 1), Token::Ident(w) if w == "in")
        {
            if declares {
                self.advance();
            }
            let name = self.expect_ident()?;
            self.advance(); // `in`
            let object = self.parse_assignment()?;
            self.expect(&Token::RParen)?;
            let body = self.parse_block_or_statement()?;
            return Ok(Stmt::ForIn {
                declares,
                name,
                object,
                body,
            });
        }

        let init = if self.at(&Token::Semi) {
            self.advance();
            None
        } else {
            let stmt = self.parse_statement()?;
            // `parse_statement` consumes the `;` that closes the init.
            Some(Box::new(stmt))
        };
        let test = if self.at(&Token::Semi) {
            None
        } else {
            Some(self.parse_assignment()?)
        };
        self.expect(&Token::Semi)?;
        let update = if self.at(&Token::RParen) {
            None
        } else {
            Some(self.parse_assignment()?)
        };
        self.expect(&Token::RParen)?;
        let body = self.parse_block_or_statement()?;
        Ok(Stmt::For {
            init,
            test,
            update,
            body,
        })
    }

    fn parse_params(&mut self) -> Result<Vec<Name>, Refusal> {
        self.expect(&Token::LParen)?;
        let mut params = Vec::new();
        if !self.at(&Token::RParen) {
            loop {
                params.push(self.expect_ident()?);
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
        }
        self.expect(&Token::RParen)?;
        Ok(params)
    }

    fn parse_braced_body(&mut self) -> Result<Vec<Stmt>, Refusal> {
        self.expect(&Token::LBrace)?;
        let body = self.parse_statements_until(&Token::RBrace)?;
        self.expect(&Token::RBrace)?;
        Ok(body)
    }

    // ── Expressions ─────────────────────────────────────────────────

    /// One expression, which every bracket, every argument and every arm of a
    /// conditional holds: the reader is a level deeper within it.
    fn parse_assignment(&mut self) -> Result<Expr, Refusal> {
        self.enter()?;
        let expr = self.assignment()?;
        self.depth.leave();
        Ok(expr)
    }

    fn assignment(&mut self) -> Result<Expr, Refusal> {
        let start = self.start();
        let mark = self.depth.mark();
        let left = self.parse_conditional()?;
        let op = match self.peek() {
            Token::Assign => None,
            Token::OpAssign(op) => Some(map_arith(*op)),
            _ => return Ok(left),
        };
        self.advance();
        let value = self.parse_assignment()?;
        self.node(
            mark,
            ExprKind::Assign {
                op,
                target: Box::new(left),
                value: Box::new(value),
            },
            self.since(start),
        )
    }

    fn parse_conditional(&mut self) -> Result<Expr, Refusal> {
        let start = self.start();
        let mark = self.depth.mark();
        let condition = self.parse_logical_or()?;
        if !self.eat(&Token::Question) {
            return Ok(condition);
        }
        let consequent = self.parse_assignment()?;
        self.expect(&Token::Colon)?;
        let alternate = self.parse_assignment()?;
        self.node(
            mark,
            ExprKind::Conditional {
                condition: Box::new(condition),
                consequent: Box::new(consequent),
                alternate: Box::new(alternate),
            },
            self.since(start),
        )
    }

    fn parse_logical_or(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_logical_and()?;
        while self.eat(&Token::PipePipe) {
            let right = self.parse_logical_and()?;
            left = self.logical(mark, LogicalOp::Or, left, right)?;
        }
        Ok(left)
    }

    fn parse_logical_and(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_bitwise_or()?;
        while self.eat(&Token::AmpAmp) {
            let right = self.parse_bitwise_or()?;
            left = self.logical(mark, LogicalOp::And, left, right)?;
        }
        Ok(left)
    }

    fn parse_bitwise_or(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_bitwise_xor()?;
        while self.eat(&Token::Pipe) {
            let right = self.parse_bitwise_xor()?;
            left = self.binary(mark, BinOp::BitOr, left, right)?;
        }
        Ok(left)
    }

    fn parse_bitwise_xor(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_bitwise_and()?;
        while self.eat(&Token::Caret) {
            let right = self.parse_bitwise_and()?;
            left = self.binary(mark, BinOp::BitXor, left, right)?;
        }
        Ok(left)
    }

    fn parse_bitwise_and(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_equality()?;
        while self.eat(&Token::Amp) {
            let right = self.parse_equality()?;
            left = self.binary(mark, BinOp::BitAnd, left, right)?;
        }
        Ok(left)
    }

    fn parse_equality(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_relational()?;
        loop {
            let op = match self.peek() {
                Token::StrictEq => BinOp::StrictEq,
                Token::StrictNeq => BinOp::StrictNeq,
                Token::LooseEq => BinOp::LooseEq,
                Token::LooseNeq => BinOp::LooseNeq,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_relational()?;
            left = self.binary(mark, op, left, right)?;
        }
    }

    fn parse_relational(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_shift()?;
        loop {
            let op = match self.peek() {
                Token::Lt => BinOp::Lt,
                Token::Gt => BinOp::Gt,
                Token::LtEq => BinOp::LtEq,
                Token::GtEq => BinOp::GtEq,
                Token::Ident(w) if w == "instanceof" => BinOp::InstanceOf,
                Token::Ident(w) if w == "in" => BinOp::In,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_shift()?;
            left = self.binary(mark, op, left, right)?;
        }
    }

    fn parse_shift(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_additive()?;
        loop {
            let op = match self.peek() {
                Token::Shl => BinOp::Shl,
                Token::Shr => BinOp::Shr,
                Token::UShr => BinOp::UShr,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_additive()?;
            left = self.binary(mark, op, left, right)?;
        }
    }

    fn parse_additive(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_multiplicative()?;
        loop {
            let op = match self.peek() {
                Token::Plus => BinOp::Add,
                Token::Minus => BinOp::Sub,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_multiplicative()?;
            left = self.binary(mark, op, left, right)?;
        }
    }

    fn parse_multiplicative(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut left = self.parse_unary()?;
        loop {
            let op = match self.peek() {
                Token::Star => BinOp::Mul,
                Token::Slash => BinOp::Div,
                Token::Percent => BinOp::Mod,
                _ => return Ok(left),
            };
            self.advance();
            let right = self.parse_unary()?;
            left = self.binary(mark, op, left, right)?;
        }
    }

    fn parse_unary(&mut self) -> Result<Expr, Refusal> {
        let start = self.start();
        let mark = self.depth.mark();
        let op = match self.peek() {
            Token::Minus => Some(UnaryOp::Neg),
            Token::Plus => Some(UnaryOp::Pos),
            Token::Bang => Some(UnaryOp::Not),
            Token::Tilde => Some(UnaryOp::BitNot),
            Token::Ident(w) if w == "typeof" => Some(UnaryOp::TypeOf),
            _ => None,
        };
        if let Some(op) = op {
            self.advance();
            self.enter()?;
            let operand = self.parse_unary()?;
            self.depth.leave();
            return self.node(
                mark,
                ExprKind::Unary {
                    op,
                    operand: Box::new(operand),
                },
                self.since(start),
            );
        }
        let update = match self.peek() {
            Token::PlusPlus => Some(UpdateOp::Inc),
            Token::MinusMinus => Some(UpdateOp::Dec),
            _ => None,
        };
        if let Some(op) = update {
            self.advance();
            self.enter()?;
            let target = self.parse_unary()?;
            self.depth.leave();
            return self.node(
                mark,
                ExprKind::Update {
                    op,
                    prefix: true,
                    target: Box::new(target),
                },
                self.since(start),
            );
        }
        self.parse_postfix()
    }

    fn parse_postfix(&mut self) -> Result<Expr, Refusal> {
        let mark = self.depth.mark();
        let mut expr = self.parse_primary()?;
        loop {
            let start = expr.span.start;
            match self.peek() {
                Token::Dot => {
                    let accessor = self.start();
                    self.advance();
                    let name = self.expect_ident()?;
                    let property = Name {
                        text: name.text,
                        span: self.since(accessor),
                    };
                    expr = self.node(
                        mark,
                        ExprKind::Member {
                            object: Box::new(expr),
                            property,
                        },
                        self.since(start),
                    )?;
                }
                Token::LBracket => {
                    let accessor = self.start();
                    self.advance();
                    let index = self.parse_assignment()?;
                    self.expect(&Token::RBracket)?;
                    // ECMA-262 11.2.1 defines `obj.name` as `obj["name"]`
                    // — one operation, and the dot is the sugar. A
                    // literal key is folded into the same node here so
                    // that everything downstream sees one shape: the
                    // emitter's rules hang off the property being named,
                    // and while the two spellings arrived as two nodes,
                    // `t['length']` reached a nil where `t.length` was
                    // measured and `_event['name']()` generated cleanly
                    // where `_event.name()` was refused.
                    //
                    // The lowering is unchanged for every key that is
                    // not one of those names: a `Member` this datamodel
                    // has no rule for emits `obj["key"]` through the
                    // same encoder `Index` used. The accessor keeps its
                    // brackets as written, so a refusal of the member
                    // names `['length']` where `['length']` was written.
                    let kind = match index.kind {
                        ExprKind::Str(text) => ExprKind::Member {
                            object: Box::new(expr),
                            property: Name {
                                text,
                                span: self.since(accessor),
                            },
                        },
                        kind => ExprKind::Index {
                            object: Box::new(expr),
                            index: Box::new(Expr::new(kind, index.span)),
                        },
                    };
                    expr = self.node(mark, kind, self.since(start))?;
                }
                Token::LParen => {
                    let args = self.parse_arguments()?;
                    expr = self.node(
                        mark,
                        ExprKind::Call {
                            callee: Box::new(expr),
                            args,
                        },
                        self.since(start),
                    )?;
                }
                Token::PlusPlus => {
                    self.advance();
                    expr = self.node(
                        mark,
                        ExprKind::Update {
                            op: UpdateOp::Inc,
                            prefix: false,
                            target: Box::new(expr),
                        },
                        self.since(start),
                    )?;
                }
                Token::MinusMinus => {
                    self.advance();
                    expr = self.node(
                        mark,
                        ExprKind::Update {
                            op: UpdateOp::Dec,
                            prefix: false,
                            target: Box::new(expr),
                        },
                        self.since(start),
                    )?;
                }
                _ => return Ok(expr),
            }
        }
    }

    fn parse_arguments(&mut self) -> Result<Vec<Expr>, Refusal> {
        self.expect(&Token::LParen)?;
        let mut args = Vec::new();
        if !self.at(&Token::RParen) {
            loop {
                args.push(self.parse_assignment()?);
                if !self.eat(&Token::Comma) {
                    break;
                }
            }
        }
        self.expect(&Token::RParen)?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expr, Refusal> {
        let start = self.start();
        let mark = self.depth.mark();
        match self.peek().clone() {
            Token::Number(n) => {
                self.advance();
                self.node(mark, ExprKind::Number(n), self.since(start))
            }
            // The lexer read the escapes, by this dialect's rules, so the token
            // carries the characters the literal denotes, which the emitter
            // writes for Lua from the characters rather than from a spelling
            // in another escape grammar.
            Token::String { value } => {
                self.advance();
                self.node(mark, ExprKind::Str(value), self.since(start))
            }
            Token::LParen => {
                self.advance();
                let inner = self.parse_assignment()?;
                self.expect(&Token::RParen)?;
                Ok(inner)
            }
            Token::LBracket => {
                self.advance();
                let mut items = Vec::new();
                if !self.at(&Token::RBracket) {
                    loop {
                        items.push(self.parse_assignment()?);
                        if !self.eat(&Token::Comma) {
                            break;
                        }
                        // `[1, 2, ]` — a trailing comma is legal ECMAScript
                        // and carries no element.
                        if self.at(&Token::RBracket) {
                            break;
                        }
                    }
                }
                self.expect(&Token::RBracket)?;
                self.node(mark, ExprKind::Array(items), self.since(start))
            }
            Token::LBrace => {
                self.advance();
                let mut props = Vec::new();
                if !self.at(&Token::RBrace) {
                    loop {
                        let key = match self.advance() {
                            Token::Ident(name) => name,
                            Token::String { value } => value,
                            Token::Number(n) => n,
                            other => {
                                return Err(self.refuse_last(ExprError::ParseMismatch {
                                    expected: "property name".into(),
                                    got: other.to_string(),
                                }))
                            }
                        };
                        self.expect(&Token::Colon)?;
                        let value = self.parse_assignment()?;
                        props.push((key, value));
                        if !self.eat(&Token::Comma) {
                            break;
                        }
                        if self.at(&Token::RBrace) {
                            break;
                        }
                    }
                }
                self.expect(&Token::RBrace)?;
                self.node(mark, ExprKind::Object(props), self.since(start))
            }
            Token::Ident(word) => {
                let literal = match word.as_str() {
                    "true" => Some(ExprKind::Bool(true)),
                    "false" => Some(ExprKind::Bool(false)),
                    "null" | "undefined" => Some(ExprKind::Nullish),
                    "this" => Some(ExprKind::This),
                    _ => None,
                };
                if let Some(kind) = literal {
                    self.advance();
                    return self.node(mark, kind, self.since(start));
                }
                match word.as_str() {
                    "function" => {
                        self.advance();
                        let name = match self.peek() {
                            Token::Ident(_) => Some(self.expect_ident()?),
                            _ => None,
                        };
                        let params = self.parse_params()?;
                        let body = self.parse_braced_body()?;
                        return self.node(
                            mark,
                            ExprKind::Function { name, params, body },
                            self.since(start),
                        );
                    }
                    "new" => {
                        self.advance();
                        // `new a.b.C(args)` — the callee is a member path,
                        // and the argument list belongs to the `new`, not to
                        // a call applied to its result.
                        let callee_start = self.start();
                        let callee_mark = self.depth.mark();
                        let mut callee = match self.advance() {
                            Token::Ident(name) => self.node(
                                callee_mark,
                                ExprKind::Ident(name),
                                self.since(callee_start),
                            )?,
                            other => {
                                return Err(self.refuse_last(ExprError::ParseMismatch {
                                    expected: "constructor name after 'new'".into(),
                                    got: other.to_string(),
                                }))
                            }
                        };
                        while self.at(&Token::Dot) {
                            let accessor = self.start();
                            self.advance();
                            let name = self.expect_ident()?;
                            callee = self.node(
                                callee_mark,
                                ExprKind::Member {
                                    object: Box::new(callee),
                                    property: Name {
                                        text: name.text,
                                        span: self.since(accessor),
                                    },
                                },
                                self.since(callee_start),
                            )?;
                        }
                        let args = if self.at(&Token::LParen) {
                            self.parse_arguments()?
                        } else {
                            Vec::new()
                        };
                        return self.node(
                            mark,
                            ExprKind::New {
                                callee: Box::new(callee),
                                args,
                            },
                            self.since(start),
                        );
                    }
                    _ => {}
                }
                // ECMA-262 12.7.2: a reserved word is not an identifier, so
                // an expression that uses one where a value belongs is a
                // syntax error. W3C test 344 (`cond="return"`) is exactly
                // that, and §5.9.1 says an unevaluable cond raises
                // error.execution and reads as false — so this rejection is
                // what the *seam* turns into that runtime error, rather than
                // something the emitter quietly renames into a global.
                if is_reserved_word(&word) {
                    return Err(self.refuse_next(ExprError::UnsupportedConstruct {
                        construct: format!("reserved word '{word}' used as a value"),
                        observed: Some(word),
                    }));
                }
                self.advance();
                self.node(mark, ExprKind::Ident(word), self.since(start))
            }
            other => Err(self.refuse_next(ExprError::UnexpectedToken {
                token: other.to_string(),
            })),
        }
    }
}

/// ECMA-262 12.7.2 reserved words, minus the ones this parser handles as
/// syntax of their own (`this`, `new`, `typeof`, `function`, `instanceof`,
/// `in`, `var`, `null`, `true`, `false`) and minus the statement keywords a
/// statement position consumes before reaching here.
fn is_reserved_word(word: &str) -> bool {
    const RESERVED: &[&str] = &[
        "await", "break", "case", "catch", "class", "const", "continue", "debugger", "default",
        "delete", "do", "else", "enum", "export", "extends", "finally", "for", "if", "import",
        "let", "return", "static", "super", "switch", "throw", "try", "void", "while", "with",
        "yield",
    ];
    RESERVED.contains(&word)
}

/// Map the arithmetic operator a compound assignment carries from the
/// shared lexer's [`crate::forge::expr::ArithOp`] to this dialect's.
fn map_arith(op: crate::forge::expr::ArithOp) -> BinOp {
    use crate::forge::expr::ArithOp;
    match op {
        ArithOp::Add => BinOp::Add,
        ArithOp::Sub => BinOp::Sub,
        ArithOp::Mul => BinOp::Mul,
        ArithOp::Div => BinOp::Div,
        ArithOp::Mod => BinOp::Mod,
    }
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Resolving the identifiers an expression reads.
//!
//! [`super::lua`] decides *shape*: what Lua an AST node becomes. This
//! decides *names*: whether the node is allowed to name what it names.
//! The two are separate walks on purpose. A name is answerable only with
//! the document's declarations and the bindings the expression itself
//! introduces, which is state the emitter has no reason to hold, so this
//! walk answers it once and hands the emitter what the emitter's shape
//! depends on: which references to an object of the language are provably
//! that object ([`LanguageObjects`]). Name resolution annotates, and the
//! lowering consumes the annotation.
//!
//! # The objects of the language
//!
//! `Math`, `JSON` and `Object` are writable properties of ECMA-262's
//! global object, and the Lua runtime installs them as ordinary globals
//! (`sce/include/scripting/ecma_semantics.lua`, `json_builtins.lua`). A
//! document variable of one of those names IS that global: a `<data>`
//! replaces it when the data model is initialised, an `<assign>` or a
//! `<foreach item>` when it runs, and a parameter or a `var` of a function
//! hides it. A reference the walk proves is the language's object (no
//! enclosing function binds the name, the document declares none of it, and
//! the source writes none of it) is written by the emitter in its own
//! vocabulary, and only there are the vocabulary's refusals asked
//! (`Math.TAU`, `JSON.serialize`, `Math` as a value). Any other reference
//! is an ordinary read of whatever the name holds when it runs, which is
//! the language's object until something replaces it, so no flow of the
//! document has to be followed to answer it.
//!
//! # What is refused
//!
//! A free identifier that nothing declares, in one of two readings:
//!
//! * A **standard global SCE does not install** — `Date`, `parseInt`,
//!   `isNaN`. ECMA-262 defines it, this datamodel does not have it, and
//!   the answer is [`super::builtins`]'s: name the vocabulary that does
//!   exist. Same rule as `words.map(...)`, one AST node up.
//! * **Anything else** — `conut`, `helepr`, `undefinedHelper`. Nothing in
//!   the language or the document gives it a meaning, which in practice
//!   means it is a misspelling, and the document's own declarations are
//!   where the correction comes from.
//!
//! Either refusal is raised at the identifier, which is the text it names.
//!
//! Before this walk both lowered verbatim and reached Lua as globals,
//! where reading an unset global yields `nil` and the arithmetic or the
//! call that followed died with a Lua message naming neither the SCXML
//! nor the identifier.
//!
//! # Why hoisting is modelled
//!
//! `var` in ECMAScript binds for the whole enclosing function regardless
//! of where it is written, so
//!
//! ```text
//! function f() { total = total + 1; var total; }
//! ```
//!
//! declares `total` and a walk that bound names in source order would
//! call the first mention undeclared. [`bindings_hoisted_into`] collects a
//! function body's `var` and `function` declarations before the body is
//! walked, and stops at a nested function boundary — which is exactly
//! where ECMAScript stops.

use std::collections::BTreeSet;

use super::builtins;
use super::scope::{children, DocumentScope};
use super::{BinOp, Expr, ExprKind, Refusal, Span, Stmt};
use crate::forge::error::ExprError;

/// The references a source makes to an object of the language that are
/// provably that object, by where each is written.
///
/// The objects are the three namespaces this datamodel installs
/// ([`builtins::Namespace`]) and `Array`, which `instanceof` reads. A
/// reference is proved when no function around it binds the name, the
/// document declares none of it ([`DocumentScope::binds`]), and the source
/// writes none of it. [`super::lua`] writes a proved reference in its own
/// vocabulary and asks the vocabulary's refusals of it; any other reference
/// is an ordinary read of the name.
#[derive(Debug, Clone, Default)]
pub struct LanguageObjects {
    at: BTreeSet<(usize, usize)>,
}

impl LanguageObjects {
    /// Whether the reference written at `span` is provably the language's
    /// object.
    pub fn proves(&self, span: &Span) -> bool {
        self.at.contains(&(span.start, span.end))
    }

    fn note(&mut self, span: &Span) {
        self.at.insert((span.start, span.end));
    }
}

/// Whether `name` names an object of the language a reference may be proved
/// to be, and so a name whose re-declaration changes what a reference to it
/// lowers to.
pub fn names_a_language_object(name: &str) -> bool {
    builtins::Namespace::from_ident(name).is_some() || name == "Array"
}

/// Resolve every identifier an expression reads, and say which of its
/// references are provably an object of the language.
pub fn expression(expr: &Expr, scope: &DocumentScope) -> Result<LanguageObjects, Refusal> {
    let mut frames = Frames::new(scope, names_written_in_expression(expr), true);
    frames.expression(expr)?;
    Ok(frames.objects)
}

/// Resolve every identifier a statement list reads, and say which of its
/// references are provably an object of the language.
///
/// The chunk's own top level is a binding frame: a `<script>`'s `var` is
/// emitted as a datamodel global, so it binds here as well as in the
/// [`DocumentScope`] the model built.
pub fn script(stmts: &[Stmt], scope: &DocumentScope) -> Result<LanguageObjects, Refusal> {
    let mut frames = Frames::new(scope, names_written_in(stmts), true);
    frames.enter(bindings_hoisted_into(stmts));
    for stmt in stmts {
        frames.statement(stmt)?;
    }
    Ok(frames.objects)
}

/// Which references of an expression are provably an object of the
/// language, for a caller that reads the expression without the document it
/// stands in and asks nothing else: no name is refused.
pub fn language_objects_in_expression(expr: &Expr, scope: &DocumentScope) -> LanguageObjects {
    let mut frames = Frames::new(scope, names_written_in_expression(expr), false);
    let walked = frames.expression(expr);
    debug_assert!(walked.is_ok(), "a walk that judges no name refuses none");
    frames.objects
}

/// [`language_objects_in_expression`] for a statement list.
pub fn language_objects_in_script(stmts: &[Stmt], scope: &DocumentScope) -> LanguageObjects {
    let mut frames = Frames::new(scope, names_written_in(stmts), false);
    frames.enter(bindings_hoisted_into(stmts));
    for stmt in stmts {
        let walked = frames.statement(stmt);
        debug_assert!(walked.is_ok(), "a walk that judges no name refuses none");
    }
    frames.objects
}

struct Frames<'a> {
    scope: &'a DocumentScope,
    lexical: Vec<BTreeSet<String>>,
    /// The names the source writes as a whole anywhere in it
    /// ([`names_written_in`]).
    written: BTreeSet<String>,
    /// Whether a name nothing declares is refused, or only the language's
    /// objects are found.
    judging: bool,
    objects: LanguageObjects,
}

impl<'a> Frames<'a> {
    fn new(scope: &'a DocumentScope, written: BTreeSet<String>, judging: bool) -> Self {
        Self {
            scope,
            lexical: Vec::new(),
            written,
            judging,
            objects: LanguageObjects::default(),
        }
    }

    fn enter(&mut self, names: BTreeSet<String>) {
        self.lexical.push(names);
    }

    fn leave(&mut self) {
        self.lexical.pop();
    }

    fn bind(&mut self, name: &str) {
        if let Some(frame) = self.lexical.last_mut() {
            frame.insert(name.to_string());
        }
    }

    fn bound(&self, name: &str) -> bool {
        self.lexical.iter().any(|frame| frame.contains(name))
    }

    /// Whether anything but the language holds `name` where it is read: a
    /// function around the read, the document, or a write of the source.
    fn held_otherwise(&self, name: &str) -> bool {
        self.bound(name) || self.scope.binds(name) || self.written.contains(name)
    }

    /// Note the reference to `name` written at `at` when it is provably an
    /// object of the language.
    fn note(&mut self, name: &str, at: &Span) {
        if names_a_language_object(name) && !self.held_otherwise(name) {
            self.objects.note(at);
        }
    }

    /// A name read for its value, written at `at`.
    fn read(&mut self, name: &str, at: &Span) -> Result<(), Refusal> {
        self.note(name, at);
        if !self.judging || self.bound(name) || self.scope.declares(name) {
            return Ok(());
        }
        if let Some(kind) = self.scope.inline_kind(name) {
            return Err(ExprError::InlineKindIsNoValue {
                name: name.to_string(),
                kind,
            }
            .at(Some(at.clone())));
        }
        let refusal =
            builtins::unsupported_global(name).unwrap_or_else(|| ExprError::UnknownIdentifier {
                name: name.to_string(),
                candidates: self.scope.candidates_for(name),
            });
        Err(refusal.at(Some(at.clone())))
    }

    fn expression(&mut self, expr: &Expr) -> Result<(), Refusal> {
        match &expr.kind {
            ExprKind::Number(_)
            | ExprKind::Str(_)
            | ExprKind::Bool(_)
            | ExprKind::Nullish
            | ExprKind::This => Ok(()),
            ExprKind::Ident(name) => self.read(name, &expr.span),
            ExprKind::Array(items) => {
                for item in items {
                    self.expression(item)?;
                }
                Ok(())
            }
            ExprKind::Object(props) => {
                // A property key is a name in the object, not in the
                // datamodel: `{ Date: 1 }` declares nothing and reaches
                // for nothing.
                for (_, value) in props {
                    self.expression(value)?;
                }
                Ok(())
            }
            // Likewise a member's property: `x.length` asks `x` for a
            // field, and `length` is answered by the receiver.
            ExprKind::Member { object, .. } => self.expression(object),
            ExprKind::Index { object, index } => {
                self.expression(object)?;
                self.expression(index)
            }
            ExprKind::Call { callee, args } | ExprKind::New { callee, args } => {
                self.expression(callee)?;
                for arg in args {
                    self.expression(arg)?;
                }
                Ok(())
            }
            ExprKind::Unary { operand, op } => {
                // §ecma-262-11.4.3: `typeof` on an undeclared name is the
                // one read that does not throw — it answers `"undefined"`.
                // It is how a document asks whether something exists, so
                // refusing it would refuse the question.
                if matches!(op, super::UnaryOp::TypeOf) {
                    if let ExprKind::Ident(name) = &operand.kind {
                        self.note(name, &operand.span);
                        return Ok(());
                    }
                }
                self.expression(operand)
            }
            // `x++` reads before it writes.
            ExprKind::Update { target, .. } => self.expression(target),
            ExprKind::Binary { op, left, right } => {
                self.expression(left)?;
                // `x instanceof Array` names the one constructor this
                // datamodel represents, and [`super::lua`] consumes the
                // name rather than reading it, where the name is proved to
                // be the language's `Array`. Every other spelling, a
                // document's own `Array` among them, is refused there as a
                // construct.
                if matches!(op, BinOp::InstanceOf) {
                    if let ExprKind::Ident(name) = &right.kind {
                        self.note(name, &right.span);
                    }
                    return Ok(());
                }
                self.expression(right)
            }
            ExprKind::Logical { left, right, .. } => {
                self.expression(left)?;
                self.expression(right)
            }
            ExprKind::Conditional {
                condition,
                consequent,
                alternate,
            } => {
                self.expression(condition)?;
                self.expression(consequent)?;
                self.expression(alternate)
            }
            ExprKind::Function { name, params, body } => {
                let mut frame = bindings_hoisted_into(body);
                frame.extend(params.iter().map(|param| param.text.clone()));
                // A named function expression can call itself.
                if let Some(name) = name {
                    frame.insert(name.text.clone());
                }
                self.enter(frame);
                let result = self.statements(body);
                self.leave();
                result
            }
            ExprKind::Assign { op, target, value } => {
                match &target.kind {
                    // §ecma-262-10.2.1: assigning to a name nothing
                    // declares creates it. A compound assignment reads
                    // first, so only a plain `=` gets that licence.
                    ExprKind::Ident(name) => {
                        if op.is_some() {
                            self.read(name, &target.span)?;
                        } else {
                            self.bind(name);
                        }
                    }
                    _ => self.expression(target)?,
                }
                self.expression(value)
            }
        }
    }

    fn statements(&mut self, stmts: &[Stmt]) -> Result<(), Refusal> {
        for stmt in stmts {
            self.statement(stmt)?;
        }
        Ok(())
    }

    fn statement(&mut self, stmt: &Stmt) -> Result<(), Refusal> {
        match stmt {
            Stmt::Empty | Stmt::Break | Stmt::Continue => Ok(()),
            Stmt::Expr(expr) => self.expression(expr),
            Stmt::VarDecl(bindings) => {
                for (name, init) in bindings {
                    self.bind(&name.text);
                    if let Some(expr) = init {
                        self.expression(expr)?;
                    }
                }
                Ok(())
            }
            Stmt::If {
                condition,
                consequent,
                alternate,
            } => {
                self.expression(condition)?;
                self.statements(consequent)?;
                self.statements(alternate)
            }
            Stmt::While { condition, body } => {
                self.expression(condition)?;
                self.statements(body)
            }
            Stmt::For {
                init,
                test,
                update,
                body,
            } => {
                if let Some(init) = init {
                    self.statement(init)?;
                }
                if let Some(test) = test {
                    self.expression(test)?;
                }
                if let Some(update) = update {
                    self.expression(update)?;
                }
                self.statements(body)
            }
            Stmt::ForIn {
                name, object, body, ..
            } => {
                // The loop variable is written by the loop, whether or not
                // the source spelled `var` — [`super::lua`] emits it as the
                // Lua loop variable either way.
                self.bind(&name.text);
                self.expression(object)?;
                self.statements(body)
            }
            Stmt::Return(expr) => match expr {
                Some(expr) => self.expression(expr),
                None => Ok(()),
            },
            Stmt::FunctionDecl { name, params, body } => {
                let mut frame = bindings_hoisted_into(body);
                frame.extend(params.iter().map(|param| param.text.clone()));
                frame.insert(name.text.clone());
                self.enter(frame);
                let result = self.statements(body);
                self.leave();
                result
            }
        }
    }
}

/// Every name a statement list writes as a whole, at any depth: the target
/// of an assignment, plain or compound, and of an update, and the variable
/// of a `for-in`.
///
/// Where nothing nearer binds it, such a write creates or replaces the
/// global of that name (ECMA-262 10.2.1, 11.13, 12.6.4), so a reference to
/// an object of the language anywhere in the same source may read what the
/// write left, in a later turn of a loop as in a later statement, and is not
/// proved. A write a nearer binding takes is counted too: that costs a
/// reference its own vocabulary, and the ordinary read it gets instead
/// answers the same.
fn names_written_in(stmts: &[Stmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for stmt in stmts {
        written_by_statement(stmt, &mut out);
    }
    out
}

/// [`names_written_in`] for an expression.
fn names_written_in_expression(expr: &Expr) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    written_by_expression(expr, &mut out);
    out
}

fn written_by_statement(stmt: &Stmt, out: &mut BTreeSet<String>) {
    match stmt {
        Stmt::Expr(expr) | Stmt::Return(Some(expr)) => written_by_expression(expr, out),
        Stmt::VarDecl(bindings) => {
            for (_, init) in bindings {
                if let Some(expr) = init {
                    written_by_expression(expr, out);
                }
            }
        }
        Stmt::If {
            condition,
            consequent,
            alternate,
        } => {
            written_by_expression(condition, out);
            for nested in consequent.iter().chain(alternate) {
                written_by_statement(nested, out);
            }
        }
        Stmt::While { condition, body } => {
            written_by_expression(condition, out);
            for nested in body {
                written_by_statement(nested, out);
            }
        }
        Stmt::For {
            init,
            test,
            update,
            body,
        } => {
            if let Some(init) = init {
                written_by_statement(init, out);
            }
            for expr in test.iter().chain(update) {
                written_by_expression(expr, out);
            }
            for nested in body {
                written_by_statement(nested, out);
            }
        }
        Stmt::ForIn {
            name, object, body, ..
        } => {
            out.insert(name.text.clone());
            written_by_expression(object, out);
            for nested in body {
                written_by_statement(nested, out);
            }
        }
        Stmt::FunctionDecl { body, .. } => {
            for nested in body {
                written_by_statement(nested, out);
            }
        }
        Stmt::Return(None) | Stmt::Break | Stmt::Continue | Stmt::Empty => {}
    }
}

fn written_by_expression(expr: &Expr, out: &mut BTreeSet<String>) {
    match &expr.kind {
        ExprKind::Assign { target, .. } | ExprKind::Update { target, .. } => {
            if let ExprKind::Ident(name) = &target.kind {
                out.insert(name.clone());
            }
        }
        ExprKind::Function { body, .. } => {
            for nested in body {
                written_by_statement(nested, out);
            }
        }
        _ => {}
    }
    for child in children(expr) {
        written_by_expression(child, out);
    }
}

/// The names a statement list binds for the whole of its enclosing
/// function — ECMA-262's `var` and function-declaration hoisting.
///
/// Descends through blocks, loops and branches, because `var` is not
/// block-scoped, and stops at a nested function, because that is a new
/// variable environment.
fn bindings_hoisted_into(stmts: &[Stmt]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    hoist(stmts, &mut out);
    out
}

fn hoist(stmts: &[Stmt], out: &mut BTreeSet<String>) {
    for stmt in stmts {
        match stmt {
            Stmt::VarDecl(bindings) => {
                for (name, _) in bindings {
                    out.insert(name.text.clone());
                }
            }
            Stmt::FunctionDecl { name, .. } => {
                out.insert(name.text.clone());
            }
            Stmt::If {
                consequent,
                alternate,
                ..
            } => {
                hoist(consequent, out);
                hoist(alternate, out);
            }
            Stmt::While { body, .. } => hoist(body, out),
            Stmt::For { init, body, .. } => {
                if let Some(init) = init {
                    hoist(std::slice::from_ref(init.as_ref()), out);
                }
                hoist(body, out);
            }
            Stmt::ForIn {
                declares,
                name,
                body,
                ..
            } => {
                if *declares {
                    out.insert(name.text.clone());
                }
                hoist(body, out);
            }
            Stmt::Expr(_) | Stmt::Return(_) | Stmt::Break | Stmt::Continue | Stmt::Empty => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A statechart with a variable and an inline condition beside it.
    const DOOR: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml"
       xmlns:sce="http://sce.dev/ext"
       name="door" datamodel="ecmascript" initial="closed">
  <datamodel>
    <data id="ready" expr="true"/>
    <data id="canEnterProgramming" sce:kind="condition">
      <datamodel>
        <data id="ignition" sce:type="bool" sce:direction="in"/>
        <data id="result" sce:type="bool" sce:direction="out" expr="ignition === true"/>
      </datamodel>
    </data>
  </datamodel>
  <state id="closed"/>
</scxml>"#;

    /// What resolving `source` against the door's scope refuses, if anything.
    fn refused(source: &str) -> Option<ExprError> {
        let model = crate::parser::SCXMLParser::new()
            .parse_string(DOOR, "door")
            .expect("the door parses");
        assert_eq!(
            model.inline_kinds.len(),
            1,
            "the door declares one inline kind"
        );
        let scope = DocumentScope::from_model(&model);
        let expr = super::super::parser::parse_expression(source).expect("the source parses");
        expression(&expr, &scope).err().map(|refusal| refusal.error)
    }

    /// The inline kind's id is refused as the artifact it is, not as a
    /// name nothing declares.
    #[test]
    fn an_inline_kinds_id_is_no_value() {
        match refused("canEnterProgramming") {
            Some(ExprError::InlineKindIsNoValue { name, kind }) => {
                assert_eq!((name.as_str(), kind), ("canEnterProgramming", "condition"));
            }
            other => panic!("expected InlineKindIsNoValue, got {other:?}"),
        }
        assert!(
            matches!(
                refused("canEnterProgramming()"),
                Some(ExprError::InlineKindIsNoValue { .. })
            ),
            "a call reads the name too"
        );
    }

    /// The controls: a declared variable resolves, and a name nothing
    /// declares is still an unknown identifier.
    #[test]
    fn a_variable_resolves_and_an_unknown_name_is_unknown() {
        assert!(refused("ready").is_none());
        assert!(matches!(
            refused("conut"),
            Some(ExprError::UnknownIdentifier { .. })
        ));
    }
}

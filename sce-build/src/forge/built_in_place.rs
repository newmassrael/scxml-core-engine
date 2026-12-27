// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Whether a C11 algorithm builds the value it returns where its caller holds it,
//! and which of its parameters it is lent: asked by the printer of the algorithm,
//! and by a document that calls it.

use crate::forge::model::{AlgorithmModel, AlgorithmStmt, AlgorithmValueType};

/// Whether a C11 algorithm takes a parameter of `ty` lent by a const pointer,
/// `const T *name` (docs/adr/0175, D11): a record, a union and an optional
/// record, whose value is as wide as its schema, are read where the caller
/// holds them and never copied into the algorithm's frame. A number, a
/// `bool`, a value of an enum and an optional one of them are narrow and
/// taken by value; a text, a byte string, a list and a map are lent already,
/// each as the view or the core its slot declares.
pub fn c11_lends(ty: &AlgorithmValueType) -> bool {
    ty.record_alias().is_some()
        || ty.union_alias().is_some()
        || matches!(ty.optional_elem(), Some(AlgorithmValueType::Record { .. }))
}

/// The locals of the algorithm `m` a C11 body builds where its caller's place
/// stands, `(*sce_out_)`, from their declarations (docs/adr/0175, D11), so that
/// no frame holds the record, the union or the optional record it returns:
/// each local of the very type the algorithm returns that a `<sce:return>`
/// names alone, that no other `<sce:return>` reads, and that no other such
/// local is in scope beside, since every one of them stands where the one
/// place does; a local of that type no return names is held in the frame and
/// stands beside them freely. The caller hands a place no argument it lends overlaps
/// (`codegen/c11-wide-assignment-aliases-argument`), so a local built there
/// writes nothing the body still reads.
///
/// None in an algorithm that may fail: a call that fails leaves its caller's
/// place as it was handed (SCE_FORGE.md §3.4.1), which a local built there
/// would have written. None in a body that holds a statement of a static
/// block, whose locals this does not read.
pub fn c11_returned_in_place(m: &AlgorithmModel) -> std::collections::BTreeSet<String> {
    let mut built = std::collections::BTreeSet::new();
    let Some(returned) = m.signature.return_type.as_ref() else {
        return built;
    };
    if m.signature.may_fail || !c11_lends(returned) {
        return built;
    }
    let mut walk = InPlaceWalk {
        returned,
        named: std::collections::BTreeSet::new(),
        read: std::collections::BTreeSet::new(),
        declared: Vec::new(),
        scopes: vec![Vec::new()],
        overlapping: Vec::new(),
        opaque: false,
    };
    walk.block(&m.body);
    if walk.opaque {
        return built;
    }
    let candidates: std::collections::BTreeSet<&String> = walk
        .declared
        .iter()
        .filter(|name| walk.named.contains(*name) && !walk.read.contains(*name))
        .collect();
    built.extend(
        candidates
            .iter()
            .filter(|name| {
                !walk.overlapping.iter().any(|(one, other)| {
                    (one == **name && candidates.contains(other))
                        || (other == **name && candidates.contains(one))
                })
            })
            .copied()
            .cloned(),
    );
    built
}

/// What [`c11_returned_in_place`] reads of a body in one walk: the names
/// `<sce:return>` names alone, the names any other `<sce:return>` reads, the
/// locals of the returned type in the order they are declared, the ones of
/// them open in each enclosing block, each two of them in scope together, and
/// whether a statement of a static block was met.
struct InPlaceWalk<'a> {
    pub returned: &'a AlgorithmValueType,
    pub named: std::collections::BTreeSet<String>,
    pub read: std::collections::BTreeSet<String>,
    pub declared: Vec<String>,
    pub(crate) scopes: Vec<Vec<String>>,
    overlapping: Vec<(String, String)>,
    opaque: bool,
}

impl InPlaceWalk<'_> {
    pub fn block(&mut self, stmts: &[AlgorithmStmt]) {
        for stmt in stmts {
            self.statement(stmt);
        }
    }

    /// `stmts`, a block of its own: the locals it declares go out of scope
    /// where it ends.
    fn nested(&mut self, stmts: &[AlgorithmStmt]) {
        self.scopes.push(Vec::new());
        self.block(stmts);
        self.scopes.pop();
    }

    /// The local `name` declared here: one of the returned type when `held`,
    /// in scope together with each such local open here.
    pub fn declare(&mut self, name: &str, held: bool) {
        if !held {
            return;
        }
        let open: Vec<String> = self.scopes.iter().flatten().cloned().collect();
        self.overlapping
            .extend(open.into_iter().map(|other| (name.to_string(), other)));
        if let Some(scope) = self.scopes.last_mut() {
            scope.push(name.to_string());
        }
        self.declared.push(name.to_string());
    }

    pub fn statement(&mut self, stmt: &AlgorithmStmt) {
        match stmt {
            AlgorithmStmt::Var {
                name,
                sce_type,
                init,
                ..
            } => self.declare(
                name,
                sce_type == self.returned
                    && !crate::forge::model::is_buffer_local(sce_type, init.as_deref()),
            ),
            AlgorithmStmt::RecordVar { name, alias, .. }
            | AlgorithmStmt::RecordFromCall { name, alias, .. } => {
                self.declare(name, self.returned.record_alias() == Some(alias.as_str()));
            }
            AlgorithmStmt::UnionVar { name, alias, .. }
            | AlgorithmStmt::UnionCopied { name, alias, .. } => {
                self.declare(name, self.returned.union_alias() == Some(alias.as_str()));
            }
            AlgorithmStmt::Return {
                expr: Some(expr), ..
            } => {
                let expr = expr.trim();
                if crate::forge::expr::read_identifiers(expr)
                    .is_ok_and(|names| names.len() == 1 && names[0] == expr)
                {
                    self.named.insert(expr.to_string());
                } else {
                    // A name this cannot read out of the expression is read
                    // by it, as far as this knows: the body builds none in
                    // place.
                    match crate::forge::expr::read_identifiers(expr) {
                        Ok(names) => self.read.extend(names),
                        Err(_) => self.opaque = true,
                    }
                }
            }
            AlgorithmStmt::If {
                then_body,
                else_body,
                ..
            } => {
                self.nested(then_body);
                if let Some(else_body) = else_body {
                    self.nested(else_body);
                }
            }
            AlgorithmStmt::While { body, .. } | AlgorithmStmt::Foreach { body, .. } => {
                self.nested(body);
            }
            AlgorithmStmt::Static(_) | AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => {
                self.opaque = true
            }
            AlgorithmStmt::Return { expr: None, .. }
            | AlgorithmStmt::Assign { .. }
            | AlgorithmStmt::Append { .. }
            | AlgorithmStmt::Put { .. }
            | AlgorithmStmt::Remove { .. }
            | AlgorithmStmt::Clear { .. }
            | AlgorithmStmt::Call { .. }
            | AlgorithmStmt::Require { .. } => {}
        }
    }
}

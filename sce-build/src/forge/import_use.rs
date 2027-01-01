// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! Which of a document's `<sce:import>` aliases its content names.
//!
//! A document may declare an import it never reads, and generated code must
//! not depend on it when it does. Go makes an unused import a compile error,
//! so every template that emitted one `import` line per declaration turned a
//! harmless leftover into a document that generates with exit 0 and does
//! not build (measured 2026-09-22: a transform importing an enum it never
//! read). The other backends only warn, which is why nothing else saw it.
//!
//! The answer is one set, asked once, before any backend renders: the
//! aliases the document names. The renderers then see only those imports,
//! so every backend agrees on what the document depends on — the verdict
//! cannot vary with the language asked for.
//!
//! # Why a name equal to an alias IS the alias
//!
//! [`crate::forge::namespace`] refuses a local declaration that reuses an
//! import's alias, so inside a document that passed it an identifier spelled
//! like an alias can only mean that import. That is what lets this module
//! read expressions for the names they mention without resolving them.
//!
//! # Where a document names an import
//!
//! Three kinds of position, and every one of them is walked below:
//!
//! * a type — `sce:type="enum:<alias>"`, on any field, parameter, local,
//!   constant or helper signature;
//! * an expression — `<alias>(…)` for a stateless kind, `<alias>.<member>`
//!   for a stateful one or an enum variant;
//! * a structural reference — a codec's embedded, repeated, chained or
//!   variant body, a link's framer and pools, a worker's link and outbox,
//!   an algorithm's `<sce:foreach in>` and `<sce:call target>`, a cycle's
//!   value space.
//!
//! A position added to the model and not to this walk drops the import it
//! names: the renderer then refuses the reference or emits code that does
//! not build, so the omission is loud — and the committed golden trees,
//! regenerated, are what prove the walk covers every form the corpus uses.

use std::collections::BTreeSet;

use crate::attribute_spelling::AttributeSpelling;
use crate::forge::error::ForgeError;
use crate::forge::expr;
use crate::forge::expression_site::ExpressionSite;
use crate::forge::model::{
    AlgorithmConstType, AlgorithmStmt, AlgorithmValueType, BitSize, CodecModel, CodecVariant,
    Cycle, ForgeDocument, ForgeField, ForgeImport, ForgeKind, SceType, SeamType,
};

/// The aliases of `imports` that `document` or its `cycles` name.
///
/// `document` is the one about to be rendered — after any rewrite that
/// runs before rendering — so the set describes the code that is emitted.
///
/// ⚠ This walk parses every expression of the document before any backend
/// does, so an expression that does not parse is refused HERE, not by a
/// renderer — and is placed here, from the spelling each position keeps.
/// It used to answer with the bare refusal, which reached the wire with a
/// file and no row (measured 2026-09-23).
pub fn named_aliases(
    document: &ForgeDocument,
    cycles: &[Cycle],
    imports: &[ForgeImport],
) -> Result<BTreeSet<String>, ForgeError> {
    let mut names = names_of(document, cycles, None)?;
    // A record an operation of a seam answers holds fields of enumerations
    // the seam imports by the record's own aliases (docs/adr/0170, the
    // amendment in order step 5), which the record's document names and this
    // walk does not read: every enumeration such a seam imports is named. The
    // seam's units still write a line only for an enumeration its types name.
    if let ForgeDocument::Seam(m) = document {
        if m.operations.iter().any(|op| {
            op.result
                .as_ref()
                .and_then(SeamType::record_alias)
                .is_some()
        }) {
            names.extend(
                imports
                    .iter()
                    .filter(|imp| imp.kind == ForgeKind::Enum)
                    .map(|imp| imp.alias.clone()),
            );
        }
    }
    Ok(imports
        .iter()
        .filter(|imp| names.contains(imp.alias.as_str()))
        .map(|imp| imp.alias.clone())
        .collect())
}

/// Every name `document` and its `cycles` read, a union local's set of its
/// tag skipped where `union_tag` names each union's tag ([`Names`]).
fn names_of(
    document: &ForgeDocument,
    cycles: &[Cycle],
    union_tag: Option<UnionTag<'_>>,
) -> Result<BTreeSet<String>, ForgeError> {
    let mut names = Names(BTreeSet::new(), union_tag);
    names.document(document)?;
    for cycle in cycles {
        names.name(&cycle.of);
        for step in &cycle.steps {
            names.opt_expr(step.when.as_deref(), None)?;
        }
    }
    Ok(names.0)
}

/// The names a codec mentions in some build of it, the aliases of the imports
/// it uses among them: every arm of its variant, every body of an identity its
/// chains know, and every body an admission set of its document reads.
pub fn codec_names(m: &CodecModel) -> BTreeSet<String> {
    let mut names = Names(BTreeSet::new(), None);
    names.codec(m, Arms::All);
    names.0
}

/// The names a codec mentions in every build of it: everything but the
/// arms of its variant compiled under a build feature (docs/adr/0072) and the
/// bodies of the identities its chains know only under one (docs/adr/0199,
/// D3).
///
/// An import named only by such arms is used only in a build with one of
/// their features, so a backend that drops those arms from a build without
/// the features drops its use of the import under the same features, and a
/// build with none of them carries no import it does not read.
pub(crate) fn codec_names_in_every_build(m: &CodecModel) -> BTreeSet<String> {
    let mut names = Names(BTreeSet::new(), None);
    names.codec(m, Arms::EveryBuild);
    names.0
}

/// The aliases a codec names only as the codec a known identity's body is
/// read by (`<sce:known body>`, docs/adr/0199, D4, or `<sce:body>` of an
/// admission set, amendment of 2026-12-10): no type of the codec holds such an
/// import, since the body is read by a function the chain's rules or the set
/// name by its path, so a backend renders the codec without it.
pub fn codec_body_only_aliases(m: &CodecModel) -> BTreeSet<String> {
    let all = codec_names(m);
    let mut held = Names(BTreeSet::new(), None);
    held.codec(m, Arms::Held);
    all.difference(&held.0).cloned().collect()
}

/// Which arms of a codec's variant, and which bodies of its chains' known
/// identities, a walk reads.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Arms {
    /// Every arm and every body: what some build of the codec names.
    All,
    /// The arms no build feature gates, and the catch-all, and the bodies of
    /// the known identities no build feature gates: what every build names.
    EveryBuild,
    /// Every arm, and no body but that of an identity a chain keeps in a
    /// field of its own: what a type of the codec holds.
    Held,
}

/// The name of the tag of the union a document imports under an alias, as
/// its enriched import reads it, or `None` for an alias of no union.
pub type UnionTag<'t> = &'t dyn Fn(&str) -> Option<String>;

/// The aliases of `imports` that `document` names only as the tag of a union
/// local it builds (`<sce:var type="union:U"><sce:set name="kind"
/// expr="Kind.circle"/>`): an enum the build judges the tag's literal
/// against, which no generated code spells, since every backend builds the
/// local as a case of the union's own unit, which names its tag's enum
/// itself (`algorithm_types::algorithm_union_case`, docs/adr/0092, section 6.1
/// item 5). The renderer holds such an import, and no include, `use` or
/// import line names it (`ImportContext::unspelled`), which Go refuses and
/// Rust warns of as an unused import. `union_tag` names each union's tag.
pub fn tag_only_aliases(
    document: &ForgeDocument,
    cycles: &[Cycle],
    imports: &[ForgeImport],
    union_tag: UnionTag<'_>,
) -> Result<BTreeSet<String>, ForgeError> {
    let named = named_aliases(document, cycles, imports)?;
    let spelled = names_of(document, cycles, Some(union_tag))?;
    Ok(named
        .into_iter()
        .filter(|alias| !spelled.contains(alias.as_str()))
        .collect())
}

/// Every name the walk met — more than the aliases, which
/// [`named_aliases`] keeps. Where the walk is told each union's tag, a union
/// local's set of its tag reads nothing ([`tag_only_aliases`]).
struct Names<'t>(BTreeSet<String>, Option<UnionTag<'t>>);

impl Names<'_> {
    fn name(&mut self, name: &str) {
        self.0.insert(name.to_string());
    }

    fn opt_name(&mut self, name: Option<&str>) {
        if let Some(name) = name {
            self.name(name);
        }
    }

    /// Each enum, record, union and member of an inductive document a value
    /// type holds, at every depth.
    fn value_type_aliases(&mut self, ty: &crate::forge::value_type::ValueType) {
        for alias in ty
            .enum_aliases()
            .into_iter()
            .chain(ty.record_aliases())
            .chain(ty.union_aliases())
            .chain(ty.member_uses().into_iter().map(|used| used.alias))
        {
            self.name(alias);
        }
    }

    fn ty(&mut self, ty: &SceType) {
        if let SceType::Enum(r) = ty {
            self.name(&r.alias);
        }
    }

    /// An algorithm type names what its scalar, or its list's element, names
    /// — and a record names its event-schema import, which is otherwise used
    /// nowhere a value is read and would be pruned from the generated code.
    fn value_ty(&mut self, ty: &AlgorithmValueType) {
        match ty {
            AlgorithmValueType::Scalar(t) => self.ty(t),
            // A type parameter names no import (docs/adr/0166, D1).
            AlgorithmValueType::Text { .. }
            | AlgorithmValueType::Regexp { .. }
            | AlgorithmValueType::Bytes { .. }
            | AlgorithmValueType::Decimal(_)
            | AlgorithmValueType::JsonObject(_)
            | AlgorithmValueType::Param { .. } => {}
            AlgorithmValueType::Record { alias } => self.name(alias),
            // A union names its union import (docs/adr/0092, section 1.1).
            AlgorithmValueType::Union { alias } => self.name(alias),
            // A member of an inductive document names its inductive import
            // (docs/adr/0164, D1).
            AlgorithmValueType::Inductive { alias, .. } => self.name(alias),
            // A list and an optional value name what their element names
            // (docs/adr/0055), at every depth.
            AlgorithmValueType::List { elem, .. } | AlgorithmValueType::Optional { elem } => {
                self.value_ty(elem)
            }
            // A map names what its key and its value name, a set what its key
            // names (docs/adr/0108, D1), and each the comparison its order
            // names, the document's use of that import (docs/adr/0207, D1).
            AlgorithmValueType::Map {
                key, value, order, ..
            } => {
                self.value_ty(key);
                self.value_ty(value);
                self.opt_name(order.comparison());
            }
            AlgorithmValueType::Set { key, order, .. } => {
                self.value_ty(key);
                self.opt_name(order.comparison());
            }
        }
    }

    /// Every name the expression reads as a value, callees included —
    /// `frame.len` reads `frame`, `crc(x)` reads `crc` and `x`. `spelling`
    /// is the attribute it was read from, which places a refusal of it;
    /// `None` where the model keeps no spelling for that position.
    fn expr(&mut self, raw: &str, spelling: Option<&AttributeSpelling>) -> Result<(), ForgeError> {
        let site = ExpressionSite::new(raw, spelling);
        for name in expr::read_identifiers(raw).map_err(|refusal| site.place(refusal))? {
            self.0.insert(name);
        }
        Ok(())
    }

    fn opt_expr(
        &mut self,
        raw: Option<&str>,
        spelling: Option<&AttributeSpelling>,
    ) -> Result<(), ForgeError> {
        match raw {
            Some(raw) => self.expr(raw, spelling),
            None => Ok(()),
        }
    }

    /// A field names what its type names, and what its expression reads.
    fn field(&mut self, field: &ForgeField) -> Result<(), ForgeError> {
        self.ty(&field.sce_type);
        self.opt_expr(field.expr.as_deref(), field.expr_spelling.as_ref())
    }

    fn fields<'a>(
        &mut self,
        fields: impl IntoIterator<Item = &'a ForgeField>,
    ) -> Result<(), ForgeError> {
        fields.into_iter().try_for_each(|f| self.field(f))
    }

    /// What a codec names: its fields' types and bodies, the codecs its
    /// chains' known identities read their bodies by (docs/adr/0199, D4), its
    /// variant's arms (those `arms` keeps, and the known identities likewise),
    /// and its CBOR or content-line entries.
    fn codec(&mut self, m: &CodecModel, arms: Arms) {
        for field in &m.fields {
            self.ty(&field.sce_type);
            self.opt_name(field.repeat_body_alias.as_deref());
            self.opt_name(field.tlv_chain_body_alias.as_deref());
            self.opt_name(field.embed_body_alias.as_deref());
            if let BitSize::TlvChain {
                admission: Some(admission),
                ..
            } = &field.bit_size
            {
                // A chain that writes the identities it keeps from fields of
                // their own (docs/adr/0180, amendment of 2026-12-18) holds the
                // body of each it keeps in every build in its parts.
                let held = |known: &crate::forge::model::TlvKnown| {
                    admission.tail.is_some() && known.keep.is_some() && known.feature.is_none()
                };
                for known in &admission.known {
                    let read = match arms {
                        Arms::All => true,
                        Arms::EveryBuild => known.feature.is_none(),
                        Arms::Held => held(known),
                    };
                    if read {
                        self.opt_name(known.body.as_deref());
                    }
                }
            }
        }
        // The codec each body an admission set reads by a codec of its own is
        // read by (docs/adr/0199, amendment of 2026-12-10): named in every
        // build, as the set is, and held by no type, as a known identity's
        // body is not.
        if arms != Arms::Held {
            for body in m.admission_sets.iter().flat_map(|set| &set.bodies) {
                self.name(&body.codec);
            }
        }
        if let Some(variant) = &m.variant {
            self.codec_variant(variant, arms);
        }
        // A CBOR codec's entries are its fields (SCE_FORGE.md §4.6.1), each a
        // value of the language (docs/adr/0101, section 1): it names every
        // enum, record and union its type names, at every depth.
        for entry in &m.cbor_entries {
            self.value_type_aliases(&entry.sce_type);
        }
        // A content-line codec's entries likewise (SCE_FORGE.md §4.6.4).
        if let Some(content) = &m.content_line {
            for entry in &content.entries {
                self.ty(entry.present_type());
            }
        }
        // A grammar codec names the type it reads a text into and the type of
        // each of its rules (docs/adr/0163, D2): its plan is held to them where
        // the codec is generated, from the imports that name them.
        if let Some(grammar) = &m.grammar {
            self.value_type_aliases(&grammar.sce_type);
            for rule in &grammar.rules {
                self.value_type_aliases(&rule.sce_type);
            }
        }
    }

    fn codec_variant(&mut self, variant: &CodecVariant, arms: Arms) {
        for arm in variant.arms.iter().chain(&variant.default_arm) {
            if arms == Arms::EveryBuild && arm.feature.is_some() {
                continue;
            }
            self.name(&arm.body_alias);
        }
    }

    fn stmts(&mut self, stmts: &[AlgorithmStmt]) -> Result<(), ForgeError> {
        for stmt in stmts {
            match stmt {
                AlgorithmStmt::Var {
                    sce_type,
                    init,
                    init_spelling,
                    ..
                } => {
                    self.value_ty(sce_type);
                    self.opt_expr(init.as_deref(), init_spelling.as_ref())?;
                }
                // A union local names its union; the record of the case it
                // builds is named by no expression, and is read from the
                // union's cases where the imports are in hand
                // ([`crate::forge::algorithm_union::built_case_records`]).
                AlgorithmStmt::RecordVar { alias, fields, .. } => {
                    self.name(alias);
                    for f in fields {
                        self.expr(&f.expr, f.expr_spelling.as_ref())?;
                    }
                }
                // ... and where the walk is told the union's tag, the set of
                // the tag reads nothing: the case is built as the union's
                // unit names it ([`tag_only_aliases`]).
                AlgorithmStmt::UnionVar { alias, fields, .. } => {
                    self.name(alias);
                    let tag = self.1.and_then(|union_tag| union_tag(alias));
                    for f in fields {
                        if tag.as_deref() == Some(f.name.as_str()) {
                            continue;
                        }
                        self.expr(&f.expr, f.expr_spelling.as_ref())?;
                    }
                }
                AlgorithmStmt::RecordFromCall {
                    alias,
                    init,
                    init_spelling,
                    ..
                }
                | AlgorithmStmt::UnionCopied {
                    alias,
                    init,
                    init_spelling,
                    ..
                } => {
                    self.name(alias);
                    self.expr(init, init_spelling.as_ref())?;
                }
                // A target is an lvalue in expression syntax — `x`,
                // `buf[i]` — so it is read the way an expression is.
                AlgorithmStmt::Assign {
                    target,
                    target_spelling,
                    expr,
                    expr_spelling,
                }
                | AlgorithmStmt::Append {
                    target,
                    target_spelling,
                    expr,
                    expr_spelling,
                } => {
                    self.expr(target, target_spelling.as_ref())?;
                    self.expr(expr, expr_spelling.as_ref())?;
                }
                // A map's statements read their key and value as expressions
                // (docs/adr/0108, D3); the map and the outcome are names.
                AlgorithmStmt::Put {
                    target,
                    key,
                    key_spelling,
                    expr,
                    expr_spelling,
                    outcome,
                    ..
                } => {
                    self.name(target);
                    self.expr(key, key_spelling.as_ref())?;
                    self.opt_expr(expr.as_deref(), expr_spelling.as_ref())?;
                    if let Some(outcome) = outcome {
                        self.name(outcome);
                    }
                }
                AlgorithmStmt::Remove {
                    target,
                    key,
                    key_spelling,
                    outcome,
                    ..
                } => {
                    self.name(target);
                    self.expr(key, key_spelling.as_ref())?;
                    if let Some(outcome) = outcome {
                        self.name(outcome);
                    }
                }
                AlgorithmStmt::Clear { target, .. } => self.name(target),
                AlgorithmStmt::If {
                    cond,
                    cond_spelling,
                    then_body,
                    else_body,
                    else_location: _,
                } => {
                    self.expr(cond, cond_spelling.as_ref())?;
                    self.stmts(then_body)?;
                    if let Some(else_body) = else_body {
                        self.stmts(else_body)?;
                    }
                }
                AlgorithmStmt::While {
                    cond,
                    cond_spelling,
                    body,
                    ..
                } => {
                    self.expr(cond, cond_spelling.as_ref())?;
                    self.stmts(body)?;
                }
                AlgorithmStmt::Foreach { source, body, .. } => {
                    self.name(source);
                    self.stmts(body)?;
                }
                AlgorithmStmt::Return {
                    expr,
                    expr_spelling,
                } => self.opt_expr(expr.as_deref(), expr_spelling.as_ref())?,
                AlgorithmStmt::Call {
                    target,
                    target_spelling,
                    args,
                    ..
                } => {
                    self.expr(target, target_spelling.as_ref())?;
                    for arg in args {
                        self.expr(&arg.expr, arg.spelling.as_ref())?;
                    }
                }
                AlgorithmStmt::Require {
                    cond,
                    cond_spelling,
                } => self.expr(cond, cond_spelling.as_ref())?,
                // docs/adr/0165, amendment of 2026-12-22: what a graph's
                // expressions and a statement's roots name.
                AlgorithmStmt::Graph(_) | AlgorithmStmt::GraphSearch(_) => {
                    for (written, spelling) in crate::forge::algorithm_graph::expressions(stmt) {
                        self.expr(written, spelling)?;
                    }
                }
                // docs/adr/0209, D2: a static statement names what the
                // statements it holds name, and a give what its expression
                // does.
                AlgorithmStmt::Static(held) => {
                    if let crate::forge::model::StaticStmt::Give {
                        expr,
                        expr_spelling,
                    } = held
                    {
                        self.expr(expr, expr_spelling.as_ref())?;
                    }
                    for body in stmt.static_bodies() {
                        self.stmts(body)?;
                    }
                }
            }
        }
        Ok(())
    }

    fn document(&mut self, document: &ForgeDocument) -> Result<(), ForgeError> {
        match document {
            ForgeDocument::Transform(m) => self.fields(m.inputs.iter().chain(&m.outputs)),
            ForgeDocument::Lookup(m) => self.fields([&m.input, &m.output]),
            ForgeDocument::Condition(m) => {
                self.fields(&m.inputs)?;
                self.expr(&m.expr, m.expr_spelling.as_ref())
            }
            ForgeDocument::Validator(m) => {
                self.fields(&m.inputs)?;
                // Range bounds and rate limits are numeric literals; the
                // plausibility rule is the one expression a validator has.
                self.opt_expr(
                    m.rules.plausibility.as_deref(),
                    m.rules.plausibility_spelling.as_ref(),
                )
            }
            ForgeDocument::Procedure(m) => {
                self.fields(m.inputs.iter().chain(&m.internals))?;
                for helper in &m.helpers {
                    helper.args.iter().for_each(|t| self.ty(t));
                    self.ty(&helper.returns);
                }
                for state in &m.states {
                    for transition in &state.transitions {
                        self.opt_expr(
                            transition.cond.as_deref(),
                            transition.cond_spelling.as_ref(),
                        )?;
                        for assign in &transition.assigns {
                            self.expr(&assign.location, assign.location_spelling.as_ref())?;
                            self.expr(&assign.expr, assign.expr_spelling.as_ref())?;
                        }
                    }
                    for send in &state.on_entry_sends {
                        self.opt_expr(send.addr.as_deref(), send.addr_spelling.as_ref())?;
                        self.opt_expr(send.payload.as_deref(), send.payload_spelling.as_ref())?;
                    }
                    for param in &state.done_params {
                        self.expr(&param.expr, param.expr_spelling.as_ref())?;
                    }
                }
                Ok(())
            }
            ForgeDocument::Codec(m) => {
                self.codec(m, Arms::All);
                Ok(())
            }
            ForgeDocument::Filter(m) => self.fields([&m.input, &m.output]),
            ForgeDocument::Interpolation(m) => {
                self.fields(m.inputs.iter().chain(std::iter::once(&m.output)))
            }
            ForgeDocument::Observer(m) => {
                self.fields(&m.inputs)?;
                for monitor in &m.monitors {
                    self.expr(&monitor.enter_expr, monitor.enter_spelling.as_ref())?;
                    self.opt_expr(
                        monitor.leave_expr.as_deref(),
                        monitor.leave_spelling.as_ref(),
                    )?;
                }
                Ok(())
            }
            ForgeDocument::Algorithm(m) => {
                m.signature
                    .params
                    .iter()
                    .for_each(|p| self.value_ty(&p.sce_type));
                if let Some(ret) = &m.signature.return_type {
                    self.value_ty(ret);
                }
                // What the algorithm promises names the enums it compares with
                // (docs/adr/0170, the amendment of order step 2, item 8).
                for clause in &m.signature.ensures {
                    self.expr(&clause.cond, clause.cond_spelling.as_ref())?;
                }
                for c in &m.consts {
                    match &c.sce_type {
                        AlgorithmConstType::Scalar(t) => self.ty(t),
                        AlgorithmConstType::Array { elem, .. } => self.ty(elem),
                        // A decimal names no import.
                        AlgorithmConstType::Decimal { .. } => {}
                    }
                    self.opt_expr(c.init.as_deref(), c.init_spelling.as_ref())?;
                    if let Some(fold) = &c.fold {
                        self.ty(&fold.elem_type);
                        self.stmts(&fold.body)?;
                        self.expr(&fold.yield_expr, fold.yield_spelling.as_ref())?;
                    }
                }
                self.stmts(&m.body)
            }
            ForgeDocument::Link(m) => {
                self.name(&m.framer);
                self.opt_name(m.rx_pool.as_deref());
                self.opt_name(m.tx_pool.as_deref());
                self.opt_name(m.stage_pool.as_deref());
                for inbound in &m.inbound {
                    self.opt_expr(inbound.when.as_deref(), None)?;
                    self.opt_name(inbound.decode.as_deref());
                    for input in &inbound.inputs {
                        self.expr(&input.expr, input.expr_spelling.as_ref())?;
                    }
                }
                for outbound in &m.outbound {
                    self.name(&outbound.encode);
                }
                Ok(())
            }
            // A worker names the link that drives it and the queue that is its
            // inbox (RFC §synth-5-P, Migration): the inbox's type is rendered
            // from that import, so it must survive the pruning of imports the
            // document does not name.
            ForgeDocument::Worker(m) => {
                self.name(&m.link_rx);
                self.name(&m.inbox.queue_ref);
                self.opt_name(m.outbox.as_deref());
                Ok(())
            }
            ForgeDocument::BoundedCollection(m) => {
                self.name(&m.element_type);
                Ok(())
            }
            // A queue names the document its elements are, as a bounded
            // collection does.
            ForgeDocument::Queue(m) => {
                self.name(&m.element_type);
                Ok(())
            }
            // A broadcast log names the document its entries are, as a queue
            // does (ADR 0062).
            ForgeDocument::BroadcastLog(m) => {
                self.name(&m.element_type);
                Ok(())
            }
            // A template's enum holes name the enums it imports
            // (docs/adr/0087, section 3.1).
            ForgeDocument::TextTemplate(m) => {
                for hole in &m.holes {
                    if let crate::forge::model::HoleKind::Enum(reference) = &hole.kind {
                        self.name(&reference.alias);
                    }
                }
                Ok(())
            }
            // A union names the enum its tag is a value of and the record each
            // case holds (docs/adr/0092, section 1.1).
            ForgeDocument::Union(m) => {
                self.name(&m.tag_enum);
                for case in &m.cases {
                    self.opt_name(case.record.as_deref());
                }
                Ok(())
            }
            // A catalog names its message set; the records of its cases are the
            // message set's own imports (docs/adr/0158, D2).
            ForgeDocument::MessageCatalog(m) => {
                self.name(&m.of);
                Ok(())
            }
            // A field's type names each enum and each record it holds, at every
            // depth (docs/adr/0086): a record's import is otherwise used nowhere
            // a value is read.
            ForgeDocument::EventSchema(m) => m.fields.iter().try_for_each(|f| {
                self.value_type_aliases(&f.sce_type);
                self.opt_expr(f.expr.as_deref(), f.expr_spelling.as_ref())
            }),
            // An inductive document's members name what their fields' types
            // name, and a union member its tag's enum and its cases' records
            // (docs/adr/0164, D1); a member's own name is no import's.
            ForgeDocument::Inductive(m) => {
                for member in &m.members {
                    match &member.body {
                        crate::forge::model::MemberBody::Record { fields } => {
                            for field in fields {
                                self.value_type_aliases(&field.sce_type);
                            }
                        }
                        crate::forge::model::MemberBody::Union(union) => {
                            self.name(&union.tag_enum);
                            for case in &union.cases {
                                self.opt_name(case.record.as_deref());
                            }
                        }
                    }
                }
                Ok(())
            }
            // A seam's types name the enums its fields, parameters and results
            // are of, its contracts the enums whose variants they compare with
            // (docs/adr/0170, D1), and its world each seam below it, whose
            // checked caller the world answers (the amendment for the first
            // seam written above another, item 2).
            ForgeDocument::Seam(m) => {
                for ty in m.types() {
                    if let Some(ty) = ty.value() {
                        self.value_type_aliases(ty);
                    }
                }
                for below in &m.below {
                    self.name(&below.alias);
                }
                // Each record a change of the page of an operation that pulls
                // may be (docs/adr/0243, D2), which the page's change holds.
                for pull in m.operations.iter().filter_map(|op| op.pull.as_ref()) {
                    for alias in &pull.page {
                        self.name(alias);
                    }
                }
                let world = &m.world;
                let clauses = world
                    .calls
                    .iter()
                    .flat_map(|call| call.requires.iter().chain(&call.ensures))
                    .chain(
                        m.init
                            .iter()
                            .flat_map(|init| init.requires.iter().chain(&init.ensures)),
                    )
                    .chain(
                        m.operations
                            .iter()
                            .flat_map(|op| op.requires.iter().chain(&op.ensures)),
                    );
                for clause in clauses {
                    self.expr(&clause.cond, clause.cond_spelling.as_ref())?;
                }
                Ok(())
            }
            // The documents of the test profile name each other by alias
            // (docs/SCE_TEST_PROFILE.md §11): a template the record, union or
            // enums its type and its parameters' types hold and every template
            // it references; a port type the schema or codec of each message; a
            // configuration its components and port types; a test case its
            // configuration; a suite its feature model, the enums of its module
            // parameters, its test cases and the codecs it binds (docs/adr/0102,
            // section 1.3).
            ForgeDocument::TestTemplate(m) => {
                let types = std::iter::once(&m.template_type)
                    .chain(m.parameters.iter().map(|p| &p.parameter_type));
                for ty in types {
                    self.value_type_aliases(ty);
                }
                let mut pending = vec![&m.matcher];
                while let Some(matcher) = pending.pop() {
                    if let crate::forge::model::TestMatcherForm::TemplateRef { template, .. } =
                        &matcher.form
                    {
                        self.name(template);
                    }
                    pending.extend(matcher.children());
                }
                Ok(())
            }
            ForgeDocument::TestPortType(m) => {
                for message in &m.messages {
                    self.name(&message.schema);
                }
                for parameter in &m.map_parameters {
                    self.value_type_aliases(&parameter.parameter_type);
                }
                Ok(())
            }
            ForgeDocument::TestConfiguration(m) => {
                self.name(&m.mtc);
                for ptc in &m.ptcs {
                    self.name(&ptc.component);
                }
                for port in &m.system_ports {
                    self.name(&port.port_type);
                }
                Ok(())
            }
            ForgeDocument::TestCase(m) => {
                self.name(&m.configuration);
                Ok(())
            }
            ForgeDocument::TestSuite(m) => {
                self.opt_name(m.features.as_deref());
                for parameter in &m.module_parameters {
                    self.value_type_aliases(&parameter.parameter_type);
                }
                for execute in &m.executes {
                    self.name(&execute.test_case);
                }
                for binding in &m.codec_bindings {
                    self.name(&binding.codec_type);
                }
                Ok(())
            }
            // A view names the records of its tables, of its result and of its
            // nests, the views it reads by a table and by a relation, and what
            // its expressions read (docs/adr/0151, D1).
            ForgeDocument::View(m) => {
                use crate::forge::model::{
                    ViewBody, ViewGroupOutput, ViewShape, ViewStep, ViewTableSource, ViewVisibility,
                };
                for param in &m.params {
                    self.value_type_aliases(&param.ty);
                    if let Some(visible) = &param.visible {
                        self.name(&visible.relations);
                    }
                }
                for table in &m.tables {
                    match &table.source {
                        ViewTableSource::Type(ty) => self.value_type_aliases(ty),
                        ViewTableSource::View(alias) => self.name(alias),
                    }
                    if let Some(ViewVisibility::Relation {
                        relations,
                        object,
                        at,
                        ..
                    }) = &table.visibility
                    {
                        self.name(relations);
                        self.expr(object, None)?;
                        self.opt_expr(at.as_deref(), None)?;
                    }
                }
                let ViewBody::Query(query) = &m.body else {
                    return Ok(());
                };
                self.name(&query.result.record);
                for step in &query.steps {
                    match step {
                        ViewStep::Join(join) => self.expr(&join.on, None)?,
                        ViewStep::Where(filter) => self.expr(&filter.cond, None)?,
                    }
                }
                match &query.shape {
                    ViewShape::Group(group) => {
                        for by in &group.by {
                            self.expr(by, None)?;
                        }
                        for output in &group.outputs {
                            match output {
                                ViewGroupOutput::Field(field)
                                | ViewGroupOutput::Sum(field)
                                | ViewGroupOutput::Min(field)
                                | ViewGroupOutput::Max(field) => self.expr(&field.expr, None)?,
                                ViewGroupOutput::Count { .. } => {}
                                ViewGroupOutput::Nest(nest) => {
                                    self.name(&nest.row);
                                    for field in &nest.fields {
                                        self.expr(&field.expr, None)?;
                                    }
                                    for key in &nest.order {
                                        self.expr(&key.expr, None)?;
                                    }
                                }
                            }
                        }
                    }
                    ViewShape::Select(select) => {
                        for field in &select.fields {
                            self.expr(&field.expr, None)?;
                        }
                    }
                }
                for key in &query.order {
                    self.expr(&key.expr, None)?;
                }
                Ok(())
            }
            // A timer names events, a buffer pool sizes storage, an enum
            // lists values and a feature model lists features: none of them
            // reads another document. The documents of a formal judgement name
            // the machine and the observers they are of by file, and no import.
            // A tensor graph's constants are its own or files held to their
            // digests (docs/adr/0177, D5).
            ForgeDocument::Timer(_)
            | ForgeDocument::BufferPool(_)
            | ForgeDocument::Enum(_)
            | ForgeDocument::FeatureModel(_)
            | ForgeDocument::Properties(_)
            | ForgeDocument::Exploration(_)
            | ForgeDocument::TensorGraph(_) => Ok(()),
            // The statechart pipeline owns a statechart's imports; forge
            // rendering never receives one (see `classify_document`).
            ForgeDocument::Statechart(_) => unreachable!(
                "ForgeDocument::Statechart never reaches forge rendering — \
                 the SCXML pipeline owns a statechart's imports"
            ),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::ParsedForge;

    fn parse(src: &str) -> ParsedForge {
        crate::forge::parser::parse_forge_with_imports(
            src,
            crate::document_source::DocumentLabel::symmetric("t.scxml"),
        )
        .expect("parses")
        .expect("is a forge document")
    }

    fn named(src: &str) -> Vec<String> {
        let parsed = parse(src);
        named_aliases(&parsed.document, &parsed.cycles, &parsed.imports)
            .expect("every expression reads")
            .into_iter()
            .collect()
    }

    const HEAD: &str = r#"<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext" version="1.0""#;

    /// The measured defect: an import nothing reads is not one the
    /// document depends on, so no backend may be handed it.
    #[test]
    fn an_import_nothing_reads_is_not_named() {
        let names = named(&format!(
            r#"{HEAD} sce:kind="transform" name="t">
                 <sce:import src="e.scxml" kind="enum" as="session"/>
                 <datamodel>
                   <data id="x" sce:type="float64" sce:direction="in"/>
                   <data id="y" sce:type="float64" sce:direction="out" expr="x * 2"/>
                 </datamodel></scxml>"#
        ));
        assert!(names.is_empty(), "{names:?}");
    }

    #[test]
    fn an_enum_type_names_its_import() {
        let names = named(&format!(
            r#"{HEAD} sce:kind="transform" name="t">
                 <sce:import src="e.scxml" kind="enum" as="session"/>
                 <datamodel>
                   <data id="x" sce:type="enum:session" sce:direction="in"/>
                   <data id="y" sce:type="bool" sce:direction="out" expr="true"/>
                 </datamodel></scxml>"#
        ));
        assert_eq!(names, ["session"]);
    }

    /// A call names its callee and a member read names its object — the
    /// two ways an expression reaches a stateless and a stateful import.
    #[test]
    fn an_expression_names_the_imports_it_calls_and_reads() {
        let names = named(&format!(
            r#"{HEAD} sce:kind="validator">
                 <sce:import src="c.scxml" kind="condition" as="tempWarn"/>
                 <sce:import src="f.scxml" kind="codec" as="frame"/>
                 <sce:import src="u.scxml" kind="lookup" as="unused"/>
                 <datamodel>
                   <data id="t" sce:type="float64" sce:direction="in"/>
                   <data id="ok" sce:type="bool" sce:direction="out"
                         sce:plausibility="!tempWarn(t) &amp;&amp; frame.msgId === 1"/>
                 </datamodel></scxml>"#
        ));
        assert_eq!(names, ["frame", "tempWarn"]);
    }

    #[test]
    fn a_codec_names_the_body_it_embeds() {
        let names = named(&format!(
            r#"{HEAD} sce:kind="codec" name="c">
                 <sce:import src="l.scxml" kind="codec" as="locator"/>
                 <sce:import src="n.scxml" kind="codec" as="neverEmbedded"/>
                 <datamodel>
                   <sce:field id="tag" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                   <sce:embed id="loc" type="locator" sce:byte="1"/>
                 </datamodel></scxml>"#
        ));
        assert_eq!(names, ["locator"]);
    }

    /// docs/adr/0092, section 6.1 item 5: a union local is built as a case of
    /// its union's unit, so the enum the document names only as the local's
    /// tag is held by the renderer and spelled by no generated line; one the
    /// body names anywhere else is spelled there.
    #[test]
    fn an_enum_named_only_as_a_union_locals_tag_is_spelled_by_no_line() {
        let document = |extra: &str| {
            format!(
                r#"{HEAD} sce:kind="algorithm" name="a">
                 <sce:import kind="enum" src="k.scxml" as="Kind"/>
                 <sce:import kind="union" src="u.scxml" as="Shape"/>
                 <sce:signature>
                   <sce:return type="union:Shape"/>
                 </sce:signature>
                 <sce:body>{extra}
                   <sce:var name="s" type="union:Shape">
                     <sce:set name="kind" expr="Kind.empty"/>
                   </sce:var>
                   <sce:return expr="s"/>
                 </sce:body></scxml>"#
            )
        };
        let tag = |alias: &str| (alias == "Shape").then(|| "kind".to_string());
        let tag_only = |src: &str| {
            let parsed = parse(src);
            tag_only_aliases(&parsed.document, &parsed.cycles, &parsed.imports, &tag)
                .expect("every expression reads")
                .into_iter()
                .collect::<Vec<_>>()
        };
        // The tag's literal names the enum, which the renderer judges it
        // against, and no line spells it.
        let only_tag = document("");
        assert_eq!(named(&only_tag), ["Kind", "Shape"]);
        assert_eq!(tag_only(&only_tag), ["Kind"]);
        // An enum the body names anywhere else is spelled there.
        let also_read = document(
            r#"
                   <sce:var name="k" type="enum:Kind" init="Kind.empty"/>"#,
        );
        assert!(tag_only(&also_read).is_empty());
    }

    /// docs/adr/0199, D4: a codec names the codec a known identity's body is
    /// read by, and an import it names only so is held by none of its types;
    /// so is the codec an admission set reads a body by (amendment of
    /// 2026-12-10).
    #[test]
    fn a_codec_names_the_body_a_known_identity_reads_and_holds_none_of_it() {
        let parsed = parse(&format!(
            r#"{HEAD} sce:kind="codec" name="c" sce:default-endian="big">
                 <sce:import src="e.scxml" kind="codec" as="entry"/>
                 <sce:import src="b.scxml" kind="codec" as="stamp"/>
                 <sce:import src="a.scxml" kind="codec" as="audit"/>
                 <sce:admission-set name="audit">
                   <sce:body chain="exts" id="0x1" codec="audit"/>
                 </sce:admission-set>
                 <datamodel>
                   <sce:field id="kind" sce:type="uint8" sce:byte="0" sce:bit-size="8"/>
                   <sce:tlv-chain id="exts" type="entry" sce:byte="1"
                                  terminate-on="entry-flag" entry-flag-name="Z"
                                  entry-id="header" entry-id-except="header.Z"
                                  unknown-mandatory="refuse" mandatory-flag="header.M">
                     <sce:known id="0x1" mandatory="false" body="stamp"/>
                   </sce:tlv-chain>
                 </datamodel></scxml>"#
        ));
        let named: Vec<String> = named_aliases(&parsed.document, &parsed.cycles, &parsed.imports)
            .expect("every expression reads")
            .into_iter()
            .collect();
        assert_eq!(named, ["audit", "entry", "stamp"]);
        let ForgeDocument::Codec(m) = &parsed.document else {
            panic!("the document is a codec");
        };
        assert_eq!(
            codec_body_only_aliases(m).into_iter().collect::<Vec<_>>(),
            ["audit", "stamp"]
        );
        // Named in every build, as the set that names it is.
        assert!(codec_names_in_every_build(m).contains("audit"));
    }

    #[test]
    fn an_algorithm_names_the_collection_it_walks() {
        let names = named(&format!(
            r#"{HEAD} sce:kind="algorithm" name="a">
                 <sce:import kind="bounded-collection" src="s.scxml" as="subs"/>
                 <sce:signature>
                   <sce:param name="target" type="uint32"/>
                   <sce:return type="uint16"/>
                 </sce:signature>
                 <sce:body>
                   <sce:foreach item="entry" in="subs">
                     <sce:return expr="0"/>
                   </sce:foreach>
                   <sce:return expr="0xFFFF"/>
                 </sce:body></scxml>"#
        ));
        assert_eq!(names, ["subs"]);
    }

    /// A bytes buffer carries no initializer, and its absence is not an
    /// expression to read — measured on `algorithm_cobs_encode`, which the
    /// first version of this walk refused on every backend.
    #[test]
    fn a_bytes_buffer_has_no_initializer_to_read() {
        let names = named(&format!(
            r#"{HEAD} sce:kind="algorithm" name="a">
                 <sce:signature>
                   <sce:param name="data" type="bytes[256]"/>
                   <sce:return type="bytes" returns-max-size="4"/>
                 </sce:signature>
                 <sce:body>
                   <sce:var name="out" type="bytes" capacity="4"/>
                   <sce:return expr="out"/>
                 </sce:body></scxml>"#
        ));
        assert!(names.is_empty(), "{names:?}");
    }
}

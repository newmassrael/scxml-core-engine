// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The completeness condition of docs/adr/0170, D5, read of a Rust body (the
//! amendment of order step 3, item 8).
//!
//! A harness proves a body of what it reaches; the condition is what makes
//! "what it reaches" every run the body can make, so that the bounded proof
//! is a proof of the body. The rule reads the body's module as the pinned
//! toolchain expands it (`-Zunpretty=expanded`), so a macro is judged by what
//! it writes, and refuses, clause by clause:
//!
//! 1. a field of a type other than D2's as written, a `static` named or
//!    declared, and `unsafe` anywhere in the operations;
//! 2. a loop but a `for` over a range of constant ends, and a cycle of calls
//!    among the operations;
//! 3. a decision (`if`, `match`, `if let`, `let else`, `?`, the left side
//!    of `&&` and `||`) on anything but the results of world calls, literals
//!    and constants, read through `let` bindings and patterns; a branch whose
//!    every other arm panics is no decision;
//! 4. a call but a world call, an operation, a constructor, `new` and
//!    `from_slice` of the seam's byte strings, `new` and `from_text` of its
//!    texts, `core::mem::{replace, swap, take}`, a panic of the core library
//!    and the methods of a closed list;
//!    a closure; a macro left after expansion but `format_args!` in a
//!    panic's message;
//! 5. `unsafe impl Sync` or `Send` for the type.
//!
//! D3's restriction is read in the body's file as written, since the
//! expansion drops what `cfg(kani)` keeps: no item but the abstraction's
//! impl is under `cfg(kani)`, and `kani::assume` is nowhere.
//!
//! What it admits it answers with what the harness writes the body with: its
//! fields and the largest constant bound of its loops.

use std::collections::{BTreeMap, BTreeSet};
use std::str::FromStr;

use proc_macro2::{TokenStream, TokenTree};
use quote::ToTokens;
use syn::visit::Visit;
use syn::{Expr, Fields, FnArg, ImplItem, Item, Pat, Stmt, Type};

use crate::forge::generator::{BodyFields, SeamBelowNames, SeamRustNames};

/// The version of this rule and of the reader of its text, a part of the key
/// a discharge is kept under (the amendment of order step 3, item 10): what
/// the rule admits changes with it.
pub const RULE_VERSION: u32 = 4;

/// The methods clause 4 admits: each copies, measures, compares or moves a
/// value, allocates nothing, and fails only by a panic.
pub const METHODS: &[&str] = &[
    "clone",
    "clone_from",
    "as_slice",
    "len",
    "is_empty",
    "copy_from_slice",
    "unwrap",
    "expect",
    "is_some",
    "is_none",
    "is_ok",
    "is_err",
    "take",
    "replace",
    "eq",
    "ne",
];

/// The constructors clause 4 admits, called by name.
const CONSTRUCTORS: &[&str] = &["Ok", "Err", "Some", "Self"];

/// The functions of `core::mem` clause 4 admits.
pub(super) const MEM: &[&str] = &["replace", "swap", "take"];

/// The fixed-width integers and the truth value, D2's scalar types.
const SCALARS: &[&str] = &["bool", "u8", "u16", "u32", "u64", "i8", "i16", "i32", "i64"];

/// The storage a seam's unit holds a list of a count in: in place.
const INLINE: &str = "Inline";

/// The body the rule reads.
#[derive(Debug, Clone, Copy)]
pub struct Body<'b> {
    /// What a refusal names the body's file by.
    pub file: &'b str,
    /// The path of the body's module from the crate's root; empty for the root.
    pub module: &'b [String],
    /// The implementing type as the manifest writes it (`CopyingLinkTx`,
    /// `Generic<W>`).
    pub type_spelling: &'b str,
}

impl Body<'_> {
    /// The name the type is declared by: its spelling's last segment, its
    /// arguments left off.
    pub(super) fn ident(&self) -> &str {
        let head = self
            .type_spelling
            .split('<')
            .next()
            .unwrap_or(self.type_spelling);
        head.rsplit("::").next().unwrap_or(head).trim()
    }
}

/// What the rule reads of a body it admits: what its harness is written with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admitted {
    /// The type's fields.
    pub fields: BodyFields,
    /// The largest constant bound of a loop of the operations; 0 for none.
    pub loop_bound: u64,
}

/// Judge the body `body` of the seam whose Rust unit `names` spells, read
/// in `expanded`, the crate as the toolchain expands it, and in `source`,
/// its file as written. Every refusal is one line, `<file>: <type>: <clause>:
/// <what>`; a body is admitted when there is none.
pub fn judge(
    expanded: &str,
    source: &str,
    body: &Body<'_>,
    names: &SeamRustNames,
) -> Result<Admitted, Vec<String>> {
    let mut refusals = Refusals {
        body: *body,
        lines: Vec::new(),
    };
    restriction(source, names, &mut refusals);
    let admitted = match syn::parse_file(expanded) {
        Err(e) => {
            refusals.refuse(
                "the rule",
                format!("the expanded crate is no text the rule reads: {e}"),
            );
            None
        }
        Ok(file) => read(&file, body, names, &mut refusals),
    };
    match admitted {
        Some(admitted) if refusals.lines.is_empty() => Ok(admitted),
        _ => Err(refusals.lines),
    }
}

/// The refusals of one body, each placed at its file and type.
struct Refusals<'b> {
    body: Body<'b>,
    lines: Vec<String>,
}

impl Refusals<'_> {
    fn refuse(&mut self, clause: &str, what: String) {
        self.lines.push(format!(
            "{}: {}: {clause}: {what}",
            self.body.file, self.body.type_spelling
        ));
    }
}

/// D3's restriction, read in the file as written.
fn restriction(source: &str, names: &SeamRustNames, refusals: &mut Refusals<'_>) {
    match syn::parse_file(source) {
        Err(e) => refusals.refuse(
            "the rule",
            format!("the body's file is no text the rule reads: {e}"),
        ),
        Ok(file) => {
            let mut kani = KaniItems {
                abstraction: &names.abstraction_trait,
                held: Vec::new(),
            };
            kani.visit_file(&file);
            for item in kani.held {
                refusals.refuse(
                    "D3",
                    format!(
                        "{item} is under `cfg(kani)`, which no item but `impl {}` may be",
                        names.abstraction_trait
                    ),
                );
            }
        }
    }
    if let Ok(tokens) = TokenStream::from_str(source) {
        if names_kani_assume(tokens) {
            refusals.refuse(
                "D3",
                "`kani::assume` is in the file: a body assumes nothing its harness does not"
                    .to_string(),
            );
        }
    }
}

/// The items of a file under `cfg(kani)` but the abstraction's impl.
struct KaniItems<'n> {
    abstraction: &'n str,
    held: Vec<String>,
}

impl<'ast> Visit<'ast> for KaniItems<'_> {
    fn visit_item(&mut self, item: &'ast Item) {
        let attrs: &[syn::Attribute] = match item {
            Item::Const(i) => &i.attrs,
            Item::Enum(i) => &i.attrs,
            Item::ExternCrate(i) => &i.attrs,
            Item::Fn(i) => &i.attrs,
            Item::ForeignMod(i) => &i.attrs,
            Item::Impl(i) => &i.attrs,
            Item::Macro(i) => &i.attrs,
            Item::Mod(i) => &i.attrs,
            Item::Static(i) => &i.attrs,
            Item::Struct(i) => &i.attrs,
            Item::Trait(i) => &i.attrs,
            Item::TraitAlias(i) => &i.attrs,
            Item::Type(i) => &i.attrs,
            Item::Union(i) => &i.attrs,
            Item::Use(i) => &i.attrs,
            _ => &[],
        };
        if attrs.iter().any(under_kani) {
            let abstraction = matches!(item, Item::Impl(i)
                if i.trait_.as_ref().and_then(|(_, path, _)| path.segments.last())
                    .is_some_and(|s| s.ident == self.abstraction));
            if !abstraction {
                self.held
                    .push(format!("`{}`", short(&item.to_token_stream().to_string())));
            }
        }
        syn::visit::visit_item(self, item);
    }

    fn visit_impl_item(&mut self, item: &'ast ImplItem) {
        let attrs: &[syn::Attribute] = match item {
            ImplItem::Const(i) => &i.attrs,
            ImplItem::Fn(i) => &i.attrs,
            ImplItem::Type(i) => &i.attrs,
            ImplItem::Macro(i) => &i.attrs,
            _ => &[],
        };
        if attrs.iter().any(under_kani) {
            self.held
                .push(format!("`{}`", short(&item.to_token_stream().to_string())));
        }
        syn::visit::visit_impl_item(self, item);
    }
}

/// Whether `attr` is a `cfg` that names `kani`.
fn under_kani(attr: &syn::Attribute) -> bool {
    if !attr.path().is_ident("cfg") {
        return false;
    }
    match &attr.meta {
        syn::Meta::List(list) => names_ident(list.tokens.clone(), "kani"),
        _ => false,
    }
}

/// Whether `tokens` hold the identifier `ident`, at any depth.
pub(super) fn names_ident(tokens: TokenStream, ident: &str) -> bool {
    tokens.into_iter().any(|tree| match tree {
        TokenTree::Ident(i) => i == ident,
        TokenTree::Group(g) => names_ident(g.stream(), ident),
        _ => false,
    })
}

/// Whether `tokens` hold the path `kani::assume`, at any depth, in a macro's
/// arguments too.
fn names_kani_assume(tokens: TokenStream) -> bool {
    let trees: Vec<TokenTree> = tokens.into_iter().collect();
    for (i, tree) in trees.iter().enumerate() {
        if let TokenTree::Group(g) = tree {
            if names_kani_assume(g.stream()) {
                return true;
            }
        }
        if let [TokenTree::Ident(a), TokenTree::Punct(p), TokenTree::Punct(q), TokenTree::Ident(b)] =
            &trees[i..trees.len().min(i + 4)]
        {
            if a == "kani" && p.as_char() == ':' && q.as_char() == ':' && b == "assume" {
                return true;
            }
        }
    }
    false
}

/// The first words of a construct, as a refusal quotes it.
fn short(text: &str) -> String {
    let words: Vec<&str> = text.split_whitespace().collect();
    if words.len() > 12 {
        format!("{} ..", words[..12].join(" "))
    } else {
        words.join(" ")
    }
}

/// What the whole crate tells the rule: its statics, its constants written as
/// integer literals, and whether the type is `unsafe impl`'s `Sync` or
/// `Send`.
struct CrateFacts {
    statics: BTreeSet<String>,
    consts: BTreeMap<String, Option<i128>>,
    shared: Vec<String>,
}

struct FactReader<'b> {
    ident: &'b str,
    facts: CrateFacts,
}

impl<'ast> Visit<'ast> for FactReader<'_> {
    fn visit_item_static(&mut self, item: &'ast syn::ItemStatic) {
        self.facts.statics.insert(item.ident.to_string());
        syn::visit::visit_item_static(self, item);
    }

    fn visit_item_const(&mut self, item: &'ast syn::ItemConst) {
        let value = literal_int(&item.expr);
        // A name two constants of other values take is no constant the rule
        // can read.
        let entry = self
            .facts
            .consts
            .entry(item.ident.to_string())
            .or_insert(value);
        if *entry != value {
            *entry = None;
        }
        syn::visit::visit_item_const(self, item);
    }

    fn visit_item_impl(&mut self, item: &'ast syn::ItemImpl) {
        if item.unsafety.is_some() {
            let marker = item
                .trait_
                .as_ref()
                .and_then(|(_, path, _)| path.segments.last())
                .map(|s| s.ident.to_string());
            if let Some(marker @ ("Sync" | "Send")) = marker.as_deref() {
                if type_ident(&item.self_ty).as_deref() == Some(self.ident) {
                    self.facts.shared.push(marker.to_string());
                }
            }
        }
        syn::visit::visit_item_impl(self, item);
    }
}

/// The integer a literal expression writes.
fn literal_int(expr: &Expr) -> Option<i128> {
    match expr {
        Expr::Lit(syn::ExprLit {
            lit: syn::Lit::Int(int),
            ..
        }) => int.base10_parse().ok(),
        Expr::Paren(p) => literal_int(&p.expr),
        Expr::Group(g) => literal_int(&g.expr),
        _ => None,
    }
}

/// The last segment of a path type.
pub(super) fn type_ident(ty: &Type) -> Option<String> {
    match ty {
        Type::Path(p) => p.path.segments.last().map(|s| s.ident.to_string()),
        Type::Paren(p) => type_ident(&p.elem),
        Type::Group(g) => type_ident(&g.elem),
        _ => None,
    }
}

/// Read the body's module in the expanded crate `file`.
fn read(
    file: &syn::File,
    body: &Body<'_>,
    names: &SeamRustNames,
    refusals: &mut Refusals<'_>,
) -> Option<Admitted> {
    let ident = body.ident();
    let mut facts = FactReader {
        ident,
        facts: CrateFacts {
            statics: BTreeSet::new(),
            consts: BTreeMap::new(),
            shared: Vec::new(),
        },
    };
    facts.visit_file(file);
    let facts = facts.facts;
    for marker in &facts.shared {
        refusals.refuse(
            "clause 5",
            format!(
                "`unsafe impl {marker} for {ident}`: the type's fields leave nothing to share \
                 that the compiler does not judge"
            ),
        );
    }

    let mut items: &[Item] = &file.items;
    for segment in body.module {
        let inner = items.iter().find_map(|item| match item {
            Item::Mod(m) if m.ident == segment.as_str() => m.content.as_ref(),
            _ => None,
        });
        match inner {
            Some((_, inner)) => items = inner,
            None => {
                refusals.refuse(
                    "the rule",
                    format!(
                        "the expanded crate holds no module `{}`",
                        body.module.join("::")
                    ),
                );
                return None;
            }
        }
    }

    let Some(declared) = items.iter().find_map(|item| match item {
        Item::Struct(s) if s.ident == ident => Some(s),
        _ => None,
    }) else {
        refusals.refuse(
            "the rule",
            format!("the body's module declares no struct `{ident}`"),
        );
        return None;
    };
    let params: BTreeSet<String> = declared
        .generics
        .type_params()
        .map(|p| p.ident.to_string())
        .collect();
    let fields = match &declared.fields {
        Fields::Named(named) => BodyFields::Named(
            named
                .named
                .iter()
                .filter_map(|f| f.ident.as_ref().map(ToString::to_string))
                .collect(),
        ),
        Fields::Unnamed(unnamed) => BodyFields::Tuple(unnamed.unnamed.len()),
        Fields::Unit => BodyFields::Unit,
    };
    for (i, field) in declared.fields.iter().enumerate() {
        if !field_type(&field.ty, &params, names) {
            let name = field
                .ident
                .as_ref()
                .map_or_else(|| i.to_string(), ToString::to_string);
            refusals.refuse(
                "clause 1",
                format!(
                    "the field `{name}` is of `{}`, which is none of D2's types",
                    field.ty.to_token_stream()
                ),
            );
        }
    }

    let Some(operations) = items.iter().find_map(|item| match item {
        Item::Impl(i)
            if i.trait_
                .as_ref()
                .and_then(|(_, path, _)| path.segments.last())
                .is_some_and(|s| s.ident == names.operations_trait.as_str())
                && type_ident(&i.self_ty).as_deref() == Some(ident) =>
        {
            Some(i)
        }
        _ => None,
    }) else {
        refusals.refuse(
            "the rule",
            format!(
                "the body's module holds no `impl {}<W> for {ident}`",
                names.operations_trait
            ),
        );
        return None;
    };
    if operations.unsafety.is_some() {
        refusals.refuse(
            "clause 1",
            format!("`unsafe impl {}`", names.operations_trait),
        );
    }
    let world_types: BTreeSet<String> = operations
        .generics
        .type_params()
        .map(|p| p.ident.to_string())
        .collect();

    let mut loop_bound = 0u64;
    let mut calls: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for item in &operations.items {
        let ImplItem::Fn(method) = item else {
            continue;
        };
        let operation = method.sig.ident.to_string();
        if method.sig.unsafety.is_some() {
            refusals.refuse(
                "clause 1",
                format!("the operation `{operation}` is an `unsafe fn`"),
            );
        }
        let world = world_parameter(&method.sig);
        let mut definitions = Definitions::default();
        for input in &method.sig.inputs {
            match input {
                FnArg::Receiver(_) => definitions.parameter("self"),
                FnArg::Typed(typed) => {
                    for name in pattern_idents(&typed.pat) {
                        definitions.parameter(&name);
                    }
                }
            }
        }
        definitions.visit_block(&method.block);
        let mut reader = MethodReader {
            operation: &operation,
            world: world.as_deref(),
            world_types: &world_types,
            names,
            facts: &facts,
            definitions: &definitions,
            derived: BTreeSet::new(),
            in_panic: 0,
            loop_bound: 0,
            calls: BTreeSet::new(),
            refusals: Vec::new(),
        };
        reader.derived = reader.derive();
        reader.visit_block(&method.block);
        loop_bound = loop_bound.max(reader.loop_bound);
        let found = std::mem::take(&mut reader.refusals);
        calls.insert(operation.clone(), reader.calls);
        for (clause, what) in found {
            refusals.refuse(clause, what);
        }
    }
    for cycle in cycles(&calls) {
        refusals.refuse(
            "clause 2",
            format!(
                "the operations call one another in a cycle, {}, which no constant bounds",
                cycle
                    .iter()
                    .map(|op| format!("`{op}`"))
                    .collect::<Vec<_>>()
                    .join(" -> ")
            ),
        );
    }
    Some(Admitted { fields, loop_bound })
}

/// Whether `ty` is one of D2's types as written (clause 1): a scalar, an
/// enumeration of the seam, a byte string of it, a handle `W::<Handle>` or
/// `<W as ..>::<Handle>`, an `Option` of a handle, a fixed array of these,
/// or the `PhantomData` of the world a body generic over it holds it by; and
/// the two the amendment for a value that may be absent gives a seam, an
/// `Option` and a `BoundedList` held in place (`Inline`), each of a scalar,
/// an enumeration, a byte string or a text of the seam.
fn field_type(ty: &Type, params: &BTreeSet<String>, names: &SeamRustNames) -> bool {
    match ty {
        Type::Paren(p) => field_type(&p.elem, params, names),
        Type::Group(g) => field_type(&g.elem, params, names),
        Type::Array(a) => field_type(&a.elem, params, names),
        Type::Path(p) => {
            if let Some(qself) = &p.qself {
                return type_ident(&qself.ty).is_some_and(|t| params.contains(&t))
                    && last_ident(&p.path).is_some_and(|h| names.handles.contains(&h));
            }
            if is_handle(ty, params, names) {
                return true;
            }
            let Some(last) = p.path.segments.last() else {
                return false;
            };
            let name = last.ident.to_string();
            match &last.arguments {
                syn::PathArguments::None => {
                    (p.path.segments.len() == 1 && SCALARS.contains(&name.as_str()))
                        || names.byte_strings.contains(&name)
                        || names.texts.contains(&name)
                        || names.enumerations.contains(&name)
                }
                syn::PathArguments::AngleBracketed(args) => {
                    let types: Vec<&Type> = args
                        .args
                        .iter()
                        .filter_map(|a| match a {
                            syn::GenericArgument::Type(t) => Some(t),
                            _ => None,
                        })
                        .collect();
                    match (name.as_str(), types.as_slice()) {
                        ("Option", [inner]) => {
                            is_handle(inner, params, names) || is_element(inner, names)
                        }
                        ("BoundedList", [element, storage]) => {
                            is_element(element, names)
                                && type_ident(storage).as_deref() == Some(INLINE)
                        }
                        ("PhantomData", [inner]) => {
                            type_ident(inner).is_some_and(|t| params.contains(&t))
                        }
                        _ => false,
                    }
                }
                syn::PathArguments::Parenthesized(_) => false,
            }
        }
        _ => false,
    }
}

/// The name of a path type that takes no argument and is of no other type,
/// with whether it is one name alone; `None` for every other type.
fn plain_name(ty: &Type) -> Option<(String, bool)> {
    let Type::Path(p) = ty else {
        return None;
    };
    let last = p.path.segments.last()?;
    (p.qself.is_none() && matches!(last.arguments, syn::PathArguments::None))
        .then(|| (last.ident.to_string(), p.path.segments.len() == 1))
}

/// Whether `ty` is a scalar of D2 as written: `bool`, a fixed-width integer,
/// or an enumeration of the seam.
fn is_scalar(ty: &Type, names: &SeamRustNames) -> bool {
    plain_name(ty).is_some_and(|(name, alone)| {
        (alone && SCALARS.contains(&name.as_str())) || names.enumerations.contains(&name)
    })
}

/// Whether `ty` is what a list of a count and a value that may be absent
/// hold: a scalar of D2, or a byte string or a text of the seam, by the alias
/// the seam's unit declares.
fn is_element(ty: &Type, names: &SeamRustNames) -> bool {
    is_scalar(ty, names)
        || plain_name(ty).is_some_and(|(name, _)| {
            names.byte_strings.contains(&name) || names.texts.contains(&name)
        })
}

/// Whether `ty` is a handle: `W::<Handle>` of a parameter `W`, or
/// `<W as ..>::<Handle>`.
fn is_handle(ty: &Type, params: &BTreeSet<String>, names: &SeamRustNames) -> bool {
    let Type::Path(p) = ty else {
        return false;
    };
    if let Some(qself) = &p.qself {
        return type_ident(&qself.ty).is_some_and(|t| params.contains(&t))
            && last_ident(&p.path).is_some_and(|h| names.handles.contains(&h));
    }
    let segments: Vec<String> = p
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    matches!(segments.as_slice(), [world, handle]
        if params.contains(world) && names.handles.contains(handle))
}

/// The last identifier of a path.
fn last_ident(path: &syn::Path) -> Option<String> {
    path.segments.last().map(|s| s.ident.to_string())
}

/// The name of the world parameter of an operation: the first after the
/// receiver, or the first of `init`, which has none.
pub(super) fn world_parameter(sig: &syn::Signature) -> Option<String> {
    let typed = sig.inputs.iter().find_map(|input| match input {
        FnArg::Typed(typed) => Some(typed),
        FnArg::Receiver(_) => None,
    })?;
    match &*typed.pat {
        Pat::Ident(ident) => Some(ident.ident.to_string()),
        _ => None,
    }
}

/// The identifiers a pattern binds.
fn pattern_idents(pat: &Pat) -> Vec<String> {
    struct Idents(Vec<String>);
    impl<'ast> Visit<'ast> for Idents {
        fn visit_pat_ident(&mut self, ident: &'ast syn::PatIdent) {
            self.0.push(ident.ident.to_string());
            syn::visit::visit_pat_ident(self, ident);
        }
    }
    let mut idents = Idents(Vec::new());
    idents.visit_pat(pat);
    idents.0
}

/// Every definition of each local of an operation: a parameter, which no
/// world call defines, or the expression it is bound to.
#[derive(Default)]
struct Definitions<'ast> {
    of: BTreeMap<String, Vec<Option<&'ast Expr>>>,
}

impl<'ast> Definitions<'ast> {
    fn parameter(&mut self, name: &str) {
        self.of.entry(name.to_string()).or_default().push(None);
    }

    fn bind(&mut self, pat: &Pat, expr: Option<&'ast Expr>) {
        for name in pattern_idents(pat) {
            self.of.entry(name).or_default().push(expr);
        }
    }

    /// The definitions of the local `place` names, when it is a local.
    fn local_mut(&mut self, place: &Expr) -> Option<&mut Vec<Option<&'ast Expr>>> {
        let Expr::Path(p) = place else {
            return None;
        };
        let name = p.path.get_ident()?.to_string();
        self.of.get_mut(&name)
    }
}

impl<'ast> Visit<'ast> for Definitions<'ast> {
    fn visit_local(&mut self, local: &'ast syn::Local) {
        if let Some(init) = &local.init {
            self.bind(&local.pat, Some(&*init.expr));
        }
        syn::visit::visit_local(self, local);
    }

    fn visit_expr_let(&mut self, node: &'ast syn::ExprLet) {
        self.bind(&node.pat, Some(&*node.expr));
        syn::visit::visit_expr_let(self, node);
    }

    fn visit_expr_match(&mut self, node: &'ast syn::ExprMatch) {
        for arm in &node.arms {
            self.bind(&arm.pat, Some(&*node.expr));
        }
        syn::visit::visit_expr_match(self, node);
    }

    fn visit_expr_for_loop(&mut self, node: &'ast syn::ExprForLoop) {
        self.bind(&node.pat, Some(&*node.expr));
        syn::visit::visit_expr_for_loop(self, node);
    }

    fn visit_expr_assign(&mut self, node: &'ast syn::ExprAssign) {
        // An assignment defines a local a binding introduced; a place no
        // binding introduced (a static) is no local.
        if let Some(definitions) = self.local_mut(&node.left) {
            definitions.push(Some(&*node.right));
        }
        syn::visit::visit_expr_assign(self, node);
    }

    fn visit_expr_binary(&mut self, node: &'ast syn::ExprBinary) {
        // A compound assignment defines its local anew of what it was and of
        // the right side, a definition no world call alone makes.
        if is_compound_assignment(&node.op) {
            if let Some(definitions) = self.local_mut(&node.left) {
                definitions.push(None);
            }
        }
        syn::visit::visit_expr_binary(self, node);
    }

    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        for input in &node.inputs {
            self.bind(input, None);
        }
        syn::visit::visit_expr_closure(self, node);
    }

    fn visit_item(&mut self, _: &'ast Item) {}
}

/// Whether `op` assigns its left side.
fn is_compound_assignment(op: &syn::BinOp) -> bool {
    matches!(
        op,
        syn::BinOp::AddAssign(_)
            | syn::BinOp::SubAssign(_)
            | syn::BinOp::MulAssign(_)
            | syn::BinOp::DivAssign(_)
            | syn::BinOp::RemAssign(_)
            | syn::BinOp::BitXorAssign(_)
            | syn::BinOp::BitAndAssign(_)
            | syn::BinOp::BitOrAssign(_)
            | syn::BinOp::ShlAssign(_)
            | syn::BinOp::ShrAssign(_)
    )
}

/// What an expression reads, for clause 3: whether it reads a result of a
/// world call, and whether it reads nothing else but literals and constants.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Reads {
    world: bool,
    clean: bool,
}

impl Reads {
    const CONSTANT: Reads = Reads {
        world: false,
        clean: true,
    };
    const WORLD: Reads = Reads {
        world: true,
        clean: true,
    };
    const OTHER: Reads = Reads {
        world: false,
        clean: false,
    };

    fn and(self, other: Reads) -> Reads {
        Reads {
            world: self.world || other.world,
            clean: self.clean && other.clean,
        }
    }

    /// Whether a decision may be made on it.
    fn decides(self) -> bool {
        self.world && self.clean
    }
}

/// The reader of one operation's body for clauses 1 to 4.
struct MethodReader<'r, 'ast> {
    operation: &'r str,
    world: Option<&'r str>,
    world_types: &'r BTreeSet<String>,
    names: &'r SeamRustNames,
    facts: &'r CrateFacts,
    definitions: &'r Definitions<'ast>,
    /// The locals every definition of which is a result of a world call.
    derived: BTreeSet<String>,
    in_panic: usize,
    loop_bound: u64,
    calls: BTreeSet<String>,
    refusals: Vec<(&'static str, String)>,
}

impl MethodReader<'_, '_> {
    fn refuse(&mut self, clause: &'static str, what: String) {
        self.refusals.push((clause, what));
    }

    /// The locals every definition of which reads a result of a world call
    /// and nothing but such results, literals and constants: the least such
    /// set, so a local defined of itself alone is none.
    fn derive(&self) -> BTreeSet<String> {
        let mut derived = BTreeSet::new();
        loop {
            let mut grown = false;
            for (name, definitions) in &self.definitions.of {
                if derived.contains(name) {
                    continue;
                }
                let all = definitions.iter().all(|definition| {
                    definition.is_some_and(|expr| self.reads_in(expr, &derived).decides())
                });
                if all {
                    derived.insert(name.clone());
                    grown = true;
                }
            }
            if !grown {
                return derived;
            }
        }
    }

    fn reads(&self, expr: &Expr) -> Reads {
        self.reads_in(expr, &self.derived)
    }

    /// What `expr` reads, the locals of `derived` read as results of world
    /// calls.
    fn reads_in(&self, expr: &Expr, derived: &BTreeSet<String>) -> Reads {
        match expr {
            Expr::MethodCall(call) if self.is_world_method(call) => Reads::WORLD,
            Expr::Call(call) if self.is_world_path_call(call) => Reads::WORLD,
            Expr::Lit(_) => Reads::CONSTANT,
            Expr::Path(p) => match p.path.get_ident() {
                Some(name) if self.definitions.of.contains_key(&name.to_string()) => {
                    if derived.contains(&name.to_string()) {
                        Reads::WORLD
                    } else {
                        Reads::OTHER
                    }
                }
                _ if last_ident(&p.path).is_some_and(|n| self.facts.statics.contains(&n)) => {
                    Reads::OTHER
                }
                _ => Reads::CONSTANT,
            },
            Expr::Paren(e) => self.reads_in(&e.expr, derived),
            Expr::Group(e) => self.reads_in(&e.expr, derived),
            Expr::Cast(e) => self.reads_in(&e.expr, derived),
            Expr::Reference(e) => self.reads_in(&e.expr, derived),
            Expr::Unary(e) => self.reads_in(&e.expr, derived),
            Expr::Field(e) => self.reads_in(&e.base, derived),
            Expr::Let(e) => self.reads_in(&e.expr, derived),
            Expr::Binary(e) => self
                .reads_in(&e.left, derived)
                .and(self.reads_in(&e.right, derived)),
            Expr::Index(e) => self
                .reads_in(&e.expr, derived)
                .and(self.reads_in(&e.index, derived)),
            Expr::Range(e) => {
                self.reads_all(e.start.iter().chain(e.end.iter()).map(|b| &**b), derived)
            }
            Expr::Tuple(e) => self.reads_all(&e.elems, derived),
            Expr::Array(e) => self.reads_all(&e.elems, derived),
            Expr::Call(e) => self.reads_all(&e.args, derived),
            Expr::MethodCall(e) => self
                .reads_in(&e.receiver, derived)
                .and(self.reads_all(&e.args, derived)),
            Expr::Struct(e) => self.reads_all(e.fields.iter().map(|f| &f.expr), derived),
            _ => Reads::OTHER,
        }
    }

    /// What `exprs` read together.
    fn reads_all<'e>(
        &self,
        exprs: impl IntoIterator<Item = &'e Expr>,
        derived: &BTreeSet<String>,
    ) -> Reads {
        exprs
            .into_iter()
            .fold(Reads::CONSTANT, |r, e| r.and(self.reads_in(e, derived)))
    }

    /// Whether `call` is `world.<call>(..)` on the world parameter, the
    /// accessor `world.<alias>()` of a seam below, or `.<operation>(..)` of
    /// the checked caller that accessor answers: each operation of a seam
    /// below is a world call (docs/adr/0170, the amendment for the first seam
    /// written above another, item 2).
    fn is_world_method(&self, call: &syn::ExprMethodCall) -> bool {
        let method = call.method.to_string();
        let on_world = match (&*call.receiver, self.world) {
            (Expr::Path(p), Some(world)) => p.path.is_ident(world),
            _ => false,
        };
        if on_world {
            return self.names.world_calls.contains(&method)
                || self
                    .names
                    .below
                    .iter()
                    .any(|below| below.accessor == method);
        }
        self.below_of(&call.receiver)
            .is_some_and(|below| below.operations.contains(&method))
    }

    /// The seam below whose checked caller `receiver` is: `world.<alias>()`,
    /// `W::<alias>(world)` or `<W as ..>::<alias>(world)`.
    fn below_of(&self, receiver: &Expr) -> Option<&SeamBelowNames> {
        let accessor = match strip(receiver) {
            Expr::MethodCall(call) => match (&*call.receiver, self.world) {
                (Expr::Path(p), Some(world)) if p.path.is_ident(world) => call.method.to_string(),
                _ => return None,
            },
            Expr::Call(call) if self.is_world_path_call(call) => match &*call.func {
                Expr::Path(p) => last_ident(&p.path)?,
                _ => return None,
            },
            _ => return None,
        };
        self.names
            .below
            .iter()
            .find(|below| below.accessor == accessor)
    }

    /// Whether `call` is `W::<call>(world, ..)` or `<W as ..>::<call>(..)`, a
    /// world call or the accessor of a seam below.
    fn is_world_path_call(&self, call: &syn::ExprCall) -> bool {
        let Expr::Path(p) = &*call.func else {
            return false;
        };
        let Some(last) = last_ident(&p.path) else {
            return false;
        };
        if !self.names.world_calls.contains(&last)
            && !self.names.below.iter().any(|below| below.accessor == last)
        {
            return false;
        }
        match &p.qself {
            Some(qself) => type_ident(&qself.ty).is_some_and(|t| self.world_types.contains(&t)),
            None => {
                p.path.segments.len() == 2
                    && self
                        .world_types
                        .contains(&p.path.segments[0].ident.to_string())
            }
        }
    }

    /// The operation `call` names, when it calls one on `self` or `Self`.
    fn operation_called(&self, func: &Expr) -> Option<String> {
        let Expr::Path(p) = func else {
            return None;
        };
        let last = last_ident(&p.path)?;
        if !self.names.operations.contains(&last) {
            return None;
        }
        let on_self = match &p.qself {
            Some(qself) => type_ident(&qself.ty).as_deref() == Some("Self"),
            None => p.path.segments.len() == 2 && p.path.segments[0].ident == "Self",
        };
        on_self.then_some(last)
    }

    /// Hold a decision on `condition` to clause 3.
    fn decision(&mut self, condition: &Expr, what: &str) {
        let reads = self.reads(condition);
        if reads.decides() {
            return;
        }
        let why = if reads.clean {
            "which reads no result of a world call"
        } else {
            "which reads other than the results of world calls, literals and constants"
        };
        self.refuse(
            "clause 3",
            format!(
                "the operation `{}` decides by {what} on `{}`, {why}",
                self.operation,
                short(&condition.to_token_stream().to_string())
            ),
        );
    }

    fn admit_loop(&mut self, iterated: &Expr) {
        let bound = match strip(iterated) {
            Expr::Range(range) => match (&range.start, &range.end) {
                (Some(start), Some(end)) => {
                    self.constant(start)
                        .zip(self.constant(end))
                        .map(|(start, end)| {
                            let closed = matches!(range.limits, syn::RangeLimits::Closed(_));
                            (end - start + i128::from(closed)).max(0)
                        })
                }
                _ => None,
            },
            _ => None,
        };
        match bound.and_then(|b| u64::try_from(b).ok()) {
            Some(bound) => self.loop_bound = self.loop_bound.max(bound),
            None => self.refuse(
                "clause 2",
                format!(
                    "the operation `{}` holds a `for` over `{}`, which has no constant bound",
                    self.operation,
                    short(&iterated.to_token_stream().to_string())
                ),
            ),
        }
    }

    /// The value of a constant end of a range: an integer literal, or a
    /// constant of the crate written as one.
    fn constant(&self, expr: &Expr) -> Option<i128> {
        match strip(expr) {
            Expr::Path(p) => {
                let name = last_ident(&p.path)?;
                if self.definitions.of.contains_key(&name) {
                    return None;
                }
                self.facts.consts.get(&name).copied().flatten()
            }
            other => literal_int(other),
        }
    }
}

/// An expression with its parentheses and invisible groups taken off.
fn strip(expr: &Expr) -> &Expr {
    match expr {
        Expr::Paren(p) => strip(&p.expr),
        Expr::Group(g) => strip(&g.expr),
        other => other,
    }
}

/// Whether `func` is a panic of the core library, as `panic!`,
/// `assert!` and `unreachable!` expand.
fn is_panic(func: &Expr) -> bool {
    let Expr::Path(p) = strip(func) else {
        return false;
    };
    let segments: Vec<String> = p
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    let library = matches!(segments.first().map(String::as_str), Some("core" | "std"));
    library
        && (segments.iter().any(|s| s == "panicking")
            || (segments.iter().any(|s| s == "rt")
                && segments
                    .last()
                    .is_some_and(|s| s.starts_with("panic") || s.starts_with("begin_panic"))))
}

/// Whether `expr` always panics: a panic, or a block one of whose statements
/// does.
fn panics(expr: &Expr) -> bool {
    match strip(expr) {
        Expr::Call(call) => is_panic(&call.func),
        Expr::Block(block) => block_panics(&block.block),
        _ => false,
    }
}

fn block_panics(block: &syn::Block) -> bool {
    block.stmts.iter().any(|stmt| match stmt {
        Stmt::Expr(expr, _) => panics(expr),
        _ => false,
    })
}

impl<'ast> Visit<'ast> for MethodReader<'_, 'ast> {
    fn visit_expr_call(&mut self, call: &'ast syn::ExprCall) {
        if is_panic(&call.func) {
            self.in_panic += 1;
            for arg in &call.args {
                self.visit_expr(arg);
            }
            self.in_panic -= 1;
            return;
        }
        let operation = self.operation_called(&call.func);
        if let Some(operation) = &operation {
            self.calls.insert(operation.clone());
        }
        if !self.is_world_path_call(call) && operation.is_none() {
            let admitted = match strip(&call.func) {
                Expr::Path(p) => {
                    let segments: Vec<String> = p
                        .path
                        .segments
                        .iter()
                        .map(|s| s.ident.to_string())
                        .collect();
                    match segments.as_slice() {
                        [one] => CONSTRUCTORS.contains(&one.as_str()),
                        [.., module, function] => {
                            (module == "mem" && MEM.contains(&function.as_str()))
                                || (self.names.byte_strings.contains(module)
                                    && (function == "new" || function == "from_slice"))
                                || (self.names.texts.contains(module)
                                    && (function == "new" || function == "from_text"))
                        }
                        [] => false,
                    }
                }
                _ => false,
            };
            if !admitted {
                self.refuse(
                    "clause 4",
                    format!(
                        "the operation `{}` calls `{}`, which is none of the calls clause 4 \
                         admits",
                        self.operation,
                        short(&call.func.to_token_stream().to_string())
                    ),
                );
            }
        }
        for arg in &call.args {
            self.visit_expr(arg);
        }
    }

    fn visit_expr_method_call(&mut self, call: &'ast syn::ExprMethodCall) {
        let method = call.method.to_string();
        let on_self = matches!(&*call.receiver, Expr::Path(p) if p.path.is_ident("self"));
        let operation = on_self && self.names.operations.contains(&method);
        if operation {
            self.calls.insert(method.clone());
        }
        if !self.is_world_method(call) && !operation && !METHODS.contains(&method.as_str()) {
            self.refuse(
                "clause 4",
                format!(
                    "the operation `{}` calls the method `{method}`, which is none of the \
                     calls clause 4 admits",
                    self.operation
                ),
            );
        }
        syn::visit::visit_expr_method_call(self, call);
    }

    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        self.refuse(
            "clause 4",
            format!("the operation `{}` holds a closure", self.operation),
        );
        syn::visit::visit_expr_closure(self, node);
    }

    fn visit_macro(&mut self, node: &'ast syn::Macro) {
        let name = last_ident(&node.path).unwrap_or_default();
        let message = self.in_panic > 0 && (name == "format_args" || name == "const_format_args");
        if !message {
            self.refuse(
                "clause 4",
                format!(
                    "the operation `{}` holds the macro `{name}!`, left after expansion",
                    self.operation
                ),
            );
        }
    }

    fn visit_expr_unsafe(&mut self, node: &'ast syn::ExprUnsafe) {
        self.refuse(
            "clause 1",
            format!("the operation `{}` holds `unsafe`", self.operation),
        );
        syn::visit::visit_expr_unsafe(self, node);
    }

    fn visit_expr_path(&mut self, node: &'ast syn::ExprPath) {
        let local = node
            .path
            .get_ident()
            .is_some_and(|i| self.definitions.of.contains_key(&i.to_string()));
        if let Some(name) = last_ident(&node.path) {
            if !local && self.facts.statics.contains(&name) {
                self.refuse(
                    "clause 1",
                    format!(
                        "the operation `{}` names the static `{name}`",
                        self.operation
                    ),
                );
            }
        }
        syn::visit::visit_expr_path(self, node);
    }

    fn visit_item(&mut self, item: &'ast Item) {
        if let Item::Static(s) = item {
            self.refuse(
                "clause 1",
                format!(
                    "the operation `{}` declares the static `{}`",
                    self.operation, s.ident
                ),
            );
        }
    }

    fn visit_expr_for_loop(&mut self, node: &'ast syn::ExprForLoop) {
        self.admit_loop(&node.expr);
        syn::visit::visit_expr_for_loop(self, node);
    }

    fn visit_expr_while(&mut self, node: &'ast syn::ExprWhile) {
        self.refuse(
            "clause 2",
            format!(
                "the operation `{}` holds a `while`, which has no constant bound",
                self.operation
            ),
        );
        syn::visit::visit_expr_while(self, node);
    }

    fn visit_expr_loop(&mut self, node: &'ast syn::ExprLoop) {
        self.refuse(
            "clause 2",
            format!(
                "the operation `{}` holds a `loop`, which has no constant bound",
                self.operation
            ),
        );
        syn::visit::visit_expr_loop(self, node);
    }

    fn visit_expr_if(&mut self, node: &'ast syn::ExprIf) {
        let exempt = block_panics(&node.then_branch)
            || node.else_branch.as_ref().is_some_and(|(_, e)| panics(e));
        if !exempt {
            self.decision(&node.cond, "an `if`");
        }
        syn::visit::visit_expr_if(self, node);
    }

    fn visit_expr_match(&mut self, node: &'ast syn::ExprMatch) {
        let panicking = node.arms.iter().filter(|arm| panics(&arm.body)).count();
        if node.arms.len() - panicking > 1 {
            self.decision(&node.expr, "a `match`");
        }
        for arm in &node.arms {
            if let Some((_, guard)) = &arm.guard {
                if !panics(&arm.body) {
                    self.decision(guard, "a guard");
                }
            }
        }
        syn::visit::visit_expr_match(self, node);
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        if let Some(init) = &local.init {
            if let Some((_, diverge)) = &init.diverge {
                if !panics(diverge) {
                    self.decision(&init.expr, "a `let else`");
                }
            }
        }
        syn::visit::visit_local(self, local);
    }

    fn visit_expr_try(&mut self, node: &'ast syn::ExprTry) {
        self.decision(&node.expr, "a `?`");
        syn::visit::visit_expr_try(self, node);
    }

    fn visit_expr_binary(&mut self, node: &'ast syn::ExprBinary) {
        if matches!(node.op, syn::BinOp::And(_) | syn::BinOp::Or(_)) {
            self.decision(&node.left, &format!("`{}`", node.op.to_token_stream()));
        }
        syn::visit::visit_expr_binary(self, node);
    }
}

/// The cycles of `calls`, each once, from its least operation.
fn cycles(calls: &BTreeMap<String, BTreeSet<String>>) -> Vec<Vec<String>> {
    fn walk(
        calls: &BTreeMap<String, BTreeSet<String>>,
        start: &str,
        path: &mut Vec<String>,
        found: &mut BTreeSet<Vec<String>>,
    ) {
        let Some(last) = path.last().cloned() else {
            return;
        };
        for next in calls.get(&last).into_iter().flatten() {
            if next == start {
                let mut cycle = path.clone();
                cycle.push(start.to_string());
                found.insert(cycle);
            } else if next.as_str() > start && !path.contains(next) {
                path.push(next.clone());
                walk(calls, start, path, found);
                path.pop();
            }
        }
    }
    let mut found = BTreeSet::new();
    for start in calls.keys() {
        walk(calls, start, &mut vec![start.clone()], &mut found);
    }
    found.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn names() -> SeamRustNames {
        SeamRustNames {
            operations_trait: "LinkTx".into(),
            world_trait: "LinkTxWorld".into(),
            abstraction_trait: "LinkTxAbstraction".into(),
            operations: vec!["init".into(), "tx".into()],
            world_calls: vec!["transmit".into()],
            handles: vec!["FrameBuffer".into()],
            byte_strings: vec!["LinkTxBytesFrameMax".into()],
            texts: Vec::new(),
            enumerations: vec!["TxResult".into(), "InitOutcome".into()],
            below: Vec::new(),
        }
    }

    /// A crate whose module `bodies` holds `items`, as the toolchain prints
    /// it expanded.
    fn expanded(items: &str) -> String {
        format!(
            "pub mod generated {{ pub mod link_tx {{ pub trait LinkTx<W> {{}} }} }}\n\
             const BLOCKING_ATTEMPTS: u32 = 3;\n\
             pub mod bodies {{\n{items}\n}}\n"
        )
    }

    fn judged(items: &str, source: &str, ty: &str) -> Result<Admitted, Vec<String>> {
        let module = vec!["bodies".to_string()];
        judge(
            &expanded(items),
            source,
            &Body {
                file: "bodies.rs",
                module: &module,
                type_spelling: ty,
            },
            &names(),
        )
    }

    fn refused(items: &str, ty: &str) -> String {
        match judged(items, "", ty) {
            Ok(admitted) => panic!("admitted {admitted:?}:\n{items}"),
            Err(lines) => lines.join("\n"),
        }
    }

    #[test]
    fn a_pass_through_body_is_admitted_with_no_field_and_no_loop() {
        let items = "pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(PassThroughLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult { world.transmit(frame) }\n\
            }";
        assert_eq!(
            judged(items, "", "PassThroughLinkTx"),
            Ok(Admitted {
                fields: BodyFields::Unit,
                loop_bound: 0
            })
        );
    }

    #[test]
    fn a_copying_body_is_admitted_with_its_field() {
        let items = "pub struct CopyingLinkTx { staged: LinkTxBytesFrameMax }\n\
            impl<W: LinkTxWorld> LinkTx<W> for CopyingLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(CopyingLinkTx { staged: LinkTxBytesFrameMax::new() }) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    self.staged = frame.clone();\n\
                    world.transmit(&self.staged)\n\
                }\n\
            }";
        assert_eq!(
            judged(items, "", "CopyingLinkTx"),
            Ok(Admitted {
                fields: BodyFields::Named(vec!["staged".into()]),
                loop_bound: 0
            })
        );
    }

    /// The names of a seam whose world holds a seam below it as `link`, whose
    /// one operation is `tx`.
    fn names_over_a_seam_below() -> SeamRustNames {
        SeamRustNames {
            below: vec![SeamBelowNames {
                accessor: "link".into(),
                operations: vec!["tx".into()],
            }],
            ..names()
        }
    }

    /// An operation of a seam below, called through the world's accessor of
    /// its checked caller, is a world call, and a decision on its result is
    /// one on a world call's (docs/adr/0170, the amendment for the first seam
    /// written above another, item 2); with no seam below, the accessor is a
    /// method clause 4 admits not.
    #[test]
    fn a_call_of_a_seam_below_is_a_world_call() {
        let items = "pub struct Relay;\n\
            impl<W: LinkTxWorld> LinkTx<W> for Relay {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(Relay) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    match world.link().tx(frame) { Ok(TxResult::Sent) => TxResult::Sent, _ => TxResult::Dropped }\n\
                }\n\
            }";
        let module = vec!["bodies".to_string()];
        let judged_with = |names: &SeamRustNames| {
            judge(
                &expanded(items),
                "",
                &Body {
                    file: "bodies.rs",
                    module: &module,
                    type_spelling: "Relay",
                },
                names,
            )
        };
        assert_eq!(
            judged_with(&names_over_a_seam_below()),
            Ok(Admitted {
                fields: BodyFields::Unit,
                loop_bound: 0
            })
        );
        let why = judged_with(&names())
            .expect_err("no seam is below")
            .join("\n");
        assert!(
            why.contains("clause 4: the operation `tx` calls the method `link`"),
            "{why}"
        );
    }

    #[test]
    fn a_for_over_a_constant_range_is_bounded_by_it() {
        let items = "pub struct BlockingLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for BlockingLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(BlockingLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    for _ in 0..BLOCKING_ATTEMPTS {\n\
                        if let TxResult::Sent = world.transmit(frame) { return TxResult::Sent; }\n\
                    }\n\
                    TxResult::Dropped\n\
                }\n\
            }";
        assert_eq!(
            judged(items, "", "BlockingLinkTx").map(|a| a.loop_bound),
            Ok(3)
        );
    }

    #[test]
    fn a_loop_is_refused_by_clause_2() {
        let items = "pub struct BlockingLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for BlockingLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(BlockingLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    loop { if let TxResult::Sent = world.transmit(frame) { return TxResult::Sent; } }\n\
                }\n\
            }";
        assert_eq!(
            refused(items, "BlockingLinkTx"),
            "bodies.rs: BlockingLinkTx: clause 2: the operation `tx` holds a `loop`, which \
             has no constant bound"
        );
    }

    #[test]
    fn an_operation_that_calls_itself_is_refused_by_clause_2() {
        let items = "pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(PassThroughLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult { self.tx(world, frame) }\n\
            }";
        let why = refused(items, "PassThroughLinkTx");
        assert!(
            why.contains("clause 2: the operations call one another in a cycle, `tx` -> `tx`"),
            "{why}"
        );
    }

    #[test]
    fn a_decision_on_the_frame_is_refused_by_clause_3() {
        let items = "pub struct CopyingLinkTx { staged: LinkTxBytesFrameMax }\n\
            impl<W: LinkTxWorld> LinkTx<W> for CopyingLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(CopyingLinkTx { staged: LinkTxBytesFrameMax::new() }) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    if frame.is_empty() { return TxResult::Dropped; }\n\
                    world.transmit(frame)\n\
                }\n\
            }";
        let why = refused(items, "CopyingLinkTx");
        assert!(
            why.contains(
                "clause 3: the operation `tx` decides by an `if` on `frame . is_empty ()`, \
                 which reads other than the results of world calls, literals and constants"
            ),
            "{why}"
        );
    }

    #[test]
    fn a_decision_on_a_world_result_read_through_a_let_is_admitted() {
        let items = "pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(PassThroughLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    let answer = world.transmit(frame);\n\
                    match answer { TxResult::Sent => TxResult::Sent, TxResult::Dropped => TxResult::Dropped }\n\
                }\n\
            }";
        assert!(judged(items, "", "PassThroughLinkTx").is_ok());
    }

    #[test]
    fn a_local_any_definition_of_which_is_no_world_result_is_none() {
        let items = "pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(PassThroughLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    let mut answer = world.transmit(frame);\n\
                    answer = TxResult::Sent;\n\
                    let answer = frame.len();\n\
                    if answer == 0 { TxResult::Dropped } else { TxResult::Sent }\n\
                }\n\
            }";
        let why = refused(items, "PassThroughLinkTx");
        assert!(
            why.contains("clause 3: the operation `tx` decides by an `if` on `answer == 0`"),
            "{why}"
        );
    }

    #[test]
    fn an_assertion_as_it_expands_is_no_decision() {
        let items = "pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(PassThroughLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    if !(frame.len() <= 64) { ::core::panicking::panic(\"assertion failed: frame.len() <= 64\") }\n\
                    if frame.is_empty() { ::core::panicking::panic_fmt(format_args!(\"empty {0}\", 1)); }\n\
                    world.transmit(frame)\n\
                }\n\
            }";
        assert!(judged(items, "", "PassThroughLinkTx").is_ok());
    }

    #[test]
    fn a_closure_a_macro_and_a_call_of_another_function_are_refused_by_clause_4() {
        let items = "pub struct PassThroughLinkTx;\n\
            fn helper() {}\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn init(world: &mut W) -> Result<Self, InitOutcome> { Ok(PassThroughLinkTx) }\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    let f = |x: u8| x;\n\
                    helper();\n\
                    let v = frame.to_vec();\n\
                    let s = format_args!(\"{0}\", 1);\n\
                    world.transmit(frame)\n\
                }\n\
            }";
        let why = refused(items, "PassThroughLinkTx");
        for expected in [
            "clause 4: the operation `tx` holds a closure",
            "clause 4: the operation `tx` calls `helper`, which is none of the calls clause 4 \
             admits",
            "clause 4: the operation `tx` calls the method `to_vec`",
            "clause 4: the operation `tx` holds the macro `format_args!`, left after expansion",
        ] {
            assert!(why.contains(expected), "{expected}:\n{why}");
        }
    }

    #[test]
    fn a_field_of_a_type_outside_d2_is_refused_by_clause_1() {
        let items = "pub struct Wide<W: LinkTxWorld> { lent: W::FrameBuffer, maybe: Option<W::FrameBuffer>, \
                marks: [u8; 3], last: tx_result::TxResult, world: PhantomData<W>, log: Vec<u8> }\n\
            impl<W: LinkTxWorld> LinkTx<W> for Wide<W> {\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult { world.transmit(frame) }\n\
            }";
        let why = refused(items, "Wide<W>");
        assert_eq!(
            why,
            "bodies.rs: Wide<W>: clause 1: the field `log` is of `Vec < u8 >`, which is none \
             of D2's types"
        );
    }

    /// A body holds a value that may be absent and a list of a count held in
    /// place (docs/adr/0170, the amendment for a value that may be absent): an
    /// `Option` and a `BoundedList`, each of a scalar, an enumeration or a
    /// byte string of the seam. An `Option` of anything else, a list held on
    /// the heap and a list of anything else are none of D2's types. Red if
    /// `field_type` admits no `Option` but a handle's or one of a scalar,
    /// admits a `BoundedList` whatever holds it, or reads no element of one.
    #[test]
    fn a_value_that_may_be_absent_and_a_list_of_a_count_are_fields_of_d2() {
        let items = "pub struct Asked { age: Option<u32>, last: Option<tx_result::TxResult>, \
                codes: ::sce_forge_runtime::portable::BoundedList<u16, 4, \
                ::sce_forge_runtime::portable::Inline>, \
                frames: BoundedList<LinkTxBytesFrameMax, 2, Inline>, \
                kept: Option<LinkTxBytesFrameMax>, \
                log: Option<Vec<u8>>, heap: BoundedList<u16, 4, Heap>, \
                nested: BoundedList<Option<u8>, 2, Inline> }\n\
            impl<W: LinkTxWorld> LinkTx<W> for Asked {\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult { world.transmit(frame) }\n\
            }";
        let why = refused(items, "Asked");
        let lines: Vec<&str> = why.lines().collect();
        assert_eq!(lines.len(), 3, "{why}");
        for (line, field) in lines.iter().zip(["log", "heap", "nested"]) {
            assert!(
                line.starts_with(&format!(
                    "bodies.rs: Asked: clause 1: the field `{field}` is of `"
                )) && line.ends_with("which is none of D2's types"),
                "{field}:\n{why}"
            );
        }
    }

    #[test]
    fn a_static_and_unsafe_are_refused_by_clause_1() {
        let items = "static mut SENT: u32 = 0;\n\
            pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult {\n\
                    unsafe { SENT += 1; }\n\
                    world.transmit(frame)\n\
                }\n\
            }";
        let why = refused(items, "PassThroughLinkTx");
        assert!(
            why.contains("clause 1: the operation `tx` holds `unsafe`")
                && why.contains("clause 1: the operation `tx` names the static `SENT`"),
            "{why}"
        );
    }

    #[test]
    fn an_unsafe_impl_of_sync_is_refused_by_clause_5() {
        let items = "pub struct PassThroughLinkTx;\n\
            unsafe impl Sync for PassThroughLinkTx {}\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult { world.transmit(frame) }\n\
            }";
        let why = refused(items, "PassThroughLinkTx");
        assert!(
            why.contains("clause 5: `unsafe impl Sync for PassThroughLinkTx`"),
            "{why}"
        );
    }

    #[test]
    fn d3_admits_the_abstraction_alone_under_cfg_kani_and_no_assume() {
        let items = "pub struct PassThroughLinkTx;\n\
            impl<W: LinkTxWorld> LinkTx<W> for PassThroughLinkTx {\n\
                fn tx(&mut self, world: &mut W, frame: &LinkTxBytesFrameMax) -> TxResult { world.transmit(frame) }\n\
            }";
        let kept = "#[cfg(kani)]\nimpl LinkTxAbstraction for PassThroughLinkTx {}\n";
        assert!(judged(items, kept, "PassThroughLinkTx").is_ok());

        let held = "#[cfg(kani)]\nfn helper() {}\nfn tx() { kani::assume(true); }\n";
        let why = judged(items, held, "PassThroughLinkTx")
            .expect_err("a helper under cfg(kani) and an assumption are refused")
            .join("\n");
        assert!(
            why.contains("D3: `# [cfg (kani)] fn helper")
                && why.contains(
                    "is under `cfg(kani)`, which no item but `impl LinkTxAbstraction` may be"
                )
                && why.contains("D3: `kani::assume` is in the file"),
            "{why}"
        );
    }

    #[test]
    fn a_module_the_crate_does_not_hold_is_refused() {
        let module = vec!["elsewhere".to_string()];
        let why = judge(
            &expanded(""),
            "",
            &Body {
                file: "bodies.rs",
                module: &module,
                type_spelling: "PassThroughLinkTx",
            },
            &names(),
        )
        .expect_err("no module elsewhere");
        assert_eq!(
            why,
            vec![
                "bodies.rs: PassThroughLinkTx: the rule: the expanded crate holds no module \
                  `elsewhere`"
                    .to_string()
            ]
        );
    }
}

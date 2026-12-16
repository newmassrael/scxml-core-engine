// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust dialect of the output for every build (ADR 0057 §9 and §10).
//!
//! The reader reads Rust with `syn`. A `#[cfg]` governs a syntax node, so the
//! lists a selector may stand in are the lists of the syntax: the items of a
//! file or a module, the members of an `impl` or a trait, the statements of a
//! block, the arms of a `match`, the fields and variants of a type, the fields
//! of a struct expression, the elements of an array. The value a block ends
//! with is no statement a `#[cfg]` may remove, so it cannot be selected.
//!
//! The writer writes `#[cfg(P)]` before the member, `P` over Cargo features,
//! and the alternatives of one place each under its own. The resolver is
//! [`crate::lift_validation`]; the guard is a `compile_error!` for each edge
//! of the feature model.
//!
//! The reader marks the integers a fold may write (docs/adr/0234, D1): one
//! written in decimal that stands where Rust takes any expression of its type
//! and no operator binds it ([`Numbers`]). The writer writes such a number as
//! `c + if cfg!(P) { k } else { 0 } + …`, which a constant evaluates and whose
//! literals take the type of their place, whatever it is.

use std::collections::BTreeMap;
use std::ops::Range;

use proc_macro2::{Delimiter, LineColumn, Spacing, TokenStream, TokenTree};
use quote::ToTokens;
use syn::spanned::Spanned;
use syn::visit::{self, Visit};
use syn::Expr;

use super::Dialect;
use crate::feature_selector::{Refusal, Selector};
use crate::generator::Language;
use crate::lift_validation::{first_difference, Lifted, Reference};
use crate::variant_merge::{Interner, List, Member, Source, Tree, Unmerged};

/// Rust, as the Rust backend writes it.
#[derive(Debug, Clone, Copy, Default)]
pub struct Rust;

impl Dialect for Rust {
    type Lifted = Lifted;
    type Reference = Reference;

    fn backend(&self) -> Language {
        Language::Rust
    }

    fn name(&self) -> &'static str {
        "Rust"
    }

    fn is_source(&self, file: &str) -> bool {
        file.ends_with(".rs")
    }

    fn spell(&self, selector: &Selector) -> String {
        selector.rust()
    }

    fn read<'t>(&self, text: &'t str, trees: &mut Interner) -> Result<Source<'t>, Unmerged> {
        let file = syn::parse_file(text)
            .map_err(|e| Unmerged(format!("a variant's source does not parse: {e}")))?;
        let mut lines = vec![0];
        lines.extend(text.match_indices('\n').map(|(at, _)| at + 1));
        let mut numbers = Numbers {
            text,
            lines: &lines,
            found: BTreeMap::new(),
        };
        numbers.visit_file(&file);
        let numbers = numbers.found;
        let mut gather = Gather {
            text,
            lines,
            numbers,
            trees,
            source: Source {
                text,
                top: 0,
                lists: Default::default(),
            },
        };
        let items = file
            .items
            .iter()
            .map(|item| gather.member(item, true, false))
            .collect();
        gather.record("items", false, 0..text.len(), items);
        gather.visit_file(&file);
        Ok(gather.source)
    }

    fn select(&self, predicate: &str, member: &str) -> String {
        format!("#[cfg({predicate})] {member}")
    }

    fn alternatives(&self, alternatives: &[(String, String)], indent: &str) -> String {
        alternatives
            .iter()
            .map(|(predicate, member)| self.select(predicate, member))
            .collect::<Vec<_>>()
            .join(&format!("\n{indent}"))
    }

    /// `constant`, then each term as `if cfg!(P) { k } else { 0 }`, every
    /// addition before any subtraction, so that no partial sum is below the
    /// build's value, which is not negative. The first operand carries
    /// `suffix`; a constant of zero before an addition is left out.
    ///
    /// A number that begins its member is an element of an array, and an
    /// attribute before an expression governs its first operand alone (as
    /// `syn` and rustc read `#[cfg(P)] 1 + x`), so such a number is enclosed
    /// in parentheses, which the `#[cfg]` of its element then governs whole.
    fn number(
        &self,
        constant: u128,
        suffix: &str,
        terms: &[(String, i128)],
        leads: bool,
    ) -> Option<String> {
        let (added, taken): (Vec<_>, Vec<_>) =
            terms.iter().partition(|(_, coefficient)| *coefficient > 0);
        let mut out = String::new();
        let mut suffix = suffix;
        if constant > 0 || added.is_empty() {
            out.push_str(&format!("{constant}{suffix}"));
            suffix = "";
        }
        for (predicate, coefficient) in added.into_iter().chain(taken) {
            if !out.is_empty() {
                out.push_str(if *coefficient > 0 { " + " } else { " - " });
            }
            out.push_str(&format!(
                "if cfg!({predicate}) {{ {}{suffix} }} else {{ 0 }}",
                coefficient.unsigned_abs()
            ));
            suffix = "";
        }
        Some(if leads { format!("({out})") } else { out })
    }

    fn guarded_file(&self, stem: &str) -> String {
        format!("{stem}_sm.rs")
    }

    fn guard(&self, refusals: &[Refusal], model: &str) -> String {
        let mut guard = format!(
            "// The builds the feature model `{model}` admits (docs/adr/0057 §6): a build\n\
             // that turns a feature on and leaves out one it requires compiles none of this.\n"
        );
        for refusal in refusals {
            guard.push_str(&refusal.rust(model));
        }
        guard
    }

    fn lift(&self, text: &str, is_feature: &dyn Fn(&str) -> bool) -> Result<Lifted, String> {
        Lifted::parse(text, is_feature)
    }

    fn reference(&self, text: &str) -> Result<Reference, String> {
        Reference::parse(text)
    }

    fn valuation(&self, lifted: &Lifted, features: &dyn Fn(&str) -> Option<bool>) -> Vec<bool> {
        lifted.valuation(features)
    }

    fn difference(
        &self,
        lifted: &Lifted,
        features: &dyn Fn(&str) -> Option<bool>,
        reference: &Reference,
    ) -> Option<String> {
        first_difference(&lifted.resolve(features), reference)
    }
}

/// Reads every list of a file into its source.
struct Gather<'g, 't> {
    text: &'t str,
    /// Where each line of `text` starts.
    lines: Vec<usize>,
    /// The numbers a fold may write ([`Numbers`]), by the offset each starts
    /// at, with their values and suffixes.
    numbers: BTreeMap<usize, (u128, String)>,
    trees: &'g mut Interner,
    source: Source<'t>,
}

/// The offset in `text`, whose lines start at `lines`, of `at`.
fn offset(text: &str, lines: &[usize], at: LineColumn) -> usize {
    let start = lines[at.line - 1];
    let rest = &text[start..];
    start
        + rest
            .char_indices()
            .nth(at.column)
            .map_or(rest.len(), |(offset, _)| offset)
}

/// The integer literals of a file a fold may write as one expression over the
/// builds (docs/adr/0234, D1), by the offset each starts at: each written in
/// decimal, its digits and then its suffix, and standing where Rust takes any
/// expression of its type and no operator binds it. Those are an argument of a
/// call or a method call, an element of an array or a tuple, a field's value
/// in a struct expression, the value of a `let`, a `const` or a `static`, an
/// enum variant's discriminant, and the length of an array type or an array
/// repeat. Not a pattern, which takes no expression; not a generic argument,
/// which takes one only in braces; not the tokens of a macro, which `syn`
/// does not read; not an operand, where a sum would need parentheses.
struct Numbers<'n> {
    text: &'n str,
    lines: &'n [usize],
    found: BTreeMap<usize, (u128, String)>,
}

impl Numbers<'_> {
    /// Mark `expr` when it is a number a fold may write.
    fn note(&mut self, expr: &Expr) {
        let Expr::Lit(syn::ExprLit {
            attrs,
            lit: syn::Lit::Int(int),
        }) = expr
        else {
            return;
        };
        let Ok(value) = int.base10_parse::<u128>() else {
            return;
        };
        let suffix = int.suffix();
        if !attrs.is_empty() || int.to_string() != format!("{}{suffix}", int.base10_digits()) {
            return;
        }
        let start = offset(self.text, self.lines, int.span().start());
        self.found.insert(start, (value, suffix.to_string()));
    }
}

impl<'ast> Visit<'ast> for Numbers<'_> {
    fn visit_expr_call(&mut self, node: &'ast syn::ExprCall) {
        node.args.iter().for_each(|arg| self.note(arg));
        visit::visit_expr_call(self, node);
    }

    fn visit_expr_method_call(&mut self, node: &'ast syn::ExprMethodCall) {
        node.args.iter().for_each(|arg| self.note(arg));
        visit::visit_expr_method_call(self, node);
    }

    fn visit_expr_array(&mut self, node: &'ast syn::ExprArray) {
        node.elems.iter().for_each(|elem| self.note(elem));
        visit::visit_expr_array(self, node);
    }

    fn visit_expr_tuple(&mut self, node: &'ast syn::ExprTuple) {
        node.elems.iter().for_each(|elem| self.note(elem));
        visit::visit_expr_tuple(self, node);
    }

    fn visit_field_value(&mut self, node: &'ast syn::FieldValue) {
        self.note(&node.expr);
        visit::visit_field_value(self, node);
    }

    fn visit_local_init(&mut self, node: &'ast syn::LocalInit) {
        self.note(&node.expr);
        visit::visit_local_init(self, node);
    }

    fn visit_item_const(&mut self, node: &'ast syn::ItemConst) {
        self.note(&node.expr);
        visit::visit_item_const(self, node);
    }

    fn visit_impl_item_const(&mut self, node: &'ast syn::ImplItemConst) {
        self.note(&node.expr);
        visit::visit_impl_item_const(self, node);
    }

    fn visit_item_static(&mut self, node: &'ast syn::ItemStatic) {
        self.note(&node.expr);
        visit::visit_item_static(self, node);
    }

    fn visit_variant(&mut self, node: &'ast syn::Variant) {
        if let Some((_, discriminant)) = &node.discriminant {
            self.note(discriminant);
        }
        visit::visit_variant(self, node);
    }

    fn visit_type_array(&mut self, node: &'ast syn::TypeArray) {
        self.note(&node.len);
        visit::visit_type_array(self, node);
    }

    fn visit_expr_repeat(&mut self, node: &'ast syn::ExprRepeat) {
        self.note(&node.len);
        visit::visit_expr_repeat(self, node);
    }
}

impl Gather<'_, '_> {
    fn record(
        &mut self,
        kind: &'static str,
        separated: bool,
        content: Range<usize>,
        members: Vec<Member>,
    ) {
        self.source.lists.insert(
            content.start,
            List {
                kind,
                separated,
                content,
                members,
            },
        );
    }

    fn offset(&self, at: LineColumn) -> usize {
        offset(self.text, &self.lines, at)
    }

    /// A member: its text from its first token, attributes included, to its
    /// last, the comma after it included when the list is `separated`.
    fn member(&mut self, node: &dyn ToTokens, selectable: bool, separated: bool) -> Member {
        let tokens = node.to_token_stream();
        let span = tokens_span(&tokens);
        let start = self.offset(span.0);
        let mut end = self.offset(span.1);
        if separated {
            let after = &self.text[end..];
            let skipped = after.len() - after.trim_start().len();
            if after[skipped..].starts_with(',') {
                end += skipped + 1;
            }
        }
        let trees = self.trees_of(tokens);
        self.trees.member(start..end, trees, selectable)
    }

    /// `tokens` as the merge compares them: two tokens are one when they print
    /// alike and, for punctuation, join the next token alike. A literal the
    /// reader marked ([`Numbers`]) is a number a fold may write.
    fn trees_of(&mut self, tokens: TokenStream) -> Vec<Tree> {
        tokens
            .into_iter()
            .map(|tree| match tree {
                TokenTree::Group(group) => {
                    let delimiter = match group.delimiter() {
                        Delimiter::Parenthesis => '(',
                        Delimiter::Brace => '{',
                        Delimiter::Bracket => '[',
                        Delimiter::None => ' ',
                    };
                    let content = self.offset(group.span_open().end());
                    let inner = self.trees_of(group.stream());
                    self.trees.group(delimiter, content, inner)
                }
                TokenTree::Punct(punct) => self.trees.token(match punct.spacing() {
                    Spacing::Joint => format!("{}\u{1}", punct.as_char()),
                    Spacing::Alone => punct.as_char().to_string(),
                }),
                TokenTree::Literal(literal) => {
                    let start = self.offset(literal.span().start());
                    match self.numbers.get(&start).cloned() {
                        Some((value, suffix)) => {
                            let end = self.offset(literal.span().end());
                            self.trees
                                .number(literal.to_string(), value, suffix, start..end)
                        }
                        None => self.trees.token(literal.to_string()),
                    }
                }
                other => self.trees.token(other.to_string()),
            })
            .collect()
    }

    fn content_of(&self, delimiters: &proc_macro2::extra::DelimSpan) -> Range<usize> {
        self.offset(delimiters.open().end())..self.offset(delimiters.close().start())
    }
}

/// Where the first token of `tokens` starts and the last ends.
fn tokens_span(tokens: &TokenStream) -> (LineColumn, LineColumn) {
    let mut trees = tokens.clone().into_iter();
    let first = trees.next().map(|tree| tree.span());
    let last = tokens.clone().into_iter().last().map(|tree| tree.span());
    match (first, last) {
        (Some(first), Some(last)) => (first.start(), last.end()),
        _ => {
            let span = tokens.span();
            (span.start(), span.end())
        }
    }
}

impl<'ast> Visit<'ast> for Gather<'_, '_> {
    fn visit_item_impl(&mut self, node: &'ast syn::ItemImpl) {
        let content = self.content_of(&node.brace_token.span);
        let members = node
            .items
            .iter()
            .map(|item| self.member(item, true, false))
            .collect();
        self.record("impl items", false, content, members);
        visit::visit_item_impl(self, node);
    }

    fn visit_item_trait(&mut self, node: &'ast syn::ItemTrait) {
        let content = self.content_of(&node.brace_token.span);
        let members = node
            .items
            .iter()
            .map(|item| self.member(item, true, false))
            .collect();
        self.record("trait items", false, content, members);
        visit::visit_item_trait(self, node);
    }

    fn visit_item_mod(&mut self, node: &'ast syn::ItemMod) {
        if let Some((brace, items)) = &node.content {
            let content = self.content_of(&brace.span);
            let members = items
                .iter()
                .map(|item| self.member(item, true, false))
                .collect();
            self.record("items", false, content, members);
        }
        visit::visit_item_mod(self, node);
    }

    fn visit_item_enum(&mut self, node: &'ast syn::ItemEnum) {
        let content = self.content_of(&node.brace_token.span);
        let members = node
            .variants
            .iter()
            .map(|variant| self.member(variant, true, true))
            .collect();
        self.record("variants", true, content, members);
        visit::visit_item_enum(self, node);
    }

    fn visit_fields_named(&mut self, node: &'ast syn::FieldsNamed) {
        let content = self.content_of(&node.brace_token.span);
        let members = node
            .named
            .iter()
            .map(|field| self.member(field, true, true))
            .collect();
        self.record("fields", true, content, members);
        visit::visit_fields_named(self, node);
    }

    fn visit_block(&mut self, node: &'ast syn::Block) {
        let content = self.content_of(&node.brace_token.span);
        let last = node.stmts.len().saturating_sub(1);
        let members = node
            .stmts
            .iter()
            .enumerate()
            .map(|(index, stmt)| {
                // §9: the value a block ends with is no statement a `#[cfg]`
                // may remove.
                let tail = index == last && matches!(stmt, syn::Stmt::Expr(_, None));
                self.member(stmt, !tail, false)
            })
            .collect();
        self.record("statements", false, content, members);
        visit::visit_block(self, node);
    }

    fn visit_expr_match(&mut self, node: &'ast syn::ExprMatch) {
        let content = self.content_of(&node.brace_token.span);
        let members = node
            .arms
            .iter()
            .map(|arm| self.member(arm, true, true))
            .collect();
        self.record("arms", true, content, members);
        visit::visit_expr_match(self, node);
    }

    fn visit_expr_struct(&mut self, node: &'ast syn::ExprStruct) {
        let content = self.content_of(&node.brace_token.span);
        let members = node
            .fields
            .iter()
            .map(|field| self.member(field, true, true))
            .collect();
        self.record("field values", true, content, members);
        visit::visit_expr_struct(self, node);
    }

    fn visit_expr_array(&mut self, node: &'ast syn::ExprArray) {
        let content = self.content_of(&node.bracket_token.span);
        let members = node
            .elems
            .iter()
            .map(|elem| self.member(elem, true, true))
            .collect();
        self.record("elements", true, content, members);
        visit::visit_expr_array(self, node);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::variant_merge::{merge, merge_folding, VariantSet};

    fn set(variants: &[usize]) -> VariantSet {
        variants.iter().copied().collect()
    }

    /// The selector of a set of variants, spelled by their indices.
    fn spell(holding: &VariantSet, _within: &VariantSet) -> String {
        let names: Vec<String> = holding
            .iter()
            .map(|v| format!("feature = \"v{v}\""))
            .collect();
        if names.len() == 1 {
            names[0].clone()
        } else {
            format!("any({})", names.join(", "))
        }
    }

    fn merged(sources: &[(VariantSet, &str)]) -> String {
        merge(sources, &Rust, &spell).unwrap()
    }

    /// The order of variants named by the features they hold as bits: variant
    /// `v` is below `w` when every bit of `v` is set in `w`.
    fn by_bits(lower: usize, upper: usize) -> bool {
        lower & !upper == 0
    }

    /// `sources` merged with their numbers folded over [`by_bits`], and held,
    /// for each variant, to that variant's source: the build of variant `v` is
    /// the one where `feature = "v<v>"` alone holds, which is how [`spell`]
    /// names it.
    fn folded(sources: &[(VariantSet, &str)]) -> String {
        let text = merge_folding(sources, &Rust, &spell, &by_bits).unwrap();
        let lifted = Rust
            .lift(&text, &|name| name.starts_with('v'))
            .expect("the merged text reads");
        for (set, source) in sources {
            for variant in set {
                let name = format!("v{variant}");
                let answer = |feature: &str| feature.starts_with('v').then(|| feature == name);
                let reference = Rust.reference(source).expect("the source reads");
                assert_eq!(
                    Rust.difference(&lifted, &answer, &reference),
                    None,
                    "the merged text is not variant {variant}'s own in its build:\n{text}"
                );
            }
        }
        text
    }

    /// A row that differs across the variants only in a number is written
    /// once, the number the constant of the least variant and what each
    /// variant above it adds (docs/adr/0234).
    #[test]
    fn a_number_two_variants_write_differently_is_one_expression() {
        let a = "const ROWS: &[Row] = &[\n    Row::new(StateId(1), 4),\n];\n";
        let b = "const ROWS: &[Row] = &[\n    Row::new(StateId(2), 4),\n];\n";
        assert_eq!(
            folded(&[(set(&[0]), a), (set(&[1]), b)]),
            "const ROWS: &[Row] = &[\n    Row::new(StateId(1 + if cfg!(feature = \"v1\") { 1 } else { 0 }), 4),\n];\n"
        );
        // Without the fold the row is written once for each number, each
        // under its selector, as before.
        assert_eq!(
            merged(&[(set(&[0]), a), (set(&[1]), b)]),
            "const ROWS: &[Row] = &[\n    #[cfg(feature = \"v0\")] Row::new(StateId(1), 4),\n    \
             #[cfg(feature = \"v1\")] Row::new(StateId(2), 4),\n];\n"
        );
    }

    /// Rows alike but for numbers are aligned by what the comments over them
    /// name (docs/adr/0234): the row a gated element adds stands alone under
    /// its selector, and each other row is written once, though the variants
    /// write the same tokens for two different rows.
    #[test]
    fn rows_alike_but_for_numbers_are_aligned_by_the_comment_that_names_them() {
        let table = |rows: &[(&str, u8)]| {
            let rows: String = rows
                .iter()
                .map(|(name, id)| {
                    format!(
                        "    // {name}\n    Row::new(StateId({id}), Kind::Atomic, None, None),\n"
                    )
                })
                .collect();
            format!("const ROWS: &[Row] = &[\n{rows}];\n")
        };
        let alone = table(&[("idle", 0), ("closed", 1)]);
        let gated = table(&[("audit", 0), ("idle", 1), ("closed", 2)]);
        let (alone, gated) = (alone.as_str(), gated.as_str());
        let merged = folded(&[(set(&[0]), alone), (set(&[1]), gated)]);
        assert_eq!(merged.matches("Row::new(").count(), 3, "{merged}");
        for row in [
            "#[cfg(feature = \"v1\")] Row::new(StateId(0), Kind::Atomic, None, None),",
            "Row::new(StateId(if cfg!(feature = \"v1\") { 1 } else { 0 }), Kind::Atomic, None, None),",
            "Row::new(StateId(1 + if cfg!(feature = \"v1\") { 1 } else { 0 }), Kind::Atomic, None, None),",
        ] {
            assert!(merged.contains(row), "{row} is not in:\n{merged}");
        }
        // A row a third variant adds where the second adds another stays a
        // row of its own: the two are of two elements, though they stand at one
        // place and differ only in a number.
        let other = table(&[("mirror", 7), ("idle", 1), ("closed", 2)]);
        let merged = folded(&[(set(&[0]), alone), (set(&[1]), gated), (set(&[2]), &other)]);
        assert_eq!(merged.matches("Row::new(").count(), 4, "{merged}");
        assert!(
            merged.contains(
                "#[cfg(feature = \"v2\")] Row::new(StateId(7), Kind::Atomic, None, None),"
            ),
            "{merged}"
        );
        // Comments alike but for the digits they hold name two elements: two
        // transitions written at two places of one state, say. Their rows are
        // not aligned, though they stand at one place and differ in a number.
        let replay = table(&[("idle, transition at 29:5", 1), ("closed", 2)]);
        let mirror = table(&[("idle, transition at 31:5", 2), ("closed", 2)]);
        let merged = folded(&[(set(&[0]), replay.as_str()), (set(&[1]), mirror.as_str())]);
        assert_eq!(merged.matches("Row::new(").count(), 3, "{merged}");
        for (comment, row) in [
            ("// idle, transition at 29:5", "Row::new(StateId(1),"),
            ("// idle, transition at 31:5", "Row::new(StateId(2),"),
        ] {
            let under = merged
                .lines()
                .skip_while(|line| line.trim() != comment)
                .nth(1)
                .unwrap_or_else(|| panic!("no `{comment}` in:\n{merged}"));
            assert!(
                under.contains("#[cfg(") && under.contains(row),
                "{row} is under `{comment}`, under its selector, in:\n{merged}"
            );
        }
    }

    /// Rows of three variants are aligned around the variant that holds the
    /// most of them in their order (docs/adr/0234): two smaller variants that
    /// each leave out another row of it place those rows in no order of their
    /// own, so each row is written once. Red if the variants are aligned in
    /// their own order, where the first two place `b` before `a` and the
    /// third, `a` before `b`, writes one of them twice.
    #[test]
    fn rows_of_many_variants_are_aligned_around_the_one_that_holds_the_most() {
        let table = |rows: &[(&str, u8)]| {
            let rows: String = rows
                .iter()
                .map(|(name, id)| {
                    format!(
                        "    // {name}\n    Row::new(StateId({id}), Kind::Atomic, None, None),\n"
                    )
                })
                .collect();
            format!("const ROWS: &[Row] = &[\n{rows}];\n")
        };
        let without_a = table(&[("b", 1), ("c", 2)]);
        let without_b = table(&[("a", 1), ("c", 2)]);
        let every = table(&[("a", 1), ("b", 2), ("c", 3)]);
        let merged = folded(&[
            (set(&[0]), without_a.as_str()),
            (set(&[1]), without_b.as_str()),
            (set(&[2]), every.as_str()),
        ]);
        assert_eq!(merged.matches("Row::new(").count(), 3, "{merged}");
        for comment in ["// a", "// b", "// c"] {
            assert_eq!(
                merged.lines().filter(|line| line.trim() == comment).count(),
                1,
                "{comment} once in:\n{merged}"
            );
        }
        let at = |comment: &str| merged.find(comment).expect("written");
        assert!(
            at("// a") < at("// b") && at("// b") < at("// c"),
            "{merged}"
        );
    }

    /// Two variants that write a table with the same tokens, whose comments
    /// say its rows are of other elements, write two versions of it: the
    /// merge inside it aligns each row by the comment over it in its own
    /// variant, and not by the row the other variant writes at its place.
    #[test]
    fn a_table_two_variants_write_alike_but_for_what_its_rows_are_is_aligned_by_each() {
        let table = |rows: &[(&str, u8)]| {
            let rows: String = rows
                .iter()
                .map(|(name, id)| {
                    format!(
                        "        // {name}\n        Row::new({id}, Kind::Atomic, None, None),\n"
                    )
                })
                .collect();
            format!("const T: Tables = Tables {{\n    rows: &[\n{rows}    ],\n}};\n")
        };
        let alone = table(&[("idle", 0), ("closed", 1)]);
        let audit = table(&[("audit", 0), ("idle", 1), ("closed", 2)]);
        let mirror = table(&[("idle", 0), ("mirror", 1), ("closed", 2)]);
        let merged = folded(&[
            (set(&[0]), alone.as_str()),
            (set(&[1]), audit.as_str()),
            (set(&[2]), mirror.as_str()),
        ]);
        assert_eq!(merged.matches("Row::new(").count(), 4, "{merged}");
        for row in [
            "#[cfg(feature = \"v1\")] Row::new(0, Kind::Atomic, None, None),",
            "Row::new(if cfg!(feature = \"v1\") { 1 } else { 0 }, Kind::Atomic, None, None),",
            "#[cfg(feature = \"v2\")] Row::new(1, Kind::Atomic, None, None),",
        ] {
            assert!(merged.contains(row), "{row} is not in:\n{merged}");
        }
    }

    /// A number that is an element of an array is enclosed in parentheses: a
    /// selector before `1 + x` would govern `1` alone. A constant of zero is
    /// left out.
    #[test]
    fn a_number_that_is_an_element_is_folded_in_parentheses() {
        let sources = [
            (set(&[0]), "const FIRST: &[u16] = &[0, 0, 2];\n"),
            (set(&[1]), "const FIRST: &[u16] = &[0, 1, 3, 5];\n"),
        ];
        assert_eq!(
            folded(&sources),
            "const FIRST: &[u16] = &[0, (if cfg!(feature = \"v1\") { 1 } else { 0 }), \
             (2 + if cfg!(feature = \"v1\") { 1 } else { 0 }), #[cfg(feature = \"v1\")] 5,];\n"
        );
    }

    /// Over two independent conditions a dense number is its base and a term
    /// for each condition, its coefficient the slots that condition adds; the
    /// Möbius term of the variant holding both is zero and is not written.
    #[test]
    fn a_dense_number_is_its_base_and_a_term_for_each_condition_before_it() {
        let sources = [
            (set(&[0]), "const N: u16 = 10;\n"),
            (set(&[1]), "const N: u16 = 11;\n"),
            (set(&[2]), "const N: u16 = 12;\n"),
            (set(&[3]), "const N: u16 = 13;\n"),
        ];
        assert_eq!(
            folded(&sources),
            "const N: u16 = 10 + if cfg!(any(feature = \"v1\", feature = \"v3\")) { 1 } else { 0 } \
             + if cfg!(any(feature = \"v2\", feature = \"v3\")) { 2 } else { 0 };\n"
        );
    }

    /// A number present under either of two conditions is their inclusion and
    /// exclusion: the term of the variant holding both is subtracted, after
    /// every addition. A constant of zero is left out, and the first term
    /// carries the suffix.
    #[test]
    fn a_number_under_either_of_two_conditions_subtracts_the_variant_holding_both() {
        let row = |n: &str| {
            format!("const N: Row = Row::new({n}, \"a text each variant writes alike, which the alternatives write again\");\n")
        };
        let (zero, one) = (row("0u8"), row("1u8"));
        let sources = [
            (set(&[0]), zero.as_str()),
            (set(&[1]), one.as_str()),
            (set(&[2]), one.as_str()),
            (set(&[3]), one.as_str()),
        ];
        assert_eq!(
            folded(&sources),
            row(
                "if cfg!(any(feature = \"v1\", feature = \"v3\")) { 1u8 } else { 0 } \
                 + if cfg!(any(feature = \"v2\", feature = \"v3\")) { 1 } else { 0 } \
                 - if cfg!(feature = \"v3\") { 1 } else { 0 }"
            )
        );
        // Where the versions under their selectors are shorter than the sum,
        // they are written so.
        let sources = [
            (set(&[0]), "const N: u8 = 0u8;\n"),
            (set(&[1]), "const N: u8 = 1u8;\n"),
            (set(&[2]), "const N: u8 = 1u8;\n"),
            (set(&[3]), "const N: u8 = 1u8;\n"),
        ];
        let merged = folded(&sources);
        assert_eq!(merged.matches("const N").count(), 2, "{merged}");
        assert!(!merged.contains("cfg!("), "{merged}");
    }

    /// Members that differ inside one list and in a number outside it are
    /// written once: the list merged, the number folded.
    #[test]
    fn a_number_outside_a_list_the_members_differ_in_is_folded_beside_it() {
        let a = "const R: Row = Row { at: 1, items: &[A] };\n";
        let b = "const R: Row = Row { at: 2, items: &[A, B] };\n";
        assert_eq!(
            folded(&[(set(&[0]), a), (set(&[1]), b)]),
            "const R: Row = Row { at: 1 + if cfg!(feature = \"v1\") { 1 } else { 0 }, \
             items: &[A, #[cfg(feature = \"v1\")] B,] };\n"
        );
    }

    /// A number in a pattern, where no expression stands, and one an operator
    /// binds, where a sum would need parentheses, are not folded: the members
    /// that differ in them are alternatives.
    #[test]
    fn a_number_no_expression_may_replace_is_left_to_the_selectors() {
        let a = "fn f(n: u8) -> u8 {\n    match n {\n        1 => 0,\n        _ => 1,\n    }\n}\n";
        let b = "fn f(n: u8) -> u8 {\n    match n {\n        2 => 0,\n        _ => 1,\n    }\n}\n";
        assert_eq!(
            folded(&[(set(&[0]), a), (set(&[1]), b)]),
            "fn f(n: u8) -> u8 {\n    match n {\n        #[cfg(feature = \"v0\")] 1 => 0,\n        \
             #[cfg(feature = \"v1\")] 2 => 0,\n        _ => 1,\n    }\n}\n"
        );
        let a = "const N: u8 = X * 3;\n";
        let b = "const N: u8 = X * 4;\n";
        assert_eq!(
            folded(&[(set(&[0]), a), (set(&[1]), b)]),
            "#[cfg(feature = \"v0\")] const N: u8 = X * 3;\n#[cfg(feature = \"v1\")] const N: u8 = X * 4;\n"
        );
    }

    #[test]
    fn a_member_some_variants_write_is_written_under_their_selector() {
        let with = "pub enum State {\n    Idle,\n    Open,\n}\n";
        let without = "pub enum State {\n    Idle,\n}\n";
        assert_eq!(
            merged(&[(set(&[0]), with), (set(&[1]), without)]),
            "pub enum State {\n    Idle,\n    #[cfg(feature = \"v0\")] Open,\n}\n"
        );
    }

    #[test]
    fn members_that_differ_inside_a_body_are_merged_inside_it() {
        let a = "impl P {\n    fn f(&self) {\n        a();\n        // SCE-MAP: d.scxml:3\n        b();\n    }\n}\n";
        let b = "impl P {\n    fn f(&self) {\n        a();\n    }\n}\n";
        assert_eq!(
            merged(&[(set(&[0]), a), (set(&[1]), b)]),
            "impl P {\n    fn f(&self) {\n        a();\n        // SCE-MAP: d.scxml:3\n        #[cfg(feature = \"v0\")] b();\n    }\n}\n"
        );
    }

    #[test]
    fn values_that_differ_are_alternatives_under_their_selectors() {
        let a = "const N: usize = 1;\n";
        let b = "const N: usize = 2;\n";
        assert_eq!(
            merged(&[(set(&[0]), a), (set(&[1]), b)]),
            "#[cfg(feature = \"v0\")] const N: usize = 1;\n#[cfg(feature = \"v1\")] const N: usize = 2;\n"
        );
    }

    #[test]
    fn a_value_a_block_ends_with_moves_the_choice_to_its_member() {
        let a = "fn f() -> u8 {\n    1\n}\n";
        let b = "fn f() -> u8 {\n    2\n}\n";
        assert_eq!(
            merged(&[(set(&[0]), a), (set(&[1]), b)]),
            "#[cfg(feature = \"v0\")] fn f() -> u8 {\n    1\n}\n#[cfg(feature = \"v1\")] fn f() -> u8 {\n    2\n}\n"
        );
    }

    /// A member's tokens are those `syn` prints for its syntax, so two members
    /// are alike exactly when their syntax is, whatever their layout: `1 --1`
    /// and `1 - -1` are one expression, and a member that names another value
    /// or another path is another member.
    #[test]
    fn members_are_alike_exactly_when_their_syntax_is() {
        let mut trees = Interner::default();
        let mut key =
            |text: &'static str| Rust.read(text, &mut trees).unwrap().lists[&0].members[0].key();
        assert_eq!(key("const A : u8 = 1 ;\n"), key("const A: u8 = 1;\n"));
        assert_eq!(
            key("const A: i8 = 1 --1;\n"),
            key("const A: i8 = 1 - -1;\n")
        );
        assert_ne!(key("const A: u8 = 1;\n"), key("const A: u8 = 2;\n"));
        assert_ne!(key("type T = a::b;\n"), key("type T = a::c;\n"));
    }
}

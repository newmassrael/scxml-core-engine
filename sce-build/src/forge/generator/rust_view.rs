// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust codec view (ADR 0049): what `{Codec}View` is made of and the
//! statements that decode one.
//!
//! A decoded `{Codec}<'a>` holds each bounded list inline, as a
//! `BoundedList<E, N, Inline>`,
//! so the record is as large as its lists can be and every move of it copies
//! that. A view holds a list as a `sce_forge_runtime::view::ListView`:
//! the frame from the list's first entry on, how many entries there are, and
//! what a walk needs to read them again. The decode of a view is one scan that
//! decodes every entry once, as the eager decode does, and keeps none of them;
//! so it refuses exactly the frames the eager decode refuses, with the same
//! error, and a walk afterwards cannot fail.
//!
//! The scalars, strings, embedded bodies and variants of a view are decoded by
//! the same statements the eager decode uses, with the view type of the body
//! in place of its eager type. Only the lists differ, and they are here.

use super::rust_table::RUNTIME_TABLE;
use super::*;

/// The Rust spelling of the view of the codec imported as `alias`, where it
/// names a type: `{Type}View`, with the `<'a>` its view carries.
pub(super) fn view_type(imports: &[ImportContext], alias: &str, type_name: &str) -> String {
    format!(
        "{type_name}View{}",
        view_lifetime(import_codec_view_borrowed(imports, alias))
    )
}

/// `<'a>` for a view that carries the lifetime, otherwise nothing.
pub(super) fn view_lifetime(borrowed: bool) -> &'static str {
    if borrowed {
        "<'a>"
    } else {
        ""
    }
}

/// The type of a list field of a view: a `sce_forge_runtime::view::ListView` read by
/// the marker type `walk` ([`list_walk`]), `K` being how many flag inputs an entry's decode
/// takes, held as a list inside the bounds of list field `field` of the codec
/// whose fields are `fields` (`rust_list_bound_args`; docs/adr/0065
/// §6 R2, R7).
///
/// A list of one entry or more that is always present is held as its first
/// entry and the list after it (`NonEmptyListView`), since a view needs a
/// default and a `ListView` of one entry or more has none; a gated one is an
/// `Option` of a `ListView`, whose default is the absent list.
pub(super) fn list_type(
    walk: &str,
    inputs: usize,
    field: &CodecField,
    fields: &[CodecField],
    // The list's law where its entries say an input it hands them
    // (`rust_source::law_type`; docs/adr/0065 §6 R8).
    law: Option<&str>,
) -> String {
    let bounds = super::rust_list_bound_args(field, fields);
    let gated = field.present_if.is_some();
    let list = if !gated && crate::forge::codec_totality::list_least(field) > 0 {
        format!("Bounded<{RUNTIME_CODEC}::NonEmptyListView<'a, {walk}, {inputs}>, {bounds}>")
    } else {
        format!("Bounded<ListView<'a, {walk}, {inputs}>, {bounds}>")
    };
    let list = match law {
        Some(law) => format!("{RUNTIME_CODEC}::Lawful<{list}, {law}>"),
        None => list,
    };
    if gated {
        format!("Option<{list}>")
    } else {
        list
    }
}

/// The name of the marker type that reads the entries of list field `field` of codec `codec`:
/// `{Codec}{Field}Walk`, both in Pascal case.
pub(super) fn walk_name(codec: &str, field: &str) -> String {
    format!(
        "{}{}Walk",
        filters::to_pascal_case(codec.to_string()),
        filters::to_pascal_case(field.to_string())
    )
}

/// The name of the walk a codec's module writes for the lists whose entries are that codec
/// ([`entry_walk_item`]): `{Codec}Walk`, `type_name` being the codec's type name. Every such
/// list names it, whatever the body that holds the list: whether a read is on the build's hot
/// path says where the read is held in place, never what a type is (docs/adr/0140).
pub(super) fn entry_walk_name(type_name: &str) -> String {
    format!("{type_name}Walk")
}

/// The name of the walk the module of a codec whose body is on the build's hot path writes
/// beside [`entry_walk_name`]: `{Codec}HeldWalk`, which reads each entry by its form held in
/// place, the walk the scan of a chain of the codec in a hot body reads by. No list names it as
/// its type, and it is visible to the modules of the set alone (docs/adr/0140).
pub(super) fn entry_held_walk_name(type_name: &str) -> String {
    format!("{type_name}HeldWalk")
}

/// The name of the walk the scan of list field `field` of codec `codec` reads by in the form
/// held in place of a hot body, where the list has a walk of its own ([`walk_name`]):
/// `{Codec}{Field}HeldWalk`, both in Pascal case. No list names it as its type, and it is
/// private to the codec's module (docs/adr/0140).
pub(super) fn held_walk_name(codec: &str, field: &str) -> String {
    format!(
        "{}{}HeldWalk",
        filters::to_pascal_case(codec.to_string()),
        filters::to_pascal_case(field.to_string())
    )
}

/// The name of the hook trait a codec's module writes ([`hook_item`]): `{Codec}Hook`,
/// `type_name` being the codec's type name (docs/adr/0171).
pub(super) fn hook_name(type_name: &str) -> String {
    format!("{type_name}Hook")
}

/// The hook trait of the codec imported as `imp`, as a path a module of the set names it by:
/// through the module of the codec's unit ([`ImportContext::module`]).
pub(super) fn hook_path(imp: &ImportContext) -> String {
    format!("{}::{}", imp.module, hook_name(&imp.type_name))
}

/// `bound`, added to `bounds` where it is not there already.
fn push_once(bounds: &mut Vec<String>, bound: String) {
    if !bounds.contains(&bound) {
        bounds.push(bound);
    }
}

/// What a read of the view of codec `m` hands its hook to (docs/adr/0171), each
/// view at the lifetime `lifetime`: the view of the entry of each of its own
/// chains, as the chain's walk decodes it, and the import of each codec it hands
/// its hook to (an embedded body, an arm of its variant, the entry of a list or
/// of a chain), in the order of its fields and then of its arms.
struct HookReach<'i> {
    /// The entry view of each chain of `m`, a path a module of the set names it
    /// by.
    entries: Vec<String>,
    /// The import of each codec the read hands its hook to.
    children: Vec<&'i ImportContext>,
}

/// [`HookReach`] of the view of `m`, whose imports are `imports`.
fn hook_reach<'i>(m: &CodecModel, imports: &'i [ImportContext], lifetime: &str) -> HookReach<'i> {
    use crate::forge::codec_totality::child_alias;
    let import = |alias: &str| {
        imports
            .iter()
            .find(|i| i.alias == alias && i.kind == "codec")
    };
    let entries = m
        .fields
        .iter()
        .filter(|f| f.is_tlv_chain())
        .filter_map(child_alias)
        .filter_map(import)
        .map(|imp| {
            let held = if import_codec_view_borrowed(imports, &imp.alias) {
                format!("<{lifetime}>")
            } else {
                String::new()
            };
            format!("{}::{}View{held}", imp.module, imp.type_name)
        })
        .collect();
    let arms = m
        .variant
        .iter()
        .flat_map(|v| v.arms.iter().chain(v.default_arm.iter()))
        .map(|arm| arm.body_alias.as_str());
    let children = m
        .fields
        .iter()
        .filter_map(child_alias)
        .chain(arms)
        .filter_map(import)
        .collect();
    HookReach { entries, children }
}

/// The bounds the hook trait of the view of `m` asks for ([`hook_item`]), each
/// once, at the lifetime `lifetime`, as bounds that name no item of `m`'s own
/// module: the `ChainHook` of the entry of each of its chains and the hook
/// trait of each codec its read hands its hook to. A read that names no codec
/// of its own asks its hook for these, and every hook of `m`'s trait is one
/// (docs/adr/0225, D6). `None` where a codec the read hands its hook to is
/// read only in a build with a feature (`import_cfgs`), which the trait asks
/// for through a trait of `m`'s own module.
pub(super) fn hook_bounds(
    m: &CodecModel,
    imports: &[ImportContext],
    import_cfgs: &std::collections::BTreeMap<String, String>,
    lifetime: &str,
) -> Option<Vec<String>> {
    let reach = hook_reach(m, imports, lifetime);
    let mut bounds: Vec<String> = Vec::new();
    for entry in reach.entries {
        push_once(
            &mut bounds,
            format!("{RUNTIME_CODEC}::ChainHook<{lifetime}, {entry}>"),
        );
    }
    for imp in reach.children {
        if import_cfgs.contains_key(&imp.alias) {
            return None;
        }
        push_once(&mut bounds, format!("{}<{lifetime}>", hook_path(imp)));
    }
    Some(bounds)
}

/// The hook trait of the view of codec `m` (docs/adr/0171): `{Codec}Hook<'f>`, what a read
/// of the view from a frame of the lifetime `'f` asks of the hook it shows each chain entry
/// to. It is a `sce_forge_runtime::records::ChainHook` of the entry of each chain
/// of `m`, as the chain's walk decodes it, and the hook trait of each codec the read hands its
/// hook to: an embedded body, an arm of the variant, the entry of a list or of a chain. Each
/// bound is asked once. It is implemented for every type that is all of them, `()` among
/// them, so a consumer names it and implements the `ChainHook`s it asks for. A codec that
/// reaches no chain asks for nothing.
///
/// A codec read only in a build with a feature (an arm that names one, docs/adr/0072,
/// `import_cfgs`) cannot be asked for by a supertrait, since an attribute does not go on
/// one: it is asked for through a trait of its own, `{Codec}GatedHook{i}<'f>`, which asks for
/// nothing in a build without the feature, as the storage trait asks for such an arm's.
///
/// Where the view is a table of its build (`tabled`, docs/adr/0180, D4), its table shows each
/// chain entry it reads as an entry of a type its key names, and the trait answers for it
/// ([`table_answers`]): the `ChainHook` of each entry type of the codec's own chains, then the
/// hook trait of each codec it hands its hook to, the trait of a feature's codec answering
/// nothing in a build without the feature. `{Codec}TableHook` ([`table_hook_name`]) is the
/// runtime's `TableHook` of a hook of the trait, which the table's read is handed.
///
/// The trait, the methods by which it answers and `{Codec}TableHook` are the same items in
/// every build, whichever codecs it names hot or keeps printed, since no public type depends
/// on the build's lists (docs/adr/0180, D2): where the view is no table of its build, no
/// table shows an entry of its own chains, and the trait answers for the codecs it hands its
/// hook to alone.
pub(super) fn hook_item(
    m: &CodecModel,
    imports: &[ImportContext],
    import_cfgs: &std::collections::BTreeMap<String, String>,
    tabled: bool,
) -> String {
    let type_name = filters::to_pascal_case(m.name.clone());
    let name = hook_name(&type_name);
    let reach = hook_reach(m, imports, "'f");
    let mut bounds: Vec<String> = Vec::new();
    // The entries of the codec's own chains, each as its walk decodes it, and
    // the hook trait of each codec the read hands its hook to, which the
    // table's answers ask in turn.
    let mut entries: Vec<String> = Vec::new();
    let mut children: Vec<String> = Vec::new();
    for entry in reach.entries {
        push_once(
            &mut bounds,
            format!("{RUNTIME_CODEC}::ChainHook<'f, {entry}>"),
        );
        push_once(&mut entries, entry);
    }
    // Every codec the read hands its hook to.
    let mut gated_aliases: Vec<&str> = Vec::new();
    let mut gated = String::new();
    for imp in reach.children {
        let child = format!("{}<'f>", hook_path(imp));
        let Some(cfg) = import_cfgs.get(&imp.alias) else {
            push_once(&mut bounds, child.clone());
            push_once(&mut children, child);
            continue;
        };
        if gated_aliases.contains(&imp.alias.as_str()) {
            continue;
        }
        let helper = format!("{type_name}GatedHook{}", gated_aliases.len());
        gated_aliases.push(&imp.alias);
        let cfg_off = cfg
            .strip_prefix("#[cfg(")
            .and_then(|c| c.strip_suffix(")]"))
            .map(|c| format!("#[cfg(not({c}))]"))
            .expect("a build feature's cfg is an attribute #[cfg(..)]");
        let on = format!(
            " {{
{}}}",
            table_answers(&[], std::slice::from_ref(&child))
        );
        let off = format!(
            " {{
{}}}",
            table_answers(&[], &[])
        );
        gated.push_str(&format!(
            "{cfg}\n\
             #[allow(dead_code)]\n\
             pub trait {helper}<'f>: {child}{on}\n\
             \n\
             {cfg}\n\
             impl<'f, H: ?Sized + {child}> {helper}<'f> for H {{}}\n\
             \n\
             {cfg_off}\n\
             #[allow(dead_code)]\n\
             pub trait {helper}<'f>{off}\n\
             \n\
             {cfg_off}\n\
             impl<'f, H: ?Sized> {helper}<'f> for H {{}}\n\
             \n"
        ));
        let helper = format!("{helper}<'f>");
        push_once(&mut bounds, helper.clone());
        push_once(&mut children, helper);
    }
    let (supertraits, where_clause) = if bounds.is_empty() {
        (String::new(), String::new())
    } else {
        let all = bounds.join(" + ");
        (format!(": {all}"), format!(" where H: {all}"))
    };
    // A view no table of its build reads shows no entry of its own chains, so
    // its trait answers none of them, and names no table of the entries'; the
    // codecs it hands its hook to answer for theirs in every build.
    let own: &[String] = if tabled { &entries } else { &[] };
    let adapter = table_hook_name(&type_name);
    format!(
        "{gated}\
         /// What a read of `{type_name}View` asks of the hook it shows each chain entry to\n\
         /// (docs/adr/0171): a `ChainHook` of the entry of every chain the read reaches, this\n\
         /// codec's and those of every codec it reads. Every type that is all of them is one,\n\
         /// `()` among them. The view's table shows each entry it reads to the `ChainHook` of\n\
         /// the entry's type, which the trait answers (docs/adr/0180, D4).\n\
         #[allow(dead_code)]\n\
         pub trait {name}<'f>{supertraits} {{\n\
         {answers}\
         }}\n\
         \n\
         impl<'f, H: ?Sized> {name}<'f> for H{where_clause} {{}}\n\
         \n\
         /// A `{name}` as the hook the table of `{type_name}View` shows each chain entry to\n\
         /// (docs/adr/0180, D4): each entry is shown to the `ChainHook` of its type, as the\n\
         /// printed read shows it, and judged by what its chain admits where that hook reads\n\
         /// as a participant.\n\
         #[allow(dead_code)]\n\
         pub struct {adapter}<'h, H: ?Sized>(pub &'h mut H);\n\
         \n\
         impl<'f, H: ?Sized + {name}<'f>> {RUNTIME_TABLE}::TableHook<'f> for {adapter}<'_, H> {{\n    \
             fn admits(&self, entry: &'static {RUNTIME_TABLE}::TableKey) -> bool {{\n        \
                 <H as {name}<'f>>::table_admits(self.0, entry).unwrap_or(true)\n    \
             }}\n\
         \n    \
             fn entry(\n        \
                 &mut self,\n        \
                 site: {RUNTIME_CODEC}::ChainSite,\n        \
                 bytes: &'f [u8],\n        \
                 entry: {RUNTIME_TABLE}::ShownEntry<'_, 'f>,\n    \
             ) -> Result<(), {RUNTIME_CODEC}::EntryRefused> {{\n        \
                 <H as {name}<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))\n    \
             }}\n\
         \n    \
             fn admission(\n        \
                 &self,\n        \
                 entry: &'static {RUNTIME_TABLE}::TableKey,\n        \
                 site: {RUNTIME_CODEC}::ChainSite,\n    \
             ) -> &'static {RUNTIME_CODEC}::AdmissionSet {{\n        \
                 <H as {name}<'f>>::table_admission(self.0, entry, site)\n            \
                     .unwrap_or(&{RUNTIME_CODEC}::AdmissionSet::DOCUMENT)\n    \
             }}\n\
         \n    \
             fn refused(\n        \
                 &mut self,\n        \
                 entry: &'static {RUNTIME_TABLE}::TableKey,\n        \
                 site: {RUNTIME_CODEC}::ChainSite,\n        \
                 refused: {RUNTIME_CODEC}::RefusedEntry,\n    \
             ) {{\n        \
                 <H as {name}<'f>>::table_refused(self.0, entry, site, refused);\n    \
             }}\n\
         }}\n",
        answers = table_answers(own, &children),
    )
}

/// The name of the hook a view's table read is handed ([`hook_item`]):
/// `{Codec}TableHook`, `type_name` being the codec's type name.
pub(super) fn table_hook_name(type_name: &str) -> String {
    format!("{type_name}TableHook")
}

/// The methods by which a hook trait answers a view's table for the entries it
/// shows (docs/adr/0180, D4): the `ChainHook` of each of `entries`, the entry
/// types of the codec's own chains, first, then each hook trait of
/// `children`, the codecs the read hands its hook to; `None` for an entry of
/// a type none of them holds.
fn table_answers(entries: &[String], children: &[String]) -> String {
    let used = !(entries.is_empty() && children.is_empty());
    let (entry, site, bytes, refused) = if used {
        ("entry", "site", "bytes", "refused")
    } else {
        ("_entry", "_site", "_bytes", "_refused")
    };
    let mut admits = String::new();
    let mut shows = String::new();
    let mut sets = String::new();
    let mut refusals = String::new();
    for e in entries {
        sets.push_str(&format!(
            "        if {entry} == <{e} as {RUNTIME_TABLE}::TableType>::TABLE.key() {{\n            \
                 return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {e}>>::admission(self, {site}));\n        \
             }}\n"
        ));
        refusals.push_str(&format!(
            "        if {entry} == <{e} as {RUNTIME_TABLE}::TableType>::TABLE.key() {{\n            \
                 <Self as {RUNTIME_CODEC}::ChainHook<'f, {e}>>::refused(self, {site}, {refused});\n            \
                 return true;\n        \
             }}\n"
        ));
        admits.push_str(&format!(
            "        if {entry} == <{e} as {RUNTIME_TABLE}::TableType>::TABLE.key() {{\n            \
                 return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {e}>>::ADMITS);\n        \
             }}\n"
        ));
        shows.push_str(&format!(
            "        if let Some(shown) = {entry}.as_view::<{e}>() {{\n            \
                 return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {e}>>::entry(\n                \
                     self, {site}, shown, {bytes},\n            \
                 ));\n        \
             }}\n"
        ));
    }
    for c in children {
        sets.push_str(&format!(
            "        if let Some(set) = <Self as {c}>::table_admission(self, {entry}, {site}) {{\n            \
                 return Some(set);\n        \
             }}\n"
        ));
        admits.push_str(&format!(
            "        if let Some(admits) = <Self as {c}>::table_admits(self, {entry}) {{\n            \
                 return Some(admits);\n        \
             }}\n"
        ));
        shows.push_str(&format!(
            "        if let Some(shown) = <Self as {c}>::show_table_entry(self, {site}, {bytes}, {entry}) {{\n            \
                 return Some(shown);\n        \
             }}\n"
        ));
    }
    // An entry of no own chain's type is handed to each hook trait of
    // `children` in turn until one takes it: one expression of their
    // answers, false where there are none.
    let handed = if children.is_empty() {
        "false".to_string()
    } else {
        children
            .iter()
            .map(|c| format!("<Self as {c}>::table_refused(self, {entry}, {site}, {refused})"))
            .collect::<Vec<_>>()
            .join("\n            || ")
    };
    format!(
        "    /// Whether the `ChainHook` of the type of `entry`, an entry the view's table\n    \
             /// reads, judges the entries of a chain by what it admits; `None` for an entry\n    \
             /// of a type no chain the read reaches holds.\n    \
             #[doc(hidden)]\n    \
             fn table_admits(&self, {entry}: &'static {RUNTIME_TABLE}::TableKey) -> Option<bool> {{\n\
         {admits}        None\n    \
             }}\n\
         \n    \
             /// Show `entry`, an entry of the chain `site` the view's table read, to the\n    \
             /// `ChainHook` of its type; `None` for an entry of a type no chain the read\n    \
             /// reaches holds.\n    \
             #[doc(hidden)]\n    \
             fn show_table_entry(\n        \
                 &mut self,\n        \
                 {site}: {RUNTIME_CODEC}::ChainSite,\n        \
                 {bytes}: &'f [u8],\n        \
                 {entry}: {RUNTIME_TABLE}::ShownEntry<'_, 'f>,\n    \
             ) -> Option<Result<(), {RUNTIME_CODEC}::EntryRefused>> {{\n\
         {shows}        None\n    \
             }}\n\
         \n    \
             /// The set of rules the `ChainHook` of the type of `entry` judges the entries\n    \
             /// of the chain `site` by (docs/adr/0199, D1); `None` for an entry of a type no\n    \
             /// chain the read reaches holds.\n    \
             #[doc(hidden)]\n    \
             fn table_admission(\n        \
                 &self,\n        \
                 {entry}: &'static {RUNTIME_TABLE}::TableKey,\n        \
                 {site}: {RUNTIME_CODEC}::ChainSite,\n    \
             ) -> Option<&'static {RUNTIME_CODEC}::AdmissionSet> {{\n\
         {sets}        None\n    \
             }}\n\
         \n    \
             /// Hand `refused`, the entry of the chain `site` its admission refused, to the\n    \
             /// `ChainHook` of the type of `entry` (docs/adr/0199, D5); false for an entry of\n    \
             /// a type no chain the read reaches holds.\n    \
             #[doc(hidden)]\n    \
             fn table_refused(\n        \
                 &mut self,\n        \
                 {entry}: &'static {RUNTIME_TABLE}::TableKey,\n        \
                 {site}: {RUNTIME_CODEC}::ChainSite,\n        \
                 {refused}: {RUNTIME_CODEC}::RefusedEntry,\n    \
             ) -> bool {{\n\
         {refusals}        {handed}\n    \
             }}\n"
    )
}

/// How one list of a view reads its entries: the marker type its field names, and the item
/// that stands for it in the parent's module.
pub(super) struct ListWalkOf {
    /// The type the list's field names as its `W` ([`list_type`]): the same whatever the
    /// site that holds the list (docs/adr/0140).
    pub ty: String,
    /// The definition of the list's own marker type, or the alias that keeps its name for the
    /// walk it shares.
    pub item: String,
}

/// The walk a body's scan of a chain reads its entries by (`walk_chain`, docs/adr/0136), and
/// the item that defines it where the parent's module writes it ([`scan_walk`]).
pub(super) struct ScanWalk {
    /// The walk, as a path the scan names.
    pub name: String,
    /// The definition of the walk, where the parent's module writes it: a walk held in place
    /// of a list with a walk of its own. `None` where the walk is the list's own, or the
    /// one its entry's module writes.
    pub item: Option<String>,
}

/// The import whose module's walk list field `f` of codec `m` reads its entries by
/// ([`entry_walk_item`]), or `None` where the list has a walk of its own ([`walk_item`]).
///
/// A list that carries nothing from one entry to the next (a chain with no
/// `<sce:entry-flag-bind>`, or a repeat) and hands its entry every input the entry declares
/// ([`list_entry_thread_args`]) reads an entry exactly as every other such list of the same
/// entry does: the entry's view decoded with the inputs in the order the entry declares them.
/// A list that carries a value, or whose entry takes its tag from its caller (whose module
/// writes no such walk), has a walk of its own.
///
/// It is the one answer to how a list reads its entries: [`list_walk`] prints the list's walk
/// by it.
pub(super) fn shared_entry_walk<'i>(
    f: &CodecField,
    m: &CodecModel,
    imports: &'i [ImportContext],
) -> Option<&'i ImportContext> {
    if !(f.is_repeat() || f.is_tlv_chain()) {
        return None;
    }
    let alias = crate::forge::codec_totality::child_alias(f)?;
    let imp = imports.iter().find(|i| i.alias == alias)?;
    let carries = matches!(
        &f.bit_size,
        BitSize::TlvChain { entry_binds, .. } if !entry_binds.is_empty()
    );
    let inputs = list_entry_thread_args(f, Some(imp), m, crate::generator::Language::Rust)
        .inputs
        .len();
    (!carries && !imp.codec_variant_is_caller_tag && imp.codec_flag_inputs.len() == inputs)
        .then_some(imp)
}

/// A use line a view's unit may print, and the names it brings in. The module
/// of a set's shared bodies prints those of the codecs that print its items
/// (docs/adr/0225, D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct NamedUse {
    /// The `#[cfg]` that gates the line where one gates its import; empty where none does.
    pub(crate) gate: String,
    /// The path the names are brought in from.
    pub(crate) path: String,
    /// The names, each one the unit's code names bare where it needs it.
    pub(crate) names: Vec<String>,
}

impl NamedUse {
    /// The line that brings in `names` from [`Self::path`], under [`Self::gate`].
    fn line(&self, names: &[&str]) -> String {
        let names = match names {
            [one] => (*one).to_string(),
            _ => format!("{{{}}}", names.join(", ")),
        };
        let stmt = format!("use {}::{names};", self.path);
        if self.gate.is_empty() {
            stmt
        } else {
            format!("{}\n{stmt}", self.gate)
        }
    }

    /// The line as a unit prints it, bringing in every name.
    pub(super) fn stmt(&self) -> String {
        let all: Vec<&str> = self.names.iter().map(String::as_str).collect();
        self.line(&all)
    }
}

/// `text`, a rendered unit, with each line of `uses` ([`NamedUse::stmt`]) bringing
/// in the names its code names bare, a whole word that is no field or path
/// segment ([`crate::filters::names_word`]), once, and removed where it names
/// none of them (an import a unit does not name is an unused import, refused
/// under `-D warnings`). What a unit imports is read off what it names, so a
/// form of it that prints less, a view its table reads, which prints no read of
/// its lists, imports less. A comment names nothing, and an import names
/// nothing either: the line that brings a name in is no use of it.
pub(super) fn keep_named_uses(text: String, uses: &[NamedUse]) -> String {
    if uses.is_empty() {
        return text;
    }
    let code = naming_code(&text);
    let mut kept = text;
    let mut printed = std::collections::BTreeSet::new();
    for named in uses {
        let stmt = named.stmt();
        let used: Vec<&str> = named
            .names
            .iter()
            .map(String::as_str)
            .filter(|name| crate::filters::names_word(&code, name))
            .collect();
        let line = if used.is_empty() || printed.contains(&stmt) {
            String::new()
        } else if used.len() == named.names.len() {
            printed.insert(stmt);
            continue;
        } else {
            format!("{}\n", named.line(&used))
        };
        kept = kept.replacen(&format!("{stmt}\n"), &line, 1);
    }
    kept
}

/// The lines of the rendered unit `text` that may name a name: neither a
/// comment nor an import, whatever its visibility and however many lines it
/// takes up to its `;`.
pub(crate) fn naming_code(text: &str) -> String {
    let mut code = Vec::new();
    let mut in_import = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        if !in_import {
            let item = match trimmed.strip_prefix("pub") {
                Some(rest) if rest.starts_with('(') => rest
                    .split_once(')')
                    .map_or("", |(_, item)| item.trim_start()),
                Some(rest) if rest.starts_with(' ') => rest.trim_start(),
                _ => trimmed,
            };
            in_import = item.starts_with("use ");
        }
        if in_import {
            in_import = !trimmed.trim_end().ends_with(';');
        } else if !trimmed.starts_with("//") {
            code.push(line);
        }
    }
    code.join("\n")
}

/// A list of a view, as [`list_walk`] prints how it reads its entries.
pub(super) struct WalkedList<'a> {
    /// The document name of the codec that holds the list.
    pub codec: &'a str,
    /// The list field's id.
    pub field: &'a str,
    /// The entry's view as a path for a call (`{Entry}View`), as [`walk_item`] takes it.
    pub entry: &'a str,
    /// The entry's view as a type, with the lifetime `'b` where it carries one.
    pub entry_ty: &'a str,
    /// The import whose module's walk the list reads by ([`shared_entry_walk`]).
    pub shared: Option<&'a ImportContext>,
    /// The entry's hook trait as a path ([`hook_path`]), which a walk of the list
    /// with a hook asks its hook to be (docs/adr/0171).
    pub hook: &'a str,
    /// How many flag inputs the entry's decode takes.
    pub inputs: usize,
    /// How the values the list carries are rewritten from the entry just read, as
    /// [`walk_item`] takes them.
    pub advance: &'a [String],
}

/// How `list` reads its entries.
///
/// A list that reads by its entry's walk names the one walk the entry's module writes
/// ([`entry_walk_item`]), so a program that walks lists of one entry from several codecs holds
/// one walk and not one per list. Its own name, `{Codec}{Field}Walk`, stays as an alias of
/// that walk, so a consumer that named it names the same type. Any other list has a walk of
/// its own. Either reads each entry by its entry point, whatever the body that holds the list
/// (docs/adr/0140): a walk is a read a consumer makes of the list after the frame is read, and
/// no read of the body it is made of.
pub(super) fn list_walk(list: &WalkedList<'_>) -> ListWalkOf {
    let WalkedList {
        codec,
        field,
        entry,
        entry_ty,
        shared,
        hook,
        inputs,
        advance,
    } = *list;
    let own = walk_name(codec, field);
    match shared {
        Some(imp) => {
            let ty = format!(
                "super::{}::{}",
                imp.namespace,
                entry_walk_name(&imp.type_name)
            );
            ListWalkOf {
                item: format!(
                    "/// How `{field}` reads its entries: the walk of every list of `{entry}` that\n\
                     /// carries nothing from one entry to the next.\n\
                     #[allow(dead_code)]\n\
                     pub type {own} = {ty};\n"
                ),
                ty,
            }
        }
        None => ListWalkOf {
            item: walk_item(&EntryWalk {
                walk: &own,
                entry,
                entry_ty,
                hook,
                inputs,
                advance,
            }),
            ty: own,
        },
    }
}

/// The walk the scan of the chain `list` reads its entries by in a body read at `site`
/// (docs/adr/0140). At a cold site, an entry point's, it is the list's walk
/// ([`list_walk`]), which reads each entry by its entry point. At a hot one it reads each
/// entry by its form held in place, as every read of a hot body does: the walk held in place
/// the entry's module writes ([`entry_held_walk_name`]) where the list shares its entry's
/// walk, the entry of a hot body being hot; and where the list has a walk of its own, one the
/// parent's module writes beside it ([`held_walk_name`]), which carries from one entry to the
/// next what the list's walk carries, by that walk's own `advance`.
pub(super) fn scan_walk(list: &WalkedList<'_>, site: ReadSite) -> ScanWalk {
    let WalkedList {
        codec,
        field,
        entry,
        entry_ty,
        shared,
        hook,
        inputs,
        ..
    } = *list;
    match (site, shared) {
        (ReadSite::Entry | ReadSite::Cold, _) => ScanWalk {
            name: list_walk(list).ty,
            item: None,
        },
        (ReadSite::Hot, Some(imp)) => ScanWalk {
            name: format!(
                "super::{}::{}",
                imp.namespace,
                entry_held_walk_name(&imp.type_name)
            ),
            item: None,
        },
        (ReadSite::Hot, None) => {
            let held = held_walk_name(codec, field);
            let item = held_walk_item(&HeldWalk {
                held: &held,
                walk: &walk_name(codec, field),
                entry,
                entry_ty,
                hook,
                inputs,
                vis: "",
            });
            ScanWalk {
                name: held,
                item: Some(item),
            }
        }
    }
}

/// The walk a codec's module writes for every list whose entries are that codec and that
/// carries nothing from one entry to the next ([`list_walk`]): `{Codec}Walk`, whose entry is
/// the codec's view, read with the `inputs` flag inputs the codec declares. `struct_name` is
/// the codec's type name and `view_borrowed` whether its view carries a lifetime.
///
/// Every such list names this one walk, whatever the body that holds it, and it reads each
/// entry by its entry point: a walk is a read a consumer makes of a list after the frame is
/// read, and no read of a hot body (docs/adr/0140). A codec whose body is read on the build's
/// hot path (`hot`) writes beside it `{Codec}HeldWalk` ([`entry_held_walk_name`]), which
/// reads each entry by its form held in place: the walk the scan of a chain of the codec in a
/// hot body reads by ([`scan_walk`]). No list names it, so it is visible to the modules of the
/// set alone.
pub(super) fn entry_walk_item(
    struct_name: &str,
    view_borrowed: bool,
    inputs: usize,
    hot: bool,
) -> String {
    let entry = format!("{struct_name}View");
    let entry_ty = if view_borrowed {
        format!("{entry}<'b>")
    } else {
        entry.clone()
    };
    let walk = entry_walk_name(struct_name);
    let hook = hook_name(struct_name);
    let shared = format!(
        "/// How a list of `{struct_name}` reads its entries when it carries nothing from one\n\
         /// entry to the next: one walk for every such list of every codec.\n\
         {}",
        walk_item(&EntryWalk {
            walk: &walk,
            entry: &entry,
            entry_ty: &entry_ty,
            hook: &hook,
            inputs,
            advance: &[],
        })
    );
    if !hot {
        return shared;
    }
    format!(
        "{shared}\n\
         /// How the scan of a chain of `{struct_name}` in a body on the build's hot path reads\n\
         /// its entries: each by its form held in place, where the walk of its lists reads each\n\
         /// by its entry point (docs/adr/0140). No list names it as its type.\n\
         {}",
        held_walk_item(&HeldWalk {
            held: &entry_held_walk_name(struct_name),
            walk: &walk,
            entry: &entry,
            entry_ty: &entry_ty,
            hook: &hook,
            inputs,
            vis: "pub(super) ",
        })
    )
}

/// A walk a module writes, as [`walk_item`] prints it.
struct EntryWalk<'a> {
    /// The walk's name.
    walk: &'a str,
    /// The entry's view as a path for a call (`{Entry}View`).
    entry: &'a str,
    /// The entry's view as a type, with the lifetime `'b` where it carries one.
    entry_ty: &'a str,
    /// The entry's hook trait as a path ([`hook_path`]), which the walk with a hook
    /// asks its hook to be (docs/adr/0171).
    hook: &'a str,
    /// How many flag inputs the entry's decode takes, each handed over from `args` by
    /// position.
    inputs: usize,
    /// The statements that rewrite the carried values from `_e`, the entry just read,
    /// into `_s`.
    advance: &'a [String],
}

/// The marker type of one list and how it reads an entry
/// (`sce_forge_runtime::view::ListWalk`): the item a view's list names by type, in
/// place of the two function pointers it used to hold.
///
/// Function pointers over the lifetime of the bytes (`fn(&mut SceCursor<'a>, ..)`) made the list
/// invariant in that lifetime, so a view decoded from a long-lived buffer could not be lent for a
/// shorter time. The entry is `Entry<'b>` for the reader's `'b` here, as a generic associated type
/// says and a function pointer cannot. The read is the entry view's total read (docs/adr/0128),
/// inlined into the walk, so a walk tests no refusal field by field. A walk of the list reads
/// each entry with `()`, so it shows no entry again; the scan of a chain reads its entries
/// through the walk with the view's hook (`walk_chain`, docs/adr/0136), by
/// `sce_forge_runtime::view::ListWalkWith`, implemented for every hook that is
/// the entry's hook trait (docs/adr/0171), which it hands the entry's read (docs/adr/0130). The
/// walk calls the entry's entry point, whatever the body that holds the list (docs/adr/0140).
fn walk_item(of: &EntryWalk<'_>) -> String {
    let EntryWalk {
        walk,
        entry,
        entry_ty,
        hook,
        inputs,
        advance,
    } = *of;
    let call_args: String = (0..inputs).map(|i| format!(", _a[{i}]")).collect();
    let advance = advance.join(" ");
    format!(
        "#[allow(dead_code)]\n\
         pub struct {walk};\n\
         \n\
         impl {RUNTIME_CODEC}::ListWalk<{inputs}> for {walk} {{\n    \
             type Entry<'b> = {entry_ty};\n\
         \n    \
             #[inline(always)]\n    \
             fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; {inputs}]) -> Self::Entry<'b> {{\n        \
                 {entry}::read_with(_r{call_args}, &mut ())\n    \
             }}\n\
         \n    \
             fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; {inputs}]) {{ {advance} }}\n\
         }}\n\
         \n\
         impl<'f, H: {hook}<'f>> {RUNTIME_CODEC}::ListWalkWith<'f, H, {inputs}> for {walk} {{\n    \
             #[inline(always)]\n    \
             fn read_with(_r: &mut SceReader<'f>, _a: &[u8; {inputs}], _h: &mut H) -> Self::Entry<'f> {{\n        \
                 {entry}::read_with(_r{call_args}, _h)\n    \
             }}\n\
         }}\n"
    )
}

/// A walk held in place, as [`held_walk_item`] prints it.
struct HeldWalk<'a> {
    /// The walk's name.
    held: &'a str,
    /// The walk it holds in place, whose `advance` it carries by.
    walk: &'a str,
    /// The entry's view as a path for a call, as [`walk_item`] takes it.
    entry: &'a str,
    /// The entry's view as a type, as [`walk_item`] takes it.
    entry_ty: &'a str,
    /// The entry's hook trait as a path, as [`walk_item`] takes it.
    hook: &'a str,
    /// How many flag inputs the entry's decode takes.
    inputs: usize,
    /// The walk's visibility with the space after it: `pub(super) ` for the walk an entry's
    /// module writes for the modules of the set, nothing for one its own module alone reads.
    vis: &'a str,
}

/// The walk `of.walk` held in place (docs/adr/0140): the same entry, read by its form held in
/// place, `read_with_inline`, and carried from one entry to the next by that walk's own
/// `advance`, so the two walks of one list carry by one text. The walk a hot body's scan of a
/// chain reads by ([`scan_walk`]), with the view's hook as [`walk_item`]'s is; no list names it.
fn held_walk_item(of: &HeldWalk<'_>) -> String {
    let HeldWalk {
        held,
        walk,
        entry,
        entry_ty,
        hook,
        inputs,
        vis,
    } = *of;
    let held_form = ReadSite::Hot.suffix();
    let call_args: String = (0..inputs).map(|i| format!(", _a[{i}]")).collect();
    format!(
        "#[allow(dead_code)]\n\
         {vis}struct {held};\n\
         \n\
         impl {RUNTIME_CODEC}::ListWalk<{inputs}> for {held} {{\n    \
             type Entry<'b> = {entry_ty};\n\
         \n    \
             #[inline(always)]\n    \
             fn read<'b>(_r: &mut SceReader<'b>, _a: &[u8; {inputs}]) -> Self::Entry<'b> {{\n        \
                 {entry}::read_with{held_form}(_r{call_args}, &mut ())\n    \
             }}\n\
         \n    \
             #[inline(always)]\n    \
             fn advance(_e: &Self::Entry<'_>, _s: &mut [u8; {inputs}]) {{\n        \
                 <{walk} as {RUNTIME_CODEC}::ListWalk<{inputs}>>::advance(_e, _s)\n    \
             }}\n\
         }}\n\
         \n\
         impl<'f, H: {hook}<'f>> {RUNTIME_CODEC}::ListWalkWith<'f, H, {inputs}> for {held} {{\n    \
             #[inline(always)]\n    \
             fn read_with(_r: &mut SceReader<'f>, _a: &[u8; {inputs}], _h: &mut H) -> Self::Entry<'f> {{\n        \
                 {entry}::read_with{held_form}(_r{call_args}, _h)\n    \
             }}\n\
         }}\n"
    )
}

/// One list of a view, as the scan that reads it needs it.
pub(super) struct ViewList<'a> {
    pub field: &'a CodecField,
    pub fields: &'a [CodecField],
    /// The entry's view, as a path for a call (`{Entry}View`).
    pub entry: &'a str,
    /// What each entry's `decode` is handed after the cursor, one by one and
    /// joined (see [`EmbedThreadArgs`]).
    pub inputs: &'a [ThreadInput],
    pub decode_arg: &'a str,
    /// The law the list is held to and the start it is held from
    /// (docs/adr/0065 §6 R8), `None` for a list with no law.
    pub law: Option<ViewLaw<'a>>,
    /// Where the body that holds the list reads its entries: a scan of a list
    /// a body on the build's hot path holds reads each entry by its form held
    /// in place (docs/adr/0140).
    pub site: ReadSite,
}

/// The law a list of a view is held to: judged by the scan as it reads each
/// entry, so the list is made from that judgement and not read again
/// (`Judging`, docs/adr/0065 §6 R8).
#[derive(Debug, Clone, Copy)]
pub(super) struct ViewLaw<'a> {
    /// The law's type (`rust_source::law_type`).
    pub ty: &'a str,
    /// The start the list is held to it from (`rust_law_start`).
    pub start: &'a str,
}

impl<'a> ViewLaw<'a> {
    /// The law of a list from its type and its start, each `None` for a list
    /// with no law; a list has both or neither.
    pub fn of(ty: Option<&'a str>, start: Option<&'a str>) -> Option<Self> {
        match (ty, start) {
            (Some(ty), Some(start)) => Some(Self { ty, start }),
            (None, None) => None,
            _ => unreachable!("a list's law has a type exactly where it has a start"),
        }
    }
}

impl ViewList<'_> {
    /// What the scan opens with where the list has a law: the judgement it
    /// hands each entry it counts, from the list's start.
    fn judging(&self) -> String {
        match self.law {
            Some(law) => format!(
                "let mut _law = {RUNTIME_CODEC}::Judging::<{ty}, _>::new({start});\n            ",
                ty = law.ty,
                start = law.start,
            ),
            None => String::new(),
        }
    }

    /// Whether the list is held as its first entry and the list after it: an
    /// always-present list of one entry or more (`list_type`), whose scan
    /// keeps the first entry it reads ([`Self::build`]).
    fn headed(&self) -> bool {
        self.field.present_if.is_none() && crate::forge::codec_totality::list_least(self.field) > 0
    }

    /// What the scan of a list held as its first entry and the list after it
    /// opens with ([`Self::headed`]): the first entry it keeps, none before it
    /// reads one, and for a repeat, whose scan is its own lines, where that
    /// entry ends; a chain's scan answers where ([`tlv_chain_decode_stmt`]).
    fn keeping_first(&self) -> &'static str {
        if !self.headed() {
            ""
        } else if self.field.is_tlv_chain() {
            "let mut _first = None;\n            "
        } else {
            "let mut _first = None;\n            let mut _first_end = 0;\n            "
        }
    }

    /// What the runtime's scan of a chain hands each entry it counts to: the
    /// law's judgement as the trait object the scan takes, and none where the
    /// list has no law (docs/adr/0195).
    fn judge(&self) -> &'static str {
        if self.law.is_some() {
            "Some(&mut _law)"
        } else {
            "None"
        }
    }

    fn id(&self) -> String {
        codec_field_decode_local(&self.field.id, crate::generator::Language::Rust)
    }

    /// The values a walk of the list starts with, joined: what the parent fixes
    /// for every entry, and 0 for what a chain carries from one entry to the
    /// next, which is 0 before the first entry (`ChainEntryBinds::decls`).
    fn start_args(&self) -> String {
        super::list_start_args(self.inputs)
    }

    /// The statement that makes the field's value from what the scan counted.
    ///
    /// `args` are what the walk starts with: what the parent fixes for every
    /// entry, evaluated here, after the scan, where the parent's locals are
    /// still in scope; and 0 for what a chain carries from one entry to the
    /// next, which is 0 before the first entry (`ChainEntryBinds::decls`). How an
    /// entry is read is the field's marker type ([`walk_item`]), which the
    /// list's type names.
    ///
    /// The list is held as a `Bounded` (docs/adr/0065 §6 R2), made by its one
    /// constructor. The scan has refused an entry past the bound already, with
    /// the error the eager decode gives, and a chain closed by an entry flag
    /// with no entry as short (R7), so the constructor's refusal is never
    /// reached on a frame read whole. The constructors are one chain, a
    /// `Result` the field's value settles in the frame's reader
    /// ([`Self::value`]).
    fn build(&self) -> String {
        let list = format!("ListView::new(_rest, _count, [{}])", self.start_args());
        // An always-present list of one entry or more is its first entry and
        // the list after it (`list_type`): the first entry the scan read and
        // kept (`_first`), and the bytes past where it ended (`_first_end`),
        // so no entry is read again (docs/adr/0180, D6).
        let bounded = if self.headed() {
            format!(
                "{RUNTIME_CODEC}::NonEmptyListView::scanned({list}, _first, _first_end).ok_or(CodecError::NeedMoreBytes).and_then(|_l| Bounded::new(_l).ok_or(CodecError::TooManyElements))"
            )
        } else {
            format!("Bounded::new({list}).ok_or(CodecError::TooManyElements)")
        };
        // Each entry the scan read was read under the start, so the list follows
        // its law and this refusal is never reached either (docs/adr/0065 §6 R8).
        // The scan judged each entry as it read it, so the list is held to its
        // law from that judgement and not read again.
        match self.law {
            Some(_) => format!(
                "{bounded}.and_then(|_l| _law.lawful(_l).ok_or(CodecError::PresentIfMismatch))"
            ),
            None => bounded,
        }
    }

    /// The field's value, from `build`, as the field holds it, settled in the
    /// frame's reader (docs/adr/0128): on a frame that failed it is the
    /// field's default, and the reader keeps the first refusal.
    ///
    /// A gated list is settled as the `Option` the field holds, whose default
    /// is the absent list: a gated list of one entry or more is a `ListView`
    /// held to that fewest ([`list_type`]), which has no default of its own,
    /// so settling the list itself would ask the build for one.
    fn value(&self) -> String {
        let list = self.build();
        if self.field.present_if.is_some() {
            format!("cursor.settle({list}.map(Some))")
        } else {
            format!("cursor.settle({list})")
        }
    }
}

/// The most entries a list of a view holds: a
/// `sce_forge_runtime::view::ListView` counts them in a
/// `u32`. A list the protocol bounds past it, or by nothing, is refused past
/// it with `TooManyElements`, by the printed scan as by the table's walker,
/// so the two forms of a view refuse one set of frames (docs/adr/0180, D2).
const VIEW_LIST_MOST: u64 = u32::MAX as u64;

/// What the scan of any list begins with: the frame from the list's first
/// entry on, which is what the walk reads from, and the entry count.
const SCAN_OPEN: &str = "let _rest = cursor.rest();\n            \
                         let mut _count: u32 = 0;";

/// What the scan of a repeat does after it reads an entry: count it, where it
/// was read whole, the rule the runtime's scan of a chain counts by too
/// (`walk_chain`, docs/adr/0136). An entry whose read recorded a refusal is
/// the zeros a total read returns (docs/adr/0128), and the walk, which reads
/// the span again from its first entry, stops at it, so a count that held it
/// would be one the walk never reaches: a list whose entries disagree with its
/// count, which a walk of it refuses to be (docs/adr/0061 §3). The frame is
/// refused all the same; the count is the entries a walk of it yields, so
/// whatever the decode derives from the list after the refusal (a gate on its
/// entries) walks it whole.
const SCAN_COUNT: &str = "_count += u32::from(!cursor.failed());";

/// A `<sce:repeat>` field of a view: decode `count` or until-EOF entries, each
/// once and for the checks alone, and keep the span.
///
/// A count past the list's bound is refused before the first entry is read
/// (docs/adr/0077 §2), and a list read to the end of the frame refuses the
/// entry past its bound before it reads it, as the eager decode does: a frame
/// cut short there is refused for its count, not for its missing bytes. A view
/// stores no entry, so it reads to the bound and no capacity holds it (§7);
/// its list counts the entries in a `u32`, so the bound is met with
/// [`VIEW_LIST_MOST`], as the table's walker meets it (docs/adr/0180, D2).
pub(super) fn repeat_decode_stmt(list: &ViewList) -> String {
    use crate::generator::Language;
    let field = list.field;
    let max_count = crate::forge::codec_totality::list_bound(field, list.fields)
        .map_or(VIEW_LIST_MOST, |most| most.min(VIEW_LIST_MOST));
    let id = list.id();
    let entry = list.entry;
    let decode_arg = list.decode_arg;
    let held = list.site.suffix();
    let count_ref = match &field.bit_size {
        BitSize::Repeat { count_ref } => count_ref,
        _ => unreachable!("a view repeat statement is made for a repeat field"),
    };
    let scan = |indent: &str, head: &str| {
        // A list held to a law hands each entry it counts to the judgement of
        // it, as the runtime's scan of a chain does (docs/adr/0065 §6 R8).
        let call = format!("{entry}::read_with{held}(cursor{decode_arg}, _hook)");
        // A list held as its first entry and the list after it keeps the first
        // entry it reads whole, and where it ended, so the list is made of them
        // and the entry is not read again (docs/adr/0180, D6).
        let step = if list.law.is_some() {
            format!("\n{indent}        _law.step(&_e);")
        } else {
            String::new()
        };
        let first = if list.headed() {
            format!(
                "\n{indent}        \
                 if _first.is_none() {{\n{indent}            \
                     _first_end = _rest.len() - cursor.remaining();\n{indent}            \
                     _first = Some(_e);\n{indent}        \
                 }}"
            )
        } else {
            String::new()
        };
        let read = if step.is_empty() && first.is_empty() {
            format!("{call};")
        } else {
            format!(
                "let _e = {call};\n{indent}    \
                 if !cursor.failed() {{{step}{first}\n{indent}    \
                 }}"
            )
        };
        // A list the protocol bounds by nothing is bounded by what its count
        // holds (`VIEW_LIST_MOST`).
        let past = format!(
            "if _count == {max_count} {{\n{indent}        \
                 cursor.fail(CodecError::TooManyElements);\n{indent}    \
             }}\n{indent}    "
        );
        // The loop is left where the frame has failed, so a count read before
        // the refusal makes no loop of reads that read nothing (docs/adr/0128).
        format!(
            "{head} {{\n{indent}    \
                 if cursor.failed() {{\n{indent}        \
                     break;\n{indent}    \
                 }}\n{indent}    \
                 {past}{read}\n{indent}    \
                 {SCAN_COUNT}\n{indent}\
             }}"
        )
    };
    let judging = format!("{}{}", list.judging(), list.keeping_first());
    let value = list.value();
    match &field.present_if {
        None => {
            let (guard, head) = match count_ref {
                CountRef::LengthField(len_field) => {
                    let count = filters::to_snake_case(len_field.clone());
                    (
                        super::repeat_count_guard_within(
                            field,
                            list.fields,
                            &count,
                            Language::Rust,
                            "            ",
                            Some(VIEW_LIST_MOST),
                        ),
                        format!("for _ in 0..{count}"),
                    )
                }
                CountRef::UntilEof => (String::new(), "while cursor.remaining() > 0".to_string()),
            };
            let scan = scan("            ", &head);
            format!(
                "{{\n            \
                     {guard}{SCAN_OPEN}\n            \
                     {judging}{scan}\n            \
                     _out.{id} = {value};\n        \
                 }}"
            )
        }
        Some(pred) => {
            let test = present_if_test_literal(list.fields, pred, crate::generator::Language::Rust);
            let (open, count_decl, head) = match count_ref {
                CountRef::LengthField(len_field) => {
                    let gated = sibling_field_gated(list.fields, len_field.as_str());
                    let count = filters::to_snake_case(len_field.clone());
                    let bind = if gated {
                        String::new()
                    } else {
                        format!("let _n = {count};\n            ")
                    };
                    let guard = super::repeat_count_guard_within(
                        field,
                        list.fields,
                        "_n",
                        Language::Rust,
                        "            ",
                        Some(VIEW_LIST_MOST),
                    );
                    (
                        rust_gated_head(&test, gated.then_some(count.as_str()), "_n"),
                        format!("{bind}{guard}"),
                        "for _ in 0.._n".to_string(),
                    )
                }
                CountRef::UntilEof => (
                    format!("if {test}"),
                    String::new(),
                    "while cursor.remaining() > 0".to_string(),
                ),
            };
            let scan = scan("            ", &head);
            format!(
                "{open} {{\n            \
                     {count_decl}{SCAN_OPEN}\n            \
                     {judging}{scan}\n            \
                     _out.{id} = {value};\n        \
                 }} else {{\n            \
                     _out.{id} = None;\n        \
                 }}"
            )
        }
    }
}

/// What a `<sce:tlv-chain>` view scan needs beyond the list itself.
pub(super) struct ViewChain<'a> {
    /// The walk the scan reads an entry by ([`scan_walk`]): the list's walk in the
    /// entry point, and the walk held in place in the form held in place of a hot
    /// body (docs/adr/0140). Either carries from one entry to the next what a walk of
    /// the list carries.
    pub walk: &'a str,
    /// How the scan reads the chain's rule.
    pub by: ScanBy<'a>,
    /// What the scan notes of each entry it counts beside the count.
    pub notes: ChainNotes<'a>,
}

/// What a view's scan of a chain notes of the entries it counts, beside the
/// count, as it reads them (docs/adr/0180, D6): the kinds the gates on the
/// chain ask for, the entries the view keeps, and the first entry of a list
/// held as its first entry and the list after it. The scan is the one read of
/// the chain in the view's read, the hook shown each entry, so what the read
/// derives of the chain after it, a later gate, the refinement of a group, a
/// kept entry, is what the scan noted, and no read of the chain without the
/// hook follows it.
pub(super) struct ChainNotes<'a> {
    /// The local the notes are held in, `_notes_{chain}`, where the gates ask
    /// for a kind ([`chain_notes_local`]).
    pub local: String,
    /// Each kind the gates ask for, in the order the notes hold them: the
    /// local a later gate reads it by, and its test of an entry (`_e`).
    pub kinds: Vec<(String, String)>,
    /// The identity, whole, of each kind of [`Self::kinds`], in their order,
    /// where the scan's admission knows every one of them
    /// ([`chain_ranked_kinds`]): the scan notes each by the rank it reads its
    /// entries' identities at, and no step of a judge tests it
    /// (docs/adr/0225, D2, amendment of 2026-12-17). Empty where the kinds are
    /// tested entry by entry.
    pub ranked: Vec<u64>,
    /// The fields the view keeps an entry of the chain in ([`kept_fields`]).
    pub kept: Vec<KeptField>,
    /// The local the slots of the kept entries are held in, `_slots_{chain}`,
    /// where the view keeps an entry of the chain ([`chain_slots_local`]).
    pub slots: String,
    /// The chain's admission, by the path of the `static` the view's scan reads
    /// it by, its own or the one its set shares (docs/adr/0225, D1), and the
    /// count of the identities its document knows, where the view keeps an
    /// entry of the chain or a later gate reads what the scan read.
    pub admit: Option<(String, usize)>,
    /// The entry's view, as the scan's function names it.
    pub entry: &'a str,
}

/// The local a view's read holds what its scan of the chain `chain` noted of
/// the kinds of its entries in ([`ChainNotes`]).
pub(super) fn chain_notes_local(chain: &str) -> String {
    format!(
        "_notes_{}",
        codec_field_local_name(chain, crate::generator::Language::Rust)
    )
}

/// The local the scan of a chain whose kinds it notes by rank
/// ([`ChainNotes::ranked`]) notes where the first entry of each stands in.
const NOTED_KINDS: &str = "_noted_kinds";

/// The identity, whole, of each kind a later gate asks of a chain (`has`,
/// the identities `asked`, in order), where the admission whose spans are
/// `spans` knows every one of them in every build and the identity a gate
/// reads is the whole one the admission reads
/// ([`super::AdmissionSpans::gates_read_identity`]): the scan then notes each
/// kind by the rank it reads its entries' identities at (docs/adr/0225, D2,
/// amendment of 2026-12-17). Empty otherwise, and the kinds are tested entry
/// by entry as they were ([`ChainNotes::kinds`]).
pub(super) fn chain_ranked_kinds(spans: &super::AdmissionSpans, asked: &[u64]) -> Vec<u64> {
    let known = |value: &u64| {
        spans
            .known
            .iter()
            .any(|known| known.id == *value && known.feature.is_none())
    };
    if spans.gates_read_identity && asked.iter().all(known) {
        asked.to_vec()
    } else {
        Vec::new()
    }
}

/// The local a view's read holds the slots of the entries it keeps of the
/// chain `chain` in ([`ChainNotes::slots`]), one per kept field in the order
/// the admission states them (docs/adr/0225, D2).
pub(super) fn chain_slots_local(chain: &str) -> String {
    format!(
        "_slots_{}",
        codec_field_local_name(chain, crate::generator::Language::Rust)
    )
}

/// A field a view keeps the entry of a known identity of one of its chains in
/// (`keep="<field>"`, docs/adr/0180, D6): its name, the identity, whole, as the
/// chain's admission knows it (docs/adr/0199, amendment of 2026-12-10), and the
/// entry's view, by its unit's module as a table's row names it. The field is
/// a `Maybe` of the entry ([`Self::ty`]), which holds the last entry of the
/// identity the chain holds, and none where it holds none.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeptField {
    pub id: String,
    pub identity: u64,
    pub entry: String,
    /// The build feature the identity is known under (docs/adr/0199, D3), in a
    /// build without which the view keeps no entry of it.
    pub feature: Option<String>,
}

impl KeptField {
    /// The type of the field: a `Maybe` of the entry's view.
    pub(super) fn ty(&self) -> String {
        format!("{RUNTIME_CODEC}::Maybe<{}>", self.entry)
    }
}

/// The fields a view keeps an entry of the chain `chain` in ([`KeptField`]),
/// in the order its admission states them; none for a chain that states no
/// admission or keeps no entry.
pub(super) fn kept_fields(chain: &CodecField, imports: &[ImportContext]) -> Vec<KeptField> {
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        ..
    } = &chain.bit_size
    else {
        return Vec::new();
    };
    let alias = crate::forge::codec_totality::child_alias(chain).unwrap_or_default();
    let Some(import) = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")
    else {
        return Vec::new();
    };
    // Each identity whole, as the chain's admission knows it and the view's
    // read compares it (docs/adr/0199, amendment of 2026-12-10); an admission
    // that does not resolve is refused before anything is printed.
    let Ok(spans) = super::resolve_chain_admission(identifier, admission, &import.codec_fields)
    else {
        return Vec::new();
    };
    let entry = format!(
        "{}::{}",
        import.module,
        view_type(imports, alias, &import.type_name)
    );
    admission
        .known
        .iter()
        .filter_map(|known| {
            let keep = known.keep.as_ref()?;
            Some(KeptField {
                id: codec_field_local_name(keep, crate::generator::Language::Rust),
                identity: spans.whole(known.id, known.mandatory),
                entry: entry.clone(),
                feature: known.feature.clone(),
            })
        })
        .collect()
}

/// The fields the view of codec `m` keeps an entry of its chains in, every
/// chain's in wire order ([`kept_fields`]): what the view declares after its
/// wire's fields, each `{ id, ty }`.
pub(super) fn kept_fields_context(m: &CodecModel, imports: &[ImportContext]) -> serde_json::Value {
    let kept: Vec<serde_json::Value> = m
        .fields
        .iter()
        .flat_map(|f| kept_fields(f, imports))
        .map(|kept| serde_json::json!({ "id": kept.id, "ty": kept.ty() }))
        .collect();
    serde_json::Value::Array(kept)
}

impl ChainNotes<'_> {
    /// What the scan hands each entry it counts to: the law's judgement of the
    /// list, where it has one, and what it notes, by one value that does both,
    /// `Noted`, a struct the read declares in the scan's block with an impl of
    /// the runtime's `Judge` for the entry's view; `plain`, the judgement alone,
    /// where it notes nothing. The entries the view keeps by identity, and the
    /// kinds its gates ask for where its admission knows them, the scan keeps
    /// and notes itself ([`Self::keep`], docs/adr/0225, D2, amendment of
    /// 2026-12-17), and the first entry of a chain held as its first entry and
    /// the list after it is kept by the runtime's `KeepFirst`, handed alone
    /// where the site notes nothing else and held by `Noted` where it does, so
    /// a site that only keeps declares no judge. The scan's routine is handed no function: the struct holds the
    /// locals it fills, and its `judge` is the one callee (docs/adr/0136). It
    /// is handed as the trait object the routine takes, so the struct each site
    /// declares makes no instance of the routine of its own (docs/adr/0195).
    /// Answers the declaration to print before the scan and what the scan is
    /// handed.
    fn judge(&self, plain: &str, law: bool, headed: bool) -> (String, String) {
        // The entry's view as the struct names it: by its own lifetime where
        // the view borrows the frame, which the read's `'a` is.
        let borrowed = self.entry.ends_with("<'a>");
        let entry = if borrowed {
            format!("{}<'v>", self.entry.trim_end_matches("<'a>"))
        } else {
            self.entry.to_string()
        };
        // Each field the struct holds, as declared and as filled at the scan,
        // and what its `judge` does with each entry.
        let mut fields: Vec<(String, String)> = Vec::new();
        let mut steps: Vec<String> = Vec::new();
        let mut holds_entry = false;
        if law {
            fields.push(("law: &'n mut L".to_string(), "law: &mut _law".to_string()));
            steps.push(format!(
                "{RUNTIME_CODEC}::Judge::judge(&mut *self.law, _e);"
            ));
        }
        if !self.kinds.is_empty() && self.ranked.is_empty() {
            let tests: Vec<&str> = self.kinds.iter().map(|(_, test)| test.as_str()).collect();
            fields.push((
                format!(
                    "notes: &'n mut {RUNTIME_CODEC}::ChainNotes<{}>",
                    self.kinds.len()
                ),
                format!("notes: &mut {}", self.local),
            ));
            steps.push(format!("self.notes.note([{}]);", tests.join(", ")));
        }
        // docs/adr/0225, D2: where the view holds the chain as its first entry
        // and the list after it, that first entry is kept by the runtime's one
        // keep of it, which no site declares a judge for, handed alone where
        // the site notes nothing else.
        if headed && steps.is_empty() {
            let scanned = match self.entry.strip_suffix("<'a>") {
                Some(view) => format!("{view}<'_>"),
                None => self.entry.to_string(),
            };
            return (
                String::new(),
                format!("Some(&mut {RUNTIME_CODEC}::KeepFirst::<{scanned}>::new(&mut _first))"),
            );
        }
        if headed {
            holds_entry = true;
            fields.push((
                format!("first: {RUNTIME_CODEC}::KeepFirst<'n, {entry}>"),
                format!("first: {RUNTIME_CODEC}::KeepFirst::new(&mut _first)"),
            ));
            steps.push(format!(
                "{RUNTIME_CODEC}::Judge::judge(&mut self.first, _e);"
            ));
        }
        if steps.is_empty() {
            return (String::new(), plain.to_string());
        }
        // The struct names the view's lifetime where a field holds an entry;
        // its impl names it wherever the view has one.
        let mut held = vec!["'n"];
        if borrowed && holds_entry {
            held.push("'v");
        }
        if law {
            held.push("L");
        }
        let held = held.join(", ");
        let mut bounds = vec!["'n".to_string()];
        if borrowed {
            bounds.push("'v".to_string());
        }
        if law {
            bounds.push(format!("L: {RUNTIME_CODEC}::Judge<{entry}>"));
        }
        let bounds = bounds.join(", ");
        let declared: String = fields
            .iter()
            .map(|(field, _)| format!("\n                {field},"))
            .collect();
        let filled: Vec<&str> = fields.iter().map(|(_, fill)| fill.as_str()).collect();
        let definition = format!(
            "struct Noted<{held}> {{{declared}\n            }}\n            \
             impl<{bounds}> {RUNTIME_CODEC}::Judge<{entry}> for Noted<{held}> {{\n                \
                 fn judge(&mut self, _e: &{entry}) {{\n                    \
                     {}\n                \
                 }}\n            \
             }}\n            ",
            steps.join("\n                    ")
        );
        (
            definition,
            format!("Some(&mut Noted {{ {} }})", filled.join(", ")),
        )
    }

    /// The keep the view's scan of the chain by its table hands the runtime
    /// (docs/adr/0225, D2, amendment of 2026-12-17): where the view keeps an
    /// entry of the chain, the slot of each rank, a constant the chain's
    /// admission makes of each kept identity and its slot, in the order the
    /// admission states them, and the slots ([`Self::around`]), the keep of
    /// nothing otherwise; and where the scan notes the kinds by rank
    /// ([`Self::ranked`]), the kind of each rank, made alike, and where it
    /// notes the first entry of each ([`NOTED_KINDS`]). An identity this
    /// build does not know is left out by the admission itself
    /// (docs/adr/0199, D3).
    fn keep(&self) -> String {
        let Some((admit, known)) = &self.admit else {
            return format!("{RUNTIME_CODEC}::Kept::nothing()");
        };
        let table = |placed: Vec<String>| {
            format!(
                "&const {{ {admit}.by_rank::<{known}>(&[{}]) }}",
                placed.join(", ")
            )
        };
        let mut keep = if self.kept.is_empty() {
            format!("{RUNTIME_CODEC}::Kept::nothing()")
        } else {
            let slots = self
                .kept
                .iter()
                .enumerate()
                .map(|(slot, kept)| format!("({:#x}, {slot})", kept.identity))
                .collect();
            format!(
                "{RUNTIME_CODEC}::Kept::new({}, &mut {})",
                table(slots),
                self.slots
            )
        };
        if !self.ranked.is_empty() {
            let kinds = self
                .ranked
                .iter()
                .enumerate()
                .map(|(kind, id)| format!("({id:#x}, {kind})"))
                .collect();
            keep.push_str(&format!(".noting({}, &mut {NOTED_KINDS})", table(kinds)));
        }
        keep
    }

    /// `stmt`, the view's statement of the chain, with the notes and the slots
    /// of the kept entries it fills declared before it, none noted and none
    /// kept, and after it each kept entry taken from its slot and each later
    /// gate's local taken from the notes: an absent chain notes and keeps none.
    pub(super) fn around(&self, stmt: String) -> String {
        let mut before = String::new();
        if !self.kinds.is_empty() {
            before.push_str(&format!(
                "let mut {} = {RUNTIME_CODEC}::ChainNotes::<{}>::new();\n        ",
                self.local,
                self.kinds.len()
            ));
        }
        let mut after = String::new();
        if let Some(first) = self.kept.first() {
            let none: Vec<String> = self
                .kept
                .iter()
                .map(|_| format!("{RUNTIME_CODEC}::Maybe::none()"))
                .collect();
            before.push_str(&format!(
                "let mut {}: [{}; {}] = [{}];\n        ",
                self.slots,
                first.ty(),
                self.kept.len(),
                none.join(", ")
            ));
            let taken: Vec<String> = self
                .kept
                .iter()
                .map(|kept| format!("_kept_{}", kept.id))
                .collect();
            after.push_str(&format!(
                "\n        let [{}] = {};",
                taken.join(", "),
                self.slots
            ));
        }
        after.extend(
            self.kinds
                .iter()
                .enumerate()
                .map(|(at, (has, _))| format!("\n        let {has} = {}.has({at});", self.local)),
        );
        format!("{before}{stmt}{after}")
    }
}

/// How a view's scan of a chain reads the chain's rule (docs/adr/0173 decision 4).
#[derive(Debug, Clone, Copy)]
pub(super) enum ScanBy<'a> {
    /// As data: the `static` of the chain's scan table ([`ChainScanPlan`]), read
    /// by the runtime's `walk_chain_with`, one function for every chain of one
    /// entry walk, hook and admission, and the site its entries are shown to a
    /// hook at, which the scan is handed beside its table (docs/adr/0225).
    Table {
        /// The path of the scan table.
        scan: &'a str,
        /// The expression of the site the scan is handed: the chain's public
        /// constant ([`chain_site_name`]).
        site: &'a str,
    },
    /// As a type: the chain's rule (`rust_chain_rule_item`), where it ends, its
    /// depth and the flag that ends it read off the entry the walk reads
    /// ([`chain_scan_rule_item`]), at which the runtime's `walk_chain` is
    /// instantiated.
    Rule(&'a str),
}

/// Why the scan of a view's chain reads its rule as a type and not as data
/// (docs/adr/0173 decision 4): what of the chain is no bit range of a carrier
/// its entry answers. Each is named on the rule the scan reads by
/// ([`chain_scan_rule_item`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ChainScanByType {
    /// The chain carries a value from one entry to the next
    /// (`<sce:entry-flag-bind>`): whether the entry before had a given
    /// identifier, a test of the identifier and no range of a carrier, and
    /// states no admission, so its walk of its own carries it and a table would
    /// save no instance. A chain that states its admission is scanned by its
    /// table whatever it carries ([`chain_scan_plan`]).
    CarriesATest,
    /// The flag that ends the chain is no flag of a carrier its entry answers:
    /// an unsigned `<sce:flags>` field of the entry codec that no gate reads
    /// ([`entry_carriers`]).
    FlagOfNoCarrier,
    /// The chain states which entries it admits (docs/adr/0173 decision 5),
    /// and the carrier its identity and mark are read from is none its entry
    /// answers.
    AdmissionOfNoCarrier,
    /// The chain states which entries it admits, and the flag that ends it is
    /// of another carrier of its entry than the one its identity and mark are
    /// read from: the scan reads one carrier of each entry.
    AdmissionOfAnotherCarrier,
}

#[cfg(test)]
impl ChainScanByType {
    /// Every reason, in the order they are judged.
    pub(crate) const ALL: [Self; 4] = [
        Self::CarriesATest,
        Self::FlagOfNoCarrier,
        Self::AdmissionOfNoCarrier,
        Self::AdmissionOfAnotherCarrier,
    ];
}

impl std::fmt::Display for ChainScanByType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::CarriesATest => {
                "the chain carries a test of an entry's identifier to the next entry, \
                 which is no bit range of a carrier"
            }
            Self::FlagOfNoCarrier => {
                "the flag that ends the chain is no flag of an unsigned flags carrier \
                 of its entry that no gate reads"
            }
            Self::AdmissionOfNoCarrier => {
                "the chain's admission reads its entry's identity off no unsigned flags \
                 carrier of its entry that no gate reads"
            }
            Self::AdmissionOfAnotherCarrier => {
                "the chain's admission reads its entry's identity off another carrier \
                 than the flag that ends the chain is of"
            }
        })
    }
}

/// The carriers the entries of a codec whose fields are `fields` answer a scan by
/// (`EntryCarriers`, docs/adr/0173 decision 4): each unsigned `<sce:flags>` carrier
/// no gate reads, which every form of the codec holds as a number, with its place
/// among the fields. The module of the codec prints its answer from them
/// ([`entry_carriers_context`]), and a parent finds by them the carrier of the
/// flag that ends a chain of the codec ([`chain_scan_plan`]), so the two name one
/// carrier by one place.
pub(super) fn entry_carriers(fields: &[CodecField]) -> Vec<(u8, &CodecField)> {
    fields
        .iter()
        .enumerate()
        .filter(|(_, f)| {
            f.is_flags_carrier()
                && f.present_if.is_none()
                && matches!(
                    f.sce_type,
                    SceType::Uint8 | SceType::Uint16 | SceType::Uint32 | SceType::Uint64
                )
        })
        .filter_map(|(at, f)| u8::try_from(at).ok().map(|at| (at, f)))
        .collect()
}

/// What the module of a codec with a view prints its entries' carriers by
/// (`EntryCarriers`, docs/adr/0173 decision 4): each carrier's place among the
/// fields and the view's field that holds it ([`entry_carriers`]).
pub(super) fn entry_carriers_context(fields: &[CodecField]) -> serde_json::Value {
    let arms: Vec<serde_json::Value> = entry_carriers(fields)
        .into_iter()
        .map(|(place, f)| {
            serde_json::json!({
                "place": place,
                "id": codec_field_local_name(&f.id, crate::generator::Language::Rust),
            })
        })
        .collect();
    serde_json::json!({ "arms": arms })
}

/// The scan table of one chain of a view (docs/adr/0173 decision 4), as the
/// codec's module prints its `static` ([`Self::context`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ChainScanPlan {
    /// Whether the chain ends on the flag of its entries, and not with its frame.
    flag: bool,
    /// The most entries the chain holds, `None` where the protocol states none.
    depth: Option<u32>,
    /// The lowest bit and the width of the flag that ends the chain in its
    /// entry's carrier; a range of no bit for a chain that ends with its frame,
    /// which asks it of no entry.
    follows: (u32, u32),
    /// The place of that carrier among the entry codec's fields.
    carrier: u8,
    /// How many inputs an entry is handed.
    inputs: usize,
    /// What the chain admits, read off the same carrier, where its document
    /// states it (docs/adr/0173 decision 5).
    admit: Option<AdmissionSpans>,
}

/// The scan table of the chain `chain` of a view, whose entries are of the codec
/// whose fields are `entry` and are each handed `inputs` inputs, or why its scan
/// reads its rule as a type (docs/adr/0173 decision 4).
///
/// A chain that carries a value from one entry to the next
/// (`<sce:entry-flag-bind>`) carries a test of the entry's identifier, no range
/// of its carrier, and reads by a walk of its own (`shared_entry_walk`), whose
/// `advance` rewrites the inputs the scan hands each entry
/// ([`chain_advance`]). Where it states no admission its typed rule costs no
/// instance a table would save, so it keeps it. Where it states its admission
/// it is scanned by its table as every other such chain is, since only a table
/// judges an admission: the scan's state, the inputs it hands each entry,
/// carries the one flag it binds, rewritten by that walk, and the admission
/// reads nothing of it (docs/adr/0173 decision 5); a chain that states its
/// admission and binds more is refused before any backend prints it
/// ([`super::chain_admission_carry_refusal`], docs/adr/0229). A chain that
/// ends on an entry flag reads that flag off the carrier of the entry that
/// declares it, one the entry answers ([`entry_carriers`]). A chain that ends
/// with its frame reads no carrier.
pub(super) fn chain_scan_plan(
    chain: &CodecField,
    entry: &[CodecField],
    inputs: usize,
) -> Result<ChainScanPlan, ChainScanByType> {
    let BitSize::TlvChain {
        max_depth,
        terminate_on,
        entry_binds,
        entry_id,
        admission,
    } = &chain.bit_size
    else {
        unreachable!("a chain's scan plan is asked of a chain");
    };
    if !entry_binds.is_empty() && admission.is_none() {
        return Err(ChainScanByType::CarriesATest);
    }
    let carriers = entry_carriers(entry);
    let (flag, follows, end_carrier) = match terminate_on {
        crate::forge::model::TlvTerminateStrategy::ExhaustOrDepth => (false, (0, 0), None),
        crate::forge::model::TlvTerminateStrategy::EntryFlag { flag_name } => carriers
            .iter()
            .find_map(|&(place, f)| {
                f.flags
                    .iter()
                    .find(|flag| flag.name == *flag_name)
                    .map(|flag| (true, (flag.bit, flag.width), Some(place)))
            })
            .ok_or(ChainScanByType::FlagOfNoCarrier)?,
    };
    // A chain's admission reads the identity and the mark off the carrier its
    // `entry-id` reads, which the parser requires of it; the scan reads one
    // carrier of each entry, so the flag that ends the chain is of it too.
    let admit = match (admission, entry_id) {
        (Some(admission), Some(identifier)) => Some(
            super::resolve_chain_admission(identifier, admission, entry)
                .map_err(|_| ChainScanByType::AdmissionOfNoCarrier)?,
        ),
        _ => None,
    };
    let carrier = match &admit {
        Some(spans) => {
            let place = carriers
                .iter()
                .find(|(_, f)| f.id == spans.carrier)
                .map(|&(place, _)| place)
                .ok_or(ChainScanByType::AdmissionOfNoCarrier)?;
            if end_carrier.is_some_and(|end| end != place) {
                return Err(ChainScanByType::AdmissionOfAnotherCarrier);
            }
            place
        }
        None => end_carrier.unwrap_or(0),
    };
    Ok(ChainScanPlan {
        flag,
        depth: *max_depth,
        follows,
        carrier,
        inputs,
        admit,
    })
}

impl ChainScanPlan {
    /// The place of the carrier the scan reads among the entry codec's fields:
    /// the row of the entry's table that holds it, where a table reads the
    /// chain (docs/adr/0180, D4).
    pub(super) fn carrier(&self) -> u8 {
        self.carrier
    }

    /// Whether the scan judges each entry by what the chain admits.
    pub(super) fn admits(&self) -> bool {
        self.admit.is_some()
    }

    /// What the scan judges each entry by, where the chain states it.
    pub(super) fn admission(&self) -> Option<&AdmissionSpans> {
        self.admit.as_ref()
    }

    /// The table this scan reads as its set compares it with another's
    /// (docs/adr/0225, D3), a set of its chain's document reading a body of
    /// it where `set_reads`; `None` where its admission reads a body by a
    /// codec the document names. A shared table is printed in its entry
    /// codec's module beside the admission it points at, and such an admission
    /// is printed in the set's module of shared bodies, where the table could
    /// not point at it in every build (docs/adr/0229, D9), so its chains each
    /// print their own table: the admission is no admission of a shared table,
    /// whose alias names no codec here.
    pub(super) fn shared(&self, set_reads: bool) -> Option<crate::forge::shared_scans::SharedScan> {
        let admit = match &self.admit {
            Some(spans) => Some(crate::forge::shared_admissions::SharedAdmission::of(
                spans,
                set_reads,
                |_| None,
            )?),
            None => None,
        };
        Some(crate::forge::shared_scans::SharedScan::new(
            self.flag,
            self.depth,
            self.follows,
            self.carrier,
            self.inputs,
            admit,
        ))
    }

    /// This scan as the eager read of an owned value makes it: one that judges
    /// no entry by what the chain admits, since it reads what the peer sent,
    /// as an observer does (docs/adr/0173 decision 5).
    pub(super) fn observed(self) -> Self {
        Self {
            admit: None,
            ..self
        }
    }

    /// What the template prints the chain's `static` named `name` from, its
    /// entries shown at the chain field `site.1` of the codec whose document
    /// name is `site.0` (docs/adr/0130), that document naming the admission
    /// sets `sets`, whose bodies the chain's rules read from the byte its own
    /// do (docs/adr/0199, amendment of 2026-12-10).
    pub(super) fn context(
        &self,
        name: &str,
        site: (&str, &str),
        sets: &[crate::forge::model::AdmissionSetDecl],
    ) -> serde_json::Value {
        let end = if self.flag { "Flag" } else { "Frame" };
        let depth = self
            .depth
            .map_or_else(|| "None".to_string(), |depth| format!("Some({depth})"));
        // What the chain admits, its known identities ascending as the
        // runtime's admission checks them distinct by, each by the repeat rule
        // it states.
        // An identity known only in a build with a feature is under its cfg
        // in every table of the admission (docs/adr/0199, D3).
        let cfg = |known: &KnownSpan| {
            known
                .feature
                .as_deref()
                .map(super::rust_feature_cfg)
                .unwrap_or_default()
        };
        let admit = self.admit.as_ref().map(|spans| {
            let known: Vec<serde_json::Value> = spans
                .known
                .iter()
                .map(|known| {
                    let repeat = if known.refuse { "Refuse" } else { "Last" };
                    serde_json::json!({
                        "id": format!("{:#x}", known.id),
                        "repeat": repeat,
                        "cfg": cfg(known),
                    })
                })
                .collect();
            // What the chain adds to the identities it knows (docs/adr/0199,
            // D2 and D4), where it adds anything: its reserved value, the read
            // of each body a codec its document names reads, and the byte a
            // body starts at, which a set that reads a body of the chain by a
            // codec of its own reads from too (amendment of 2026-12-10).
            let bodies: Vec<serde_json::Value> = spans
                .known
                .iter()
                .filter(|known| known.body.is_some())
                .map(|known| {
                    serde_json::json!({
                        "id": format!("{:#x}", known.id),
                        "read": chain_body_read_name(site.0, site.1, known.id),
                        "cfg": cfg(known),
                    })
                })
                .collect();
            let set_reads = crate::forge::shared_admissions::reads_a_body_by_a_set(sets, site.1);
            let reads = !bodies.is_empty() || set_reads;
            let rules = (spans.reserved.is_some() || reads).then(|| {
                let rules = format!("{}_RULES", name.trim_end_matches("_SCAN"));
                serde_json::json!({
                    "name": rules,
                    "at": rules,
                    "reserved": spans.reserved.map(|reserved| serde_json::json!({
                        "bit": reserved.bit,
                        "width": reserved.width,
                        "value": format!("{:#x}", reserved.value),
                    })),
                    "reads": reads,
                    "body_at": spans.body_at.unwrap_or(0),
                    "bodies": bodies,
                })
            });
            serde_json::json!({
                "name": format!("{}_ADMIT", name.trim_end_matches("_SCAN")),
                "known": known,
                "id_shift": spans.id_shift,
                "id_mask": format!("{:#x}", spans.id_mask),
                "mandatory": spans.mandatory,
                "rules": rules,
            })
        });
        serde_json::json!({
            "name": name,
            "site": chain_site_name(site.0, site.1),
            "codec": site.0,
            "field": site.1,
            "end": end,
            "depth": depth,
            "follows_shift": self.follows.0,
            "follows_width": self.follows.1,
            "carrier": self.carrier,
            "inputs": self.inputs,
            "admit": admit,
        })
    }
}

/// The name of the `static` scan table of the chain field `field` of codec
/// `codec` ([`ChainScanPlan`]): `{CODEC}_{FIELD}_SCAN`.
pub(super) fn chain_scan_name(codec: &str, field: &str) -> String {
    format!(
        "{}_{}_SCAN",
        filters::to_upper_snake_case(codec.to_string()),
        filters::to_upper_snake_case(field.to_string())
    )
}

/// The name of the public constant that is the site the entries of the chain
/// field `field` of codec `codec` are shown to a hook at (docs/adr/0130):
/// `{CODEC}_{FIELD}_SITE`, beside its scan table ([`chain_scan_name`]). The
/// scan table, the typed rule and a view's table name it, and so does a hook
/// that tells its chains apart (docs/adr/0199, D6).
pub(super) fn chain_site_name(codec: &str, field: &str) -> String {
    format!(
        "{}_{}_SITE",
        filters::to_upper_snake_case(codec.to_string()),
        filters::to_upper_snake_case(field.to_string())
    )
}

/// The parameter the one body of the views a set reads alike is handed the
/// site of the chain field `field` by (docs/adr/0225, D4): `_site_{field}`,
/// which each view's read passes its own [`chain_site_name`] for.
pub(super) fn chain_site_param(field: &str) -> String {
    format!("_site_{}", filters::to_snake_case(field.to_string()))
}

/// The public constant [`chain_site_name`] names, with what it says.
pub(super) fn chain_site_item(codec: &str, field: &str) -> String {
    format!(
        "/// The site the entries of the chain `{field}` are shown to a hook at\n\
         /// (docs/adr/0130), which a hook that tells its chains apart names rather\n\
         /// than spells (docs/adr/0199, D6).\n\
         pub const {}: {RUNTIME_CODEC}::ChainSite = {RUNTIME_CODEC}::ChainSite {{ codec: \"{codec}\", field: \"{field}\" }};\n",
        chain_site_name(codec, field)
    )
}

/// The name of the `static` an admission set of a codec's document is
/// (docs/adr/0199, D1): `ADMISSION_{NAME}`, the upper snake case of the set's
/// name.
pub(super) fn admission_set_name(set: &str) -> String {
    format!(
        "ADMISSION_{}",
        filters::to_upper_snake_case(set.to_string())
    )
}

/// The `static` of each admission set the document of `m` names
/// (docs/adr/0199, D1), in the order it names them: the set a hook hands a
/// read of a chain that states its admission, each body it reads by a codec of
/// its own (amendment of 2026-12-10) a read printed before it. `imports` are
/// the document's imports, those it names only as a body's codec among them.
/// Empty where it names none.
pub(super) fn admission_set_items(m: &CodecModel, imports: &[ImportContext]) -> String {
    m.admission_sets
        .iter()
        .map(|set| {
            let rule = |refuse: bool, refused: &'static str, otherwise: &'static str| {
                if refuse {
                    refused
                } else {
                    otherwise
                }
            };
            let mut reads = String::new();
            let mut bodies = Vec::new();
            for body in &set.bodies {
                // The validator refuses a body of no identity a chain knows or
                // of no codec import before anything is printed.
                let Some(read) = set_body_read(m, imports, body) else {
                    continue;
                };
                let name = set_body_read_name(&m.name, &body.chain, read.id, &set.name);
                reads.push_str(&format!(
                    "/// The read of the body of an entry of the identity {id:#x} the chain `{field}`\n\
                     /// knows, by `{alias}`, in the admission set `{set}` (docs/adr/0199,\n\
                     /// amendment of 2026-12-10).\n\
                     fn {name}(reader: &mut {RUNTIME_CODEC}::SceReader<'_>) {{\n    \
                         let _ = {view}::read(reader);\n\
                     }}\n\n",
                    id = read.id,
                    field = body.chain,
                    alias = body.codec,
                    set = set.name,
                    view = read.view,
                ));
                bodies.push(format!(
                    "{RUNTIME_CODEC}::SetBody {{ site: {site}, id: {id:#x}, codec: \"{codec}\", read: {name} }}",
                    site = chain_site_name(&m.name, &body.chain),
                    id = read.id,
                    codec = read.document,
                ));
            }
            let bodies = if bodies.is_empty() {
                "&[]".to_string()
            } else {
                format!(
                    "&[\n        {},\n    ]",
                    bodies.join(",\n        ")
                )
            };
            format!(
                "{reads}/// The admission set `{name}` of the document (docs/adr/0199, D1): an\n\
                 /// unknown mandatory entry {unknown}, the reserved value {reserved}, the\n\
                 /// bytes a known body leaves unread {unread}.\n\
                 pub static {item}: {RUNTIME_CODEC}::AdmissionSet = {RUNTIME_CODEC}::AdmissionSet {{\n    \
                     refuse_unknown_mandatory: {},\n    \
                     refuse_reserved: {},\n    \
                     refuse_unread_body: {},\n    \
                     bodies: {bodies},\n\
                 }};\n",
                set.refuse_unknown_mandatory,
                set.refuse_reserved,
                set.refuse_unread_body,
                name = set.name,
                item = admission_set_name(&set.name),
                unknown = rule(set.refuse_unknown_mandatory, "refused", "read past"),
                reserved = rule(set.refuse_reserved, "refused", "read"),
                unread = rule(set.refuse_unread_body, "refused", "read past"),
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// What the read of a body an admission set reads by a codec of its own is
/// printed from ([`set_body_read`]).
struct SetBodyRead {
    /// The identity, whole, as the chain's admission knows it.
    id: u64,
    /// The path of the view of the codec the body is read by.
    view: String,
    /// The name of that codec's document.
    document: String,
}

/// The read of the body `body` of an admission set of `m` (docs/adr/0199,
/// amendment of 2026-12-10): the identity, whole, its chain's admission knows,
/// resolved as the chain's `ChainAdmit` is ([`super::resolve_chain_admission`]),
/// and the view of the codec `imports` holds under the body's alias. `None`
/// where the validator refuses the body.
fn set_body_read(
    m: &CodecModel,
    imports: &[ImportContext],
    body: &crate::forge::model::SetBodyDecl,
) -> Option<SetBodyRead> {
    let chain = m.fields.iter().find(|f| f.id == body.chain)?;
    let BitSize::TlvChain {
        admission: Some(admission),
        entry_id: Some(identifier),
        ..
    } = &chain.bit_size
    else {
        return None;
    };
    let alias = crate::forge::codec_totality::child_alias(chain)?;
    let entry = imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")?;
    let spans = super::resolve_chain_admission(identifier, admission, &entry.codec_fields).ok()?;
    let known = admission.known.iter().find(|known| known.id == body.id)?;
    let codec = imports
        .iter()
        .find(|i| i.alias == body.codec && i.kind == "codec")?;
    Some(SetBodyRead {
        id: spans.whole(known.id, known.mandatory),
        view: format!("{}::{}View", codec.module, codec.type_name),
        document: codec.document_name.clone(),
    })
}

/// The name of the function that reads the body of an entry of the known
/// identity `id` of the chain field `field` of codec `codec` by the codec the
/// admission set `set` names for it (docs/adr/0199, amendment of 2026-12-10):
/// [`chain_body_read_name`], then `_by_{set}`.
pub(super) fn set_body_read_name(codec: &str, field: &str, id: u64, set: &str) -> String {
    format!(
        "{}_by_{}",
        chain_body_read_name(codec, field, id),
        filters::to_upper_snake_case(set.to_string()).to_lowercase()
    )
}

/// The name of the function that reads the body of an entry of the known
/// identity `id` of the chain field `field` of codec `codec` (docs/adr/0199,
/// D4): `read_{codec}_{field}_body_{id}`, the identity in hexadecimal.
pub(super) fn chain_body_read_name(codec: &str, field: &str, id: u64) -> String {
    format!(
        "read_{}_{}_body_{id:#x}",
        filters::to_upper_snake_case(codec.to_string()).to_lowercase(),
        filters::to_upper_snake_case(field.to_string()).to_lowercase()
    )
}

/// The functions that read the bodies of the known identities of the chain
/// field `field` of codec `codec` whose admission is `spans`
/// (docs/adr/0199, D4), one per identity whose body a codec reads: each reads
/// that codec's view, `view` naming it by its path for the import alias that
/// names the codec, from the reader it is handed, the body's bytes as a frame
/// of their own, and drops it; what the read refuses is recorded in that
/// reader, which the chain's admission asks. Each is under the cfg of the
/// build feature its identity is known under, as the table that names it is.
/// Empty where no body is read.
pub(super) fn chain_body_reads_item(
    codec: &str,
    field: &str,
    spans: &AdmissionSpans,
    view: impl Fn(&str) -> Option<String>,
) -> String {
    let mut item = String::new();
    for known in &spans.known {
        let Some(alias) = known.body.as_deref() else {
            continue;
        };
        let Some(view) = view(alias) else {
            continue;
        };
        item.push_str(&body_read_item(
            &chain_body_read_name(codec, field, known.id),
            (known.id, known.feature.as_deref()),
            (&format!("the chain `{field}`"), alias),
            &view,
            "",
        ));
    }
    item
}

/// The functions that read the bodies of the admission `admission` reads by a
/// codec, as its set prints it once in its module of shared bodies
/// (docs/adr/0229, D9): each as [`chain_body_reads_item`] prints the read of
/// one chain, named by the admission's digest and the identity, `view` naming
/// the view of a codec by its path for the codec's name. Each is allowed to be
/// unused, as every item of that module is: a build may compile the module and
/// no chain that names the admission. `None` where `view` names no view for
/// one of them.
pub(super) fn shared_admission_body_reads(
    admission: &crate::forge::shared_admissions::SharedAdmission,
    view: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let reader = format!("the chains that share `{}`", admission.name());
    admission
        .body_reads()
        .into_iter()
        .map(|(id, feature, codec, name)| {
            Some(body_read_item(
                &name,
                (id, feature),
                (&reader, codec),
                &view(codec)?,
                "#[allow(dead_code)]\n",
            ))
        })
        .collect()
}

/// The function named `name` that reads the body of an entry of the identity
/// `known.0`, known under the build feature `known.1`, by the view `view` of
/// the codec `said.1` names, for `said.0`, the chains that know the identity
/// (docs/adr/0199, D4), `attrs` the attributes it holds besides its cfg.
fn body_read_item(
    name: &str,
    known: (u64, Option<&str>),
    said: (&str, &str),
    view: &str,
    attrs: &str,
) -> String {
    let (id, feature) = known;
    let (reader, by) = said;
    let cfg = feature
        .map(|feature| format!("{}\n", super::rust_feature_cfg(feature)))
        .unwrap_or_default();
    format!(
        "/// The read of the body of an entry of the identity {id:#x} {reader}\n\
         /// knows, by `{by}` (docs/adr/0199, D4).\n\
         {cfg}{attrs}fn {name}(reader: &mut {RUNTIME_CODEC}::SceReader<'_>) {{\n    \
             let _ = {view}::read(reader);\n\
         }}\n"
    )
}

/// How a view's scan reads where the chain whose rule is `rule` ends, off the
/// entry as its walk reads it (`ChainScanRule`, docs/adr/0136): the flag read
/// by its accessor `follows` on a chain an entry flag ends, and nothing more on
/// one that ends with its frame, whose end and depth the rule's `ChainEnds`
/// says for the eager read and the scan alike. `entry` is the path of the
/// entry's view, which carries the lifetime `'b` where `borrowed`; the scan
/// names it by its path, as the walk it reads by may.
///
/// The rule holds the site its entries are shown to a hook as, `SITE`: the
/// chain field `site.1` of the codec whose document name is `site.0`
/// (docs/adr/0130), a constant of the rule so a hook's comparison of it folds
/// in each instance of the scan (docs/adr/0171). It is printed for a chain
/// whose scan reads its rule as a type, and says why (`why`, docs/adr/0173).
pub(super) fn chain_scan_rule_item(
    rule: &str,
    entry: &str,
    borrowed: bool,
    follows: Option<&str>,
    site: (&str, &str),
    why: ChainScanByType,
) -> String {
    let (generics, entry) = if borrowed {
        ("<'b>", format!("{entry}<'b>"))
    } else {
        ("", entry.to_string())
    };
    let (codec, field) = site;
    let follows = match follows {
        Some(acc) => format!(
            "\n\
             \n    \
             fn follows(_e: &{entry}) -> bool {{\n        \
                 _e.{acc}()\n    \
             }}"
        ),
        None => String::new(),
    };
    format!(
        "// The scan of `{field}` reads this rule as a type and not as data: {why}\n\
         // (docs/adr/0173).\n\
         impl{generics} {RUNTIME_CODEC}::ChainScanRule<{entry}> for {rule} {{\n    \
             const SITE: {RUNTIME_CODEC}::ChainSite = {site};{follows}\n\
         }}\n",
        site = chain_site_name(codec, field),
    )
}

/// A `<sce:tlv-chain>` field of a view: one call of the runtime's `walk_chain`
/// (docs/adr/0136), instantiated at the list's walk and the chain's rule, which
/// says where the chain ends and its depth as it says them to the eager read. It
/// makes every check the eager decode makes, in the same order: the entry's own
/// read, the flag that ends the chain, and the guards after the loop that tell a
/// chain cut short from one that ran past `max-depth` (`tlv_chain_guard`). Each
/// entry is shown to the view's hook right after it is read (docs/adr/0130), as
/// the walk decoded it and at the site the rule holds (docs/adr/0171), and
/// counted only where its read was whole, so the count is the entries a walk of
/// the list yields.
///
/// The values an `entry-flag-bind` carries are rewritten by the list's walk
/// (`ListWalk::advance`, [`chain_advance`]), the scan's and every later walk's
/// alike, from the values the list starts with ([`ViewList::start_args`]).
pub(super) fn tlv_chain_decode_stmt(list: &ViewList, chain: &ViewChain) -> String {
    use crate::generator::Language;
    let field = list.field;
    let id = list.id();
    let ViewChain { walk, by, notes } = chain;
    let value = list.value();
    let inputs = list.inputs.len();
    let headed = list.headed();
    let (noted, judge) = notes.judge(list.judge(), list.law.is_some(), headed);
    let call = match *by {
        ScanBy::Table { scan: table, site } => format!(
            "{RUNTIME_CODEC}::walk_chain_with::<{walk}, _, _, {inputs}>(cursor, &{table}, {site}, _hook, {RUNTIME_CODEC}::ChainScan {{ args: [{args}] }}, {keep}, {judge})",
            args = list.start_args(),
            keep = notes.keep(),
        ),
        ScanBy::Rule(rule) => format!(
            "{RUNTIME_CODEC}::walk_chain::<{walk}, {rule}, _, {inputs}>(cursor, _hook, {RUNTIME_CODEC}::ChainScan {{ args: [{args}] }}, {judge})",
            args = list.start_args(),
        ),
    };
    // The scan answers how many entries it counted and, for a list held as its
    // first entry and the list after it, where the first ended
    // (`ChainScanned`, docs/adr/0180, D6).
    let first_end = if headed {
        "first_end: _first_end"
    } else {
        ".."
    };
    // docs/adr/0225, D2, amendment of 2026-12-17: the kinds the scan notes by
    // rank are the notes of the count it answers and of where it noted the
    // first entry of each.
    let (ranking, ranked) = if notes.ranked.is_empty() {
        (String::new(), String::new())
    } else {
        (
            format!(
                "let mut {NOTED_KINDS} = [None::<usize>; {}];\n            ",
                notes.ranked.len()
            ),
            format!(
                "{} = {RUNTIME_CODEC}::ChainNotes::scanned(_count, {NOTED_KINDS});\n            ",
                notes.local
            ),
        )
    };
    let judging = format!("{}{}", list.judging(), list.keeping_first());
    let scan = format!(
        "{noted}let _rest = cursor.rest();\n            \
         {judging}{ranking}let {RUNTIME_CODEC}::ChainScanned {{ count: _count, {first_end} }} = {call};\n            \
         {ranked}_out.{id} = {value};"
    );
    match &field.present_if {
        None => format!("{{\n            {scan}\n        }}"),
        Some(pred) => {
            let test = present_if_test_literal(list.fields, pred, Language::Rust);
            format!(
                "if {test} {{\n            {scan}\n        }} else {{\n            \
                     _out.{id} = None;\n        \
                 }}"
            )
        }
    }
}

/// What a walk of a `<sce:tlv-chain>` carries from one entry to the next, as the statements
/// of `sce_forge_runtime::view::ListWalk::advance`: each
/// `entry-flag-bind` rewrites its input from the entry just read (`_e`) with the same test the
/// scan's loop makes. Empty for a chain that carries nothing.
pub(super) fn chain_advance(list: &ViewList, entry_binds: &ChainEntryBinds) -> Vec<String> {
    entry_binds
        .binds
        .iter()
        .map(|bind| {
            let position = list
                .inputs
                .iter()
                .position(|i| i.from_chain && i.input == bind.input)
                .expect("an entry-flag-bind names an input the entry codec declares");
            format!(
                "_s[{position}] = u8::from({});",
                entry_binds.previous_entry_test(
                    bind,
                    list.field,
                    "_e",
                    crate::generator::Language::Rust
                )
            )
        })
        .collect()
}

/// `into_builder` of a field a view holds as the codec holds it (a number, a
/// string, bytes, an enum, an optional of those): copied across, a `gated` one
/// as the `Maybe` both hold it in (docs/adr/0180, D2), which is not `Copy`
/// since it drops what it holds. A byte string or a text the view holds is the
/// frame's, held as the lent profile holds it, so it is copied as a number is.
pub(super) fn into_builder_plain(id: &str, gated: bool) -> String {
    if gated {
        format!("_out.{id} = self.{id}.clone();")
    } else {
        format!("_out.{id} = self.{id};")
    }
}

/// `into_builder` of an embedded body: the body's view fills the body in the
/// destination where it sits, a gated body installed as its default first, at
/// whatever profile the destination holds it (docs/adr/0077 §7). A gated body is
/// held in a `Maybe` in both (docs/adr/0180, D2).
pub(super) fn into_builder_embed(id: &str, gated: bool) -> String {
    if gated {
        format!(
            "match self.{id}.as_option() {{\n            \
                 Some(_b) => _b.into_builder(_out.{id}.insert(Default::default()))?,\n            \
                 None => _out.{id} = {RUST_ABSENT},\n        \
             }}"
        )
    } else {
        format!("self.{id}.into_builder(&mut _out.{id})?;")
    }
}

/// `into_builder` of a list: the destination list is cleared and each entry the
/// walk yields is pushed as the codec's default and filled in the list, so no
/// entry is moved into it whole. The scan bounded the list by the same `N` the
/// destination holds, so the push cannot fail; the arm is there because `push`
/// returns a `Result`.
///
/// The list is a `Bounded` in the builder, filled where it sits through its
/// `refill`, which checks the count the walk leaves (docs/adr/0065 §6 R7). One
/// held to its law (`lawful`) is filled from the start of the view's
/// (docs/adr/0065 §6 R8).
pub(super) fn into_builder_list(id: &str, gated: bool, lawful: bool) -> String {
    let fill = |indent: &str, walk: &str| fill_list(indent, walk);
    let refill = |source: &str| refill_from(source, lawful);
    if gated {
        let body = fill("                    ", "_l");
        format!(
            "match self.{id}.as_option() {{\n            \
                 Some(_l) => _out.{id}.{RUST_INSTALL}.{}|_vec| {{\n                    \
                     {body}\n                    \
                     Ok(())\n                \
                 }})?,\n            \
                 None => _out.{id} = {RUST_ABSENT},\n        \
             }}",
            refill("_l")
        )
    } else {
        let body = fill("            ", &format!("self.{id}"));
        format!(
            "_out.{id}.{}|_vec| {{\n            \
                 {body}\n            \
                 Ok(())\n        \
             }})?;",
            refill(&format!("self.{id}"))
        )
    }
}

/// The call that fills a builder's list from the view's list `source`: `refill(`,
/// or `refill_from(<its start>, ` for a list held to its law (docs/adr/0065 §6 R8).
fn refill_from(source: &str, lawful: bool) -> String {
    if lawful {
        format!("refill_from({source}.start(), ")
    } else {
        "refill(".to_string()
    }
}

/// `_vec`, which a `refill` hands over cleared, filled from the walk `walk`,
/// each entry pushed as its default and filled where it sits. The list is the
/// destination profile's, so it is reached through the list traits and not as
/// any one container (docs/adr/0077 §7).
fn fill_list(indent: &str, walk: &str) -> String {
    format!(
        "for _e in {walk}.iter() {{\n{indent}    \
             {RUNTIME_CODEC}::SceList::try_push(_vec, Default::default())?;\n{indent}    \
             if let Some(_slot) = {RUNTIME_CODEC}::SceList::last_mut(_vec) {{\n{indent}        \
                 _e.into_builder(_slot)?;\n{indent}    \
             }}\n{indent}\
         }}"
    )
}

/// `into_builder` of an element of a group (docs/adr/0065 §6 R4b): `src` is a
/// reference to the element the view holds and `dest` the place in the builder
/// it fills. A list is filled entry by entry, a body by its own view, and
/// anything else copied.
pub(super) fn into_builder_member(
    field: &CodecField,
    src: &str,
    dest: &str,
    lawful: bool,
) -> String {
    if field.is_repeat() || field.is_tlv_chain() {
        format!(
            "{dest}.{}|_vec| {{\n                    \
                 {}\n                    \
                 Ok(())\n                \
             }})?;",
            refill_from(src, lawful),
            fill_list("                    ", src)
        )
    } else if field.is_embed() {
        format!("{src}.into_builder(&mut {dest})?;")
    } else {
        format!("{dest} = *{src};")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::forge::model::ForgeDocument;
    use crate::DocumentLabel;

    /// The codec of the conformance resource `name`.
    fn codec(name: &str) -> CodecModel {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../tests/forge/resources")
            .join(format!("{name}.scxml"));
        let loaded = crate::load_forge_source(&path, &[])
            .unwrap_or_else(|e| panic!("{name} is readable: {e:?}"));
        let spelled = path.to_string_lossy();
        let parsed = crate::forge::parser::parse_forge_with_imports(
            loaded.text(),
            DocumentLabel::for_input_path(&spelled),
        )
        .unwrap_or_else(|e| panic!("{name} parses: {e:?}"))
        .unwrap_or_else(|| panic!("{name} is a forge document"));
        match parsed.document {
            ForgeDocument::Codec(m) => m,
            _ => panic!("{name} is a codec"),
        }
    }

    /// The field `id` of the codec of the conformance resource `name`.
    fn field_of(name: &str, id: &str) -> CodecField {
        codec(name)
            .fields
            .into_iter()
            .find(|f| f.id == id)
            .unwrap_or_else(|| panic!("{name} declares the field {id}"))
    }

    /// A chain that ends on the flag of its entries reads it off the carrier of
    /// its entry that declares it, at that carrier's place among the entry's
    /// fields, and a chain that ends with its frame reads no carrier.
    #[test]
    fn a_chain_that_carries_nothing_is_scanned_by_its_table() {
        let chain = field_of("codec_zenoh_ext_envelope", "extensions");
        let entry = codec("codec_zenoh_ext_entry");
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 0),
            Ok(ChainScanPlan {
                flag: true,
                depth: None,
                follows: (7, 1),
                carrier: 0,
                inputs: 0,
                admit: None,
            })
        );
        let chain = field_of("codec_tlv_chain_basic", "extensions");
        let entry = codec("codec_tlv_entry");
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 0),
            Ok(ChainScanPlan {
                flag: false,
                depth: Some(8),
                follows: (0, 0),
                carrier: 0,
                inputs: 0,
                admit: None,
            })
        );
    }

    /// A chain that carries a test of the entry before keeps its typed rule, and
    /// so does one whose flag is of a carrier its entry does not answer.
    #[test]
    fn a_chain_whose_rule_is_no_range_of_a_carrier_keeps_its_typed_rule_and_says_why() {
        let chain = field_of("codec_chain_prev_carrier", "entries");
        let entry = codec("codec_chain_prev_entry");
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 2),
            Err(ChainScanByType::CarriesATest)
        );
        // The entry's carrier read as a signed number is no carrier it answers.
        let chain = field_of("codec_zenoh_ext_envelope", "extensions");
        let mut entry = codec("codec_zenoh_ext_entry");
        entry.fields[0].sce_type = SceType::Int8;
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 0),
            Err(ChainScanByType::FlagOfNoCarrier)
        );
    }

    /// A chain that states which entries it admits reads them off the carrier
    /// its flag is of: the identity, whole, the header with the flag that ends
    /// the chain cleared and the mark among its bits, its known identities
    /// ascending (docs/adr/0199, amendment of 2026-12-10).
    #[test]
    fn a_chains_admission_is_read_off_the_carrier_its_flag_is_of() {
        let chain = field_of("codec_chain_admit", "extensions");
        let entry = codec("codec_chain_admit_entry");
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 0),
            Ok(ChainScanPlan {
                flag: true,
                depth: Some(4),
                follows: (7, 1),
                carrier: 0,
                inputs: 0,
                admit: Some(AdmissionSpans {
                    carrier: "header".to_string(),
                    id_shift: 0,
                    // The header with the flag that ends the chain cleared, the
                    // mark among its bits: the identity is whole.
                    id_mask: 0x7f,
                    stated_shift: 0,
                    mandatory: 4,
                    known: vec![
                        KnownSpan {
                            id: 1,
                            refuse: false,
                            feature: None,
                            body: None,
                        },
                        KnownSpan {
                            id: 2,
                            refuse: true,
                            feature: None,
                            body: None,
                        },
                    ],
                    reserved: None,
                    // The header is the entry's first field, one byte.
                    body_at: Some(1),
                    // The mark is a bit of the header `entry-id` reads, which
                    // a gate after the chain compares whole.
                    gates_read_identity: true,
                }),
            })
        );
        // Ended by a flag of another carrier, the chain's scan is no table, and
        // the Rust backend refuses an admission it cannot judge.
        let mut chain = chain;
        if let BitSize::TlvChain { terminate_on, .. } = &mut chain.bit_size {
            *terminate_on = crate::forge::model::TlvTerminateStrategy::EntryFlag {
                flag_name: "W".to_string(),
            };
        }
        let mut entry = codec("codec_chain_admit_entry");
        let mut other = entry.fields[0].clone();
        other.id = "more".to_string();
        other.flags = vec![FlagDef {
            name: "W".to_string(),
            bit: 0,
            width: 1,
            value: None,
            value_text: String::new(),
            fixed: None,
            fixed_text: String::new(),
            line: None,
        }];
        entry.fields.push(other);
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 0),
            Err(ChainScanByType::AdmissionOfAnotherCarrier)
        );
    }

    /// A chain that carries whether the entry before it was a marker
    /// (`<sce:entry-flag-bind>`) and states which entries it admits is scanned by
    /// its table, the input it carries among those the scan hands each entry and
    /// its admission read off the carrier its flag is of; the same chain with no
    /// admission keeps its typed rule (docs/adr/0173 decisions 4 and 5).
    #[test]
    fn a_chain_that_carries_a_test_and_states_its_admission_is_scanned_by_its_table() {
        let chain = field_of("codec_admission_query", "exts");
        let entry = codec("codec_zenoh_value_entry");
        let plan = chain_scan_plan(&chain, &entry.fields, 1).expect("the chain is scanned");
        assert_eq!(
            (
                plan.flag,
                plan.depth,
                plan.follows,
                plan.carrier,
                plan.inputs
            ),
            (true, Some(4), (7, 1), 0, 1)
        );
        let spans = plan.admission().expect("the chain states its admission");
        assert_eq!((spans.id_mask, spans.mandatory), (0x7f, 4));
        assert_eq!(
            spans
                .known
                .iter()
                .map(|k| (k.id, k.refuse))
                .collect::<Vec<_>>(),
            [(0x04, false), (0x43, true)]
        );
        let mut unadmitted = chain;
        if let BitSize::TlvChain { admission, .. } = &mut unadmitted.bit_size {
            *admission = None;
        }
        assert_eq!(
            chain_scan_plan(&unadmitted, &entry.fields, 1),
            Err(ChainScanByType::CarriesATest)
        );
    }

    /// A chain that states its admission carries one flag from one entry to
    /// the next; one that would carry two is refused by its binds on every
    /// backend, Rust among them, before any backend prints it, and the same
    /// chain carrying one is not (docs/adr/0229, R-C).
    #[test]
    fn a_chain_that_states_its_admission_and_carries_two_flags_is_refused_by_name() {
        let carrying_one = codec("codec_admission_query");
        assert_eq!(
            super::super::chain_admission_carry_refusal(&carrying_one),
            None
        );
        let mut carrying_two = carrying_one;
        let exts = carrying_two
            .fields
            .iter_mut()
            .find(|f| f.id == "exts")
            .expect("the codec holds its chain");
        let BitSize::TlvChain { entry_binds, .. } = &mut exts.bit_size else {
            panic!("exts is a chain");
        };
        let mut second = entry_binds[0].clone();
        second.input = "after_value".to_string();
        second.previous_entry_id = 0x43;
        entry_binds.push(second);
        let refusal = "codec 'codec_admission_query': the <sce:tlv-chain id='exts'>, which \
                       states which entries it admits, carries 2 flags from one entry to the \
                       next (<sce:entry-flag-bind input='after_shm'>, \
                       <sce:entry-flag-bind input='after_value'>), and a chain that states its \
                       admission carries one";
        assert_eq!(
            super::super::chain_admission_carry_refusal(&carrying_two).as_deref(),
            Some(refusal)
        );
        for lang in crate::generator::Language::ALL {
            assert_eq!(
                super::super::codec_construct_refusal(*lang, &carrying_two, &[]).as_deref(),
                Some(refusal),
                "{lang:?}"
            );
        }
    }

    /// docs/adr/0199, amendment of 2026-12-10: a chain whose document reads
    /// none of its bodies has no rules, and one a set reads a body of by a
    /// codec of its own is ruled, reading from the byte a body starts at, by
    /// no codec its document names; a set's body of another chain rules none.
    #[test]
    fn a_chain_a_set_reads_a_body_of_is_ruled_from_the_byte_its_body_starts_at() {
        let chain = field_of("codec_chain_admit", "extensions");
        let entry = codec("codec_chain_admit_entry");
        let plan = chain_scan_plan(&chain, &entry.fields, 0).expect("the chain is scanned");
        let site = ("codec_chain_admit", "extensions");
        let set = |chain: &str| crate::forge::model::AdmissionSetDecl {
            name: "audit".to_string(),
            refuse_unknown_mandatory: true,
            refuse_reserved: false,
            refuse_unread_body: true,
            bodies: vec![crate::forge::model::SetBodyDecl {
                chain: chain.to_string(),
                id: 1,
                id_text: "0x1".to_string(),
                codec: "audit_body".to_string(),
                line: None,
            }],
            line: None,
        };
        let context = plan.context("CODEC_CHAIN_ADMIT_EXTENSIONS_SCAN", site, &[]);
        assert!(context["admit"]["rules"].is_null(), "{context}");
        let context = plan.context(
            "CODEC_CHAIN_ADMIT_EXTENSIONS_SCAN",
            site,
            &[set("elsewhere")],
        );
        assert!(context["admit"]["rules"].is_null(), "{context}");
        let context = plan.context(
            "CODEC_CHAIN_ADMIT_EXTENSIONS_SCAN",
            site,
            &[set("extensions")],
        );
        let rules = &context["admit"]["rules"];
        assert_eq!(rules["name"], "CODEC_CHAIN_ADMIT_EXTENSIONS_RULES");
        assert_eq!(rules["reads"], true);
        assert_eq!(rules["body_at"], 1);
        assert_eq!(rules["bodies"], serde_json::json!([]));
        assert!(rules["reserved"].is_null(), "{rules}");
    }

    /// Every reason a scan keeps its typed rule is named, each by its own words.
    #[test]
    fn every_reason_a_scan_keeps_its_typed_rule_is_named() {
        let named: std::collections::BTreeSet<String> = ChainScanByType::ALL
            .iter()
            .map(|why| why.to_string())
            .collect();
        assert_eq!(named.len(), ChainScanByType::ALL.len());
        assert!(named.iter().all(|why| !why.is_empty()));
    }

    /// The carriers an entry answers are its unsigned flags carriers, each by its
    /// place among the fields and the field the view holds it in.
    #[test]
    fn an_entry_answers_each_unsigned_flags_carrier_by_its_place() {
        assert_eq!(
            entry_carriers_context(&codec("codec_zenoh_ext_entry").fields),
            serde_json::json!({ "arms": [{ "place": 0, "id": "header" }] })
        );
        assert_eq!(
            entry_carriers_context(&codec("codec_chain_prev_carrier").fields),
            serde_json::json!({ "arms": [{ "place": 0, "id": "head" }] })
        );
    }

    /// The scan of the list `field` of the codec `m`, read at an entry point.
    fn scan_of(m: &CodecModel, field: &CodecField) -> String {
        repeat_decode_stmt(&ViewList {
            field,
            fields: &m.fields,
            entry: "CodecRepeatElemView",
            inputs: &[],
            decode_arg: "",
            law: None,
            site: ReadSite::Entry,
        })
    }

    /// A view's list counts its entries in a `u32`, so its scan refuses a
    /// count past it, and an entry past it of a list read to the end of the
    /// frame, as past the list's bound, the refusal the table's walker gives
    /// (docs/adr/0180, D2); a list the protocol bounds within a `u32` is
    /// refused past its own bound and no other.
    #[test]
    fn a_views_list_is_refused_past_the_entries_its_count_holds() {
        let zbuf = codec("codec_zenoh_value_zbuf");
        let slices = zbuf
            .fields
            .iter()
            .find(|f| f.id == "slices")
            .expect("codec_zenoh_value_zbuf declares slices");
        let scan = scan_of(&zbuf, slices);
        assert!(
            scan.contains(
                "if _n > 4294967295 {\n                cursor.fail(CodecError::TooManyElements);"
            ),
            "a count of a u64 past a u32 is read as entries:\n{scan}"
        );

        let to_end = codec("codec_until_eof_basic");
        let msgs = to_end
            .fields
            .iter()
            .find(|f| f.id == "msgs")
            .expect("codec_until_eof_basic declares msgs");
        let scan = scan_of(&to_end, msgs);
        assert!(scan.contains("if _count == 64 {"), "{scan}");
        assert!(!scan.contains("4294967295"), "{scan}");
        let mut unbounded = msgs.clone();
        unbounded.max_count = None;
        let scan = scan_of(&to_end, &unbounded);
        assert!(
            scan.contains("if _count == 4294967295 {"),
            "a list read to the end of the frame is read past a u32 of entries:\n{scan}"
        );

        let counted = codec("codec_repeat_unconditional_count");
        let links = counted
            .fields
            .iter()
            .find(|f| f.id == "links")
            .expect("codec_repeat_unconditional_count declares links");
        let scan = scan_of(&counted, links);
        assert!(!scan.contains("4294967295"), "{scan}");
    }
    /// The hook trait of a view that is a table of its build answers its table
    /// for each entry the table shows: by the `ChainHook` of the entry's type
    /// for the codec's own chains, then by the hook trait of each codec the read
    /// hands its hook to; the hook the table is handed is the adapter over it.
    /// The hook trait of a view that is no table declares the same items, and
    /// answers by the codecs it hands its hook to alone, naming no table of its
    /// own chains' entries.
    #[test]
    fn a_hook_answers_the_table_of_its_view_by_the_type_of_the_entry_shown() {
        let m = codec("codec_chain_admit");
        let import = crate::forge::model::ForgeImport {
            src: "codec_chain_admit_entry.scxml".to_string(),
            kind: crate::forge::model::ForgeKind::Codec,
            alias: "codec_chain_admit_entry".to_string(),
            member: None,
            line: None,
            embed_dispatch: None,
            flag_binds: Vec::new(),
            presence: None,
            requires: None,
            arguments: Default::default(),
        };
        let imports = [resolve_single_import(
            &import,
            &crate::generator::Language::Rust,
            &crate::ForgeCompileOptions::default(),
        )];
        let cfgs = std::collections::BTreeMap::new();
        let entry = "super::codec_chain_admit_entry::CodecChainAdmitEntryView";
        let child = "super::codec_chain_admit_entry::CodecChainAdmitEntryHook<'f>";
        let tabled = hook_item(&m, &imports, &cfgs, true);
        for answer in [
            format!("if entry == <{entry} as {RUNTIME_TABLE}::TableType>::TABLE.key() {{"),
            format!("return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {entry}>>::ADMITS);"),
            format!("if let Some(shown) = entry.as_view::<{entry}>() {{"),
            format!("if let Some(admits) = <Self as {child}>::table_admits(self, entry) {{"),
            format!(
                "return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {entry}>>::admission(self, site));"
            ),
            format!("<Self as {RUNTIME_CODEC}::ChainHook<'f, {entry}>>::refused(self, site, refused);"),
            format!(
                "if let Some(set) = <Self as {child}>::table_admission(self, entry, site) {{"
            ),
            format!("        <Self as {child}>::table_refused(self, entry, site, refused)\n    }}"),
            format!(
                "impl<'f, H: ?Sized + CodecChainAdmitHook<'f>> {RUNTIME_TABLE}::TableHook<'f> for CodecChainAdmitTableHook<'_, H> {{"
            ),
            "<H as CodecChainAdmitHook<'f>>::table_admission(self.0, entry, site)".to_string(),
            "<H as CodecChainAdmitHook<'f>>::table_refused(self.0, entry, site, refused);".to_string(),
        ] {
            assert!(tabled.contains(&answer), "{answer}\n---\n{tabled}");
        }
        let printed = hook_item(&m, &imports, &cfgs, false);
        let public = |item: &str| -> Vec<String> {
            item.lines()
                .map(str::trim)
                .filter(|line| line.starts_with("pub ") || line.starts_with("fn "))
                .map(str::to_string)
                .collect()
        };
        assert_eq!(public(&printed), public(&tabled), "{printed}");
        assert!(
            printed.contains(&format!(
                "if let Some(admits) = <Self as {child}>::table_admits(self, entry) {{"
            )),
            "{printed}"
        );
        assert!(!printed.contains("TableType"), "{printed}");
        assert!(!printed.contains("as_view::<"), "{printed}");
        // The answer of the hook traits the read hands its hook to is the
        // method's last expression, never a branch that returns true.
        for item in [&tabled, &printed] {
            assert!(
                !item.contains("table_refused(self, entry, site, refused) {"),
                "{item}"
            );
        }
        assert!(
            printed.contains(&format!(
                "        <Self as {child}>::table_refused(self, entry, site, refused)\n    }}"
            )),
            "{printed}"
        );
    }

    /// A use line is kept where the unit's code names what it brings in, and
    /// a use line is no code: a name the unit's import alone spells, as a
    /// unit whose lists its table reads spells the runtime's list, is
    /// removed from the line, and a line that brings in nothing named goes.
    #[test]
    fn an_import_is_no_use_of_the_name_it_brings_in() {
        let uses = [
            NamedUse {
                gate: String::new(),
                path: "sce_forge_runtime::codec".to_string(),
                names: vec!["Bounded".to_string(), "ListView".to_string()],
            },
            NamedUse {
                gate: "#[cfg(feature = \"entry\")]".to_string(),
                path: "super::entry".to_string(),
                names: vec!["EntryView".to_string()],
            },
        ];
        let unit = |body: &str| -> String {
            format!(
                "{}\n{}\npub use super::other::{{\n    ListView as Other,\n}};\n// ListView, EntryView\n{body}\n",
                uses[0].stmt(),
                uses[1].stmt()
            )
        };
        let tabled = keep_named_uses(unit("pub type Data = Bounded<u8, 4>;"), &uses);
        assert!(
            tabled.contains("use sce_forge_runtime::codec::Bounded;\n"),
            "{tabled}"
        );
        assert!(!tabled.contains("{Bounded, ListView}"), "{tabled}");
        assert!(!tabled.contains("use super::entry::EntryView;"), "{tabled}");
        assert!(!tabled.contains("feature = \"entry\""), "{tabled}");
        let printed = keep_named_uses(
            unit("pub type Data<'a> = Bounded<ListView<'a, EntryView, 0>, 4>;"),
            &uses,
        );
        assert!(printed.contains(&uses[0].stmt()), "{printed}");
        assert!(printed.contains(&uses[1].stmt()), "{printed}");
    }
}

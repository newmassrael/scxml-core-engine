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
use crate::forge::chain_tables::ChainTableEntry;
use crate::forge::shared_chain_bodies::{
    chain_body_reads, table_numbers, ChainBodyReads, NumberedBodies,
};

/// The Rust spelling of the view of the codec imported as `alias`, where it
/// names a type: `{Type}View`, with the `<'a>` its view carries.
pub(super) fn view_type(imports: &[ImportContext], alias: &str, type_name: &str) -> String {
    format!(
        "{type_name}View{}",
        view_lifetime(import_codec_view_borrowed(imports, alias))
    )
}

/// The view of the entry codec `entry` of a chain, an import of `imports`, by
/// the path of its unit's module, with the `<'a>` it carries.
pub(super) fn entry_view(entry: &ImportContext, imports: &[ImportContext]) -> String {
    format!(
        "{}::{}",
        entry.module,
        view_type(imports, &entry.alias, &entry.type_name)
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

/// Whether the view of the codec imported as `alias` is read by its value
/// read, which a read into a place stores there whole
/// ([`CodecModel::view_is_read_by_value`]). A view read in place holds such a
/// body by one call of its value read, stored where the place stands, and makes
/// no default of it first (docs/adr/0227, amendment of 2026-12-18): its read
/// into place would store that same value read whole.
pub(super) fn read_by_value(imports: &[ImportContext], alias: &str) -> bool {
    imports
        .iter()
        .find(|i| i.alias == alias && i.kind == "codec")
        .is_some_and(import_read_by_value)
}

/// [`read_by_value`] of the import `codec`: `false` of one whose model the
/// enrichment did not read, whose body is read into its place, which is sound
/// for every view.
fn import_read_by_value(codec: &ImportContext) -> bool {
    codec
        .codec_model
        .as_deref()
        .is_some_and(CodecModel::view_is_read_by_value)
}

/// The type of a list field of a view: a `sce_forge_runtime::view::ListView` read by
/// the marker type `walk` ([`list_walk`]), `K` being how many flag inputs an entry's decode
/// takes, held as a list inside the bounds of list field `field` of the codec
/// whose fields are `fields` (`rust_list_bound_args`; docs/adr/0065
/// §6 R2, R7).
///
/// A list `headed` (`codec_totality::held_by_its_first_entry`) is held as its
/// first entry and the list after it (`NonEmptyListView`): the view's default
/// holds it, and a `ListView` of one entry or more has none. Any other gated
/// list is an `Option` of a `ListView`, whose default is the absent list.
pub(super) fn list_type(
    walk: &str,
    inputs: usize,
    field: &CodecField,
    fields: &[CodecField],
    // The list's law where its entries say an input it hands them
    // (`rust_source::law_type`; docs/adr/0065 §6 R8).
    law: Option<&str>,
    headed: bool,
) -> String {
    let bounds = super::rust_list_bound_args(field, fields);
    let gated = field.present_if.is_some();
    let list = if headed {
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
/// place, the walk the scan of a chain of the codec held at its site reads by ([`scan_walk`]). No
/// list names it as its type, and it is visible to the modules of the set alone (docs/adr/0140).
pub(super) fn entry_held_walk_name(type_name: &str) -> String {
    format!("{type_name}HeldWalk")
}

/// The name of the walk the scan of list field `field` of codec `codec` held in place reads by
/// ([`scan_walk`]), where the list has a walk of its own ([`walk_name`]):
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
/// (docs/adr/0225, D6), and the hook of the bodies of the entry codec of each
/// of `bodies`, the chains of `m` that state an admission, which the walk of
/// every such chain over that entry asks for (docs/adr/0225, D7, amendment of
/// 2026-12-20), less those whose keep the views hand the read, which asks for
/// their bodies by the admission it is handed ([`handed_chain`]). `None` where
/// a codec the read hands its hook to is read only in a build with a feature
/// (`import_cfgs`), which the trait asks for through a trait of `m`'s own
/// module, or where a chain reads its bodies by a type of `m`'s own module.
pub(super) fn hook_bounds(
    m: &CodecModel,
    imports: &[ImportContext],
    (import_cfgs, bodies): (
        &std::collections::BTreeMap<String, String>,
        &[ChainBodiesPlan],
    ),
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
    for plan in bodies {
        if plan.own {
            return None;
        }
        if let Some(hook) = plan.hook_at(lifetime) {
            push_once(&mut bounds, hook);
        }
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
    (tabled, bodies): (bool, &[ChainBodiesPlan]),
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
    // The views the bodies of the codec's own chains are read as, which the
    // read shows its hook (docs/adr/0225, D7, amendment of 2026-12-20): the
    // hook of the bodies of each chain's entry codec, every chain over one
    // entry that states an admission asking for the same, since the walk of
    // each is one instance at those bodies, those of a chain that reads none
    // among them.
    for plan in bodies {
        if let Some(hook) = plan.hook_at("'f") {
            push_once(&mut bounds, hook);
        }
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
            table_answers(&[], &[], std::slice::from_ref(&child))
        );
        let off = format!(
            " {{
{}}}",
            table_answers(&[], &[], &[])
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
    let own_bodies: Vec<OwnBodies> = if tabled {
        bodies
            .iter()
            .filter(|plan| plan.reads())
            .map(|plan| OwnBodies {
                site: chain_site_name(&m.name, &plan.field),
                bodies: plan.bodies.clone(),
            })
            .collect()
    } else {
        Vec::new()
    };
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
         /// printed read shows it.\n\
         #[allow(dead_code)]\n\
         pub struct {adapter}<'h, H: ?Sized>(pub &'h mut H);\n\
         \n\
         impl<'f, H: ?Sized + {name}<'f>> {RUNTIME_TABLE}::TableHook<'f> for {adapter}<'_, H> {{\n    \
             fn entry(\n        \
                 &mut self,\n        \
                 site: {RUNTIME_CODEC}::ChainSite,\n        \
                 bytes: &'f [u8],\n        \
                 entry: {RUNTIME_TABLE}::ShownEntry<'_, 'f>,\n    \
             ) -> Result<(), {RUNTIME_CODEC}::EntryRefused> {{\n        \
                 <H as {name}<'f>>::show_table_entry(self.0, site, bytes, entry).unwrap_or(Ok(()))\n    \
             }}\n\
         \n    \
             fn read_body(\n        \
                 &mut self,\n        \
                 reader: &mut {RUNTIME_CODEC}::SceReader<'f>,\n        \
                 admit: &{RUNTIME_CODEC}::ChainAdmit,\n        \
                 entry_of: ({RUNTIME_CODEC}::ChainSite, u64),\n        \
                 rank: Option<u32>,\n        \
                 entry: &'f [u8],\n    \
             ) {{\n        \
                 <H as {name}<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);\n    \
             }}\n\
         }}\n",
        answers = table_answers(own, &own_bodies, &children),
    )
}

/// The name of the hook a view's table read is handed ([`hook_item`]):
/// `{Codec}TableHook`, `type_name` being the codec's type name.
pub(super) fn table_hook_name(type_name: &str) -> String {
    format!("{type_name}TableHook")
}

/// How the bodies of one of a codec's own chains are read, as its hook
/// trait's read of a table's bodies names it ([`table_answers`]).
struct OwnBodies {
    /// The constant of the chain's site ([`chain_site_name`]).
    site: String,
    /// The path of the type that reads its bodies ([`ChainBodiesPlan::bodies`]).
    bodies: String,
}

/// The methods by which a hook trait answers a view's table for the entries it
/// shows (docs/adr/0180, D4): the `ChainHook` of each of `entries`, the entry
/// types of the codec's own chains, first, then each hook trait of
/// `children`, the codecs the read hands its hook to; `None` for an entry of
/// a type none of them holds. And the read of the body of a known identity of
/// an entry the table admitted (docs/adr/0225, D7, amendment of 2026-12-20
/// and fifth amendment): by the bodies of each of `bodies`, each of the
/// codec's own chains a codec reads a body of ([`ChainBodiesPlan`]), the
/// runtime's one body step (`body_step`) at those bodies and the hook, then by
/// each hook trait of `children`; `false` for a chain of a site none of them
/// holds.
fn table_answers(entries: &[String], bodies: &[OwnBodies], children: &[String]) -> String {
    let used = !(entries.is_empty() && children.is_empty());
    let (entry, site, bytes) = if used {
        ("entry", "site", "bytes")
    } else {
        ("_entry", "_site", "_bytes")
    };
    let mut shows = String::new();
    for e in entries {
        shows.push_str(&format!(
            "        if let Some(shown) = {entry}.as_view::<{e}>() {{\n            \
                 return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {e}>>::entry(\n                \
                     self, {site}, shown, {bytes},\n            \
                 ));\n        \
             }}\n"
        ));
    }
    for c in children {
        shows.push_str(&format!(
            "        if let Some(shown) = <Self as {c}>::show_table_entry(self, {site}, {bytes}, {entry}) {{\n            \
                 return Some(shown);\n        \
             }}\n"
        ));
    }
    let [reader, admit, entry_of, rank, body] = if bodies.is_empty() && children.is_empty() {
        ["_reader", "_admit", "_entry_of", "_rank", "_entry"]
    } else {
        ["reader", "admit", "entry_of", "rank", "entry"]
    };
    let mut reads = String::new();
    for OwnBodies {
        site: chain_site,
        bodies,
    } in bodies
    {
        reads.push_str(&format!(
            "        if {entry_of}.0 == {chain_site} {{\n            \
                 {RUNTIME_CODEC}::body_step::<{bodies}, Self>({admit}, {reader}, self, {entry_of}, {rank}, {body});\n            \
                 return true;\n        \
             }}\n"
        ));
    }
    // The children answer as one expression, the last of the function: `false`
    // where there is none, else their reads joined by `||`, so the first child
    // that reaches the body ends the search and no `if` returns a literal.
    let answered = if children.is_empty() {
        "false".to_string()
    } else {
        children
            .iter()
            .map(|c| {
                format!(
                    "<Self as {c}>::read_table_body(self, {reader}, {admit}, {entry_of}, {rank}, {body})"
                )
            })
            .collect::<Vec<_>>()
            .join("\n            || ")
    };
    format!(
        "    /// Show `entry`, an entry of the chain `site` the view's table read, to the\n    \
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
             /// Read the body of the entry of the chain `entry_of.0` whose identifier\n    \
             /// carrier is `entry_of.1`, which the view's table admitted by `admit` with\n    \
             /// the rank `rank` and which occupies `entry`, by the bodies of its set, and\n    \
             /// show its view to the hook where it looks at it (docs/adr/0225, D7,\n    \
             /// amendments of 2026-12-20 and fifth amendment); a body refused is\n    \
             /// recorded in `reader`. `false` where the read reaches no body of the chain.\n    \
             #[doc(hidden)]\n    \
             fn read_table_body(\n        \
                 &mut self,\n        \
                 {reader}: &mut {RUNTIME_CODEC}::SceReader<'f>,\n        \
                 {admit}: &{RUNTIME_CODEC}::ChainAdmit,\n        \
                 {entry_of}: ({RUNTIME_CODEC}::ChainSite, u64),\n        \
                 {rank}: Option<u32>,\n        \
                 {body}: &'f [u8],\n    \
             ) -> bool {{\n\
         {reads}        {answered}\n    \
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
    let inputs = list_entry_thread_args(
        f,
        Some(imp),
        m,
        crate::generator::Language::Rust,
        &c11_source::Derived::default(),
    )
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
    /// Whether the entry's body is read on the build's hot path, as [`walk_item`]
    /// takes it.
    pub hot: bool,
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
        hot,
    } = *list;
    let own = walk_name(codec, field);
    match shared {
        Some(imp) => {
            let ty = format!("{}::{}", imp.module, entry_walk_name(&imp.type_name));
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
                hot,
            }),
            ty: own,
        },
    }
}

/// The walk the scan of the chain `list` reads its entries by, `held` where the body that
/// scans it holds both itself and the loop of the scan in place: a form held in place of a hot
/// body (docs/adr/0140) and a chain scanned by a rule of its own type, whose loop is its
/// site's. Every other scan reads by the list's walk ([`list_walk`]), which reads each entry by
/// its entry point: the loop is then the walk its set shares, one instance for every site only
/// where every site names one walk, one that reads its last entry in place among them, whose
/// entry that walk reads in place where the entry is hot ([`walk_item`]). A held one reads each
/// entry by its form held in place, as every read of a hot body does: by the walk held in place
/// the entry's module writes ([`entry_held_walk_name`]) where the list shares its entry's walk,
/// the entry of a hot body being hot; and where the list has a walk of its own, by one the
/// parent's module writes beside it ([`held_walk_name`]), which carries from one entry to the
/// next what the list's walk carries, by that walk's own `advance`.
pub(super) fn scan_walk(list: &WalkedList<'_>, held: bool) -> ScanWalk {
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
    match (held, shared) {
        (false, _) => ScanWalk {
            name: list_walk(list).ty,
            item: None,
        },
        (true, Some(imp)) => ScanWalk {
            name: format!("{}::{}", imp.module, entry_held_walk_name(&imp.type_name)),
            item: None,
        },
        (true, None) => {
            let name = held_walk_name(codec, field);
            let item = held_walk_item(&HeldWalk {
                held: &name,
                walk: &walk_name(codec, field),
                entry,
                entry_ty,
                hook,
                inputs,
                vis: "",
            });
            ScanWalk {
                name,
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
/// reads each entry by its form held in place: the walk the scan of a chain of the codec held at
/// its site reads by ([`scan_walk`]). No list names it, so it is visible to the modules of the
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
            hot,
        })
    );
    if !hot {
        return shared;
    }
    format!(
        "{shared}\n\
         /// How a chain of `{struct_name}` whose loop a body on the build's hot path holds in\n\
         /// place reads its entries (docs/adr/0140; docs/adr/0225, D7): each by its form held\n\
         /// in place, where the walk of its lists, which every other scan reads by, reads each\n\
         /// by its entry point. No list names it as its type.\n\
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
    /// Whether the entry's body is read on the build's hot path, so its view has a form
    /// held in place the walk reads one entry by where a site asks for it.
    hot: bool,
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
/// the entry's hook trait (docs/adr/0171), which it hands the entry's read (docs/adr/0130), and
/// into the one place the scan has for an entry: by the entry view's read into its place
/// (docs/adr/0227, amendment of 2026-12-26). The walk calls the entry's entry points, whatever
/// the body that holds the list (docs/adr/0140), and the walk of a hot entry (`hot`) reads by
/// the entry's form held in place the one entry a site reads in place
/// (`ListWalkWith::read_into_in_place`, docs/adr/0225, D7, fifteenth amendment): the walk of
/// every other entry leaves that read to the trait, which makes it the scan's.
fn walk_item(of: &EntryWalk<'_>) -> String {
    let EntryWalk {
        walk,
        entry,
        entry_ty,
        hook,
        inputs,
        advance,
        hot,
    } = *of;
    let call_args: String = (0..inputs).map(|i| format!(", _a[{i}]")).collect();
    let advance = advance.join(" ");
    let in_place = if hot {
        format!(
            "\n    \
                 #[inline(always)]\n    \
                 fn read_into_in_place(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; {inputs}], _h: &mut H) {{\n        \
                     *_out = {entry}::read_with{held_form}(_r{call_args}, _h);\n    \
                 }}\n",
            held_form = ReadSite::Hot.suffix(),
        )
    } else {
        String::new()
    };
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
             fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; {inputs}], _h: &mut H) {{\n        \
                 {entry}::read_into_with(_r, _out{call_args}, _h);\n    \
             }}\n\
         {in_place}}}\n"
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
/// `advance`, so the two walks of one list carry by one text. The walk a chain's scan held in
/// place reads by ([`scan_walk`]), with the view's hook as [`walk_item`]'s is; no list names it.
/// A form held in place builds a value, so the scan's place is written with that value whole, in
/// the body that holds the loop, where the compiler sees the value and the place alike.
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
             fn read_into_with(_r: &mut SceReader<'f>, _out: &mut Self::Entry<'f>, _a: &[u8; {inputs}], _h: &mut H) {{\n        \
                 *_out = {entry}::read_with{held_form}(_r{call_args}, _h);\n    \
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
    /// Whether the list is held as its first entry and the list after it
    /// (`codec_totality::held_by_its_first_entry`), as its type is
    /// ([`list_type`]): its scan keeps the first entry it reads
    /// ([`Self::build`]).
    pub headed: bool,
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

    /// What the scan of a list held as its first entry and the list after it
    /// opens with ([`Self::headed`]): the first entry it keeps, none before it
    /// reads one, and for a repeat, whose scan is its own lines, where that
    /// entry ends; a chain's keep notes where ([`tlv_chain_decode_stmt`]).
    fn keeping_first(&self) -> &'static str {
        if !self.headed {
            ""
        } else if self.field.is_tlv_chain() {
            "let mut _first = None;\n            "
        } else {
            "let mut _first = None;\n            let mut _first_end = 0;\n            "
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
    /// reached on a frame read whole. Each constructor answers an `Option`, and
    /// the frame's reader records the refusal of the one that answers none
    /// (`SceReader::require`), so the list is held in no `Result`: one writes its
    /// refusal over the length of the list's bytes, which the compiler then
    /// stores in pieces (docs/adr/0128, amendment of 2026-12-26).
    fn build(&self) -> String {
        let list = format!("ListView::new(_rest, _count, [{}])", self.start_args());
        // A list held as its first entry and the list after it (`list_type`)
        // is made of the first entry the scan read and kept (`_first`), and the
        // bytes past where it ended (`_first_end`), so no entry is read again
        // (docs/adr/0180, D6).
        let bounded = if self.headed {
            format!(
                "cursor.require({RUNTIME_CODEC}::NonEmptyListView::scanned({list}, _first, _first_end), CodecError::NeedMoreBytes).and_then(|_l| cursor.require(Bounded::new(_l), CodecError::TooManyElements))"
            )
        } else {
            format!("cursor.require(Bounded::new({list}), CodecError::TooManyElements)")
        };
        // Each entry the scan read was read under the start, so the list follows
        // its law and this refusal is never reached either (docs/adr/0065 §6 R8).
        // The scan judged each entry as it read it, so the list is held to its
        // law from that judgement and not read again.
        match self.law {
            Some(_) => format!(
                "{bounded}.and_then(|_l| cursor.require(_law.lawful(_l), CodecError::PresentIfMismatch))"
            ),
            None => bounded,
        }
    }

    /// The field's value, from `build`, as the field holds it (docs/adr/0128):
    /// on a frame that failed it is the field's default, and the reader keeps
    /// the first refusal.
    ///
    /// A gated list is the `Option` the field holds, as `build` answers it: the
    /// absent list where a constructor refused. A gated list of one entry or
    /// more may be a `ListView` held to that fewest ([`list_type`]), which has
    /// no default of its own, so no default of the list is asked for, here or
    /// by the arm of a group that takes it (`rust_group_storage`).
    fn value(&self) -> String {
        let list = self.build();
        if self.field.present_if.is_some() {
            list
        } else {
            format!("{list}.unwrap_or_default()")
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
        let first = if list.headed {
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
    // docs/adr/0100 §5.1: a list that ends before a byte its element names no
    // arm for reads each entry through the reader's `unmatched_entry`, which
    // ends the list where the element answers `TagUnmatched` and refuses an
    // entry an arm names past the bound before it is held, as the eager decode
    // does; the entries it counts are the ones the walk reads again.
    let scan_unmatched = |indent: &str| {
        let call = format!("{entry}::read_with{held}(cursor{decode_arg}, _hook)");
        let step = if list.law.is_some() {
            format!("\n{indent}    _law.step(&_e);")
        } else {
            String::new()
        };
        let first = if list.headed {
            format!(
                "\n{indent}    \
                 if _first.is_none() {{\n{indent}        \
                     _first_end = _rest.len() - cursor.remaining();\n{indent}        \
                     _first = Some(_e);\n{indent}    \
                 }}"
            )
        } else {
            String::new()
        };
        format!(
            "while let Some(_e) = cursor.unmatched_entry(_count == {max_count}, |cursor| {call}) \
             {{{step}{first}\n{indent}    \
                 _count += 1;\n{indent}\
             }}"
        )
    };
    let judging = format!("{}{}", list.judging(), list.keeping_first());
    let value = list.value();
    match &field.present_if {
        None if matches!(count_ref, CountRef::UntilUnmatched) => {
            let scan = scan_unmatched("            ");
            format!(
                "{{\n            \
                     {SCAN_OPEN}\n            \
                     {judging}{scan}\n            \
                     _out.{id} = {value};\n        \
                 }}"
            )
        }
        Some(pred) if matches!(count_ref, CountRef::UntilUnmatched) => {
            let test = present_if_test_literal(
                list.fields,
                pred,
                crate::generator::Language::Rust,
                &c11_source::Derived::default(),
            );
            let scan = scan_unmatched("            ");
            format!(
                "if {test} {{\n            \
                     {SCAN_OPEN}\n            \
                     {judging}{scan}\n            \
                     _out.{id} = {value};\n        \
                 }} else {{\n            \
                     _out.{id} = None;\n        \
                 }}"
            )
        }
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
                CountRef::UntilUnmatched => unreachable!("read by its own scan above"),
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
            let test = present_if_test_literal(
                list.fields,
                pred,
                crate::generator::Language::Rust,
                &c11_source::Derived::default(),
            );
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
                CountRef::UntilUnmatched => unreachable!("read by its own scan above"),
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
    /// The walk the scan reads an entry by ([`scan_walk`]): the list's walk, or the
    /// walk held in place where the scan's loop is held in place in the form held in
    /// place of a hot body (docs/adr/0140). Either carries from one entry to the next
    /// what a walk of the list carries.
    pub walk: &'a str,
    /// How the scan reads the chain's rule.
    pub by: ScanBy<'a>,
    /// Who makes the keep the walk is handed.
    pub keep: KeepBy<'a>,
    /// What the scan notes of each entry it counts beside the count.
    pub notes: ChainNotes<'a>,
}

/// Who makes the keep a view's walk of a chain is handed (`Kept`,
/// docs/adr/0225, D7).
#[derive(Debug, Clone, Copy)]
pub(super) enum KeepBy<'a> {
    /// The read that walks the chain, of what its view keeps and notes.
    Read,
    /// The view that calls the one read of its shape, which names the keep by
    /// this parameter ([`chain_keep_param`]): the views of the shape keep of
    /// the chain what each of them names, so each makes the keep over the
    /// places of its own ([`handed_keep`]; docs/adr/0225, D4, amendment of
    /// 2026-12-26).
    Caller(&'a str),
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
    /// where the scan's admission states every one of them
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
    /// How the bodies of the chain's known identities are read, whose sum of
    /// places the view keeps a body as its view by ([`ChainBodiesPlan::place_of`]),
    /// where its document states which entries it admits.
    pub bodies: Option<&'a ChainBodiesPlan>,
    /// The local the places of the bodies the view keeps of the chain as their
    /// views are held in ([`chain_bodies_kept_local`]), where it keeps one.
    pub bodies_kept: String,
    /// The chain's admission, by the name of its entry in the tables of the
    /// chains its rule names it in ([`crate::forge::chain_tables`],
    /// docs/adr/0225, D7, fifth amendment), and the count of the identities
    /// its document knows, where the view keeps an entry of the chain or a
    /// later gate reads what the scan read.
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
/// `spans` states every one of them and the identity a gate reads is the whole
/// one the admission reads ([`super::AdmissionSpans::gates_read_identity`]): the
/// scan then notes each kind by the rank it reads its entries' identities at
/// (docs/adr/0225, D2, amendment of 2026-12-17), one known under a build
/// feature among them, whose rank a build without the feature answers too, so
/// the fields the gate decides follow the frame and not the build
/// (docs/adr/0229, D8, amendment of 2026-12-17). Empty otherwise, and the kinds
/// are tested entry by entry ([`ChainNotes::kinds`]).
pub(super) fn chain_ranked_kinds(spans: &super::AdmissionSpans, asked: &[u64]) -> Vec<u64> {
    let stated = |value: &u64| spans.known.iter().any(|known| known.id == *value);
    if spans.gates_read_identity && asked.iter().all(stated) {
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

/// The local a view's read holds the places of the bodies it keeps of the chain
/// `chain` as their views in ([`ChainNotes::bodies_kept`]), each an identity and
/// a borrow of the place its body is kept in.
pub(super) fn chain_bodies_kept_local(chain: &str) -> String {
    format!(
        "_bodies_{}",
        codec_field_local_name(chain, crate::generator::Language::Rust)
    )
}

/// A field a view keeps the entry of a known identity of one of its chains in
/// (`keep="<field>"`, docs/adr/0180, D6): its name, the identity, whole, as the
/// chain's admission knows it (docs/adr/0199, amendment of 2026-12-10), and the
/// entry's view, by its unit's module as a table's row names it. The field is
/// a `Maybe` of the entry ([`Self::ty`]), which holds the last entry of the
/// identity the chain holds, and none where it holds none; of the body's view
/// in place of the entry where the view keeps the body ([`Self::body`]).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeptField {
    pub id: String,
    pub identity: u64,
    pub entry: String,
    /// The codec the identity's body is read by and its view, where the view
    /// keeps the body as that view (docs/adr/0180, D6, amendment of
    /// 2026-12-22): an identity whose document names the codec of its body
    /// and that every build knows. `None` where the field keeps the entry.
    pub body: Option<KeptBody>,
}

/// The body a view keeps as its view in a field of its own ([`KeptField::body`]):
/// the codec it is read by and that codec's view, by its unit's module.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeptBody {
    pub codec: BodyCodec,
    pub view: String,
}

impl KeptField {
    /// The type of the field: a `Maybe` of the entry's view, or of the body's
    /// where the field keeps the body.
    pub(super) fn ty(&self) -> String {
        let held = self.body.as_ref().map_or(&self.entry, |body| &body.view);
        format!("{RUNTIME_CODEC}::Maybe<{held}>")
    }
}

/// The fields a view keeps an entry of the chain `chain` in ([`KeptField`]),
/// in the order its admission states them; none for a chain that states no
/// admission or keeps no entry. An identity whose document names the codec of
/// its body and that every build knows keeps the body as that codec's view
/// (docs/adr/0180, D6, amendment of 2026-12-22), which `imports` holds: every
/// import of the document, those it names only as a body's codec among them.
/// One known only in a build with a feature keeps its entry, as a chain that
/// writes its kept identities from fields of their own holds only those every
/// build knows (docs/adr/0180, amendment of 2026-12-18): the body's codec is
/// compiled only in such a build (docs/adr/0072), so no field of every build
/// could name its view.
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
            let body = known
                .body
                .as_deref()
                .filter(|_| known.keeps_its_body())
                .map(|body| {
                    let codec = imports
                        .iter()
                        .find(|i| i.alias == body && i.kind == "codec")
                        .unwrap_or_else(|| {
                            panic!(
                                "the body codec `{body}` the field `{keep}` keeps reached a                                  print that holds no import of it"
                            )
                        });
                    KeptBody {
                        codec: BodyCodec::of(codec),
                        view: format!(
                            "{}::{}",
                            codec.module,
                            view_type(imports, body, &codec.type_name)
                        ),
                    }
                });
            Some(KeptField {
                id: codec_field_local_name(keep, crate::generator::Language::Rust),
                identity: spans.whole(known.id, known.mandatory),
                entry: entry.clone(),
                body,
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
    /// What the scan's keep judges each entry it counts by, by what no rank
    /// says (docs/adr/0225, D7): the law's judgement of the list, where it has
    /// one (`law`); and the kinds the gates ask for, where no admission's rank
    /// says them, by the runtime's `NoteKinds` at `Asked`, a type that says
    /// the test of each (`EntryKinds`, docs/adr/0136), so the scan is handed no
    /// function. The entries the view keeps by identity, the kinds its gates
    /// ask for where its admission states them and the first entry of a list
    /// held as its first entry and the list after it, the keep keeps and notes
    /// itself ([`Self::keep`]). Each judge is the runtime's, so a view declares
    /// none, and two are the runtime's pair of them, in the order they are
    /// named here. The keep holds the judge as the trait object every such keep
    /// holds, so none makes an instance of the walker of its own
    /// (docs/adr/0195).
    ///
    /// Answers the declaration to print before the scan, `Asked` where the kinds
    /// are tested and nothing otherwise; the local the judge is held in, where
    /// it is no law alone, to print after the law's; and what the keep is made
    /// with besides, none where nothing judges. `Asked` is an item of the scan's
    /// block and not of the module: the views of one shape, which a set reads by
    /// one body, keep one text (docs/adr/0227), and an entry whose view is the
    /// codec itself, which the chain's own rule asks the kinds of, has no second
    /// impl on that rule.
    fn judge(&self, law: bool) -> (String, String, String) {
        let mut declared = String::new();
        let mut judges: Vec<String> = Vec::new();
        if law {
            judges.push("&mut _law".to_string());
        }
        if !self.kinds.is_empty() && self.ranked.is_empty() {
            // The entry's view as the impl names it, by a lifetime of its own.
            let (generics, asked_of) = match self.entry.strip_suffix("<'a>") {
                Some(view) => ("<'v>", format!("{view}<'v>")),
                None => ("", self.entry.to_string()),
            };
            let count = self.kinds.len();
            let tests: String = self
                .kinds
                .iter()
                .enumerate()
                .map(|(at, (_, test))| format!("{at} => {test}, "))
                .collect();
            declared = format!(
                "struct Asked;\n            \
                 impl{generics} {RUNTIME_CODEC}::EntryKinds<{asked_of}> for Asked {{\n                \
                     const COUNT: usize = {count};\n                \
                     fn is(_e: &{asked_of}, kind: usize) -> bool {{\n                    \
                         match kind {{ {tests}_ => false }}\n                \
                     }}\n            \
                 }}\n            "
            );
            judges.push(format!(
                "{RUNTIME_CODEC}::NoteKinds::<Asked, {count}>::new(&mut {})",
                self.local
            ));
        }
        let held = |judge: String| {
            (
                format!("let mut _judge = {judge};\n            "),
                ".judging(&mut _judge)".to_string(),
            )
        };
        let (local, judging) = match judges.as_slice() {
            [] => (String::new(), String::new()),
            [_] if law => (String::new(), ".judging(&mut _law)".to_string()),
            [one] => held(one.clone()),
            [one, two, ..] => held(format!("({one}, {two})")),
        };
        (declared, local, judging)
    }

    /// The runs of places of the site's rule the view keeps and notes the
    /// entries of the chain by (docs/adr/0225, D2, amendment of 2026-12-17,
    /// and D7, fifth amendment), entries of the tables of the chains: where
    /// the view keeps an entry of the chain, the slot of each rank, made by
    /// the chain's admission, the entry of those tables named `Self::{admit}`,
    /// of each identity whose entry is kept and its slot, in the order the
    /// admission states them ([`Self::entries`]); and where the scan notes the
    /// kinds by rank ([`Self::ranked`]), the kind of each rank, made alike;
    /// each none otherwise. An identity this build does not know is kept in no
    /// slot by the admission itself (docs/adr/0199, D3), and noted as in every
    /// build. A body the view keeps as its view has no slot: the read of the
    /// body keeps it by its identity ([`Self::keep`]).
    pub(super) fn rule_places(&self) -> (Option<ChainTableEntry>, Option<ChainTableEntry>) {
        let Some((admit, known)) = &self.admit else {
            return (None, None);
        };
        let table = |by: &str, placed: Vec<String>| {
            (!placed.is_empty()).then(|| {
                ChainTableEntry::places(
                    *known,
                    format!(
                        "Self::ADMITS[Self::{admit} as usize].{by}::<{known}>(&[{}])",
                        placed.join(", ")
                    ),
                )
            })
        };
        let slots = self
            .entries()
            .enumerate()
            .map(|(slot, kept)| format!("({:#x}, {slot})", kept.identity))
            .collect();
        let kinds = self
            .ranked
            .iter()
            .enumerate()
            .map(|(kind, id)| format!("({id:#x}, {kind})"))
            .collect();
        (table("kept_by_rank", slots), table("by_rank", kinds))
    }

    /// What the keep the view's scan of the chain hands the walker is made with
    /// besides the inputs its first entry is read with (docs/adr/0225, D7):
    /// the slots of the kept entries ([`Self::kept_slots`]), where the view keeps
    /// an entry of the chain, and where the scan notes the kinds by rank, where
    /// it notes the first entry of each ([`NOTED_KINDS`]), each filled by the
    /// runs of places of the site's rule ([`Self::rule_places`]); and where the
    /// view keeps a body as its view, the places it keeps them in, each by its
    /// identity (`KeptBodies`, docs/adr/0180, D6, amendment of 2026-12-25), of
    /// the one type every chain of its set hands its walk.
    fn keep(&self) -> String {
        let mut keep = String::new();
        if self.entries().next().is_some() {
            keep.push_str(&format!(".keeping(&mut {})", self.slots));
        }
        if self.keeps_bodies() {
            keep.push_str(&format!(
                ".keeping_bodies({RUNTIME_CODEC}::KeptBodies::new(&mut {}))",
                self.bodies_kept
            ));
        }
        if !self.ranked.is_empty() {
            keep.push_str(&format!(".noting(&mut {NOTED_KINDS})"));
        }
        keep
    }

    /// The entry's view as an expression names it: its lifetime the frame's,
    /// left to the compiler.
    fn entry_of_a_frame(&self) -> String {
        match self.entry.strip_suffix("<'a>") {
            Some(view) => format!("{view}<'_>"),
            None => self.entry.to_string(),
        }
    }

    /// The entries the view keeps of the chain ([`KeptField::body`] none), in
    /// the order the admission states them.
    fn entries(&self) -> impl Iterator<Item = &KeptField> {
        self.kept.iter().filter(|kept| kept.body.is_none())
    }

    /// The bodies the view keeps of the chain as their views, in the order the
    /// admission states them: each field and the body it keeps.
    fn kept_bodies(&self) -> impl Iterator<Item = (&KeptField, &KeptBody)> {
        self.kept
            .iter()
            .filter_map(|kept| Some((kept, kept.body.as_ref()?)))
    }

    /// Whether the view keeps the body of some identity of the chain as its
    /// view (docs/adr/0180, D6, amendment of 2026-12-22).
    fn keeps_bodies(&self) -> bool {
        self.kept_bodies().next().is_some()
    }

    /// The statement that makes the places the view keeps the chain's entries
    /// and bodies in before the view's statement of it (docs/adr/0180, D6),
    /// none where it keeps none: each place made none, so an absent chain
    /// keeps none; the slots the keep fills ([`Self::keep`]) a borrow of the
    /// place of each entry, so the walk keeps each entry where the view holds
    /// it, with no array of slots copied out after it (docs/adr/0227,
    /// amendment of 2026-12-22); and beside them the places of the bodies, each
    /// the identity and a borrow of the place of its body, as the variant of
    /// the codec it is read by of the sum the chain's bodies state
    /// ([`ChainBodiesPlan::place_of`], docs/adr/0180, D6, amendment of
    /// 2026-12-25). Read as
    /// a value, each place is the local `_kept_{field}` the view's value is
    /// built of; read into the place its caller names (`in_place`), it is the
    /// view's own field there.
    pub(super) fn kept_slots(&self, in_place: bool) -> Option<String> {
        if self.kept.is_empty() {
            return None;
        }
        let place = |kept: &KeptField| {
            if in_place {
                format!("{RUST_DECODE_OUT}.{}", kept.id)
            } else {
                format!("_kept_{}", kept.id)
            }
        };
        let mut made: Vec<String> = Vec::new();
        for kept in &self.kept {
            let place = place(kept);
            if in_place {
                made.push(format!("{place} = {RUNTIME_CODEC}::Maybe::none();"));
            } else {
                made.push(format!(
                    "let mut {place}: {} = {RUNTIME_CODEC}::Maybe::none();",
                    kept.ty()
                ));
            }
        }
        if let Some(first) = self.entries().next() {
            let borrowed: Vec<String> = self
                .entries()
                .map(|kept| format!("&mut {}", place(kept)))
                .collect();
            made.push(format!(
                "let mut {}: [&mut {}; {}] = [{}];",
                self.slots,
                first.ty(),
                borrowed.len(),
                borrowed.join(", ")
            ));
        }
        if self.keeps_bodies() {
            let bodies = self.bodies.unwrap_or_else(|| {
                panic!(
                    "the view keeps in `{}` a body its codec reads, and no plan of the bodies \
                     of its chain reached the print",
                    self.bodies_kept
                )
            });
            let borrowed: Vec<String> = self
                .kept_bodies()
                .map(|(kept, body)| {
                    format!(
                        "({:#x}, {}(&mut {}))",
                        kept.identity,
                        bodies.place_of(&body.codec.document),
                        place(kept)
                    )
                })
                .collect();
            made.push(format!(
                "let mut {} = [{}];",
                self.bodies_kept,
                borrowed.join(", ")
            ));
        }
        Some(made.join("\n        "))
    }

    /// `stmt`, the view's statement of the chain, with the notes it fills
    /// declared before it, none noted, and after it each later gate's local
    /// taken from the notes: an absent chain notes none. The slots of the
    /// entries it keeps are made before it by [`Self::kept_slots`].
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
    /// As data: the rule of the chain's site ([`ChainSiteRule`]), the
    /// site its entries are shown to a hook at and the places of its scan
    /// table ([`ChainScanPlan`]), of what the chain admits and of the runs its
    /// view keeps and notes them by in the tables of its set's chains, handed
    /// to the hook's walk (`ChainHook::walk`), whose walker, the runtime's
    /// `walk_chain_with` where the hook names none of its own, is one function
    /// for every chain of one entry walk, hook and admission (docs/adr/0225,
    /// D7, fifth amendment). The expression of a `ChainSiteRule` value: the
    /// codec's constant, or the parameter the one body of the views a set
    /// reads alike is handed it by ([`chain_site_rule_param`]).
    Table(&'a str),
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
    AdmissionAndEndOnTwoCarriers,
}

#[cfg(test)]
impl ChainScanByType {
    /// Every reason, in the order they are judged.
    pub(crate) const ALL: [Self; 3] = [
        Self::FlagOfNoCarrier,
        Self::AdmissionOfNoCarrier,
        Self::AdmissionAndEndOnTwoCarriers,
    ];
}

impl std::fmt::Display for ChainScanByType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::FlagOfNoCarrier => {
                "the flag that ends the chain is no flag of an unsigned flags carrier \
                 of its entry that no gate reads"
            }
            Self::AdmissionOfNoCarrier => {
                "the chain's admission reads its entry's identity off no unsigned flags \
                 carrier of its entry that no gate reads"
            }
            Self::AdmissionAndEndOnTwoCarriers => {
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
/// fields and the number the view's field holds, as the `u64` it is answered in
/// ([`entry_carriers`]).
pub(super) fn entry_carriers_context(fields: &[CodecField]) -> serde_json::Value {
    let arms: Vec<serde_json::Value> = entry_carriers(fields)
        .into_iter()
        .map(|(place, f)| {
            let held = codec_field_local_name(&f.id, crate::generator::Language::Rust);
            serde_json::json!({
                "place": place,
                "number": rust_widened(&format!("self.{held}"), rust_type(&f.sce_type), "u64"),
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
/// `advance` rewrites the inputs the keep hands each entry
/// ([`chain_advance`]). It is scanned by its table as every other chain is,
/// whether it states its admission or not, so its read walks it through its
/// hook as every other chain's does (docs/adr/0225, D7): the inputs the keep
/// hands each entry carry what it binds, rewritten by that walk, and the table
/// reads nothing of them; where it states its admission, the admission reads
/// nothing of them either (docs/adr/0173 decision 5), and a chain that states
/// its admission and binds more than one flag is refused before any backend
/// prints it ([`super::chain_admission_carry_refusal`], docs/adr/0229). A chain that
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
        entry_id,
        admission,
        ..
    } = &chain.bit_size
    else {
        unreachable!("a chain's scan plan is asked of a chain");
    };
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
                return Err(ChainScanByType::AdmissionAndEndOnTwoCarriers);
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

    /// What the chain lacks for a site of it to read its last entry in place
    /// (docs/adr/0225, D7, fifteenth amendment), `None` where it lacks nothing:
    /// it knows one identity, ends on a flag of its entries, and an entry of
    /// that identity says by its first byte, the carrier `entry` starts with,
    /// that it is one and the last. The runtime's `SoleLast` asserts the same of
    /// the tables, all but the carrier's width, which they do not state.
    pub(super) fn unread_in_place(
        &self,
        entry: &[CodecField],
    ) -> Option<crate::forge::body_reads::NoSoleLast> {
        use crate::forge::body_reads::NoSoleLast;
        let Some(admit) = &self.admit else {
            return Some(NoSoleLast::Knows(0));
        };
        let [sole] = admit.known.as_slice() else {
            return Some(NoSoleLast::Knows(admit.known.len()));
        };
        if !self.flag {
            return Some(NoSoleLast::EndsWithItsFrame);
        }
        // The body of an entry starts after the carrier where the carrier is
        // its first field, of a whole number of bytes; one byte is the whole of
        // a fixed carrier of eight bits.
        let starts_with_the_carrier = admit.body_at == Some(1)
            && entry
                .get(usize::from(self.carrier))
                .is_some_and(|carrier| matches!(carrier.bit_size, BitSize::Fixed { bits: 8 }));
        if !starts_with_the_carrier {
            return Some(NoSoleLast::HeadPastTheFirstByte);
        }
        let (bit, width) = self.follows;
        let follows = crate::forge::codec_constraints::flag_bits(bit, width);
        let identity = sole.id.checked_shl(admit.id_shift).unwrap_or(0);
        (identity & follows != 0).then_some(NoSoleLast::IdentityIsNeverLast)
    }

    /// The table this scan reads as its set compares it with another's
    /// (docs/adr/0225, D3): the chain's rule and nothing it admits, which the
    /// scan is handed beside it.
    pub(super) fn shared(&self) -> crate::forge::shared_scans::SharedScan {
        crate::forge::shared_scans::SharedScan::new(
            self.flag,
            self.depth,
            self.follows,
            self.carrier,
            self.inputs,
        )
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
    /// name is `site.0` (docs/adr/0130). The bodies of the chain's known
    /// identities are no part of it: the chain's bodies read them
    /// ([`chain_bodies`], docs/adr/0225, D7, amendment of 2026-12-20).
    pub(super) fn context(&self, name: &str, site: (&str, &str)) -> serde_json::Value {
        let end = if self.flag { "Flag" } else { "Frame" };
        let depth = self
            .depth
            .map_or_else(|| "None".to_string(), |depth| format!("Some({depth})"));
        // What the chain admits, its known identities ascending as the
        // runtime's admission checks them distinct by, each by the repeat rule
        // it states. An identity known only in a build with a feature is stated
        // in every build and left out by one without the feature
        // ([`super::rust_identities_left_out`], docs/adr/0199, D3).
        let admit = self.admit.as_ref().map(|spans| {
            let known: Vec<serde_json::Value> = spans
                .known
                .iter()
                .map(|known| {
                    let repeat = if known.refuse { "Refuse" } else { "Last" };
                    serde_json::json!({
                        "id": format!("{:#x}", known.id),
                        "repeat": repeat,
                    })
                })
                .collect();
            let lacking = super::rust_identities_left_out(
                spans
                    .known
                    .iter()
                    .map(|known| (known.id, known.feature.as_deref())),
            );
            // What the chain adds to the identities it knows (docs/adr/0199,
            // D2), where it adds anything: its reserved value.
            let rules = spans.reserved.map(|reserved| {
                let rules = format!("{}_RULES", name.trim_end_matches("_SCAN"));
                serde_json::json!({
                    "name": rules,
                    "at": rules,
                    "reserved": {
                        "bit": reserved.bit,
                        "width": reserved.width,
                        "value": format!("{:#x}", reserved.value),
                    },
                })
            });
            serde_json::json!({
                "name": format!("{}_ADMIT", name.trim_end_matches("_SCAN")),
                "known": known,
                "lacking": lacking,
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

/// The name of the public constant that is the site the entries of the chain
/// field `field` of codec `codec` are shown to a hook at (docs/adr/0130):
/// `{CODEC}_{FIELD}_SITE`. The rule of the site, the typed rule and a view's
/// table name it, and so does a hook that tells its chains apart
/// (docs/adr/0199, D6).
pub(super) fn chain_site_name(codec: &str, field: &str) -> String {
    format!(
        "{}_{}_SITE",
        filters::to_upper_snake_case(codec.to_string()),
        filters::to_upper_snake_case(field.to_string())
    )
}

/// The name of the constant rule of the site of the chain field `field` of
/// codec `codec` (docs/adr/0225, D7): `{CODEC}_{FIELD}_SITE_RULE`, beside its
/// site ([`chain_site_name`]).
pub(super) fn chain_site_rule_name(codec: &str, field: &str) -> String {
    format!("{}_RULE", chain_site_name(codec, field))
}

/// The parameter the one body of the views a set reads alike is handed the
/// rule of the site of the chain field `field` by (docs/adr/0225, D4 and D7):
/// `_rule_{field}`, which each view's read passes its own
/// [`chain_site_rule_name`] for.
pub(super) fn chain_site_rule_param(field: &str) -> String {
    format!("_rule_{}", filters::to_snake_case(field.to_string()))
}

/// The parameter the one body of the views a set reads alike is handed the
/// keep of the walk of the chain field `field` by ([`KeepBy::Caller`]), and the
/// local a view that calls it makes that keep in ([`handed_keep`]):
/// `_keep_{field}`.
pub(super) fn chain_keep_param(field: &str) -> String {
    format!("_keep_{}", filters::to_snake_case(field.to_string()))
}

/// The parameters the one body of the views a set reads alike is handed for a
/// chain whose keep each view makes ([`KeepBy::Caller`]; docs/adr/0225, D4,
/// amendment of 2026-12-26), as its signature states them.
pub(super) struct HandedChain {
    /// The type parameter of the admission of the chain's site, with its bound.
    /// The admission is a type of the body's and not one it names, since the
    /// type that reads the bodies of the chain of a view that keeps one may be
    /// of that view's own module ([`gated_keeps_item`]).
    pub generic: String,
    /// What the bodies of that admission are asked for: to be read for the
    /// hook of the read.
    pub bound: String,
    /// The type of the rule of the chain's site.
    pub rule: String,
    /// The type of the keep: of the entry `entry` with no input, which judges
    /// nothing and holds no first entry apart, and keeps bodies as the bodies of
    /// the admission state it (`KeepsOf`).
    pub keep: String,
}

/// The parameters of the `at`th chain of a shape whose keep each view hands,
/// its entries of the view `entry` and its frame of the lifetime `lifetime`.
pub(super) fn handed_chain(at: usize, entry: &str, lifetime: &str) -> HandedChain {
    HandedChain {
        generic: format!("A{at}: {RUNTIME_CODEC}::Admits"),
        bound: format!("A{at}::Bodies: {RUNTIME_CODEC}::ChainBodiesShown<{lifetime}, H>"),
        rule: format!("{RUNTIME_CODEC}::ChainSiteRule<A{at}>"),
        keep: format!(
            "&mut {RUNTIME_CODEC}::Kept<'_, {entry}, 0, (), {RUNTIME_CODEC}::NoFirst, {RUNTIME_CODEC}::KeepsOf<'_, {lifetime}, A{at}>>"
        ),
    }
}

/// The statement by which a view makes the keep it hands the one body of its
/// shape for the walk of the chain `field` ([`KeepBy::Caller`]): what
/// `notes` says its view keeps of the chain, in the places made before it
/// ([`ChainNotes::kept_slots`]), and nothing where the view keeps nothing.
pub(super) fn handed_keep(field: &str, notes: &ChainNotes) -> String {
    format!(
        "let mut {local}: {RUNTIME_CODEC}::Kept<'_, {entry}, 0, _, _, _> = {RUNTIME_CODEC}::Kept::new([]){kept};",
        local = chain_keep_param(field),
        entry = notes.entry_of_a_frame(),
        kept = notes.keep(),
    )
}

/// The rule of the site of a chain scanned by its table (docs/adr/0225, D7,
/// fifth amendment), as the module of the chain's codec prints it: each part by
/// its name in the tables of the codec's chains
/// ([`crate::forge::chain_tables`]).
#[derive(Clone, Copy)]
pub(super) struct ChainSiteRule<'a> {
    /// The path of those tables.
    pub tables: &'a str,
    /// The name of the chain's scan in them.
    pub scan: &'a str,
    /// The name of what the chain admits in them, `None` where its document
    /// states no admission.
    pub admission: Option<&'a str>,
    /// How the bodies of its known identities are read
    /// ([`ChainBodiesPlan::bodies`]), `None` where none is.
    pub bodies: Option<&'a ChainBodiesPlan>,
    /// Whether the site reads the chain's last entry in place
    /// (`rust_reads_last_in_place` of `generator.rs`), which
    /// a build asks only of a chain that states an admission
    /// ([`crate::forge::body_reads::NoSoleLast`]).
    pub last_in_place: bool,
}

impl ChainSiteRule<'_> {
    /// The type of the rule, a value: what the site admits is the chain's
    /// `ChainAdmit` in the tables, its bodies read by the type
    /// [`Self::bodies`] names (`AdmitsReading`), or every entry where its
    /// document states no admission (`AdmitsEvery`, docs/adr/0173 decision 5).
    /// Where the site reads its last entry in place the type is `SoleLast`,
    /// which names the places of the admission and of the scan besides
    /// (docs/adr/0225, D7, fifteenth amendment): the first byte that entry is
    /// told by is then a constant of the read.
    pub(super) fn ty(&self) -> String {
        let Self { tables, scan, .. } = *self;
        let bodies = self.bodies.map_or(NO_BODIES, |plan| plan.bodies.as_str());
        let admit = match (self.admission, self.last_in_place) {
            (Some(admission), true) => format!(
                "{RUNTIME_CODEC}::SoleLast<{tables}, {bodies}, {{ {tables}::{admission} }}, {{ {tables}::{scan} }}>"
            ),
            (Some(_), false) => format!("{RUNTIME_CODEC}::AdmitsReading<{tables}, {bodies}>"),
            (None, _) => format!("{RUNTIME_CODEC}::AdmitsEvery<{tables}>"),
        };
        format!("{RUNTIME_CODEC}::ChainSiteRule<{admit}>")
    }

    /// The expression of what the site admits, a value of the type [`Self::ty`]
    /// says, placing the runs of the view's slots and kinds by rank of the
    /// entries of the tables named `places`, each the runtime's `NO_PLACES`
    /// where it has none.
    fn admits(&self, places: (Option<&str>, Option<&str>)) -> String {
        let tables = self.tables;
        let place = |run: Option<&str>| {
            run.map_or_else(
                || format!("{RUNTIME_CODEC}::NO_PLACES"),
                |run| format!("{tables}::{run}"),
            )
        };
        let placing = match places {
            (None, None) => String::new(),
            (slots, kinds) => format!(".placing({}, {})", place(slots), place(kinds)),
        };
        match (self.admission, self.last_in_place) {
            (Some(_), true) => format!("{RUNTIME_CODEC}::SoleLast::new(){placing}"),
            (Some(admission), false) => {
                format!("{RUNTIME_CODEC}::AdmitsReading::new({tables}::{admission}){placing}")
            }
            (None, _) => format!("{RUNTIME_CODEC}::AdmitsEvery::new()"),
        }
    }

    /// The constant rule of the site of the chain field `field` of codec
    /// `codec`, with what it says: the site its entries are shown to a hook at,
    /// its scan, what it admits, the bodies of its known identities read by the
    /// type of the bodies of the chain's entry codec, every chain over that
    /// entry that states an admission alike, at the numbers its admission holds
    /// ([`ChainBodiesPlan`]), and the runs of places the view keeps and notes
    /// its entries by, those named `places` ([`ChainNotes::rule_places`]). A
    /// value of the site and of places, which the view's read hands, and
    /// nothing else of the site, to the walk of its hook (`ChainHook::walk`): no
    /// `static` holds it, so no image relocates it. Where the site reads its
    /// last entry in place the constant's own words say so and what it costs,
    /// one entry's read in each function that reads the view, so the cost
    /// stands in the source of the site that holds it and of no other.
    pub(super) fn item(
        &self,
        (codec, field): (&str, &str),
        places: (Option<&str>, Option<&str>),
    ) -> String {
        let held = if self.last_in_place {
            "/// The build names this chain, or that of a view read alike whose chain admits\n\
             /// the same, for its last entry to be read in place (`--inline-chain`): each\n\
             /// function that reads the view by the document's own set holds the read of\n\
             /// the one entry of the one identity the chain knows, and every other frame is\n\
             /// read by the one walk its set shares.\n"
        } else {
            ""
        };
        format!(
            "/// The rule of the site of the chain `{field}` (docs/adr/0225, D7): the site\n\
             /// its entries are shown to a hook at, and the places of its scan, of what\n\
             /// it admits and of the slot and the kind its view keeps and notes the\n\
             /// entry of each rank by, which the view's read hands the walk of its hook.\n\
             {held}\
             const {name}: {ty} = {RUNTIME_CODEC}::ChainSiteRule::new({site}, {tables}::{scan}, {admit});\n",
            name = chain_site_rule_name(codec, field),
            ty = self.ty(),
            site = chain_site_name(codec, field),
            tables = self.tables,
            scan = self.scan,
            admit = self.admits(places),
        )
    }
}

/// The public constant [`chain_site_name`] names, with what it says: the
/// number of the chain among those of its set (docs/adr/0225, D7, sixteenth
/// amendment).
pub(super) fn chain_site_item(codec: &str, field: &str) -> String {
    format!(
        "/// The site the entries of the chain `{field}` are shown to a hook at\n\
         /// (docs/adr/0130), a number of its set, which a hook that tells its chains\n\
         /// apart names rather than spells (docs/adr/0199, D6; docs/adr/0225, D7,\n\
         /// sixteenth amendment).\n\
         pub const {name}: {RUNTIME_CODEC}::ChainSite = {RUNTIME_CODEC}::ChainSite::new({number});\n",
        name = chain_site_name(codec, field),
        number = crate::forge::chain_site::literal(crate::forge::chain_site::number(codec, field)),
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
/// (docs/adr/0199, D1), in the order it names them: the set a reader names on
/// the cursor of a read whose chains state their admission (docs/adr/0229,
/// D2), each body it reads by a codec of
/// its own (amendment of 2026-12-10) numbered by the codec's document among
/// the codecs of the bodies the chain's plan in `chain_bodies` reads by
/// ([`chain_bodies`], `ChainBodies::CODECS`), the runtime's `codec_number`
/// of that name, evaluated where the `static` is: the read of a body compares
/// no name (docs/adr/0225, D7, sixth amendment). `imports` are
/// the document's imports, those it names only as a body's codec among them.
/// Empty where it names none.
pub(super) fn admission_set_items(
    m: &CodecModel,
    imports: &[ImportContext],
    chain_bodies: &[ChainBodiesPlan],
) -> String {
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
            let mut bodies = Vec::new();
            for body in &set.bodies {
                // The validator refuses a body of no identity a chain knows or
                // of no codec import before anything is printed.
                let Some(read) = set_body_read(m, imports, body) else {
                    continue;
                };
                // The bodies the chain reads by, `()` where it reads none, whose
                // table numbers no codec: the set's body then reads as none.
                let reads = chain_bodies
                    .iter()
                    .find(|plan| plan.field == body.chain)
                    .map_or(NO_BODIES, |plan| plan.bodies.as_str());
                bodies.push(format!(
                    "{RUNTIME_CODEC}::SetBody {{ site: {site}, id: {id:#x}, number: \
                     {RUNTIME_CODEC}::codec_number(<{reads} as {RUNTIME_CODEC}::ChainBodies>::CODECS, \
                     \"{codec}\") }}",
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
                "/// The admission set `{name}` of the document (docs/adr/0199, D1): an\n\
                 /// unknown mandatory entry {unknown}, the reserved value {reserved}, the\n\
                 /// bytes a known body leaves unread {unread}.\n\
                 pub static {item}: {RUNTIME_CODEC}::AdmissionSet = {RUNTIME_CODEC}::AdmissionSet {{\n    \
                     refuse_unknown_mandatory: {},\n    \
                     refuse_unknown: false,\n    \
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

/// What a body an admission set reads by a codec of its own is read by
/// ([`set_body_read`]).
struct SetBodyRead {
    /// The identity, whole, as the chain's admission knows it.
    id: u64,
    /// The name of the document of the codec the body is read by.
    document: String,
}

/// The read of the body `body` of an admission set of `m` (docs/adr/0199,
/// amendment of 2026-12-10): the identity, whole, its chain's admission knows,
/// resolved as the chain's `ChainAdmit` is ([`super::resolve_chain_admission`]),
/// and the codec `imports` holds under the body's alias. `None` where the
/// validator refuses the body.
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
        document: codec.document_name.clone(),
    })
}

/// The path of the walk every list of the codec `codec` imports reads its
/// entries by ([`entry_walk_name`]), named through the module the import is.
pub(super) fn codec_walk(codec: &ImportContext) -> String {
    format!("{}::{}", codec.module, entry_walk_name(&codec.type_name))
}

/// A codec a known identity's body is read by (docs/adr/0199, D4): the path of
/// the walk its lists read their entries by ([`codec_walk`]), whose read is
/// the read of the body and whose entry is the view the hook is shown, and the
/// name of its document, by which a set names it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct BodyCodec {
    /// The path of the codec's walk.
    pub(super) walk: String,
    /// The name of the codec's document.
    pub(super) document: String,
    /// Whether the codec's view is read by its value read, which a place that
    /// keeps a body as the view stores whole ([`read_by_value`]); any other is
    /// read into its place.
    pub(super) by_value: bool,
}

impl BodyCodec {
    /// The codec the import `codec` names.
    fn of(codec: &ImportContext) -> Self {
        Self {
            walk: codec_walk(codec),
            document: codec.document_name.clone(),
            by_value: import_read_by_value(codec),
        }
    }

    /// The codec of the set whose document is named `document`, named from the
    /// module of another codec of the set as an import of it would name it
    /// ([`super::forge_import_identity`]), its view kept as the set's count of
    /// its bodies says ([`NumberedBodies::keeps_by_value`]).
    fn of_set(
        document: &str,
        numbered: &NumberedBodies,
        options: &crate::ForgeCompileOptions,
    ) -> Self {
        let identity = super::forge_import_identity(
            document,
            &crate::generator::Language::Rust,
            false,
            options,
        );
        Self {
            walk: format!(
                "{}::{}",
                identity.module,
                entry_walk_name(&identity.type_name)
            ),
            document: document.to_string(),
            by_value: numbered.keeps_by_value(document),
        }
    }

    /// The view a body read by the codec is shown to the hook as, at the
    /// frame's lifetime `'f`: the entry its walk reads.
    fn view(&self) -> String {
        format!("<{} as {RUNTIME_CODEC}::ListWalk<0>>::Entry<'f>", self.walk)
    }

    /// The variant `variant` of a sum of the places views keep bodies in
    /// ([`bodies_kept_name`]) that holds the place of a body read by the
    /// codec: a borrow of a `Maybe` of its view.
    fn kept_variant_item(&self, variant: &str) -> [String; 2] {
        [
            format!("    /// A body read by `{}`.", self.document),
            format!(
                "    {variant}(&'n mut {RUNTIME_CODEC}::Maybe<{}>),",
                self.view()
            ),
        ]
    }

    /// The arm `at` of a `ChainBodies::judge` that reads a body by the codec
    /// and keeps its view in the place the body step hands it where that is one
    /// of the codec's view, `place` the path of the variant of the sum of the
    /// places that holds one ([`Self::kept_variant_item`]): read where it
    /// stands (`judge_body_in_place`, docs/adr/0225, D7, eleventh amendment)
    /// by the name every view reads into its place with, or, of a view read by
    /// its value read, stored whole (`judge_kept_body`).
    fn judged_and_kept(&self, at: &str, place: &str) -> String {
        let (judge, read_into) = if self.by_value {
            ("judge_kept_body", String::new())
        } else {
            (
                "judge_body_in_place",
                format!(
                    "                |reader, view| <{view}>::read_into_with(reader, view, &mut ()),\n",
                    view = self.view(),
                ),
            )
        };
        format!(
            "            {at} => {RUNTIME_CODEC}::{judge}::<{walk}>(\n                \
                 reader,\n                \
                 match place {{\n                    \
                     Some({place}(at)) => Some(&mut **at),\n                    \
                     _ => None,\n                \
                 }},\n\
                 {read_into}            \
             ),",
            walk = self.walk,
        )
    }

    /// The arm of a `KeptPlace::leave_none` that leaves the place of a body
    /// read by the codec none, `variant` the variant of the sum of the places
    /// that holds one ([`Self::kept_variant_item`]).
    fn left_none(variant: &str) -> String {
        format!("            Self::{variant}(at) => **at = {RUNTIME_CODEC}::Maybe::none(),")
    }

    /// The arm `at` of a `ChainBodiesShown::read` that reads a body by the
    /// codec, shows its view to the hook, only in the builds of the `cfg`
    /// predicate `shown_in` where it names some, and keeps it as
    /// [`Self::judged_and_kept`] does: one read of the body for both.
    fn shown_and_kept(&self, at: &str, place: &str, shown_in: Option<&str>) -> String {
        let cfg = shown_in
            .map(|shown_in| format!("#[cfg({shown_in})]\n                    "))
            .unwrap_or_default();
        format!(
            "            {at} => {RUNTIME_CODEC}::read_known_body::<{walk}>(body, refuse_unread)\n                \
                 .map(|view| {{\n                    \
                     {cfg}{RUNTIME_CODEC}::show_body(reader, hook, entry_of, &view, body);\n                    \
                     if let Some({place}(at)) = place {{\n                        \
                         at.set(view);\n                    \
                     }}\n                \
                 }}),",
            walk = self.walk,
        )
    }
}

/// A codec the type that reads the bodies of chains reads some of them by
/// ([`NumberedBodiesItem`]).
struct NumberedCodec {
    codec: BodyCodec,
    /// The predicate of the `cfg` of the builds it is read in, `None` where it
    /// is read in every build
    /// ([`crate::forge::shared_chain_bodies::BuildGate::predicate`]).
    read_in: Option<String>,
    /// The variant of the sum of the places views keep bodies in
    /// ([`bodies_kept_name`]) that holds one read by it, where a view of the
    /// chains keeps one ([`kept_variants`]).
    kept: Option<String>,
}

/// The type that reads the bodies of the known identities of chains
/// ([`numbered_bodies_item`]), each body by the codec of its number: the
/// bodies of every chain of a set, printed once in the set's module of shared
/// bodies ([`set_bodies_item`]), or of the chains of a codec whose set is its
/// document alone, printed in the codec's module ([`chain_bodies`]). It holds
/// besides the table of the numbers each such chain reads the body of each
/// rank by ([`NumberedBodies::table`]).
struct NumberedBodiesItem {
    /// The type's name.
    name: String,
    /// Which chains' bodies it reads, as its documentation says it.
    codecs_of: String,
    /// Each codec, in the order of its number.
    codecs: Vec<NumberedCodec>,
    /// The number of the codec the body of each rank of each chain is read
    /// by, each chain's run once, end to end.
    table: Vec<u8>,
    /// Whether an admission set of the documents these bodies serve names
    /// the codec of a body (`ChainBodies::CHOSEN_BY_SETS`).
    chosen_by_sets: bool,
}

impl NumberedBodiesItem {
    /// The type `name` of the codecs `numbered`, each named as `codec_of`
    /// names the codec of its document's name.
    fn of(
        name: String,
        codecs_of: String,
        numbered: &NumberedBodies,
        codec_of: impl Fn(&str) -> BodyCodec,
    ) -> Self {
        let kept = kept_variants(numbered);
        Self {
            name,
            codecs_of,
            codecs: numbered
                .codecs()
                .map(|(document, read_in)| NumberedCodec {
                    codec: codec_of(document),
                    read_in: read_in.predicate(),
                    kept: kept.get(document).cloned(),
                })
                .collect(),
            table: numbered.table(),
            chosen_by_sets: numbered.chosen_by_sets(),
        }
    }
}

/// The name of the type that reads the bodies of the chains of a set, in its
/// module of shared bodies ([`set_bodies_item`]).
pub(super) const SET_BODIES: &str = "SetBodies";

/// The name of the type that reads the bodies of the chains of the codec whose
/// type name is `type_name` where its set prints none for them
/// ([`chain_bodies`]): `{Codec}Bodies`.
pub(super) fn codec_bodies_name(type_name: &str) -> String {
    format!("{type_name}Bodies")
}

/// The name of the trait a hook of the bodies the type `bodies` reads is
/// asked to be ([`numbered_bodies_item`]): `{Bodies}Hook`.
pub(super) fn bodies_hook_name(bodies: &str) -> String {
    format!("{bodies}Hook")
}

/// The name of the sum of the places the views of the chains the type
/// `bodies` reads keep their bodies in ([`numbered_bodies_item`],
/// docs/adr/0180, D6, amendment of 2026-12-25): `{Bodies}Kept`.
fn bodies_kept_name(bodies: &str) -> String {
    format!("{bodies}Kept")
}

/// The codecs whose views the views of the chains `numbered` counts keep
/// bodies as ([`NumberedBodies::keeps`]), each by its document's name with the
/// variant of the sum of their places that holds one ([`bodies_kept_name`]):
/// the document's name as a type's, its number after it where another such
/// codec's is spelled alike.
fn kept_variants(numbered: &NumberedBodies) -> std::collections::BTreeMap<String, String> {
    let kept: Vec<(usize, &str, String)> = numbered
        .codecs()
        .enumerate()
        .filter(|(_, (document, _))| numbered.keeps(document))
        .map(|(number, (document, _))| {
            let name = filters::to_pascal_case(document.to_string());
            (number, document, name)
        })
        .collect();
    kept.iter()
        .map(|(number, document, name)| {
            let alike = kept.iter().filter(|(_, _, other)| other == name).count();
            let variant = if alike > 1 {
                format!("{name}{number}")
            } else {
                name.clone()
            };
            (document.to_string(), variant)
        })
        .collect()
}

/// The `cfg` predicate of the builds any of `builds` is, each a predicate or
/// `None` for every build; `None` where one of them is every build, or where
/// there is none of them.
fn cfg_any<'p>(builds: impl IntoIterator<Item = Option<&'p str>>) -> Option<String> {
    let builds: Vec<&str> = builds.into_iter().collect::<Option<_>>()?;
    cfg_of("any", &builds)
}

/// The `cfg` predicate `by` makes of the predicates `of`, each once, the one
/// itself where they are one, and `None` where there is none.
fn cfg_of(by: &str, of: &[&str]) -> Option<String> {
    let mut once: Vec<&str> = Vec::new();
    for predicate in of {
        if !once.contains(predicate) {
            once.push(predicate);
        }
    }
    match once.as_slice() {
        [] => None,
        [one] => Some((*one).to_string()),
        several => Some(format!("{by}({})", several.join(", "))),
    }
}

/// The path of the bodies a chain that states an admission reads by where no
/// codec reads a body of any chain over its entry: the runtime's `()`, which
/// reads none.
const NO_BODIES: &str = "()";

/// How the bodies of the known identities of one chain that states an
/// admission are read (docs/adr/0199, D4; docs/adr/0225, D7, amendments of
/// 2026-12-20 and fifth amendment): the type that reads them, which the rule
/// of its site names and its hook trait's read of a table's bodies calls, the
/// trait it asks of a hook, the number of the codec the body of each rank is
/// read by, where those numbers start in the type's table and where an entry's
/// body starts, which the chain's admission holds as data. The type is the
/// bodies of the chain's set, which its module of shared bodies prints once
/// for every chain of the set over an entry one of whose chains reads a body,
/// those that read no body among them, so every chain over one entry is walked
/// by one instance of the runtime's walker and every body read out of a walk
/// by one function for the set and the hook. Where the set prints none for
/// the chain, a chain that reads a body reads by the type of its codec's own,
/// one for every such chain of the codec, and one that reads none by `()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct ChainBodiesPlan {
    /// The chain's field.
    pub(super) field: String,
    /// The path of the type that reads the chain's bodies, [`NO_BODIES`] where
    /// no codec reads one.
    pub(super) bodies: String,
    /// The path of the trait a hook of the bodies is asked to be, which takes
    /// a lifetime ([`Self::hook_at`]); `None` where the bodies read none.
    hook: Option<String>,
    /// Where the numbers of the codecs the body of each rank is read by start
    /// in the table of the type that reads the bodies, which the chain's
    /// admission holds (`ChainAdmit::reading`); `None` where the chain reads
    /// no body.
    at: Option<u16>,
    /// Where an entry's body starts within the bytes it occupies, which the
    /// chain's admission holds beside [`Self::at`].
    body_at: u32,
    /// Whether the type is of its codec's own module, which no other codec's
    /// module names.
    own: bool,
    /// What the codec's module prints of the type, where it is of that module:
    /// the codec's own type, printed with the first of its chains that reads
    /// by it, or the name a chain whose view keeps a body that its set reads
    /// only in some builds reads by ([`gated_keeps_item`]).
    item: Option<String>,
    /// The codecs whose views the views of the chains the type reads keep
    /// bodies as, each by its document's name with the variant of the sum of
    /// their places that holds one ([`kept_variants`], [`Self::place_of`]).
    kept: std::collections::BTreeMap<String, String>,
}

/// How the bodies of the known identities of each chain of `m` that states an
/// admission over a codec import are read, `imports` being every import of
/// `m`'s document, those it names only as a body's codec among them, and
/// `set` the set's count: the codec the document names for an identity, and
/// each codec a set of the document names for it (docs/adr/0199, D4 and
/// amendment of 2026-12-10), by the numbers of the bodies of the set, where
/// `share` holds and the set prints them for the chain's entry and numbers
/// every codec the chain reads ([`set_bodies_item`]), and else by the type of
/// the codec's own, whose table holds the runs of every such chain of the
/// codec; a chain that reads none by the bodies its set prints where it prints
/// them for its entry, and else by none. A chain whose view keeps a body as the
/// view of a codec the set reads only in some builds names a type of its own
/// module, which is the set's in those builds ([`gated_keeps_item`]). The
/// validator refuses a body of no
/// codec import before anything is printed, so a body whose codec `imports`
/// does not hold is a defect of the caller, which stops the print rather than
/// leave the body unread.
pub(super) fn chain_bodies(
    m: &CodecModel,
    imports: &[ImportContext],
    (set, share): (&crate::forge::body_reads::BodyReadSites, bool),
) -> Vec<ChainBodiesPlan> {
    let codec_of = |chain: &str, alias: &str| {
        imports
            .iter()
            .find(|i| i.alias == alias && i.kind == "codec")
            .map(BodyCodec::of)
            .unwrap_or_else(|| {
                panic!(
                    "the body codec `{alias}` of the chain `{chain}` reached a print that holds \
                     no import of it"
                )
            })
    };
    // Each chain that states an admission over a codec import, and the reads
    // of its bodies.
    let chains: Vec<(&CodecField, &ImportContext, Option<ChainBodyReads>)> = m
        .fields
        .iter()
        .filter_map(|f| {
            if !matches!(
                f.bit_size,
                BitSize::TlvChain {
                    admission: Some(_),
                    ..
                }
            ) {
                return None;
            }
            let alias = crate::forge::codec_totality::child_alias(f)?;
            let entry = imports
                .iter()
                .find(|i| i.alias == alias && i.kind == "codec")?;
            Some((f, entry, chain_body_reads(m, f, &entry.codec_fields)))
        })
        .collect();
    // Where the numbers of each chain's ranks start in the table of the bodies
    // of its set, which holds every such chain's run
    // (`NumberedBodies::place_of`), where the set prints them for the chain.
    let shared: Vec<Option<Option<u16>>> = chains
        .iter()
        .map(|(f, entry, reads)| {
            let numbered = set.chain_bodies(&entry.document_name).filter(|_| share)?;
            match reads {
                Some(reads) => {
                    let ranks = numbered
                        .numbers_of(reads, |alias| Some(codec_of(&f.id, alias).document))?;
                    Some(Some(numbered.place_of(&ranks)?))
                }
                None => Some(None),
            }
        })
        .collect();
    // The codec's own type: the codecs of every chain that reads a body its
    // set prints none for, numbered once for the codec, and each such chain's
    // run of its table.
    let mut numbered = NumberedBodies::default();
    let mut documents: Vec<BodyCodec> = Vec::new();
    for ((f, _, reads), shared) in chains.iter().zip(&shared) {
        let (Some(reads), None) = (reads, shared) else {
            continue;
        };
        numbered.add(reads, |alias| Some(codec_of(&f.id, alias).document));
        for alias in reads
            .reads
            .iter()
            .flat_map(|read| read.document.iter().chain(&read.sets))
        {
            let codec = codec_of(&f.id, alias);
            if !documents.contains(&codec) {
                documents.push(codec);
            }
        }
    }
    let own_ranks: Vec<Option<Vec<u8>>> = chains
        .iter()
        .zip(&shared)
        .map(|((f, _, reads), shared)| match (reads, shared) {
            (Some(reads), None) => {
                Some(numbered.ranks_of(reads, |alias| Some(codec_of(&f.id, alias).document)))
            }
            _ => None,
        })
        .collect();
    for ranks in own_ranks.iter().flatten() {
        numbered.hold(ranks.clone());
    }
    let own_name = codec_bodies_name(&filters::to_pascal_case(m.name.clone()));
    let mut item = own_ranks.iter().any(Option::is_some).then(|| {
        numbered_bodies_item(&NumberedBodiesItem::of(
            own_name.clone(),
            format!("the chains of `{}`", m.name),
            &numbered,
            |document| {
                documents
                    .iter()
                    .find(|codec| codec.document == document)
                    .cloned()
                    .expect("a codec the chains number is one they read by")
            },
        ))
    });
    let set_path = crate::forge::shared_bodies::path_of(SET_BODIES);
    let set_hook = crate::forge::shared_bodies::path_of(&bodies_hook_name(SET_BODIES));
    chains
        .iter()
        .zip(shared)
        .zip(own_ranks)
        .map(|(((f, entry, reads), shared), own)| {
            let body_at = reads.as_ref().map_or(0, |reads| reads.body_at);
            let plan = |bodies: String, hook: Option<String>, at: Option<u16>| ChainBodiesPlan {
                field: f.id.clone(),
                bodies,
                hook,
                at,
                body_at,
                own: false,
                item: None,
                kept: std::collections::BTreeMap::new(),
            };
            let of_set = set.chain_bodies(&entry.document_name);
            if let (Some(read), Some(of_set)) = (shared, of_set) {
                let variants = kept_variants(of_set);
                // The codecs the chain's view keeps bodies as the views of, as
                // the set reads them.
                let mut kept: Vec<NumberedCodec> = Vec::new();
                for alias in reads
                    .iter()
                    .flat_map(|reads| &reads.reads)
                    .filter(|read| read.kept)
                    .filter_map(|read| read.document.as_deref())
                {
                    let codec = codec_of(&f.id, alias);
                    if kept.iter().any(|held| held.codec == codec) {
                        continue;
                    }
                    let read_in = of_set
                        .codecs()
                        .find(|(document, _)| *document == codec.document)
                        .and_then(|(_, read_in)| read_in.predicate());
                    kept.push(NumberedCodec {
                        read_in,
                        kept: variants.get(&codec.document).cloned(),
                        codec,
                    });
                }
                let name = codec_bodies_name(&format!(
                    "{}{}",
                    filters::to_pascal_case(m.name.clone()),
                    filters::to_pascal_case(f.id.clone())
                ));
                let gated = gated_keeps_item(&name, &f.id, (&set_path, &set_hook), &kept);
                let bodies = if gated.is_some() {
                    name
                } else {
                    set_path.clone()
                };
                return ChainBodiesPlan {
                    own: gated.is_some(),
                    item: gated,
                    kept: variants,
                    ..plan(bodies, Some(set_hook.clone()), read)
                };
            }
            let Some(ranks) = own else {
                return plan(NO_BODIES.to_string(), None, None);
            };
            // The codec's chains hold at most as many runs as they are, each
            // of at most `KNOWN_IDENTITIES` numbers, well within a `u16`.
            let at = numbered
                .place_of(&ranks)
                .expect("the runs of a codec's own chains lie within the places a u16 holds");
            ChainBodiesPlan {
                own: true,
                item: item.take(),
                kept: kept_variants(&numbered),
                ..plan(
                    own_name.clone(),
                    Some(bodies_hook_name(&own_name)),
                    Some(at),
                )
            }
        })
        .collect()
}

impl ChainBodiesPlan {
    /// The place of a body the view keeps as the view of the codec `document`,
    /// as an expression makes it of a borrow of the place: the path of the
    /// variant of the sum the type that reads the bodies states its keeps by
    /// ([`bodies_kept_name`]).
    fn place_of(&self, document: &str) -> String {
        let variant = self.kept.get(document).unwrap_or_else(|| {
            panic!(
                "the view of the chain `{}` keeps a body as the view of `{document}`, which the \
                 bodies `{}` keep none as",
                self.field, self.bodies
            )
        });
        format!("{}::{variant}", bodies_kept_name(&self.bodies))
    }

    /// The trait a hook of the bodies is asked to be at the lifetime
    /// `lifetime`; `None` where the bodies read none.
    pub(super) fn hook_at(&self, lifetime: &str) -> Option<String> {
        self.hook.as_ref().map(|hook| format!("{hook}<{lifetime}>"))
    }

    /// Whether the chain reads the body of some identity by a codec: its
    /// admission holds a place of its bodies' table.
    pub(super) fn reads(&self) -> bool {
        self.at.is_some()
    }

    /// Whether the chain reads its bodies by a type of its own codec's module,
    /// which no other codec's module names.
    pub(super) fn reads_by_its_own(&self) -> bool {
        self.own
    }

    /// Whether the chain reads its bodies by the type of its set's module of
    /// shared bodies, which its codec then hands up ([`set_bodies_item`]), in
    /// every build or in those its set reads each body its view keeps in
    /// ([`gated_keeps_item`]): it asks a hook to be the set's.
    pub(super) fn reads_by_the_set_s(&self) -> bool {
        let of_set = crate::forge::shared_bodies::path_of(&bodies_hook_name(SET_BODIES));
        self.hook.as_deref() == Some(of_set.as_str())
    }

    /// Where the chain's numbers start in the table of the type that reads its
    /// bodies, and where an entry's body starts, which its admission holds
    /// (`ChainAdmit::reading`); `None` where the chain reads no body.
    pub(super) fn bodies_at(&self) -> Option<(u16, u32)> {
        self.at.map(|at| (at, self.body_at))
    }

    /// [`Self::bodies_at`] as the template prints the admission's
    /// `ChainAdmit::reading` (`admit.bodies_at`): the two numbers in a text,
    /// so the place 0 prints, and `None` where the chain reads no body.
    pub(super) fn admission_reading(&self) -> Option<String> {
        self.bodies_at()
            .map(|(at, body_at)| format!("{at}, {body_at}"))
    }

    /// What the chain's module prints of how its bodies are read: the type
    /// of its codec's own that reads them, with the first chain that reads by
    /// it, or the name of the chain's own it reads its set's by
    /// ([`gated_keeps_item`]).
    pub(super) fn item(&self) -> Option<&str> {
        self.item.as_deref()
    }
}

/// The bodies of the chains of the set `options` generates (docs/adr/0225,
/// D6 and D7, fifth amendment), as its module of shared bodies prints them:
/// the type every chain of the set over an entry one of whose chains reads a
/// body names, numbered once for the set ([`NumberedBodies`]), each codec
/// named from that module as an import of it would name it. `None` where no
/// chain of the set reads a body.
pub(super) fn set_bodies_item(
    options: &crate::ForgeCompileOptions,
) -> Option<crate::forge::shared_bodies::SharedItem> {
    let numbered = options.body_reads.set_bodies()?;
    Some(crate::forge::shared_bodies::SharedItem::with_impl(
        SET_BODIES.to_string(),
        numbered_bodies_item(&NumberedBodiesItem::of(
            SET_BODIES.to_string(),
            "the chains of the set".to_string(),
            numbered,
            |document| BodyCodec::of_set(document, numbered, options),
        )),
    ))
}

/// The type `item` names and its reads of bodies (docs/adr/0225, D7,
/// amendments of 2026-12-20 and fifth amendment): the runtime's
/// `ChainBodies`, the name of each codec's document by its number, by which a
/// set names the codec it reads an identity's body by, the table of the
/// numbers its chains read each rank's body by, and the judgement of a body
/// alone, a `match` on the number with one arm for each codec, the runtime's
/// one read of a known body (`read_known_body`) instantiated at the codec's
/// walk, generic over nothing else, its view dropped; and the runtime's
/// `ChainBodiesShown` for a hook of the bodies, whether the hook looks at any
/// view (the `BodyHook::SHOWS` of each) and the same `match`, each arm the
/// same read and its view shown to the hook (`show_body`).
///
/// Where a view of the chains keeps a body as its view, the type states what
/// every such chain's walk is handed its places as (`ChainBodies::Keeps`,
/// docs/adr/0180, D6, and docs/adr/0225, D7, amendments of 2026-12-25): the
/// runtime's `KeptBodies` of one sum of the places ([`bodies_kept_name`]), a
/// variant for each codec a view keeps a body as the view of, and the two
/// arms of such a codec keep the view they read in the place the body step
/// found of the body's identity and hands them, where it is one of that
/// codec's view ([`BodyCodec::judged_and_kept`]); the sum says how a place is
/// left none (`KeptPlace`), whatever codec's. Where none keeps one it is `()`.
///
/// Each arm is under
/// the cfg of the builds it is read in, those its identities are known in and
/// its module is compiled in ([`NumberedBodies`]). So a body is read once, by
/// the code that knows its type, no function pointer stands for a read, and a
/// hook none of whose body hooks looks at a body instantiates no read of one
/// for itself.
///
/// The trait a hook of the bodies is asked to be ([`bodies_hook_name`]), the
/// `BodyHook` of each view a body is read as, is printed before it, and before
/// that the trait each view read only in some builds is asked for by: a bound
/// cannot carry a cfg, so that trait asks for the view's `BodyHook` in a build
/// that reads it and for nothing in another, as a codec's gated hook trait
/// does ([`hook_item`]), and says whether the hook looks at the view, `false`
/// in a build that does not read it. So no path to a codec's module is named
/// in a build that does not compile it.
fn numbered_bodies_item(item: &NumberedBodiesItem) -> String {
    let name = &item.name;
    let hook = bodies_hook_name(name);
    let mut out: Vec<String> = Vec::new();
    let mut bounds: Vec<String> = Vec::new();
    let mut shown: Vec<String> = Vec::new();
    let mut judged: Vec<String> = Vec::new();
    let mut read: Vec<String> = Vec::new();
    let mut names: Vec<String> = Vec::new();
    let places = bodies_kept_name(name);
    let mut variants: Vec<String> = Vec::new();
    let mut left_none: Vec<String> = Vec::new();
    for (number, numbered) in item.codecs.iter().enumerate() {
        let NumberedCodec {
            codec,
            read_in,
            kept,
        } = numbered;
        let body_hook = format!("{RUNTIME_CODEC}::BodyHook<'f, {}>", codec.view());
        names.push(format!("\"{}\"", codec.document));
        let (judge, show) = match kept {
            // docs/adr/0180, D6, amendment of 2026-12-25: a codec whose view a
            // view of the chains keeps a body as is the one whose arm takes
            // the place the body step found of the body.
            Some(variant) => {
                variants.extend(read_in.as_ref().map(|read_in| format!("    #[cfg({read_in})]")));
                variants.extend(codec.kept_variant_item(variant));
                left_none.extend(
                    read_in
                        .as_ref()
                        .map(|read_in| format!("            #[cfg({read_in})]")),
                );
                left_none.push(BodyCodec::left_none(variant));
                let place = format!("{places}::{variant}");
                let at = number.to_string();
                (
                    codec.judged_and_kept(&at, &place),
                    codec.shown_and_kept(&at, &place, None),
                )
            }
            None => (
                format!(
                    "            {number} => {RUNTIME_CODEC}::judge_known_body::<{walk}>(reader),",
                    walk = codec.walk,
                ),
                format!(
                    "            {number} => {RUNTIME_CODEC}::read_known_body::<{walk}>(body, refuse_unread)\n                \
                     .map(|view| {RUNTIME_CODEC}::show_body(reader, hook, entry_of, &view, body)),",
                    walk = codec.walk,
                ),
            ),
        };
        let Some(read_in) = read_in else {
            shown.push(format!("<H as {body_hook}>::SHOWS"));
            bounds.push(body_hook);
            judged.push(judge);
            read.push(show);
            continue;
        };
        let (cfg, cfg_off) = (
            format!("#[cfg({read_in})]"),
            format!("#[cfg(not({read_in}))]"),
        );
        let helper = format!("{hook}{}", bounds.len());
        out.extend([
            format!(
                "/// The hook of the body view of `{}` of {}, read only in a",
                codec.document, item.codecs_of
            ),
            "/// build with a feature: asked for in that build, and nothing in another."
                .to_string(),
            cfg.clone(),
            "#[allow(dead_code)]".to_string(),
            format!(
                "pub trait {helper}<'f>: {body_hook} {{ #[doc = \"Whether the hook looks at the view.\"] \
                 const SHOWS_VIEW: bool = <Self as {body_hook}>::SHOWS; }}"
            ),
            String::new(),
            cfg.clone(),
            format!("impl<'f, H: ?Sized + {body_hook}> {helper}<'f> for H {{}}"),
            String::new(),
            format!(
                "/// Nothing, in a build without the feature the body view of `{}` of",
                codec.document
            ),
            format!("/// {} is read in.", item.codecs_of),
            cfg_off.clone(),
            "#[allow(dead_code)]".to_string(),
            format!(
                "pub trait {helper}<'f> {{ #[doc = \"Whether the hook looks at the view: no build \
                 without the feature reads it.\"] const SHOWS_VIEW: bool = false; }}"
            ),
            String::new(),
            cfg_off,
            format!("impl<'f, H: ?Sized> {helper}<'f> for H {{}}"),
            String::new(),
        ]);
        shown.push(format!("<H as {helper}<'f>>::SHOWS_VIEW"));
        bounds.push(format!("{helper}<'f>"));
        judged.push(format!("            {cfg}"));
        judged.push(judge);
        read.push(format!("            {cfg}"));
        read.push(show);
    }
    let bounds = bounds.join(" + ");
    // The builds a body the view of a chain keeps is read in, every build where
    // one is: the sum of their places holds a variant in no other.
    let keeps = !variants.is_empty();
    let kept_in = cfg_any(
        item.codecs
            .iter()
            .filter(|codec| codec.kept.is_some())
            .map(|codec| codec.read_in.as_deref()),
    );
    // The place a body is kept in, read by the arm of a codec a view keeps one
    // as the view of alone.
    let unkept = if keeps { "" } else { "_" };
    // A build in which a codec is not read reads no body by it, so the
    // parameters only its arm reads are unread there.
    let gated = item.codecs.iter().any(|codec| codec.read_in.is_some());
    let unread = || {
        gated
            .then(|| "    #[allow(unused_variables)]".to_string())
            .into_iter()
    };
    out.extend([
        format!(
            "/// What a hook of the bodies of {} is asked to be (docs/adr/0225,",
            item.codecs_of
        ),
        "/// D7, amendment of 2026-12-20): a `BodyHook` of each view a body is read as."
            .to_string(),
        "#[allow(dead_code)]".to_string(),
        format!("pub trait {hook}<'f>: {bounds} {{}}"),
        String::new(),
        format!("impl<'f, H: ?Sized + {bounds}> {hook}<'f> for H {{}}"),
        String::new(),
        format!(
            "/// How the bodies of the known identities of {} are read",
            item.codecs_of
        ),
        "/// (docs/adr/0199, D4; docs/adr/0225, D7, amendments of 2026-12-20 and fifth".to_string(),
        "/// amendment): each by the codec of the number its table holds for its rank".to_string(),
        "/// where its chain's admission holds, or the one the set the read is judged".to_string(),
        "/// by names for it, once, its view shown to a hook that looks at it before".to_string(),
        "/// the entry is. One type for every chain, so one walk for each entry and".to_string(),
        "/// one read of a body for each hook.".to_string(),
        "#[allow(dead_code)]".to_string(),
        format!("pub enum {name} {{}}"),
        String::new(),
    ]);
    if keeps {
        out.extend([
            format!(
                "/// Where the views of {} keep the bodies they keep as",
                item.codecs_of
            ),
            "/// their views (docs/adr/0180, D6, amendment of 2026-12-25): a borrow of the"
                .to_string(),
            "/// place of one, by the codec whose view it holds. One sum for every such"
                .to_string(),
            "/// view, so each hands the walk of its chain a keep of one type.".to_string(),
        ]);
        out.extend(kept_in.iter().map(|kept_in| format!("#[cfg({kept_in})]")));
        out.extend([
            "#[allow(dead_code)]".to_string(),
            format!("pub enum {places}<'n, 'f: 'n> {{"),
        ]);
        out.append(&mut variants);
        out.extend(["}".to_string(), String::new()]);
        out.extend(kept_place_item(&places, kept_in.as_deref(), left_none));
    }
    out.extend([
        format!("impl {RUNTIME_CODEC}::ChainBodies for {name} {{"),
        format!(
            "    const CODECS: &'static [&'static str] = &[{}];",
            names.join(", ")
        ),
        format!(
            "    const NUMBERS: &'static [u8] = &[{}];",
            table_numbers(&item.table).join(", ")
        ),
    ]);
    // docs/adr/0225, D7, seventh amendment: where no admission set of the
    // documents these bodies serve names a body, the read of a body asks no
    // set, and the program holds no call of a set's lookup.
    if !item.chosen_by_sets {
        out.push("    const CHOSEN_BY_SETS: bool = false;".to_string());
    }
    out.push(String::new());
    let none_kept = "    type Keeps<'n, 'f: 'n> = ();".to_string();
    if keeps {
        out.extend(
            kept_in
                .iter()
                .map(|kept_in| format!("    #[cfg({kept_in})]")),
        );
        out.push(keeps_item(&places));
        if let Some(kept_in) = &kept_in {
            out.extend([format!("    #[cfg(not({kept_in}))]"), none_kept]);
        }
    } else {
        out.push(none_kept);
    }
    out.push(String::new());
    out.extend(unread());
    out.extend(judge_signature(unkept));
    out.push("        match number {".to_string());
    out.extend(judged);
    out.extend([
        "            _ => false,".to_string(),
        "        }".to_string(),
        "    }".to_string(),
        "}".to_string(),
        String::new(),
        format!(
            "impl<'f, H: ?Sized + {hook}<'f>> {RUNTIME_CODEC}::ChainBodiesShown<'f, H> for {name} {{"
        ),
        format!("    const SHOWN: bool = {};", shown.join(" || ")),
        String::new(),
    ]);
    out.extend(unread());
    out.extend(read_signature(unkept));
    out.push("        match number {".to_string());
    out.extend(read);
    out.extend([
        "            _ => Ok(()),".to_string(),
        "        }".to_string(),
        "    }".to_string(),
        "}".to_string(),
        String::new(),
    ]);
    out.join("\n")
}

/// The `ChainBodies::Keeps` of a type of bodies whose views keep bodies in the
/// places of the sum `places` ([`bodies_kept_name`]), as its impl states it.
fn keeps_item(places: &str) -> String {
    format!("    type Keeps<'n, 'f: 'n> = {RUNTIME_CODEC}::KeptBodies<'n, {places}<'n, 'f>>;")
}

/// How a place of the sum `places` ([`bodies_kept_name`]) is left none
/// (`KeptPlace`), `arms` the arm of each of its variants
/// ([`BodyCodec::left_none`]), in the builds of the `cfg` predicate `kept_in`
/// where the sum is of those alone.
fn kept_place_item(places: &str, kept_in: Option<&str>, arms: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = kept_in
        .iter()
        .map(|kept_in| format!("#[cfg({kept_in})]"))
        .collect();
    out.extend([
        format!("impl<'n, 'f: 'n> {RUNTIME_CODEC}::KeptPlace for {places}<'n, 'f> {{"),
        "    fn leave_none(&mut self) {".to_string(),
        "        match self {".to_string(),
    ]);
    out.extend(arms);
    out.extend([
        "        }".to_string(),
        "    }".to_string(),
        "}".to_string(),
        String::new(),
    ]);
    out
}

/// The parameter of a type of bodies' two reads that is the place the body
/// step found of the body, named with `unkept` before it: `_` where no arm of
/// the type keeps a body.
fn place_parameter(unkept: &str) -> String {
    format!("        {unkept}place: Option<&mut {RUNTIME_CODEC}::KeptPlaceOf<'n, 'f, Self>>,")
}

/// The opening of the `ChainBodies::judge` of a type of bodies, the place a
/// body is kept in named as [`place_parameter`] names it.
fn judge_signature(unkept: &str) -> [String; 6] {
    [
        "    #[inline(always)]".to_string(),
        "    fn judge<'n, 'f: 'n>(".to_string(),
        "        number: u8,".to_string(),
        format!("        reader: &mut {RUNTIME_CODEC}::SceReader<'f>,"),
        place_parameter(unkept),
        "    ) -> bool {".to_string(),
    ]
}

/// The opening of the `ChainBodiesShown::read` of a type of bodies, its place
/// named as [`judge_signature`] names it.
fn read_signature(unkept: &str) -> [String; 13] {
    [
        "    #[inline(always)]".to_string(),
        "    fn read<'n>(".to_string(),
        format!("        reader: &mut {RUNTIME_CODEC}::SceReader<'f>,"),
        "        hook: &mut H,".to_string(),
        format!("        entry_of: ({RUNTIME_CODEC}::ChainSite, u64),"),
        "        number: u8,".to_string(),
        "        body: &'f [u8],".to_string(),
        "        refuse_unread: bool,".to_string(),
        place_parameter(unkept),
        format!("    ) -> Result<(), {RUNTIME_CODEC}::RefusedFor>"),
        "    where".to_string(),
        "        'f: 'n,".to_string(),
        "    {".to_string(),
    ]
}

/// The bodies of a chain whose view keeps a body as the view of a codec the
/// bodies of its set, at the path `set`, read only in some builds, a hook of
/// them being the trait at the path `hook` (docs/adr/0180, D6, amendment of
/// 2026-12-25). A consumer may compile the module of the chain's codec in any
/// build, and the field of a view is one of every build, so the body is read
/// and kept in each; the set's bodies name the codec only in the builds the
/// set's documents compile it in, where its module is
/// ([`crate::forge::shared_chain_bodies::module_gates`]).
///
/// So the type the chain's rule names, `name`, is the set's in a build where
/// the set reads by every codec of `kept`, the codecs the view keeps bodies
/// as the views of: the chain is walked by the instance every chain of the set
/// is walked by. In another build it is a type of this module's own, by the
/// numbers of the set: it reads the bodies the view keeps by their codecs, each
/// view shown to the hook only in the builds the hook asks for it in, and
/// every other body as the set does. `None` where the set reads by every codec
/// of `kept` in every build, and the chain's rule names the set's type.
fn gated_keeps_item(
    name: &str,
    chain: &str,
    (set, hook): (&str, &str),
    kept: &[NumberedCodec],
) -> Option<String> {
    let gates: Vec<&str> = kept
        .iter()
        .filter_map(|codec| codec.read_in.as_deref())
        .collect();
    let on = cfg_of("all", &gates)?;
    let places = bodies_kept_name(name);
    let of_set = format!("<{set} as {RUNTIME_CODEC}::ChainBodies>");
    let mut variants: Vec<String> = Vec::new();
    let mut left_none: Vec<String> = Vec::new();
    let mut numbers: Vec<String> = Vec::new();
    let mut judged: Vec<String> = Vec::new();
    let mut read: Vec<String> = Vec::new();
    for (at, numbered) in kept.iter().enumerate() {
        let variant = numbered.kept.as_deref().unwrap_or_else(|| {
            panic!(
                "the chain `{chain}` keeps a body as the view of `{}`, which its set keeps \
                 none as",
                numbered.codec.document
            )
        });
        variants.extend(numbered.codec.kept_variant_item(variant));
        left_none.push(BodyCodec::left_none(variant));
        let number = format!("KEPT_{at}");
        numbers.push(format!(
            "        const {number}: u8 = {RUNTIME_CODEC}::codec_number({of_set}::CODECS, \"{}\");",
            numbered.codec.document
        ));
        let place = format!("{places}::{variant}");
        judged.push(numbered.codec.judged_and_kept(&number, &place));
        read.push(
            numbered
                .codec
                .shown_and_kept(&number, &place, numbered.read_in.as_deref()),
        );
    }
    let mut out = vec![
        format!("/// The bodies of the chain `{chain}`: those of its set, in a build whose set"),
        "/// reads every body the view keeps as its view (docs/adr/0180, D6, amendment of"
            .to_string(),
        "/// 2026-12-25), so the chain is walked by the walk of every chain of the set."
            .to_string(),
        format!("#[cfg({on})]"),
        "#[allow(dead_code)]".to_string(),
        format!("pub type {name} = {set};"),
        String::new(),
        "/// Where the view keeps those bodies: the places of its set, in such a build."
            .to_string(),
        format!("#[cfg({on})]"),
        "#[allow(dead_code)]".to_string(),
        format!(
            "pub type {places}<'n, 'f> = {}<'n, 'f>;",
            bodies_kept_name(set)
        ),
        String::new(),
        format!("/// The bodies of the chain `{chain}` in a build whose set names no codec of"),
        "/// some body the view keeps: the bodies it keeps read by their codecs here, and"
            .to_string(),
        "/// every other as its set reads it.".to_string(),
        format!("#[cfg(not({on}))]"),
        "#[allow(dead_code)]".to_string(),
        format!("pub enum {name} {{}}"),
        String::new(),
        "/// Where the view keeps those bodies, in such a build.".to_string(),
        format!("#[cfg(not({on}))]"),
        "#[allow(dead_code)]".to_string(),
        format!("pub enum {places}<'n, 'f: 'n> {{"),
    ];
    out.append(&mut variants);
    out.extend(["}".to_string(), String::new()]);
    let off = format!("not({on})");
    out.extend(kept_place_item(&places, Some(&off), left_none));
    out.extend([
        format!("#[cfg({off})]"),
        format!("impl {RUNTIME_CODEC}::ChainBodies for {name} {{"),
        format!("    const CODECS: &'static [&'static str] = {of_set}::CODECS;"),
        format!("    const NUMBERS: &'static [u8] = {of_set}::NUMBERS;"),
        format!("    const CHOSEN_BY_SETS: bool = {of_set}::CHOSEN_BY_SETS;"),
        String::new(),
        keeps_item(&places),
        String::new(),
    ]);
    out.extend(judge_signature(""));
    out.extend(numbers.iter().cloned());
    out.push("        match number {".to_string());
    out.append(&mut judged);
    out.extend([
        format!("            _ => {of_set}::judge(number, reader, None),"),
        "        }".to_string(),
        "    }".to_string(),
        "}".to_string(),
        String::new(),
        format!("#[cfg(not({on}))]"),
        format!(
            "impl<'f, H: ?Sized + {hook}<'f>> {RUNTIME_CODEC}::ChainBodiesShown<'f, H> for {name} {{"
        ),
        format!(
            "    const SHOWN: bool = <{set} as {RUNTIME_CODEC}::ChainBodiesShown<'f, H>>::SHOWN;"
        ),
        String::new(),
    ]);
    out.extend(read_signature(""));
    out.append(&mut numbers);
    out.push("        match number {".to_string());
    out.append(&mut read);
    out.extend([
        format!("            _ => <{set} as {RUNTIME_CODEC}::ChainBodiesShown<'f, H>>::read("),
        "                reader,".to_string(),
        "                hook,".to_string(),
        "                entry_of,".to_string(),
        "                number,".to_string(),
        "                body,".to_string(),
        "                refuse_unread,".to_string(),
        "                None,".to_string(),
        "            ),".to_string(),
        "        }".to_string(),
        "    }".to_string(),
        "}".to_string(),
        String::new(),
    ]);
    Some(out.join("\n"))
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

/// A `<sce:tlv-chain>` field of a view: one walk of the chain through the
/// view's hook (`ChainHook::walk`, docs/adr/0225, D7), handed the rule of the
/// chain's site and the keep of what the view's read keeps and notes of its
/// entries, or, where the chain's rule is a type (docs/adr/0173 decision 4),
/// one call of the runtime's `walk_chain` (docs/adr/0136), instantiated at
/// the list's walk and the chain's rule. Either rule says where the chain ends
/// and its depth as it says them to the eager read. It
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
    let ViewChain {
        walk,
        by,
        keep,
        notes,
    } = chain;
    let value = list.value();
    let inputs = list.inputs.len();
    let headed = list.headed;
    let (asked, judge, judging) = notes.judge(list.law.is_some());
    // docs/adr/0225, D7: the keep holds what the walk starts with, what it
    // keeps and notes of each entry and what judges it, so the walk is handed
    // the hook, the reader, the site's rule and the keep, and nothing else.
    // Whether it judges and holds the first entry are types of the keep
    // (seventh amendment), which its builders choose and the binding leaves
    // to them.
    let heading = if headed { ".heading(&mut _first)" } else { "" };
    // docs/adr/0225, D7, amendment of 2026-12-25: what the keep keeps bodies
    // in is the type the chain's bodies state for every chain of the set,
    // whether this view keeps one or not, which the walk it is handed to names.
    let (keep, kept) = match *keep {
        KeepBy::Read => (
            format!(
                "let mut _keep: {RUNTIME_CODEC}::Kept<'_, {entry}, {inputs}, _, _, _> = {RUNTIME_CODEC}::Kept::new([{args}]){kept}{heading}{judging};\n            ",
                entry = notes.entry_of_a_frame(),
                args = list.start_args(),
                kept = notes.keep(),
            ),
            "&mut _keep",
        ),
        // The read is handed a keep only of a chain whose walk starts with no
        // input, judges nothing by it, notes no kind in it and holds no first
        // entry in it (`SetViewReads::hands_the_admission_of`), so it makes nothing.
        KeepBy::Caller(param) => {
            debug_assert!(
                inputs == 0 && !headed && judging.is_empty() && notes.kinds.is_empty(),
                "the keep of the chain `{}` holds more than the places its view keeps in",
                field.id
            );
            (String::new(), param)
        }
    };
    let call = match *by {
        ScanBy::Table(rule) => format!(
            "{RUNTIME_CODEC}::ChainHook::walk::<{walk}, _, {inputs}>(_hook, cursor, {rule}, {kept})"
        ),
        ScanBy::Rule(rule) => {
            format!(
                "{RUNTIME_CODEC}::walk_chain::<{walk}, {rule}, _, {inputs}>(cursor, _hook, {kept})"
            )
        }
    };
    // The keep notes, for a list held as its first entry and the list after
    // it, where the first entry ended (docs/adr/0180, D6).
    let first_end = if headed {
        "let _first_end = _keep.first_end();\n            "
    } else {
        ""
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
    let opening = format!("{}{}", list.judging(), list.keeping_first());
    let scan = format!(
        "{asked}let _rest = cursor.rest();\n            \
         {opening}{judge}{ranking}{keep}let _count = {call};\n            \
         {first_end}{ranked}_out.{id} = {value};"
    );
    match &field.present_if {
        None => format!("{{\n            {scan}\n        }}"),
        Some(pred) => {
            let test = present_if_test_literal(
                list.fields,
                pred,
                Language::Rust,
                &c11_source::Derived::default(),
            );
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

    /// docs/adr/0225, D7, fifteenth amendment: the rule of the site of a chain
    /// its build names for its last entry to be read in place is of the type
    /// `SoleLast`, which names the places of the chain's admission and of its
    /// scan, and is made with no place, since the type states them; it says what
    /// the read costs in its own words. The rule of any other site names its
    /// admission as a value and says nothing of a read in place.
    ///
    /// Turns red where [`ChainSiteRule::ty`] or [`ChainSiteRule::admits`]
    /// prints `SoleLast` for a site that reads nothing in place, or leaves it
    /// out of the type or the value of one that does, so the two disagree and
    /// the constant does not compile, or where [`ChainSiteRule::item`] names
    /// no cost beside it.
    #[test]
    fn a_site_that_reads_its_last_entry_in_place_says_so_in_its_rule() {
        let bodies = ChainBodiesPlan {
            field: "exts".to_string(),
            bodies: "XBodies".to_string(),
            hook: None,
            at: Some(0),
            body_at: 1,
            own: false,
            item: None,
            kept: std::collections::BTreeMap::new(),
        };
        let rule = |admission, bodies, last_in_place| ChainSiteRule {
            tables: "XChains",
            scan: "SCAN_0",
            admission,
            bodies,
            last_in_place,
        };
        let item = |rule: ChainSiteRule<'_>, slots: Option<&str>| {
            rule.item(("codec_x", "exts"), (slots, None))
        };
        let cost = "for its last entry to be read in place (`--inline-chain`)";
        let head = format!("const CODEC_X_EXTS_SITE_RULE: {RUNTIME_CODEC}::ChainSiteRule<");
        let made =
            format!("{RUNTIME_CODEC}::ChainSiteRule::new(CODEC_X_EXTS_SITE, XChains::SCAN_0, ");
        for (bodies, spelled) in [(None, NO_BODIES), (Some(&bodies), "XBodies")] {
            let last = item(rule(Some("ADMIT_0"), bodies, true), Some("SLOTS_0"));
            let stated = format!(
                "{head}{RUNTIME_CODEC}::SoleLast<XChains, {spelled}, {{ XChains::ADMIT_0 }}, \
                 {{ XChains::SCAN_0 }}>> = {made}{RUNTIME_CODEC}::SoleLast::new()\
                 .placing(XChains::SLOTS_0, {RUNTIME_CODEC}::NO_PLACES));"
            );
            assert!(
                last.contains(&stated) && last.contains(cost),
                "the rule of a site that reads its last entry in place is not `{stated}`, or says \
                 nothing of it:\n{last}"
            );
            let shared = item(rule(Some("ADMIT_0"), bodies, false), Some("SLOTS_0"));
            let stated = format!(
                "{head}{RUNTIME_CODEC}::AdmitsReading<XChains, {spelled}>> = \
                 {made}{RUNTIME_CODEC}::AdmitsReading::new(XChains::ADMIT_0)\
                 .placing(XChains::SLOTS_0, {RUNTIME_CODEC}::NO_PLACES));"
            );
            assert!(
                shared.contains(&stated)
                    && !shared.contains("SoleLast")
                    && !shared.contains("in place"),
                "the rule of any other site is not `{stated}`, or says it reads in place:\n{shared}"
            );
        }
        let every = item(rule(None, None, false), None);
        let stated = format!(
            "{head}{RUNTIME_CODEC}::AdmitsEvery<XChains>> = \
             {made}{RUNTIME_CODEC}::AdmitsEvery::new());"
        );
        assert!(
            every.contains(&stated) && !every.contains("in place"),
            "the rule of a chain that states no admission is not `{stated}`:\n{every}"
        );
    }

    /// docs/adr/0227, amendment of 2026-12-22: the slots of the entries a
    /// view keeps of a chain are made before its scan, each a borrow of the
    /// place its entry is kept in, made none first: the local the view's value
    /// is built of where it is read as a value, and its own field where it is
    /// read into the place its caller names. A chain that keeps no entry makes
    /// none.
    ///
    /// Turns red where `ChainNotes::kept_slots` borrows another place than
    /// the kept field's, in another order, makes a place none in neither form,
    /// or makes slots for a chain that keeps no entry.
    #[test]
    fn the_slots_of_kept_entries_borrow_the_place_each_entry_is_kept_in() {
        let entry = "m::EntryView";
        let kept = |id: &str, identity: u64| KeptField {
            id: id.to_string(),
            identity,
            entry: entry.to_string(),
            body: None,
        };
        let mut notes = ChainNotes {
            local: chain_notes_local("exts"),
            kinds: Vec::new(),
            ranked: Vec::new(),
            kept: vec![kept("shm", 0x4), kept("value", 0x43)],
            slots: chain_slots_local("exts"),
            bodies: None,
            bodies_kept: chain_bodies_kept_local("exts"),
            admit: None,
            entry,
        };
        let ty = format!("{RUNTIME_CODEC}::Maybe<{entry}>");
        assert_eq!(
            notes.kept_slots(false),
            Some(format!(
                "let mut _kept_shm: {ty} = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _kept_value: {ty} = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _slots_exts: [&mut {ty}; 2] = [&mut _kept_shm, &mut _kept_value];"
            ))
        );
        assert_eq!(
            notes.kept_slots(true),
            Some(format!(
                "_out.shm = {RUNTIME_CODEC}::Maybe::none();\n        \
                 _out.value = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _slots_exts: [&mut {ty}; 2] = [&mut _out.shm, &mut _out.value];"
            ))
        );
        notes.kept.clear();
        assert_eq!(
            (notes.kept_slots(false), notes.kept_slots(true)),
            (None, None)
        );
    }

    /// The codec of the document `name` of a set, as its bodies name it, its
    /// view read into its place.
    fn body_codec(name: &str) -> BodyCodec {
        BodyCodec {
            walk: format!(
                "super::{name}::{}Walk",
                filters::to_pascal_case(name.to_string())
            ),
            document: name.to_string(),
            by_value: false,
        }
    }

    /// docs/adr/0180, D6, amendments of 2026-12-22 and 2026-12-25: a body the
    /// view keeps as its view is no entry it keeps, so the site's rule names no
    /// slot for it, whatever the order the admission states them in; its place
    /// is made none and borrowed beside the slots, by its identity and as the
    /// variant of its codec of the sum the chain's bodies state, which the keep
    /// hands the walk.
    ///
    /// Turns red where `ChainNotes::rule_places` numbers a body among the
    /// entries, where `ChainNotes::kept_slots` puts a body in the slots of the
    /// entries, leaves its place unmade or names it by another identity or
    /// variant, or where `ChainNotes::keep` hands the walk no place of the
    /// bodies or hands some for a view that keeps none.
    #[test]
    fn a_body_kept_as_its_view_is_kept_by_its_identity_and_in_no_slot() {
        let entry = "m::EntryView<'a>";
        let plan = ChainBodiesPlan {
            field: "exts".to_string(),
            bodies: "super::shared_bodies::SetBodies".to_string(),
            hook: Some("super::shared_bodies::SetBodiesHook".to_string()),
            at: Some(0),
            body_at: 1,
            own: false,
            item: None,
            kept: std::collections::BTreeMap::from([
                ("other".to_string(), "Other".to_string()),
                ("stamp".to_string(), "Stamp".to_string()),
            ]),
        };
        let notes = ChainNotes {
            local: chain_notes_local("exts"),
            kinds: Vec::new(),
            ranked: Vec::new(),
            kept: vec![
                KeptField {
                    id: "stamp".to_string(),
                    identity: 0x41,
                    entry: entry.to_string(),
                    body: Some(KeptBody {
                        codec: body_codec("stamp"),
                        view: "super::stamp::StampView<'a>".to_string(),
                    }),
                },
                KeptField {
                    id: "shm".to_string(),
                    identity: 0x2,
                    entry: entry.to_string(),
                    body: None,
                },
            ],
            slots: chain_slots_local("exts"),
            bodies: Some(&plan),
            bodies_kept: chain_bodies_kept_local("exts"),
            admit: Some(("ADMIT_ONE".to_string(), 3)),
            entry,
        };
        assert_eq!(
            notes.rule_places().0.map(|run| run.expr),
            Some(
                "Self::ADMITS[Self::ADMIT_ONE as usize].kept_by_rank::<3>(&[(0x2, 0)])".to_string()
            )
        );
        assert_eq!(
            notes.keep(),
            format!(
                ".keeping(&mut _slots_exts)\
                 .keeping_bodies({RUNTIME_CODEC}::KeptBodies::new(&mut _bodies_exts))"
            )
        );
        let entry_ty = format!("{RUNTIME_CODEC}::Maybe<{entry}>");
        let body_ty = format!("{RUNTIME_CODEC}::Maybe<super::stamp::StampView<'a>>");
        assert_eq!(
            notes.kept_slots(true),
            Some(format!(
                "_out.stamp = {RUNTIME_CODEC}::Maybe::none();\n        \
                 _out.shm = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _slots_exts: [&mut {entry_ty}; 1] = [&mut _out.shm];\n        \
                 let mut _bodies_exts = \
                 [(0x41, super::shared_bodies::SetBodiesKept::Stamp(&mut _out.stamp))];"
            ))
        );
        assert_eq!(
            notes.kept_slots(false),
            Some(format!(
                "let mut _kept_stamp: {body_ty} = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _kept_shm: {entry_ty} = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _slots_exts: [&mut {entry_ty}; 1] = [&mut _kept_shm];\n        \
                 let mut _bodies_exts = \
                 [(0x41, super::shared_bodies::SetBodiesKept::Stamp(&mut _kept_stamp))];"
            ))
        );
        let plain = ChainNotes {
            kept: notes.kept[1..].to_vec(),
            ..notes
        };
        assert_eq!(plain.keep(), ".keeping(&mut _slots_exts)");
        assert_eq!(
            plain.kept_slots(true),
            Some(format!(
                "_out.shm = {RUNTIME_CODEC}::Maybe::none();\n        \
                 let mut _slots_exts: [&mut {entry_ty}; 1] = [&mut _out.shm];"
            ))
        );
    }

    /// The type that reads the bodies of the chains of a set by the codecs
    /// `codecs`, each by its document's name, the builds it is read in and the
    /// variant of the place of a body kept as its view.
    fn numbered(codecs: &[(&str, Option<&str>, Option<&str>)]) -> String {
        numbered_bodies_item(&NumberedBodiesItem {
            name: "SetBodies".to_string(),
            codecs_of: "the chains of the set".to_string(),
            codecs: codecs
                .iter()
                .map(|(name, read_in, kept)| NumberedCodec {
                    codec: body_codec(name),
                    read_in: read_in.map(str::to_string),
                    kept: kept.map(str::to_string),
                })
                .collect(),
            table: vec![0],
            chosen_by_sets: false,
        })
    }

    /// docs/adr/0225, D7, amendment of 2026-12-25: the bodies of a set state
    /// one sum of the places its views keep bodies in, a variant for each codec
    /// a view keeps one as the view of, which every chain of the set hands its
    /// walk a keep of; the arm of such a codec keeps the view it read, and the
    /// arm of any other, and every arm of a set no view of which keeps a body,
    /// is the read it was. A codec read only in some builds has its variant and
    /// its arms in those, and where no build reads one in every build, the sum
    /// is of those builds alone and the keep of the others is none.
    ///
    /// Turns red where `numbered_bodies_item` states a sum where no view keeps
    /// a body, leaves a kept codec out of it, looks for the place of a body in
    /// the arm of a codec no view keeps one as the view of, or states a variant
    /// or the sum in a build that reads no body by its codec.
    #[test]
    fn the_bodies_of_a_set_state_one_sum_of_the_places_its_views_keep_bodies_in() {
        let none = numbered(&[("stamp", None, None), ("unit", None, None)]);
        for said in [
            "    type Keeps<'n, 'f: 'n> = ();\n",
            "        _place: Option<&mut ::sce_forge_runtime::codec::KeptPlaceOf<'n, 'f, Self>>,\n    ) -> bool {\n",
            "            0 => ::sce_forge_runtime::codec::judge_known_body::<super::stamp::StampWalk>(reader),\n",
        ] {
            assert!(none.contains(said), "{said}\n--- in ---\n{none}");
        }
        assert!(
            !none.contains("SetBodiesKept") && !none.contains("::KeptPlace for"),
            "{none}"
        );

        let one = numbered(&[("stamp", None, Some("Stamp")), ("unit", None, None)]);
        for said in [
            "pub enum SetBodiesKept<'n, 'f: 'n> {\n    \
             /// A body read by `stamp`.\n    \
             Stamp(&'n mut ::sce_forge_runtime::codec::Maybe<\
             <super::stamp::StampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>),\n}\n",
            "    type Keeps<'n, 'f: 'n> = ::sce_forge_runtime::codec::KeptBodies<'n, SetBodiesKept<'n, 'f>>;\n",
            "impl<'n, 'f: 'n> ::sce_forge_runtime::codec::KeptPlace for SetBodiesKept<'n, 'f> {\n    \
             fn leave_none(&mut self) {\n        match self {\n            \
             Self::Stamp(at) => **at = ::sce_forge_runtime::codec::Maybe::none(),\n        }\n    }\n}\n",
            "        place: Option<&mut ::sce_forge_runtime::codec::KeptPlaceOf<'n, 'f, Self>>,\n    ) -> bool {\n",
            "        place: Option<&mut ::sce_forge_runtime::codec::KeptPlaceOf<'n, 'f, Self>>,\n    ) -> Result<",
            "            0 => ::sce_forge_runtime::codec::judge_body_in_place::<super::stamp::StampWalk>(\n                \
             reader,\n                match place {\n                    \
             Some(SetBodiesKept::Stamp(at)) => Some(&mut **at),\n                    \
             _ => None,\n                },\n                \
             |reader, view| <<super::stamp::StampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>\
             ::read_into_with(reader, view, &mut ()),\n            ),\n",
            "            1 => ::sce_forge_runtime::codec::judge_known_body::<super::unit::UnitWalk>(reader),\n",
            "            0 => ::sce_forge_runtime::codec::read_known_body::<super::stamp::StampWalk>(body, refuse_unread)\n                \
             .map(|view| {\n                    \
             ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body);\n                    \
             if let Some(SetBodiesKept::Stamp(at)) = place {\n                        \
             at.set(view);\n                    }\n                }),\n",
            "            1 => ::sce_forge_runtime::codec::read_known_body::<super::unit::UnitWalk>(body, refuse_unread)\n                \
             .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body)),\n",
        ] {
            assert!(one.contains(said), "{said}\n--- in ---\n{one}");
        }
        assert!(!one.contains("#[cfg("), "{one}");

        let gated = numbered(&[
            ("stamp", Some("feature = \"stamps\""), Some("Stamp")),
            ("unit", None, None),
            ("zint", Some("feature = \"zints\""), Some("Zint")),
        ]);
        let any = "any(feature = \"stamps\", feature = \"zints\")";
        for said in [
            format!("#[cfg({any})]\n#[allow(dead_code)]\npub enum SetBodiesKept<'n, 'f: 'n> {{\n"),
            "    #[cfg(feature = \"zints\")]\n    /// A body read by `zint`.\n    Zint("
                .to_string(),
            format!(
                "#[cfg({any})]\nimpl<'n, 'f: 'n> ::sce_forge_runtime::codec::KeptPlace for \
                 SetBodiesKept<'n, 'f> {{\n    fn leave_none(&mut self) {{\n        \
                 match self {{\n            #[cfg(feature = \"stamps\")]\n            Self::Stamp(at)"
            ),
            format!("    #[cfg({any})]\n    type Keeps<'n, 'f: 'n> = ::sce_forge_runtime"),
            format!("    #[cfg(not({any}))]\n    type Keeps<'n, 'f: 'n> = ();\n"),
        ] {
            assert!(gated.contains(&said), "{said}\n--- in ---\n{gated}");
        }
        // One read in every build is kept in every build.
        let either = numbered(&[
            ("stamp", None, Some("Stamp")),
            ("zint", Some("feature = \"zints\""), Some("Zint")),
        ]);
        assert!(
            either.contains("\n#[allow(dead_code)]\npub enum SetBodiesKept<'n, 'f: 'n> {")
                && !either.contains("cfg(feature = \"zints\")]\n#[allow(dead_code)]\npub enum")
                && !either.contains("type Keeps<'n, 'f: 'n> = ();"),
            "{either}"
        );
    }

    /// docs/adr/0225, D7, eleventh amendment: the arm of a codec a view keeps
    /// a body as the view of keeps it as the codec's view is read, a view read
    /// into its place read where it is kept and one that is a value stored
    /// there whole, with no default of it made first (docs/adr/0227, amendment
    /// of 2026-12-18).
    ///
    /// Turns red where `BodyCodec::judged_and_kept` asks a view read by its
    /// value read for its read into a place, or stores one read into its place
    /// by its value.
    #[test]
    fn a_kept_body_is_stored_whole_where_its_view_is_a_value_and_else_read_in_place() {
        let in_place = body_codec("stamp");
        let by_value = BodyCodec {
            by_value: true,
            ..body_codec("stamp")
        };
        let arm = |codec: &BodyCodec| codec.judged_and_kept("0", "SetBodiesKept::Stamp");
        assert_eq!(
            arm(&by_value),
            "            0 => ::sce_forge_runtime::codec::judge_kept_body::<super::stamp::StampWalk>(\n                \
             reader,\n                match place {\n                    \
             Some(SetBodiesKept::Stamp(at)) => Some(&mut **at),\n                    \
             _ => None,\n                },\n            ),"
        );
        let printed = arm(&in_place);
        assert!(
            printed.contains("::judge_body_in_place::<super::stamp::StampWalk>(")
                && printed.contains("::read_into_with(reader, view, &mut ()),"),
            "{printed}"
        );
    }

    /// docs/adr/0180, D6, amendment of 2026-12-25: a chain whose view keeps a
    /// body its set reads only in some builds reads by a name of its own, the
    /// set's type in those builds, so its walk is the walk of every chain of
    /// the set, and in any other a type that reads the bodies the view keeps by
    /// their codecs, by the numbers of the set, each shown to the hook only in
    /// the builds the hook asks for it in, and every other body as the set. A
    /// chain whose kept bodies its set reads in every build has no such name.
    ///
    /// Turns red where `gated_keeps_item` prints a name for a chain every build
    /// reads the kept bodies of, or a type of the chain's own in a build its
    /// set reads them all in, where that type shows a body in a build the hook
    /// asks for no view of it in, or where it reads any other body than the
    /// kept by another way than the set's.
    #[test]
    fn a_kept_body_its_set_reads_in_some_builds_is_read_by_a_name_of_its_chain() {
        let kept = |name: &str, variant: &str, read_in: Option<&str>| NumberedCodec {
            codec: body_codec(name),
            read_in: read_in.map(str::to_string),
            kept: Some(variant.to_string()),
        };
        let item = |kept: &[NumberedCodec]| {
            gated_keeps_item(
                "CodecOneExtsBodies",
                "exts",
                ("super::shared::SetBodies", "super::shared::SetBodiesHook"),
                kept,
            )
        };
        assert_eq!(item(&[kept("stamp", "Stamp", None)]), None);
        assert_eq!(item(&[]), None);
        let printed = item(&[
            kept("stamp", "Stamp", Some("feature = \"stamps\"")),
            kept("unit", "Unit", None),
        ])
        .expect("the set reads the stamp only in some builds");
        let on = "feature = \"stamps\"";
        for said in [
            format!(
                "#[cfg({on})]\n#[allow(dead_code)]\n\
                 pub type CodecOneExtsBodies = super::shared::SetBodies;\n"
            ),
            format!(
                "#[cfg({on})]\n#[allow(dead_code)]\n\
                 pub type CodecOneExtsBodiesKept<'n, 'f> = super::shared::SetBodiesKept<'n, 'f>;\n"
            ),
            format!("#[cfg(not({on}))]\n#[allow(dead_code)]\npub enum CodecOneExtsBodies {{}}\n"),
            "        const KEPT_0: u8 = ::sce_forge_runtime::codec::codec_number(\
             <super::shared::SetBodies as ::sce_forge_runtime::codec::ChainBodies>::CODECS, \
             \"stamp\");\n"
                .to_string(),
            "            KEPT_0 => ::sce_forge_runtime::codec::judge_body_in_place::<super::stamp::StampWalk>("
                .to_string(),
            format!(
                "#[cfg(not({on}))]\nimpl<'n, 'f: 'n> ::sce_forge_runtime::codec::KeptPlace for \
                 CodecOneExtsBodiesKept<'n, 'f> {{\n"
            ),
            format!(
                "                    #[cfg({on})]\n                    \
                 ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body);\n"
            ),
            // The unit, which the hook asks for in every build, is shown in
            // every one.
            "::read_known_body::<super::unit::UnitWalk>(body, refuse_unread)\n                \
             .map(|view| {\n                    ::sce_forge_runtime::codec::show_body("
                .to_string(),
            "            _ => <super::shared::SetBodies as ::sce_forge_runtime::codec::ChainBodies>\
             ::judge(number, reader, None),\n"
                .to_string(),
            "            _ => <super::shared::SetBodies as \
             ::sce_forge_runtime::codec::ChainBodiesShown<'f, H>>::read(\n                \
             reader,\n                hook,\n                entry_of,\n                \
             number,\n                body,\n                refuse_unread,\n                \
             None,\n            ),\n"
                .to_string(),
            "impl<'f, H: ?Sized + super::shared::SetBodiesHook<'f>> \
             ::sce_forge_runtime::codec::ChainBodiesShown<'f, H> for CodecOneExtsBodies {\n"
                .to_string(),
        ] {
            assert!(printed.contains(&said), "{said}\n--- in ---\n{printed}");
        }
        // Two codecs of two features: the set reads both where both hold.
        let both = item(&[
            kept("stamp", "Stamp", Some("feature = \"stamps\"")),
            kept("zint", "Zint", Some("feature = \"zints\"")),
        ])
        .expect("the set reads both only in some builds");
        assert!(
            both.contains(
                "#[cfg(not(all(feature = \"stamps\", feature = \"zints\")))]\n#[allow(dead_code)]\n\
                 pub enum CodecOneExtsBodies {}\n"
            ),
            "{both}"
        );
    }

    /// The codec of the conformance resource `name`.
    fn codec(name: &str) -> CodecModel {
        let path = std::path::Path::new(crate::PACKAGE_DIR)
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

    /// A chain that carries a test of the entry before is scanned by its table,
    /// the inputs it carries among those the keep hands each entry, and so walked
    /// through its hook as every chain scanned by its table is (docs/adr/0225,
    /// D7); a chain whose flag is of a carrier its entry does not answer keeps
    /// its typed rule, and says why.
    ///
    /// Turns red where `chain_scan_plan` keeps a typed rule for a chain because
    /// it carries a value from one entry to the next.
    #[test]
    fn a_chain_whose_rule_is_no_range_of_a_carrier_keeps_its_typed_rule_and_says_why() {
        let chain = field_of("codec_chain_prev_carrier", "entries");
        let entry = codec("codec_chain_prev_entry");
        assert_eq!(
            chain_scan_plan(&chain, &entry.fields, 2),
            Ok(ChainScanPlan {
                flag: true,
                depth: Some(4),
                follows: (7, 1),
                carrier: 0,
                inputs: 2,
                admit: None,
            })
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
            Err(ChainScanByType::AdmissionAndEndOnTwoCarriers)
        );
    }

    /// A chain that carries whether the entry before it was a marker
    /// (`<sce:entry-flag-bind>`) and states which entries it admits is scanned by
    /// its table, the input it carries among those the keep hands each entry and
    /// its admission read off the carrier its flag is of; the same chain with no
    /// admission is scanned by the same table, admitting every entry
    /// (docs/adr/0173 decisions 4 and 5; docs/adr/0225, D7).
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
        let unadmitted =
            chain_scan_plan(&unadmitted, &entry.fields, 1).expect("the chain is scanned");
        assert_eq!(
            (
                unadmitted.flag,
                unadmitted.depth,
                unadmitted.follows,
                unadmitted.carrier,
                unadmitted.inputs,
                unadmitted.admit
            ),
            (true, Some(4), (7, 1), 0, 1, None)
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

    /// docs/adr/0199, D2; docs/adr/0225, D7, amendment of 2026-12-20: what a
    /// chain adds to the identities it knows is its reserved value alone, and
    /// a chain that reserves none has no rules, whatever bodies its document
    /// or a set reads: the bodies are read by a type of the codec's module,
    /// not by the chain's rules.
    ///
    /// Turns red where `ChainScanPlan::context` prints rules for a chain that
    /// reserves nothing, or names a body's read or where it starts in them.
    #[test]
    fn a_chains_rules_are_the_value_it_reserves_and_no_read_of_a_body() {
        let chain = field_of("codec_chain_admit", "extensions");
        let entry = codec("codec_chain_admit_entry");
        let plan = chain_scan_plan(&chain, &entry.fields, 0).expect("the chain is scanned");
        let context = plan.context(
            "CODEC_CHAIN_ADMIT_EXTENSIONS_SCAN",
            ("codec_chain_admit", "extensions"),
        );
        assert!(context["admit"]["rules"].is_null(), "{context}");

        let chain = field_of("codec_admission_push", "extensions");
        let entry = codec("codec_zenoh_ext_entry");
        let plan = chain_scan_plan(&chain, &entry.fields, entry.flag_inputs.len())
            .expect("the chain is scanned");
        let context = plan.context(
            "CODEC_ADMISSION_PUSH_EXTENSIONS_SCAN",
            ("codec_admission_push", "extensions"),
        );
        assert_eq!(
            context["admit"]["rules"],
            serde_json::json!({
                "name": "CODEC_ADMISSION_PUSH_EXTENSIONS_RULES",
                "at": "CODEC_ADMISSION_PUSH_EXTENSIONS_RULES",
                "reserved": { "bit": 5, "width": 2, "value": "0x3" },
            })
        );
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
    /// place among the fields and the number the field the view holds it in
    /// presents, widened to a `u64` where it is narrower and as it stands where
    /// it is one (clippy::useless_conversion).
    ///
    /// Turns red where `entry_carriers_context` converts a carrier without
    /// asking its type, or leaves a narrow one unconverted.
    #[test]
    fn an_entry_answers_each_unsigned_flags_carrier_by_its_place() {
        assert_eq!(
            entry_carriers_context(&codec("codec_zenoh_ext_entry").fields),
            serde_json::json!({ "arms": [{ "place": 0, "number": "u64::from(self.header)" }] })
        );
        assert_eq!(
            entry_carriers_context(&codec("codec_chain_prev_carrier").fields),
            serde_json::json!({ "arms": [{ "place": 0, "number": "u64::from(self.head)" }] })
        );
        let mut head = codec("codec_zenoh_ext_entry").fields;
        for (carrier, number) in [
            (SceType::Uint8, "u64::from(self.header)"),
            (SceType::Uint16, "u64::from(self.header)"),
            (SceType::Uint32, "u64::from(self.header)"),
            (SceType::Uint64, "self.header"),
        ] {
            head[0].sce_type = carrier.clone();
            assert_eq!(
                entry_carriers_context(&head),
                serde_json::json!({ "arms": [{ "place": 0, "number": number }] }),
                "{carrier:?}"
            );
        }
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
            headed: false,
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
    /// own chains' entries. A body of a known identity a table admitted is read
    /// by the hook trait of the codec whose chain it is, so the trait asks each
    /// codec it hands its hook to, and the adapter asks the trait
    /// (docs/adr/0225, D7, amendment of 2026-12-20).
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
        let tabled = hook_item(&m, &imports, &cfgs, (true, &[]));
        for answer in [
            format!("if let Some(shown) = entry.as_view::<{entry}>() {{"),
            format!("return Some(<Self as {RUNTIME_CODEC}::ChainHook<'f, {entry}>>::entry("),
            format!(
                "if let Some(shown) = <Self as {child}>::show_table_entry(self, site, bytes, entry) {{"
            ),
            format!(
                "impl<'f, H: ?Sized + CodecChainAdmitHook<'f>> {RUNTIME_TABLE}::TableHook<'f> for CodecChainAdmitTableHook<'_, H> {{"
            ),
            "<H as CodecChainAdmitHook<'f>>::show_table_entry(self.0, site, bytes, entry)"
                .to_string(),
            format!(
                "\n        <Self as {child}>::read_table_body(self, reader, admit, entry_of, rank, entry)\n    }}"
            ),
            "<H as CodecChainAdmitHook<'f>>::read_table_body(self.0, reader, admit, entry_of, rank, entry);"
                .to_string(),
        ] {
            assert!(tabled.contains(&answer), "{answer}\n---\n{tabled}");
        }
        // What a chain admits is judged by the set its reader carries, so a
        // hook answers nothing of it (docs/adr/0229, D2); the admission is
        // handed to the read of a body alone, and no body of the codec's own
        // chains is read by a codec.
        for judged in ["ADMITS", "RefusedEntry", "TABLE.key()", "ChainBodies"] {
            assert!(!tabled.contains(judged), "{judged}\n---\n{tabled}");
        }
        let printed = hook_item(&m, &imports, &cfgs, (false, &[]));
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
                "if let Some(shown) = <Self as {child}>::show_table_entry(self, site, bytes, entry) {{"
            )),
            "{printed}"
        );
        assert!(!printed.contains("TableType"), "{printed}");
        assert!(!printed.contains("as_view::<"), "{printed}");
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

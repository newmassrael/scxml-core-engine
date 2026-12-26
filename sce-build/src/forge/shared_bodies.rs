// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The module of a generated set that holds the bodies its codecs share
//! (docs/adr/0225, D6).
//!
//! A body several codecs of a set read or write alike (docs/adr/0225, D4 and
//! D5) is printed once. Where it is printed is a fact of the build that
//! compiles the set, not of the set alone: a consumer may compile each codec
//! module under a feature of its own, and a body printed in the module of one
//! codec of a group is then missing from a build that compiles another codec of
//! the group without it. So the body is printed in a module of the set no
//! codec's gate covers, `shared_bodies` ([`MODULE`]), beside the codec modules,
//! which each codec names it by as it names its siblings (`super::shared_bodies`).
//! Its signature names no type of a codec of the group: a read of a view
//! answers the fields it read as a value of a type of the module's own, and a
//! write of a head is handed each field as its value.
//!
//! The generation of each codec hands up the items of the module it names
//! ([`SharedItem`], [`crate::generator::GeneratedOutput::shared`]), each
//! named by the digest of its text; the set's module is the items its codecs
//! name, each once ([`SharedItems::of`]), which
//! [`crate::compile_rust_shared_bodies`] prints. No codec prints a body
//! another reads, so each codec compiles beside the module and its own imports
//! whatever other codec of the set a build leaves out.

use std::collections::{BTreeMap, BTreeSet};

use sha2::{Digest as _, Sha256};

use crate::forge::body_reads::SetCodec;
use crate::forge::chain_tables::{ChainTableEntry, ChainTableKind, ChainTableSet};
use crate::forge::error::{ChainSiteCollision, ForgeError, GenerateError, ManifestError};
use crate::forge::generator::NamedUse;

/// The name of the module of a set's shared bodies, beside the codec modules:
/// a codec names an item of it as `super::shared_bodies::<item>`.
pub const MODULE: &str = "shared_bodies";

/// The file the module of a set's shared bodies is written to, beside the
/// codec modules' files.
pub fn file_name() -> String {
    format!("{MODULE}.rs")
}

/// Whether a codec of `set` bears the name of the module of its shared bodies
/// ([`MODULE`]), whose module would then be that codec's: such a set has no
/// room for the module beside its codecs, and shares no body.
pub(crate) fn names_the_module(set: &[SetCodec<'_>]) -> bool {
    set.iter()
        .any(|member| crate::filters::to_snake_case(member.codec.name.clone()) == MODULE)
}

/// The first 64 bits of the SHA-256 of `text`, in lower-case hexadecimal: the
/// part of a shared item's name that is its text (docs/adr/0225, D1 to D6).
/// Each name writes it in the case its kind of item is named in: a function's
/// name in snake case, as it is here; a static's and a type's in upper case
/// ([`upper_digest`]).
pub(crate) fn digest(text: &str) -> String {
    use std::fmt::Write as _;
    let mut hex = String::with_capacity(16);
    for byte in Sha256::digest(text.as_bytes()).iter().take(8) {
        let _ = write!(hex, "{byte:02x}");
    }
    hex
}

/// [`digest`] in upper-case hexadecimal, the case a static's name
/// (`SCREAMING_SNAKE_CASE`) and a type's (`UpperCamelCase`) take it in.
pub(crate) fn upper_digest(text: &str) -> String {
    digest(text).to_ascii_uppercase()
}

/// The name of the type the one read of the views of a set read alike answers
/// (docs/adr/0225, D4): `ShapedView` and the upper-case digest of the item's
/// text, a Rust type name in upper camel case. The read is the type's
/// `read_with`.
pub(crate) fn view_type_name(digest_of_text: &str) -> String {
    format!("ShapedView{}", digest_of_text.to_ascii_uppercase())
}

/// The name of the one write of the heads of a set written alike
/// (docs/adr/0225, D5): `write_shaped_` and the lower-case digest of its
/// text, a Rust function name in snake case.
pub(crate) fn head_function_name(digest_of_text: &str) -> String {
    format!("write_shaped_{}", digest_of_text.to_ascii_lowercase())
}

/// The path a codec module names an item of the set's shared module by.
pub(crate) fn path_of(item: &str) -> String {
    format!("super::{MODULE}::{item}")
}

/// An item of the module of a set's shared bodies: a body the codecs of a group
/// read or write alike, as the generation of each of them prints it
/// (docs/adr/0225, D6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedItem {
    /// The item's name, which holds the digest of its text.
    pub(crate) name: String,
    /// The item's text, as the module prints it.
    pub(crate) text: String,
    /// The `use` lines the codec that printed it brings bare names in by,
    /// each kept in the module where an item names one of its names.
    pub(crate) uses: Vec<NamedUse>,
    /// Whether the item is a type and the impl of it, inside which `Self` is
    /// that type; a function names no `Self`.
    holds_self: bool,
    /// The table of the set's chains the item is an entry of, and how many
    /// places it holds, where it is one ([`Self::chain_table`]): the module
    /// prints it in the tables of the set's chains, and not as an item.
    table: Option<(ChainTableKind, usize)>,
    /// The chain whose names the item is, where it is that
    /// ([`Self::chain_site`]): the module prints it in its one function that
    /// answers them, and not as an item.
    site: Option<NamedChain>,
}

/// A chain of a codec of a set, by the two names its site stands for
/// (docs/adr/0225, D7, sixteenth amendment): the codec's document name and the
/// id of the chain's field.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct NamedChain {
    pub(crate) codec: String,
    pub(crate) field: String,
}

impl SharedItem {
    /// A function of the module, `text` its item, named `name`, which carries
    /// no `use` line yet.
    pub(crate) fn function(name: String, text: String) -> Self {
        Self {
            name,
            text,
            uses: Vec::new(),
            holds_self: false,
            table: None,
            site: None,
        }
    }

    /// A type of the module and the impl of it, `text` the two items, named
    /// `name`, which carries no `use` line yet.
    pub(crate) fn with_impl(name: String, text: String) -> Self {
        Self {
            name,
            text,
            uses: Vec::new(),
            holds_self: true,
            table: None,
            site: None,
        }
    }

    /// An entry of the tables of the set's chains (docs/adr/0225, D7, fifth
    /// amendment): named by its table and the digest of its expression, its
    /// text that expression, which names the tables as `Self` and the runtime
    /// by its path, so it carries no `use` line.
    pub(crate) fn chain_table(entry: &ChainTableEntry) -> Self {
        Self {
            name: entry.name(),
            text: entry.expr.clone(),
            uses: Vec::new(),
            holds_self: true,
            table: Some((entry.kind, entry.len)),
            site: None,
        }
    }

    /// The names of the chain `field` of the codec `codec` (docs/adr/0225, D7,
    /// sixteenth amendment): the item's name and its text are the two joined
    /// by a full stop, which is no name of an item the module prints, so two
    /// chains are two items. Its text names nothing, so it carries no `use`
    /// line.
    pub(crate) fn chain_site(codec: &str, field: &str) -> Self {
        let text = format!("{codec}.{field}");
        Self {
            name: text.clone(),
            text,
            uses: Vec::new(),
            holds_self: true,
            table: None,
            site: Some(NamedChain {
                codec: codec.to_string(),
                field: field.to_string(),
            }),
        }
    }

    /// The first name the item names bare that the module of the codec whose
    /// text is `module` declares or brings in by a `use` line the item does
    /// not carry, or `Self` where the item names it and is a function: a name
    /// the module of shared bodies does not hold, so the item does not compile
    /// there. `None` where the item names only what it carries, its own
    /// items, and paths (docs/adr/0225, D6).
    pub(crate) fn foreign_name(&self, module: &str) -> Option<String> {
        // The names of a chain are text and no code.
        if self.site.is_some() {
            return None;
        }
        let code = crate::forge::generator::naming_code(&self.text);
        if !self.holds_self && crate::filters::names_word(&code, "Self") {
            return Some("Self".to_string());
        }
        let carried: Vec<&str> = self
            .uses
            .iter()
            .flat_map(|named| named.names.iter().map(String::as_str))
            .collect();
        module_names(module)
            .into_iter()
            .filter(|name| !carried.contains(&name.as_str()))
            .find(|name| name == "*" || crate::filters::names_word(&code, name))
    }

    /// The item's name: the type or the function the codecs that share it
    /// call, which holds the digest of its text.
    pub fn name(&self) -> &str {
        &self.name
    }

    /// The item's text, as the module prints it.
    pub fn text(&self) -> &str {
        &self.text
    }
}

/// The `use` line every Rust codec module opens with, the runtime's names its
/// code names bare (`forge/rust/codec.rs.jinja2`), which each item a codec
/// hands up carries.
pub(crate) fn codec_runtime_use() -> NamedUse {
    NamedUse {
        gate: String::new(),
        path: "sce_forge_runtime::codec".to_string(),
        names: ["CodecError", "SceCursor", "SceReader", "SceSink"]
            .into_iter()
            .map(str::to_string)
            .collect(),
    }
}

/// The names the Rust module `text` holds bare: each item it declares at its
/// top level (a line that starts with the item, as a generated module writes
/// it), and each name a `use` line of it brings in, `*` for a glob, which
/// brings in names no text lists.
fn module_names(text: &str) -> Vec<String> {
    const ITEMS: [&str; 10] = [
        "struct ",
        "enum ",
        "union ",
        "type ",
        "trait ",
        "fn ",
        "const ",
        "static ",
        "mod ",
        "macro_rules! ",
    ];
    let ident = |rest: &str| -> String {
        rest.chars()
            .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
            .collect()
    };
    let unpublished = |line: &str| -> String {
        match line.strip_prefix("pub") {
            Some(rest) if rest.starts_with('(') => rest
                .split_once(')')
                .map_or(String::new(), |(_, item)| item.trim_start().to_string()),
            Some(rest) if rest.starts_with(' ') => rest.trim_start().to_string(),
            _ => line.to_string(),
        }
    };
    let mut names: Vec<String> = Vec::new();
    for line in text.lines() {
        let item = unpublished(line.trim_start());
        if let Some(path) = item.strip_prefix("use ") {
            let path = path.trim_end().trim_end_matches(';');
            let listed = match path.split_once('{') {
                Some((_, inner)) => inner.trim_end_matches('}').to_string(),
                None => path.rsplit("::").next().unwrap_or(path).to_string(),
            };
            for one in listed
                .split(',')
                .map(str::trim)
                .filter(|one| !one.is_empty())
            {
                let name = one.rsplit(" as ").next().unwrap_or(one);
                let name = name.rsplit("::").next().unwrap_or(name).trim();
                if name != "self" && !name.is_empty() && !names.iter().any(|n| n == name) {
                    names.push(name.to_string());
                }
            }
            continue;
        }
        if line.starts_with(char::is_whitespace) {
            continue;
        }
        let item = item.strip_prefix("unsafe ").unwrap_or(&item);
        if let Some(rest) = ITEMS.iter().find_map(|kind| item.strip_prefix(kind)) {
            let rest = rest.strip_prefix("mut ").unwrap_or(rest);
            let name = ident(rest);
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
    }
    names
}

/// Why the items a set's codecs name are not one module.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum SharedItemConflict {
    /// Two items of one name whose texts differ, which no generation prints,
    /// since a name holds the digest of its item's text.
    #[error(
        "two shared bodies of the set are named `{name}` and their texts differ \
         (docs/adr/0225, D6): the name is the digest of the text, so the \
         generations that printed them disagree"
    )]
    Texts {
        /// The name the two items share.
        name: String,
    },
    /// Two chains of the set whose sites are one number (docs/adr/0225, D7,
    /// sixteenth amendment): what a build that generates its set one document
    /// at a time, whose runs see no set, is refused by.
    #[error(transparent)]
    Sites(ChainSiteCollision),
}

impl From<SharedItemConflict> for ForgeError {
    fn from(conflict: SharedItemConflict) -> Self {
        match conflict {
            SharedItemConflict::Texts { .. } => {
                Self::from(GenerateError::TemplateRender(conflict.to_string()))
            }
            SharedItemConflict::Sites(collision) => {
                Self::from(ManifestError::ChainSiteCollision(Box::new(collision)))
            }
        }
    }
}

/// The items of the module of a set's shared bodies: each item a codec of the
/// set names, once, in the order of their names, and the `use` lines any of
/// them may need, each once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SharedItems {
    items: Vec<SharedItem>,
    /// The entries of the tables of the set's chains the items hold
    /// ([`SharedItem::chain_table`]), which the module prints as one type
    /// ([`crate::forge::chain_tables::SET_TABLES`]).
    tables: ChainTableSet,
    /// The chains whose names the items are ([`SharedItem::chain_site`]), which
    /// the module's one function answers by the numbers of their sites.
    sites: BTreeSet<NamedChain>,
}

impl SharedItems {
    /// The module of the items `named`, each item the generation of a codec of
    /// the set handed up: items of one name are one item, which every codec of
    /// its group prints alike, so it is kept once. Two items of one name whose
    /// texts differ are refused, since no generation prints them, and so are
    /// two chains whose sites are one number, which no run of a build that
    /// generates one document at a time sees.
    pub fn of<'a>(
        named: impl IntoIterator<Item = &'a SharedItem>,
    ) -> Result<Self, SharedItemConflict> {
        let mut by_name: BTreeMap<&str, SharedItem> = BTreeMap::new();
        for item in named {
            match by_name.get_mut(item.name.as_str()) {
                Some(kept) if kept.text != item.text => {
                    return Err(SharedItemConflict::Texts {
                        name: item.name.clone(),
                    })
                }
                Some(kept) => {
                    for named_use in &item.uses {
                        if !kept.uses.contains(named_use) {
                            kept.uses.push(named_use.clone());
                        }
                    }
                }
                None => {
                    by_name.insert(&item.name, item.clone());
                }
            }
        }
        let mut items = Vec::new();
        let mut tables = ChainTableSet::default();
        let mut sites = BTreeSet::new();
        for item in by_name.into_values() {
            if let Some(chain) = item.site {
                sites.insert(chain);
            } else if let Some((kind, len)) = item.table {
                tables.add(ChainTableEntry {
                    kind,
                    len,
                    expr: item.text,
                });
            } else {
                items.push(item);
            }
        }
        let named = Self {
            items,
            tables,
            sites,
        };
        match crate::forge::chain_site::collision(named.sites()) {
            Some(collision) => Err(SharedItemConflict::Sites(collision)),
            None => Ok(named),
        }
    }

    /// Whether the set's codecs name no shared item.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty() && self.tables.is_empty() && self.sites.is_empty()
    }

    /// The chains the module's one function answers the names of
    /// ([`SharedItem::chain_site`]), each its codec's document name and the id
    /// of its field, in the order of those names.
    pub(crate) fn sites(&self) -> impl Iterator<Item = (&str, &str)> {
        self.sites
            .iter()
            .map(|chain| (chain.codec.as_str(), chain.field.as_str()))
    }

    /// The entries of the tables of the set's chains, which the module prints
    /// as one type ([`crate::forge::chain_tables::SET_TABLES`]).
    pub(crate) fn tables(&self) -> &ChainTableSet {
        &self.tables
    }

    /// The items, in the order of their names.
    pub fn items(&self) -> &[SharedItem] {
        &self.items
    }

    /// Every `use` line an item may need, each once, in the order the items
    /// name them.
    pub(crate) fn uses(&self) -> Vec<NamedUse> {
        let mut uses: Vec<NamedUse> = Vec::new();
        for named_use in self.items.iter().flat_map(|item| &item.uses) {
            if !uses.contains(named_use) {
                uses.push(named_use.clone());
            }
        }
        uses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(name: &str, text: &str) -> SharedItem {
        SharedItem::function(name.to_string(), text.to_string())
    }

    /// The digest names an item by its text: equal texts are one name, any
    /// change another, in lower case.
    #[test]
    fn an_item_is_named_by_the_digest_of_its_text() {
        let body = digest("let id = read(cursor);");
        assert_eq!(body.len(), 16);
        assert_eq!(body, digest("let id = read(cursor);"));
        assert_ne!(body, digest("let id = read(cursor) ;"));
        assert!(body
            .chars()
            .all(|c| c.is_ascii_digit() || c.is_ascii_lowercase()));
        assert_eq!(
            upper_digest("let id = read(cursor);"),
            body.to_ascii_uppercase()
        );
    }

    /// A function the module prints is named in snake case, its digest in
    /// lower case, whatever case it is handed in; a type in upper camel case,
    /// its digest in upper case.
    ///
    /// Turns red where `head_function_name` keeps a digest's upper case, which
    /// a crate that denies warnings refuses (`non_snake_case`).
    #[test]
    fn each_name_takes_the_digest_in_the_case_of_its_kind() {
        let function = head_function_name("AB1A50DE3449E6F9");
        assert_eq!(function, "write_shaped_ab1a50de3449e6f9");
        assert!(!function.chars().any(|c| c.is_ascii_uppercase()));
        let ty = view_type_name("ab1a50de3449e6f9");
        assert_eq!(ty, "ShapedViewAB1A50DE3449E6F9");
        assert!(!ty.contains('_'));
        assert_eq!(
            path_of(&ty),
            "super::shared_bodies::ShapedViewAB1A50DE3449E6F9"
        );
    }

    /// The items of one name are kept once, in the order of the names, and two
    /// of one name whose texts differ are refused.
    #[test]
    fn the_module_holds_each_item_once_and_refuses_two_texts_of_one_name() {
        let one = item("write_shaped_01", "fn a() {}");
        let two = item("write_shaped_02", "fn b() {}");
        let items = SharedItems::of([&two, &one, &two]).expect("one module");
        let names: Vec<&str> = items.items().iter().map(SharedItem::name).collect();
        assert_eq!(names, ["write_shaped_01", "write_shaped_02"]);
        let other = item("write_shaped_01", "fn c() {}");
        assert_eq!(
            SharedItems::of([&one, &other]),
            Err(SharedItemConflict::Texts {
                name: "write_shaped_01".to_string()
            })
        );
        assert!(SharedItems::of([]).expect("no item").is_empty());
    }

    /// docs/adr/0225, D7, sixteenth amendment: the names of the chains the
    /// codecs of a set hand up are the module's own, each once, no item and no
    /// table of it; a module of them alone is a module to print; and two chains
    /// whose sites are one number are refused by name.
    ///
    /// Turns red where `SharedItems::of` keeps a chain as an item, whose text
    /// is no Rust, where `SharedItems::is_empty` forgets them, or where a
    /// build that generates its set one document at a time is told nothing of
    /// two chains of one number.
    #[test]
    fn the_module_holds_the_names_of_the_sets_chains() {
        let [b, a] = [
            SharedItem::chain_site("codec_b", "exts"),
            SharedItem::chain_site("codec_a", "exts"),
        ];
        let body = item("write_shaped_01", "fn a() {}");
        let items = SharedItems::of([&b, &body, &a, &b]).expect("one module");
        assert_eq!(
            items.sites().collect::<Vec<_>>(),
            [("codec_a", "exts"), ("codec_b", "exts")]
        );
        assert_eq!(items.items(), [body]);
        assert!(items.tables().is_empty());
        assert!(!SharedItems::of([&a]).expect("one module").is_empty());
        // The names are text: a module that brings in a word of them does not
        // make the item one the module of shared bodies does not hold.
        assert_eq!(a.foreign_name("use super::other::codec_a;\n"), None);

        let refused = SharedItems::of([
            &SharedItem::chain_site("codec_site_first", "ext_569"),
            &SharedItem::chain_site("codec_site_second", "ext_28426"),
        ])
        .expect_err("the two chains are one number");
        assert_eq!(
            refused,
            SharedItemConflict::Sites(ChainSiteCollision {
                number: 0x2e23_8efd,
                chain: "codec_site_second.ext_28426".to_string(),
                first: "codec_site_first.ext_569".to_string(),
            })
        );
        assert!(matches!(
            ForgeError::from(refused),
            ForgeError::Manifest(ManifestError::ChainSiteCollision(_))
        ));
    }

    /// A codec's module, as a generated one is written: its runtime line, an
    /// import of a sibling's owned type, its own items.
    const MODULE_TEXT: &str =
        "use sce_forge_runtime::codec::{CodecError, SceCursor, SceReader, SceSink};\n\
         sce_forge_runtime::with_alloc! {\n    use sce_forge_runtime::__private::Vec;\n}\n\
         use super::wireexpr::Wireexpr;\n\
         use super::wireexpr::WireexprView;\n\
         #[allow(dead_code)]\n\
         pub struct DeclAView<'a> {\n    pub id: u16,\n}\n\
         pub(crate) const DECL_A_LIMIT: usize = 4;\n\
         pub type DeclAPropertiesLaw = u8;\n";

    /// The names a module holds bare are its own items and what its use lines
    /// bring in.
    #[test]
    fn a_module_holds_its_items_and_what_its_lines_bring_in() {
        let names = module_names(MODULE_TEXT);
        for name in [
            "CodecError",
            "SceSink",
            "Vec",
            "Wireexpr",
            "WireexprView",
            "DeclAView",
            "DECL_A_LIMIT",
            "DeclAPropertiesLaw",
        ] {
            assert!(names.iter().any(|n| n == name), "{name} in {names:?}");
        }
        assert!(
            !names.iter().any(|n| n == "id"),
            "a field is no item: {names:?}"
        );
    }

    /// An item that names only what it carries, paths and its own type compiles
    /// in the module of shared bodies; one that names an item of its codec's
    /// module, a name a line it does not carry brings in, or `Self` from a
    /// function, does not, and is named.
    ///
    /// Turns red where `foreign_name` reads no use line of the module, or
    /// lets a function name `Self`.
    #[test]
    fn an_item_that_names_its_codecs_module_is_named() {
        let carried = |mut item: SharedItem| {
            item.uses = vec![codec_runtime_use()];
            item
        };
        let fine = carried(item(
            "write_shaped_01",
            "pub(super) fn write_shaped_01<K: SceSink>(_s0: u16, w: &mut K) -> Result<(), K::Error> {\n    \
             super::wireexpr::WireexprWire::write(w)?;\n    Ok(())\n}\n",
        ));
        assert_eq!(fine.foreign_name(MODULE_TEXT), None);
        let own = carried(item(
            "write_shaped_02",
            "pub(super) fn write_shaped_02<K: SceSink>(_s0: DeclAPropertiesLaw, w: &mut K) {}\n",
        ));
        assert_eq!(
            own.foreign_name(MODULE_TEXT),
            Some("DeclAPropertiesLaw".to_string())
        );
        let brought = carried(item(
            "write_shaped_03",
            "pub(super) fn write_shaped_03<K: SceSink>(_s0: &Wireexpr, w: &mut K) {}\n",
        ));
        assert_eq!(
            brought.foreign_name(MODULE_TEXT),
            Some("Wireexpr".to_string())
        );
        let selfish = carried(item(
            "write_shaped_04",
            "pub(super) fn write_shaped_04<K: SceSink>(w: &mut K) { Self::size_of(w); }\n",
        ));
        assert_eq!(selfish.foreign_name(MODULE_TEXT), Some("Self".to_string()));
        let mut typed = SharedItem::with_impl(
            "ShapedView01".to_string(),
            "pub(super) struct ShapedView01 { pub(super) id: u16 }\n\
             impl ShapedView01 {\n    pub(super) fn read_with(cursor: &mut SceReader<'_>) -> Self {\n        \
             Self { id: 0 }\n    }\n}\n"
                .to_string(),
        );
        typed.uses = vec![codec_runtime_use()];
        assert_eq!(typed.foreign_name(MODULE_TEXT), None);
    }
}

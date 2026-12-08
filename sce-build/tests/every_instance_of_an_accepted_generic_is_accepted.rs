// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Every instance of an accepted generic is accepted, and is the document its
//! arguments make (docs/adr/0166, D9: C1, C4 and C5; step 4 of its order of
//! work).
//!
//! C1 is held over generics this test writes from a seed: each form of the
//! language SCE_FORGE.md section 4.12 writes, applied to a value of a type
//! parameter, declared at no class, at each class alone and at classes one
//! type holds together. The check once reads each generic once; where it
//! accepts, the generic is read again as the instance of arguments drawn at
//! random from the types that hold its classes. The forms are the
//! language's, not the check once's table of rules, so a rule the table
//! misses shows as an instance refused where its generic was accepted. A
//! refusal by a number or by a lane (D5's first two kinds) is the instance's
//! own and is counted apart; any other refusal breaks C1.
//!
//! C5 is held over the same instances: each is, node for node, the document
//! its arguments written into its generic's text make, read as an ordinary
//! document is. C4 is held over pairs of arguments of one generic record: two
//! imports name one unit, and an instance fits another, exactly where their
//! canonical arguments are equal, each direction its own property.
//!
//! The seed is [`SEED`] unless `SCE_GENERIC_SEED` names another, and each
//! failure names the seed it was found at.

mod common;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use common::generic_documents::tree_without_arguments;
use sce_build::forge::check_once::check_imports;
use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::import_source::{imported, label_of, type_scope, ImportFailure};
use sce_build::forge::instance::{
    identify, GenericDocument, InstanceIdentity, InstanceImport, NUMBER_CODES,
};
use sce_build::forge::model::{ForgeImport, ParsedForge};
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::forge::stdlib::identity;
use sce_build::forge::type_param::TypeClass;
use sce_build::forge::value_type::{
    fits, MisfitReason, TypeIdentity, TypeOf, TypeScope, ValueType,
};
use sce_build::DocumentLabel;

/// The seed a run draws from where `SCE_GENERIC_SEED` names none: fixed, so
/// every run of the gate draws the same generics.
const SEED: u64 = 0x0166_C1C4_C5D9_0004;

/// The environment variable that names another seed, in decimal.
const SEED_VARIABLE: &str = "SCE_GENERIC_SEED";

/// The class sets each form is declared at ([`class_sets`]).
const CLASS_SETS: usize = TypeClass::ALL.len() + 2;

/// The instances drawn of each accepted generic.
const DRAWS: usize = 3;

/// The pairs of arguments C4 is held over.
const PAIRS: usize = 150;

/// The times an argument is drawn again where the algorithm the draw passes
/// as an argument is refused on its own.
const REDRAWS: usize = 16;

fn seed() -> u64 {
    match std::env::var(SEED_VARIABLE) {
        Ok(text) => text
            .trim()
            .parse()
            .unwrap_or_else(|_| panic!("{SEED_VARIABLE}={text} is no decimal seed")),
        Err(_) => SEED,
    }
}

// ── Draws ──────────────────────────────────────────────────────────────────

/// SplitMix64: a whole run is the seed it starts from.
struct Draw(u64);

impl Draw {
    fn next_u64(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number below `n`, which is not 0.
    fn below(&mut self, n: usize) -> usize {
        (self.next_u64() % n as u64) as usize
    }

    /// Whether an event of chance `numerator / denominator` happens.
    fn chance(&mut self, numerator: u64, denominator: u64) -> bool {
        self.next_u64() % denominator < numerator
    }

    fn pick<'a, T>(&mut self, items: &'a [T]) -> &'a T {
        &items[self.below(items.len())]
    }
}

// ── The types arguments are drawn from ─────────────────────────────────────

/// A fixed-width number, with the literals an instance writes its reads
/// `_x.types.$W.bits`, `.min` and `.max` as (D5).
struct Number {
    spelling: &'static str,
    sort: NumberSort,
    bits: u32,
    min: &'static str,
    max: &'static str,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NumberSort {
    Unsigned,
    Signed,
    Float,
}

impl Number {
    /// The literal `_x.types.$W.<read>` is written as at this number, or
    /// `None` where it has no value of the read and the read is left as
    /// written.
    fn literal(&self, read: &str) -> Option<String> {
        match read {
            "bits" => Some(self.bits.to_string()),
            "min" if self.sort == NumberSort::Signed => Some(format!("({})", self.min)),
            "min" if self.sort == NumberSort::Unsigned => Some(self.min.to_string()),
            "max" if self.sort != NumberSort::Float => Some(self.max.to_string()),
            _ => None,
        }
    }
}

const fn number(
    spelling: &'static str,
    sort: NumberSort,
    bits: u32,
    min: &'static str,
    max: &'static str,
) -> Number {
    Number {
        spelling,
        sort,
        bits,
        min,
        max,
    }
}

const NUMBERS: &[Number] = &[
    number("uint8", NumberSort::Unsigned, 8, "0", "255"),
    number("uint16", NumberSort::Unsigned, 16, "0", "65535"),
    number("uint32", NumberSort::Unsigned, 32, "0", "4294967295"),
    number(
        "uint64",
        NumberSort::Unsigned,
        64,
        "0",
        "18446744073709551615",
    ),
    number("int8", NumberSort::Signed, 8, "-128", "127"),
    number("int16", NumberSort::Signed, 16, "-32768", "32767"),
    number("int32", NumberSort::Signed, 32, "-2147483648", "2147483647"),
    number(
        "int64",
        NumberSort::Signed,
        64,
        "-9223372036854775808",
        "9223372036854775807",
    ),
    number("float32", NumberSort::Float, 32, "", ""),
    number("float64", NumberSort::Float, 64, "", ""),
];

/// The index of `uint8` and of `uint16` in [`NUMBERS`].
const UINT8: usize = 0;
const UINT16: usize = 1;

/// A document an argument names: four records, an enum and a union.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Doc {
    /// A flat record of two numbers.
    Point,
    /// A flat record of the same fields as `Point`, in another document: another
    /// type (SCE_FORGE.md section 4.12: a record type is its document).
    Twin,
    /// A flat record of a text and a number.
    Label,
    /// A record that holds a list, which is no key.
    Holder,
    /// An enum.
    Kind,
    /// A union over `Kind` whose case `full` is `Point`.
    Choice,
}

impl Doc {
    const ALL: [Doc; 6] = [
        Doc::Point,
        Doc::Twin,
        Doc::Label,
        Doc::Holder,
        Doc::Kind,
        Doc::Choice,
    ];

    fn file(self) -> &'static str {
        match self {
            Doc::Point => "point.scxml",
            Doc::Twin => "twin.scxml",
            Doc::Label => "label.scxml",
            Doc::Holder => "holder.scxml",
            Doc::Kind => "kind.scxml",
            Doc::Choice => "choice.scxml",
        }
    }

    /// The kind an import of it names.
    fn kind(self) -> &'static str {
        match self {
            Doc::Point | Doc::Twin | Doc::Label | Doc::Holder => "event-schema",
            Doc::Kind => "enum",
            Doc::Choice => "union",
        }
    }

    /// The prefix of the type it is: `record:`, `enum:` or `union:`.
    fn prefix(self) -> &'static str {
        match self {
            Doc::Point | Doc::Twin | Doc::Label | Doc::Holder => "record",
            Doc::Kind => "enum",
            Doc::Choice => "union",
        }
    }

    /// The aliases an importer names it by, one drawn per importer.
    fn aliases(self) -> &'static [&'static str] {
        match self {
            Doc::Point => &["P", "Pt"],
            Doc::Twin => &["W", "Tw"],
            Doc::Label => &["L", "Lb"],
            Doc::Holder => &["H", "Hd"],
            Doc::Kind => &["K", "Kd"],
            Doc::Choice => &["C", "Ch"],
        }
    }

    /// A record's fields in its schema's order; none for an enum or a union.
    fn fields(self) -> &'static [&'static str] {
        match self {
            Doc::Point | Doc::Twin => &["x", "y"],
            Doc::Label => &["title", "count"],
            Doc::Holder => &["items"],
            Doc::Kind | Doc::Choice => &[],
        }
    }

    fn text(self) -> String {
        let record = |name: &str, fields: &str| {
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="probe.{name}">
  <datamodel>
{fields}
  </datamodel>
</scxml>
"#
            )
        };
        match self {
            Doc::Point => record(
                "point",
                r#"    <data id="x" sce:type="uint32" sce:direction="in"/>
    <data id="y" sce:type="uint8" sce:direction="in"/>"#,
            ),
            Doc::Twin => record(
                "twin",
                r#"    <data id="x" sce:type="uint32" sce:direction="in"/>
    <data id="y" sce:type="uint8" sce:direction="in"/>"#,
            ),
            Doc::Label => record(
                "label",
                r#"    <data id="title" sce:type="string[8]" sce:direction="in"/>
    <data id="count" sce:type="uint16" sce:direction="in"/>"#,
            ),
            Doc::Holder => record(
                "holder",
                r#"    <data id="items" sce:type="list&lt;uint8&gt;[4]" sce:direction="in"/>"#,
            ),
            Doc::Kind => r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="enum" name="kind" sce:underlying-type="uint8">
  <datamodel>
    <data id="variants">
      <sce:variant name="empty" value="0"/>
      <sce:variant name="full" value="1"/>
    </data>
  </datamodel>
</scxml>
"#
            .to_string(),
            Doc::Choice => r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="union" name="choice">
  <sce:import kind="enum" src="kind.scxml" as="Kind"/>
  <sce:import kind="event-schema" src="point.scxml" as="Point"/>
  <datamodel>
    <data id="kind" sce:type="enum:Kind">
      <sce:case variant="empty"/>
      <sce:case variant="full" record="Point"/>
    </data>
  </datamodel>
</scxml>
"#
            .to_string(),
        }
    }
}

/// A generic record of one field of its type parameter `E` of `wire`, which a
/// form imports at its own parameter.
const CELL: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="cell" sce:event-name="probe.cell">
  <sce:type-param name="E" of="wire"/>
  <datamodel>
    <data id="value" sce:type="$E" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// Into `dir`: every document an argument or a form names.
fn write_documents(dir: &Path) {
    for doc in Doc::ALL {
        write(&dir.join(doc.file()), &doc.text());
    }
    write(&dir.join("cell.scxml"), CELL);
}

fn write(path: &Path, text: &str) {
    std::fs::write(path, text).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
}

/// A type an argument is, in the test's own terms, so whether it holds a
/// class is read from D2's table and not from the build.
#[derive(Clone, Debug, PartialEq, Eq)]
enum Ty {
    Number(usize),
    Bool,
    Text(u32),
    Bytes(u32),
    Named(Doc),
    Optional(Box<Ty>),
    List(Box<Ty>, u32),
    Map(Box<Ty>, Box<Ty>, u32),
    Set(Box<Ty>, u32),
}

impl Ty {
    /// A fixed-width number, `bool` or an enum.
    fn scalar(&self) -> bool {
        matches!(self, Ty::Number(_) | Ty::Bool | Ty::Named(Doc::Kind))
    }

    fn sort(&self) -> Option<NumberSort> {
        match self {
            Ty::Number(index) => Some(NUMBERS[*index].sort),
            _ => None,
        }
    }

    fn holds_a_map(&self) -> bool {
        match self {
            Ty::Map(..) | Ty::Set(..) => true,
            Ty::Optional(elem) | Ty::List(elem, _) => elem.holds_a_map(),
            _ => false,
        }
    }

    /// Whether the type holds `class` (docs/adr/0166, D2).
    fn holds(&self, class: TypeClass) -> bool {
        let integer = matches!(self.sort(), Some(NumberSort::Unsigned | NumberSort::Signed));
        match class {
            TypeClass::Present => !matches!(self, Ty::Optional(_)),
            TypeClass::Wire | TypeClass::Cbor => !self.holds_a_map(),
            TypeClass::Key => match self {
                Ty::Number(_) => integer,
                Ty::Bool | Ty::Text(_) => true,
                Ty::Named(doc) => matches!(doc, Doc::Point | Doc::Twin | Doc::Label | Doc::Kind),
                _ => false,
            },
            TypeClass::Entry => self.scalar() || matches!(self, Ty::Text(_)),
            TypeClass::Scalar => self.scalar(),
            TypeClass::Fixed => self.scalar() || matches!(self, Ty::Named(_)),
            TypeClass::Record | TypeClass::Product => matches!(
                self,
                Ty::Named(Doc::Point | Doc::Twin | Doc::Label | Doc::Holder)
            ),
            TypeClass::Integer => integer,
            TypeClass::Unsigned => self.sort() == Some(NumberSort::Unsigned),
            TypeClass::Signed => self.sort() == Some(NumberSort::Signed),
            TypeClass::Float => self.sort() == Some(NumberSort::Float),
        }
    }

    fn holds_every(&self, classes: &[TypeClass]) -> bool {
        classes.iter().all(|class| self.holds(*class))
    }

    /// The documents the type names, into `named`.
    fn named(&self, named: &mut BTreeSet<Doc>) {
        match self {
            Ty::Named(doc) => {
                named.insert(*doc);
            }
            Ty::Optional(elem) | Ty::List(elem, _) | Ty::Set(elem, _) => elem.named(named),
            Ty::Map(key, value, _) => {
                key.named(named);
                value.named(named);
            }
            Ty::Number(_) | Ty::Bool | Ty::Text(_) | Ty::Bytes(_) => {}
        }
    }

    /// The fields a comparison of two values of the type is written by
    /// (D2): a record's, in its schema's order; none for any other type.
    fn fields(&self) -> &'static [&'static str] {
        match self {
            Ty::Named(doc) => doc.fields(),
            _ => &[],
        }
    }
}

/// The category a type of the universe is drawn by: a composite is drawn
/// twice as often as a base type, so each depth is met.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Category {
    Base,
    Optional,
    List,
    Map,
    Set,
}

impl Category {
    const ALL: [Category; 5] = [
        Category::Base,
        Category::Optional,
        Category::List,
        Category::Map,
        Category::Set,
    ];

    fn weight(self) -> usize {
        match self {
            Category::Base => 1,
            _ => 2,
        }
    }
}

/// Every type an argument of C1 is drawn from: each base type, an optional
/// of each, a list of each at two bounds, and maps and sets of four keys.
fn universe() -> Vec<(Category, Ty)> {
    let mut base: Vec<Ty> = (0..NUMBERS.len()).map(Ty::Number).collect();
    base.extend([Ty::Bool, Ty::Text(8), Ty::Bytes(8)]);
    base.extend(Doc::ALL.into_iter().map(Ty::Named));
    let keys = [
        Ty::Number(UINT8),
        Ty::Text(8),
        Ty::Named(Doc::Kind),
        Ty::Named(Doc::Point),
    ];
    let mut universe: Vec<(Category, Ty)> =
        base.iter().map(|ty| (Category::Base, ty.clone())).collect();
    for ty in &base {
        universe.push((Category::Optional, Ty::Optional(Box::new(ty.clone()))));
        for bound in [4, 8] {
            universe.push((Category::List, Ty::List(Box::new(ty.clone()), bound)));
        }
    }
    for key in &keys {
        for value in [Ty::Number(UINT16), Ty::Bool] {
            universe.push((
                Category::Map,
                Ty::Map(Box::new(key.clone()), Box::new(value), 4),
            ));
        }
        universe.push((Category::Set, Ty::Set(Box::new(key.clone()), 4)));
    }
    universe
}

/// A type of `universe` that holds every class of `classes`, its category drawn
/// by weight among those that hold one, or `None` where no type does.
fn draw_type(draw: &mut Draw, universe: &[(Category, Ty)], classes: &[TypeClass]) -> Option<Ty> {
    let held: Vec<&(Category, Ty)> = universe
        .iter()
        .filter(|(_, ty)| ty.holds_every(classes))
        .collect();
    let weighed: Vec<Category> = Category::ALL
        .into_iter()
        .filter(|category| held.iter().any(|(of, _)| of == category))
        .flat_map(|category| std::iter::repeat_n(category, category.weight()))
        .collect();
    if weighed.is_empty() {
        return None;
    }
    let category = *draw.pick(&weighed);
    let of: Vec<&Ty> = held
        .iter()
        .filter(|(of, _)| *of == category)
        .map(|(_, ty)| ty)
        .collect();
    Some(Ty::clone(*draw.pick(&of)))
}

/// The classes each form is declared at: none, each class alone, and two or
/// three classes one type of `universe` holds together.
fn class_sets(draw: &mut Draw, universe: &[(Category, Ty)]) -> Vec<Vec<TypeClass>> {
    let mut sets = vec![Vec::new()];
    sets.extend(TypeClass::ALL.into_iter().map(|class| vec![class]));
    let (_, witness) = draw.pick(universe);
    let mut held: Vec<TypeClass> = TypeClass::ALL
        .into_iter()
        .filter(|class| witness.holds(*class))
        .collect();
    let size = (2 + draw.below(2)).min(held.len());
    let mut together = Vec::new();
    for _ in 0..size {
        together.push(held.remove(draw.below(held.len())));
    }
    sets.push(together);
    sets
}

/// How an importer writes its arguments: the alias it imports each document
/// by, and whether it writes a bound as a named limit or as its number. Two
/// spellings of one type are one canonical argument (D3).
#[derive(Clone)]
struct Spelling {
    aliases: BTreeMap<Doc, String>,
    named: bool,
}

impl Spelling {
    fn drawn(draw: &mut Draw) -> Self {
        let aliases = Doc::ALL
            .into_iter()
            .map(|doc| (doc, draw.pick(doc.aliases()).to_string()))
            .collect();
        Self {
            aliases,
            named: draw.chance(1, 2),
        }
    }

    /// The spelling an instance writes: each document by the alias it adds.
    fn of_instance(aliases: BTreeMap<Doc, String>) -> Self {
        Self {
            aliases,
            named: false,
        }
    }

    fn bound(&self, bound: u32) -> String {
        if self.named {
            format!("size_{bound}={bound}")
        } else {
            bound.to_string()
        }
    }

    fn alias(&self, doc: Doc) -> &str {
        &self.aliases[&doc]
    }

    /// `ty` as the type grammar spells it, unescaped.
    fn ty(&self, ty: &Ty) -> String {
        match ty {
            Ty::Number(index) => NUMBERS[*index].spelling.to_string(),
            Ty::Bool => "bool".to_string(),
            Ty::Text(bound) => format!("string[{}]", self.bound(*bound)),
            Ty::Bytes(bound) => format!("bytes[{}]", self.bound(*bound)),
            Ty::Named(doc) => format!("{}:{}", doc.prefix(), self.alias(*doc)),
            Ty::Optional(elem) => format!("optional<{}>", self.ty(elem)),
            Ty::List(elem, bound) => format!("list<{}>[{}]", self.ty(elem), self.bound(*bound)),
            Ty::Map(key, value, bound) => format!(
                "map<{}, {}>[{}]",
                self.ty(key),
                self.ty(value),
                self.bound(*bound)
            ),
            Ty::Set(key, bound) => format!("set<{}>[{}]", self.ty(key), self.bound(*bound)),
        }
    }

    /// `ty` as an algorithm's parameter of it is written: a view of its
    /// argument, which writes no outermost bound, through an optional (D3).
    fn view(&self, ty: &Ty) -> String {
        match ty {
            Ty::Text(_) => "string".to_string(),
            Ty::Bytes(_) => "bytes".to_string(),
            Ty::Optional(elem) => format!("optional<{}>", self.view(elem)),
            Ty::List(elem, _) => format!("list<{}>", self.ty(elem)),
            Ty::Map(key, value, _) => format!("map<{}, {}>", self.ty(key), self.ty(value)),
            Ty::Set(key, _) => format!("set<{}>", self.ty(key)),
            other => self.ty(other),
        }
    }

    /// The imports of the documents in `docs`, each by its alias.
    fn imports(&self, docs: &BTreeSet<Doc>) -> String {
        docs.iter()
            .map(|doc| {
                format!(
                    "  <sce:import kind=\"{}\" src=\"{}\" as=\"{}\"/>\n",
                    doc.kind(),
                    doc.file(),
                    self.alias(*doc)
                )
            })
            .collect()
    }
}

/// `text` written into an attribute.
fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `text` with each `word` that does not begin a longer name written as
/// `by`.
fn replace_word(text: &str, word: &str, by: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(found) = rest.find(word) {
        let after = &rest[found + word.len()..];
        let longer = after
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
        out.push_str(&rest[..found]);
        out.push_str(if longer { word } else { by });
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `text` with the value of each attribute that writes a type (`type` and
/// `sce:type`) written by `write`, and every other part as it is.
fn written_in_types(text: &str, write: &dyn Fn(&str) -> String) -> String {
    let value_after = |rest: &str| {
        [" type=\"", " sce:type=\""]
            .iter()
            .filter_map(|attribute| rest.find(attribute).map(|at| at + attribute.len()))
            .min()
    };
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(start) = value_after(rest) {
        let end = start
            + rest[start..]
                .find('"')
                .expect("an attribute's value is closed");
        out.push_str(&rest[..start]);
        out.push_str(&write(&rest[start..end]));
        rest = &rest[end..];
    }
    out.push_str(rest);
    out
}

// ── The forms ──────────────────────────────────────────────────────────────

/// The kind of document a form is written in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Sort {
    Algorithm,
    Schema,
    Union,
    Codec,
}

impl Sort {
    fn kind(self) -> &'static str {
        match self {
            Sort::Algorithm => "algorithm",
            Sort::Schema => "event-schema",
            Sort::Union => "union",
            Sort::Codec => "codec",
        }
    }

    /// The alias an importer imports a generic of the sort by.
    fn alias(self) -> &'static str {
        match self {
            Sort::Algorithm | Sort::Codec => "g",
            Sort::Schema | Sort::Union => "G",
        }
    }
}

/// A comparison of a value of `$T` a form writes, as it is written:
/// `left === right`, or `left !== right` where it is negated.
#[derive(Clone, Copy)]
struct Compared {
    left: &'static str,
    right: &'static str,
    negated: bool,
}

/// One form of the language applied to a value of the type parameter `T`:
/// the document it is written in and what it writes there.
#[derive(Clone, Copy)]
struct Form {
    what: &'static str,
    sort: Sort,
    /// The form's own imports, written after the declarations.
    imports: &'static str,
    /// An algorithm's signature; a schema's or a union's datamodel; a
    /// codec's entry type.
    first: &'static str,
    /// An algorithm's body.
    body: &'static str,
    /// The least of the bound parameter `N` it declares.
    bound: Option<u32>,
    /// Whether it declares a second type parameter `U`, of `T`'s classes.
    second: bool,
    /// Whether it declares the algorithm parameter `f` of one `$T`.
    calls: bool,
    comparisons: &'static [Compared],
}

impl Form {
    const fn of(what: &'static str, sort: Sort, first: &'static str) -> Self {
        Self {
            what,
            sort,
            imports: "",
            first,
            body: "",
            bound: None,
            second: false,
            calls: false,
            comparisons: &[],
        }
    }

    const fn algorithm(what: &'static str, signature: &'static str, body: &'static str) -> Self {
        Self {
            body,
            ..Self::of(what, Sort::Algorithm, signature)
        }
    }

    const fn schema(what: &'static str, fields: &'static str) -> Self {
        Self::of(what, Sort::Schema, fields)
    }

    const fn codec(what: &'static str, entry: &'static str) -> Self {
        Self::of(what, Sort::Codec, entry)
    }

    const fn importing(self, imports: &'static str) -> Self {
        Self { imports, ..self }
    }

    const fn bounded(self, min: u32) -> Self {
        Self {
            bound: Some(min),
            ..self
        }
    }

    const fn with_second(self) -> Self {
        Self {
            second: true,
            ..self
        }
    }

    const fn calling(self) -> Self {
        Self {
            calls: true,
            ..self
        }
    }

    const fn comparing(self, comparisons: &'static [Compared]) -> Self {
        Self {
            comparisons,
            ..self
        }
    }

    /// What the form writes after its declarations and its imports.
    fn content(&self) -> String {
        match self.sort {
            Sort::Algorithm => format!(
                "  <sce:signature>\n{}\n  </sce:signature>\n  <sce:body>\n{}\n  </sce:body>\n",
                self.first, self.body
            ),
            Sort::Schema | Sort::Union => format!("  <datamodel>\n{}\n  </datamodel>\n", self.first),
            Sort::Codec => format!(
                "  <datamodel>\n    <data id=\"raw\" sce:type=\"bytes\" sce:direction=\"in\"/>\n    \
                 <data id=\"value\" sce:type=\"{}\" sce:key=\"0\" sce:direction=\"out\"/>\n  \
                 </datamodel>\n",
                self.first
            ),
        }
    }
}

const PUT_OUTCOME: &str = "  <sce:import kind=\"enum\" src=\"sce:std/collection/put_outcome.scxml\" as=\"PutOutcome\"/>\n";

const PUT_AND_REMOVE_OUTCOMES: &str = "  <sce:import kind=\"enum\" src=\"sce:std/collection/put_outcome.scxml\" as=\"PutOutcome\"/>\n  <sce:import kind=\"enum\" src=\"sce:std/collection/remove_outcome.scxml\" as=\"RemoveOutcome\"/>\n";

/// Every statement and expression form of SCE_FORGE.md section 4.12 applied
/// to a value of `$T`, and every place a schema, a union and a CBOR codec
/// writes a type: the forms of the language, not the check once's table of
/// rules.
const FORMS: &[Form] = &[
    Form::algorithm(
        "a value returned whole",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:return expr="a"/>"#,
    ),
    Form::algorithm(
        "a value returned by a body that may fail",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="$T" may-fail="true"/>"#,
        r#"    <sce:return expr="a"/>"#,
    ),
    Form::algorithm(
        "`===`",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a === b"/>"#,
    )
    .comparing(&[Compared {
        left: "a",
        right: "b",
        negated: false,
    }]),
    Form::algorithm(
        "`!==`",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a !== b"/>"#,
    )
    .comparing(&[Compared {
        left: "a",
        right: "b",
        negated: true,
    }]),
    Form::algorithm(
        "an order",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a &lt; b"/>"#,
    ),
    Form::algorithm(
        "a sum",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="$T" may-fail="true"/>"#,
        r#"    <sce:return expr="a + b"/>"#,
    ),
    Form::algorithm(
        "a bitwise and",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:return expr="a &amp; b"/>"#,
    ),
    Form::algorithm(
        "a negation",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="$T" may-fail="true"/>"#,
        r#"    <sce:return expr="-a"/>"#,
    ),
    Form::algorithm(
        "a logical not",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="!a"/>"#,
    ),
    Form::algorithm(
        "a condition",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:if cond="a">
      <sce:return expr="true"/>
    </sce:if>
    <sce:return expr="false"/>"#,
    ),
    Form::algorithm(
        "a branch of a conditional",
        r#"    <sce:param name="c" type="bool"/>
    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:return expr="c ? a : b"/>"#,
    ),
    Form::algorithm(
        "a default of an optional",
        r#"    <sce:param name="o" type="optional&lt;$T&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:return expr="o ?? a"/>"#,
    ),
    Form::algorithm(
        "a test of absence",
        r#"    <sce:param name="o" type="optional&lt;$T&gt;"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="o !== null"/>"#,
    ),
    Form::algorithm(
        "a read of a field",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a.x === 0"/>"#,
    ),
    Form::algorithm(
        "an element at an index",
        r#"    <sce:param name="xs" type="list&lt;$T&gt;"/>
    <sce:param name="i" type="uint32"/>
    <sce:return type="$T" may-fail="true"/>"#,
        r#"    <sce:return expr="xs[i]"/>"#,
    ),
    Form::algorithm(
        "the length of a list",
        r#"    <sce:param name="xs" type="list&lt;$T&gt;"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="len(xs) &gt; 0"/>"#,
    ),
    Form::algorithm(
        "the length of a value",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="len(a) &gt; 0"/>"#,
    ),
    Form::algorithm(
        "a local initialised whole",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:var name="y" type="$T" init="a"/>
    <sce:return expr="y"/>"#,
    ),
    Form::algorithm(
        "an assignment",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:var name="y" type="$T" init="a"/>
    <sce:assign target="y" expr="b"/>
    <sce:return expr="y"/>"#,
    ),
    Form::algorithm(
        "an append",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="list&lt;$T&gt;[$N]" may-fail="true"/>"#,
        r#"    <sce:var name="out" type="list&lt;$T&gt;[$N]"/>
    <sce:append target="out" expr="a"/>
    <sce:return expr="out"/>"#,
    )
    .bounded(1),
    Form::algorithm(
        "a walk of a list",
        r#"    <sce:param name="xs" type="list&lt;$T&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="found" type="bool" init="false"/>
    <sce:foreach item="e" in="xs">
      <sce:if cond="e === a">
        <sce:assign target="found" expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="found"/>"#,
    )
    .comparing(&[Compared {
        left: "e",
        right: "a",
        negated: false,
    }]),
    Form::algorithm(
        "a bounded loop",
        r#"    <sce:param name="xs" type="list&lt;$T&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="bool" may-fail="true"/>"#,
        r#"    <sce:var name="found" type="bool" init="false"/>
    <sce:var name="i" type="uint32" init="0"/>
    <sce:while cond="i &lt; len(xs)" max-iter="8">
      <sce:if cond="xs[i] === a">
        <sce:assign target="found" expr="true"/>
      </sce:if>
      <sce:assign target="i" expr="i + 1"/>
    </sce:while>
    <sce:return expr="found"/>"#,
    )
    .comparing(&[Compared {
        left: "xs[i]",
        right: "a",
        negated: false,
    }]),
    Form::algorithm(
        "a map's key tested",
        r#"    <sce:param name="m" type="map&lt;$T, uint8&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="has(m, a)"/>"#,
    ),
    Form::algorithm(
        "a map read at a key",
        r#"    <sce:param name="m" type="map&lt;$T, uint8&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="uint8" may-fail="true"/>"#,
        r#"    <sce:return expr="m[a]"/>"#,
    ),
    Form::algorithm(
        "a map's value",
        r#"    <sce:param name="m" type="map&lt;uint8, $T&gt;"/>
    <sce:return type="$T" may-fail="true"/>"#,
        r#"    <sce:return expr="m[0]"/>"#,
    ),
    Form::algorithm(
        "a walk of a map's keys",
        r#"    <sce:param name="m" type="map&lt;$T, uint8&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="found" type="bool" init="false"/>
    <sce:foreach in="m" item="v" key="k">
      <sce:if cond="k === a">
        <sce:assign target="found" expr="true"/>
      </sce:if>
    </sce:foreach>
    <sce:return expr="found"/>"#,
    )
    .comparing(&[Compared {
        left: "k",
        right: "a",
        negated: false,
    }]),
    Form::algorithm(
        "a put",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="seen" type="map&lt;$T, uint8&gt;[$N]"/>
    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
    <sce:put target="seen" key="a" expr="1" outcome="stored"/>
    <sce:return expr="true"/>"#,
    )
    .importing(PUT_OUTCOME)
    .bounded(1),
    Form::algorithm(
        "a remove",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="seen" type="map&lt;$T, uint8&gt;[$N]"/>
    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
    <sce:put target="seen" key="a" expr="1" outcome="stored"/>
    <sce:var name="gone" type="enum:RemoveOutcome" init="RemoveOutcome.absent"/>
    <sce:remove target="seen" key="a" outcome="gone"/>
    <sce:return expr="true"/>"#,
    )
    .importing(PUT_AND_REMOVE_OUTCOMES)
    .bounded(1),
    Form::algorithm(
        "a clear",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="seen" type="map&lt;$T, uint8&gt;[$N]"/>
    <sce:var name="stored" type="enum:PutOutcome" init="PutOutcome.inserted"/>
    <sce:put target="seen" key="a" expr="1" outcome="stored"/>
    <sce:clear target="seen"/>
    <sce:return expr="true"/>"#,
    )
    .importing(PUT_OUTCOME)
    .bounded(1),
    Form::algorithm(
        "a set's key tested",
        r#"    <sce:param name="s" type="set&lt;$T&gt;"/>
    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="has(s, a)"/>"#,
    ),
    Form::algorithm(
        "a call of an algorithm parameter",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="f(a)"/>"#,
    )
    .calling(),
    Form::algorithm(
        "a call statement",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:call target="f" args="a"/>
    <sce:return expr="true"/>"#,
    )
    .calling(),
    Form::algorithm(
        "a requirement",
        r#"    <sce:param name="a" type="$T"/>
    <sce:param name="b" type="$T"/>
    <sce:return type="bool" may-fail="true"/>"#,
        r#"    <sce:require cond="a === b"/>
    <sce:return expr="true"/>"#,
    )
    .comparing(&[Compared {
        left: "a",
        right: "b",
        negated: false,
    }]),
    Form::algorithm(
        "a number's width",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="uint32"/>"#,
        r#"    <sce:return expr="_x.types.$T.bits"/>"#,
    ),
    Form::algorithm(
        "a number's greatest value",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a === _x.types.$T.max"/>"#,
    )
    .comparing(&[Compared {
        left: "a",
        right: "_x.types.$T.max",
        negated: false,
    }]),
    Form::algorithm(
        "a number's least value",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a === _x.types.$T.min"/>"#,
    )
    .comparing(&[Compared {
        left: "a",
        right: "_x.types.$T.min",
        negated: false,
    }]),
    Form::algorithm(
        "a literal compared",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="a === 0"/>"#,
    )
    .comparing(&[Compared {
        left: "a",
        right: "0",
        negated: false,
    }]),
    Form::algorithm(
        "a literal held",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="$T"/>"#,
        r#"    <sce:var name="y" type="$T" init="1"/>
    <sce:return expr="y"/>"#,
    ),
    Form::algorithm(
        "a limit read",
        r#"    <sce:param name="xs" type="list&lt;$T&gt;"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:return expr="len(xs) &lt;= _x.limits.$N"/>"#,
    )
    .bounded(1),
    Form::algorithm(
        "a record of a generic schema",
        r#"    <sce:param name="a" type="$T"/>
    <sce:return type="bool"/>"#,
        r#"    <sce:var name="r" type="record:Cell">
      <sce:set name="value" expr="a"/>
    </sce:var>
    <sce:return expr="r.value === a"/>"#,
    )
    .importing(
        "  <sce:import kind=\"event-schema\" src=\"cell.scxml\" as=\"Cell\">\n    <sce:type-arg name=\"E\" type=\"$T\"/>\n  </sce:import>\n",
    )
    .comparing(&[Compared {
        left: "r.value",
        right: "a",
        negated: false,
    }]),
    Form::schema(
        "a field",
        r#"    <data id="value" sce:type="$T" sce:direction="in"/>"#,
    ),
    Form::schema(
        "an optional field",
        r#"    <data id="value" sce:type="optional&lt;$T&gt;" sce:direction="in"/>"#,
    ),
    Form::schema(
        "a list field",
        r#"    <data id="value" sce:type="list&lt;$T&gt;[4]" sce:direction="in"/>"#,
    ),
    Form::schema(
        "a list field of a bound parameter",
        r#"    <data id="value" sce:type="list&lt;$T&gt;[$N]" sce:direction="in"/>"#,
    )
    .bounded(1),
    Form::schema(
        "a list field of a least count and a bound parameter",
        r#"    <data id="value" sce:type="list&lt;$T&gt;[2..$N]" sce:direction="in"/>"#,
    )
    .bounded(2),
    Form::schema(
        "two fields of two parameters",
        r#"    <data id="value" sce:type="$T" sce:direction="in"/>
    <data id="other" sce:type="$U" sce:direction="in"/>"#,
    )
    .with_second(),
    Form::of(
        "a union's case",
        Sort::Union,
        r#"    <data id="kind" sce:type="enum:Kind">
      <sce:case variant="empty"/>
      <sce:case variant="full" record="$T"/>
    </data>"#,
    )
    .importing("  <sce:import kind=\"enum\" src=\"kind.scxml\" as=\"Kind\"/>\n"),
    Form::codec("a CBOR entry", "$T"),
    Form::codec("an optional CBOR entry", "optional&lt;$T&gt;"),
    Form::codec("a list CBOR entry", "list&lt;$T&gt;[4]"),
];

/// The declaration of the algorithm parameter `f` a form that calls declares.
const ALGORITHM_PARAMETER: &str = r#"  <sce:algorithm-param name="f">
    <sce:signature>
      <sce:param name="x" type="$T"/>
      <sce:return type="bool"/>
    </sce:signature>
  </sce:algorithm-param>
"#;

// ── A generic and its instances ────────────────────────────────────────────

/// A form written as a generic at classes.
struct Generic {
    number: usize,
    form: Form,
    classes: Vec<TypeClass>,
    head: String,
    declarations: String,
    path: PathBuf,
}

impl Generic {
    fn new(
        dir: &Path,
        number: usize,
        form: Form,
        classes: Vec<TypeClass>,
        draw: &mut Draw,
    ) -> Self {
        let name = format!("g{number}");
        let root = match form.sort {
            Sort::Schema => format!(r#" sce:event-name="probe.{name}""#),
            Sort::Codec => format!(
                r#" sce:encoding="cbor" sce:codec-format="2"{}"#,
                if draw.chance(3, 4) {
                    r#" sce:encode-may-fail="true""#
                } else {
                    ""
                }
            ),
            Sort::Algorithm | Sort::Union => String::new(),
        };
        let head = format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="{}" name="{name}"{root}>
"#,
            form.sort.kind()
        );
        let of = if classes.is_empty() {
            String::new()
        } else {
            let spelled: Vec<&str> = classes.iter().map(|class| class.as_attr()).collect();
            format!(r#" of="{}""#, spelled.join(" "))
        };
        let mut declarations = format!("  <sce:type-param name=\"T\"{of}/>\n");
        if form.second {
            declarations.push_str(&format!("  <sce:type-param name=\"U\"{of}/>\n"));
        }
        match form.bound {
            Some(1) => declarations.push_str("  <sce:bound-param name=\"N\"/>\n"),
            Some(min) => {
                declarations.push_str(&format!("  <sce:bound-param name=\"N\" min=\"{min}\"/>\n"))
            }
            None => {}
        }
        if form.calls {
            declarations.push_str(ALGORITHM_PARAMETER);
        }
        Self {
            path: dir.join(format!("{name}.scxml")),
            number,
            form,
            classes,
            head,
            declarations,
        }
    }

    fn text(&self) -> String {
        format!(
            "{}{}{}{}</scxml>\n",
            self.head,
            self.declarations,
            self.form.imports,
            self.form.content()
        )
    }

    fn classes(&self) -> String {
        if self.classes.is_empty() {
            return "no class".to_string();
        }
        let spelled: Vec<&str> = self.classes.iter().map(|class| class.as_attr()).collect();
        spelled.join(" ")
    }

    /// The generic as the check once reads it: accepted, or refused.
    fn read(&self, dir: &Path) -> Result<ParsedForge, Located<ForgeError>> {
        let text = self.text();
        write(&self.path, &text);
        let label = label_of(&self.path);
        let parsed = parse_forge_with_imports(&text, label)?
            .unwrap_or_else(|| panic!("{} is a forge document", self.path.display()));
        check_imports(&parsed, dir, label.diagnostic_label)?;
        Ok(parsed)
    }

    /// The document the arguments `drawn` written into the generic's text make
    /// (docs/adr/0166, C5): the declarations taken out, each document an
    /// argument names imported, and each parameter written as its argument,
    /// as `at` spells it. Plain substitution of the text, but for what D2 and
    /// D3 define an instance to write: a key's comparison at a record field
    /// by field, and an algorithm's parameter of `$T` as a view.
    fn oracle(&self, drawn: &Drawn, at: &Spelling, added: &str) -> String {
        let rows = "\n".repeat(self.declarations.matches('\n').count());
        let mut text = format!("{}{}", self.form.imports, self.form.content());
        let fields = drawn.t.fields();
        if !fields.is_empty() {
            for compared in self.form.comparisons {
                let (operator, join) = if compared.negated {
                    ("!==", " || ")
                } else {
                    ("===", " &amp;&amp; ")
                };
                let written = format!("{} {operator} {}", compared.left, compared.right);
                let each: Vec<String> = fields
                    .iter()
                    .map(|field| {
                        format!(
                            "{}.{field} {operator} {}.{field}",
                            compared.left, compared.right
                        )
                    })
                    .collect();
                text = text.replace(&written, &format!("({})", each.join(join)));
            }
        }
        for (name, ty) in drawn.types() {
            if let Ty::Number(index) = ty {
                for read in ["bits", "min", "max"] {
                    if let Some(literal) = NUMBERS[*index].literal(read) {
                        text = replace_word(&text, &format!("_x.types.${name}.{read}"), &literal);
                    }
                }
            }
        }
        if let Some(bound) = drawn.n {
            text = replace_word(&text, "_x.limits.$N", &bound.to_string());
        }
        if self.form.sort == Sort::Algorithm {
            text = text
                .split_inclusive('\n')
                .map(|line| {
                    if line.contains("<sce:param ") {
                        // A parameter is a view of its argument seen through
                        // every optional (SCE_FORGE.md §4.12): the bound the
                        // argument brings is not written where the generic
                        // wrote none.
                        line.replace(
                            r#"type="$T""#,
                            &format!(r#"type="{}""#, escaped(&at.view(&drawn.t))),
                        )
                        .replace(
                            r#"type="optional&lt;$T&gt;""#,
                            &format!(
                                r#"type="{}""#,
                                escaped(&at.view(&Ty::Optional(Box::new(drawn.t.clone()))))
                            ),
                        )
                    } else {
                        line.to_string()
                    }
                })
                .collect();
        }
        let case = match &drawn.t {
            Ty::Named(doc) if doc.prefix() == "record" => at.alias(*doc).to_string(),
            other => at.ty(other),
        };
        text = text.replace(r#"record="$T""#, &format!(r#"record="{}""#, escaped(&case)));
        let types = drawn.types();
        text = written_in_types(&text, &|value: &str| {
            let mut value = value.to_string();
            for (name, ty) in &types {
                value = replace_word(&value, &format!("${name}"), &escaped(&at.ty(ty)));
            }
            if let Some(bound) = drawn.n {
                value = replace_word(&value, "$N", &bound.to_string());
            }
            value
        });
        format!("{}{added}{rows}{text}</scxml>\n", self.head)
    }
}

/// `text` with its root named `unit` (docs/adr/0166, D6): the root's `name`
/// written as the unit, or added at the end of the root's tag where the
/// generic writes none.
fn named_root(text: &str, unit: &str) -> String {
    let start = text.find("<scxml").expect("a root");
    let end = start + text[start..].find('>').expect("the root's tag ends");
    let tag = &text[start..end];
    let named = match tag.find(" name=\"") {
        Some(at) => {
            let value = at + " name=\"".len();
            let close = value + tag[value..].find('"').expect("the name ends");
            format!("{}{unit}{}", &tag[..value], &tag[close..])
        }
        None => format!("{tag} name=\"{unit}\""),
    };
    format!("{}{named}{}", &text[..start], &text[end..])
}

/// The arguments of one instance, and how its importer spells them.
struct Drawn {
    t: Ty,
    u: Option<Ty>,
    n: Option<u32>,
    spelling: Spelling,
}

impl Drawn {
    fn draw(generic: &Generic, universe: &[(Category, Ty)], draw: &mut Draw) -> Option<Self> {
        let t = draw_type(draw, universe, &generic.classes)?;
        let u = if generic.form.second {
            Some(draw_type(draw, universe, &generic.classes)?)
        } else {
            None
        };
        let n = generic
            .form
            .bound
            .map(|min| *draw.pick(&[min, min + 1, min.max(4), min.max(8)]));
        Some(Self {
            t,
            u,
            n,
            spelling: Spelling::drawn(draw),
        })
    }

    /// Each type parameter with its argument.
    fn types(&self) -> Vec<(&'static str, &Ty)> {
        let mut types = vec![("T", &self.t)];
        if let Some(u) = &self.u {
            types.push(("U", u));
        }
        types
    }

    /// The documents the type arguments name.
    fn docs(&self) -> BTreeSet<Doc> {
        let mut docs = BTreeSet::new();
        for (_, ty) in self.types() {
            ty.named(&mut docs);
        }
        docs
    }

    fn spelled(&self) -> String {
        let mut spelled: Vec<String> = self
            .types()
            .into_iter()
            .map(|(name, ty)| format!("{name} = {}", self.spelling.ty(ty)))
            .collect();
        if let Some(n) = self.n {
            spelled.push(format!("N = {}", self.spelling.bound(n)));
        }
        spelled.join(", ")
    }
}

/// The importer of one instance: an algorithm that imports the documents the
/// arguments name, the algorithm argument `pred` where the generic calls, and
/// the generic at the arguments.
fn importer(name: &str, generic: &Generic, drawn: &Drawn, pred: Option<&str>) -> String {
    let spelling = &drawn.spelling;
    let mut arguments = String::new();
    for (parameter, ty) in drawn.types() {
        arguments.push_str(&format!(
            "    <sce:type-arg name=\"{parameter}\" type=\"{}\"/>\n",
            escaped(&spelling.ty(ty))
        ));
    }
    if let Some(n) = drawn.n {
        arguments.push_str(&format!(
            "    <sce:bound-arg name=\"N\" bound=\"{}\"/>\n",
            spelling.bound(n)
        ));
    }
    let mut imports = spelling.imports(&drawn.docs());
    if let Some(pred) = pred {
        arguments.push_str("    <sce:algorithm-arg name=\"f\" ref=\"pred\"/>\n");
        imports.push_str(&format!(
            "  <sce:import kind=\"algorithm\" src=\"{pred}\" as=\"pred\"/>\n"
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="{name}">
{imports}  <sce:import kind="{kind}" src="g{number}.scxml" as="{alias}">
{arguments}  </sce:import>
  <sce:signature>
    <sce:param name="z" type="bool"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="z"/>
  </sce:body>
</scxml>
"#,
        kind = generic.form.sort.kind(),
        number = generic.number,
        alias = generic.form.sort.alias(),
    )
}

/// The algorithm an importer passes as `f`: one parameter, a view of `T`'s
/// argument in the importer's names, so its signature is the declared one at
/// the arguments (D3), and it answers `true`.
fn predicate(name: &str, drawn: &Drawn) -> String {
    let spelling = &drawn.spelling;
    let mut docs = BTreeSet::new();
    drawn.t.named(&mut docs);
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="algorithm" name="{name}">
{}  <sce:signature>
    <sce:param name="x" type="{}"/>
    <sce:return type="bool"/>
  </sce:signature>
  <sce:body>
    <sce:return expr="true"/>
  </sce:body>
</scxml>
"#,
        spelling.imports(&docs),
        escaped(&spelling.view(&drawn.t))
    )
}

/// The code a refusal names.
fn code_of(refused: &Located<ForgeError>) -> DiagnosticCode {
    refused.error.to_diagnostics()[0].code
}

/// Whether a refusal is one D5 keeps as the instance's own: a number its
/// arguments' sizes make, or a lane's.
fn kept(code: DiagnosticCode) -> bool {
    code == DiagnosticCode::GenerateUnsupportedFeature || NUMBER_CODES.contains(&code)
}

/// The first place two trees differ, as a path into them.
fn first_difference(got: &serde_json::Value, want: &serde_json::Value, at: &str) -> Option<String> {
    use serde_json::Value;
    match (got, want) {
        (Value::Object(got), Value::Object(want)) => {
            let keys: BTreeSet<&String> = got.keys().chain(want.keys()).collect();
            keys.into_iter().find_map(|key| {
                let place = format!("{at}/{key}");
                match (got.get(key), want.get(key)) {
                    (Some(got), Some(want)) => first_difference(got, want, &place),
                    (got, want) => Some(format!("{place}: {got:?} where the oracle has {want:?}")),
                }
            })
        }
        (Value::Array(got), Value::Array(want)) => got
            .iter()
            .zip(want)
            .enumerate()
            .find_map(|(index, (got, want))| first_difference(got, want, &format!("{at}/{index}")))
            .or_else(|| {
                (got.len() != want.len()).then(|| {
                    format!(
                        "{at}: {} items where the oracle has {}",
                        got.len(),
                        want.len()
                    )
                })
            }),
        _ => (got != want).then(|| format!("{at}: {got} where the oracle has {want}")),
    }
}

/// What one run of the generator found, shared by the tests of C1 and C5.
#[derive(Default)]
struct Run {
    seed: u64,
    /// Generics the check once accepted, and refused.
    accepted: usize,
    refused: usize,
    /// Instances read and accepted.
    read: usize,
    /// Instances refused by a number or a lane (D5's first two kinds).
    kept: usize,
    /// Draws that found no argument whose algorithm argument is accepted.
    undrawn: usize,
    /// Each instance that breaks C1.
    broken: Vec<String>,
    /// Instances compared with the oracle, and each that differs (C5).
    compared: usize,
    unequal: Vec<String>,
}

impl Run {
    fn of(seed: u64) -> Self {
        let dir = tempfile::tempdir().expect("a directory");
        let dir = dir.path();
        write_documents(dir);
        let universe = universe();
        let mut draw = Draw(seed);
        let mut run = Run {
            seed,
            ..Run::default()
        };
        for (index, form) in FORMS.iter().enumerate() {
            for (set, classes) in class_sets(&mut draw, &universe).into_iter().enumerate() {
                let number = index * CLASS_SETS + set;
                let generic = Generic::new(dir, number, *form, classes, &mut draw);
                let Ok(parsed) = generic.read(dir) else {
                    run.refused += 1;
                    continue;
                };
                run.accepted += 1;
                for k in 0..DRAWS {
                    run.instance(dir, &generic, &parsed, k, &universe, &mut draw);
                }
            }
        }
        run
    }

    /// One instance of `generic` at arguments drawn from `universe`, read as
    /// every reader of an import reads it, and compared with its oracle.
    fn instance(
        &mut self,
        dir: &Path,
        generic: &Generic,
        parsed: &ParsedForge,
        k: usize,
        universe: &[(Category, Ty)],
        draw: &mut Draw,
    ) {
        let number = generic.number;
        let seed = self.seed;
        // One algorithm argument per generic, written again at each draw: two
        // draws that spell their arguments alike name one instance (D3).
        let pred = format!("p{number}.scxml");
        let accepted_pred = |drawn: &Drawn| {
            let path = dir.join(&pred);
            let text = predicate(&format!("p{number}"), drawn);
            write(&path, &text);
            matches!(
                parse_forge_with_imports(&text, label_of(&path)),
                Ok(Some(_))
            )
        };
        let drawn = (0..REDRAWS)
            .filter_map(|_| Drawn::draw(generic, universe, draw))
            .find(|drawn| !generic.form.calls || accepted_pred(drawn));
        let Some(drawn) = drawn else {
            self.undrawn += 1;
            return;
        };
        let name = format!("i{number}_{k}");
        let path = dir.join(format!("{name}.scxml"));
        let text = importer(
            &name,
            generic,
            &drawn,
            generic.form.calls.then_some(pred.as_str()),
        );
        write(&path, &text);
        let case = || {
            format!(
                "{} ({}) of {} at {}, seed {seed}\n--- the generic\n{}--- the importer\n{text}",
                generic.path.display(),
                generic.form.what,
                generic.classes(),
                drawn.spelled(),
                generic.text(),
            )
        };
        let label = label_of(&path);
        let read_importer = match parse_forge_with_imports(&text, label) {
            Ok(Some(read_importer)) => read_importer,
            Ok(None) => panic!("the importer is a forge document: {}", case()),
            Err(refused) => {
                self.judge(refused, &case);
                return;
            }
        };
        if let Err(refused) = check_imports(&read_importer, dir, label.diagnostic_label) {
            self.broken.push(format!(
                "the arguments, which hold the generic's classes, are refused: {refused}\n{}",
                case()
            ));
            return;
        }
        let import: &ForgeImport = read_importer
            .imports
            .iter()
            .find(|import| import.alias == generic.form.sort.alias())
            .expect("the importer imports the generic");
        let instance = match imported(dir, import) {
            Ok(read) => read
                .parsed
                .unwrap_or_else(|| panic!("an instance is a forge document: {}", case())),
            Err(ImportFailure::Refused(refused)) => {
                self.judge(refused, &case);
                return;
            }
            Err(ImportFailure::Unread(error)) => panic!("the generic reads: {error}\n{}", case()),
        };
        self.read += 1;
        assert!(
            !parsed.parameters.is_empty() && instance.parameters.is_empty(),
            "an instance declares no parameter: {}",
            case()
        );
        // C5: the oracle, each document an argument names imported under the
        // alias the instance numbers it by, in the order of the identities
        // (D5), then the algorithm argument under its parameter's name.
        let docs = drawn.docs();
        let mut identities: Vec<(String, Doc)> = docs
            .iter()
            .map(|doc| (identity(&dir.join(doc.file())), *doc))
            .collect();
        identities.sort();
        let mut aliases = BTreeMap::new();
        let mut added = String::new();
        for (position, (identity, doc)) in identities.iter().enumerate() {
            let alias = format!("arg0_{position}");
            added.push_str(&format!(
                "<sce:import kind=\"{}\" src=\"{}\" as=\"{alias}\"/>",
                doc.kind(),
                escaped(identity)
            ));
            aliases.insert(*doc, alias);
        }
        if generic.form.calls {
            added.push_str(&format!(
                "<sce:import kind=\"algorithm\" src=\"{}\" as=\"f\"/>",
                escaped(&identity(&dir.join(&pred)))
            ));
        }
        // D6: an instance names its root the unit it is generated under, its
        // generic's name and the encoding of its arguments, which the identity
        // of the instance gives (`instance::identify`, as C4 reads it).
        let unit = identify(
            GenericDocument {
                path: &generic.path,
                text: &generic.text(),
                parsed,
            },
            InstanceImport {
                src: &import.src,
                arguments: &import.arguments,
                base_dir: dir,
            },
        )
        .unwrap_or_else(|refused| panic!("the instance is identified: {refused:?}\n{}", case()))
        .unit_name(parsed.document.name());
        let oracle = named_root(
            &generic.oracle(&drawn, &Spelling::of_instance(aliases), &added),
            &unit,
        );
        // Read as the instance is read: under its unit, in its generic's file.
        let oracle_label = DocumentLabel {
            identifier: &unit,
            diagnostic_label: label_of(&generic.path).diagnostic_label,
        };
        let written = match parse_forge_with_imports(&oracle, oracle_label) {
            Ok(Some(written)) => written,
            Ok(None) => panic!("the oracle is a forge document: {}", case()),
            Err(refused) => {
                self.unequal.push(format!(
                    "the instance is read and its oracle is refused: {refused}\n--- the oracle\n{oracle}{}",
                    case()
                ));
                return;
            }
        };
        self.compared += 1;
        let got = tree_without_arguments(&instance);
        let want = tree_without_arguments(&written);
        if let Some(difference) = first_difference(&got, &want, "") {
            self.unequal.push(format!(
                "the instance differs from its oracle at {difference}\n--- the oracle\n{oracle}{}",
                case()
            ));
        }
    }

    /// A refusal of an instance: kept where D5 keeps it, C1 broken otherwise.
    fn judge(&mut self, refused: Located<ForgeError>, case: &dyn Fn() -> String) {
        let code = code_of(&refused);
        if kept(code) {
            self.kept += 1;
        } else {
            self.broken.push(format!(
                "an instance of an accepted generic is refused by {}: {refused}\n{}",
                code.as_str(),
                case()
            ));
        }
    }

    /// The counts of the run, and the first few failures of `failures`.
    fn report(&self, failures: &[String]) -> String {
        let shown: Vec<&str> = failures.iter().take(3).map(String::as_str).collect();
        format!(
            "seed {seed} ({SEED_VARIABLE}={seed} runs it again): {} generics accepted, {} refused; \
             {} instances read, {} kept refused by a number or a lane, {} not drawn; {} compared; \
             {} failures, the first:\n\n{}",
            self.accepted,
            self.refused,
            self.read,
            self.kept,
            self.undrawn,
            self.compared,
            failures.len(),
            shown.join("\n\n"),
            seed = self.seed,
        )
    }
}

fn run() -> &'static Run {
    static RUN: OnceLock<Run> = OnceLock::new();
    RUN.get_or_init(|| Run::of(seed()))
}

/// docs/adr/0166, C1: an instance of an accepted generic, at arguments of its
/// classes, passes every rule of the language its generic passed. No instance
/// is refused but by a number or a lane, and so
/// `type-param/instance-breaks-its-generic` is never reported. The run meets
/// generics the check once refuses as well as ones it accepts, and reads
/// instances of the ones it accepts.
#[test]
fn an_accepted_generic_has_every_instance_accepted() {
    let run = run();
    assert!(run.broken.is_empty(), "{}", run.report(&run.broken));
    assert!(
        run.accepted > 0 && run.refused > 0,
        "the check once accepts some generics and refuses others: {}",
        run.report(&[])
    );
    assert!(run.read > 0, "instances are read: {}", run.report(&[]));
}

/// docs/adr/0166, C5: each instance C1 reads is, node for node, the document
/// its arguments written into its generic's text make, read as an ordinary
/// document under the generic's label.
#[test]
fn each_instance_is_its_generic_with_the_arguments_written_in() {
    let run = run();
    assert!(run.unequal.is_empty(), "{}", run.report(&run.unequal));
    assert!(
        run.compared > 0,
        "instances are compared: {}",
        run.report(&[])
    );
}

// ── C4: one unit, one type, exactly at equal arguments ─────────────────────

/// A generic record of a value of `E` and a text of at most `N` bytes.
const SLOT: &str = r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="slot" sce:event-name="probe.slot">
  <sce:type-param name="E" of="wire"/>
  <sce:bound-param name="N"/>
  <datamodel>
    <data id="value" sce:type="$E" sce:direction="in"/>
    <data id="label" sce:type="string[$N]" sce:direction="in"/>
  </datamodel>
</scxml>
"#;

/// The arguments of one import of `slot`.
#[derive(Clone, PartialEq, Eq)]
struct SlotArguments {
    e: Ty,
    n: u32,
}

impl SlotArguments {
    fn draw(draw: &mut Draw) -> Self {
        let mut types: Vec<Ty> = (0..NUMBERS.len()).map(Ty::Number).collect();
        types.extend([
            Ty::Bool,
            Ty::Named(Doc::Kind),
            Ty::Text(4),
            Ty::Text(8),
            Ty::Text(16),
            Ty::Named(Doc::Point),
            Ty::Named(Doc::Twin),
            Ty::List(Box::new(Ty::Number(UINT8)), 4),
            Ty::List(Box::new(Ty::Number(UINT8)), 8),
            Ty::Optional(Box::new(Ty::Number(UINT16))),
        ]);
        Self {
            e: draw.pick(&types).clone(),
            n: *draw.pick(&[4, 8]),
        }
    }

    /// The import of `slot` as `alias` at these arguments, as `spelling`
    /// writes them.
    fn import(&self, alias: &str, spelling: &Spelling) -> String {
        format!(
            "  <sce:import kind=\"event-schema\" src=\"slot.scxml\" as=\"{alias}\">\n    \
             <sce:type-arg name=\"E\" type=\"{}\"/>\n    <sce:bound-arg name=\"N\" bound=\"{}\"/>\n  \
             </sce:import>\n",
            escaped(&spelling.ty(&self.e)),
            spelling.bound(self.n)
        )
    }

    fn docs(&self) -> BTreeSet<Doc> {
        let mut docs = BTreeSet::new();
        self.e.named(&mut docs);
        docs
    }
}

/// A record `name` whose fields are records of the instances `imports`
/// (alias and arguments) name, spelled by `spelling`.
fn holder(name: &str, imports: &[(&str, &SlotArguments)], spelling: &Spelling) -> String {
    let mut docs = BTreeSet::new();
    for (_, arguments) in imports {
        docs.extend(arguments.docs());
    }
    let mut written = spelling.imports(&docs);
    let mut fields = String::new();
    for (alias, arguments) in imports {
        written.push_str(&arguments.import(alias, spelling));
        fields.push_str(&format!(
            "    <data id=\"of{alias}\" sce:type=\"record:{alias}\" sce:direction=\"in\"/>\n"
        ));
    }
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="event-schema" name="{name}" sce:event-name="probe.{name}">
{written}  <datamodel>
{fields}  </datamodel>
</scxml>
"#
    )
}

/// Whether two aliases of one scope name one type: a record by the identity
/// the scope reads it at, an instance's by its instance (D3); an enum, a
/// union and a member by their alias, which `slot` never asks of.
struct ByIdentity<'s>(&'s TypeScope);

impl TypeIdentity for ByIdentity<'_> {
    fn same_record(&self, from: &str, to: &str) -> bool {
        match (self.0.records.get(from), self.0.records.get(to)) {
            (Some(from), Some(to)) => from.identity == to.identity,
            _ => false,
        }
    }
    fn same_enum(&self, from: &str, to: &str) -> bool {
        from == to
    }
    fn same_union(&self, from: &str, to: &str) -> bool {
        from == to
    }
    fn same_member(&self, from: &str, to: &str) -> bool {
        from == to
    }
}

/// One pair of arguments of `slot`, and what the build makes of it.
struct Pair {
    a: SlotArguments,
    b: SlotArguments,
    /// Whether the canonical arguments are equal: one type and one number.
    equal: bool,
    /// The identities and unit names of the two instances, each read in an
    /// importer of its own that spells it its own way.
    identities: (InstanceIdentity, InstanceIdentity),
    units: (String, String),
    /// Whether the scope of one importer of both reads each as a record, and
    /// whether the one fits the other there.
    scoped: bool,
    fits: Result<(), MisfitReason>,
}

impl Pair {
    fn spelled(&self) -> String {
        let spelling = Spelling::of_instance(
            Doc::ALL
                .into_iter()
                .map(|doc| (doc, format!("{doc:?}")))
                .collect(),
        );
        format!(
            "slot<{}, {}> and slot<{}, {}>",
            spelling.ty(&self.a.e),
            self.a.n,
            spelling.ty(&self.b.e),
            self.b.n
        )
    }
}

/// The pairs C4 is held over, and the seed they were drawn from.
struct Pairs {
    seed: u64,
    pairs: Vec<Pair>,
}

impl Pairs {
    fn of(seed: u64) -> Self {
        let dir = tempfile::tempdir().expect("a directory");
        let dir = dir.path();
        write_documents(dir);
        let slot_path = dir.join("slot.scxml");
        write(&slot_path, SLOT);
        let slot = parse_forge_with_imports(SLOT, label_of(&slot_path))
            .unwrap_or_else(|e| panic!("slot is accepted: {e}"))
            .expect("a forge document");
        let mut draw = Draw(seed.rotate_left(17) ^ 0x0C04);
        let parse = |name: &str, text: &str| -> ParsedForge {
            let path = dir.join(format!("{name}.scxml"));
            write(&path, text);
            parse_forge_with_imports(text, label_of(&path))
                .unwrap_or_else(|e| panic!("{name} is accepted: {e}\n{text}"))
                .expect("a forge document")
        };
        let identity_of = |name: &str, arguments: &SlotArguments, spelling: &Spelling| {
            let importer = parse(name, &holder(name, &[("S", arguments)], spelling));
            let import = importer
                .imports
                .iter()
                .find(|import| import.alias == "S")
                .expect("the holder imports slot");
            identify(
                GenericDocument {
                    path: &slot_path,
                    text: SLOT,
                    parsed: &slot,
                },
                InstanceImport {
                    src: &import.src,
                    arguments: &import.arguments,
                    base_dir: dir,
                },
            )
            .unwrap_or_else(|e| panic!("{name}: the instance is identified: {e}"))
        };
        let pairs = (0..PAIRS)
            .map(|number| {
                let a = SlotArguments::draw(&mut draw);
                let b = if draw.chance(1, 2) {
                    a.clone()
                } else {
                    SlotArguments::draw(&mut draw)
                };
                let identities = (
                    identity_of(&format!("a{number}"), &a, &Spelling::drawn(&mut draw)),
                    identity_of(&format!("b{number}"), &b, &Spelling::drawn(&mut draw)),
                );
                let units = (
                    identities.0.unit_name("slot"),
                    identities.1.unit_name("slot"),
                );
                let first = Spelling::drawn(&mut draw);
                let second = Spelling {
                    named: !first.named,
                    ..first.clone()
                };
                let name = format!("both{number}");
                let mut text = holder(&name, &[("A", &a), ("B", &b)], &first);
                // B's arguments in the other spelling of bounds: one canonical
                // argument whether a bound is written as a number or a limit.
                text = text.replacen(&b.import("B", &first), &b.import("B", &second), 1);
                let importer = parse(&name, &text);
                let scope = type_scope(&importer.imports, dir);
                let scoped = scope.records.contains_key("A") && scope.records.contains_key("B");
                let from: ValueType = TypeOf::Record {
                    alias: "A".to_string(),
                };
                let to: ValueType = TypeOf::Record {
                    alias: "B".to_string(),
                };
                let fits = fits(&from, &to, &ByIdentity(&scope)).map_err(|misfit| misfit.why);
                Pair {
                    equal: a == b,
                    a,
                    b,
                    identities,
                    units,
                    scoped,
                    fits,
                }
            })
            .collect();
        Self { seed, pairs }
    }

    /// The pairs whose canonical arguments are equal where `equal`, and the
    /// others where not; each side meets some.
    fn of_kind(&self, equal: bool) -> Vec<&Pair> {
        let pairs: Vec<&Pair> = self
            .pairs
            .iter()
            .filter(|pair| pair.equal == equal)
            .collect();
        assert!(
            !pairs.is_empty(),
            "seed {}: the pairs hold {} arguments",
            self.seed,
            if equal { "equal" } else { "unequal" }
        );
        pairs
    }
}

fn pairs() -> &'static Pairs {
    static PAIRS_RUN: OnceLock<Pairs> = OnceLock::new();
    PAIRS_RUN.get_or_init(|| Pairs::of(seed()))
}

/// docs/adr/0166, C4, one direction: two imports of equal canonical
/// arguments, each written in its own importer with its own aliases and its
/// own spelling of a bound, name one instance and one unit.
#[test]
fn equal_arguments_name_one_unit() {
    let pairs = pairs();
    for pair in pairs.of_kind(true) {
        assert_eq!(
            pair.identities.0.text(),
            pair.identities.1.text(),
            "seed {}: {}",
            pairs.seed,
            pair.spelled()
        );
        assert_eq!(
            pair.units.0,
            pair.units.1,
            "seed {}: {}",
            pairs.seed,
            pair.spelled()
        );
    }
}

/// docs/adr/0166, C4, the other direction: two imports of unequal canonical
/// arguments name two instances and two units.
#[test]
fn one_unit_is_named_by_equal_arguments_alone() {
    let pairs = pairs();
    for pair in pairs.of_kind(false) {
        assert_ne!(
            pair.identities.0.text(),
            pair.identities.1.text(),
            "seed {}: {}",
            pairs.seed,
            pair.spelled()
        );
        assert_ne!(
            pair.units.0,
            pair.units.1,
            "seed {}: {}",
            pairs.seed,
            pair.spelled()
        );
    }
}

/// docs/adr/0166, C4, one direction: an instance fits another of equal
/// canonical arguments, the two imported by one document under two aliases.
#[test]
fn an_instance_fits_one_at_equal_arguments() {
    let pairs = pairs();
    for pair in pairs.of_kind(true) {
        assert!(
            pair.scoped,
            "seed {}: {} are read",
            pairs.seed,
            pair.spelled()
        );
        assert_eq!(pair.fits, Ok(()), "seed {}: {}", pairs.seed, pair.spelled());
    }
}

/// docs/adr/0166, C4, the other direction: an instance fits no instance of
/// other canonical arguments, and the misfit is the two records' identity.
#[test]
fn an_instance_fits_none_at_other_arguments() {
    let pairs = pairs();
    for pair in pairs.of_kind(false) {
        assert!(
            pair.scoped,
            "seed {}: {} are read",
            pairs.seed,
            pair.spelled()
        );
        assert_eq!(
            pair.fits,
            Err(MisfitReason::Identity),
            "seed {}: {}",
            pairs.seed,
            pair.spelled()
        );
    }
}

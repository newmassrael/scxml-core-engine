// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! Law 1 of a text codec on Rust, `lift(print(v)) = v` (docs/adr/0163, D7;
//! docs/adr/0185, "Context"): a value printed by the one printer, over the plan the
//! build folds from its type (`json_binding`), is read back by the lift, the
//! readers a `<sce:lift>` and a delivery read a schema's text by, as the value it
//! was, a float to its bits. And law 2, one spelling: a text the lift accepts,
//! printed once it is read, is a fixed point of reading and printing.
//!
//! The types here are written as the generator writes a machine's records, and
//! the readers as its lift reads them, field by field; the plan is the build's
//! own, turned into the runtime's tables as the generator prints them.

use sce_forge_runtime::grammar::json::{
    print_into, CasePlan, Member, Plan, Present, PresentUnion, PrintCode, RecordPlan, Show, Shown,
    Site, Slot, Step, UnionPlan,
};
use sce_gen_emit::forge::model::SceType;
use sce_gen_emit::forge::value_type::{
    json_binding, JsonBinding, JsonMember, JsonSite, JsonSlot, ScopedCase, ScopedEnum,
    ScopedRecord, ScopedUnion, ScopedVariant, TypeScope, ValueType, WrittenType,
};
use sce_portable_bytes::{BoundedList, Inline, SceBytes, SceString};
use sce_rust_runtime::event_payload::{lift_value, PayloadRefusal, PayloadValue};
use serde_json::Value;

const STRING_ESCAPE: &str = include_str!("../../../../../tests/json_text/string_escape.json");
const REAL_TEXT: &str = include_str!("../../../../../tests/json_text/real_text.json");
const FLOAT32_TEXT: &str = include_str!("../../../../../tests/json_text/float32_text.json");

/// The room of a refusal record's `path` the lift is handed.
const PATH_BOUND: u32 = 64;

/// The bytes a printed value is written into, more than any type here prints.
const PLACE: usize = 1024;

// ── The plan, as the build folds it and the generator prints it ─────────────

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

fn leak_str(text: &str) -> &'static str {
    Box::leak(text.to_owned().into_boxed_str())
}

/// The runtime's table of a site of the build's binding.
fn site(binding: &JsonSite) -> Site {
    match binding {
        JsonSite::Number => Site::Number,
        JsonSite::Digits => Site::Digits,
        JsonSite::Float32 => Site::Float32,
        JsonSite::Float64 => Site::Float64,
        JsonSite::Bool => Site::Bool,
        JsonSite::Name { .. } => Site::Name,
        JsonSite::Text => Site::Text,
        JsonSite::Bytes => Site::Bytes,
        JsonSite::Decimal(_) => Site::Decimal,
        JsonSite::Optional(elem) => Site::Optional(leak(site(elem))),
        JsonSite::List { elem, .. } => Site::List(leak(site(elem))),
        JsonSite::Record(record) => Site::Record(leak(RecordPlan {
            members: members(&record.members),
        })),
        JsonSite::Union(union) => {
            let cases: Vec<CasePlan> = union
                .cases
                .iter()
                .map(|case| CasePlan {
                    variant: leak_str(&case.variant),
                    members: members(&case.members),
                })
                .collect();
            Site::Union(leak(UnionPlan {
                cases: Box::leak(cases.into_boxed_slice()),
            }))
        }
    }
}

fn members(members: &[JsonMember]) -> &'static [Member] {
    let members: Vec<Member> = members
        .iter()
        .map(|member| Member {
            name: leak_str(&member.name),
            slot: match &member.slot {
                JsonSlot::Field { position, site: at } => Slot::Field(*position, site(at)),
                JsonSlot::Tag => Slot::Tag,
            },
        })
        .collect();
    Box::leak(members.into_boxed_slice())
}

/// A type and its plan: the build's binding, and the runtime's tables of it.
struct Planned {
    binding: JsonBinding,
    plan: Plan,
}

fn planned(written: &str, scope: &TypeScope) -> Planned {
    let ty: ValueType = WrittenType::read(written)
        .and_then(WrittenType::bounded)
        .expect("a type of the grammar");
    let binding = json_binding(&ty, scope).expect("the type has a JSON binding");
    let plan = Plan {
        root: site(&binding.root),
        max_text: usize::try_from(binding.max_text).expect("a text this machine holds"),
        depth: usize::try_from(binding.depth).expect("a depth this machine holds"),
    };
    Planned { binding, plan }
}

/// `value` printed at `plan`, or the code of its refusal and the place it
/// names, as a pointer.
fn print(plan: &Plan, value: Shown<'_>) -> Result<String, (PrintCode, String)> {
    let mut steps = vec![Step::Index(0); plan.depth];
    let mut place = SceString::<PLACE, Inline>::new();
    match print_into(plan, value, &mut steps, &mut place) {
        Ok(()) => Ok(place.as_str().to_string()),
        Err(refusal) => Err((
            refusal.code(),
            refusal.pointer::<64, Inline>().as_str().to_string(),
        )),
    }
}

// ── The documents ─────────────────────────────────────────────────────────

fn ty(written: &str) -> ValueType {
    WrittenType::read(written)
        .and_then(WrittenType::bounded)
        .expect("a type of the grammar")
}

fn closed_enum(name: &str, variants: &[&str]) -> ScopedEnum {
    ScopedEnum {
        identity: String::new(),
        name: name.to_string(),
        variants: variants
            .iter()
            .zip(0..)
            .map(|(name, value)| ScopedVariant {
                name: name.to_string(),
                value,
            })
            .collect(),
        underlying: SceType::Uint8,
        strict: true,
    }
}

fn record(name: &str, fields: &[(&str, &str)], scope: TypeScope) -> ScopedRecord {
    ScopedRecord {
        identity: format!("{name}.scxml"),
        name: name.to_string(),
        fields: fields
            .iter()
            .map(|(id, written)| (id.to_string(), ty(written)))
            .collect(),
        scope,
        added: Default::default(),
        lineage: Default::default(),
        blobs: Default::default(),
    }
}

/// The documents a machine of every site imports: an enum, a union of an empty
/// case and two cases of records, a record that holds an optional text, and a
/// record of one field of every kind but a decimal, which no machine holds.
fn documents() -> TypeScope {
    let mut shape_scope = TypeScope::default();
    shape_scope.enums.insert(
        "ShapeKind".into(),
        closed_enum("shape_kind", &["dot", "circle", "rect"]),
    );
    shape_scope.records.insert(
        "Radius".into(),
        record("radius", &[("r", "uint16")], TypeScope::default()),
    );
    shape_scope.records.insert(
        "Rect".into(),
        record(
            "rect",
            &[("w", "uint16"), ("h", "uint16")],
            TypeScope::default(),
        ),
    );
    let shape = ScopedUnion {
        identity: "shape.scxml".into(),
        name: "shape".into(),
        tag: "kind".into(),
        tag_enum: "ShapeKind".into(),
        cases: [
            ("dot", None),
            ("circle", Some("Radius")),
            ("rect", Some("Rect")),
        ]
        .into_iter()
        .zip(0..)
        .map(|((variant, record), value)| ScopedCase {
            variant: ScopedVariant {
                name: variant.to_string(),
                value,
            },
            record: record.map(str::to_string),
        })
        .collect(),
        scope: shape_scope,
    };
    let mut scope = TypeScope::default();
    scope
        .enums
        .insert("Level".into(), closed_enum("level", &["low", "critical"]));
    scope.records.insert(
        "Inner".into(),
        record(
            "inner",
            &[("x", "uint16"), ("note", "optional<string[4]>")],
            TypeScope::default(),
        ),
    );
    scope.unions.insert("Shape".into(), shape);
    let every = record(
        "every",
        &[
            ("tiny", "uint8"),
            ("short", "uint16"),
            ("word", "uint32"),
            ("small", "int8"),
            ("medium", "int16"),
            ("large", "int32"),
            ("wide", "uint64"),
            ("signed", "int64"),
            ("single", "float32"),
            ("double", "float64"),
            ("flag", "bool"),
            ("level", "enum:Level"),
            ("label", "string[8]"),
            ("blob", "bytes[4]"),
            ("due", "optional<int32>"),
            ("tags", "list<string[4]>[3]"),
            ("inner", "record:Inner"),
            ("shape", "union:Shape"),
        ],
        scope.clone(),
    );
    scope.records.insert("Every".into(), every);
    for (alias, field) in [
        ("Real32", "float32"),
        ("Real64", "float64"),
        ("Words", "string[64]"),
    ] {
        scope.records.insert(
            alias.into(),
            record(alias, &[("x", field)], TypeScope::default()),
        );
    }
    scope
}

// ── The types, as the generator writes them ──────────────────────────────────

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Level {
    Low,
    Critical,
}

impl Show for Level {
    fn show(&self) -> Shown<'_> {
        Shown::Name(match self {
            Level::Low => "low",
            Level::Critical => "critical",
        })
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Inner {
    x: u16,
    note: Option<SceString<4, Inline>>,
}

impl Present for Inner {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        Some(match position {
            0 => self.x.show(),
            1 => self.note.show(),
            _ => return None,
        })
    }
}

impl Show for Inner {
    fn show(&self) -> Shown<'_> {
        Shown::Record(self)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Radius {
    r: u16,
}

impl Present for Radius {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        match position {
            0 => Some(self.r.show()),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Rect {
    w: u16,
    h: u16,
}

impl Present for Rect {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        match position {
            0 => Some(self.w.show()),
            1 => Some(self.h.show()),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Shape {
    Dot,
    Circle(Radius),
    Rect(Rect),
}

impl PresentUnion for Shape {
    fn case(&self) -> usize {
        match self {
            Shape::Dot => 0,
            Shape::Circle(_) => 1,
            Shape::Rect(_) => 2,
        }
    }

    fn record(&self) -> Option<&dyn Present> {
        match self {
            Shape::Dot => None,
            Shape::Circle(radius) => Some(radius),
            Shape::Rect(rect) => Some(rect),
        }
    }
}

impl Show for Shape {
    fn show(&self) -> Shown<'_> {
        Shown::Union(self)
    }
}

#[derive(Clone, Debug, PartialEq)]
struct Every {
    tiny: u8,
    short: u16,
    word: u32,
    small: i8,
    medium: i16,
    large: i32,
    wide: u64,
    signed: i64,
    single: f32,
    double: f64,
    flag: bool,
    level: Level,
    label: SceString<8, Inline>,
    blob: SceBytes<4, Inline>,
    due: Option<i32>,
    tags: BoundedList<SceString<4, Inline>, 3, Inline>,
    inner: Inner,
    shape: Shape,
}

impl Present for Every {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        Some(match position {
            0 => self.tiny.show(),
            1 => self.short.show(),
            2 => self.word.show(),
            3 => self.small.show(),
            4 => self.medium.show(),
            5 => self.large.show(),
            6 => self.wide.show(),
            7 => self.signed.show(),
            8 => self.single.show(),
            9 => self.double.show(),
            10 => self.flag.show(),
            11 => self.level.show(),
            12 => self.label.show(),
            13 => self.blob.show(),
            14 => self.due.show(),
            15 => self.tags.show(),
            16 => self.inner.show(),
            17 => self.shape.show(),
            _ => return None,
        })
    }
}

impl Show for Every {
    fn show(&self) -> Shown<'_> {
        Shown::Record(self)
    }
}

/// A record of one field `x`.
struct One<T>(T);

impl<T: Show> Present for One<T> {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        match position {
            0 => Some(self.0.show()),
            _ => None,
        }
    }
}

impl<T: Show> Show for One<T> {
    fn show(&self) -> Shown<'_> {
        Shown::Record(self)
    }
}

// ── The readers, as the generator's lift reads them ──────────────────────────

fn read_level(v: &PayloadValue<'_>) -> Result<Level, PayloadRefusal> {
    match v.name()? {
        "low" => Ok(Level::Low),
        "critical" => Ok(Level::Critical),
        other => Err(v.unknown_variant(other, "Level")),
    }
}

/// The variant a shape's tag names.
enum ShapeKind {
    Dot,
    Circle,
    Rect,
}

fn read_shape_kind(v: &PayloadValue<'_>) -> Result<ShapeKind, PayloadRefusal> {
    match v.name()? {
        "dot" => Ok(ShapeKind::Dot),
        "circle" => Ok(ShapeKind::Circle),
        "rect" => Ok(ShapeKind::Rect),
        other => Err(v.unknown_variant(other, "ShapeKind")),
    }
}

fn read_inner(v: &PayloadValue<'_>) -> Result<Inner, PayloadRefusal> {
    v.record(None, |r| {
        Ok(Inner {
            x: r.field("x")?.unsigned()?,
            note: r.field("note")?.optional(|v| v.text())?,
        })
    })
}

fn read_shape(v: &PayloadValue<'_>) -> Result<Shape, PayloadRefusal> {
    v.union("kind", read_shape_kind, |kind, v| match kind {
        ShapeKind::Dot => Ok(Shape::Dot),
        ShapeKind::Circle => v.record(None, |r| {
            Ok(Shape::Circle(Radius {
                r: r.field("r")?.unsigned()?,
            }))
        }),
        ShapeKind::Rect => v.record(None, |r| {
            Ok(Shape::Rect(Rect {
                w: r.field("w")?.unsigned()?,
                h: r.field("h")?.unsigned()?,
            }))
        }),
    })
}

fn read_every(v: &PayloadValue<'_>) -> Result<Every, PayloadRefusal> {
    v.record(None, |r| {
        Ok(Every {
            tiny: r.field("tiny")?.unsigned()?,
            short: r.field("short")?.unsigned()?,
            word: r.field("word")?.unsigned()?,
            small: r.field("small")?.signed()?,
            medium: r.field("medium")?.signed()?,
            large: r.field("large")?.signed()?,
            wide: r.field("wide")?.unsigned64()?,
            signed: r.field("signed")?.signed64()?,
            single: r.field("single")?.float32()?,
            double: r.field("double")?.float64()?,
            flag: r.field("flag")?.truth()?,
            level: read_level(&r.field("level")?)?,
            label: r.field("label")?.text()?,
            blob: r.field("blob")?.bytes()?,
            due: r.field("due")?.optional(|v| v.signed())?,
            tags: r.field("tags")?.list(|v| v.text())?,
            inner: read_inner(&r.field("inner")?)?,
            shape: read_shape(&r.field("shape")?)?,
        })
    })
}

/// `text` lifted as a value of a type of the depth `depth`, read by `read`.
fn lift<T>(
    text: &str,
    depth: u32,
    read: impl FnOnce(&PayloadValue<'_>) -> Result<T, PayloadRefusal>,
) -> Result<T, PayloadRefusal> {
    lift_value(text, "law", depth, PATH_BOUND, read)
}

// ── Law 1 ────────────────────────────────────────────────────────────────────

fn text(written: &str) -> SceString<8, Inline> {
    SceString::from_text(written).expect("at most eight bytes")
}

fn tag(written: &str) -> SceString<4, Inline> {
    SceString::from_text(written).expect("at most four bytes")
}

/// Values of every site: each number at an end of its width, a float at an end
/// of its range and either zero, a text and a byte string of the characters an
/// escape writes, an optional present and absent, a list full and empty, and
/// each case of the union.
fn values() -> Vec<Every> {
    vec![
        Every {
            tiny: u8::MAX,
            short: u16::MAX,
            word: u32::MAX,
            small: i8::MIN,
            medium: i16::MIN,
            large: i32::MIN,
            wide: u64::MAX,
            signed: i64::MIN,
            single: f32::MAX,
            double: f64::MIN_POSITIVE,
            flag: false,
            level: Level::Critical,
            label: text("q\"\\\t\u{e9}"),
            blob: SceBytes::from_slice(&[0x00, b'"', b'\\', 0xFF]).expect("four bytes"),
            due: Some(i32::MIN),
            tags: BoundedList::from_slice(&[tag("~/"), tag(""), tag("\u{1}b")])
                .expect("three tags"),
            inner: Inner {
                x: 0,
                note: Some(tag("\u{e9}")),
            },
            shape: Shape::Rect(Rect { w: 1, h: u16::MAX }),
        },
        Every {
            tiny: 0,
            short: 0,
            word: 0,
            small: i8::MAX,
            medium: i16::MAX,
            large: i32::MAX,
            wide: 0,
            signed: i64::MAX,
            single: -0.0,
            double: -0.0,
            flag: true,
            level: Level::Low,
            label: text(""),
            blob: SceBytes::new(),
            due: None,
            tags: BoundedList::new(),
            inner: Inner {
                x: u16::MAX,
                note: None,
            },
            shape: Shape::Dot,
        },
        Every {
            tiny: 7,
            short: 300,
            word: 70_000,
            small: -1,
            medium: 1,
            large: -70_000,
            wide: 1 << 53,
            signed: -(1 << 53),
            single: 0.1,
            double: 1e21,
            flag: true,
            level: Level::Critical,
            label: text("plain"),
            blob: SceBytes::from_slice(b"ok").expect("two bytes"),
            due: Some(0),
            tags: BoundedList::from_slice(&[tag("a")]).expect("one tag"),
            inner: Inner {
                x: 1,
                note: Some(tag("")),
            },
            shape: Shape::Circle(Radius { r: 5 }),
        },
    ]
}

#[test]
fn a_printed_value_of_every_site_is_lifted_back_as_it_was() {
    let documents = documents();
    let every = planned("record:Every", &documents);
    let depth = every.binding.depth;
    for value in values() {
        let printed =
            print(&every.plan, value.show()).expect("a value of no float that is not finite");
        assert!(
            printed.len() <= every.plan.max_text,
            "{printed} is past MAX_TEXT {}",
            every.plan.max_text
        );
        let lifted = lift(&printed, depth, read_every)
            .unwrap_or_else(|refusal| panic!("{printed}: refused: {refusal}"));
        assert_eq!(lifted, value, "{printed}");
        // Equality of floats holds a negative zero equal to zero: the bits do not.
        assert_eq!(lifted.single.to_bits(), value.single.to_bits(), "{printed}");
        assert_eq!(lifted.double.to_bits(), value.double.to_bits(), "{printed}");
        // Law 2 on the printer's own text: read and printed again, it is itself.
        assert_eq!(
            print(&every.plan, lifted.show()).as_deref(),
            Ok(printed.as_str())
        );
    }
}

/// Every 65537th binary32 pattern, 65536 of them: each finite one printed by its
/// own shortest digits and lifted back to its bits, and each that is not finite
/// refused `notInLanguage` at its pointer, which the build's fold names.
#[test]
fn a_sampled_float32_is_lifted_back_to_its_bits() {
    let documents = documents();
    let real = planned("record:Real32", &documents);
    let pointer = real.binding.float_pointer.clone().expect("a float place");
    assert_eq!(pointer, "/x");
    let (mut finite, mut refused) = (0usize, 0usize);
    for step in 0..=u32::MAX / 65_537 {
        let bits = step * 65_537;
        let value = f32::from_bits(bits);
        let printed = print(&real.plan, One(value).show());
        if !value.is_finite() {
            assert_eq!(
                printed,
                Err((PrintCode::NotInLanguage, pointer.clone())),
                "{bits:08x}"
            );
            refused += 1;
            continue;
        }
        let printed = printed.unwrap_or_else(|refusal| panic!("{bits:08x}: {refusal:?}"));
        let lifted = lift(&printed, real.binding.depth, |v| {
            v.record(None, |r| r.field("x")?.float32())
        })
        .unwrap_or_else(|refusal| panic!("{printed}: refused: {refusal}"));
        assert_eq!(lifted.to_bits(), bits, "{printed}");
        finite += 1;
    }
    assert_eq!(finite + refused, 65_536);
    assert!(
        finite > 65_000,
        "the sample read only {finite} finite values"
    );
}

// ── Law 2 on the shared tables ───────────────────────────────────────────────

/// The cases of a shared table under `key`.
fn cases(table: &str, key: &str) -> Vec<Value> {
    let table: Value = serde_json::from_str(table).expect("the shared table is JSON");
    table[key]
        .as_array()
        .unwrap_or_else(|| panic!("the table has {key}"))
        .clone()
}

/// The field `x` of the record `v` is, read by `read`.
fn read_x<T>(
    v: &PayloadValue<'_>,
    read: &impl Fn(&PayloadValue<'_>) -> Result<T, PayloadRefusal>,
) -> Result<T, PayloadRefusal> {
    v.record(None, |r| read(&r.field("x")?))
}

/// Whether reading `field` (a JSON value's text) under `x` and printing what was
/// read is a fixed point: `None` where the lift refuses the text, and otherwise
/// the text printed, which is read and printed again as itself.
fn fixed_point<T: Show>(
    planned: &Planned,
    field: &str,
    read: impl Fn(&PayloadValue<'_>) -> Result<T, PayloadRefusal>,
) -> Option<String> {
    let depth = planned.binding.depth;
    let once = lift(&format!("{{\"x\":{field}}}"), depth, |v| read_x(v, &read)).ok()?;
    let printed = print(&planned.plan, One(once).show()).expect("a value the lift read");
    let again = lift(&printed, depth, |v| read_x(v, &read))
        .unwrap_or_else(|refusal| panic!("{printed}: refused: {refusal}"));
    assert_eq!(
        print(&planned.plan, One(again).show()).as_deref(),
        Ok(printed.as_str()),
        "{field}"
    );
    Some(printed)
}

#[test]
fn a_float_the_lift_accepts_is_printed_in_one_spelling() {
    let documents = documents();
    let real32 = planned("record:Real32", &documents);
    let real64 = planned("record:Real64", &documents);
    let mut read = 0usize;
    for case in cases(FLOAT32_TEXT, "cases")
        .iter()
        .chain(&cases(FLOAT32_TEXT, "reading"))
    {
        let text = case["text"].as_str().expect("a case's text");
        if fixed_point(&real32, text, |v| v.float32()).is_some() {
            read += 1;
        }
    }
    for case in cases(REAL_TEXT, "cases") {
        let text = case["text"].as_str().expect("a case's text");
        fixed_point(&real64, text, |v| v.float64())
            .unwrap_or_else(|| panic!("the lift reads {text}"));
        read += 1;
    }
    assert!(read >= 80, "the tables gave only {read} accepted text(s)");
}

#[test]
fn a_text_the_lift_accepts_is_printed_in_its_one_escaped_form() {
    let documents = documents();
    let words = planned("record:Words", &documents);
    let mut read = 0usize;
    for case in cases(STRING_ESCAPE, "cases") {
        let escaped = case["escaped"].as_str().expect("a case's escaped body");
        // A text holding U+0000 is refused by the lift, as no runtime holds one
        // (docs/adr/0087, section 2.3): it is no value, and has no spelling.
        let Some(printed) = fixed_point(&words, &format!("\"{escaped}\""), |v| {
            v.text::<64, Inline>()
        }) else {
            continue;
        };
        assert_eq!(printed, format!("{{\"x\":\"{escaped}\"}}"));
        read += 1;
    }
    assert!(read >= 7, "the table gave only {read} accepted text(s)");
}

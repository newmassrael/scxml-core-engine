// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A value is printed as the JSON text of its type by one walker over the type's
//! plan (docs/adr/0185, D3): the members of an object in the order of the bytes of
//! their names, a text in its one escaped form and a float by its own shortest
//! digits, as the shared tables of tests/json_text state for every writer (a
//! negative zero aside, which a text codec writes `-0`); a
//! float that is not finite refused at its exact place; and the largest value of a
//! type printed in exactly the plan's `MAX_TEXT` bytes, a place one byte short
//! refused before a byte is written.
//!
//! The plans and the presenters here are written as the generator prints them:
//! `'static` tables, and one arm per field.

use sce_forge_runtime::grammar::json::{
    print_into, print_total, CasePlan, Member, Plan, Present, PresentList, PresentUnion, PrintCode,
    RecordPlan, Show, Shown, Site, Slot, Step, UnionPlan,
};
use sce_forge_runtime::portable::decimal::Decimal32;
use sce_forge_runtime::portable::{BoundedList, Inline, SceBytes, SceString};
use serde_json::Value;

const OBJECT_KEY_ORDER: &str = include_str!("../../../../tests/json_text/object_key_order.json");
const STRING_ESCAPE: &str = include_str!("../../../../tests/json_text/string_escape.json");
const REAL_TEXT: &str = include_str!("../../../../tests/json_text/real_text.json");
const FLOAT32_TEXT: &str = include_str!("../../../../tests/json_text/float32_text.json");

/// The bytes of the place a value of a table is printed into.
const PLACE: usize = 512;

/// The steps a print of a table's value keeps, more than any of them is deep.
const STEPS: usize = 8;

/// A plan whose root is `root`, as deep as a value of a table is at most. The
/// bound `print_into` holds a text to is its place's; the plan's `MAX_TEXT` is
/// held exact by `the_largest_value_is_printed_in_exactly_max_text_bytes`.
fn plan_of(root: Site) -> Plan {
    Plan {
        root,
        max_text: PLACE,
        depth: STEPS,
    }
}

/// The text `value` is printed as at `plan`.
fn printed(plan: &Plan, value: Shown<'_>) -> String {
    let mut steps = [Step::Index(0); STEPS];
    let mut place = SceString::<PLACE, Inline>::new();
    print_into(plan, value, &mut steps, &mut place).expect("the value is printed");
    place.as_str().to_string()
}

/// The cases of a shared table.
fn cases(table: &str) -> Vec<Value> {
    let table: Value = serde_json::from_str(table).expect("the shared table is JSON");
    table["cases"]
        .as_array()
        .expect("the table has cases")
        .clone()
}

/// A field of a case that is a text.
fn text<'c>(case: &'c Value, key: &str) -> &'c str {
    case[key]
        .as_str()
        .unwrap_or_else(|| panic!("a case's {key} is a text: {case}"))
}

#[test]
fn a_text_is_printed_in_its_one_escaped_form() {
    let cases = cases(STRING_ESCAPE);
    assert!(cases.len() >= 8, "the table lost cases: {}", cases.len());
    for case in &cases {
        let (name, written) = (text(case, "name"), text(case, "text"));
        let expected = format!("\"{}\"", text(case, "escaped"));
        assert_eq!(
            printed(&plan_of(Site::Text), written.show()),
            expected,
            "{name}"
        );
        let held = SceString::<64, Inline>::from_text(written).expect("64 bytes hold the text");
        assert_eq!(
            printed(&plan_of(Site::Text), held.show()),
            expected,
            "{name}"
        );
    }
}

#[test]
fn a_float64_is_printed_by_ecmascripts_notation() {
    let cases = cases(REAL_TEXT);
    assert!(cases.len() >= 40, "the table lost cases: {}", cases.len());
    for case in &cases {
        let bits = u64::from_str_radix(text(case, "bits"), 16).expect("sixteen hex digits");
        let value = f64::from_bits(bits);
        // The table's negative zero is `_event.data`'s `0`; a text codec's is `-0`.
        let expected = if bits == (-0.0_f64).to_bits() {
            "-0"
        } else {
            text(case, "text")
        };
        assert_eq!(
            printed(&plan_of(Site::Float64), value.show()),
            expected,
            "{}",
            text(case, "name")
        );
    }
}

#[test]
fn a_float32_is_printed_by_its_own_shortest_digits() {
    let cases = cases(FLOAT32_TEXT);
    assert!(cases.len() >= 30, "the table lost cases: {}", cases.len());
    for case in &cases {
        let bits = u32::from_str_radix(text(case, "bits"), 16).expect("eight hex digits");
        let value = f32::from_bits(bits);
        let expected = if bits == (-0.0_f32).to_bits() {
            "-0"
        } else {
            text(case, "text")
        };
        assert_eq!(
            printed(&plan_of(Site::Float32), value.show()),
            expected,
            "{}",
            text(case, "name")
        );
    }
}

/// A text codec keeps a negative zero apart from zero (docs/adr/0163, D8;
/// docs/adr/0101), where the shared tables, which state `_event.data`'s
/// spelling, write either zero `0`.
#[test]
fn a_negative_zero_is_printed_as_minus_zero() {
    assert_eq!(printed(&plan_of(Site::Float32), (-0.0_f32).show()), "-0");
    assert_eq!(printed(&plan_of(Site::Float64), (-0.0_f64).show()), "-0");
    assert_eq!(printed(&plan_of(Site::Float32), 0.0_f32.show()), "0");
    assert_eq!(printed(&plan_of(Site::Float64), 0.0_f64.show()), "0");
}

// ── The key-order table, as typed values ─────────────────────────────────────

/// A value of the key-order table as a typed value holds it: a whole number, a
/// text, a record of its fields in declared order, or a list.
enum Typed {
    Number(u64),
    Text(String),
    Record(Vec<Typed>),
    List(Vec<Typed>),
}

impl Show for Typed {
    fn show(&self) -> Shown<'_> {
        match self {
            Typed::Number(number) => Shown::Unsigned(*number),
            Typed::Text(text) => Shown::Text(text),
            Typed::Record(_) => Shown::Record(self),
            Typed::List(_) => Shown::List(self),
        }
    }
}

impl Present for Typed {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        match self {
            Typed::Record(fields) => fields.get(position).map(Show::show),
            _ => None,
        }
    }
}

impl PresentList for Typed {
    fn count(&self) -> usize {
        match self {
            Typed::List(items) => items.len(),
            _ => 0,
        }
    }

    fn at(&self, index: usize) -> Option<Shown<'_>> {
        match self {
            Typed::List(items) => items.get(index).map(Show::show),
            _ => None,
        }
    }
}

fn leak<T>(value: T) -> &'static T {
    Box::leak(Box::new(value))
}

/// The site and the typed value a value of the table is, or `None` for one no
/// type holds: a value other than a whole number, a text, an object and a list,
/// a list of no element or of elements of more than one type, and a record
/// that names a field twice.
fn typed(value: &Value) -> Option<(Site, Typed)> {
    match value {
        Value::Number(number) => Some((Site::Number, Typed::Number(number.as_u64()?))),
        Value::String(text) => Some((Site::Text, Typed::Text(text.clone()))),
        // The reader gives an object's members in the order of their keys; the
        // record declares them in the reverse of it, so no member is declared
        // where the printer writes it.
        Value::Object(members) => record(members.iter().rev().map(|(k, v)| (k.as_str(), v))),
        Value::Array(items) => {
            let mut elem: Option<Site> = None;
            let mut list = Vec::new();
            for item in items {
                let (site, value) = typed(item)?;
                if elem.is_some_and(|held| held != site) {
                    return None;
                }
                elem = Some(site);
                list.push(value);
            }
            Some((Site::List(leak(elem?)), Typed::List(list)))
        }
        _ => None,
    }
}

/// The record of the fields `declared` names, in that order, and its plan: its
/// members in the order of the bytes of their names, each at its field's
/// declared position.
fn record<'v>(declared: impl Iterator<Item = (&'v str, &'v Value)>) -> Option<(Site, Typed)> {
    let mut members: Vec<Member> = Vec::new();
    let mut fields = Vec::new();
    for (position, (name, value)) in declared.enumerate() {
        if members.iter().any(|member| member.name == name) {
            return None;
        }
        let (site, field) = typed(value)?;
        members.push(Member {
            name: Box::leak(name.to_owned().into_boxed_str()),
            slot: Slot::Field(position, site),
        });
        fields.push(field);
    }
    members.sort_by(|a, b| a.name.as_bytes().cmp(b.name.as_bytes()));
    let plan = leak(RecordPlan {
        members: Box::leak(members.into_boxed_slice()),
    });
    Some((Site::Record(plan), Typed::Record(fields)))
}

#[test]
fn an_objects_members_are_printed_in_the_order_of_the_bytes_of_their_names() {
    let mut printed_cases = 0;
    for case in cases(OBJECT_KEY_ORDER) {
        let params = case["params"].as_array().expect("a case's params");
        let declared: Vec<(&str, &Value)> = params
            .iter()
            .map(|param| (param[0].as_str().expect("a param's name"), &param[1]))
            .collect();
        // A name that repeats and an array of objects of two shapes are a
        // parameter list's, which no record type holds.
        let Some((site, value)) = record(declared.into_iter()) else {
            continue;
        };
        assert_eq!(
            printed(&plan_of(site), value.show()),
            text(&case, "data"),
            "{}",
            text(&case, "name")
        );
        printed_cases += 1;
    }
    assert!(
        printed_cases >= 10,
        "the table gave only {printed_cases} record(s)"
    );
}

// ── A type of every site, as the generator prints it ─────────────────────────

/// `level`'s enum.
#[derive(Clone, Copy)]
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

/// The record the union's case `pt` holds.
struct Point {
    x: i16,
}

impl Present for Point {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        match position {
            0 => Some(self.x.show()),
            _ => None,
        }
    }
}

/// A union under the tag `kind`: `dot`, which holds nothing, and `pt`.
enum Shape {
    Dot,
    Pt(Point),
}

impl PresentUnion for Shape {
    fn case(&self) -> usize {
        match self {
            Shape::Dot => 0,
            Shape::Pt(_) => 1,
        }
    }

    fn record(&self) -> Option<&dyn Present> {
        match self {
            Shape::Dot => None,
            Shape::Pt(point) => Some(point),
        }
    }
}

impl Show for Shape {
    fn show(&self) -> Shown<'_> {
        Shown::Union(self)
    }
}

/// A record of one field of each kind but a float, declared in an order that is
/// not the bytes' of their names.
struct Sample {
    id: u8,
    big: i64,
    name: SceString<2, Inline>,
    flag: bool,
    due: Option<u16>,
    small: BoundedList<i8, 2, Inline>,
    shape: Shape,
    level: Level,
}

impl Present for Sample {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        Some(match position {
            0 => self.id.show(),
            1 => self.big.show(),
            2 => self.name.show(),
            3 => self.flag.show(),
            4 => self.due.show(),
            5 => self.small.show(),
            6 => self.shape.show(),
            7 => self.level.show(),
            _ => return None,
        })
    }
}

impl Show for Sample {
    fn show(&self) -> Shown<'_> {
        Shown::Record(self)
    }
}

static SHAPE: UnionPlan = UnionPlan {
    cases: &[
        CasePlan {
            variant: "dot",
            members: &[Member {
                name: "kind",
                slot: Slot::Tag,
            }],
        },
        CasePlan {
            variant: "pt",
            members: &[
                Member {
                    name: "kind",
                    slot: Slot::Tag,
                },
                Member {
                    name: "x",
                    slot: Slot::Field(0, Site::Number),
                },
            ],
        },
    ],
};

static SAMPLE: RecordPlan = RecordPlan {
    members: &[
        Member {
            name: "big",
            slot: Slot::Field(1, Site::Digits),
        },
        Member {
            name: "due",
            slot: Slot::Field(4, Site::Optional(&Site::Number)),
        },
        Member {
            name: "flag",
            slot: Slot::Field(3, Site::Bool),
        },
        Member {
            name: "id",
            slot: Slot::Field(0, Site::Number),
        },
        Member {
            name: "level",
            slot: Slot::Field(7, Site::Name),
        },
        Member {
            name: "name",
            slot: Slot::Field(2, Site::Text),
        },
        Member {
            name: "shape",
            slot: Slot::Field(6, Site::Union(&SHAPE)),
        },
        Member {
            name: "small",
            slot: Slot::Field(5, Site::List(&Site::Number)),
        },
    ],
};

/// `J` of the sample's type, as the build sums it: the braces and seven commas;
/// each key quoted with its colon; `id` 3, `big` 22 (quoted, a sign and nineteen
/// digits), `name` 14 (each byte at its worst escape), `flag` 5, `due` 5,
/// `small` 11, `shape` 24 (`pt`'s object) and `level` 10.
const MAX_TEXT: usize = 158;

static SAMPLE_PLAN: Plan = Plan {
    root: Site::Record(&SAMPLE),
    max_text: MAX_TEXT,
    depth: 2,
};

/// The largest value of the sample's type: each field at its longest text.
fn largest() -> Sample {
    Sample {
        id: u8::MAX,
        big: i64::MIN,
        name: SceString::from_text("\x01\x02").expect("two bytes"),
        flag: false,
        due: Some(u16::MAX),
        small: BoundedList::from_slice(&[i8::MIN, i8::MIN]).expect("two elements"),
        shape: Shape::Pt(Point { x: i16::MIN }),
        level: Level::Critical,
    }
}

const LARGEST: &str = concat!(
    r#"{"big":"-9223372036854775808","due":65535,"flag":false,"id":255,"#,
    r#""level":"critical","name":"\u0001\u0002","shape":{"kind":"pt","x":-32768},"#,
    r#""small":[-128,-128]}"#
);

#[test]
fn the_largest_value_is_printed_in_exactly_max_text_bytes() {
    let sample = largest();
    let mut steps = [Step::Index(0); 2];
    let mut place = SceString::<MAX_TEXT, Inline>::new();
    print_into(&SAMPLE_PLAN, sample.show(), &mut steps, &mut place).expect("it fits");
    assert_eq!(place.as_str(), LARGEST);
    assert_eq!(place.as_str().len(), SAMPLE_PLAN.max_text);
    // The type holds no float, so its print is total: the form the build calls
    // where no refusal can happen.
    let mut total = SceString::<MAX_TEXT, Inline>::from_text("before").expect("six bytes");
    print_total(&SAMPLE_PLAN, sample.show(), &mut total);
    assert_eq!(total.as_str(), LARGEST);
}

#[test]
fn a_text_one_byte_past_its_place_is_refused_before_a_byte_is_written() {
    let sample = largest();
    let mut steps = [Step::Index(0); 2];
    let mut place = SceString::<{ MAX_TEXT - 1 }, Inline>::from_text("before").expect("six bytes");
    let refusal = print_into(&SAMPLE_PLAN, sample.show(), &mut steps, &mut place)
        .expect_err("one byte short");
    assert_eq!(refusal.code(), PrintCode::TooLong);
    assert_eq!(refusal.bound(), Some(MAX_TEXT - 1));
    assert!(refusal.place().is_empty(), "the whole value");
    assert_eq!(refusal.pointer::<16, Inline>().as_str(), "");
    assert_eq!(place.as_str(), "before");
}

#[test]
fn a_value_short_of_the_largest_is_printed_in_its_own_length() {
    let sample = Sample {
        id: 0,
        big: 0,
        name: SceString::new(),
        flag: true,
        due: None,
        small: BoundedList::new(),
        shape: Shape::Dot,
        level: Level::Low,
    };
    let mut steps = [Step::Index(0); 2];
    let mut place = SceString::<MAX_TEXT, Inline>::from_text("a longer text before").expect("fits");
    print_into(&SAMPLE_PLAN, sample.show(), &mut steps, &mut place).expect("it fits");
    assert_eq!(
        place.as_str(),
        r#"{"big":"0","due":null,"flag":true,"id":0,"level":"low","name":"","shape":{"kind":"dot"},"small":[]}"#
    );
}

#[test]
fn a_byte_string_and_a_decimal_are_printed_as_their_texts() {
    let bytes = [0x00_u8, b'A', b'"', 0xE9, 0xFF];
    let expected = "\"\\u0000A\\\"\u{e9}\u{ff}\"";
    assert_eq!(printed(&plan_of(Site::Bytes), bytes[..].show()), expected);
    let held = SceBytes::<8, Inline>::from_slice(&bytes).expect("eight bytes hold five");
    assert_eq!(printed(&plan_of(Site::Bytes), held.show()), expected);
    let decimal: Decimal32<5, 2> = "-123.45".parse().expect("a canonical text");
    assert_eq!(
        printed(&plan_of(Site::Decimal), decimal.show()),
        "\"-123.45\""
    );
}

// ── A float that is not finite ───────────────────────────────────────────────

struct Inner {
    r: f64,
}

impl Present for Inner {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        match position {
            0 => Some(self.r.show()),
            _ => None,
        }
    }
}

impl Show for Inner {
    fn show(&self) -> Shown<'_> {
        Shown::Record(self)
    }
}

/// A record of floats at three depths, one under a name a pointer escapes.
struct Probe {
    odd: Option<f64>,
    a: BoundedList<f32, 3, Inline>,
    z: Inner,
}

impl Present for Probe {
    fn member(&self, position: usize) -> Option<Shown<'_>> {
        Some(match position {
            0 => self.odd.show(),
            1 => self.a.show(),
            2 => self.z.show(),
            _ => return None,
        })
    }
}

impl Show for Probe {
    fn show(&self) -> Shown<'_> {
        Shown::Record(self)
    }
}

static INNER: RecordPlan = RecordPlan {
    members: &[Member {
        name: "r",
        slot: Slot::Field(0, Site::Float64),
    }],
};

static PROBE: RecordPlan = RecordPlan {
    members: &[
        Member {
            name: "a",
            slot: Slot::Field(1, Site::List(&Site::Float32)),
        },
        Member {
            name: "x~/y",
            slot: Slot::Field(0, Site::Optional(&Site::Float64)),
        },
        Member {
            name: "z",
            slot: Slot::Field(2, Site::Record(&INNER)),
        },
    ],
};

/// `J` of the probe's type, as the build sums it: the braces and two commas,
/// `a` 4 + 79 (three floats at 25 and two commas in brackets), `x~/y` 7 + 25 and
/// `z` 4 + 31.
static PROBE_PLAN: Plan = Plan {
    root: Site::Record(&PROBE),
    max_text: 154,
    depth: 2,
};

fn probe() -> Probe {
    Probe {
        odd: Some(0.5),
        a: BoundedList::from_slice(&[1.0, 2.5, -0.0]).expect("three elements"),
        z: Inner { r: 1e21 },
    }
}

#[test]
fn a_finite_float_is_printed_at_every_depth() {
    let mut steps = [Step::Index(0); 2];
    let mut place = SceString::<160, Inline>::new();
    print_into(&PROBE_PLAN, probe().show(), &mut steps, &mut place).expect("finite");
    assert_eq!(
        place.as_str(),
        r#"{"a":[1,2.5,-0],"x~/y":0.5,"z":{"r":1e+21}}"#
    );
}

#[test]
fn a_float_that_is_not_finite_is_refused_at_its_place() {
    let mut in_list = probe();
    in_list.a = BoundedList::from_slice(&[1.0, 2.0, f32::NAN]).expect("three elements");
    let mut escaped = probe();
    escaped.odd = Some(f64::INFINITY);
    let mut nested = probe();
    nested.z.r = f64::NEG_INFINITY;
    for (value, steps_to, pointer) in [
        (
            in_list,
            [Step::Member("a"), Step::Index(2)].as_slice(),
            "/a/2",
        ),
        (escaped, [Step::Member("x~/y")].as_slice(), "/x~0~1y"),
        (
            nested,
            [Step::Member("z"), Step::Member("r")].as_slice(),
            "/z/r",
        ),
    ] {
        let mut steps = [Step::Index(0); 2];
        let mut place = SceString::<160, Inline>::from_text("before").expect("six bytes");
        let refusal = print_into(&PROBE_PLAN, value.show(), &mut steps, &mut place)
            .expect_err("a float that is not finite");
        assert_eq!(refusal.code(), PrintCode::NotInLanguage, "{pointer}");
        assert_eq!(refusal.place(), steps_to, "{pointer}");
        assert_eq!(refusal.bound(), None, "{pointer}");
        assert_eq!(refusal.pointer::<16, Inline>().as_str(), pointer);
        assert_eq!(
            place.as_str(),
            "before",
            "{pointer}: the place is as it was"
        );
    }
}

#[test]
fn a_pointer_is_cut_at_a_whole_token() {
    let mut value = probe();
    value.a = BoundedList::from_slice(&[f32::NAN]).expect("one element");
    let mut steps = [Step::Index(0); 2];
    let mut place = SceString::<160, Inline>::new();
    let refusal =
        print_into(&PROBE_PLAN, value.show(), &mut steps, &mut place).expect_err("not finite");
    assert_eq!(refusal.pointer::<4, Inline>().as_str(), "/a/0");
    assert_eq!(refusal.pointer::<3, Inline>().as_str(), "/a");
}

#[test]
#[should_panic(expected = "disagrees with the JSON plan")]
fn a_total_print_that_refuses_is_a_defect_of_the_generator() {
    let mut value = probe();
    value.z.r = f64::NAN;
    let mut place = SceString::<160, Inline>::new();
    print_total(&PROBE_PLAN, value.show(), &mut place);
}

#[test]
#[should_panic(expected = "disagrees with the JSON plan")]
fn a_presenter_that_lacks_a_position_its_plan_names_is_a_defect_of_the_generator() {
    static WIDER: RecordPlan = RecordPlan {
        members: &[Member {
            name: "x",
            slot: Slot::Field(1, Site::Number),
        }],
    };
    let point = Point { x: 1 };
    let mut place = SceString::<16, Inline>::new();
    print_total(
        &Plan {
            root: Site::Record(&WIDER),
            max_text: 16,
            depth: 1,
        },
        Shown::Record(&point),
        &mut place,
    );
}

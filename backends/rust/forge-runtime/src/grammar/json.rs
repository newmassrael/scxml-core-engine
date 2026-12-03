// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A value printed as the JSON text of its type (docs/adr/0185, D3; docs/adr/0163,
//! D8): one walker over the type's binding plan, `no_std` and with no heap,
//! writing through [`sce_json_text::Sink`].
//!
//! The plan is `'static` tables the generator prints from the build's fold of the
//! type (`json_binding`, `sce-build/src/forge/value_type.rs`): per place its
//! [`Site`], per record its members in the order of the UTF-8 bytes of their
//! names (ARCHITECTURE.md, "JSON Object Key Order"), and per union its cases,
//! each with its tag among its members. A value shows itself to the walker
//! ([`Show`]); the site decides the spelling, so a `u64` shown at a
//! [`Site::Digits`] place is quoted and a `u32` at a [`Site::Number`] place is
//! not.
//!
//! [`print_into`] measures the text first and writes it only when it fits its
//! place and holds no float that is not finite, so a refused print leaves the
//! place as it was and the cost stays linear in the text. [`print_total`] is the
//! form the build calls where neither refusal can happen.

use core::fmt::{self, Write as _};
use core::num::FpCategory;

use sce_json_text::{write_escaped, write_f32, write_f64, write_quoted, Measure, Sink};
use sce_portable_bytes::decimal::{Decimal128, Decimal32, Decimal64};
use sce_portable_bytes::{BoundedList, CapacityExceeded, ListStorage, SceString};

/// What one place of a value is written as.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Site {
    /// An integer of at most 32 bits, as its digits.
    Number,
    /// A 64-bit integer, as the quoted text of its digits.
    Digits,
    /// A `float32`, by its own shortest digits (docs/adr/0163, D9), a negative
    /// zero `-0` (D8).
    Float32,
    /// A `float64`, by ECMAScript's notation (ARCHITECTURE.md, "JSON Number
    /// Text"), a negative zero `-0` (docs/adr/0163, D8).
    Float64,
    /// `true` or `false`.
    Bool,
    /// A value of an enum, as its variant's quoted name.
    Name,
    /// A text, quoted and escaped.
    Text,
    /// A byte string, each byte the character of its number, quoted and
    /// escaped: the Latin-1 text a lift reads back byte for byte.
    Bytes,
    /// A decimal, as the quoted canonical text of its type (docs/adr/0162, D9).
    Decimal,
    /// An optional value: its element's text, or `null`.
    Optional(&'static Site),
    /// A list, each element written at the site given.
    List(&'static Site),
    /// A record, one object of its members.
    Record(&'static RecordPlan),
    /// A union, one object of its case's members, its tag among them.
    Union(&'static UnionPlan),
}

/// One member of an object: the key it is written under, and what stands there.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: &'static str,
    pub slot: Slot,
}

/// What a member of an object holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Slot {
    /// The field at this position in its record's declared order, written at
    /// the site given.
    Field(usize, Site),
    /// A union's tag: the variant name of its case, quoted.
    Tag,
}

/// A record's plan: its members in print order.
#[derive(Debug, PartialEq, Eq)]
pub struct RecordPlan {
    pub members: &'static [Member],
}

/// A case of a union: its variant's name, and the members its object is
/// written with, the tag among them, in print order.
#[derive(Debug, PartialEq, Eq)]
pub struct CasePlan {
    pub variant: &'static str,
    pub members: &'static [Member],
}

/// A union's plan: its cases in the declaration order of its tag's enum.
#[derive(Debug, PartialEq, Eq)]
pub struct UnionPlan {
    pub cases: &'static [CasePlan],
}

/// The plan of a type: its root site, the length of the largest text of a
/// value (`MAX_TEXT`, the build's `J(T)`), and the depth of its deepest
/// container, which is how many steps the longest pointer into a value holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Plan {
    pub root: Site,
    pub max_text: usize,
    pub depth: usize,
}

/// A value as the walker reads it: a scalar, or a view of a record, a union or a
/// list whose places it reads in turn.
#[derive(Clone, Copy)]
pub enum Shown<'a> {
    Unsigned(u64),
    Signed(i64),
    Float32(f32),
    Float64(f64),
    Bool(bool),
    /// An enum's value, by its variant's declared name.
    Name(&'static str),
    Text(&'a str),
    Bytes(&'a [u8]),
    /// A decimal, which its `Display` writes as its canonical text.
    Decimal(&'a dyn fmt::Display),
    /// An optional value that is absent.
    Absent,
    Record(&'a dyn Present),
    Union(&'a dyn PresentUnion),
    /// A list, or a byte string held as the list of its bytes.
    List(&'a dyn PresentList),
}

/// A value the walker can read.
pub trait Show {
    /// The value as the walker reads it.
    fn show(&self) -> Shown<'_>;
}

/// A record, read by the positions of its fields in its declared order.
pub trait Present {
    /// The field at `position`, or `None` for a position the record does not
    /// hold, which the walker takes for a table that disagrees with its plan.
    fn member(&self, position: usize) -> Option<Shown<'_>>;
}

/// A union, read as its case and that case's record.
pub trait PresentUnion {
    /// The case the value is, by its position in the declaration order of the
    /// tag's enum.
    fn case(&self) -> usize;
    /// The record the case holds, `None` for an empty case.
    fn record(&self) -> Option<&dyn Present>;
}

/// A list, read element by element.
pub trait PresentList {
    /// How many elements the list holds.
    fn count(&self) -> usize;
    /// The element at `index`, or `None` past the last.
    fn at(&self, index: usize) -> Option<Shown<'_>>;
}

macro_rules! show_unsigned {
    ($($t:ty),*) => {$(
        impl Show for $t {
            fn show(&self) -> Shown<'_> {
                Shown::Unsigned(u64::from(*self))
            }
        }
    )*};
}

macro_rules! show_signed {
    ($($t:ty),*) => {$(
        impl Show for $t {
            fn show(&self) -> Shown<'_> {
                Shown::Signed(i64::from(*self))
            }
        }
    )*};
}

show_unsigned!(u8, u16, u32, u64);
show_signed!(i8, i16, i32, i64);

impl Show for f32 {
    fn show(&self) -> Shown<'_> {
        Shown::Float32(*self)
    }
}

impl Show for f64 {
    fn show(&self) -> Shown<'_> {
        Shown::Float64(*self)
    }
}

impl Show for bool {
    fn show(&self) -> Shown<'_> {
        Shown::Bool(*self)
    }
}

impl Show for str {
    fn show(&self) -> Shown<'_> {
        Shown::Text(self)
    }
}

impl Show for [u8] {
    fn show(&self) -> Shown<'_> {
        Shown::Bytes(self)
    }
}

impl<const N: usize, S: ListStorage> Show for SceString<N, S> {
    fn show(&self) -> Shown<'_> {
        Shown::Text(self.as_str())
    }
}

impl<T: Show> Show for Option<T> {
    fn show(&self) -> Shown<'_> {
        match self {
            Some(value) => value.show(),
            None => Shown::Absent,
        }
    }
}

/// A list, and a byte string (`SceBytes`), which is the list of its bytes.
impl<T: Show, const N: usize, S: ListStorage> Show for BoundedList<T, N, S> {
    fn show(&self) -> Shown<'_> {
        Shown::List(self)
    }
}

impl<T: Show, const N: usize, S: ListStorage> PresentList for BoundedList<T, N, S> {
    fn count(&self) -> usize {
        self.as_slice().len()
    }

    fn at(&self, index: usize) -> Option<Shown<'_>> {
        self.as_slice().get(index).map(Show::show)
    }
}

impl<T: Show + ?Sized> Show for &T {
    fn show(&self) -> Shown<'_> {
        (**self).show()
    }
}

macro_rules! show_decimal {
    ($($t:ident),*) => {$(
        impl<const P: u8, const S: u8> Show for $t<P, S> {
            fn show(&self) -> Shown<'_> {
                Shown::Decimal(self)
            }
        }
    )*};
}

show_decimal!(Decimal32, Decimal64, Decimal128);

/// One step of the way into a value: a member's name or a list's index.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    Member(&'static str),
    Index(usize),
}

/// Why a print was refused, as the codes of `sce:std/lift/refusal_code.scxml`
/// name it (docs/adr/0185, D4).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PrintCode {
    /// A float that is not finite, which JSON has no spelling for
    /// (`notInLanguage`).
    NotInLanguage,
    /// A text longer than its place's bound (`tooLong`).
    TooLong,
}

/// A print refused: its code, the place in the value it names, and the bound a
/// text past it broke.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PrintRefusal<'s> {
    code: PrintCode,
    place: &'s [Step],
    bound: Option<usize>,
}

impl<'s> PrintRefusal<'s> {
    /// Why the print was refused.
    pub fn code(&self) -> PrintCode {
        self.code
    }

    /// The steps to the place refused: a float's place, or none for the whole
    /// value.
    pub fn place(&self) -> &'s [Step] {
        self.place
    }

    /// The bound a text past it broke: the place's, for [`PrintCode::TooLong`].
    pub fn bound(&self) -> Option<usize> {
        self.bound
    }

    /// The place as an RFC 6901 pointer, `~` written `~0` and `/` written `~1`,
    /// by whole tokens: a token that does not fit what is left of `P` ends it.
    /// The build holds `P` to the longest pointer to a float place the type
    /// declares, so every pointer fits.
    pub fn pointer<const P: usize, S: ListStorage>(&self) -> SceString<P, S> {
        let mut pointer = SceString::new();
        for step in self.place {
            let mut measure = Measure::new();
            write_token(&mut measure, *step).unwrap_or_else(|never| match never {});
            if pointer.as_str().len().saturating_add(measure.len()) > P {
                break;
            }
            if write_token(&mut Place(&mut pointer), *step).is_err() {
                break;
            }
        }
        pointer
    }
}

/// Print `value` as the JSON text of the type `plan` is of into `location`, or
/// refuse it: a float that is not finite is [`PrintCode::NotInLanguage`] at its
/// place, and a text longer than `N` is [`PrintCode::TooLong`] of the whole
/// value. The text is measured before a byte of it is written, so on a refusal
/// `location` is as it was; on success it holds the text alone. `steps` holds
/// the way to the place a refusal names, one step per level, at least
/// `plan.depth` of them.
///
/// # Panics
///
/// Where `steps` is shorter than the plan's depth or a value's presenter
/// disagrees with the plan: a defect of the generator that printed both, not a
/// value the caller could have made otherwise.
pub fn print_into<'s, const N: usize, S: ListStorage>(
    plan: &Plan,
    value: Shown<'_>,
    steps: &'s mut [Step],
    location: &mut SceString<N, S>,
) -> Result<(), PrintRefusal<'s>> {
    if steps.len() < plan.depth {
        disagrees();
    }
    let mut measure = Measure::new();
    match walk(&mut measure, steps, 0, plan.root, value) {
        Ok(()) => {}
        Err(Stop::NotFinite { depth }) => {
            let place: &'s [Step] = steps;
            return Err(PrintRefusal {
                code: PrintCode::NotInLanguage,
                place: &place[..depth.min(place.len())],
                bound: None,
            });
        }
        Err(Stop::Sink(never)) => match never {},
    }
    if measure.len() > N {
        return Err(PrintRefusal {
            code: PrintCode::TooLong,
            place: &[],
            bound: Some(N),
        });
    }
    *location = SceString::new();
    if walk(&mut Place(location), steps, 0, plan.root, value).is_err() {
        disagrees();
    }
    Ok(())
}

/// Print `value` into `location` where the build proved the print total: the
/// largest text of the type fits `N` and the type holds no float. `location`
/// holds the text alone after it.
///
/// # Panics
///
/// Where the plan's largest text does not fit `N`, or the print refuses the
/// value: the build calls this only where neither can happen, so either is a
/// defect of the generator, as [`print_into`]'s presenter that disagrees is.
pub fn print_total<const N: usize, S: ListStorage>(
    plan: &Plan,
    value: Shown<'_>,
    location: &mut SceString<N, S>,
) {
    if plan.max_text > N {
        disagrees();
    }
    *location = SceString::new();
    if walk(&mut Place(location), &mut [], 0, plan.root, value).is_err() {
        disagrees();
    }
}

/// The end of a print whose plan and value disagree.
#[cold]
#[inline(never)]
#[allow(
    clippy::panic,
    reason = "a presenter that disagrees with the plan printed beside it is a generator's defect, which no caller can answer"
)]
fn disagrees() -> ! {
    panic!("a value's presenter disagrees with the JSON plan of its type");
}

/// Why a walk stopped.
enum Stop<E> {
    /// The sink did not take a piece.
    Sink(E),
    /// A float that is not finite, at this depth: `steps[..depth]` is its place.
    NotFinite { depth: usize },
}

/// A text place as a sink: each piece appended, and one past its bound refused.
struct Place<'p, const N: usize, S: ListStorage>(&'p mut SceString<N, S>);

impl<const N: usize, S: ListStorage> Sink for Place<'_, N, S> {
    type Error = CapacityExceeded;

    fn put(&mut self, text: &str) -> Result<(), CapacityExceeded> {
        self.0.try_push_str(text)
    }
}

/// A sink as a formatter's writer, keeping the sink's error.
struct Through<'k, K: Sink + ?Sized> {
    sink: &'k mut K,
    kept: Option<K::Error>,
}

impl<K: Sink + ?Sized> fmt::Write for Through<'_, K> {
    fn write_str(&mut self, text: &str) -> fmt::Result {
        self.sink.put(text).map_err(|error| {
            self.kept = Some(error);
            fmt::Error
        })
    }
}

fn put<K: Sink + ?Sized>(sink: &mut K, text: &str) -> Result<(), Stop<K::Error>> {
    sink.put(text).map_err(Stop::Sink)
}

/// The digits of `magnitude`.
fn write_digits<K: Sink + ?Sized>(sink: &mut K, mut magnitude: u64) -> Result<(), K::Error> {
    let mut buffer = [0u8; 20];
    let mut at = buffer.len();
    loop {
        at -= 1;
        buffer[at] = b'0' + (magnitude % 10) as u8;
        magnitude /= 10;
        if magnitude == 0 {
            break;
        }
    }
    // Every byte written is an ASCII digit, so the default is never taken.
    sink.put(core::str::from_utf8(&buffer[at..]).unwrap_or_default())
}

/// An integer's digits, a minus sign before a negative one's.
fn write_integer<K: Sink + ?Sized>(sink: &mut K, shown: Shown<'_>) -> Result<(), Stop<K::Error>> {
    match shown {
        Shown::Unsigned(n) => write_digits(sink, n).map_err(Stop::Sink),
        Shown::Signed(n) => {
            if n < 0 {
                put(sink, "-")?;
            }
            write_digits(sink, n.unsigned_abs()).map_err(Stop::Sink)
        }
        _ => disagrees(),
    }
}

/// One byte of a byte string, as the character of its number, escaped.
fn write_byte<K: Sink + ?Sized>(sink: &mut K, byte: u8) -> Result<(), Stop<K::Error>> {
    let mut buffer = [0u8; 4];
    write_escaped(sink, char::from(byte).encode_utf8(&mut buffer)).map_err(Stop::Sink)
}

/// One reference token of a pointer, after its `/` (RFC 6901, section 3).
fn write_token<K: Sink + ?Sized>(sink: &mut K, step: Step) -> Result<(), K::Error> {
    sink.put("/")?;
    match step {
        Step::Index(index) => write_digits(sink, index as u64),
        Step::Member(name) => {
            let mut plain = 0;
            for (at, byte) in name.bytes().enumerate() {
                let escape = match byte {
                    b'~' => "~0",
                    b'/' => "~1",
                    _ => continue,
                };
                // `~` and `/` are ASCII, so each run ends on a character boundary.
                if plain < at {
                    sink.put(&name[plain..at])?;
                }
                sink.put(escape)?;
                plain = at + 1;
            }
            if plain < name.len() {
                sink.put(&name[plain..])?;
            }
            Ok(())
        }
    }
}

/// Keep `step` as the way out of the level `depth`, where `steps` has room.
fn record_step(steps: &mut [Step], depth: usize, step: Step) {
    if let Some(slot) = steps.get_mut(depth) {
        *slot = step;
    }
}

/// Write `value` at `site`, the value at the level `depth` of its print.
fn walk<K: Sink + ?Sized>(
    sink: &mut K,
    steps: &mut [Step],
    depth: usize,
    site: Site,
    value: Shown<'_>,
) -> Result<(), Stop<K::Error>> {
    match (site, value) {
        (Site::Number, Shown::Unsigned(_) | Shown::Signed(_)) => write_integer(sink, value),
        (Site::Digits, Shown::Unsigned(_) | Shown::Signed(_)) => {
            put(sink, "\"")?;
            write_integer(sink, value)?;
            put(sink, "\"")
        }
        (Site::Float32, Shown::Float32(real)) => match real.classify() {
            FpCategory::Nan | FpCategory::Infinite => Err(Stop::NotFinite { depth }),
            FpCategory::Zero if real.is_sign_negative() => put(sink, "-0"),
            _ => write_f32(sink, real).map_err(Stop::Sink),
        },
        (Site::Float64, Shown::Float64(real)) => match real.classify() {
            FpCategory::Nan | FpCategory::Infinite => Err(Stop::NotFinite { depth }),
            FpCategory::Zero if real.is_sign_negative() => put(sink, "-0"),
            _ => write_f64(sink, real).map_err(Stop::Sink),
        },
        (Site::Bool, Shown::Bool(truth)) => put(sink, if truth { "true" } else { "false" }),
        (Site::Name, Shown::Name(name)) => write_quoted(sink, name).map_err(Stop::Sink),
        (Site::Text, Shown::Text(text)) => write_quoted(sink, text).map_err(Stop::Sink),
        (Site::Bytes, Shown::Bytes(bytes)) => {
            put(sink, "\"")?;
            for &byte in bytes {
                write_byte(sink, byte)?;
            }
            put(sink, "\"")
        }
        (Site::Bytes, Shown::List(bytes)) => {
            put(sink, "\"")?;
            for index in 0..bytes.count() {
                let Some(Shown::Unsigned(byte)) = bytes.at(index) else {
                    disagrees();
                };
                let Ok(byte) = u8::try_from(byte) else {
                    disagrees();
                };
                write_byte(sink, byte)?;
            }
            put(sink, "\"")
        }
        (Site::Decimal, Shown::Decimal(decimal)) => {
            put(sink, "\"")?;
            let mut through = Through {
                sink: &mut *sink,
                kept: None,
            };
            if write!(through, "{decimal}").is_err() {
                return match through.kept {
                    Some(error) => Err(Stop::Sink(error)),
                    None => disagrees(),
                };
            }
            put(sink, "\"")
        }
        (Site::Optional(_), Shown::Absent) => put(sink, "null"),
        (Site::Optional(elem), _) => walk(sink, steps, depth, *elem, value),
        (Site::List(elem), Shown::List(list)) => {
            put(sink, "[")?;
            for index in 0..list.count() {
                if index > 0 {
                    put(sink, ",")?;
                }
                let Some(shown) = list.at(index) else {
                    disagrees();
                };
                record_step(steps, depth, Step::Index(index));
                walk(sink, steps, depth + 1, *elem, shown)?;
            }
            put(sink, "]")
        }
        (Site::Record(plan), Shown::Record(record)) => {
            put(sink, "{")?;
            for (written, member) in plan.members.iter().enumerate() {
                if written > 0 {
                    put(sink, ",")?;
                }
                write_quoted(sink, member.name).map_err(Stop::Sink)?;
                put(sink, ":")?;
                let Slot::Field(position, field) = member.slot else {
                    disagrees();
                };
                let Some(shown) = record.member(position) else {
                    disagrees();
                };
                record_step(steps, depth, Step::Member(member.name));
                walk(sink, steps, depth + 1, field, shown)?;
            }
            put(sink, "}")
        }
        (Site::Union(plan), Shown::Union(union)) => {
            let Some(case) = plan.cases.get(union.case()) else {
                disagrees();
            };
            let record = union.record();
            put(sink, "{")?;
            for (written, member) in case.members.iter().enumerate() {
                if written > 0 {
                    put(sink, ",")?;
                }
                write_quoted(sink, member.name).map_err(Stop::Sink)?;
                put(sink, ":")?;
                match member.slot {
                    Slot::Tag => write_quoted(sink, case.variant).map_err(Stop::Sink)?,
                    Slot::Field(position, field) => {
                        let Some(shown) = record.and_then(|record| record.member(position)) else {
                            disagrees();
                        };
                        record_step(steps, depth, Step::Member(member.name));
                        walk(sink, steps, depth + 1, field, shown)?;
                    }
                }
            }
            put(sink, "}")
        }
        _ => disagrees(),
    }
}

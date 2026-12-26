// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The module parameters of a test run (docs/SCE_TEST_PROFILE.md §11.5, §11.8;
//! ETSI ES 201 873-1 §8.2): the value a suite gives each, which every component
//! that declares a module parameter of that id reads into its variable before
//! its machine starts.
//!
//! The generated table of a suite declares each module parameter with its type
//! ([`ModuleParameter`]). A value comes from the table, as the default, or from
//! whoever runs the suite ([`GivenValues`]), in the canonical form the test log
//! writes a value of its type in (docs/SCE_TEST_PROFILE.md §12.5) or as the
//! literal a command line holds (§11.4). Either is judged whole by the declared
//! type before any test case runs (docs/adr/0247, D4): its form, its range, its
//! bound and its variant.
//!
//! What a run hands its components is then held as the one JSON value model a
//! saved state is made of ([`crate::json::Value`]), the value
//! [`crate::saved_state::SavedValue::to_saved`] writes of the declared type,
//! which a component reads into its variable by
//! [`crate::saved_state::SavedValue::from_saved`], as it reads a restored one.

use std::collections::BTreeMap;
use std::fmt;

use super::canonical;
use super::from_canonical::upper_hex;
use super::refusal::{Misfit, Refusal, ValueMisfit};
use crate::json::Value;
use crate::saved_state::{bytes_to_saved, SavedValue, StateRefusal};

/// A module parameter's value: the saved form of a value of its declared type.
pub type ModuleParameterValue = Value;

/// The module parameters a run hands its components, by id: the value of each
/// the suite declares that has one, given or its default, as the component
/// that reads it reads it (-1 §8.2.1). What a suite is run with makes them
/// ([`super::Suite::judged`]). What a map hands the system adapter with a
/// system port is held so too, by the names the port's type declares
/// ([`super::TestBedPort::values`]).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct ModuleParameters {
    values: BTreeMap<String, ModuleParameterValue>,
}

impl ModuleParameters {
    /// Gives the module parameter `id` the value `value`, in place of any it had.
    pub fn set(&mut self, id: impl Into<String>, value: ModuleParameterValue) {
        self.values.insert(id.into(), value);
    }

    /// Whether the module parameter `id` has a value.
    pub fn has(&self, id: &str) -> bool {
        self.values.contains_key(id)
    }

    /// The value of the module parameter `id`; refused, naming it, when it has
    /// none, since no value is made up in its place.
    pub fn of(&self, id: &str) -> Result<&ModuleParameterValue, StateRefusal> {
        self.values.get(id).ok_or_else(|| {
            StateRefusal::new(format!("no value is given for the module parameter '{id}'"))
        })
    }

    /// Every module parameter that has a value, by id.
    pub fn values(&self) -> &BTreeMap<String, ModuleParameterValue> {
        &self.values
    }
}

/// The names alone, as of what was given ([`GivenValues`]): a system adapter is
/// handed values too, a secret among them.
impl fmt::Debug for ModuleParameters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        names_alone(f, "ModuleParameters", self.values.keys())
    }
}

/// Writes the names `names` of what the structure `structure` holds and says
/// that it holds more: a value may be a secret (docs/adr/0247, D4), and what is
/// printed to find a fault is kept.
fn names_alone<'n>(
    f: &mut fmt::Formatter<'_>,
    structure: &str,
    names: impl Iterator<Item = &'n String>,
) -> fmt::Result {
    f.debug_struct(structure)
        .field("names", &names.collect::<Vec<_>>())
        .finish_non_exhaustive()
}

/// An integer type of the profile (docs/SCE_TEST_PROFILE.md §8.1).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntegerType {
    /// `int8`.
    Int8,
    /// `int16`.
    Int16,
    /// `int32`.
    Int32,
    /// `int64`.
    Int64,
    /// `uint8`.
    Uint8,
    /// `uint16`.
    Uint16,
    /// `uint32`.
    Uint32,
    /// `uint64`.
    Uint64,
}

/// The integer `number` of the Rust type `T` as the saved value of its type;
/// none where the type does not hold it.
fn saved<T: TryFrom<i128> + SavedValue>(number: i128) -> Option<Value> {
    T::try_from(number).ok().map(|held| held.to_saved())
}

impl IntegerType {
    /// The type's name in a document.
    pub fn name(self) -> &'static str {
        match self {
            IntegerType::Int8 => "int8",
            IntegerType::Int16 => "int16",
            IntegerType::Int32 => "int32",
            IntegerType::Int64 => "int64",
            IntegerType::Uint8 => "uint8",
            IntegerType::Uint16 => "uint16",
            IntegerType::Uint32 => "uint32",
            IntegerType::Uint64 => "uint64",
        }
    }

    /// The least and the greatest value of the type.
    pub fn range(self) -> (i128, i128) {
        match self {
            IntegerType::Int8 => (i8::MIN.into(), i8::MAX.into()),
            IntegerType::Int16 => (i16::MIN.into(), i16::MAX.into()),
            IntegerType::Int32 => (i32::MIN.into(), i32::MAX.into()),
            IntegerType::Int64 => (i64::MIN.into(), i64::MAX.into()),
            IntegerType::Uint8 => (u8::MIN.into(), u8::MAX.into()),
            IntegerType::Uint16 => (u16::MIN.into(), u16::MAX.into()),
            IntegerType::Uint32 => (u32::MIN.into(), u32::MAX.into()),
            IntegerType::Uint64 => (u64::MIN.into(), u64::MAX.into()),
        }
    }

    /// `number` as the saved value of the type; none where it is out of range.
    fn saved(self, number: i128) -> Option<Value> {
        match self {
            IntegerType::Int8 => saved::<i8>(number),
            IntegerType::Int16 => saved::<i16>(number),
            IntegerType::Int32 => saved::<i32>(number),
            IntegerType::Int64 => saved::<i64>(number),
            IntegerType::Uint8 => saved::<u8>(number),
            IntegerType::Uint16 => saved::<u16>(number),
            IntegerType::Uint32 => saved::<u32>(number),
            IntegerType::Uint64 => saved::<u64>(number),
        }
    }
}

/// The type of a module parameter (docs/SCE_TEST_PROFILE.md §11.8), with what a
/// value of it is held to.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ModuleParameterType {
    /// `bool`.
    Bool,
    /// An integer.
    Integer(IntegerType),
    /// `string[N]`: a text of at most `bound` bytes of UTF-8.
    Text {
        /// The most bytes of UTF-8 a value has.
        bound: usize,
    },
    /// `bytes[N]`: a byte string of at most `bound` octets.
    Bytes {
        /// The most octets a value has.
        bound: usize,
    },
    /// A value of an enum.
    Enum {
        /// The enum's name, its document's.
        name: String,
        /// The names of its variants, in the order its document declares them.
        variants: Vec<String>,
    },
}

/// Why a value is none of its type, and what the type takes.
struct Unfit {
    misfit: ValueMisfit,
    detail: String,
}

impl Unfit {
    fn new(misfit: ValueMisfit, detail: impl Into<String>) -> Self {
        Unfit {
            misfit,
            detail: detail.into(),
        }
    }
}

/// `name` after the indefinite article it takes.
fn one(name: &str) -> String {
    let article = if name.starts_with(['a', 'e', 'i', 'o']) {
        "an"
    } else {
        "a"
    };
    format!("{article} {name}")
}

/// Whether `text` spells an integer as the canonical form writes one: a minus
/// or none and decimal digits, with no leading zero and never `-0`.
fn spells_an_integer(text: &str) -> bool {
    let digits = text.strip_prefix('-').unwrap_or(text);
    if digits == "0" {
        return !text.starts_with('-');
    }
    !digits.is_empty() && !digits.starts_with('0') && digits.bytes().all(|d| d.is_ascii_digit())
}

impl ModuleParameterType {
    /// The value of the type `canonical` is, in the canonical form
    /// (docs/SCE_TEST_PROFILE.md §12.5), as the saved value a component reads;
    /// or why it is none. The one judgement of a value, whoever gives it.
    fn read(&self, canonical: &Value) -> Result<ModuleParameterValue, Unfit> {
        match self {
            ModuleParameterType::Bool => match canonical {
                Value::Bool(held) => Ok(Value::Bool(*held)),
                _ => Err(Unfit::new(
                    ValueMisfit::WrongForm,
                    "a bool is a truth value, true or false",
                )),
            },
            ModuleParameterType::Integer(integer) => {
                let digits = match canonical {
                    Value::Text(digits) if spells_an_integer(digits) => digits,
                    _ => {
                        return Err(Unfit::new(
                            ValueMisfit::WrongForm,
                            format!("{} is the text of its decimal digits", one(integer.name())),
                        ))
                    }
                };
                // Digits past what an `i128` holds are past every type of the
                // profile too, on the side their sign says.
                let number: Option<i128> = digits.parse().ok();
                number
                    .and_then(|number| integer.saved(number))
                    .ok_or_else(|| {
                        let (least, most) = integer.range();
                        Unfit::new(
                            ValueMisfit::OutOfRange,
                            if digits.starts_with('-') {
                                format!("{} is at least {least}", one(integer.name()))
                            } else {
                                format!("{} is at most {most}", one(integer.name()))
                            },
                        )
                    })
            }
            ModuleParameterType::Text { bound } => match canonical {
                Value::Text(text) if text.len() > *bound => Err(Unfit::new(
                    ValueMisfit::TooLong,
                    format!("a string[{bound}] holds at most {bound} bytes of UTF-8"),
                )),
                Value::Text(text) => Ok(Value::Text(text.clone())),
                _ => Err(Unfit::new(
                    ValueMisfit::WrongForm,
                    format!("a string[{bound}] is a text"),
                )),
            },
            ModuleParameterType::Bytes { bound } => {
                let octets = match canonical {
                    Value::Text(hex) => upper_hex(hex),
                    _ => None,
                };
                let octets = octets.ok_or_else(|| {
                    Unfit::new(
                        ValueMisfit::WrongForm,
                        "octets are written as pairs of upper-case hex digits",
                    )
                })?;
                if octets.len() > *bound {
                    return Err(Unfit::new(
                        ValueMisfit::TooLong,
                        format!("a bytes[{bound}] holds at most {bound} octets"),
                    ));
                }
                Ok(bytes_to_saved(&octets))
            }
            ModuleParameterType::Enum { name, variants } => match canonical {
                Value::Text(variant) if variants.contains(variant) => {
                    Ok(Value::Text(variant.clone()))
                }
                Value::Text(_) => Err(Unfit::new(
                    ValueMisfit::NoSuchVariant,
                    format!("{} is one of {}", one(name), variants.join(", ")),
                )),
                _ => Err(Unfit::new(
                    ValueMisfit::WrongForm,
                    format!("{} is the name of its variant", one(name)),
                )),
            },
        }
    }

    /// The value `literal` spells on a command line, a literal of
    /// docs/SCE_TEST_PROFILE.md §11.4, in the canonical form: the hex digits of
    /// a byte string in upper case and a truth value as one; every other text
    /// is what the form writes of it, and one that is no value of the type is
    /// none in the form either.
    fn canonical_of(&self, literal: &str) -> Value {
        match self {
            ModuleParameterType::Bool => match literal {
                "true" => canonical::boolean(true),
                "false" => canonical::boolean(false),
                _ => canonical::text(literal),
            },
            ModuleParameterType::Bytes { .. } => canonical::text(&literal.to_ascii_uppercase()),
            ModuleParameterType::Integer(_)
            | ModuleParameterType::Text { .. }
            | ModuleParameterType::Enum { .. } => canonical::text(literal),
        }
    }
}

/// A module parameter a suite declares (docs/SCE_TEST_PROFILE.md §11.8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ModuleParameter {
    /// Its id, which the components and whoever gives it a value name it by.
    pub id: String,
    /// Its type, which a value of it is judged by.
    pub parameter_type: ModuleParameterType,
    /// Its default, in the canonical form of its type; none where whoever runs
    /// a test case that reads it gives it one.
    pub default: Option<Value>,
    /// What its document says of it to the person who gives it a value
    /// (docs/adr/0247, D12); none where it says nothing.
    pub description: Option<String>,
    /// Whether its document declares the value a secret, which whoever asks for
    /// it neither shows as it is typed nor keeps in the clear. A secret has no
    /// default.
    pub secret: bool,
}

impl ModuleParameter {
    /// The value a run hands the components that read the parameter, as they
    /// read it: the one given where `given` has one, and its default where it
    /// has none; none where there is neither. Refused where the value does not
    /// belong to the parameter's type.
    pub(super) fn value(
        &self,
        given: &GivenValues,
    ) -> Result<Option<ModuleParameterValue>, Refusal> {
        let read = match (given.values.get(&self.id), &self.default) {
            (Some(Given::Canonical(value)), _) | (None, Some(value)) => {
                self.parameter_type.read(value)
            }
            (Some(Given::Literal(literal)), _) => self
                .parameter_type
                .read(&self.parameter_type.canonical_of(literal)),
            (None, None) => return Ok(None),
        };
        read.map(Some).map_err(|unfit| Refusal {
            name: self.id.clone(),
            misfit: Misfit::ModuleParameter(unfit.misfit),
            detail: unfit.detail,
        })
    }
}

/// A value as whoever runs a suite gives it.
#[derive(Clone, PartialEq, Eq)]
enum Given {
    /// In the canonical form of its type.
    Canonical(Value),
    /// A literal, as a command line holds one.
    Literal(String),
}

/// The values whoever runs a suite gives its module parameters, by id, each in
/// place of the parameter's default where it has one (-1 §8.2.1).
///
/// They are what was given and no more: the run judges them against the suite
/// before any test case runs, and refuses everything that does not fit at once
/// ([`super::Refusals`]).
#[derive(Clone, Default, PartialEq, Eq)]
pub struct GivenValues {
    values: BTreeMap<String, Given>,
}

impl GivenValues {
    /// Gives the module parameter `id` the value `canonical`, in the canonical
    /// form of its type (docs/SCE_TEST_PROFILE.md §12.5, [`super::canonical`]),
    /// in place of any it was given before.
    pub fn give(&mut self, id: impl Into<String>, canonical: Value) {
        self.values.insert(id.into(), Given::Canonical(canonical));
    }

    /// Gives the module parameter `id` the value the literal `literal` spells,
    /// as the `value` of a `<sce:module-parameter>` of its type writes one
    /// (§11.4), in place of any it was given before.
    pub fn give_literal(&mut self, id: impl Into<String>, literal: impl Into<String>) {
        self.values
            .insert(id.into(), Given::Literal(literal.into()));
    }

    /// Whether the module parameter `id` was given a value.
    pub fn has(&self, id: &str) -> bool {
        self.values.contains_key(id)
    }

    /// The ids of the module parameters that were given a value, by name.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.values.keys().map(String::as_str)
    }
}

/// The names alone.
impl fmt::Debug for GivenValues {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        names_alone(f, "GivenValues", self.values.keys())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The value `given` is of the type `ty`, or the misfit and the words of
    /// its refusal.
    fn read(ty: ModuleParameterType, given: Given) -> Result<Value, (ValueMisfit, String)> {
        let parameter = ModuleParameter {
            id: "p".to_string(),
            parameter_type: ty,
            default: None,
            description: None,
            secret: false,
        };
        let mut values = GivenValues::default();
        match given {
            Given::Canonical(value) => values.give("p", value),
            Given::Literal(literal) => values.give_literal("p", literal),
        }
        match parameter.value(&values) {
            Ok(value) => Ok(value.expect("a value is given")),
            Err(refusal) => {
                assert_eq!(refusal.name, "p");
                let Misfit::ModuleParameter(misfit) = refusal.misfit else {
                    panic!("a value is refused as a module parameter: {refusal}");
                };
                Err((misfit, refusal.detail))
            }
        }
    }

    fn canonically(ty: ModuleParameterType, value: Value) -> Result<Value, (ValueMisfit, String)> {
        read(ty, Given::Canonical(value))
    }

    fn literally(ty: ModuleParameterType, literal: &str) -> Result<Value, (ValueMisfit, String)> {
        read(ty, Given::Literal(literal.to_string()))
    }

    fn text(value: &str) -> Value {
        canonical::text(value)
    }

    fn mode() -> ModuleParameterType {
        ModuleParameterType::Enum {
            name: "device_mode".to_string(),
            variants: ["idle", "active"].map(str::to_string).to_vec(),
        }
    }

    const INTEGERS: [IntegerType; 8] = [
        IntegerType::Int8,
        IntegerType::Int16,
        IntegerType::Int32,
        IntegerType::Int64,
        IntegerType::Uint8,
        IntegerType::Uint16,
        IntegerType::Uint32,
        IntegerType::Uint64,
    ];

    /// docs/adr/0247, D4: a value in the canonical form of its type becomes the
    /// value a component's variable of that type is restored from: a 64-bit
    /// integer as its text and a narrower one as a number, a byte string as its
    /// Latin-1 text, and the rest as they are.
    #[test]
    fn a_value_of_its_type_is_the_saved_value_a_component_reads() {
        for (ty, digits, held) in [
            (IntegerType::Int8, "-128", i8::MIN.to_saved()),
            (IntegerType::Int16, "32767", i16::MAX.to_saved()),
            (IntegerType::Int32, "-2147483648", i32::MIN.to_saved()),
            (
                IntegerType::Int64,
                "-9223372036854775808",
                i64::MIN.to_saved(),
            ),
            (IntegerType::Uint8, "0", 0_u8.to_saved()),
            (IntegerType::Uint16, "65535", u16::MAX.to_saved()),
            (IntegerType::Uint32, "4294967295", u32::MAX.to_saved()),
            (
                IntegerType::Uint64,
                "18446744073709551615",
                u64::MAX.to_saved(),
            ),
        ] {
            let ty = ModuleParameterType::Integer(ty);
            assert_eq!(canonically(ty.clone(), text(digits)), Ok(held.clone()));
            assert_eq!(literally(ty, digits), Ok(held));
        }
        for held in [true, false] {
            let value = canonical::boolean(held);
            assert_eq!(
                canonically(ModuleParameterType::Bool, value.clone()),
                Ok(value.clone())
            );
            assert_eq!(
                literally(ModuleParameterType::Bool, &held.to_string()),
                Ok(value)
            );
        }
        // A bound of a text counts its bytes: two letters of two bytes each.
        let four = ModuleParameterType::Text { bound: 4 };
        assert_eq!(
            canonically(four, text("\u{e9}\u{e8}")),
            Ok(text("\u{e9}\u{e8}"))
        );
        let key = ModuleParameterType::Bytes { bound: 2 };
        assert_eq!(
            canonically(key.clone(), text("0AFF")),
            Ok(bytes_to_saved(&[0x0a, 0xff]))
        );
        assert_eq!(
            literally(key, "0aFF"),
            Ok(bytes_to_saved(&[0x0a, 0xff])),
            "a literal writes a hex digit in either case"
        );
        assert_eq!(canonically(mode(), text("active")), Ok(text("active")));
        assert_eq!(literally(mode(), "idle"), Ok(text("idle")));
    }

    /// docs/adr/0247, D4: an integer past an end of its type is refused as out
    /// of range, by the end it is past, however many digits it has.
    #[test]
    fn an_integer_past_an_end_of_its_type_is_out_of_range() {
        for integer in INTEGERS {
            let ty = ModuleParameterType::Integer(integer);
            let (least, most) = integer.range();
            let name = one(integer.name());
            let wide = "9".repeat(60);
            for (digits, words) in [
                (
                    (least - 1).to_string(),
                    format!("{name} is at least {least}"),
                ),
                (format!("-{wide}"), format!("{name} is at least {least}")),
                ((most + 1).to_string(), format!("{name} is at most {most}")),
                (wide, format!("{name} is at most {most}")),
            ] {
                assert_eq!(
                    canonically(ty.clone(), text(&digits)),
                    Err((ValueMisfit::OutOfRange, words)),
                    "{digits}"
                );
            }
            assert!(canonically(ty.clone(), text(&least.to_string())).is_ok());
            assert!(canonically(ty, text(&most.to_string())).is_ok());
        }
    }

    /// docs/adr/0247, D4: what is not of the form, the bound or the variants of
    /// its type is refused by what the type takes, whether it is given in the
    /// canonical form or as a literal, and the words never repeat the value.
    #[test]
    fn a_value_of_no_type_is_refused_by_what_the_type_takes() {
        let count = || ModuleParameterType::Integer(IntegerType::Uint32);
        let form = ValueMisfit::WrongForm;
        for given in ["", "-", "+5", "05", "-0", "5 ", "5.0", "five", "\u{665}"] {
            assert_eq!(
                literally(count(), given),
                Err((
                    form,
                    "a uint32 is the text of its decimal digits".to_string()
                )),
                "'{given}'"
            );
        }
        for value in [
            Value::Null,
            Value::Number("5".to_string()),
            Value::Bool(true),
        ] {
            for ty in [
                count(),
                ModuleParameterType::Text { bound: 8 },
                ModuleParameterType::Bytes { bound: 8 },
                mode(),
            ] {
                let refused = canonically(ty.clone(), value.clone());
                assert!(
                    matches!(&refused, Err((misfit, _)) if *misfit == form),
                    "{value:?} of {ty:?}: {refused:?}"
                );
            }
        }
        let truth = "a bool is a truth value, true or false".to_string();
        assert_eq!(
            canonically(ModuleParameterType::Bool, text("true")),
            Err((form, truth.clone())),
            "the text is no truth value"
        );
        assert_eq!(
            literally(ModuleParameterType::Bool, "yes"),
            Err((form, truth))
        );
        assert_eq!(
            literally(ModuleParameterType::Text { bound: 3 }, "\u{e9}\u{e8}"),
            Err((
                ValueMisfit::TooLong,
                "a string[3] holds at most 3 bytes of UTF-8".to_string()
            ))
        );
        let pairs = "octets are written as pairs of upper-case hex digits".to_string();
        for hex in ["0a", "0AF", "0G", "+A"] {
            assert_eq!(
                canonically(ModuleParameterType::Bytes { bound: 2 }, text(hex)),
                Err((form, pairs.clone())),
                "{hex}"
            );
        }
        assert_eq!(
            canonically(ModuleParameterType::Bytes { bound: 2 }, text("0A0B0C")),
            Err((
                ValueMisfit::TooLong,
                "a bytes[2] holds at most 2 octets".to_string()
            ))
        );
        assert_eq!(
            canonically(mode(), text("sleeping")),
            Err((
                ValueMisfit::NoSuchVariant,
                "a device_mode is one of idle, active".to_string()
            ))
        );
    }

    /// docs/adr/0247, D4: a value may be a secret, so what is given, and what a
    /// run hands on of it, is printed by name alone.
    #[test]
    fn what_is_given_is_printed_by_its_names_alone() {
        let mut given = GivenValues::default();
        given.give("access_key", text("0A0B0C0D"));
        given.give_literal("device_address", "bench-3");
        let mut handed = ModuleParameters::default();
        handed.set("access_key", text("0A0B0C0D"));
        handed.set("device_address", text("bench-3"));
        for printed in [format!("{given:?}"), format!("{handed:?}")] {
            for name in ["access_key", "device_address"] {
                assert!(printed.contains(name), "{printed}");
            }
            for value in ["0A0B0C0D", "bench-3"] {
                assert!(!printed.contains(value), "{printed}");
            }
        }
    }
}

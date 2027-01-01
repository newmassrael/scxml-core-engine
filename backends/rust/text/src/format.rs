// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The text of a message for its values (docs/adr/0158, D5).

use std::fmt;

use fixed_decimal::{Decimal, Sign, UnsignedDecimal};
use icu_calendar::{Date, Iso};
use icu_decimal::options::{DecimalFormatterOptions, GroupingStrategy};
use icu_decimal::DecimalFormatter;
use icu_locale::LocaleDirectionality;
use icu_locale_core::LanguageIdentifier;
use icu_time::DateTime;

use crate::dates;
use crate::particle;
use crate::plan::{Grouping, Key, NumberOptions, Operand, Part, Placed, Plan, Select, Writes};
use crate::plural::{self, PluralCategory};

/// The value of one argument of a message.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Value<'v> {
    /// A text, or the declared name of an enum's variant.
    Text(&'v str),
    Integer(i128),
    Real(f64),
    /// A real of 32 bits, whose digits are the shortest that tell it from its neighbours.
    Single(f32),
    /// The number `coefficient` / 10^`scale`, as a decimal holds it.
    Decimal {
        coefficient: i128,
        scale: u8,
    },
    Date(CivilDate),
    DateTime(CivilDateTime),
    /// A moment: milliseconds since 1970-01-01T00:00:00Z.
    Instant {
        utc_ms: i64,
    },
}

/// A date of the proleptic Gregorian calendar, the year before 1 being 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDate {
    pub year: i32,
    pub month: u8,
    pub day: u8,
}

/// A date and a time on a wall clock, of no zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CivilDateTime {
    pub date: CivilDate,
    pub hour: u8,
    pub minute: u8,
    pub second: u8,
}

/// A value its function cannot write: a date no calendar has, a year past 999999 on either side, an
/// instant the zone answers no offset for, or an argument the plan reads as another type.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BadOperand {
    /// The first of them, as the message writes it.
    pub operand: String,
    /// The message with each of them written as the specification writes a value it has no text for:
    /// its operand in braces. A choice by one takes the variant that takes every value.
    pub text: String,
}

impl fmt::Display for BadOperand {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "the message has no text for its operand {}",
            self.operand
        )
    }
}

impl std::error::Error for BadOperand {}

/// What a placeholder's text runs in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Direction {
    LeftToRight,
    RightToLeft,
    Unknown,
}

const LEFT_TO_RIGHT_ISOLATE: char = '\u{2066}';
const RIGHT_TO_LEFT_ISOLATE: char = '\u{2067}';
const FIRST_STRONG_ISOLATE: char = '\u{2068}';
const POP_ISOLATE: char = '\u{2069}';

/// What writes the messages of one language, the times in one zone.
#[derive(Debug, Clone)]
pub struct Formatter<Z> {
    language: LanguageIdentifier,
    utc_offset_at: Z,
}

impl<Z: Fn(i64) -> Option<i32>> Formatter<Z> {
    /// The formatter of `language`, a BCP 47 tag, or `None` for a text that is none. `utc_offset_at`
    /// answers the seconds the zone an instant is shown in is ahead of UTC at an instant, in seconds
    /// since 1970-01-01T00:00:00Z, or `None` for one it has no offset for.
    pub fn new(language: &str, utc_offset_at: Z) -> Option<Self> {
        Some(Self {
            language: LanguageIdentifier::try_from_str(language).ok()?,
            utc_offset_at,
        })
    }

    /// The text of `plan` for `arguments`, each at the place the plan names it by.
    ///
    /// # Errors
    ///
    /// A [`BadOperand`] where a value has no text, which holds the message's text all the same.
    ///
    /// # Panics
    ///
    /// Where no variant of the plan takes every value, which no plan of a message that was read is.
    pub fn format(&self, plan: &Plan, arguments: &[Value<'_>]) -> Result<String, BadOperand> {
        let mut bad = None;
        let read: Vec<Option<Selected>> = plan
            .selectors
            .iter()
            .map(|selector| {
                let selected = self.selected(selector, arguments);
                if selected.is_none() {
                    bad.get_or_insert(&selector.written);
                }
                selected
            })
            .collect();
        let variant = plan
            .variants
            .iter()
            .find(|variant| {
                let keys = variant.keys.iter().zip(&read);
                keys.into_iter()
                    .all(|(key, read)| chooses(key, read.as_ref()))
            })
            .expect("a variant of a message takes every value");

        let message = self.direction();
        let mut text = String::new();
        for part in variant.pattern.iter() {
            let placed = match part {
                Part::Text(written) => {
                    text.push_str(written);
                    continue;
                }
                Part::Placed(placed) => placed,
            };
            let (shown, direction) = match self.placed(placed, arguments) {
                Some(shown) => {
                    let direction = match placed.writes {
                        Writes::Text => Direction::Unknown,
                        Writes::Number(_)
                        | Writes::Date(_)
                        | Writes::Time(..)
                        | Writes::DateTime(..) => message,
                    };
                    (shown, direction)
                }
                None => {
                    let operand = &placed.written;
                    let shown = format!("{{{operand}}}");
                    bad.get_or_insert(operand);
                    (shown, Direction::Unknown)
                }
            };
            isolate(&mut text, &shown, direction, message);
        }
        match bad {
            None => Ok(text),
            Some(operand) => Err(BadOperand {
                operand: operand.to_string(),
                text,
            }),
        }
    }

    /// What a text in the language runs in, by the script it is written in.
    fn direction(&self) -> Direction {
        match LocaleDirectionality::new_extended().get(&self.language) {
            Some(icu_locale::Direction::LeftToRight) => Direction::LeftToRight,
            Some(icu_locale::Direction::RightToLeft) => Direction::RightToLeft,
            _ => Direction::Unknown,
        }
    }

    /// What the keys of a choice are held to, or `None` for a value the selector does not read.
    fn selected(&self, selector: &Placed, arguments: &[Value<'_>]) -> Option<Selected> {
        let value = value_of(&selector.operand, arguments)?;
        let options = match selector.writes {
            Writes::Text => {
                return text_of(&value).map(|text| Selected::Text(nfc(text)));
            }
            Writes::Number(options) => options,
            Writes::Date(_) | Writes::Time(..) | Writes::DateTime(..) => return None,
        };
        let ordinal = match options.select {
            Select::Plural => Some(false),
            Select::Ordinal => Some(true),
            Select::Exact => None,
        };
        Some(match number_of(&value)? {
            Number::Finite(number) => Selected::Number {
                category: ordinal.map(|ordinal| {
                    plural::rules(&self.language, ordinal)
                        .category_for(&options.digits.written(&number))
                }),
                number: least_digits(number),
            },
            Number::Infinite { .. } | Number::None => Selected::NoNumber,
        })
    }

    /// The text of a placeholder, or `None` for a value its function does not write.
    fn placed(&self, placed: &Placed, arguments: &[Value<'_>]) -> Option<String> {
        let value = value_of(&placed.operand, arguments)?;
        let mut text = match placed.writes {
            Writes::Text => text_of(&value)?.to_string(),
            Writes::Number(options) => self.number_text(&value, &options)?,
            Writes::Date(length) => dates::date_text(&self.language, &self.day_of(&value)?, length),
            Writes::Time(length, precision) => {
                let moment = self.moment_of(&value)?;
                dates::time_text(&self.language, &moment.time, length, precision)
            }
            Writes::DateTime(length, precision) => {
                let moment = self.moment_of(&value)?;
                dates::date_time_text(&self.language, &moment, length, precision)
            }
        };
        if let Some(pair) = placed.particle {
            particle::attach(&mut text, pair);
        }
        Some(text)
    }

    fn day_of(&self, value: &Read<'_>) -> Option<Date<Iso>> {
        match value {
            Read::Value(Value::Date(date)) => dates::date_of(*date),
            _ => Some(self.moment_of(value)?.date),
        }
    }

    fn moment_of(&self, value: &Read<'_>) -> Option<DateTime<Iso>> {
        match value {
            Read::Value(Value::DateTime(civil)) => dates::date_time_of(*civil),
            Read::Value(Value::Instant { utc_ms }) => {
                dates::date_time_at(*utc_ms, &self.utc_offset_at)
            }
            Read::Value(
                Value::Text(_)
                | Value::Integer(_)
                | Value::Real(_)
                | Value::Single(_)
                | Value::Decimal { .. }
                | Value::Date(_),
            )
            | Read::Literal(_) => None,
        }
    }

    fn number_text(&self, value: &Read<'_>, options: &NumberOptions) -> Option<String> {
        let number = match number_of(value)? {
            Number::Finite(number) => number,
            // The names the root of CLDR has for them: the formatting data holds none.
            Number::Infinite { negative: false } => return Some("∞".into()),
            Number::Infinite { negative: true } => return Some("-∞".into()),
            Number::None => return Some("NaN".into()),
        };
        let mut shown = options.digits.written(&number);
        shown.absolute.pad_start(options.least_integer);
        shown.apply_sign_display(options.sign);
        let grouping = match options.grouping {
            Grouping::Auto => GroupingStrategy::Auto,
            Grouping::Always => GroupingStrategy::Always,
            Grouping::Never => GroupingStrategy::Never,
            Grouping::Min2 => GroupingStrategy::Min2,
        };
        let options = DecimalFormatterOptions::from(grouping);
        let formatter = DecimalFormatter::try_new((&self.language).into(), options)
            .expect("the compiled data holds the numbers of every language");
        Some(formatter.format(&shown).to_string())
    }
}

/// What a selector reads.
enum Selected {
    Text(String),
    /// A number, and its category where the choice is by one.
    Number {
        number: Decimal,
        category: Option<PluralCategory>,
    },
    /// An infinity or no number, which no key names.
    NoNumber,
}

/// Whether the value `read` is one `key` takes.
fn chooses(key: &Key, read: Option<&Selected>) -> bool {
    match key {
        Key::Any => true,
        Key::Category(named) => {
            matches!(read, Some(Selected::Number { category, .. }) if *category == Some(*named))
        }
        Key::Number(named) => match read {
            Some(Selected::Number { number, .. }) => {
                Decimal::try_from_str(named).is_ok_and(|named| least_digits(named) == *number)
            }
            Some(Selected::Text(_) | Selected::NoNumber) | None => false,
        },
        Key::Text(named) => matches!(read, Some(Selected::Text(text)) if *text == **named),
    }
}

/// The value of an operand.
enum Read<'r> {
    /// The characters the message writes, which are a number where a number is written by them.
    Literal(&'r str),
    Value(Value<'r>),
}

fn value_of<'r>(operand: &'r Operand, arguments: &[Value<'r>]) -> Option<Read<'r>> {
    match operand {
        Operand::Literal(written) => Some(Read::Literal(written)),
        Operand::Argument(place) => arguments.get(*place).copied().map(Read::Value),
    }
}

fn text_of<'r>(value: &Read<'r>) -> Option<&'r str> {
    match value {
        Read::Literal(text) | Read::Value(Value::Text(text)) => Some(text),
        Read::Value(_) => None,
    }
}

enum Number {
    Finite(Decimal),
    Infinite { negative: bool },
    None,
}

/// The number a value is, or `None` for a value that is not one.
fn number_of(value: &Read<'_>) -> Option<Number> {
    let scaled = |coefficient: i128, scale: u8| {
        let sign = if coefficient < 0 {
            Sign::Negative
        } else {
            Sign::None
        };
        let digits = UnsignedDecimal::from(coefficient.unsigned_abs());
        Decimal::new(sign, digits.multiplied_pow10(-i16::from(scale)))
    };
    let real = |finite: bool, nan: bool, negative: bool, shortest: String| {
        if finite {
            let read = Decimal::try_from_str(&shortest);
            Number::Finite(read.expect("a real is written in digits and a point"))
        } else if nan {
            Number::None
        } else {
            Number::Infinite { negative }
        }
    };
    match value {
        Read::Literal(text) => Decimal::try_from_str(text).ok().map(Number::Finite),
        Read::Value(Value::Integer(integer)) => Some(Number::Finite(scaled(*integer, 0))),
        Read::Value(Value::Decimal { coefficient, scale }) => {
            Some(Number::Finite(scaled(*coefficient, *scale)))
        }
        Read::Value(Value::Real(held)) => Some(real(
            held.is_finite(),
            held.is_nan(),
            held.is_sign_negative(),
            held.to_string(),
        )),
        Read::Value(Value::Single(held)) => Some(real(
            held.is_finite(),
            held.is_nan(),
            held.is_sign_negative(),
            held.to_string(),
        )),
        Read::Value(
            Value::Text(_) | Value::Date(_) | Value::DateTime(_) | Value::Instant { .. },
        ) => None,
    }
}

/// A number with no zero that its value is the same without, and zero with no sign, so two are
/// equal where the numbers are.
fn least_digits(number: Decimal) -> Decimal {
    let sign = number.sign();
    let digits = number.absolute.trimmed_start().trimmed_end();
    let sign = if digits.is_zero() { Sign::None } else { sign };
    Decimal::new(sign, digits)
}

fn nfc(text: &str) -> String {
    let mut formed = String::with_capacity(text.len());
    sce_rust_regexp::nfc(text, &mut formed).expect("a String takes every text");
    formed
}

/// Writes `shown`, a value of `direction`, into a message of `message`, as the Default Bidi Strategy
/// of the specification does (UTS #35 Part 9): with no isolate for a left-to-right value in a
/// left-to-right message alone.
fn isolate(text: &mut String, shown: &str, direction: Direction, message: Direction) {
    let open = match (direction, message) {
        (Direction::LeftToRight, Direction::LeftToRight) => {
            text.push_str(shown);
            return;
        }
        (Direction::LeftToRight, Direction::RightToLeft | Direction::Unknown) => {
            LEFT_TO_RIGHT_ISOLATE
        }
        (Direction::RightToLeft, _) => RIGHT_TO_LEFT_ISOLATE,
        (Direction::Unknown, _) => FIRST_STRONG_ISOLATE,
    };
    text.push(open);
    text.push_str(shown);
    text.push(POP_ISOLATE);
}

#[cfg(test)]
mod tests {
    use std::borrow::Cow;

    use super::*;
    use crate::digits::Digits;
    use crate::plan::{Length, Precision, Variant};
    use crate::SignDisplay;

    const DATE: CivilDate = CivilDate {
        year: 2027,
        month: 1,
        day: 2,
    };
    const MOMENT: CivilDateTime = CivilDateTime {
        date: DATE,
        hour: 15,
        minute: 4,
        second: 5,
    };

    fn argument(writes: Writes) -> Placed {
        Placed {
            operand: Operand::Argument(0),
            written: Cow::Borrowed("$x"),
            writes,
            particle: None,
        }
    }

    fn number(options: NumberOptions) -> Placed {
        argument(Writes::Number(options))
    }

    fn options(least: i16, most: i16) -> NumberOptions {
        NumberOptions::of(Digits::of_fraction(least, most))
    }

    /// A message of one placeholder.
    fn of(placed: Placed) -> Plan {
        Plan {
            selectors: Cow::Borrowed(&[]),
            variants: Cow::Owned(vec![Variant {
                keys: Cow::Borrowed(&[]),
                pattern: Cow::Owned(vec![Part::Placed(placed)]),
            }]),
        }
    }

    /// A choice by one selector, each variant the text beside its key.
    fn choice(selector: Placed, variants: &[(Key, &'static str)]) -> Plan {
        let variants = variants.iter().map(|(key, text)| Variant {
            keys: Cow::Owned(vec![key.clone()]),
            pattern: Cow::Owned(vec![Part::Text(Cow::Borrowed(text))]),
        });
        Plan {
            selectors: Cow::Owned(vec![selector]),
            variants: variants.collect(),
        }
    }

    fn format(language: &str, plan: &Plan, value: Value<'_>) -> Result<String, BadOperand> {
        Formatter::new(language, |_| Some(9 * 3600))
            .expect("a language")
            .format(plan, &[value])
    }

    /// The text of `placed` alone, without the isolates a message puts around it.
    fn shown(language: &str, placed: &Placed, value: Value<'_>) -> String {
        Formatter::new(language, |_| Some(9 * 3600))
            .expect("a language")
            .placed(placed, &[value])
            .expect("a value that is written")
    }

    #[test]
    fn a_number_is_written_in_the_digits_and_groups_of_its_language() {
        let large = Value::Decimal {
            coefficient: 123_456_789,
            scale: 2,
        };
        for (language, written) in [
            ("en", "1,234,567.89"),
            ("de", "1.234.567,89"),
            ("fr", "1\u{202f}234\u{202f}567,89"),
            ("hi", "12,34,567.89"),
            ("ko", "1,234,567.89"),
            ("mr", "१२,३४,५६७.८९"),
            ("qaa", "1,234,567.89"),
        ] {
            assert_eq!(
                shown(language, &number(options(2, 2)), large),
                written,
                "{language}"
            );
        }
        let with = |grouping, sign| NumberOptions {
            grouping,
            sign,
            ..options(0, 0)
        };
        for (options, value, written) in [
            (with(Grouping::Auto, SignDisplay::Auto), 1_234, "1,234"),
            (with(Grouping::Always, SignDisplay::Auto), 1_234, "1,234"),
            (with(Grouping::Min2, SignDisplay::Auto), 1_234, "1234"),
            (with(Grouping::Min2, SignDisplay::Auto), 12_345, "12,345"),
            (
                with(Grouping::Never, SignDisplay::Auto),
                1_234_567,
                "1234567",
            ),
            (with(Grouping::Auto, SignDisplay::Always), 7, "+7"),
            (with(Grouping::Auto, SignDisplay::ExceptZero), 0, "0"),
            (with(Grouping::Auto, SignDisplay::ExceptZero), 7, "+7"),
            (with(Grouping::Auto, SignDisplay::Never), -7, "7"),
            (with(Grouping::Auto, SignDisplay::Auto), -7, "-7"),
            (
                NumberOptions {
                    least_integer: 4,
                    ..with(Grouping::Auto, SignDisplay::Auto)
                },
                7,
                "0,007",
            ),
        ] {
            assert_eq!(
                shown("en", &number(options), Value::Integer(value)),
                written
            );
        }
        // Where Polish parts a number, its groups have two digits before them at least.
        let four = Value::Integer(1_234);
        assert_eq!(shown("pl", &number(options(0, 0)), four), "1234");
    }

    #[test]
    fn a_value_of_each_type_is_the_number_it_holds() {
        let any = number(options(0, 20));
        for (value, written) in [
            (
                Value::Integer(i128::MIN),
                "-170,141,183,460,469,231,731,687,303,715,884,105,728",
            ),
            (Value::Real(0.1), "0.1"),
            (Value::Real(1e21), "1,000,000,000,000,000,000,000"),
            (Value::Real(-2.5e-7), "-0.00000025"),
            (Value::Real(-0.0), "-0"),
            (Value::Single(0.1), "0.1"),
            (Value::Real(f64::from(0.1f32)), "0.10000000149011612"),
            (Value::Real(f64::NAN), "NaN"),
            (Value::Real(f64::INFINITY), "∞"),
            (Value::Single(f32::NEG_INFINITY), "-∞"),
            (
                Value::Decimal {
                    coefficient: -5,
                    scale: 3,
                },
                "-0.005",
            ),
        ] {
            assert_eq!(shown("en", &any, value), written, "{value:?}");
        }
        let literal = Placed {
            operand: Operand::Literal(Cow::Borrowed("4.2")),
            ..any
        };
        assert_eq!(shown("de", &literal, Value::Text("")), "4,2");
    }

    #[test]
    fn a_date_and_a_time_are_written_in_the_pattern_of_their_length() {
        let date = Value::Date(DATE);
        let at = Value::DateTime(MOMENT);
        let (long, medium, short) = (Length::Long, Length::Medium, Length::Short);
        for (language, value, writes, written) in [
            ("en", date, Writes::Date(long), "January 2, 2027"),
            ("en", date, Writes::Date(medium), "Jan 2, 2027"),
            ("en", date, Writes::Date(short), "1/2/27"),
            ("en-GB", date, Writes::Date(medium), "2 Jan 2027"),
            ("de", date, Writes::Date(long), "2. Januar 2027"),
            // The calendar CLDR gives the region: the year of the Buddhist era.
            ("th", date, Writes::Date(medium), "2 ม.ค. 2570"),
            ("th-US", date, Writes::Date(medium), "2 ม.ค. 2027"),
            ("en", at, Writes::Date(medium), "Jan 2, 2027"),
            (
                "en",
                at,
                Writes::Time(medium, Precision::Minute),
                "3:04\u{202f}PM",
            ),
            (
                "en",
                at,
                Writes::Time(medium, Precision::Second),
                "3:04:05\u{202f}PM",
            ),
            (
                "de",
                at,
                Writes::Time(medium, Precision::Second),
                "15:04:05",
            ),
            (
                "en",
                at,
                Writes::DateTime(medium, Precision::Minute),
                "Jan 2, 2027, 3:04\u{202f}PM",
            ),
            (
                "de",
                at,
                Writes::DateTime(medium, Precision::Minute),
                "02.01.2027, 15:04",
            ),
        ] {
            let text = shown(language, &argument(writes), value);
            assert_eq!(text, written, "{language} {writes:?}");
        }
        // Nine hours ahead of UTC, where the day has begun.
        let instant = Value::Instant {
            utc_ms: 1_798_844_400_000,
        };
        let writes = Writes::DateTime(medium, Precision::Minute);
        assert_eq!(
            shown("en-GB", &argument(writes), instant),
            "2 Jan 2027, 08:00"
        );
        let far = Value::Date(CivilDate {
            year: 12_027,
            ..DATE
        });
        let text = shown("en", &argument(Writes::Date(medium)), far);
        assert_eq!(text, "Jan 2, 12027");
    }

    #[test]
    fn a_choice_takes_the_first_variant_whose_keys_the_value_has() {
        let plural = |select, least, most| {
            number(NumberOptions {
                select,
                ..options(least, most)
            })
        };
        let keys = [
            (Key::Number("1".into()), "one exactly"),
            (Key::Number("2.5".into()), "two and a half"),
            (Key::Category(PluralCategory::One), "one"),
            (Key::Category(PluralCategory::Two), "two"),
            (Key::Any, "other"),
        ];
        for (selector, value, chosen) in [
            (
                plural(Select::Plural, 0, 0),
                Value::Integer(1),
                "one exactly",
            ),
            (plural(Select::Plural, 0, 0), Value::Integer(2), "other"),
            (plural(Select::Ordinal, 0, 0), Value::Integer(21), "one"),
            (plural(Select::Ordinal, 0, 0), Value::Integer(22), "two"),
            (plural(Select::Exact, 0, 0), Value::Integer(21), "other"),
            (
                plural(Select::Plural, 0, 3),
                Value::Real(2.5),
                "two and a half",
            ),
            // The number a key names is the value's, and the category that of its digits.
            (plural(Select::Plural, 0, 0), Value::Real(0.9), "one"),
            (plural(Select::Plural, 2, 2), Value::Real(0.9), "other"),
            (
                plural(Select::Plural, 2, 2),
                Value::Decimal {
                    coefficient: 100,
                    scale: 2,
                },
                "one exactly",
            ),
            (plural(Select::Plural, 0, 3), Value::Real(f64::NAN), "other"),
        ] {
            let plan = choice(selector, &keys);
            assert_eq!(
                format("en", &plan, value).as_deref(),
                Ok(chosen),
                "{value:?}"
            );
        }
        let named = choice(
            argument(Writes::Text),
            &[
                (Key::Text("caf\u{e9}".into()), "composed"),
                (Key::Text("mail".into()), "mail"),
                (Key::Any, "other"),
            ],
        );
        for (value, chosen) in [
            ("mail", "mail"),
            ("Mail", "other"),
            // Keys are compared in Normalization Form C.
            ("cafe\u{301}", "composed"),
        ] {
            assert_eq!(
                format("en", &named, Value::Text(value)).as_deref(),
                Ok(chosen)
            );
        }
    }

    #[test]
    fn placeholders_are_isolated_by_the_default_bidi_strategy() {
        use Direction::{LeftToRight, RightToLeft, Unknown};
        for (direction, message, written) in [
            (LeftToRight, LeftToRight, "a"),
            (LeftToRight, RightToLeft, "\u{2066}a\u{2069}"),
            (LeftToRight, Unknown, "\u{2066}a\u{2069}"),
            (RightToLeft, LeftToRight, "\u{2067}a\u{2069}"),
            (RightToLeft, RightToLeft, "\u{2067}a\u{2069}"),
            (RightToLeft, Unknown, "\u{2067}a\u{2069}"),
            (Unknown, LeftToRight, "\u{2068}a\u{2069}"),
            (Unknown, RightToLeft, "\u{2068}a\u{2069}"),
            (Unknown, Unknown, "\u{2068}a\u{2069}"),
        ] {
            let mut text = String::new();
            isolate(&mut text, "a", direction, message);
            assert_eq!(text, written);
        }
        // A number runs as its language does, and a text as its first strong character.
        let plain = of(number(options(0, 0)));
        let text = of(argument(Writes::Text));
        for (language, plan, value, written) in [
            ("en", &plain, Value::Integer(7), "7"),
            ("he", &plain, Value::Integer(7), "\u{2067}7\u{2069}"),
            // The language of the message alone says nothing of its script.
            ("az-Arab", &plain, Value::Integer(7), "\u{2067}7\u{2069}"),
            ("en", &text, Value::Text("a"), "\u{2068}a\u{2069}"),
            ("he", &text, Value::Text("a"), "\u{2068}a\u{2069}"),
        ] {
            let found = format(language, plan, value);
            assert_eq!(found.as_deref(), Ok(written), "{language}");
        }
    }

    #[test]
    fn a_value_with_no_text_is_an_error_that_names_it() {
        let none = CivilDate { month: 13, ..DATE };
        let date = argument(Writes::Date(Length::Medium));
        let plan = of(date);
        for value in [Value::Date(none), Value::Integer(1), Value::Text("a")] {
            let bad = format("en", &plan, value).expect_err("no date");
            assert_eq!(bad.operand, "$x");
            assert_eq!(bad.text, "\u{2068}{$x}\u{2069}");
        }
        let unzoned = Formatter::new("en", |_| None).expect("a language");
        let instant = [Value::Instant { utc_ms: 0 }];
        assert!(unzoned.format(&plan, &instant).is_err());
        assert!(unzoned.format(&plan, &[]).is_err());
        assert!(unzoned.format(&plan, &[Value::Date(DATE)]).is_ok());

        let chosen = choice(number(options(0, 0)), &[(Key::Any, "any")]);
        let bad = format("en", &chosen, Value::Text("1")).expect_err("no number");
        assert_eq!((bad.operand.as_str(), bad.text.as_str()), ("$x", "any"));
    }

    #[test]
    fn a_formatter_is_of_a_language_tag() {
        assert!(Formatter::new("zh-Hant-TW", |_| None).is_some());
        assert!(Formatter::new("no language", |_| None).is_none());
    }
}

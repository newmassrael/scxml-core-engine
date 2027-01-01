// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A message catalog (docs/adr/0158): the rules of its messages that need the message set it is
//! of, and the refusal a backend that does not generate one gives it.
//!
//! The parser holds a catalog to what its document states alone: its language, one message set,
//! no case with two messages ([`crate::forge::parser`]). What is left is asked here, where the message
//! set is read:
//!
//! - the compiled data the host writes its messages by holds its language
//!   (`validation/message-catalog`, D5);
//! - every case of the set has a message, and every message names a case
//!   (`validation/message-catalog`, D2);
//! - each message is one of MessageFormat 2 and holds no markup (`validation/message-syntax`, D3);
//! - each variable a message reads is a field of its case's record or a name the message declares,
//!   each function one of the registry, on an argument of a type it takes, with options it defines
//!   and values it accepts, and each key one its selector can choose
//!   (`validation/message-argument`, D3 and D4).
//!
//! A case with no message in the catalog takes the one the nearest catalog it inherits from holds
//! ([`inherited`]), which is then held to the language that inherits it.
//!
//! The plural categories a language has are CLDR's ([`plural`]): a key names one its numbers have,
//! and a choice writes a variant for each one they have. A key a selector of `select=exact` can
//! choose is a number.
//!
//! A message is compiled as it is checked ([`compile`]): what the check resolves, each value with
//! its function and its options, is the plan the host writes the message by ([`sce_rust_text`]), so
//! nothing of a catalog is decided twice.

mod inherited;
mod plural;
mod set;

/// The Unicode version of the data a catalog is checked by, which the unit of its message set
/// declares beside CLDR's ([`text::CLDR_VERSION`]).
pub use sce_rust_regexp::UNICODE_VERSION;
pub use sce_rust_text as text;
pub use set::{message_sets, Member, MessageSet, SetCase, SetRefusal, SetType};

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::fmt;
use std::path::Path;

use sce_rust_text::plural::named;
use sce_rust_text::{
    self as plan, Digits, Grouping, Length, NumberOptions, Pair, Placed, Plan, Precision, Priority,
    RoundingIncrement, SignDisplay, SignedRoundingMode, UnsignedRoundingMode, Writes,
};

use crate::forge::codegen_matrix::MESSAGE_CATALOG_BACKENDS;
use crate::forge::error::{
    ForgeError, GenerateError, Located, TextFacilityNotServed, ValidationError,
};
use crate::forge::import_source::type_scope;
use crate::forge::language_tag;
use crate::forge::message_format::{
    self, Body, Declaration, Expression, Function as Written, Identifier, Key, Message,
    NamedOption, Part, Pattern, Select, Value, Variable,
};
use crate::forge::model::{
    CatalogMessage, ForgeDocument, ForgeImport, MessageCatalogModel, ParsedForge, SceType,
};
use crate::forge::value_type::{DecimalType, ScopedRecord, TypeScope, ValueType};

use crate::language::Language;
use plural::Numbers;

/// The refusal of a message catalog by the backend of `language`, one that does not generate a
/// catalog ([`MESSAGE_CATALOG_BACKENDS`]): the document is read and checked, and what is refused is the
/// lane, by the code every facility of a text a lane does not serve is refused by
/// (`codegen/text-facility-not-served`, docs/adr/0158, D8).
pub fn document_ungenerated(m: &MessageCatalogModel, language: Language) -> ForgeError {
    let refused = TextFacilityNotServed {
        facility: format!(
            "the text of a message, which the message catalog '{}' holds and a host writes",
            m.name
        ),
        lane: language.canonical_name(),
        served: MESSAGE_CATALOG_BACKENDS
            .iter()
            .map(|language| language.canonical_name())
            .collect(),
        record: "docs/adr/0158, D8",
        observed: None,
    };
    let refused = GenerateError::CodegenTextFacilityNotServed(Box::new(refused));
    ForgeError::from(refused).at_line(m.source_location.as_ref().and_then(|at| at.line))
}

/// The refusal of a message catalog generated alone: its message set is written in every language the
/// application supports, which its deployment states, so the unit is of the set and not of the
/// catalog (`generate/invalid-config`).
pub fn document_alone(m: &MessageCatalogModel) -> GenerateError {
    GenerateError::InvalidConfig(format!(
        "message catalog '{}': the text of a message is generated in the languages the application \
         supports, which the `languages:` of its deployment states, from the catalogs of every \
         language together. Generate the set of them with the deployment: `sce-codegen orchestrate \
         --deploy`, or `check` with `--deploy`.",
        m.name
    ))
}

/// Refuse a message catalog whose messages and the cases of its message set are not one to one, a
/// message of which is none of MessageFormat 2, or a message of which reads an argument its case
/// does not have or as its type is not read. A document of any other kind has none of these rules.
///
/// `base_dir` is the catalog's directory, which its imports are written relative to; `document`
/// labels the refusal.
pub fn check(
    parsed: &ParsedForge,
    base_dir: &Path,
    document: &str,
) -> Result<(), Located<ForgeError>> {
    let ForgeDocument::MessageCatalog(catalog) = &parsed.document else {
        return Ok(());
    };
    let language = &catalog.language;
    compile(catalog, &parsed.imports, base_dir, document, language).map(drop)
}

/// A case of a message set, and the plan of its message in one language.
#[derive(Debug, Clone, PartialEq)]
pub struct Compiled {
    pub case: String,
    pub plan: Plan,
}

/// The message of each case of the message set of `catalog`, in the order of the set, compiled for
/// `language`, the catalog's own or one the nearest catalog to it is this one: the catalog's message,
/// or the one of the nearest catalog it inherits from that holds the case. An argument of a plan
/// stands at the place of its field in the case's record.
///
/// # Errors
///
/// What [`check`] refuses, the messages held to `language`.
pub fn compile(
    catalog: &MessageCatalogModel,
    imports: &[ForgeImport],
    base_dir: &Path,
    document: &str,
    language: &str,
) -> Result<Vec<Compiled>, Located<ForgeError>> {
    let root = catalog.source_location.as_ref().and_then(|at| at.line);
    let refused = |subject: &str, detail: String, line: Option<u32>| {
        Located::new(
            ValidationError::MessageCatalog {
                catalog: catalog.name.clone(),
                language: catalog.language.clone(),
                subject: subject.into(),
                detail,
            }
            .into(),
            document,
            line,
            None,
        )
    };
    if !language_tag::is_held(language) {
        let told = Told {
            catalog,
            language,
            from: None,
        };
        return Err(refused(language, told.detail(no_data(language)), root));
    }
    let scope = type_scope(imports, base_dir);
    let cases =
        message_set(&catalog.of, &scope).map_err(|detail| refused(&catalog.of, detail, root))?;
    let mut paired = Vec::new();
    for message in &catalog.messages {
        let Some(case) = cases.iter().find(|case| case.name == message.case) else {
            let names: Vec<&str> = cases.iter().map(|case| case.name).collect();
            return Err(refused(
                &message.case,
                format!(
                    "'{}' is no case of '{}', whose cases are {}",
                    message.case,
                    catalog.of,
                    names.join(", ")
                ),
                message.source_line,
            ));
        };
        paired.push((message, case));
    }
    let inherited = inherited::inherited(catalog, imports, base_dir)
        .map_err(|held| refused(&held.subject, held.detail, held.line))?;
    let mut taken = Vec::new();
    for case in &cases {
        if catalog.messages.iter().any(|held| held.case == case.name) {
            continue;
        }
        let nearest = inherited
            .iter()
            .find_map(|held| Some((held, held.message(case.name)?)));
        let Some((from, message)) = nearest else {
            let names: Vec<String> = inherited
                .iter()
                .map(|held| format!("'{}'", held.catalog.name))
                .collect();
            let chain = if names.is_empty() {
                String::new()
            } else {
                format!(", and {} it inherits from has none", names.join(" nor "))
            };
            return Err(refused(
                case.name,
                format!("the case '{}' has no message{chain}", case.name),
                root,
            ));
        };
        taken.push((from, message, case));
    }
    let mut plans = BTreeMap::new();
    for (message, case) in &paired {
        let told = Told {
            catalog,
            language,
            from: None,
        };
        let plan = compile_message(&told, message, case).map_err(|(error, at)| {
            Located::new((*error).into(), document, message.line_at(at), None)
        })?;
        plans.insert(case.name, plan);
    }
    for (from, message, case) in &taken {
        let told = Told {
            catalog,
            language,
            from: Some(&from.catalog),
        };
        let plan = compile_message(&told, message, case)
            .map_err(|(error, _)| Located::new((*error).into(), document, from.line, None))?;
        plans.insert(case.name, plan);
    }
    Ok(cases
        .iter()
        .map(|case| Compiled {
            case: case.name.into(),
            plan: plans.remove(case.name).expect("each case has a message"),
        })
        .collect())
}

/// Why no message is written in `language`, one the compiled data does not hold: the text would be
/// wrong, and nothing would say so.
fn no_data(language: &str) -> String {
    format!(
        "the data messages are written by, ICU4X's of CLDR {}, does not hold the language \
         '{language}': its dates, a month of them as 'M01', its numbers or its plural forms would \
         be written as no language writes them",
        sce_rust_text::CLDR_VERSION
    )
}

/// The catalog a refusal of a message names, the language the message is held to, and the catalog it
/// is inherited from.
struct Told<'c> {
    catalog: &'c MessageCatalogModel,
    language: &'c str,
    from: Option<&'c MessageCatalogModel>,
}

impl Told<'_> {
    fn detail(&self, detail: String) -> String {
        match self.from {
            None if self.language == self.catalog.language => detail,
            None => format!(
                "{detail}; the deployment supports the language, and the nearest catalog to it is \
                 in '{}'",
                self.catalog.language
            ),
            Some(from) => format!(
                "{detail}; the message is inherited from the catalog '{}' in '{}'",
                from.name, from.language
            ),
        }
    }
}

// ── The message set ─────────────────────────────────────────────

/// One message a program raises: a case of a union, or a variant of an enum.
struct Case<'s> {
    name: &'s str,
    /// Whether the case holds a record.
    record: bool,
    /// The fields of the case's record, none where it holds no record.
    arguments: BTreeMap<&'s str, Argument>,
}

/// The cases of the message set the alias `of` names, in their declaration order, or why it is
/// no message set.
fn message_set<'s>(of: &str, scope: &'s TypeScope) -> Result<Vec<Case<'s>>, String> {
    if let Some(union) = scope.unions.get(of) {
        let closed = union
            .scope
            .enums
            .get(&union.tag_enum)
            .is_some_and(|tag| tag.strict);
        if !closed {
            return Err(open(of));
        }
        return union
            .cases
            .iter()
            .map(|case| {
                let arguments = match &case.record {
                    None => BTreeMap::new(),
                    Some(alias) => {
                        let record = union.scope.records.get(alias).ok_or_else(|| {
                            format!(
                                "the record '{alias}' of the case '{}' of '{of}' cannot be read",
                                case.variant.name
                            )
                        })?;
                        arguments_of(record)
                    }
                };
                Ok(Case {
                    name: &case.variant.name,
                    record: case.record.is_some(),
                    arguments,
                })
            })
            .collect();
    }
    let Some(set) = scope.enums.get(of) else {
        return Err(format!("the message set '{of}' cannot be read"));
    };
    if !set.strict {
        return Err(open(of));
    }
    Ok(set
        .variants
        .iter()
        .map(|variant| Case {
            name: &variant.name,
            record: false,
            arguments: BTreeMap::new(),
        })
        .collect())
}

/// Why an enum that admits a number no variant names is no message set.
fn open(of: &str) -> String {
    format!(
        "the ids of '{of}' are an open enum (sce:strict-variants=\"false\"), which holds a number \
         no variant names, a message with no text; a message set is a closed one"
    )
}

/// The fields of a record, each as a message reads it.
fn arguments_of(record: &ScopedRecord) -> BTreeMap<&str, Argument> {
    record
        .fields
        .iter()
        .enumerate()
        .map(|(place, (id, ty))| {
            (
                id.as_str(),
                Argument {
                    operand: Operand::of(ty, &record.scope),
                    spelled: spelled(ty, &record.scope),
                    read: plan::Operand::Argument(place),
                },
            )
        })
        .collect()
}

/// A type as a refusal names it, and of an open enum why no message selects by it.
fn spelled(ty: &ValueType, scope: &TypeScope) -> String {
    let open = match ty {
        ValueType::Scalar(SceType::Enum(reference)) => scope
            .enums
            .get(&reference.alias)
            .is_some_and(|held| !held.strict),
        _ => false,
    };
    if open {
        format!("{ty}, an open enum, which holds numbers no variant names")
    } else {
        ty.to_string()
    }
}

// ── Arguments ───────────────────────────────────────────────────

/// A value a function is applied to: what of it a function reads, how a refusal names it, and where
/// the host finds it.
#[derive(Clone)]
struct Argument {
    operand: Operand,
    spelled: String,
    read: plan::Operand,
}

/// What a value is to the functions of the registry (docs/adr/0158, D4).
#[derive(Clone)]
enum Operand {
    Text,
    /// A text the message writes itself.
    Literal(String),
    Integer {
        least: i128,
        most: i128,
    },
    /// A real number of 64 bits, or of 32 where it is `single`.
    Real {
        single: bool,
    },
    Decimal(DecimalType),
    /// A value of a closed enum, by the names of its variants.
    Enum(Vec<String>),
    CivilDate,
    CivilDateTime,
    Instant,
    /// A value no function takes.
    Other,
}

/// What the field of a case's record holds, as a unit hands it to the host's formatter
/// ([`sce_rust_text::Value`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Held {
    Text,
    Integer,
    Real,
    /// A real number of 32 bits.
    Single,
    Decimal {
        scale: u8,
    },
    /// A value of a closed enum, read by the name its variant declares.
    Enum,
    /// A `record:<alias>` of `sce:std/time/civil_date.scxml`.
    CivilDate,
    /// A `record:<alias>` of `sce:std/time/civil_date_time.scxml`.
    CivilDateTime,
    /// A `record:<alias>` of `sce:std/time/instant.scxml`.
    Instant,
}

/// The records of the standard library the date and time functions take (docs/adr/0158, D4).
const CIVIL_DATE: &str = "sce:std/time/civil_date.scxml";
const CIVIL_DATE_TIME: &str = "sce:std/time/civil_date_time.scxml";
const INSTANT: &str = "sce:std/time/instant.scxml";

impl Operand {
    /// What a value of `ty` is, its names read in `scope`.
    fn of(ty: &ValueType, scope: &TypeScope) -> Self {
        match ty {
            ValueType::Scalar(scalar) => Self::of_scalar(scalar, scope),
            ValueType::Text { .. } => Self::Text,
            ValueType::Decimal(decimal) => Self::Decimal(*decimal),
            ValueType::Record { alias } => {
                let identity = scope.records.get(alias).map(|held| held.identity.as_str());
                match identity {
                    Some(CIVIL_DATE) => Self::CivilDate,
                    Some(CIVIL_DATE_TIME) => Self::CivilDateTime,
                    Some(INSTANT) => Self::Instant,
                    _ => Self::Other,
                }
            }
            ValueType::Bytes { .. }
            | ValueType::Regexp { .. }
            | ValueType::Optional { .. }
            | ValueType::Union { .. }
            | ValueType::List { .. }
            | ValueType::Map { .. }
            | ValueType::Set { .. }
            | ValueType::Param { .. }
            | ValueType::Inductive { .. }
            | ValueType::JsonObject { .. } => Self::Other,
        }
    }

    fn of_scalar(scalar: &SceType, scope: &TypeScope) -> Self {
        match scalar {
            SceType::Uint8
            | SceType::Uint16
            | SceType::Uint32
            | SceType::Uint64
            | SceType::Int8
            | SceType::Int16
            | SceType::Int32
            | SceType::Int64 => match scalar.int_value_range() {
                Some((least, most)) => Self::Integer { least, most },
                None => Self::Other,
            },
            SceType::Float32 => Self::Real { single: true },
            SceType::Float64 => Self::Real { single: false },
            SceType::String => Self::Text,
            SceType::Enum(reference) => match scope.enums.get(&reference.alias) {
                Some(held) if held.strict => {
                    Self::Enum(held.variants.iter().map(|v| v.name.clone()).collect())
                }
                Some(_) | None => Self::Other,
            },
            SceType::Bool | SceType::Bytes => Self::Other,
        }
    }

    /// What a unit reads of a value of it: none of a value no function takes, and of a literal,
    /// which the plan holds.
    fn held(&self) -> Option<Held> {
        match self {
            Self::Text => Some(Held::Text),
            Self::Integer { .. } => Some(Held::Integer),
            Self::Real { single: false } => Some(Held::Real),
            Self::Real { single: true } => Some(Held::Single),
            Self::Decimal(ty) => Some(Held::Decimal { scale: ty.scale() }),
            Self::Enum(_) => Some(Held::Enum),
            Self::CivilDate => Some(Held::CivilDate),
            Self::CivilDateTime => Some(Held::CivilDateTime),
            Self::Instant => Some(Held::Instant),
            Self::Literal(_) | Self::Other => None,
        }
    }

    /// The function that formats a value a message places with none (D4): its type's.
    fn function(&self) -> Option<Function> {
        match self {
            Self::Text | Self::Literal(_) | Self::Enum(_) => Some(Function::String),
            Self::Integer { .. } => Some(Function::Integer),
            Self::Real { .. } | Self::Decimal(_) => Some(Function::Number),
            Self::CivilDate => Some(Function::Date),
            Self::CivilDateTime | Self::Instant => Some(Function::DateTime),
            Self::Other => None,
        }
    }
}

// ── The registry of functions ───────────────────────────────────

/// A function of the registry (docs/adr/0158, D4).
#[derive(Clone, Copy, PartialEq, Eq)]
enum Function {
    String,
    Integer,
    Number,
    Date,
    Time,
    DateTime,
    Particle,
}

/// The values an option accepts.
#[derive(Clone, Copy)]
enum Accepts {
    OneOf(&'static [&'static str]),
    /// A digit size option of the specification, a count from `least` to 99.
    Digits {
        least: u32,
    },
}

/// An option a function defines: its name and the values it accepts.
type Defined = (&'static str, Accepts);

/// The most digits a digit size option counts.
const MOST_DIGITS: u32 = 99;

const LEAST_FRACTION: &str = "minimumFractionDigits";
const MOST_FRACTION: &str = "maximumFractionDigits";
const LEAST_SIGNIFICANT: &str = "minimumSignificantDigits";
const MOST_SIGNIFICANT: &str = "maximumSignificantDigits";
const ROUNDING_INCREMENT: &str = "roundingIncrement";
const SELECT: &str = "select";
const PAIR: &str = "pair";

/// The options of `:integer`, the first of `:number`'s.
const INTEGER_OPTIONS: &[Defined] = &[
    (SELECT, Accepts::OneOf(&["plural", "ordinal", "exact"])),
    (
        "signDisplay",
        Accepts::OneOf(&["auto", "always", "exceptZero", "negative", "never"]),
    ),
    (
        "useGrouping",
        Accepts::OneOf(&["auto", "always", "never", "min2"]),
    ),
    ("minimumIntegerDigits", Accepts::Digits { least: 1 }),
    (MOST_SIGNIFICANT, Accepts::Digits { least: 1 }),
];

/// The options `:number` has beside `:integer`'s.
const FRACTION_OPTIONS: &[Defined] = &[
    (LEAST_FRACTION, Accepts::Digits { least: 0 }),
    (MOST_FRACTION, Accepts::Digits { least: 0 }),
    (LEAST_SIGNIFICANT, Accepts::Digits { least: 1 }),
    (
        "trailingZeroDisplay",
        Accepts::OneOf(&["auto", "stripIfInteger"]),
    ),
    (
        "roundingPriority",
        Accepts::OneOf(&["auto", "morePrecision", "lessPrecision"]),
    ),
    (
        ROUNDING_INCREMENT,
        Accepts::OneOf(&[
            "1", "2", "5", "10", "20", "25", "50", "100", "200", "250", "500", "1000", "2000",
            "2500", "5000",
        ]),
    ),
    (
        "roundingMode",
        Accepts::OneOf(&[
            "ceil",
            "floor",
            "expand",
            "trunc",
            "halfCeil",
            "halfFloor",
            "halfExpand",
            "halfTrunc",
            "halfEven",
        ]),
    ),
];

/// The option every date and time function has: CLDR's length of the pattern.
const LENGTH: &[Defined] = &[("length", Accepts::OneOf(&["long", "medium", "short"]))];

/// The option of the functions that write a time.
const PRECISION: &[Defined] = &[("precision", Accepts::OneOf(&["minute", "second"]))];

/// The option of `:sce:particle`.
const PAIRS: &[Defined] = &[(
    PAIR,
    Accepts::OneOf(&["topic", "subject", "object", "with", "toward"]),
)];

impl Function {
    const ALL: [Self; 7] = [
        Self::String,
        Self::Integer,
        Self::Number,
        Self::Date,
        Self::Time,
        Self::DateTime,
        Self::Particle,
    ];

    /// The name a message writes it by, after its `:`.
    fn name(self) -> &'static str {
        match self {
            Self::String => "string",
            Self::Integer => "integer",
            Self::Number => "number",
            Self::Date => "sce:date",
            Self::Time => "sce:time",
            Self::DateTime => "sce:datetime",
            Self::Particle => "sce:particle",
        }
    }

    fn named(name: &Identifier) -> Option<Self> {
        let written = name.to_string();
        Self::ALL.into_iter().find(|held| held.name() == written)
    }

    /// The options it defines, in the two lists that hold them.
    fn options(self) -> [&'static [Defined]; 2] {
        match self {
            Self::String => [&[], &[]],
            Self::Integer => [INTEGER_OPTIONS, &[]],
            Self::Number => [INTEGER_OPTIONS, FRACTION_OPTIONS],
            Self::Date => [LENGTH, &[]],
            Self::Time | Self::DateTime => [LENGTH, PRECISION],
            Self::Particle => [PAIRS, &[]],
        }
    }

    fn option(self, name: &str) -> Option<Accepts> {
        self.options()
            .into_iter()
            .flatten()
            .find(|(held, _)| *held == name)
            .map(|(_, accepts)| *accepts)
    }

    /// Whether it takes `operand`.
    fn takes(self, operand: &Operand) -> bool {
        match self {
            Self::String => matches!(
                operand,
                Operand::Text | Operand::Literal(_) | Operand::Enum(_)
            ),
            Self::Integer => match operand {
                Operand::Integer { .. } => true,
                Operand::Literal(text) => {
                    Number::read(text).is_some_and(|held| held.fraction.is_empty())
                }
                _ => false,
            },
            Self::Number => match operand {
                Operand::Integer { .. } | Operand::Real { .. } | Operand::Decimal(_) => true,
                Operand::Literal(text) => Number::read(text).is_some(),
                _ => false,
            },
            Self::Date => matches!(
                operand,
                Operand::CivilDate | Operand::CivilDateTime | Operand::Instant
            ),
            Self::Time | Self::DateTime => {
                matches!(operand, Operand::CivilDateTime | Operand::Instant)
            }
            Self::Particle => !matches!(operand, Operand::Enum(_) | Operand::Other),
        }
    }

    /// What it takes, as a refusal says it.
    fn taken(self) -> &'static str {
        match self {
            Self::String => "a text, and a closed enum where it selects",
            Self::Integer => "an integer",
            Self::Number => "an integer, a real number or a decimal",
            Self::Date => {
                "a record:<alias> of sce:std/time/civil_date.scxml, \
                 sce:std/time/civil_date_time.scxml or sce:std/time/instant.scxml"
            }
            Self::Time | Self::DateTime => {
                "a record:<alias> of sce:std/time/civil_date_time.scxml or \
                 sce:std/time/instant.scxml"
            }
            Self::Particle => "a value another function formats",
        }
    }

    /// Whether a `.match` selects by it.
    fn selects(self) -> bool {
        match self {
            Self::String | Self::Integer | Self::Number => true,
            Self::Date | Self::Time | Self::DateTime | Self::Particle => false,
        }
    }
}

impl fmt::Display for Function {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, ":{}", self.name())
    }
}

// ── Numbers a message writes ────────────────────────────────────

/// A number a message writes in decimal digits, its fraction with no zero after its last digit, so
/// two are equal where the numbers are.
#[derive(PartialEq, Eq)]
struct Number {
    negative: bool,
    integer: String,
    fraction: String,
}

impl Number {
    /// The number `text` writes: a minus sign at most, digits with no zero before them but a lone
    /// one, and a point with digits after it or neither.
    fn read(text: &str) -> Option<Self> {
        let (negative, rest) = match text.strip_prefix('-') {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let (integer, fraction) = match rest.split_once('.') {
            Some((integer, fraction)) => (integer, Some(fraction)),
            None => (rest, None),
        };
        let digits = |run: &str| !run.is_empty() && run.bytes().all(|byte| byte.is_ascii_digit());
        let whole = digits(integer) && (integer == "0" || !integer.starts_with('0'));
        if !whole || fraction.is_some_and(|run| !digits(run)) {
            return None;
        }
        let fraction = fraction.unwrap_or_default().trim_end_matches('0');
        let zero = integer == "0" && fraction.is_empty();
        Some(Self {
            negative: negative && !zero,
            integer: integer.into(),
            fraction: fraction.into(),
        })
    }

    /// Whether a value of `operand` can be it.
    fn is_a_value_of(&self, operand: &Operand) -> bool {
        match operand {
            Operand::Integer { least, most } => {
                self.fraction.is_empty()
                    && self
                        .to_string()
                        .parse::<i128>()
                        .is_ok_and(|value| (*least..=*most).contains(&value))
            }
            Operand::Real { .. } => true,
            Operand::Decimal(ty) => {
                let scale = usize::from(ty.scale());
                self.fraction.len() <= scale
                    && format!("{}{:0<scale$}", self.integer, self.fraction)
                        .parse::<u128>()
                        .is_ok_and(|coefficient| coefficient <= ty.largest_coefficient())
            }
            Operand::Literal(text) => Self::read(text).as_ref() == Some(self),
            Operand::Text
            | Operand::Enum(_)
            | Operand::CivilDate
            | Operand::CivilDateTime
            | Operand::Instant
            | Operand::Other => false,
        }
    }
}

impl fmt::Display for Number {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.negative {
            f.write_str("-")?;
        }
        f.write_str(&self.integer)?;
        if !self.fraction.is_empty() {
            write!(f, ".{}", self.fraction)?;
        }
        Ok(())
    }
}

// ── A message ───────────────────────────────────────────────────

/// Why a message reads an argument it cannot, and the byte of it that does.
struct Refusal {
    at: usize,
    /// What the message writes that is refused.
    subject: String,
    detail: String,
}

/// A value of a message with the function that reads it, as a variable holds it.
#[derive(Clone)]
struct Resolved {
    argument: Argument,
    function: Function,
    /// The function that writes the value: itself, or the one the word before a particle has.
    writes: Function,
    /// The options that function reads, the message's literals by their names.
    options: BTreeMap<String, String>,
}

/// The plan of one message, held to the grammar and then to the arguments of its case, each refusal
/// with the byte of the text it is about.
fn compile_message(
    told: &Told<'_>,
    message: &CatalogMessage,
    case: &Case<'_>,
) -> Result<Plan, (Box<ValidationError>, usize)> {
    let syntax = |error: &str, detail: String| ValidationError::MessageSyntax {
        catalog: told.catalog.name.clone(),
        language: told.language.into(),
        case: message.case.clone(),
        error: error.into(),
        detail: told.detail(detail),
    };
    let read = match message_format::read(&message.text) {
        Ok(read) => read,
        Err(refused) => {
            let Some(first) = refused.into_iter().next() else {
                unreachable!("a message that is refused is refused for something");
            };
            let error = syntax(first.error.name(), first.error.to_string());
            return Err((Box::new(error), first.at));
        }
    };
    if let Some((shown, at)) = first_markup(&read) {
        return Err((
            Box::new(syntax(
                "Markup",
                format!(
                    "{shown} is markup, which a catalog does not hold: how a part of a text is \
                     shown is the user interface's"
                ),
            )),
            at,
        ));
    }
    Checker {
        language: told.language,
        case,
        declared: BTreeMap::new(),
    }
    .message(&read)
    .map_err(|refusal| {
        let error = ValidationError::MessageArgument {
            catalog: told.catalog.name.clone(),
            language: told.language.into(),
            case: message.case.clone(),
            subject: refusal.subject,
            detail: told.detail(refusal.detail),
        };
        (Box::new(error), refusal.at)
    })
}

/// The patterns of a message: its own, or those of its variants.
fn patterns(message: &Message) -> Vec<&Pattern> {
    match &message.body {
        Body::Pattern(pattern) => vec![pattern],
        Body::Select(select) => select.variants.iter().map(|held| &held.pattern).collect(),
    }
}

/// The first markup of a message, as it begins, and where.
fn first_markup(message: &Message) -> Option<(String, usize)> {
    patterns(message)
        .into_iter()
        .flatten()
        .find_map(|part| match part {
            Part::Markup(markup) => {
                let mark = match markup.kind {
                    message_format::MarkupKind::Open | message_format::MarkupKind::Standalone => {
                        '#'
                    }
                    message_format::MarkupKind::Close => '/',
                };
                Some((format!("{{{mark}{}}}", markup.name), markup.at))
            }
            Part::Text(_) | Part::Expression(_) => None,
        })
}

/// The arguments of one case, and the variables its message has declared so far.
struct Checker<'a> {
    language: &'a str,
    case: &'a Case<'a>,
    declared: BTreeMap<String, Resolved>,
}

impl Checker<'_> {
    fn message(mut self, message: &Message) -> Result<Plan, Refusal> {
        for declaration in &message.declarations {
            let resolved = match declaration {
                Declaration::Input { variable, function } => {
                    self.variable_of(variable, function.as_ref())?
                }
                Declaration::Local { value, .. } => self.expression(value)?,
            };
            let name = declaration.variable().name.clone();
            self.declared.insert(name, resolved);
        }
        match &message.body {
            Body::Pattern(pattern) => Ok(Plan {
                selectors: Cow::Borrowed(&[]),
                variants: vec![plan::Variant {
                    keys: Cow::Borrowed(&[]),
                    pattern: self.pattern(pattern)?.into(),
                }]
                .into(),
            }),
            Body::Select(select) => {
                let selectors = self.select(select)?;
                let mut variants = Vec::new();
                for variant in &select.variants {
                    let keys = variant.keys.iter().zip(&selectors);
                    variants.push(plan::Variant {
                        keys: keys.map(|(key, selector)| key_of(key, selector)).collect(),
                        pattern: self.pattern(&variant.pattern)?.into(),
                    });
                }
                // The order the specification's pattern selection prefers them in, whatever the
                // values: a key of the first selector decides before one of the next.
                variants.sort_by_key(|variant| variant.keys.iter().map(rank).collect::<Vec<u8>>());
                Ok(Plan {
                    selectors: selectors.into(),
                    variants: variants.into(),
                })
            }
        }
    }

    /// The texts and the placeholders of a pattern.
    fn pattern(&self, pattern: &Pattern) -> Result<Vec<plan::Part>, Refusal> {
        let mut parts = Vec::new();
        for part in pattern {
            let placed = match part {
                Part::Expression(placed) => placed,
                Part::Text(text) => {
                    parts.push(plan::Part::Text(text.clone().into()));
                    continue;
                }
                Part::Markup(_) => unreachable!("a message with markup is refused before"),
            };
            let resolved = self.expression(placed)?;
            let subject = placed.operand.as_ref().map(shown).unwrap_or_default();
            if matches!(resolved.argument.operand, Operand::Enum(_)) {
                return Err(Refusal {
                    at: placed.at,
                    detail: format!(
                        "{subject} is {}, and the name of a variant is a program's and no word \
                         of a language; select by it, and write the word in each variant",
                        resolved.argument.spelled
                    ),
                    subject,
                });
            }
            parts.push(plan::Part::Placed(resolved.placed(subject)));
        }
        Ok(parts)
    }

    /// The value of a placeholder or of a `.local`.
    fn expression(&self, expression: &Expression) -> Result<Resolved, Refusal> {
        match &expression.operand {
            Some(Value::Variable(variable)) => {
                self.variable_of(variable, expression.function.as_ref())
            }
            Some(Value::Literal(text)) => self.applied(
                Argument {
                    operand: Operand::Literal(text.clone()),
                    spelled: format!("the literal |{text}|"),
                    read: plan::Operand::Literal(text.clone().into()),
                },
                None,
                expression.function.as_ref(),
                expression.at,
                &format!("|{text}|"),
            ),
            None => {
                let subject = match &expression.function {
                    Some(function) => format!(":{}", function.name),
                    None => String::new(),
                };
                Err(Refusal {
                    at: expression.at,
                    detail: format!(
                        "{subject} is applied to nothing, and every function of the registry \
                         formats an argument"
                    ),
                    subject,
                })
            }
        }
    }

    /// A variable with the function written on it, or the one it has without.
    fn variable_of(
        &self,
        variable: &Variable,
        function: Option<&Written>,
    ) -> Result<Resolved, Refusal> {
        let subject = format!("${}", variable.name);
        if let Some(held) = self.declared.get(&variable.name) {
            return self.applied(
                held.argument.clone(),
                Some(held),
                function,
                variable.at,
                &subject,
            );
        }
        let Some(argument) = self.case.arguments.get(variable.name.as_str()) else {
            let detail = if self.case.arguments.is_empty() {
                format!(
                    "{subject} is declared by nothing in the message, and the case takes no \
                     arguments"
                )
            } else {
                let fields: Vec<&str> = self.case.arguments.keys().copied().collect();
                format!(
                    "{subject} is declared by nothing in the message and is no field of the case, \
                     whose fields are {}",
                    fields.join(", ")
                )
            };
            return Err(Refusal {
                at: variable.at,
                subject,
                detail,
            });
        };
        self.applied(argument.clone(), None, function, variable.at, &subject)
    }

    /// The function `written` applied to `argument`, which the message names `subject` at `at`. An
    /// argument a declaration gave a function keeps it, and its options, where none is written; a
    /// function written on it takes its options but those it writes itself, as the specification
    /// resolves the value of an annotated variable.
    fn applied(
        &self,
        argument: Argument,
        held: Option<&Resolved>,
        written: Option<&Written>,
        at: usize,
        subject: &str,
    ) -> Result<Resolved, Refusal> {
        let Some(written) = written else {
            if let Some(held) = held {
                return Ok(held.clone());
            }
            let Some(function) = argument.operand.function() else {
                return Err(Refusal {
                    at,
                    subject: subject.into(),
                    detail: format!(
                        "{subject} is {}, which no function of the registry takes; send the text, \
                         the number or the enum the message means",
                        argument.spelled
                    ),
                });
            };
            return Ok(Resolved {
                argument,
                function,
                writes: function,
                options: BTreeMap::new(),
            });
        };
        let Some(function) = Function::named(&written.name) else {
            return Err(Refusal {
                at: written.at,
                subject: format!(":{}", written.name),
                detail: format!(
                    ":{} is no function of the registry, which holds {}",
                    written.name,
                    Function::ALL.map(|held| held.to_string()).join(", ")
                ),
            });
        };
        let refused = |detail: String| Refusal {
            at: written.at,
            subject: function.to_string(),
            detail,
        };
        if held.is_some_and(|held| held.function == Function::Particle) {
            return Err(refused(format!(
                "{subject} is the text {} wrote, its particle in it, which no function takes",
                Function::Particle
            )));
        }
        if !function.takes(&argument.operand) {
            return Err(refused(format!(
                "{function} takes {}, and {subject} is {}",
                function.taken(),
                argument.spelled
            )));
        }
        if function == Function::Particle && self.language.split('-').next() != Some("ko") {
            return Err(refused(format!(
                "{function} writes a particle of Korean, and the catalog is in '{}'",
                self.language
            )));
        }
        let mut options = held.map(|held| held.options.clone()).unwrap_or_default();
        let chooses = matches!(function, Function::Integer | Function::Number);
        let own = |option: &NamedOption| option.name.to_string() == SELECT;
        if let Some(select) = options.get(SELECT).filter(|_| chooses) {
            if !written.options.iter().any(own) {
                return Err(Refusal {
                    at: written.at,
                    subject: SELECT.into(),
                    detail: format!(
                        "{subject} has the option {SELECT}={select}, which {function} does not \
                         take from it: how a number selects is written on the function it selects \
                         by; write {SELECT} on {function}"
                    ),
                });
            }
        }
        if function == Function::Integer {
            for dropped in [LEAST_FRACTION, MOST_FRACTION, LEAST_SIGNIFICANT] {
                options.remove(dropped);
            }
        }
        for option in &written.options {
            let value = option_value(function, option)?;
            options.insert(option.name.to_string(), value);
        }
        if function == Function::Particle && !options.contains_key(PAIR) {
            return Err(refused(format!(
                "{function} writes one of the pairs of particles its option {PAIR} names, and \
                 none is written"
            )));
        }
        let writes = match function {
            Function::Particle => held
                .map(|held| held.writes)
                .or_else(|| argument.operand.function())
                .unwrap_or(Function::String),
            Function::String
            | Function::Integer
            | Function::Number
            | Function::Date
            | Function::Time
            | Function::DateTime => function,
        };
        let resolved = Resolved {
            argument,
            function,
            writes,
            options,
        };
        resolved
            .digits_agree()
            .map_err(|(subject, detail)| Refusal {
                at: written.at,
                subject: subject.into(),
                detail,
            })?;
        Ok(resolved)
    }

    /// The selectors of a `.match`, each by a function that selects, each key one of its
    /// selector's, and each plural category a selector's numbers have given a variant.
    fn select(&self, select: &Select) -> Result<Vec<Placed>, Refusal> {
        let mut classes = Vec::new();
        let mut selectors = Vec::new();
        for (place, selector) in select.selectors.iter().enumerate() {
            let resolved = self.variable_of(selector, None)?;
            let named = format!("${}", selector.name);
            if !resolved.function.selects() {
                return Err(Refusal {
                    at: selector.at,
                    detail: format!(
                        "{named} is read by {}, which formats a value and selects by none",
                        resolved.function
                    ),
                    subject: named,
                });
            }
            let reached = resolved.categories(self.language);
            let mut written: Vec<&str> = Vec::new();
            for variant in &select.variants {
                let Some(Key::Literal(key)) = variant.keys.get(place) else {
                    continue;
                };
                resolved
                    .chosen_by(key, self.language, reached.as_deref())
                    .map_err(|why| Refusal {
                        at: variant.at,
                        subject: key.clone(),
                        detail: format!("the key '{key}' of the selector {named} {why}"),
                    })?;
                if !written.contains(&key.as_str()) {
                    written.push(key);
                }
            }
            classes.push(match reached {
                Some(reached) => reached.into_iter().map(Class::Category).collect(),
                None => resolved.classes(&written),
            });
            selectors.push(resolved.placed(named));
        }
        self.covered(select, &classes)?;
        Ok(selectors)
    }

    /// Whether each combination of what the selectors read, one of its `classes` of each, is
    /// written for: the variant it chooses has, at each selector of a plural category, that
    /// category for its key, or `*` for `other`.
    fn covered(&self, select: &Select, classes: &[Vec<Class<'_>>]) -> Result<(), Refusal> {
        let plural = |class: &Class<'_>| matches!(class, Class::Category(_));
        if !classes.iter().flatten().any(plural) {
            return Ok(());
        }
        let count = classes
            .iter()
            .try_fold(1usize, |count, held| count.checked_mul(held.len()));
        let Some(count) = count.filter(|count| *count <= MOST_COMBINATIONS) else {
            return Err(Refusal {
                at: select.selectors[0].at,
                subject: format!("${}", select.selectors[0].name),
                detail: format!(
                    "its selectors read more than {MOST_COMBINATIONS} combinations of values, which \
                     no check of its variants counts; part it in messages"
                ),
            });
        };
        for combination in 0..count {
            let mut left = combination;
            let chosen: Vec<&Class<'_>> = classes
                .iter()
                .rev()
                .map(|held| {
                    let class = &held[left % held.len()];
                    left /= held.len();
                    class
                })
                .collect::<Vec<_>>()
                .into_iter()
                .rev()
                .collect();
            let variant = select
                .variants
                .iter()
                .filter_map(|variant| {
                    let ranks: Option<Vec<u8>> = variant
                        .keys
                        .iter()
                        .zip(&chosen)
                        .map(|(key, class)| class.rank(key))
                        .collect();
                    Some((ranks?, variant))
                })
                .min_by(|(left, _), (right, _)| left.cmp(right))
                .map(|(_, variant)| variant);
            let unwritten = chosen.iter().enumerate().find_map(|(place, class)| {
                let Class::Category(category) = class else {
                    return None;
                };
                let key = variant.and_then(|variant| variant.keys.get(place));
                let held = match key {
                    Some(Key::Literal(_)) => true,
                    Some(Key::Any) => *category == "other",
                    None => false,
                };
                (!held).then_some((place, *category))
            });
            let Some((place, category)) = unwritten else {
                continue;
            };
            let selector = &select.selectors[place];
            let categories: Vec<String> = classes[place].iter().map(Class::to_string).collect();
            let beside = if chosen.len() > 1 {
                let values: Vec<String> = chosen.iter().map(|class| class.to_string()).collect();
                format!(" where the selectors read {}", values.join(", "))
            } else {
                String::new()
            };
            return Err(Refusal {
                at: selector.at,
                subject: category.into(),
                detail: format!(
                    "no variant is written for '{category}' of the selector ${}{beside}; the \
                     categories its numbers have in '{}' are {}, and a number of one chooses a \
                     variant of its own",
                    selector.name,
                    self.language,
                    categories.join(", ")
                ),
            });
        }
        Ok(())
    }
}

/// The most combinations of values a choice is held to write a variant for.
const MOST_COMBINATIONS: usize = 100_000;

/// The values of a selector that one key chooses alike.
enum Class<'k> {
    /// The numbers of a plural category.
    Category(&'static str),
    /// The value a key names.
    Value(&'k str),
    /// Every value no key names.
    Rest,
}

impl Class<'_> {
    /// How near `key` is to a value of it, nearest first; `None` for a key that does not choose it.
    fn rank(&self, key: &Key) -> Option<u8> {
        match key {
            Key::Any => Some(1),
            Key::Literal(key) => match self {
                Class::Category(name) => (name == key).then_some(0),
                Class::Value(value) => (value == key).then_some(0),
                Class::Rest => None,
            },
        }
    }
}

impl fmt::Display for Class<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Class::Category(name) => f.write_str(name),
            Class::Value(value) => write!(f, "|{value}|"),
            Class::Rest => f.write_str("any other value"),
        }
    }
}

/// The key `key` of `selector`, as the host holds a value to it.
fn key_of(key: &Key, selector: &Placed) -> plan::Key {
    let Key::Literal(written) = key else {
        return plan::Key::Any;
    };
    match selector.writes {
        Writes::Number(_) => match named(written) {
            Some(category) => plan::Key::Category(category),
            None => plan::Key::Number(written.clone().into()),
        },
        Writes::Text | Writes::Date(_) | Writes::Time(..) | Writes::DateTime(..) => {
            plan::Key::Text(written.clone().into())
        }
    }
}

/// How near a key that chooses a value is to it, nearest first: the value itself, its category,
/// every value.
fn rank(key: &plan::Key) -> u8 {
    match key {
        plan::Key::Number(_) | plan::Key::Text(_) => 0,
        plan::Key::Category(_) => 1,
        plan::Key::Any => 2,
    }
}

/// A count of digits an option writes, or a scale.
fn places(count: u32) -> i16 {
    i16::try_from(count).expect("a count of at most 99 digits")
}

/// How a message writes a value.
fn shown(value: &Value) -> String {
    match value {
        Value::Literal(text) => {
            let escaped = text.replace('\\', "\\\\").replace('|', "\\|");
            format!("|{escaped}|")
        }
        Value::Variable(variable) => format!("${}", variable.name),
    }
}

/// The literal an option of `function` is given, or why it is none the option accepts.
fn option_value(function: Function, option: &NamedOption) -> Result<String, Refusal> {
    let name = option.name.to_string();
    let refused = |detail: String| Refusal {
        at: option.at,
        subject: name.clone(),
        detail,
    };
    let Some(accepts) = function.option(&name) else {
        let defined: Vec<&str> = function
            .options()
            .into_iter()
            .flatten()
            .map(|(held, _)| *held)
            .collect();
        let whose = if defined.is_empty() {
            "has none".to_string()
        } else {
            format!("has {}", defined.join(", "))
        };
        return Err(refused(format!(
            "{name} is no option of {function}, which {whose}"
        )));
    };
    let value = match &option.value {
        Value::Literal(value) => value,
        Value::Variable(variable) => {
            return Err(refused(format!(
                "the option {name} is given the variable ${}, and an option of a catalog is a \
                 literal, so what a message writes is known when it is built",
                variable.name
            )))
        }
    };
    match accepts {
        Accepts::OneOf(values) if values.contains(&value.as_str()) => Ok(value.clone()),
        Accepts::OneOf(values) => Err(refused(format!(
            "the option {name} of {function} takes {}, and is given '{value}'",
            values.join(", ")
        ))),
        Accepts::Digits { least } => {
            let counted = Number::read(value)
                .filter(|held| held.to_string() == *value)
                .and_then(|held| held.to_string().parse::<u32>().ok())
                .is_some_and(|count| (least..=MOST_DIGITS).contains(&count));
            if counted {
                Ok(value.clone())
            } else {
                Err(refused(format!(
                    "the option {name} of {function} takes a count from {least} to \
                     {MOST_DIGITS}, and is given '{value}'"
                )))
            }
        }
    }
}

impl Resolved {
    /// The count a digit size option is given.
    fn count(&self, option: &str) -> Option<u32> {
        self.options.get(option).and_then(|held| held.parse().ok())
    }

    /// The least and the most digits after the point it writes. Where no option counts them, a
    /// decimal has its scale, and another number as many as it has up to three, the digits of CLDR's
    /// decimal pattern, or none where an increment rounds at one place.
    fn fraction_digits(&self) -> (u32, u32) {
        let unwritten = match &self.argument.operand {
            Operand::Decimal(ty) => (u32::from(ty.scale()), u32::from(ty.scale())),
            Operand::Integer { .. } => (0, 0),
            _ if self.writes == Function::Integer || self.rounds_by_increment() => (0, 0),
            _ => (0, 3),
        };
        match (self.count(LEAST_FRACTION), self.count(MOST_FRACTION)) {
            (Some(least), Some(most)) => (least, most),
            (Some(least), None) => (least, least.max(unwritten.1)),
            (None, Some(most)) => (most.min(unwritten.0), most),
            (None, None) => unwritten,
        }
    }

    /// Whether it rounds to a multiple of more than one of its last place.
    fn rounds_by_increment(&self) -> bool {
        let increment = self.options.get(ROUNDING_INCREMENT);
        increment.is_some_and(|held| held != "1")
    }

    /// Whether its counts of digits are of one number: a least past its most is of none, and an
    /// increment other than 1 rounds at one place, so at a count of fraction digits that is fixed
    /// and at no count of significant digits. The refusal names the option.
    fn digits_agree(&self) -> Result<(), (&'static str, String)> {
        for (least, most) in [
            (LEAST_FRACTION, MOST_FRACTION),
            (LEAST_SIGNIFICANT, MOST_SIGNIFICANT),
        ] {
            if let (Some(low), Some(high)) = (self.count(least), self.count(most)) {
                if low > high {
                    return Err((
                        least,
                        format!("{least} is {low}, and {most}, which it is no more than, {high}"),
                    ));
                }
            }
        }
        if !self.rounds_by_increment() || self.function == Function::Integer {
            return Ok(());
        }
        if let Some(counted) = [LEAST_SIGNIFICANT, MOST_SIGNIFICANT]
            .into_iter()
            .find(|option| self.options.contains_key(*option))
        {
            return Err((
                ROUNDING_INCREMENT,
                format!(
                    "{ROUNDING_INCREMENT} rounds at a place after the point, and {counted} counts \
                     significant digits"
                ),
            ));
        }
        let (least, most) = self.fraction_digits();
        if least == most {
            return Ok(());
        }
        Err((
            ROUNDING_INCREMENT,
            format!(
                "{ROUNDING_INCREMENT} rounds at one place, and the number has from {least} to \
                 {most} fraction digits; write {LEAST_FRACTION} and {MOST_FRACTION} the same"
            ),
        ))
    }

    /// The plural categories its numbers have in `language`, where it selects by them: the cardinal
    /// ones, or the ordinal ones under `select=ordinal`. `None` for a selector of another value.
    fn categories(&self, language: &str) -> Option<Vec<&'static str>> {
        let numbers = match (self.function, &self.argument.operand) {
            (Function::Integer, _) => Numbers::Integers,
            (Function::Number, Operand::Decimal(ty)) => Numbers::Decimals(*ty, self.digits()),
            (Function::Number, _) => Numbers::Any,
            (
                Function::String
                | Function::Date
                | Function::Time
                | Function::DateTime
                | Function::Particle,
                _,
            ) => return None,
        };
        match self.options.get(SELECT).map(String::as_str) {
            Some("exact") => None,
            select => Some(plural::reached(
                language,
                select == Some("ordinal"),
                &numbers,
            )),
        }
    }

    /// What the host writes of it where the message writes it `written`: its value, the function
    /// with each option resolved, and the particle after it.
    fn placed(&self, written: String) -> Placed {
        let option = |name: &str| self.options.get(name).map(String::as_str);
        let length = match option("length") {
            Some("long") => Length::Long,
            Some("short") => Length::Short,
            _ => Length::Medium,
        };
        let precision = match option("precision") {
            Some("second") => Precision::Second,
            _ => Precision::Minute,
        };
        let writes = match self.writes {
            Function::String => Writes::Text,
            Function::Integer | Function::Number => Writes::Number(self.number_options()),
            Function::Date => Writes::Date(length),
            Function::Time => Writes::Time(length, precision),
            Function::DateTime => Writes::DateTime(length, precision),
            Function::Particle => unreachable!("a particle follows what another function writes"),
        };
        let pair = match option(PAIR) {
            Some("topic") => Some(Pair::Topic),
            Some("subject") => Some(Pair::Subject),
            Some("object") => Some(Pair::Object),
            Some("with") => Some(Pair::With),
            Some("toward") => Some(Pair::Toward),
            _ => None,
        };
        Placed {
            operand: self.argument.read.clone(),
            written: written.into(),
            writes,
            particle: pair,
        }
    }

    /// How its options write a number, and what a choice reads of it.
    fn number_options(&self) -> NumberOptions {
        let option = |name: &str| self.options.get(name).map(String::as_str);
        NumberOptions {
            digits: self.digits(),
            least_integer: self.count("minimumIntegerDigits").map_or(1, places),
            sign: match option("signDisplay") {
                Some("always") => SignDisplay::Always,
                Some("exceptZero") => SignDisplay::ExceptZero,
                Some("negative") => SignDisplay::Negative,
                Some("never") => SignDisplay::Never,
                _ => SignDisplay::Auto,
            },
            grouping: match option("useGrouping") {
                Some("always") => Grouping::Always,
                Some("never") => Grouping::Never,
                Some("min2") => Grouping::Min2,
                _ => Grouping::Auto,
            },
            select: match option(SELECT) {
                Some("ordinal") => plan::Select::Ordinal,
                Some("exact") => plan::Select::Exact,
                _ => plan::Select::Plural,
            },
        }
    }

    /// How many digits its options write a number with.
    fn digits(&self) -> Digits {
        let (least, most) = self.fraction_digits();
        let significant = match (self.count(LEAST_SIGNIFICANT), self.count(MOST_SIGNIFICANT)) {
            (None, None) => None,
            (least, most) => Some((
                places(least.unwrap_or(1)),
                places(most.unwrap_or(MOST_DIGITS)),
            )),
        };
        let option = |name: &str| self.options.get(name).map(String::as_str);
        let unsigned = SignedRoundingMode::Unsigned;
        Digits {
            least_fraction: places(least),
            most_fraction: places(most),
            significant,
            priority: match option("roundingPriority") {
                Some("morePrecision") => Priority::More,
                Some("lessPrecision") => Priority::Less,
                _ => Priority::Auto,
            },
            increment: match option(ROUNDING_INCREMENT) {
                Some("2") => (RoundingIncrement::MultiplesOf2, 0),
                Some("5") => (RoundingIncrement::MultiplesOf5, 0),
                Some("10") => (RoundingIncrement::MultiplesOf1, 1),
                Some("20") => (RoundingIncrement::MultiplesOf2, 1),
                Some("25") => (RoundingIncrement::MultiplesOf25, 0),
                Some("50") => (RoundingIncrement::MultiplesOf5, 1),
                Some("100") => (RoundingIncrement::MultiplesOf1, 2),
                Some("200") => (RoundingIncrement::MultiplesOf2, 2),
                Some("250") => (RoundingIncrement::MultiplesOf25, 1),
                Some("500") => (RoundingIncrement::MultiplesOf5, 2),
                Some("1000") => (RoundingIncrement::MultiplesOf1, 3),
                Some("2000") => (RoundingIncrement::MultiplesOf2, 3),
                Some("2500") => (RoundingIncrement::MultiplesOf25, 2),
                Some("5000") => (RoundingIncrement::MultiplesOf5, 3),
                _ => (RoundingIncrement::MultiplesOf1, 0),
            },
            mode: match option("roundingMode") {
                Some("ceil") => SignedRoundingMode::Ceil,
                Some("floor") => SignedRoundingMode::Floor,
                Some("expand") => unsigned(UnsignedRoundingMode::Expand),
                Some("trunc") => unsigned(UnsignedRoundingMode::Trunc),
                Some("halfCeil") => SignedRoundingMode::HalfCeil,
                Some("halfFloor") => SignedRoundingMode::HalfFloor,
                Some("halfTrunc") => unsigned(UnsignedRoundingMode::HalfTrunc),
                Some("halfEven") => unsigned(UnsignedRoundingMode::HalfEven),
                _ => unsigned(UnsignedRoundingMode::HalfExpand),
            },
            strips_zeros_of_an_integer: option("trailingZeroDisplay") == Some("stripIfInteger"),
        }
    }

    /// The values a selector of no plural category tells apart by the keys `written` for it.
    fn classes<'k>(&self, written: &[&'k str]) -> Vec<Class<'k>> {
        let rest = match &self.argument.operand {
            Operand::Enum(variants) => variants.len() > written.len(),
            Operand::Literal(_) => written.is_empty(),
            _ => true,
        };
        written
            .iter()
            .map(|key| Class::Value(key))
            .chain(rest.then_some(Class::Rest))
            .collect()
    }

    /// Whether a value of it can choose the key `key`, or why none does, `reached` the plural
    /// categories its numbers have in `language`.
    fn chosen_by(&self, key: &str, language: &str, reached: Option<&[&str]>) -> Result<(), String> {
        match self.function {
            Function::String => match &self.argument.operand {
                Operand::Enum(variants) if !variants.iter().any(|held| held == key) => {
                    Err(format!(
                        "is no variant of {}, whose variants are {}",
                        self.argument.spelled,
                        variants.join(", ")
                    ))
                }
                Operand::Literal(text) if message_format::nfc(text) != key => {
                    Err(format!("is not {}", self.argument.spelled))
                }
                _ => Ok(()),
            },
            Function::Integer | Function::Number => self.chosen_by_number(key, language, reached),
            Function::Date | Function::Time | Function::DateTime | Function::Particle => {
                unreachable!("a selector is read by a function that selects")
            }
        }
    }

    fn chosen_by_number(
        &self,
        key: &str,
        language: &str,
        reached: Option<&[&str]>,
    ) -> Result<(), String> {
        if plural::names().contains(&key) {
            return match reached {
                None => Err(format!(
                    "is a plural category, and {SELECT}=exact selects by the number alone"
                )),
                Some(held) if held.contains(&key) => Ok(()),
                Some(held) => Err(format!(
                    "is a plural category no number it reads has in '{language}'; the ones they \
                     have are {}",
                    held.join(", ")
                )),
            };
        }
        let Some(number) = Number::read(key) else {
            return Err(if reached.is_none() {
                "is no number".into()
            } else {
                format!(
                    "is neither a plural category, which are {}, nor a number",
                    plural::names().join(", ")
                )
            });
        };
        let shortest = number.to_string();
        if shortest != key {
            return Err(format!("is a number written '{shortest}'"));
        }
        if number.is_a_value_of(&self.argument.operand) {
            Ok(())
        } else {
            Err(format!(
                "is no value of {}, so nothing chooses it",
                self.argument.spelled
            ))
        }
    }
}

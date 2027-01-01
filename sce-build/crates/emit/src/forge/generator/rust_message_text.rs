// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The Rust units of a build's messages (docs/adr/0158, D5): the languages its deployment supports
//! (`languages.rs`), one type for the whole application, and of each message set the text of every case
//! in each of them (`<message set>_text.rs`).
//!
//! A text is the plan the build compiled it to ([`crate::forge::message_catalog`]), printed as a
//! constant: a host parses no message, and no case of the set is without a text in a language, since the
//! match over the two would not compile.

use std::path::Path;

use crate::filters::to_snake_case;
use crate::forge::composed_lowering::rust_case_ident;
use crate::forge::error::{ForgeError, GenerateError};
use crate::forge::local_spelling::event_schema_field_ident;
use crate::forge::message_catalog::text::{
    Digits, Key, NumberOptions, Operand, Part, Placed, Plan, SignedRoundingMode, Variant, Writes,
    CLDR_VERSION,
};
use crate::forge::message_catalog::{Held, MessageSet, SetCase, SetType, UNICODE_VERSION};
use crate::forge::unit_names::{enum_qualified_type, union_unit_type};
use crate::generator::{self, Language};
use crate::literal_escape::escape_rust;
use crate::mesh::deploy::LanguagesConfig;
use crate::rust_derive_policy::RustDeriveCategory;

/// A file of the build: its name and its text.
type File = (String, String);

/// The templates the units are written by.
pub(crate) struct Printer {
    env: minijinja::Environment<'static>,
}

impl Printer {
    pub(crate) fn new(template_dir: &Path) -> Result<Self, ForgeError> {
        let mut env = generator::new_env();
        generator::load_templates(&mut env, &template_dir.join("forge/rust"), Language::Rust)?;
        Ok(Self { env })
    }

    /// The unit of the languages a deployment supports.
    pub(crate) fn languages(&self, languages: &LanguagesConfig) -> Result<File, ForgeError> {
        let held: Vec<serde_json::Value> = languages
            .supported
            .iter()
            .map(|tag| {
                serde_json::json!({
                    "tag": tag,
                    "ident": language_ident(tag),
                    "default": *tag == languages.default,
                })
            })
            .collect();
        let text = self.render(
            "languages.rs.jinja2",
            serde_json::json!({
                "languages": held,
                "supported_language_derives_attr":
                    RustDeriveCategory::SupportedLanguage.derives_attr(),
            }),
        )?;
        Ok(("languages.rs".into(), text))
    }

    /// The unit of the message set `set`.
    pub(crate) fn message_set(&self, set: &MessageSet) -> Result<File, ForgeError> {
        let (set_type, storage) = match set.ty {
            SetType::Enum => (enum_qualified_type(&set.name, Language::Rust), false),
            SetType::Union { holds_storage } => {
                (union_unit_type(&set.name, Language::Rust), holds_storage)
            }
        };
        let module = to_snake_case(set.name.clone());
        let text = self.render(
            "message_text.rs.jinja2",
            serde_json::json!({
                "set_name": set.name,
                "module": module,
                "set_type": set_type,
                "storage": storage,
                "unicode_version": UNICODE_VERSION,
                "cldr_version": CLDR_VERSION,
                "cases": set.cases.iter().map(case).collect::<Vec<_>>(),
            }),
        )?;
        Ok((format!("{module}_text.rs"), text))
    }

    fn render(&self, name: &str, context: serde_json::Value) -> Result<String, ForgeError> {
        let template = self.env.get_template(name).map_err(|e| {
            ForgeError::from(GenerateError::TemplateLoad(format!("{name} (rust): {e}")))
        })?;
        template.render(context).map_err(|e| {
            ForgeError::from(GenerateError::TemplateRender(format!("{name} (rust): {e}")))
        })
    }
}

/// The variant of `Language` that is the language `tag`: its subtags, each with a capital first, so
/// `EnAu` is `en-AU` and `Es419` is `es-419`. No two tags of registered subtags are one name; two that
/// are would be two variants of it, which the unit does not compile with.
fn language_ident(tag: &str) -> String {
    tag.split('-')
        .map(|subtag| {
            let (first, rest) = subtag.split_at(1);
            format!("{}{}", first.to_uppercase(), rest.to_lowercase())
        })
        .collect()
}

fn case(case: &SetCase) -> serde_json::Value {
    let mut plans: Vec<(&Plan, Vec<String>)> = Vec::new();
    for (language, plan) in &case.plans {
        let language = language_ident(language);
        match plans.iter_mut().find(|(held, _)| *held == plan) {
            Some((_, languages)) => languages.push(language),
            None => plans.push((plan, vec![language])),
        }
    }
    let plans: Vec<serde_json::Value> = plans
        .into_iter()
        .map(|(held, languages)| serde_json::json!({ "languages": languages, "text": plan(held) }))
        .collect();
    let arguments: Vec<String> = case
        .arguments
        .iter()
        .map(|(id, held)| argument(id, *held))
        .collect();
    serde_json::json!({
        "ident": rust_case_ident(&case.name),
        "record": case.record,
        "plans": plans,
        "arguments": arguments,
    })
}

/// The value the formatter reads of the field `id` of a case's `record`.
fn argument(id: &str, held: Held) -> String {
    let field = event_schema_field_ident(id, Language::Rust);
    let of = |names: &[&str]| {
        names
            .iter()
            .map(|name| format!("{name}: record.{field}.{name}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let date = || format!("text::CivilDate {{ {} }}", of(&["year", "month", "day"]));
    match held {
        Held::Text => format!("text::Value::Text(&record.{field})"),
        Held::Integer => format!("text::Value::Integer(i128::from(record.{field}))"),
        Held::Real => format!("text::Value::Real(record.{field})"),
        Held::Single => format!("text::Value::Single(record.{field})"),
        Held::Decimal { scale } => format!(
            "text::Value::Decimal {{ coefficient: \
             ::sce_forge_runtime::portable::decimal::Decimal::coefficient(record.{field}), \
             scale: {scale} }}"
        ),
        Held::Enum => format!("text::Value::Text(record.{field}.declared_name())"),
        Held::CivilDate => format!("text::Value::Date({})", date()),
        Held::CivilDateTime => format!(
            "text::Value::DateTime(text::CivilDateTime {{ date: {}, {} }})",
            date(),
            of(&["hour", "minute", "second"])
        ),
        Held::Instant => format!("text::Value::Instant {{ {} }}", of(&["utc_ms"])),
    }
}

// ── A plan as a constant ────────────────────────────────────────

fn plan(plan: &Plan) -> String {
    format!(
        "text::Plan {{ selectors: {}, variants: {} }}",
        list(plan.selectors.iter().map(placed)),
        list(plan.variants.iter().map(variant))
    )
}

/// A list a constant borrows.
fn list(items: impl Iterator<Item = String>) -> String {
    format!(
        "::std::borrow::Cow::Borrowed(&[{}])",
        items.collect::<Vec<_>>().join(", ")
    )
}

fn characters(text: &str) -> String {
    format!(
        "::std::borrow::Cow::Borrowed(\"{}\")",
        escape_rust(text.to_string())
    )
}

fn variant(variant: &Variant) -> String {
    let keys = variant.keys.iter().map(|key| match key {
        Key::Any => "text::Key::Any".to_string(),
        Key::Category(category) => {
            format!("text::Key::Category(text::plural::PluralCategory::{category:?})")
        }
        Key::Number(digits) => format!("text::Key::Number({})", characters(digits)),
        Key::Text(name) => format!("text::Key::Text({})", characters(name)),
    });
    let pattern = variant.pattern.iter().map(|part| match part {
        Part::Text(written) => format!("text::Part::Text({})", characters(written)),
        Part::Placed(held) => format!("text::Part::Placed({})", placed(held)),
    });
    format!(
        "text::Variant {{ keys: {}, pattern: {} }}",
        list(keys),
        list(pattern)
    )
}

fn placed(placed: &Placed) -> String {
    let operand = match &placed.operand {
        Operand::Argument(place) => format!("text::Operand::Argument({place})"),
        Operand::Literal(written) => format!("text::Operand::Literal({})", characters(written)),
    };
    let writes = match &placed.writes {
        Writes::Text => "text::Writes::Text".to_string(),
        Writes::Number(options) => format!("text::Writes::Number({})", number(options)),
        Writes::Date(length) => format!("text::Writes::Date(text::Length::{length:?})"),
        Writes::Time(length, precision) => {
            format!("text::Writes::Time(text::Length::{length:?}, text::Precision::{precision:?})")
        }
        Writes::DateTime(length, precision) => format!(
            "text::Writes::DateTime(text::Length::{length:?}, text::Precision::{precision:?})"
        ),
    };
    let particle = match placed.particle {
        None => "None".to_string(),
        Some(pair) => format!("Some(text::Pair::{pair:?})"),
    };
    format!(
        "text::Placed {{ operand: {operand}, written: {}, writes: {writes}, particle: {particle} }}",
        characters(&placed.written)
    )
}

/// A variant of no value is written by the name its `Debug` gives, which is the variant's own.
fn number(options: &NumberOptions) -> String {
    let NumberOptions {
        digits,
        least_integer,
        sign,
        grouping,
        select,
    } = options;
    let Digits {
        least_fraction,
        most_fraction,
        significant,
        priority,
        increment: (increment, above),
        mode,
        strips_zeros_of_an_integer,
    } = digits;
    let mode = match mode {
        SignedRoundingMode::Unsigned(mode) => {
            format!("Unsigned(text::UnsignedRoundingMode::{mode:?})")
        }
        signed => format!("{signed:?}"),
    };
    format!(
        "text::NumberOptions {{ digits: text::Digits {{ least_fraction: {least_fraction}, \
         most_fraction: {most_fraction}, significant: {significant:?}, \
         priority: text::Priority::{priority:?}, \
         increment: (text::RoundingIncrement::{increment:?}, {above}), \
         mode: text::SignedRoundingMode::{mode}, \
         strips_zeros_of_an_integer: {strips_zeros_of_an_integer} }}, \
         least_integer: {least_integer}, sign: text::SignDisplay::{sign:?}, \
         grouping: text::Grouping::{grouping:?}, select: text::Select::{select:?} }}"
    )
}

#[cfg(test)]
mod tests {
    use super::language_ident;

    #[test]
    fn a_language_is_named_by_its_subtags() {
        for (tag, ident) in [
            ("en", "En"),
            ("en-AU", "EnAu"),
            ("zh-Hant", "ZhHant"),
            ("es-419", "Es419"),
            ("sl-1994", "Sl1994"),
            ("und", "Und"),
        ] {
            assert_eq!(language_ident(tag), ident);
        }
    }
}

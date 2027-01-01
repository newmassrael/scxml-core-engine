// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A message catalog is checked against its message set when it is read (docs/adr/0158, D1 to
//! D4): every case has a message and every message a case, each message is one of MessageFormat 2,
//! and what it reads is an argument of its case, by a function that takes it. Each refusal is
//! held by its code, what it is about and the row it is on, beside the catalogs that are
//! accepted, and every backend refuses to generate one alone.
//!
//! The message sets are under `sce-build/tests/fixtures/message_catalog/`; each catalog is
//! written here.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::message_catalog;
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::generator::Language;
use sce_build::{DocumentLabel, ForgeCompileOptions};

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

/// A message for each case of `shop_messages.scxml`, valid in every language.
const MESSAGES: [(&str, &str); 6] = [
    ("cartEmpty", "-"),
    ("cartItems", "{$count}"),
    ("paidTo", "{$name}"),
    ("total", "{$amount}"),
    ("visit", "{$at}"),
    ("sent", "-"),
];

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/message_catalog")
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// A catalog in `language` of the message set `src`, a document of `kind`, with `messages`.
fn catalog_of(kind: &str, src: &str, language: &str, messages: &[(&str, &str)]) -> String {
    let messages: String = messages
        .iter()
        .map(|(case, text)| {
            format!(
                "    <sce:message case=\"{case}\">{}</sce:message>\n",
                escaped(text)
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="message-catalog" name="probe" xml:lang="{language}">
  <sce:import kind="{kind}" src="{src}" as="Messages"/>
  <sce:messages of="Messages">
{messages}  </sce:messages>
</scxml>"#
    )
}

/// The shop's catalog in `language`, the message of `case` being `text`.
fn shop(language: &str, case: &str, text: &str) -> String {
    let messages = MESSAGES.map(|(held, plain)| (held, if held == case { text } else { plain }));
    catalog_of("union", "shop_messages.scxml", language, &messages)
}

/// What the build asks of a catalog: that it reads, and agrees with its message set.
fn checked(text: &str) -> Result<(), Located<ForgeError>> {
    let parsed = parse_forge_with_imports(text, LABEL)?.expect("a forge document");
    assert!(
        matches!(parsed.document, ForgeDocument::MessageCatalog(_)),
        "{:?}",
        parsed.document.kind()
    );
    message_catalog::check(&parsed, &fixture_dir(), LABEL.diagnostic_label)
}

/// The refusal of a catalog: its code, what it is about, and its message.
fn refusal(text: &str) -> (DiagnosticCode, String, String) {
    let refused = checked(text).expect_err(text);
    let record = &refused.error.to_diagnostics()[0];
    (
        record.code,
        record.actual.clone().unwrap_or_default(),
        record.message.clone(),
    )
}

/// Each catalog of `refused`, a message of a case in a language, is refused by `code` about the
/// token beside it, in words that hold the last.
fn each_is_refused(code: DiagnosticCode, refused: &[(&str, &str, &str, &str, &str)]) {
    for (language, case, text, about, words) in refused {
        let (found, actual, message) = refusal(&shop(language, case, text));
        assert_eq!(found, code, "{text}: {message}");
        assert_eq!(actual, *about, "{text}: {message}");
        assert!(message.contains(words), "{text}: {message}");
        assert!(
            message.contains(&format!("in '{language}'")) && message.contains(case),
            "the catalog's language and the case are named: {message}"
        );
    }
}

// ── The catalog and its message set (D1, D2) ───────────────────────────────

#[test]
fn a_catalog_and_its_message_set_are_one_to_one() {
    let without: Vec<_> = MESSAGES
        .into_iter()
        .filter(|(case, _)| *case != "paidTo")
        .collect();
    let mut stray = MESSAGES.to_vec();
    stray.push(("paidFor", "-"));
    let mut twice = MESSAGES.to_vec();
    twice.push(("paidTo", "-"));
    for (messages, about, words) in [
        (without, "paidTo", "the case 'paidTo' has no message"),
        (stray, "paidFor", "'paidFor' is no case of 'Messages'"),
        (twice, "paidTo", "the case 'paidTo' has two messages"),
    ] {
        let text = catalog_of("union", "shop_messages.scxml", "en", &messages);
        let (code, actual, message) = refusal(&text);
        assert_eq!(code, DiagnosticCode::ValidationMessageCatalog, "{message}");
        assert_eq!(actual, about, "{message}");
        assert!(message.contains(words), "{message}");
    }
}

/// A message set whose messages take no arguments is its enum, and an open enum, which holds a
/// number no message is of, is none (D1).
#[test]
fn a_message_set_is_a_closed_enum_or_a_union_over_one() {
    let messages = [("mail", "By mail."), ("courier", "By courier.")];
    checked(&catalog_of("enum", "channel.scxml", "en", &messages)).expect("a closed enum");

    let (code, actual, message) =
        refusal(&catalog_of("enum", "channel_open.scxml", "en", &messages));
    assert_eq!(code, DiagnosticCode::ValidationMessageCatalog, "{message}");
    assert_eq!(actual, "Messages", "{message}");
    assert!(message.contains("an open enum"), "{message}");

    let (code, _, message) = refusal(&catalog_of("enum", "channel.scxml", "en", &messages[..1]));
    assert_eq!(code, DiagnosticCode::ValidationMessageCatalog, "{message}");
    assert!(message.contains("'courier' has no message"), "{message}");

    let message_of_none = [("mail", "By mail, {$name}."), ("courier", "-")];
    let (code, actual, message) =
        refusal(&catalog_of("enum", "channel.scxml", "en", &message_of_none));
    assert_eq!(code, DiagnosticCode::ValidationMessageArgument, "{message}");
    assert_eq!(actual, "$name", "{message}");
    assert!(message.contains("takes no arguments"), "{message}");

    let unimported = shop("en", "sent", "-").replace("of=\"Messages\"", "of=\"Others\"");
    let (code, actual, message) = refusal(&unimported);
    assert_eq!(
        code,
        DiagnosticCode::ValidationAttributeRuleViolated,
        "{message}"
    );
    assert_eq!(actual, "Others", "{message}");
}

#[test]
fn a_catalog_is_of_one_language_in_its_canonical_form() {
    for language in ["en", "en-GB", "zh-Hant", "sl-rozaj", "und"] {
        checked(&shop(language, "sent", "-")).unwrap_or_else(|e| panic!("{language}: {e:?}"));
    }
    for (language, words) in [
        ("EN-gb", "canonical form is 'en-GB'"),
        // An alias CLDR replaces is no canonical form, however well-formed.
        ("iw", "canonical form is 'he'"),
        ("zh_Hant", "zh_Hant"),
        ("english language", "is no language"),
        ("en-u-nu-latn", "with no extension"),
        ("", "is no language"),
    ] {
        let (code, actual, message) = refusal(&shop(language, "sent", "-"));
        assert_eq!(code, DiagnosticCode::ValidationMessageCatalog, "{message}");
        assert_eq!(actual, language, "{message}");
        assert!(message.contains(words), "{message}");
    }
    let none = shop("en", "sent", "-").replace(" xml:lang=\"en\"", "");
    let (code, _, message) = refusal(&none);
    assert_eq!(
        code,
        DiagnosticCode::ValidationMissingAttribute,
        "{message}"
    );
    assert!(message.contains("xml:lang"), "{message}");
}

/// A language the compiled data leaves out would be written by the root, whose text is no
/// language's, so its catalog is refused, by its name: one CLDR has plural rules for that the data
/// does not, one in a script the data has nothing for, and one CLDR does not know.
#[test]
fn a_language_the_compiled_data_does_not_hold_is_refused_by_its_name() {
    for language in ["ja", "zh-Hant-HK", "sr-Latn", "pt-AO"] {
        checked(&shop(language, "sent", "-")).unwrap_or_else(|e| panic!("{language}: {e:?}"));
    }
    for language in ["gsw", "mg", "gv", "pa-PK", "en-Cyrl", "tlh"] {
        let catalog = shop(language, "sent", "-");
        let refused = checked(&catalog).expect_err(language);
        let record = &refused.error.to_diagnostics()[0];
        let message = &record.message;
        assert_eq!(
            record.code,
            DiagnosticCode::ValidationMessageCatalog,
            "{message}"
        );
        assert_eq!(record.actual.as_deref(), Some(language), "{message}");
        assert!(
            message.contains(&format!("does not hold the language '{language}'")),
            "{message}"
        );
        assert!(!message.contains("the deployment supports"), "{message}");
        assert_eq!(refused.location.line, Some(2), "{refused:?}");
    }
}

// ── The grammar (D3) ───────────────────────────────────────────────────────

#[test]
fn a_message_is_one_of_messageformat_2_and_holds_no_markup() {
    let refused =
        |text: &'static str, words: &'static str| ("en", "cartItems", text, "cartItems", words);
    each_is_refused(
        DiagnosticCode::ValidationMessageSyntax,
        &[
            refused("You have {$count", "Syntax Error"),
            refused(
                ".input {$count :integer} .match $count one two {{a}} * {{b}}",
                "Variant Key Mismatch",
            ),
            refused(
                ".input {$count :integer} .match $count one {{a}}",
                "Missing Fallback Variant",
            ),
            refused(
                ".input {$count} .match $count one {{a}} * {{b}}",
                "Missing Selector Annotation",
            ),
            refused(
                ".input {$count :integer} .input {$count :integer} {{a}}",
                "Duplicate Declaration",
            ),
            refused(
                "{$count :integer select=exact select=plural}",
                "Duplicate Option Name",
            ),
            refused(
                ".input {$count :integer} .match $count one {{a}} one {{b}} * {{c}}",
                "Duplicate Variant",
            ),
            refused("You have {#b}{$count}{/b}", "{#b} is markup"),
            refused("{$count}{/b}", "{/b} is markup"),
            refused(
                ".input {$count :integer} .match $count one {{a}} * {{{#img/}}}",
                "{#img} is markup",
            ),
        ],
    );
}

// ── The arguments (D3, D4) ─────────────────────────────────────────────────

#[test]
fn a_message_reads_the_arguments_of_its_case() {
    each_is_refused(
        DiagnosticCode::ValidationMessageArgument,
        &[
            (
                "en",
                "cartItems",
                "{$cuont}",
                "$cuont",
                "whose fields are count",
            ),
            (
                "en",
                "cartEmpty",
                "{$count}",
                "$count",
                "takes no arguments",
            ),
            (
                "en",
                "cartItems",
                ".local $n = {$cuont :integer} {{{$n}}}",
                "$cuont",
                "no field of the case",
            ),
            // A value no function takes.
            (
                "en",
                "sent",
                "{$gift}",
                "$gift",
                "no function of the registry takes",
            ),
            (
                "en",
                "sent",
                "{$parts}",
                "$parts",
                "no function of the registry takes",
            ),
            (
                "en",
                "sent",
                "{$note}",
                "$note",
                "no function of the registry takes",
            ),
            // The name of a variant is no word of a language.
            ("en", "sent", "{$channel}", "$channel", "select by it"),
            (
                "en",
                "sent",
                "{$channel :string}",
                "$channel",
                "select by it",
            ),
            (
                "en",
                "sent",
                ".input {$returned :string} .match $returned mail {{a}} * {{b}}",
                ":string",
                "an open enum, which holds numbers no variant names",
            ),
            (
                "en",
                "sent",
                ".input {$channel :string} .match $channel mail {{a}} * {{{$channel}}}",
                "$channel",
                "select by it",
            ),
        ],
    );
}

#[test]
fn a_function_takes_an_argument_of_its_type() {
    each_is_refused(
        DiagnosticCode::ValidationMessageArgument,
        &[
            (
                "en",
                "cartItems",
                "{$count :currency}",
                ":currency",
                "is no function of the registry",
            ),
            (
                "en",
                "visit",
                "{$at :datetime}",
                ":datetime",
                "is no function of the registry",
            ),
            (
                "en",
                "paidTo",
                "{:string}",
                ":string",
                "is applied to nothing",
            ),
            (
                "en",
                "paidTo",
                "{$name :integer}",
                ":integer",
                "takes an integer",
            ),
            (
                "en",
                "cartItems",
                "{$count :string}",
                ":string",
                "takes a text",
            ),
            (
                "en",
                "total",
                "{$ratio :integer}",
                ":integer",
                "takes an integer",
            ),
            (
                "en",
                "total",
                "{$amount :integer}",
                ":integer",
                "takes an integer",
            ),
            (
                "en",
                "cartItems",
                "{$count :sce:date}",
                ":sce:date",
                "instant.scxml",
            ),
            (
                "en",
                "visit",
                "{$until :sce:time}",
                ":sce:time",
                "civil_date_time.scxml",
            ),
            (
                "en",
                "visit",
                "{$until :sce:datetime}",
                ":sce:datetime",
                "civil_date_time.scxml",
            ),
            (
                "en",
                "cartEmpty",
                "{|2027-01-01| :sce:date}",
                ":sce:date",
                "the literal",
            ),
            (
                "en",
                "cartEmpty",
                "{1.5 :integer}",
                ":integer",
                "the literal |1.5|",
            ),
            (
                "en",
                "cartEmpty",
                "{many :number}",
                ":number",
                "the literal |many|",
            ),
            // A name keeps its value's type.
            (
                "en",
                "cartItems",
                ".local $n = {$count :integer} {{{$n :string}}}",
                ":string",
                "takes a text",
            ),
        ],
    );
}

#[test]
fn a_particle_is_written_in_a_korean_catalog_by_a_pair() {
    for text in [
        "{$name :sce:particle pair=subject}",
        ".local $who = {$name :sce:particle pair=topic} {{{$who}}}",
    ] {
        checked(&shop("ko", "paidTo", text)).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    }
    let formatted = "{$until :sce:particle pair=with}";
    checked(&shop("ko-KR", "visit", formatted)).expect("a value another function formats");
    each_is_refused(
        DiagnosticCode::ValidationMessageArgument,
        &[
            (
                "en",
                "paidTo",
                "{$name :sce:particle pair=subject}",
                ":sce:particle",
                "a particle of Korean",
            ),
            (
                "kok",
                "paidTo",
                "{$name :sce:particle pair=subject}",
                ":sce:particle",
                "a particle of Korean",
            ),
            (
                "ko",
                "paidTo",
                "{$name :sce:particle}",
                ":sce:particle",
                "its option pair",
            ),
            (
                "ko",
                "paidTo",
                "{$name :sce:particle pair=from}",
                "pair",
                "topic, subject, object, with, toward",
            ),
            (
                "ko",
                "sent",
                "{$channel :sce:particle pair=with}",
                ":sce:particle",
                "another function formats",
            ),
            (
                "ko",
                "paidTo",
                ".local $who = {$name :sce:particle pair=topic} {{{$who :string}}}",
                ":string",
                "its particle in it",
            ),
        ],
    );
}

#[test]
fn an_option_is_a_literal_its_function_accepts() {
    for (case, text) in [
        (
            "cartItems",
            "{$count :integer signDisplay=always useGrouping=min2 minimumIntegerDigits=2}",
        ),
        (
            "total",
            "{$ratio :number minimumFractionDigits=1 maximumFractionDigits=3}",
        ),
        (
            "total",
            "{$amount :number maximumFractionDigits=0 roundingMode=halfEven}",
        ),
        ("total", "{$amount :number roundingIncrement=5}"),
        (
            "total",
            "{$ratio :number maximumSignificantDigits=3 trailingZeroDisplay=stripIfInteger}",
        ),
        (
            "visit",
            "{$booked :sce:datetime length=long precision=second}",
        ),
        ("visit", "{$at :sce:date length=short}"),
        // A name keeps its options, and a function of integers drops the counts of a fraction.
        (
            "cartItems",
            ".local $n = {$count :number minimumFractionDigits=2} {{{$n :integer}}}",
        ),
    ] {
        checked(&shop("en", case, text)).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    }
    each_is_refused(
        DiagnosticCode::ValidationMessageArgument,
        &[
            (
                "en",
                "cartItems",
                "{$count :integer minimumFractionDigits=2}",
                "minimumFractionDigits",
                "is no option of :integer",
            ),
            ("en", "paidTo", "{$name :string u:dir=rtl}", "u:dir", "which has none"),
            (
                "en",
                "cartItems",
                ".local $n = {$count :integer select=exact} {{{$n :number}}}",
                "select",
                "write select on :number",
            ),
            (
                "en",
                "cartItems",
                "{$count :integer signDisplay=plus}",
                "signDisplay",
                "is given 'plus'",
            ),
            (
                "en",
                "cartItems",
                "{$count :integer minimumIntegerDigits=$count}",
                "minimumIntegerDigits",
                "the variable $count",
            ),
            (
                "en",
                "cartItems",
                "{$count :integer minimumIntegerDigits=02}",
                "minimumIntegerDigits",
                "a count from 1 to 99",
            ),
            (
                "en",
                "total",
                "{$ratio :number maximumSignificantDigits=0}",
                "maximumSignificantDigits",
                "a count from 1 to 99",
            ),
            (
                "en",
                "total",
                "{$ratio :number maximumFractionDigits=100}",
                "maximumFractionDigits",
                "a count from 0 to 99",
            ),
            (
                "en",
                "visit",
                "{$until :sce:date precision=second}",
                "precision",
                "is no option of :sce:date",
            ),
            (
                "en",
                "total",
                ".input {$ratio :number minimumFractionDigits=3} {{{$ratio :number maximumFractionDigits=2}}}",
                "minimumFractionDigits",
                "minimumFractionDigits is 3",
            ),
            (
                "en",
                "total",
                "{$ratio :number roundingIncrement=5 maximumFractionDigits=2}",
                "roundingIncrement",
                "from 0 to 2 fraction digits",
            ),
            (
                "en",
                "total",
                "{$ratio :number roundingIncrement=5 maximumSignificantDigits=2}",
                "roundingIncrement",
                "counts significant digits",
            ),
        ],
    );
}

#[test]
fn a_key_is_one_its_selector_can_choose() {
    for (case, text) in [
        // Two texts are compared in Normalization Form C.
        (
            "cartEmpty",
            ".local $x = {|e\u{301}| :string} .match $x \u{e9} {{a}} * {{b}}",
        ),
        // How a number selects is written on the function it selects by.
        (
            "cartItems",
            ".local $n = {$count :integer select=ordinal} .local $m = {$n :integer select=exact} \
             .match $m 1 {{a}} * {{b}}",
        ),
        (
            "cartItems",
            ".input {$count :integer} .match $count 0 {{a}} one {{b}} * {{c}}",
        ),
        (
            "cartItems",
            ".input {$count :integer select=ordinal} .match $count one {{a}} two {{b}} few {{c}} * {{d}}",
        ),
        (
            "cartItems",
            ".input {$count :integer select=exact} .match $count 1 {{a}} * {{b}}",
        ),
        (
            "total",
            ".input {$amount :number} .match $amount 1.5 {{a}} -99999999.99 {{b}} * {{c}}",
        ),
        (
            "total",
            ".input {$ratio :number} .match $ratio 0.125 {{a}} one {{b}} * {{c}}",
        ),
        (
            "sent",
            ".input {$channel :string} .match $channel mail {{a}} * {{b}}",
        ),
        (
            "paidTo",
            ".input {$name :string} .match $name |the shop| {{a}} * {{{$name}}}",
        ),
        (
            "cartItems",
            ".input {$count :integer} .local $n = {$count} .match $n one {{a}} * {{b}}",
        ),
    ] {
        checked(&shop("en", case, text)).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    }
    each_is_refused(
        DiagnosticCode::ValidationMessageArgument,
        &[
            (
                "en",
                "cartItems",
                ".input {$count :integer select=exact} .match $count one {{a}} * {{b}}",
                "one",
                "select=exact selects by the number alone",
            ),
            (
                "en",
                "cartItems",
                ".input {$count :integer select=exact} .match $count first {{a}} * {{b}}",
                "first",
                "is no number",
            ),
            (
                "en",
                "cartItems",
                ".input {$count :integer} .match $count singular {{a}} * {{b}}",
                "singular",
                "neither a plural category",
            ),
            (
                "en",
                "cartItems",
                ".input {$count :integer} .match $count 1.5 {{a}} * {{b}}",
                "1.5",
                "is no value of uint32",
            ),
            (
                "en",
                "cartItems",
                ".input {$count :integer} .match $count -1 {{a}} * {{b}}",
                "-1",
                "is no value of uint32",
            ),
            (
                "en",
                "cartItems",
                ".input {$count :integer} .match $count 4294967296 {{a}} * {{b}}",
                "4294967296",
                "is no value of uint32",
            ),
            (
                "en",
                "total",
                ".input {$amount :number} .match $amount 1.125 {{a}} * {{b}}",
                "1.125",
                "is no value of decimal(10, 2)",
            ),
            (
                "en",
                "total",
                ".input {$amount :number} .match $amount 100000000 {{a}} * {{b}}",
                "100000000",
                "is no value of decimal(10, 2)",
            ),
            (
                "en",
                "total",
                ".input {$amount :number} .match $amount 1.50 {{a}} * {{b}}",
                "1.50",
                "is a number written '1.5'",
            ),
            (
                "en",
                "sent",
                ".input {$channel :string} .match $channel post {{a}} * {{b}}",
                "post",
                "whose variants are mail, courier",
            ),
            (
                "en",
                "visit",
                ".input {$until :sce:date} .match $until one {{a}} * {{b}}",
                "$until",
                "selects by none",
            ),
        ],
    );
}

/// A plural selector is checked both ways: a key names a category its numbers have in the
/// catalog's language, and every category they have has a variant. A decimal's are those of the
/// digits it is written with (docs/adr/0162, D9).
#[test]
fn a_plural_selector_has_a_variant_for_each_category_and_no_other() {
    for (language, case, text) in [
        (
            "ko",
            "cartItems",
            ".input {$count :integer} .match $count 0 {{a}} * {{b}}",
        ),
        (
            "pl",
            "cartItems",
            ".input {$count :integer} .match $count one {{a}} few {{b}} many {{c}} * {{d}}",
        ),
        // A language counts alike in each of its scripts.
        (
            "sr-Latn",
            "cartItems",
            ".input {$count :integer} .match $count one {{a}} few {{b}} * {{c}}",
        ),
        (
            "en",
            "total",
            ".input {$amount :number} .match $amount * {{a}}",
        ),
        (
            "en",
            "total",
            ".input {$amount :number maximumFractionDigits=0} .match $amount one {{a}} * {{b}}",
        ),
        (
            "en",
            "total",
            ".input {$amount :number trailingZeroDisplay=stripIfInteger} .match $amount one {{a}} \
             * {{b}}",
        ),
        // Each channel has its own variants, so nothing chooses `* one`.
        (
            "en",
            "sent",
            ".input {$channel :string} .local $n = {1 :integer} .match $channel $n \
             mail one {{a}} mail * {{b}} courier one {{c}} courier * {{d}} * * {{e}}",
        ),
    ] {
        checked(&shop(language, case, text)).unwrap_or_else(|e| panic!("{text}: {e:?}"));
    }
    each_is_refused(
        DiagnosticCode::ValidationMessageArgument,
        &[
            (
                "ko",
                "cartItems",
                ".input {$count :integer} .match $count one {{a}} * {{b}}",
                "one",
                "no number it reads has in 'ko'; the ones they have are other",
            ),
            (
                "en",
                "total",
                ".input {$amount :number} .match $amount one {{a}} * {{b}}",
                "one",
                "no number it reads has in 'en'",
            ),
            (
                "pl",
                "cartItems",
                ".input {$count :integer} .match $count one {{a}} many {{b}} * {{c}}",
                "few",
                "no variant is written for 'few' of the selector $count",
            ),
            (
                "en",
                "cartItems",
                ".input {$count :integer select=ordinal} .match $count one {{a}} few {{b}} * {{c}}",
                "two",
                "are one, two, few, other",
            ),
            // A number names no category.
            (
                "en",
                "cartItems",
                ".input {$count :integer} .match $count 1 {{a}} * {{b}}",
                "one",
                "no variant is written for 'one'",
            ),
            (
                "en",
                "sent",
                ".input {$channel :string} .local $n = {1 :integer} .match $channel $n \
                 mail one {{a}} mail * {{b}} * * {{c}}",
                "one",
                "where the selectors read any other value, one",
            ),
            // `mail *` is nearer a parcel sent by mail than `* one` is.
            (
                "en",
                "sent",
                ".input {$channel :string} .local $n = {1 :integer} .match $channel $n \
                 mail * {{a}} * one {{b}} * * {{c}}",
                "one",
                "where the selectors read |mail|, one",
            ),
        ],
    );
}

// ── The chain (D2) ─────────────────────────────────────────────────────────

/// The shop's catalog in `language` that holds `messages` and imports `parents`.
fn inheriting(language: &str, parents: &[&str], messages: &[(&str, &str)]) -> String {
    let imports: String = parents
        .iter()
        .map(|parent| {
            format!("<sce:import kind=\"message-catalog\" src=\"{parent}.scxml\" as=\"{parent}\"/>")
        })
        .collect();
    catalog_of("union", "shop_messages.scxml", language, messages).replace(
        "  <sce:messages of=",
        &format!("  {imports}\n  <sce:messages of="),
    )
}

/// A catalog holds what its language words otherwise than the catalog it inherits from.
#[test]
fn a_catalog_inherits_along_the_parent_locales_of_its_language() {
    for (language, parents, messages) in [
        (
            "en-GB",
            "shop_en",
            vec![("cartEmpty", "Your basket is empty.")],
        ),
        // ... and the one that one inherits from, where neither holds a case.
        ("en-GB", "shop_en_001", vec![]),
        ("en-AU", "shop_en_001", vec![("sent", "It is on its way.")]),
    ] {
        let text = inheriting(language, &[parents], &messages);
        checked(&text).unwrap_or_else(|e| panic!("{language}: {e:?}"));
    }
    for (language, parents, about, words) in [
        (
            "en-GB",
            vec![],
            "cartEmpty",
            "the case 'cartEmpty' has no message (",
        ),
        (
            "fr",
            vec!["shop_en"],
            "shop_en",
            "its parent locales are fr, und",
        ),
        ("en", vec!["shop_en"], "shop_en", "is not inherited from"),
        (
            "en-GB",
            vec!["channel_en"],
            "channel_en",
            "one of its own message set",
        ),
        (
            "en-GB",
            vec!["shop_en_001", "shop_en"],
            "shop_en",
            "imports two catalogs",
        ),
        ("en-GB", vec!["shop_none"], "shop_none", "cannot be read"),
    ] {
        let (code, actual, message) = refusal(&inheriting(language, &parents, &[]));
        assert_eq!(code, DiagnosticCode::ValidationMessageCatalog, "{message}");
        assert_eq!(actual, about, "{message}");
        assert!(message.contains(words), "{message}");
    }
}

/// A message is held to each language that reaches it: an amount below two is `one` in Portuguese
/// and `other` in European Portuguese, whose refusal names where the message is written.
#[test]
fn an_inherited_message_is_held_to_the_language_that_inherits_it() {
    let brazil = inheriting("pt-BR", &["shop_pt"], &[]);
    checked(&brazil).unwrap_or_else(|e| panic!("{e:?}"));
    let text = inheriting("pt-PT", &["shop_pt"], &[]);
    let (code, actual, message) = refusal(&text);
    assert_eq!(code, DiagnosticCode::ValidationMessageArgument, "{message}");
    assert_eq!(actual, "one", "{message}");
    for words in ["in 'pt-PT'", "inherited from the catalog 'shop_pt' in 'pt'"] {
        assert!(message.contains(words), "{message}");
    }
    let refused = checked(&text).expect_err("refused");
    let row = text
        .lines()
        .position(|line| line.contains("shop_pt"))
        .expect("the import")
        + 1;
    assert_eq!(
        refused.location.line,
        u32::try_from(row).ok(),
        "{refused:?}"
    );
}

/// A refusal of what a message writes is on the row of the text that writes it, and one of a
/// message as a whole on the row of its element.
#[test]
fn a_refusal_is_on_the_row_the_message_writes_it_in() {
    let text = ".input {$count :integer}\n.match $count\none {{one}}\n*   {{{$cuont}}}";
    let document = shop("en", "cartItems", text);
    let row = |needle: &str| {
        let before = document
            .split(needle)
            .next()
            .expect("a split has a first part");
        u32::try_from(before.matches('\n').count() + 1).expect("a small document")
    };
    let refused = checked(&document).expect_err("a misspelled variable");
    assert_eq!(refused.location.line, Some(row("{$cuont}")), "{refused:?}");

    let stray = document.replace("case=\"sent\"", "case=\"lost\"");
    let refused = checked(&stray).expect_err("a stray case");
    assert_eq!(
        refused.location.line,
        Some(row("case=\"sent\"")),
        "{refused:?}"
    );
}

/// A message is text: an element in it is refused where it is read, as is a second message set.
#[test]
fn a_message_holds_no_element_and_a_catalog_one_message_set() {
    let nested = shop("en", "paidTo", "{$name}").replace("{$name}", "<b>{$name}</b>");
    let (code, actual, message) = refusal(&nested);
    assert_eq!(
        code,
        DiagnosticCode::ValidationAttributeRuleViolated,
        "{message}"
    );
    assert_eq!(actual, "b", "{message}");

    let second = shop("en", "sent", "-").replace(
        "</sce:messages>",
        "</sce:messages>\n  <sce:messages of=\"Messages\"/>",
    );
    let (code, _, message) = refusal(&second);
    assert_eq!(code, DiagnosticCode::ValidationDuplicateId, "{message}");

    let none = catalog_of("union", "shop_messages.scxml", "en", &[])
        .replace("  <sce:messages of=\"Messages\">\n  </sce:messages>\n", "");
    let (code, _, message) = refusal(&none);
    assert_eq!(code, DiagnosticCode::ValidationMissingElement, "{message}");
}

// ── Generation (D5, D8) ────────────────────────────────────────────────────

/// The refusal of the catalog at `path`, generated alone in `language`.
fn generated_alone(path: &Path, language: Language) -> Located<ForgeError> {
    let options = ForgeCompileOptions {
        go_module_prefix: Some("example.com/generated".to_string()),
        ..Default::default()
    };
    match sce_build::compile_forge_file(path, language, &[], &options) {
        Ok(_) => panic!("{language:?} generated a message catalog"),
        Err(refused) => refused,
    }
}

fn example() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("kind-examples/message-catalog.scxml")
}

/// A host writes a message, and the lane whose hosts hold the formatter is Rust, native and wasm32:
/// every other refuses a catalog by the code of a facility of a text, which names the facility, the
/// lane and the lanes that serve it, on the row of the catalog. The refusal is that lane's alone, so
/// a `check` of every lane reports it and goes on.
#[test]
fn a_message_catalog_is_refused_by_name_on_a_lane_that_does_not_serve_it() {
    let mut refusing = Vec::new();
    for language in Language::ALL.iter().copied() {
        let lane = match language {
            // Generated with the catalogs of a deployment, and refused alone for another reason.
            Language::Rust => continue,
            Language::Cpp => "cpp",
            Language::Kotlin => "kotlin",
            Language::Go => "go",
            Language::Python => "python",
            Language::C11 => "c11",
            Language::Swift => "swift",
        };
        let refused = generated_alone(&example(), language);
        let record = refused.error.to_diagnostics().remove(0);
        assert_eq!(
            record.code,
            DiagnosticCode::CodegenTextFacilityNotServed,
            "{language:?}: {}",
            record.message
        );
        assert_eq!(
            record.message,
            format!(
                "the text of a message, which the message catalog 'message-catalog' holds and a \
                 host writes, on the {lane} lane: the lanes that serve it are rust \
                 (docs/adr/0158, D8)"
            )
        );
        assert!(record.refuses_one_backend(), "{language:?}");
        assert_eq!(refused.error.exit_code(), 7, "{language:?}");
        let text = std::fs::read_to_string(example()).expect("the example");
        let root = text.lines().position(|line| line.starts_with("<scxml"));
        let row = root.and_then(|at| u32::try_from(at + 1).ok());
        assert!(row.is_some());
        assert_eq!(refused.location.line, row, "{language:?}");
        refusing.push(lane);
    }
    assert_eq!(refusing.len(), 6, "{refusing:?}");
}

/// Every backend asks a catalog the same before it refuses to generate it alone: Rust for want of the
/// languages it is written in, every other by name.
#[test]
fn every_backend_checks_a_catalog_and_refuses_it_alone() {
    let dir = tempfile::tempdir().expect("a scratch directory");
    for entry in std::fs::read_dir(fixture_dir()).expect("the fixtures") {
        let path = entry.expect("an entry").path();
        let name = path.file_name().expect("a file has a name");
        std::fs::copy(&path, dir.path().join(name)).expect("copy a fixture");
    }
    let mistyped = dir.path().join("probe.scxml");
    std::fs::write(&mistyped, shop("en", "paidTo", "{$name :integer}")).expect("write a catalog");
    for language in Language::ALL.iter().copied() {
        let code = match language {
            // A unit is of a message set, in the languages of a deployment.
            Language::Rust => DiagnosticCode::GenerateInvalidConfig,
            Language::Cpp
            | Language::Kotlin
            | Language::Go
            | Language::Python
            | Language::C11
            | Language::Swift => DiagnosticCode::CodegenTextFacilityNotServed,
        };
        let refused = generated_alone(&example(), language)
            .error
            .to_diagnostics()
            .remove(0);
        assert_eq!(refused.code, code, "{language:?}: {}", refused.message);
        assert_eq!(
            refused.message.contains("`languages:` of its deployment"),
            language == Language::Rust,
            "{language:?}: {}",
            refused.message
        );
        let refused = generated_alone(&mistyped, language);
        assert_eq!(
            refused.error.to_diagnostics()[0].code,
            DiagnosticCode::ValidationMessageArgument,
            "{language:?}: {refused:?}"
        );
    }
}

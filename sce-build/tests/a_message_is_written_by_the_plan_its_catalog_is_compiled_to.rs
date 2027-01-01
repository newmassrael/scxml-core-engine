// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A catalog is compiled to a plan for each case of its message set, and the host writes the case's
//! message by it (docs/adr/0158, D5): the option of each function, the order of the variants and
//! the place of each argument are the build's, and the text is the one the specification says. The
//! messages of the specification's published suite are written so, and those of the fixture
//! catalogs at values of every argument, none with the specification's fallback for a value.

use std::path::{Path, PathBuf};

use sce_build::forge::diagnostic::{DiagnosticCode, ToDiagnostics};
use sce_build::forge::error::{ForgeError, Located};
use sce_build::forge::message_catalog::{compile, Compiled};
use sce_build::forge::model::ForgeDocument;
use sce_build::forge::parser::parse_forge_with_imports;
use sce_build::DocumentLabel;
use sce_rust_text::{
    CivilDate, CivilDateTime, Digits, Formatter, Grouping, Key, Length, NumberOptions, Operand,
    Pair, Part, Placed, Plan, Precision, Priority, RoundingIncrement, Select, SignDisplay,
    SignedRoundingMode, UnsignedRoundingMode, Value, Writes,
};

const LABEL: DocumentLabel<'static> = DocumentLabel {
    identifier: "probe",
    diagnostic_label: "probe.scxml",
};

fn fixture_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/message_catalog")
}

fn escaped(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('\r', "&#13;")
}

/// A catalog in `language` of the message set `src`, with `messages`.
fn catalog_of(src: &str, language: &str, messages: &[(&str, &str)]) -> String {
    let messages: String = messages
        .iter()
        .map(|(case, text)| {
            let text = escaped(text);
            format!("    <sce:message case=\"{case}\">{text}</sce:message>\n")
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" sce:kind="message-catalog" name="probe" xml:lang="{language}">
  <sce:import kind="union" src="{src}" as="Messages"/>
  <sce:messages of="Messages">
{messages}  </sce:messages>
</scxml>"#
    )
}

/// The shop's catalog in `language`, the message of `case` being `text` and every other one empty.
fn shop(language: &str, case: &str, text: &str) -> String {
    let cases = ["cartEmpty", "cartItems", "paidTo", "total", "visit", "sent"];
    let messages = cases.map(|held| (held, if held == case { text } else { "-" }));
    catalog_of("shop_messages.scxml", language, &messages)
}

/// The code a catalog is refused by, and why.
type Refused = (DiagnosticCode, String);

/// The language of the catalog `text`, a document of `dir`, and its plans.
fn compiled(text: &str, dir: &Path) -> Result<(String, Vec<Compiled>), Refused> {
    let code = |refused: Located<ForgeError>| {
        let record = &refused.error.to_diagnostics()[0];
        (record.code, record.message.clone())
    };
    let parsed = parse_forge_with_imports(text, LABEL)
        .map_err(code)?
        .expect("a forge document");
    let ForgeDocument::MessageCatalog(catalog) = &parsed.document else {
        panic!("{:?}", parsed.document.kind());
    };
    let (imports, language) = (&parsed.imports, &catalog.language);
    let plans = compile(catalog, imports, dir, LABEL.diagnostic_label, language).map_err(code)?;
    Ok((language.clone(), plans))
}

/// The plan of `text`, the message of `case` of the shop in `language`.
fn plan(language: &str, case: &str, text: &str) -> Plan {
    let (_, plans) = compiled(&shop(language, case, text), &fixture_dir())
        .unwrap_or_else(|code| panic!("{text}: {code:?}"));
    let found = plans.into_iter().find(|held| held.case == case);
    found.expect("a case of the shop").plan
}

const DATE: CivilDate = CivilDate {
    year: 2027,
    month: 1,
    day: 2,
};
const AT: Value<'static> = Value::DateTime(CivilDateTime {
    date: DATE,
    hour: 15,
    minute: 4,
    second: 5,
});

/// The arguments of a case of the shop at several values, each at the place of its field.
fn arguments(case: &str) -> Vec<Vec<Value<'static>>> {
    let amount = |coefficient| Value::Decimal {
        coefficient,
        scale: 2,
    };
    match case {
        "cartItems" => [0, 1, 2, 5, 21, 1_000_000, u32::MAX.into()]
            .map(|count| vec![Value::Integer(count)])
            .to_vec(),
        "paidTo" => ["Mina", "", "{$name}", "\u{5d3}\u{5e0}\u{5d4}"]
            .map(|name| vec![Value::Text(name)])
            .to_vec(),
        "total" => [
            (0, 0.0),
            (100, 1.0),
            (150, 2.5),
            (-9_999_999_999, f64::NAN),
            (9_999_999_999, f64::INFINITY),
        ]
        .map(|(held, ratio)| vec![amount(held), Value::Real(ratio)])
        .to_vec(),
        "visit" => [0, 1_798_844_400_000, -62_135_596_800_001]
            .map(|utc_ms| vec![Value::Instant { utc_ms }, AT, Value::Date(DATE)])
            .to_vec(),
        "sent" => ["mail", "courier"]
            .map(|channel| vec![Value::Text(channel)])
            .to_vec(),
        "cartEmpty" | "mail" | "courier" => vec![Vec::new()],
        other => panic!("the case {other} has no arguments here"),
    }
}

/// The text of a message in `language`, in a zone nine hours ahead of UTC.
fn written(language: &str, plan: &Plan, arguments: &[Value<'_>]) -> String {
    Formatter::new(language, |_| Some(9 * 3600))
        .expect("a language")
        .format(plan, arguments)
        .unwrap_or_else(|bad| panic!("{language}: {bad}: {}", bad.text))
}

#[test]
fn a_formatted_message_never_takes_the_fallback_path() {
    let mut texts = 0;
    for name in [
        "channel_en",
        "shop_en",
        "shop_en_001",
        "shop_en_gb",
        "shop_pt",
        "shop_uk",
    ] {
        let path = fixture_dir().join(name).with_extension("scxml");
        let text = std::fs::read_to_string(&path).expect("a fixture");
        let (language, plans) =
            compiled(&text, &fixture_dir()).unwrap_or_else(|code| panic!("{name}: {code:?}"));
        for Compiled { case, plan } in &plans {
            for arguments in arguments(case) {
                written(&language, plan, &arguments);
                texts += 1;
            }
        }
    }
    // Five catalogs of the shop, and the two messages of the enum.
    assert_eq!(texts, 5 * (1 + 7 + 4 + 5 + 3 + 2) + 2);
}

/// Each function on each type it takes, in languages of several scripts, is written.
#[test]
fn every_function_writes_each_type_it_takes() {
    let on = |case, text: &str| (case, text.to_string());
    let mut messages = vec![
        on("paidTo", "{$name :string}"),
        on("cartItems", "{$count} {$count :integer} {$count :number}"),
        on(
            "total",
            "{$amount} {$amount :number} {$ratio} {$ratio :number}",
        ),
        on("visit", "{$until} {$until :sce:date}"),
    ];
    for argument in ["$booked", "$at"] {
        for length in ["long", "medium", "short"] {
            for function in [":sce:date", ":sce:time", ":sce:datetime"] {
                messages.push(on(
                    "visit",
                    &format!("{{{argument} {function} length={length}}}"),
                ));
            }
            for precision in ["minute", "second"] {
                let options = format!("length={length} precision={precision}");
                messages.push(on(
                    "visit",
                    &format!(
                        "{{{argument} :sce:time {options}}}{{{argument} :sce:datetime {options}}}"
                    ),
                ));
            }
        }
    }
    for language in ["en", "ko", "ar", "he", "hi", "th", "fa", "zh-Hant", "und"] {
        for (case, text) in &messages {
            let plan = plan(language, case, text);
            for arguments in arguments(case) {
                written(language, &plan, &arguments);
            }
        }
    }
}

#[test]
fn a_message_is_the_text_its_case_writes() {
    let text_of = |name: &str, case: &str, arguments: &[Value<'_>]| {
        let path = fixture_dir().join(name).with_extension("scxml");
        let text = std::fs::read_to_string(&path).expect("a fixture");
        let (language, plans) = compiled(&text, &fixture_dir()).expect("a catalog");
        let found = plans.iter().find(|held| held.case == case).expect("a case");
        written(&language, &found.plan, arguments)
    };
    let one_and_a_half = [
        Value::Decimal {
            coefficient: 150,
            scale: 2,
        },
        Value::Real(0.0),
    ];
    let visit = [Value::Instant { utc_ms: 0 }, AT, Value::Date(DATE)];
    for (name, case, arguments, held) in [
        ("shop_en", "cartEmpty", &[][..], "Your cart is empty."),
        (
            "shop_en",
            "cartItems",
            &[Value::Integer(1)],
            "You have 1 item in your cart.",
        ),
        (
            "shop_en",
            "cartItems",
            &[Value::Integer(1_234)],
            "You have 1,234 items in your cart.",
        ),
        (
            "shop_en",
            "paidTo",
            &[Value::Text("Mina")],
            "You paid \u{2068}Mina\u{2069}.",
        ),
        ("shop_en", "total", &one_and_a_half, "Your total is 1.50."),
        ("shop_pt", "total", &one_and_a_half, "1,50: one"),
        (
            "shop_en",
            "visit",
            &visit,
            "Your visit is on Jan 2, 2027, 3:04\u{202f}PM.",
        ),
        // A sentence of the English catalog, its date as the language that inherits it writes one.
        (
            "shop_uk",
            "visit",
            &visit,
            "Your visit is on 2 Jan 2027, 15:04.",
        ),
        ("channel_en", "courier", &[], "By courier"),
    ] {
        assert_eq!(text_of(name, case, arguments), held, "{name} {case}");
    }
    // A particle after a word with a final consonant, and after a number another name holds.
    let paid = plan("ko", "paidTo", "{$name :sce:particle pair=object}");
    let melon = "\u{c218}\u{bc15}";
    assert_eq!(
        written("ko", &paid, &[Value::Text(melon)]),
        format!("\u{2068}{melon}\u{c744}\u{2069}")
    );
    let counted = plan(
        "ko",
        "cartItems",
        ".local $n = {$count :integer useGrouping=never} {{{$n :sce:particle pair=with}}}",
    );
    assert_eq!(
        written("ko", &counted, &[Value::Integer(1_002)]),
        "1002\u{c640}"
    );
}

/// The options of each function are in the plan as the message writes them, and as the
/// specification says where it writes none.
#[test]
fn a_plan_holds_the_options_a_message_writes() {
    let first = |case: &str, text: &str| -> Placed {
        let plan = plan("ko", case, text);
        assert!(plan.selectors.is_empty());
        let [variant] = &*plan.variants else {
            panic!("{text}: {plan:?}");
        };
        match &*variant.pattern {
            [Part::Placed(placed)] => placed.clone(),
            other => panic!("{text}: {other:?}"),
        }
    };
    let digits = Digits::of_fraction;
    let of = NumberOptions::of;
    for (case, text, options) in [
        ("cartItems", "{$count}", of(digits(0, 0))),
        ("cartItems", "{$count :number}", of(digits(0, 0))),
        ("total", "{$amount}", of(digits(2, 2))),
        ("total", "{$ratio}", of(digits(0, 3))),
        (
            "total",
            "{$ratio :number minimumFractionDigits=5}",
            of(digits(5, 5)),
        ),
        (
            "total",
            "{$ratio :number maximumFractionDigits=1}",
            of(digits(0, 1)),
        ),
        (
            "total",
            "{$amount :number maximumFractionDigits=1}",
            of(digits(1, 1)),
        ),
        (
            "total",
            "{$ratio :number roundingIncrement=25 minimumFractionDigits=2 \
             maximumFractionDigits=2}",
            of(Digits {
                increment: (RoundingIncrement::MultiplesOf25, 0),
                ..digits(2, 2)
            }),
        ),
        (
            "total",
            "{$ratio :number roundingIncrement=50}",
            of(Digits {
                increment: (RoundingIncrement::MultiplesOf5, 1),
                ..digits(0, 0)
            }),
        ),
        (
            "total",
            "{$ratio :number minimumSignificantDigits=2 roundingPriority=morePrecision \
             roundingMode=halfEven trailingZeroDisplay=stripIfInteger}",
            of(Digits {
                significant: Some((2, 99)),
                priority: Priority::More,
                mode: SignedRoundingMode::Unsigned(UnsignedRoundingMode::HalfEven),
                strips_zeros_of_an_integer: true,
                ..digits(0, 3)
            }),
        ),
        (
            "cartItems",
            "{$count :integer maximumSignificantDigits=2 signDisplay=exceptZero \
             useGrouping=min2 minimumIntegerDigits=3 select=ordinal}",
            NumberOptions {
                least_integer: 3,
                sign: SignDisplay::ExceptZero,
                grouping: Grouping::Min2,
                select: Select::Ordinal,
                ..of(Digits {
                    significant: Some((1, 2)),
                    ..digits(0, 0)
                })
            },
        ),
        (
            "cartItems",
            "{$count :number signDisplay=always useGrouping=always select=exact}",
            NumberOptions {
                sign: SignDisplay::Always,
                grouping: Grouping::Always,
                select: Select::Exact,
                ..of(digits(0, 0))
            },
        ),
        (
            "cartItems",
            "{$count :number signDisplay=negative useGrouping=never}",
            NumberOptions {
                sign: SignDisplay::Negative,
                grouping: Grouping::Never,
                ..of(digits(0, 0))
            },
        ),
        (
            "cartItems",
            "{$count :number signDisplay=never}",
            NumberOptions {
                sign: SignDisplay::Never,
                ..of(digits(0, 0))
            },
        ),
    ] {
        assert_eq!(first(case, text).writes, Writes::Number(options), "{text}");
    }
    for (text, place, writes, particle) in [
        ("{$until}", 2, Writes::Date(Length::Medium), None),
        (
            "{$at :sce:time length=short precision=second}",
            1,
            Writes::Time(Length::Short, Precision::Second),
            None,
        ),
        (
            "{$booked :sce:datetime length=long}",
            0,
            Writes::DateTime(Length::Long, Precision::Minute),
            None,
        ),
        (
            "{$at :sce:particle pair=toward}",
            1,
            Writes::DateTime(Length::Medium, Precision::Minute),
            Some(Pair::Toward),
        ),
    ] {
        let placed = first("visit", text);
        assert_eq!(placed.operand, Operand::Argument(place), "{text}");
        assert_eq!(
            (placed.writes, placed.particle),
            (writes, particle),
            "{text}"
        );
    }
    // A value is the one the name was given, and is named as it is written where it is placed.
    let named = first("paidTo", ".local $who = {$name} {{{$who}}}");
    assert_eq!(named.operand, Operand::Argument(0));
    assert_eq!(named.written, "$who");
    let literal = first("paidTo", r"{|a\\b\||}");
    assert_eq!(literal.operand, Operand::Literal(r"a\b|".into()));
    assert_eq!(literal.written, r"|a\\b\||");
}

/// The variants stand in the order the specification prefers them in, whatever order they are
/// written in, and two it prefers alike in the order they are written.
#[test]
fn a_plan_holds_its_variants_in_the_order_they_are_preferred() {
    let plan = plan(
        "en",
        "sent",
        ".input {$channel :string} .local $n = {1 :integer} .match $channel $n \
         * * {{e}} * one {{f}} courier * {{d}} mail one {{b}} mail 1 {{a}} courier one {{c}} \
         mail * {{g}}",
    );
    let text = |variant: &sce_rust_text::Variant| match &*variant.pattern {
        [Part::Text(text)] => text.to_string(),
        other => panic!("{other:?}"),
    };
    let order: Vec<String> = plan.variants.iter().map(text).collect();
    assert_eq!(order, ["a", "b", "c", "d", "g", "f", "e"]);
    assert_eq!(
        *plan.variants[0].keys,
        [Key::Text("mail".into()), Key::Number("1".into())]
    );
    for (channel, chosen) in [("mail", "a"), ("courier", "c"), ("pigeon", "f")] {
        assert_eq!(written("en", &plan, &[Value::Text(channel)]), chosen);
    }
}

// ── The published suite ────────────────────────────────────────────────────

/// The documents of a message set of one case, `said`, whose arguments are the parameters of a
/// test, in a directory of their own.
fn message_set(parameters: &[(String, serde_json::Value)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().expect("a directory");
    let document = |attributes: &str, body: &str| {
        format!(
            r#"<?xml version="1.0" encoding="UTF-8"?>
<scxml xmlns="http://www.w3.org/2005/07/scxml" xmlns:sce="http://sce.dev/ext"
       version="1.0" {attributes}>{body}</scxml>"#
        )
    };
    let fields: String = parameters
        .iter()
        .map(|(name, value)| {
            let ty = if value.is_number() {
                "float64"
            } else {
                "string[40]"
            };
            format!(r#"<data id="{name}" sce:type="{ty}" sce:direction="in"/>"#)
        })
        .collect();
    let record = if fields.is_empty() {
        ""
    } else {
        r#" record="Arguments""#
    };
    let imported = if fields.is_empty() {
        ""
    } else {
        r#"<sce:import kind="event-schema" src="arguments.scxml" as="Arguments"/>"#
    };
    let files = [
        (
            "id.scxml",
            document(
                r#"sce:kind="enum" name="id" sce:underlying-type="uint8""#,
                r#"<datamodel><data id="variants"><sce:variant name="said" value="0"/><sce:variant name="other" value="1"/></data></datamodel>"#,
            ),
        ),
        (
            "arguments.scxml",
            document(
                r#"sce:kind="event-schema" name="arguments" sce:event-name="suite.arguments""#,
                &format!("<datamodel>{fields}</datamodel>"),
            ),
        ),
        (
            "other.scxml",
            document(
                r#"sce:kind="event-schema" name="other" sce:event-name="suite.other""#,
                r#"<datamodel><data id="count" sce:type="uint8" sce:direction="in"/></datamodel>"#,
            ),
        ),
        (
            "messages.scxml",
            document(
                r#"sce:kind="union" name="messages""#,
                &format!(
                    r#"<sce:import kind="enum" src="id.scxml" as="Id"/>{imported}<sce:import kind="event-schema" src="other.scxml" as="Other"/><datamodel><data id="message" sce:type="enum:Id"><sce:case variant="said"{record}/><sce:case variant="other" record="Other"/></data></datamodel>"#
                ),
            ),
        ),
    ];
    for (name, text) in files {
        // An event schema of no field is none, and nothing imports it.
        if name == "arguments.scxml" && fields.is_empty() {
            continue;
        }
        if let Err(refused) = parse_forge_with_imports(&text, LABEL) {
            panic!("{name}: {:?}", refused.error);
        }
        std::fs::write(dir.path().join(name), text).expect("a document");
    }
    dir
}

/// Every test of the specification's suite a catalog can hold is written as the suite says, each
/// the suite expects an error of is refused when the catalog is read, and the others a catalog
/// does not hold are the ones named here.
#[test]
fn the_published_suite_is_written_as_it_says() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../unicode/message_format/tests");
    let (mut counts, mut not_held) = (Vec::new(), [0; NOT_HELD.len()]);
    for name in [
        "bidi",
        "fallback",
        "functions/integer",
        "functions/number",
        "functions/string",
        "syntax",
        "u-options",
    ] {
        let path = suite.join(name).with_extension("json");
        let text = std::fs::read_to_string(&path).expect("a file of the suite");
        let file: serde_json::Value = serde_json::from_str(&text).expect("JSON");
        let (mut told, mut refused) = (0, 0);
        for test in file["tests"].as_array().expect("its tests") {
            let property = |name: &str| {
                let own = test.get(name);
                let held = own.or_else(|| file["defaultTestProperties"].get(name));
                held.and_then(serde_json::Value::as_str)
            };
            let src = test["src"].as_str().expect("a message");
            let parameters: Vec<(String, serde_json::Value)> = test["params"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|held| {
                    let name = held["name"].as_str().expect("a name");
                    (name.to_string(), held["value"].clone())
                })
                // The name of a field is an identifier, and a message may name others.
                .filter(|(name, _)| name.chars().all(|c| c.is_ascii_alphanumeric()))
                .collect();
            let dir = message_set(&parameters);
            let language = property("locale").expect("a locale");
            let messages = [("said", src), ("other", "-")];
            let catalog = catalog_of("messages.scxml", language, &messages);
            let errors = test.get("expErrors").is_some();
            let plans = match compiled(&catalog, dir.path()) {
                Ok((_, plans)) => plans,
                Err((code, why)) => {
                    let of_the_message = [
                        DiagnosticCode::ValidationMessageSyntax,
                        DiagnosticCode::ValidationMessageArgument,
                    ];
                    assert!(of_the_message.contains(&code), "{name}: {src:?}: {why}");
                    refused += 1;
                    if !errors {
                        let reason = NOT_HELD.iter().position(|(words, _)| why.contains(words));
                        not_held[reason.unwrap_or_else(|| panic!("{src:?}: {why}"))] += 1;
                    }
                    continue;
                }
            };
            assert!(!errors, "{name}: {src:?} is accepted");
            let values: Vec<Value<'_>> = parameters
                .iter()
                .map(|(_, value)| match value {
                    serde_json::Value::String(text) => Value::Text(text),
                    other => Value::Real(other.as_f64().expect("a number")),
                })
                .collect();
            let mut text = written(language, &plans[0].plan, &values);
            if property("bidiIsolation") == Some("none") {
                text.retain(|c| !('\u{2066}'..='\u{2069}').contains(&c));
            }
            assert_eq!(Some(text.as_str()), test["exp"].as_str(), "{name}: {src:?}");
            told += 1;
        }
        counts.push((name, told, refused));
    }
    assert_eq!(not_held, NOT_HELD.map(|(_, held)| held));
    // The messages of each file that are written, and those that are refused.
    assert_eq!(
        counts,
        [
            ("bidi", 17, 10),
            ("fallback", 0, 8),
            ("functions/integer", 2, 11),
            ("functions/number", 12, 29),
            ("functions/string", 5, 4),
            ("syntax", 66, 48),
            ("u-options", 1, 9),
        ]
    );
}

/// Why a catalog refuses a message the specification formats, in words of the refusal, and how many
/// of the suite's it refuses so.
const NOT_HELD: [(&str, usize); 6] = [
    ("is markup, which a catalog does not hold", 18),
    // An operand of another type, a fraction for `:integer` and an exponent among them.
    ("takes a", 9),
    ("is declared by nothing in the message", 9),
    // The `u:` options, which no function of the registry has.
    ("is no option of", 7),
    ("no variant is written for 'one'", 4),
    ("an option of a catalog is a literal", 2),
];

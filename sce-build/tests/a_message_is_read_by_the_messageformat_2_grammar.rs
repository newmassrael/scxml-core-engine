// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A message of a catalog is read by the grammar and the data model of Unicode MessageFormat 2
//! (docs/adr/0158, D3): `forge::message_format::read` accepts each message of the
//! specification's published test suite that the specification calls valid, and refuses each
//! other with the errors the suite names.
//!
//! The suite is under `unicode/message_format`, at the version `unicode/pin.toml` names, and
//! every file of it is read: what a file tries of a function or of a value is a message too. An
//! error the suite expects of formatting (a function the runtime does not have, an operand it
//! does not take) is no error of the language, so a message with such errors alone is accepted.
//!
//! What a message is read as is held by its text: each message of no function that the suite
//! formats is written from what was read, and is the text the suite expects.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sce_build::forge::message_format::{
    read, Body, Declaration, Expression, Key, MessageError, Part, Refused, Value,
};

/// The errors of the suite that are of a message and not of formatting one, by their name in
/// the suite and in the specification (`test/README.md` of the suite, "Error Codes").
const OF_A_MESSAGE: &[(&str, &str)] = &[
    ("syntax-error", "Syntax Error"),
    ("variant-key-mismatch", "Variant Key Mismatch"),
    ("missing-fallback-variant", "Missing Fallback Variant"),
    ("missing-selector-annotation", "Missing Selector Annotation"),
    ("duplicate-declaration", "Duplicate Declaration"),
    ("duplicate-option-name", "Duplicate Option Name"),
    ("duplicate-variant", "Duplicate Variant"),
];

/// One test of the suite.
struct Case {
    /// The file it is of and its message, for what a failure says.
    shown: String,
    src: String,
    /// The errors of the language it expects, by the specification's names, in their order.
    errors: Vec<&'static str>,
    /// The text it formats to, where the suite says one and nothing isolates its values.
    text: Option<String>,
    /// The arguments that are texts.
    arguments: BTreeMap<String, String>,
}

/// Every file of the suite, by path.
fn files_under(current: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(current).expect("the suite reads") {
        let path = entry.expect("an entry").path();
        if path.is_dir() {
            files_under(&path, out);
        } else {
            out.push(path);
        }
    }
}

/// The names of the errors of the language among `errors`, sorted.
fn errors_of_a_message(errors: &serde_json::Value) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = errors
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|error| {
            let written = error["type"].as_str().expect("an error has a type");
            OF_A_MESSAGE
                .iter()
                .find(|(of_the_suite, _)| *of_the_suite == written)
                .map(|(_, name)| *name)
        })
        .collect();
    names.sort_unstable();
    names
}

/// Every test of the suite.
fn suite() -> Vec<Case> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../unicode/message_format/tests");
    let mut files = Vec::new();
    files_under(&root, &mut files);
    files.sort();
    let mut cases = Vec::new();
    for path in files {
        let file = path.strip_prefix(&root).expect("a file of the suite");
        let text = std::fs::read_to_string(&path).expect("the file reads");
        let json: serde_json::Value = serde_json::from_str(&text)
            .unwrap_or_else(|error| panic!("{} is JSON: {error}", file.display()));
        let defaults = &json["defaultTestProperties"];
        for test in json["tests"].as_array().expect("the file lists tests") {
            let of = |name: &str| test.get(name).unwrap_or(&defaults[name]);
            let src = of("src")
                .as_str()
                .expect("a test has a message")
                .to_string();
            let unisolated = of("bidiIsolation").as_str() == Some("none");
            cases.push(Case {
                shown: format!("{}: {src:?}", file.display()),
                errors: errors_of_a_message(of("expErrors")),
                text: of("exp")
                    .as_str()
                    .filter(|_| unisolated)
                    .map(str::to_string),
                arguments: of("params")
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(|param| {
                        let name = param["name"].as_str().expect("an argument has a name");
                        Some((name.to_string(), param["value"].as_str()?.to_string()))
                    })
                    .collect(),
                src,
            });
        }
    }
    cases
}

/// The names of the errors `refused` is, sorted.
fn names(refused: &[Refused]) -> Vec<&'static str> {
    let mut names: Vec<&'static str> = refused.iter().map(|r| r.error.name()).collect();
    names.sort_unstable();
    names
}

#[test]
fn each_message_of_the_published_suite_is_accepted_or_refused_as_it_says() {
    let cases = suite();
    let mut wrong = Vec::new();
    let mut met: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &cases {
        let told = match read(&case.src) {
            Ok(_) => Vec::new(),
            Err(refused) => names(&refused),
        };
        if told != case.errors {
            wrong.push(format!(
                "{}: told {told:?}, expected {:?}",
                case.shown, case.errors
            ));
        }
        for error in &case.errors {
            *met.entry(error).or_default() += 1;
        }
        *met.entry("accepted").or_default() += usize::from(case.errors.is_empty());
    }
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    // A walk that stopped reading a file would hold the reader to less and say nothing.
    for (_, name) in OF_A_MESSAGE {
        assert!(met.contains_key(name), "no test of the suite is a {name}");
    }
    assert!(
        met["Syntax Error"] >= 130 && met["accepted"] >= 200,
        "{met:?}"
    );
}

/// The text of `expression`, whose value is a literal, a text among `arguments` or what a
/// declaration before it says, or `None` where a function or another value decides it.
fn text_of(
    expression: &Expression,
    declarations: &[Declaration],
    arguments: &BTreeMap<String, String>,
) -> Option<String> {
    if expression.function.is_some() {
        return None;
    }
    let variable = match expression.operand.as_ref()? {
        Value::Literal(value) => return Some(value.clone()),
        Value::Variable(variable) => variable,
    };
    let declared = declarations
        .iter()
        .rposition(|declaration| declaration.variable().name == variable.name);
    match declared.map(|index| (&declarations[index], &declarations[..index])) {
        Some((Declaration::Local { value, .. }, before)) => text_of(value, before, arguments),
        Some((
            Declaration::Input {
                function: Some(_), ..
            },
            _,
        )) => None,
        Some((Declaration::Input { function: None, .. }, _)) | None => {
            arguments.get(&variable.name).cloned()
        }
    }
}

#[test]
fn each_message_of_no_function_is_written_as_the_suite_formats_it() {
    let mut written = 0;
    for case in suite() {
        let (Some(expected), Ok(message)) = (&case.text, read(&case.src)) else {
            continue;
        };
        let Body::Pattern(pattern) = &message.body else {
            continue;
        };
        let text: Option<String> = pattern
            .iter()
            .map(|part| match part {
                Part::Text(text) => Some(text.clone()),
                Part::Expression(expression) => {
                    text_of(expression, &message.declarations, &case.arguments)
                }
                Part::Markup(_) => Some(String::new()),
            })
            .collect();
        let Some(text) = text else { continue };
        assert_eq!(&text, expected, "{}", case.shown);
        written += 1;
    }
    assert!(written >= 60, "only {written} messages were written");
}

/// What is wrong with `text`: the name of each error and the character it is at.
fn told(text: &str) -> Vec<(&'static str, &str)> {
    match read(text) {
        Ok(_) => Vec::new(),
        Err(refused) => refused
            .iter()
            .map(|r| (r.error.name(), &text[r.at..]))
            .collect(),
    }
}

/// Each refusal is where the message is wrong, and every data model error of a message is told
/// at once, in the order of where it is.
#[test]
fn a_refusal_is_where_the_message_breaks_the_rule() {
    assert_eq!(told("You paid {$name"), [("Syntax Error", "")]);
    assert_eq!(told("You paid {$name :}"), [("Syntax Error", "}")]);
    assert_eq!(told("a } b"), [("Syntax Error", "} b")]);
    assert_eq!(
        told(".input {$n :integer} .match $n one {{a}} one {{b}}"),
        [
            ("Missing Fallback Variant", "$n one {{a}} one {{b}}"),
            ("Duplicate Variant", "one {{b}}"),
        ]
    );
    assert_eq!(
        told(".input {$n} .input {$n} .match $n * * {{{:f a=1 a=2}}}"),
        [
            (
                "Duplicate Declaration",
                "$n} .match $n * * {{{:f a=1 a=2}}}"
            ),
            ("Missing Selector Annotation", "$n * * {{{:f a=1 a=2}}}"),
            ("Variant Key Mismatch", "* * {{{:f a=1 a=2}}}"),
            ("Duplicate Option Name", "a=2}}}"),
        ]
    );
}

/// What no test of the suite tries of the grammar: U+0000 in a text and in a literal, a mark of
/// direction before a misspelled keyword, a selector that is a chain of names for one with a
/// function, a noncharacter past the first plane, and a name and a key in two canonically
/// equivalent spellings.
#[test]
fn what_the_suite_leaves_out_is_held_too() {
    assert_eq!(told("a\0b"), [("Syntax Error", "\0b")]);
    assert_eq!(told("{|a\0b|}"), [("Syntax Error", "\0b|}")]);
    assert_eq!(
        told("\u{200E}.locale $x = {1} {{a}}"),
        [("Syntax Error", "e $x = {1} {{a}}")]
    );
    assert_eq!(told("{a\u{1FFFE}}"), [("Syntax Error", "\u{1FFFE}}")]);
    assert_eq!(
        told(".input {$a :integer} .local $b = {$a} .local $c = {$b} .match $c * {{x}}"),
        []
    );
    let message = read(".input {$\u{212B} :string} .match $\u{C5} |\u{212B}| {{a}} * {{b}}")
        .expect("the variable is declared under its canonical equivalent");
    let Body::Select(select) = message.body else {
        panic!("the message chooses among variants");
    };
    assert_eq!(select.selectors[0].name, "\u{C5}");
    assert_eq!(select.variants[0].keys, [Key::Literal("\u{C5}".into())]);
}

/// The words of a refusal name the error as the specification does, and what is asked for.
#[test]
fn a_refusal_says_the_error_and_what_is_expected() {
    let words = |text: &str| -> Vec<String> {
        read(text)
            .expect_err("the message is refused")
            .iter()
            .map(|refused| refused.error.to_string())
            .collect()
    };
    assert_eq!(
        words("{$count integer}"),
        ["Syntax Error: a space, or the } that ends the placeholder, is expected here"]
    );
    assert_eq!(
        words(".input {$count} .match $count one {{a}} * {{b}}"),
        [
            "Missing Selector Annotation: the selector $count is declared with no function, and \
             only a function says how a value is matched against a key"
        ]
    );
    let refused = read(".input {$n :integer} .match $n * * {{a}}").expect_err("two keys for one");
    assert_eq!(
        refused[0].error,
        MessageError::VariantKeyMismatch {
            keys: 2,
            selectors: 1
        }
    );
}

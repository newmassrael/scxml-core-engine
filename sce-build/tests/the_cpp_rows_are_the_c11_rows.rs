// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The C++ rows of every generatable document are the C11 rows, byte for byte
//! (docs/adr/0242, order step 1; docs/adr/0064, decision 8).
//!
//! Both machines hold the document as the one engine reads it, the rows of
//! `sce/engine/tables.h` that `DocumentTables::of` computes: the C11 machine
//! in its source (`c/engine_tables.jinja2`), the C++ machine in its policy
//! (`state_machine.jinja2`). For every document of the corpus both backends
//! write, each array of rows is read out of what each wrote, and the two must
//! be the same text, line for line, once each event is read as its number:
//! the C11 machine names an event by its enumerator `<MACHINE>_EVENT_<NAME>`,
//! the C++ machine by `static_cast<sce_event_id_t>(Event::<Name>)`, and each
//! enumerator is read as the value the machine's own enumeration gives it.
//!
//! The tables of both name the same procedures of the one engine too: the walk
//! (the row walk where the document's class allows it, the general walk
//! otherwise) and the procedures of a `<history>` and of a `<parallel>`
//! where the document has one, so the two machines of a document run the same
//! walk (docs/adr/0242, the amendment of 2026-12-21). The C11 machine names a
//! procedure `&sce_engine_<name>`, the C++ machine
//! `&::SCE::Engine::sce_engine_<name>`.

use crate::common;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use sce_build::generator::{generate_c11, generate_cpp};
use sce_build::model::SCXMLModel;

use common::runtime_tables;

/// Each array of rows, as the C11 source and the C++ policy name it.
const ARRAYS: [(&str, &str); 12] = [
    ("k_engine_states", "ENGINE_STATES"),
    ("k_engine_histories", "ENGINE_HISTORIES"),
    ("k_engine_transitions", "ENGINE_TRANSITIONS"),
    ("k_engine_targets", "ENGINE_TARGETS"),
    ("k_engine_entry_rows", "ENGINE_ENTRY_ROWS"),
    ("k_engine_entry_paths", "ENGINE_ENTRY_PATHS"),
    ("k_engine_first_written", "ENGINE_FIRST_WRITTEN"),
    ("k_engine_triggers", "ENGINE_TRIGGERS"),
    ("k_engine_trigger_events", "ENGINE_TRIGGER_EVENTS"),
    ("k_engine_first_cell", "ENGINE_FIRST_CELL"),
    ("k_engine_cells", "ENGINE_CELLS"),
    ("k_engine_candidate_lists", "ENGINE_CANDIDATE_LISTS"),
];

/// The fewest documents both backends write that the comparison must read: a
/// corpus whose documents one backend stopped writing would otherwise pass by
/// comparing nothing.
const LEAST_COMPARED: usize = 100;

/// How the C++ machine spells an event in its rows, up to its enumerator.
const CPP_EVENT: &str = "static_cast<sce_event_id_t>(Event::";

/// How each machine declares its tables, and how it names a procedure of the
/// one engine in them, up to the procedure's name.
const C11_TABLES: (&str, &str) = ("sce_document_tables_t k_engine_tables", "&");
const CPP_TABLES: (&str, &str) = ("sce_document_tables_t ENGINE_TABLES", "&::SCE::Engine::");

fn templates() -> PathBuf {
    common::repository::root().join("tools/codegen/templates")
}

/// The entries of the array `name` in `code`, its lines trimmed, read from
/// after `opening` up to `closing`: `None` when the machine declares no such
/// array.
fn entries(code: &str, name: &str, opening: &str, closing: &str) -> Option<String> {
    let declared = code.find(name)?;
    let opened = declared + code[declared..].find(opening)? + opening.len();
    let closed = opened + code[opened..].find(closing)?;
    Some(
        code[opened..closed]
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty())
            .collect::<Vec<_>>()
            .join("\n"),
    )
}

/// The entries of the C11 machine's array `name`, declared
/// `static const T name[N] = { ... };`.
fn c11_array(code: &str, name: &str) -> Option<String> {
    entries(code, &format!("{name}["), "= {", "};")
}

/// The entries of the C++ policy's array `name`, declared
/// `static constexpr std::array<T, N> name{ { ... } };`.
fn cpp_array(code: &str, name: &str) -> Option<String> {
    entries(code, &format!("{name}{{ {{"), "{ {", "} };")
}

/// The procedures of the one engine the tables `declared` in `code` name, in
/// the order they name them, each as its own name: `None` when the machine
/// declares no tables.
fn procedures(code: &str, (declared, prefix): (&str, &str)) -> Option<Vec<String>> {
    let initializer = entries(code, declared, "= {", "};")?;
    Some(
        initializer
            .split(',')
            .map(str::trim)
            .filter_map(|entry| entry.strip_prefix(prefix))
            .filter(|name| name.starts_with("sce_engine_"))
            .map(str::to_string)
            .collect(),
    )
}

/// `text` with each identifier `numbers` names replaced by its number.
fn numbered_identifiers(text: &str, numbers: &BTreeMap<String, usize>) -> String {
    let mut read = String::with_capacity(text.len());
    let mut identifier = String::new();
    let flush = |identifier: &mut String, read: &mut String| {
        match numbers.get(identifier.as_str()) {
            Some(number) => read.push_str(&number.to_string()),
            None => read.push_str(identifier),
        }
        identifier.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '_' {
            identifier.push(c);
        } else {
            flush(&mut identifier, &mut read);
            read.push(c);
        }
    }
    flush(&mut identifier, &mut read);
    read
}

/// `text` with each C++ spelling of an event replaced by its number.
fn numbered_cpp_events(text: &str, numbers: &BTreeMap<String, usize>) -> String {
    let mut read = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(CPP_EVENT) {
        read.push_str(&rest[..at]);
        let after = &rest[at + CPP_EVENT.len()..];
        let end = after
            .find(')')
            .unwrap_or_else(|| panic!("an event's spelling is closed: {rest}"));
        let variant = &after[..end];
        let number = numbers
            .get(variant)
            .unwrap_or_else(|| panic!("`Event::{variant}` is an event the machine numbers"));
        read.push_str(&number.to_string());
        rest = &after[end + 1..];
    }
    read.push_str(rest);
    read
}

/// The body of the first enumeration `opening` opens in `code`, each of its
/// enumerators with what follows it up to the next comma, comments dropped.
fn enumerators<'a>(code: &'a str, opening: &str) -> Vec<&'a str> {
    let opened = code
        .find(opening)
        .unwrap_or_else(|| panic!("the machine declares `{opening}`"))
        + opening.len();
    let closed = opened
        + code[opened..]
            .find("};")
            .expect("the enumeration is closed");
    code[opened..closed]
        .lines()
        .map(|line| line.split("//").next().unwrap_or_default())
        .flat_map(|line| line.split(','))
        .map(str::trim)
        .filter(|item| !item.is_empty())
        .collect()
}

/// The value of each enumerator of the C11 machine's events, which C gives
/// them in order from 0.
fn c11_event_numbers(c11: &str) -> BTreeMap<String, usize> {
    enumerators(c11, "_event_e {")
        .into_iter()
        .enumerate()
        .map(|(value, name)| (name.to_string(), value))
        .collect()
}

/// The value of each enumerator of the C++ machine's `Event`, which it
/// states.
fn cpp_event_numbers(cpp: &str) -> BTreeMap<String, usize> {
    enumerators(cpp, "enum class Event : uint8_t {")
        .into_iter()
        .map(|item| {
            let (name, value) = item
                .split_once('=')
                .unwrap_or_else(|| panic!("`{item}` states its value"));
            let value = value
                .trim()
                .parse()
                .unwrap_or_else(|_| panic!("`{item}` states a number"));
            (name.trim().to_string(), value)
        })
        .collect()
}

/// What each backend writes of `model`, every file of it one after the
/// other, or `None` when either refuses the document.
fn both(model: &SCXMLModel) -> Option<(String, String)> {
    let join = |files: Vec<(String, String)>| -> String {
        files
            .into_iter()
            .map(|(_, text)| text)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let c11 = generate_c11(model, &templates(), "rows", None).ok()?;
    let cpp = generate_cpp(model, &templates(), "rows", None).ok()?;
    Some((join(c11.files), join(cpp.files)))
}

/// The arrays of rows of `path` on which the two backends differ, each as
/// its C11 and C++ text, or `None` when either backend refuses it.
fn differences(path: &Path, model: &SCXMLModel) -> Option<Vec<String>> {
    let (c11, cpp) = both(model)?;
    let (c11_numbers, cpp_numbers) = (c11_event_numbers(&c11), cpp_event_numbers(&cpp));
    let mut differ = Vec::new();
    for (c11_name, cpp_name) in ARRAYS {
        let c11_rows =
            c11_array(&c11, c11_name).map(|rows| numbered_identifiers(&rows, &c11_numbers));
        let cpp_rows =
            cpp_array(&cpp, cpp_name).map(|rows| numbered_cpp_events(&rows, &cpp_numbers));
        if c11_rows != cpp_rows {
            differ.push(format!(
                "{}: {c11_name} / {cpp_name}\n  C11: {c11_rows:?}\n  C++: {cpp_rows:?}",
                path.display()
            ));
        }
    }
    let (c11_procedures, cpp_procedures) =
        (procedures(&c11, C11_TABLES), procedures(&cpp, CPP_TABLES));
    if c11_procedures != cpp_procedures || c11_procedures.is_none() {
        differ.push(format!(
            "{}: the procedures the tables name\n  C11: {c11_procedures:?}\n  C++: {cpp_procedures:?}",
            path.display()
        ));
    }
    Some(differ)
}

#[test]
fn the_cpp_rows_of_every_generatable_document_are_the_c11_rows() {
    let corpus = common::repository::files_git_tracks(&["*.scxml"]);
    let mut compared = 0usize;
    let mut differ = Vec::new();
    for path in &corpus {
        let Some(model) = runtime_tables::generatable(path) else {
            continue;
        };
        let Some(found) = differences(path, &model) else {
            continue;
        };
        compared += 1;
        differ.extend(found);
    }
    assert!(
        differ.is_empty(),
        "{} array(s) of rows differ between the C11 and the C++ machine:\n{}",
        differ.len(),
        differ.join("\n")
    );
    assert!(
        compared >= LEAST_COMPARED,
        "both backends wrote {compared} documents of the corpus, fewer than {LEAST_COMPARED}"
    );
}

/// The comparison reads each event as its number on both sides: a C11 row
/// that names `_EVENT_GO` and a C++ row that names `Event::Go` are the same
/// row when both number `go` alike, and two rows that name different events
/// are not. Red if the reading of either spelling stops being exact.
#[test]
fn an_event_is_read_as_its_number_on_both_sides() {
    let c11 = BTreeMap::from([
        ("M_EVENT_NONE".to_string(), 0),
        ("M_EVENT_GO".to_string(), 2),
    ]);
    let cpp = BTreeMap::from([("NONE".to_string(), 0), ("Go".to_string(), 2)]);
    assert_eq!(
        numbered_identifiers("{M_EVENT_GO, 0U}, {M_EVENT_GO_ON, 1U}", &c11),
        "{2, 0U}, {M_EVENT_GO_ON, 1U}"
    );
    assert_eq!(
        numbered_cpp_events("{static_cast<sce_event_id_t>(Event::Go), 0U}", &cpp),
        "{2, 0U}"
    );
    assert_eq!(
        numbered_cpp_events("1U, static_cast<sce_event_id_t>(Event::NONE)", &cpp),
        numbered_identifiers("1U, M_EVENT_NONE", &c11)
    );
    assert_eq!(
        c11_array(
            "static const uint16_t k_engine_triggers[2] = {\n    0U, 2U\n};\n",
            "k_engine_triggers"
        ),
        Some("0U, 2U".to_string())
    );
    assert_eq!(
        cpp_array(
            "    static constexpr std::array<std::uint16_t, 2> ENGINE_TRIGGERS{ {\n        0U, 2U\n    } };\n",
            "ENGINE_TRIGGERS"
        ),
        Some("0U, 2U".to_string())
    );
    assert_eq!(
        cpp_array(
            "    static constexpr std::array<sce_candidate_cell_t, 1> ENGINE_CELLS{ {\n        {static_cast<sce_event_id_t>(Event::Go), 0U}\n    } };\n",
            "ENGINE_CELLS"
        ),
        Some("{static_cast<sce_event_id_t>(Event::Go), 0U}".to_string())
    );
    assert_eq!(cpp_array("no rows", "ENGINE_TRIGGERS"), None);
    assert_eq!(
        procedures(
            "static const sce_document_tables_t k_engine_tables = {\n    k_engine_states,\n    &sce_engine_general_walk,\n    NULL,\n    &sce_engine_history,\n    NULL,\n    &k_engine_selection,\n};\n",
            C11_TABLES
        ),
        Some(vec![
            "sce_engine_general_walk".to_string(),
            "sce_engine_history".to_string()
        ])
    );
    assert_eq!(
        procedures(
            "    static constexpr sce_document_tables_t ENGINE_TABLES = {\n        ENGINE_STATES.data(),\n        &::SCE::Engine::sce_engine_general_walk,\n        nullptr,\n        &::SCE::Engine::sce_engine_history,\n        nullptr,\n        &ENGINE_SELECTION,\n    };\n",
            CPP_TABLES
        ),
        procedures(
            "static const sce_document_tables_t k_engine_tables = {\n    &sce_engine_general_walk,\n    &sce_engine_history,\n};\n",
            C11_TABLES
        )
    );
    assert_eq!(procedures("no tables", CPP_TABLES), None);
    assert_eq!(
        c11_event_numbers(
            "enum m_event_e {\n    M_EVENT_NONE,\n    M_EVENT_BACK,\n    M_EVENT_GO\n};"
        ),
        BTreeMap::from([
            ("M_EVENT_NONE".to_string(), 0),
            ("M_EVENT_BACK".to_string(), 1),
            ("M_EVENT_GO".to_string(), 2)
        ])
    );
    assert_eq!(
        cpp_event_numbers(
            "enum class Event : uint8_t {\n    NONE = 0,  // the null event\n    Back = 1,\n    Go = 2\n};"
        ),
        BTreeMap::from([
            ("NONE".to_string(), 0),
            ("Back".to_string(), 1),
            ("Go".to_string(), 2)
        ])
    );
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The documents the store binding's record amends say so, carry the text its "Amendments" gives
//! them, and state what the binding holds (docs/adr/0182, "Order of work" step 11).
//!
//! The record's "Amends" names each document its landing moves, and each gains an "Amended by:
//! ADR 0182" line. Its section "Amendments" gives the text each amended record gains, under the
//! decision it amends, so a record that carries the line with other words, or under another
//! decision, says something the record did not decide; that text is read here word for word. What
//! the documents state of the binding's default window and of the reader of its queues is read
//! against the sources that declare them, as `forge::journal::documents` holds the journal's.

use std::collections::BTreeSet;

/// The record.
const RECORD: &str = include_str!(
    "../../../docs/adr/0182-the-machines-of-one-deployment-that-keep-their-sessions-in-one-store-send-to-each-other-through-it.md"
);

const MESH: &str = include_str!("../../../SCE_MESH.md");
const SUBSET: &str = include_str!("../../../docs/SCE_ACCEPTED_SUBSET.md");
const SERVER_DEPLOY: &str = include_str!("../../../docs/SCE_SERVER_DEPLOY.md");
const POOL_RECORD: &str = include_str!(
    "../../../docs/adr/0107-a-server-keeps-a-durable-session-per-key-and-a-client-reaches-it-by-mesh-over-http.md"
);
const SERVER_RECORD: &str = include_str!(
    "../../../docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md"
);
const INSTANCES_RECORD: &str = include_str!(
    "../../../docs/adr/0113-a-machine-of-a-deployment-may-run-as-an-open-set-of-instances-and-a-server-binds-each-as-it-arrives.md"
);
const JOURNAL_RECORD: &str = include_str!(
    "../../../docs/adr/0114-a-keyed-sessions-facts-are-kept-in-a-journal-written-with-its-state-and-a-follower-reads-them-in-an-order-that-misses-nothing.md"
);

/// The reader of a pool's queues, which declares its page and its window.
const QUEUE: &str = include_str!("../../../backends/rust/mesh/src/pool/queue.rs");

/// Each document the record amends, by the name its "Amends" gives it, and its text.
const AMENDED: &[(&str, &str)] = &[
    ("ADR 0107", POOL_RECORD),
    ("ADR 0109", SERVER_RECORD),
    ("ADR 0113", INSTANCES_RECORD),
    ("ADR 0114", JOURNAL_RECORD),
    ("SCE_MESH.md", MESH),
    ("docs/SCE_SERVER_DEPLOY.md", SERVER_DEPLOY),
    ("docs/SCE_ACCEPTED_SUBSET.md", SUBSET),
];

/// The bullets of the header of `record`, the text before its first section, each with its
/// continuation lines joined to it by one space.
fn header_bullets(record: &str) -> Vec<String> {
    let mut bullets: Vec<String> = Vec::new();
    for line in record.lines().take_while(|line| !line.starts_with("## ")) {
        if line.starts_with("- ") {
            bullets.push(line.to_string());
        } else if let (Some(bullet), true) = (bullets.last_mut(), line.starts_with("  ")) {
            bullet.push(' ');
            bullet.push_str(line.trim());
        }
    }
    bullets
}

/// The record's "Amends" bullet, its lines joined.
fn amends() -> String {
    header_bullets(RECORD)
        .into_iter()
        .find(|bullet| bullet.starts_with("- Amends"))
        .expect("the record's header names what it amends")
}

/// The body of the record's section `title`: from its heading to the next one.
fn section(title: &str) -> &'static str {
    RECORD
        .split(&format!("\n## {title}\n"))
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_else(|| panic!("the record has no section \"{title}\""))
}

/// One bullet of the record's "Amendments": the record it amends (`ADR 0107`), the place in it
/// (`D3`, `"Not in scope"`) and the text that record gains there.
struct Amendment {
    record: String,
    place: String,
    text: String,
}

/// The bullets of the record's "Amendments", each `- **ADR <n> <place>.** <text>`.
fn amendments() -> Vec<Amendment> {
    let mut bullets: Vec<String> = Vec::new();
    for line in section("Amendments").lines() {
        if line.starts_with("- **ADR ") {
            bullets.push(line.to_string());
        } else if let (Some(bullet), true) = (bullets.last_mut(), line.starts_with("  ")) {
            bullet.push(' ');
            bullet.push_str(line.trim());
        }
    }
    bullets
        .iter()
        .map(|bullet| {
            let (head, text) = bullet
                .strip_prefix("- **")
                .and_then(|rest| rest.split_once(".** "))
                .unwrap_or_else(|| {
                    panic!("an amendment is no '- **ADR <n> <place>.** ': {bullet}")
                });
            let (number, place) = head
                .strip_prefix("ADR ")
                .and_then(|rest| rest.split_once(' '))
                .unwrap_or_else(|| panic!("an amendment names no record and place: {bullet}"));
            Amendment {
                record: format!("ADR {number}"),
                place: place.to_string(),
                text: text.to_string(),
            }
        })
        .collect()
}

/// `text` with every run of white space one space, so a text wrapped at another width reads the
/// same.
fn words(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Whether `text` says the record amended it, in either spelling the documents give the line.
fn says_it_is_amended(text: &str) -> bool {
    text.contains("Amended by: ADR 0182") || text.contains("Amended by ADR 0182")
}

/// Whether `day` is a day written `YYYY-MM-DD`.
fn is_day(day: &str) -> bool {
    day.len() == 10
        && day.bytes().enumerate().all(|(at, byte)| {
            if at == 4 || at == 7 {
                byte == b'-'
            } else {
                byte.is_ascii_digit()
            }
        })
}

/// Whether `step`, the text after a step's number, opens with what became of it and the day:
/// `(landed 2026-12-03)`, `(built 2026-12-09)`.
fn is_marked(step: &str) -> bool {
    step.strip_prefix('(')
        .and_then(|rest| rest.split_once(')'))
        .and_then(|(mark, _)| mark.split_once(' '))
        .is_some_and(|(what, day)| {
            !what.is_empty() && what.bytes().all(|byte| byte.is_ascii_lowercase()) && is_day(day)
        })
}

/// The value the declaration that starts with `declaration` gives in `source`, its digit
/// separators dropped, as a number.
fn declared_number(source: &str, declaration: &str) -> u64 {
    let value = source
        .lines()
        .find(|line| line.trim_start().starts_with(declaration))
        .and_then(|line| line.split_once(" = "))
        .and_then(|(_, value)| value.trim_end().strip_suffix(';'))
        .unwrap_or_else(|| panic!("no declaration '{declaration} = ..;' in the source"))
        .replace('_', "");
    value
        .parse()
        .unwrap_or_else(|_| panic!("'{declaration}' is no number: '{value}'"))
}

/// docs/adr/0182, "Amends": every document the record names carries an "Amended by: ADR 0182"
/// line, and this test reads every one it names. Red if a named document loses its line, or the
/// record names a document this test does not read.
#[test]
fn every_document_the_record_amends_says_it_is_amended() {
    let bullet = amends();
    let named: BTreeSet<&str> = bullet
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|token| token.ends_with(".md"))
        .collect();
    let listed: BTreeSet<&str> = AMENDED
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| name.ends_with(".md"))
        .collect();
    assert_eq!(
        named, listed,
        "the documents the record's \"Amends\" names are not the ones this test reads"
    );
    for (name, _) in AMENDED.iter().filter(|(name, _)| !name.ends_with(".md")) {
        assert!(
            bullet.contains(name),
            "the record's \"Amends\" no longer names {name}: {bullet}"
        );
    }
    let silent: Vec<&str> = AMENDED
        .iter()
        .filter(|(_, text)| !says_it_is_amended(text))
        .map(|(name, _)| *name)
        .collect();
    assert!(
        silent.is_empty(),
        "documents ADR 0182 amends that carry no \"Amended by: ADR 0182\" line: {silent:?}"
    );
}

/// docs/adr/0182, "Amendments": each record it amends carries, in its header, the line
/// `- Amended by: ADR 0182, in <place>: <text>` with the text the section gives it, word for word,
/// and the section amends exactly the records "Amends" names. Red if a line's words or place
/// differ from the section, if a record lacks one, or if the section and "Amends" part.
#[test]
fn each_amended_record_carries_the_text_the_amendments_give_it() {
    let amendments = amendments();
    let amended: BTreeSet<&str> = amendments
        .iter()
        .map(|amendment| amendment.record.as_str())
        .collect();
    let records: BTreeSet<&str> = AMENDED
        .iter()
        .map(|(name, _)| *name)
        .filter(|name| name.starts_with("ADR "))
        .collect();
    assert_eq!(
        amended, records,
        "the records the section \"Amendments\" amends are not the ones \"Amends\" names"
    );
    let mut wrong: Vec<String> = Vec::new();
    for amendment in &amendments {
        let (_, text) = AMENDED
            .iter()
            .find(|(name, _)| *name == amendment.record)
            .expect("every amended record is read");
        let opening = format!("- Amended by: ADR 0182, in {}: ", amendment.place);
        let carried: Vec<String> = header_bullets(text)
            .into_iter()
            .filter_map(|bullet| bullet.strip_prefix(&opening).map(words))
            .collect();
        if !carried.contains(&words(&amendment.text)) {
            wrong.push(format!(
                "{} carries no line '{opening}{}' (it carries {carried:?})",
                amendment.record, amendment.text
            ));
        }
    }
    assert!(
        wrong.is_empty(),
        "records whose \"Amended by: ADR 0182\" line is not the record's text:\n  {}",
        wrong.join("\n  ")
    );
}

/// docs/adr/0182, "Order of work": every step says what became of it and on which day. Red if a
/// step is added, or one is left unmarked.
#[test]
fn the_record_says_what_became_of_each_step_of_its_order_of_work() {
    let steps: Vec<&str> = section("Order of work")
        .lines()
        .filter_map(|line| {
            let (number, step) = line.split_once(". ")?;
            number.parse::<u32>().ok().map(|_| step)
        })
        .collect();
    assert_eq!(
        steps.len(),
        11,
        "the record's order of work has eleven steps"
    );
    let open: Vec<&str> = steps.into_iter().filter(|step| !is_marked(step)).collect();
    assert!(
        open.is_empty(),
        "steps of ADR 0182 that do not say what became of them: {open:?}"
    );
}

/// docs/adr/0182, D3 and D6: the documents state the default window of a store binding and the
/// bounds of the reader of its queues as the build and the host core declare them. Red if a
/// number moves in the source and not in a document.
#[test]
fn the_documents_state_what_the_store_binding_holds() {
    let window = super::topology::STORE_DEFAULT_WINDOW;
    let page = declared_number(QUEUE, "pub const QUEUE_PAGE:");
    let held = declared_number(QUEUE, "pub const QUEUE_WINDOW:");
    let statements = [
        (
            "docs/SCE_ACCEPTED_SUBSET.md",
            SUBSET,
            format!("`window` (default {window})"),
        ),
        ("SCE_MESH.md", MESH, format!("`window` (default {window})")),
        ("SCE_MESH.md", MESH, format!("`QUEUE_PAGE` ({page})")),
        ("SCE_MESH.md", MESH, format!("`QUEUE_WINDOW` ({held})")),
    ];
    let unstated: Vec<String> = statements
        .iter()
        .filter(|(_, text, statement)| !text.contains(statement.as_str()))
        .map(|(name, _, statement)| format!("{name}: {statement:?}"))
        .collect();
    assert!(
        unstated.is_empty(),
        "documents that do not state what the store binding holds:\n  {}",
        unstated.join("\n  ")
    );
}

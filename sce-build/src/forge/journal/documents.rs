// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The documents the records of the event journal amend say so, and state what its parts hold
//! (docs/adr/0114, "Order of work" step 5; docs/adr/0243, "Order of work" step 8).
//!
//! A record's "Amends" names each document its landing moves, and each gains an "Amended by:
//! ADR <n>" line in the landing that moves it. A document a landing forgot keeps describing the
//! server as it was, and nothing disagreed: three of the six ADR 0114 named had no such line when
//! the record's last step of code landed. What the documents state of the reader of a followed
//! journal, of the store's layout and of who writes an observed stream is read here against the
//! sources that hold it, as `mesh::transport`'s tests hold SCE_MESH.md's matrix to the registry.

use std::collections::BTreeSet;

/// The record of the journal.
const JOURNAL_RECORD: &str = include_str!(
    "../../../../docs/adr/0114-a-keyed-sessions-facts-are-kept-in-a-journal-written-with-its-state-and-a-follower-reads-them-in-an-order-that-misses-nothing.md"
);

/// The record of an outside store kept in step with it both ways.
const OUTSIDE_RECORD: &str = include_str!(
    "../../../../docs/adr/0243-an-outside-store-is-kept-in-step-both-ways-a-pulled-change-is-appended-once-with-its-cursor-in-one-write-and-a-fact-is-carried-out-once-under-a-key-drawn-from-its-position.md"
);

const MESH: &str = include_str!("../../../../SCE_MESH.md");
const SUBSET: &str = include_str!("../../../../docs/SCE_ACCEPTED_SUBSET.md");
const SERVER_DEPLOY: &str = include_str!("../../../../docs/SCE_SERVER_DEPLOY.md");
const SEALED_RECORD: &str = include_str!("../../../../docs/SCE_SEALED_RECORD.md");
const HOST_FEATURES: &str = include_str!("../../../../docs/SCE_HOST_FEATURES.md");
const SEAMS: &str = include_str!("../../../../docs/SCE_SEAMS.md");
const SERVER_RECORD: &str = include_str!(
    "../../../../docs/adr/0109-a-server-on-the-public-network-keeps-what-it-owes-bounds-what-its-clients-cost-and-is-upgraded-in-place.md"
);
const EXCHANGE_RECORD: &str = include_str!(
    "../../../../docs/adr/0150-an-outbound-http-exchange-is-bounded-by-name-carries-bodies-and-credentials-by-handle-and-is-retried-only-under-its-invocations-key.md"
);
const SEAM_RECORD: &str = include_str!(
    "../../../../docs/adr/0170-a-seam-is-a-document-of-its-operations-its-abstract-state-its-world-and-their-contracts-and-a-generated-harness-proves-each-body-by-induction-under-a-checked-condition-that-makes-the-proof-complete.md"
);

/// The reader of a followed journal, which declares its page, its window and the origin type of
/// what it hands a session.
const FOLLOW: &str = include_str!("../../../../backends/rust/mesh/src/pool/follow.rs");

/// The reference store, which declares its layout.
const SQLITE: &str = include_str!("../../../../backends/rust/session-store/src/sqlite.rs");

/// The standard record of a pull, which declares the bound of its cursor.
const PULLED: &str = include_str!("../../../../stdlib/journal/pulled.scxml");

/// A record, and the documents its "Amends" names.
struct Record {
    /// Its number, as a document names it: `ADR 0114`.
    name: &'static str,
    text: &'static str,
    /// Each document it amends, by the name its "Amends" gives it, and that document's text.
    amended: &'static [(&'static str, &'static str)],
    /// How many steps its "Order of work" has.
    steps: usize,
    /// The steps, by their numbers, that may stand without the day they landed.
    open: &'static [usize],
}

const RECORDS: &[Record] = &[
    Record {
        name: "ADR 0114",
        text: JOURNAL_RECORD,
        amended: &[
            ("SCE_MESH.md", MESH),
            ("ADR 0109", SERVER_RECORD),
            ("docs/SCE_ACCEPTED_SUBSET.md", SUBSET),
            ("docs/SCE_SERVER_DEPLOY.md", SERVER_DEPLOY),
            ("docs/SCE_SEALED_RECORD.md", SEALED_RECORD),
            ("docs/SCE_HOST_FEATURES.md", HOST_FEATURES),
        ],
        steps: 5,
        open: &[],
    },
    Record {
        name: "ADR 0243",
        text: OUTSIDE_RECORD,
        amended: &[
            ("ADR 0114", JOURNAL_RECORD),
            ("ADR 0150", EXCHANGE_RECORD),
            ("ADR 0170", SEAM_RECORD),
            ("docs/SCE_SERVER_DEPLOY.md", SERVER_DEPLOY),
            ("SCE_MESH.md", MESH),
            ("docs/SCE_SEAMS.md", SEAMS),
            ("docs/SCE_ACCEPTED_SUBSET.md", SUBSET),
        ],
        steps: 8,
        // The worked deployment.
        open: &[7],
    },
];

/// The bullets of the header of `record`, the text before its first section, each with its
/// continuation lines joined to it by one space.
pub(crate) fn header_bullets(record: &str) -> Vec<String> {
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

impl Record {
    /// Its "Amends" bullet, its lines joined.
    fn amends(&self) -> String {
        header_bullets(self.text)
            .into_iter()
            .find(|bullet| bullet.starts_with("- Amends"))
            .unwrap_or_else(|| panic!("the header of {} names what it amends", self.name))
    }

    /// Whether `text` says this record amended it, in either spelling the documents give the
    /// line.
    fn amended_line_of(&self, text: &str) -> bool {
        ["Amended by: ", "Amended by "]
            .iter()
            .any(|opening| text.contains(&format!("{opening}{}", self.name)))
    }
}

/// The documents and the records `bullet` names: each token in backticks that ends in `.md`, and
/// each `ADR <n>` but `own`, the record the bullet is of.
fn named(bullet: &str, own: &str) -> BTreeSet<String> {
    let documents = bullet
        .split('`')
        .skip(1)
        .step_by(2)
        .filter(|token| token.ends_with(".md"))
        .map(str::to_string);
    let records = bullet
        .split("ADR ")
        .skip(1)
        .filter_map(|rest| rest.get(..4))
        .filter(|number| number.bytes().all(|byte| byte.is_ascii_digit()))
        .map(|number| format!("ADR {number}"))
        .filter(|name| name != own);
    documents.chain(records).collect()
}

/// Whether `step`, the text after a step's number, opens with the day it landed: `(YYYY-MM-DD)`.
fn is_dated(step: &str) -> bool {
    step.strip_prefix('(')
        .and_then(|rest| rest.get(..11))
        .is_some_and(|day| {
            day.ends_with(')')
                && day.bytes().take(10).enumerate().all(|(at, byte)| {
                    if at == 4 || at == 7 {
                        byte == b'-'
                    } else {
                        byte.is_ascii_digit()
                    }
                })
        })
}

/// The value the declaration that starts with `declaration` gives in `source`: the text after
/// `= ` and before its `;`.
fn declared<'s>(source: &'s str, declaration: &str) -> &'s str {
    source
        .lines()
        .find(|line| line.trim_start().starts_with(declaration))
        .and_then(|line| line.split_once(" = "))
        .and_then(|(_, value)| value.trim_end().strip_suffix(';'))
        .unwrap_or_else(|| panic!("no declaration '{declaration} = ..;' in the source"))
}

/// The number a declaration gives, its digit separators dropped.
fn declared_number(source: &str, declaration: &str) -> u64 {
    let value = declared(source, declaration).replace('_', "");
    value
        .parse()
        .unwrap_or_else(|_| panic!("'{declaration}' is no number: '{value}'"))
}

/// Each of `statements`, a document's name, its text and what it states, that the text does not
/// hold.
fn unstated(statements: &[(&str, &str, String)]) -> Vec<String> {
    statements
        .iter()
        .filter(|(_, text, statement)| !text.contains(statement.as_str()))
        .map(|(name, _, statement)| format!("{name}: {statement:?}"))
        .collect()
}

/// Red if a document a record's "Amends" names carries no "Amended by" line of that record, if
/// the record names a document this test does not read, or if it no longer names one it reads.
#[test]
fn every_document_a_record_amends_says_it_is_amended() {
    for record in RECORDS {
        let listed: BTreeSet<String> = record
            .amended
            .iter()
            .map(|(name, _)| (*name).to_string())
            .collect();
        assert_eq!(
            named(&record.amends(), record.name),
            listed,
            "the documents the \"Amends\" of {} names are not the ones this test reads",
            record.name
        );
        let silent: Vec<&str> = record
            .amended
            .iter()
            .filter(|(_, text)| !record.amended_line_of(text))
            .map(|(name, _)| *name)
            .collect();
        assert!(
            silent.is_empty(),
            "documents {0} amends that carry no \"Amended by: {0}\" line: {silent:?}",
            record.name
        );
    }
}

/// docs/adr/0243, "Amends": an item opens `ADR <n> <place>:`, and the header of that record has
/// a line of this one that names the place. Red if a decision "Amends" lists is left out of the
/// record's line, and if the items are no longer read (none would be judged).
#[test]
fn each_record_adr_0243_amends_says_what_of_it_moved() {
    let outside = RECORDS
        .iter()
        .find(|record| record.name == "ADR 0243")
        .expect("the record is one of those read here");
    let places: Vec<(&str, &str)> = outside
        .text
        .lines()
        .take_while(|line| !line.starts_with("## "))
        .filter_map(|line| line.strip_prefix("  - ADR "))
        .filter_map(|item| {
            let (number, rest) = item.split_at_checked(4)?;
            let (place, _) = rest.split_once(':')?;
            // `, "<a section>", item 6 ("<its title>")` or ` D4`: what follows a parenthesis
            // says what the place holds, and names no place.
            let place = place.split_once(" (").map_or(place, |(place, _)| place);
            Some((number, place.trim_start_matches([',', ' '])))
        })
        .collect();
    assert_eq!(
        places,
        [
            ("0114", "D4"),
            ("0114", "D5"),
            ("0114", "D6"),
            ("0114", "D7"),
            ("0150", "D6"),
            ("0170", "\"Amended in order step 6\", item 6"),
        ],
        "the places the record's \"Amends\" names of other records"
    );
    let mut missing: Vec<String> = Vec::new();
    for (number, place) in places {
        let name = format!("ADR {number}");
        let (_, text) = outside
            .amended
            .iter()
            .find(|(amended, _)| *amended == name)
            .unwrap_or_else(|| panic!("{name} is read here"));
        let said = header_bullets(text)
            .iter()
            .any(|bullet| bullet.starts_with("- Amended by: ADR 0243") && bullet.contains(place));
        if !said {
            missing.push(format!("{name}, {place}"));
        }
    }
    assert!(
        missing.is_empty(),
        "places ADR 0243 amends that the amended record's line does not name: {missing:?}"
    );
}

/// Red if a step of either record's "Order of work" is added, or left without the day it landed
/// and not listed as open here.
#[test]
fn each_record_says_when_each_step_of_its_order_of_work_landed() {
    for record in RECORDS {
        let order = record
            .text
            .split("\n## Order of work\n")
            .nth(1)
            .and_then(|rest| rest.split("\n## ").next())
            .unwrap_or_else(|| panic!("{} has an \"Order of work\"", record.name));
        let steps: Vec<(usize, &str)> = order
            .lines()
            .filter_map(|line| {
                let (number, step) = line.split_once(". ")?;
                number.parse().ok().map(|number| (number, step))
            })
            .collect();
        assert_eq!(
            steps.len(),
            record.steps,
            "the steps of the order of work of {}",
            record.name
        );
        let open: Vec<(usize, &str)> = steps
            .into_iter()
            .filter(|(number, step)| !is_dated(step) && !record.open.contains(number))
            .collect();
        assert!(
            open.is_empty(),
            "steps of {} not marked landed: {open:?}",
            record.name
        );
    }
}

#[test]
fn the_documents_state_what_the_reader_and_the_store_hold() {
    let page = declared_number(FOLLOW, "pub const FOLLOW_PAGE:");
    let window = declared_number(FOLLOW, "pub const FOLLOW_WINDOW:");
    let origin_type = declared(FOLLOW, "pub const JOURNAL_ORIGIN_TYPE:").trim_matches('"');
    let layout = declared_number(SQLITE, "const LAYOUT_VERSION:");
    let unstated = unstated(&[
        ("SCE_MESH.md", MESH, format!("`FOLLOW_PAGE` ({page})")),
        ("SCE_MESH.md", MESH, format!("`FOLLOW_WINDOW` ({window})")),
        (
            "SCE_MESH.md",
            MESH,
            format!("`_event.origintype` is `{origin_type}`"),
        ),
        (
            "docs/SCE_SERVER_DEPLOY.md",
            SERVER_DEPLOY,
            format!("names the layout, `{layout}` today"),
        ),
        (
            "docs/SCE_SERVER_DEPLOY.md",
            SERVER_DEPLOY,
            format!("\n| {layout}, "),
        ),
        (
            "docs/SCE_HOST_FEATURES.md",
            HOST_FEATURES,
            format!("(`sce_rust_session_store::SqliteStore`, layout {layout})"),
        ),
    ]);
    assert!(
        unstated.is_empty(),
        "documents that do not state what the reader of a followed journal and the store hold:\n  {}",
        unstated.join("\n  ")
    );
}

/// docs/adr/0114, D6 (amended 2026-12-02): the record and the documents that state the entry a
/// page holds state the bound of its origin id as the build declares it. Red if the number moves
/// in the build and not in a document.
#[test]
fn the_documents_state_the_bound_of_an_origin_id() {
    let named = format!(
        "`{}` ({})",
        super::ORIGIN_LIMIT,
        super::ORIGIN_LIMIT_WRITTEN
    );
    let in_record = format!(
        "`{}` ({} bytes)",
        super::ORIGIN_LIMIT,
        super::ORIGIN_LIMIT_WRITTEN
    );
    let unstated = unstated(&[
        ("ADR 0114", JOURNAL_RECORD, in_record),
        ("docs/SCE_ACCEPTED_SUBSET.md", SUBSET, named.clone()),
        ("docs/SCE_HOST_FEATURES.md", HOST_FEATURES, named),
    ]);
    assert!(
        unstated.is_empty(),
        "documents that do not state the bound of an origin id:\n  {}",
        unstated.join("\n  ")
    );
}

/// docs/adr/0243, D2 to D6: a stream declared `pull:` is written by the writer the build
/// generates, and the documents a reader of the journal's keys goes to say so with the
/// attributes and the bounds the build reads. Red if the runbook says again that no part of SCE
/// writes an observed stream, if it stops saying whose the adapter of a pushed one is, if a
/// document loses a key of the pull, of the readiness of a follower or of the call made for an
/// entry, or if a bound moves in the build and not in a document.
#[test]
fn the_documents_state_who_writes_an_observed_stream() {
    assert!(
        !SERVER_DEPLOY.contains("no part of SCE calls `JournalStore::observe`"),
        "docs/SCE_SERVER_DEPLOY.md says that no part of SCE writes an observed stream"
    );
    let cursor = format!("bytes[{}=", crate::forge::seam::PULL_CURSOR_LIMIT);
    let bound = PULLED
        .split_once(&cursor)
        .and_then(|(_, rest)| rest.split_once(']'))
        .map(|(bound, _)| bound)
        .expect("the standard record of a pull declares the bound of its cursor");
    let in_seams = |text: &str| ("docs/SCE_SEAMS.md", SEAMS, text.to_string());
    let in_subset = |text: &str| ("docs/SCE_ACCEPTED_SUBSET.md", SUBSET, text.to_string());
    let in_deploy = |text: &str| ("docs/SCE_SERVER_DEPLOY.md", SERVER_DEPLOY, text.to_string());
    let in_record = |text: String| ("ADR 0243", OUTSIDE_RECORD, text);
    let unstated = unstated(&[
        in_deploy("A stream declared `pull:` is written by the writer"),
        in_deploy("through `JournalStore::observe` by an adapter the application writes"),
        in_deploy("\n| The pull of an observed stream"),
        in_deploy("\n| A call of a seam that waits"),
        in_deploy("\n| A call made for the entry of a journal"),
        ("SCE_MESH.md", MESH, "\n    pull: <machine>\n".to_string()),
        ("SCE_MESH.md", MESH, "`sce:takes`".to_string()),
        in_seams("`waits=\"true\"`"),
        in_seams("`pull=\"true\"`"),
        in_seams("sce:observes=\""),
        in_seams("sce:for=\""),
        in_seams(&format!("{cursor}{bound}]")),
        in_subset("`sce:takes`"),
        in_subset("`sce:observes=\"<stream>\"`"),
        in_subset("`sce:for=\"<journal>\"`"),
        in_record(format!(
            "`{}` {bound} bytes",
            crate::forge::seam::PULL_CURSOR_LIMIT
        )),
        in_record(format!(
            "`{}` {}",
            super::VERSION_LIMIT,
            super::VERSION_LIMIT_WRITTEN
        )),
    ]);
    assert!(
        unstated.is_empty(),
        "documents that do not state who writes an observed stream:\n  {}",
        unstated.join("\n  ")
    );
}

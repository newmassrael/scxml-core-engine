// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The documents the record of a view amends say so (docs/adr/0151, "Order of work" step 9).
//!
//! The record's "Amends" names each document its landing moves, and each gains an "Amended by:
//! ADR 0151" line in the landing that moves it. A document a landing forgot keeps describing the
//! tree as it was, and nothing disagrees: five of the seven named had no such line when the
//! record's certification landed. The documents are read here against the record, as the event
//! journal's are against its own (`crate::forge::journal`'s `documents`).

use std::collections::BTreeSet;

/// The record.
const RECORD: &str = include_str!(
    "../../../../docs/adr/0151-a-read-model-is-a-view-a-relational-query-over-a-machines-bounded-tables-maintained-by-each-change-and-a-viewers-value-is-computed-only-from-the-rows-the-viewer-may-read.md"
);

const FORGE: &str = include_str!("../../../../SCE_FORGE.md");
const SUBSET: &str = include_str!("../../../../docs/SCE_ACCEPTED_SUBSET.md");
const MAP_RECORD: &str = include_str!(
    "../../../../docs/adr/0108-a-statechart-holds-a-table-by-key-as-a-bounded-map-value-and-a-full-table-answers-full.md"
);
const JOURNAL_RECORD: &str = include_str!(
    "../../../../docs/adr/0114-a-keyed-sessions-facts-are-kept-in-a-journal-written-with-its-state-and-a-follower-reads-them-in-an-order-that-misses-nothing.md"
);
const PROTOCOL_RECORD: &str = include_str!(
    "../../../../docs/adr/0115-a-protocol-is-specified-by-what-it-promises-refined-to-what-it-does-traced-from-the-code-that-does-it-and-a-gate-runs-all-of-it.md"
);
const COST_RECORD: &str = include_str!(
    "../../../../docs/adr/0118-a-documents-cost-is-computed-from-the-plan-its-code-is-printed-from-a-bound-is-an-expression-of-its-named-limits-and-a-flow-has-an-arrival-curve-only-where-something-enforces-it.md"
);
const SUBSCRIPTION_RECORD: &str = include_str!(
    "../../../../docs/adr/0152-a-client-subscribes-to-a-published-value-by-a-cursor-it-holds-and-the-server-owes-it-the-change-since-that-cursor-never-a-queue-of-copies.md"
);

/// Each document the record amends, by the name its "Amends" gives it, and its text.
const AMENDED: &[(&str, &str)] = &[
    ("SCE_FORGE.md", FORGE),
    ("docs/SCE_ACCEPTED_SUBSET.md", SUBSET),
    ("ADR 0114", JOURNAL_RECORD),
    ("ADR 0108", MAP_RECORD),
    ("ADR 0118", COST_RECORD),
    ("ADR 0115", PROTOCOL_RECORD),
    ("ADR 0152", SUBSCRIPTION_RECORD),
];

/// The record's "Amends" bullet, its lines joined: from the line that opens it to the next bullet
/// of the header.
fn amends() -> String {
    let mut lines = RECORD
        .lines()
        .skip_while(|line| !line.starts_with("- Amends"));
    let mut bullet = lines
        .next()
        .expect("the record's header names what it amends")
        .to_string();
    for line in lines.take_while(|line| line.starts_with("  ")) {
        bullet.push(' ');
        bullet.push_str(line.trim());
    }
    bullet
}

/// Red if a document the record's "Amends" names carries no "Amended by: ADR 0151" line, or if
/// the record names a document this test does not read.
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
        .filter(|(_, text)| !text.contains("Amended by: ADR 0151"))
        .map(|(name, _)| *name)
        .collect();
    assert!(
        silent.is_empty(),
        "documents ADR 0151 amends that carry no \"Amended by: ADR 0151\" line: {silent:?}"
    );
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program that measures the renewals of many leases (`src/bin/measure_lease_renewals.rs`,
//! docs/adr/0248, D3), run small and in memory, for what holds on any machine: it renews every
//! lease it says it does, beside the saves of its own process and of the others it was asked for, and
//! has a row for each count it was asked. None of its numbers is read.

use std::process::{Command, Output};

/// Run the program with `arguments`.
fn measure(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_measure_lease_renewals"))
        .args(arguments)
        .output()
        .expect("the program that measures")
}

/// The words of each line of `said` that begins with a place a store was kept in.
fn rows(said: &str) -> Vec<Vec<&str>> {
    said.lines()
        .map(|line| line.split_whitespace().collect::<Vec<_>>())
        .filter(|words| words.first() == Some(&"memory"))
        .collect()
}

#[test]
fn every_count_it_is_asked_has_its_row() {
    let output = measure(&[
        "--held",
        "1,20",
        "--together",
        "1,50",
        "--leases",
        "200",
        "--others",
        "2",
        "--row-ms",
        "200",
        "--places",
        "memory",
    ]);
    let said = String::from_utf8(output.stdout).expect("what it prints is text");
    assert!(
        output.status.success(),
        "{}\n{said}{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    let rows = rows(&said);
    let of_a_pool: Vec<_> = rows.iter().take(4).map(|row| (row[1], row[2])).collect();
    assert_eq!(
        of_a_pool,
        [
            ("1", "each"),
            ("1", "together"),
            ("20", "each"),
            ("20", "together")
        ],
        "a pass over each count of sessions, renewed each way:\n{said}"
    );
    let of_a_transaction: Vec<_> = rows.iter().skip(4).map(|row| row[1]).collect();
    assert_eq!(
        of_a_transaction,
        ["none", "saves", "1", "50"],
        "the saves with no renewal beside them, a rest after each and then none, and with each \
         count of leases a transaction:\n{said}"
    );
    assert!(said.contains("and there, in 2 others"), "{said}");
}

#[test]
fn a_transaction_of_more_leases_than_there_are_is_refused() {
    let output = measure(&["--together", "201", "--leases", "200"]);
    assert_eq!(output.status.code(), Some(2));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.starts_with("a transaction of 201 leases, and the store holds 200"),
        "{said}"
    );
}

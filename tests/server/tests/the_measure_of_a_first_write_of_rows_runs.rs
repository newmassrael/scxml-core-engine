// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The program that measures the first write of a session by its rows
//! (`src/bin/measure_first_write_of_rows.rs`, docs/adr/0249, "Accepted when", 6), run small, for what
//! holds on any machine: it reads back every row it wrote and the one it added, in memory and on the
//! disk, in the clear and sealed, in pieces of each size and in none, and no save beside it fails.
//! Its times are not read, but for whether there were any.

use std::process::{Command, Output};

/// Run the program with `arguments`.
fn measure(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_measure_first_write_of_rows"))
        .args(arguments)
        .output()
        .expect("the program that measures")
}

#[test]
fn each_store_has_its_row_and_no_save_beside_fails() {
    let output = measure(&[
        "--accounts",
        "20",
        "--groups",
        "5",
        "--memberships",
        "40",
        "--times",
        "2",
        "--places",
        "memory,disk",
        // The accounts and the memberships have more rows than the write has room for, and are
        // staged; the last piece is larger than either.
        "--in-one-write",
        "30",
        "--pieces",
        "7,100",
    ]);
    let said = String::from_utf8(output.stdout).expect("what it prints is text");
    assert!(
        output.status.success(),
        "{}\n{said}{}",
        output.status,
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        said.starts_with(
            "a directory of 20 accounts, 5 groups and 40 memberships: 110 rows, 0.0 MB\n"
        ),
        "{said}"
    );
    let rows: Vec<Vec<&str>> = said
        .lines()
        .map(|line| line.split_whitespace().collect())
        .filter(|words: &Vec<&str>| matches!(words.first(), Some(&"memory" | &"disk")))
        .collect();
    let stores: Vec<_> = rows
        .iter()
        .map(|row| (row[0], row[1], row[2], row[9]))
        .collect();
    let expected: Vec<_> = ["memory", "disk"]
        .into_iter()
        .flat_map(|place| ["clear", "sealed"].map(|store| (place, store)))
        .flat_map(|(place, store)| ["7", "100"].map(|piece| (place, store, piece, "0")))
        .collect();
    assert_eq!(stores, expected, "{said}");
    assert!(rows.iter().all(|row| row.len() == 14), "{said}");
    // The median of a piece and the longest, the write that names them, and a save alone.
    let taken = |row: &Vec<&str>| [5, 6, 7, 10].map(|column| row[column]);
    assert!(
        rows.iter().all(|row| !taken(row).contains(&"0.000")),
        "{said}"
    );
}

#[test]
fn a_directory_that_leaves_no_membership_to_add_is_refused() {
    let output = measure(&["--accounts", "2", "--groups", "2", "--memberships", "4"]);
    assert_eq!(output.status.code(), Some(2));
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(
        said.starts_with("4 memberships of 2 accounts and 2 groups leave none to add"),
        "{said}"
    );
}

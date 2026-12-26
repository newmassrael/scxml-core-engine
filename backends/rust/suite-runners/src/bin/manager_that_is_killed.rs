// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A test manager that starts the program of a suite, has it run a test case
//! that never ends and is killed (docs/adr/0247, D5): the test
//! `a_run_whose_manager_is_killed_ends` of
//! `tests/a_suites_program_holds_the_exchanges_of_a_test_manager.rs` starts it and
//! kills it. The program writes to the standard error it has from here, so that
//! output is at its end when both have ended.
//!
//! ```text
//! manager_that_is_killed <program> <request>
//! ```
//!
//! It prints each line it reads, and waits for the next one until it is killed.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [program, request] = args.as_slice() else {
        panic!("usage: manager_that_is_killed <program> <request>");
    };
    let mut process = Command::new(program)
        .arg("--managed")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("the program starts");
    let mut input = process.stdin.take().expect("a piped input");
    writeln!(input, "{request}").expect("the program reads its input");
    let output = process.stdout.take().expect("a piped output");
    for line in BufReader::new(output).lines() {
        println!("{}", line.expect("the output is text"));
    }
    // The program ended by itself, which the one that is to kill this sees by the
    // end of the output.
    drop(input);
    process.wait().expect("the program is a child of this");
}

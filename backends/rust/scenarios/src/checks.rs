// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! What a machine of the Rust lane alone is held to. No engine-neutral scenario
//! replays one, which every backend would have to replay, so what it answers is
//! written in this crate, each check a function that panics with what differed,
//! as a replay does. A table names them ([`Checks`]): a test target runs each as
//! a test of its name ([`checks!`](crate::checks!)), and the wasm32 module runs
//! each by its name under the hosts that replay the scenarios (`wasm/run.mjs`,
//! `wasm/page.html`), in an instance of its own.

use crate::{graph, pages};

/// The checks of the machines of one kind, each by its name.
pub struct Checks {
    of: &'static str,
    each: &'static [(&'static str, fn())],
}

/// Every table of this crate, in the order a host runs them.
const TABLES: [Checks; 2] = [graph::CHECKS, pages::CHECKS];

impl Checks {
    /// The checks `each` of what `of` names, in the table's order.
    pub(crate) const fn new(of: &'static str, each: &'static [(&'static str, fn())]) -> Self {
        Self { of, each }
    }

    /// The names of the checks, in the table's order.
    pub fn names(&self) -> Vec<&'static str> {
        self.each.iter().map(|(name, _)| *name).collect()
    }

    /// Run the check `name`. Panics, with what differed, where the machine does
    /// not answer what the check holds it to; and for a name that is no check of
    /// this table, which a host would otherwise pass unrun.
    pub fn run(&self, name: &str) {
        let check = self
            .check(name)
            .unwrap_or_else(|| panic!("`{name}` is not a check of {}", self.of));
        check();
    }

    fn check(&self, name: &str) -> Option<fn()> {
        self.each
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, check)| *check)
    }
}

/// The names of the checks of every table: what a host that runs each in an
/// instance of its own asks for them by.
pub fn names() -> Vec<&'static str> {
    TABLES.iter().flat_map(Checks::names).collect()
}

/// Run the check `name` of the table that holds it. Panics as [`Checks::run`]
/// does, and for a name no table holds.
pub fn run(name: &str) {
    let check = TABLES
        .iter()
        .find_map(|table| table.check(name))
        .unwrap_or_else(|| panic!("`{name}` is not a check of any table"));
    check();
}

/// A test of each check of the table `$table`, by its name, and one that the
/// table names every check that is a test here, and no other.
#[macro_export]
macro_rules! checks {
    ($table:expr; $($name:ident),* $(,)?) => {
        $(
            #[test]
            fn $name() {
                $table.run(stringify!($name));
            }
        )*

        /// The wasm32 module runs a check by its name in the library's table:
        /// the table names every check that is a test here, and no other.
        #[test]
        fn the_table_names_every_check() {
            assert_eq!($table.names(), [$(stringify!($name)),*]);
        }
    };
}

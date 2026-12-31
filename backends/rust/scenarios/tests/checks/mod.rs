// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The tests of a table of checks (`sce_rust_scenarios::checks`), for each test
// target that runs one. They are written here and not beside the table, since
// the library has no test target: a `#[test]` in its sources is run by nothing.

/// A test of each check of the table `$table`, by its name, and one that the
/// table names every check that is a test here, and no other.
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

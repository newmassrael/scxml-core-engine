// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The modules of the semantics every model extends, the digest of them a
//! module `sce-codegen model` writes names in its head (docs/adr/0211, D6), and
//! the words by which such a module is told from one a person wrote.
//!
//! Written here once and read from here by two readers. The generator
//! compiles the modules in and writes and judges by them
//! (`super::written_against_problem`). `tools/git-hooks/formal_modules.py`
//! reads this file and the files it names out of the commit a push publishes,
//! and says before any build which generated module of that commit another
//! semantics wrote (docs/adr/0115, D11, "Amended 2026-12-25"). So the list and
//! each constant below keep the form that reader takes: an entry of the list
//! is one line, `"Name" => "path",`, and a constant is one line that holds one
//! string. `the_hook_refuses_the_formal_modules_the_judge_refuses` holds the
//! two readers to one digest and one answer.

use super::discharge;

/// Declares [`SEMANTICS_MODULES`] of the modules it is given, each by its name
/// and its file, a path from the root of the checkout.
macro_rules! semantics_modules {
    ($($module:literal => $path:literal,)+) => {
        /// The modules of the semantics, each by its name and its text, compiled in:
        /// the semantics the models this generator writes extend is the generator's, so
        /// a judge that runs one stages the modules it was written against, wherever
        /// it runs. Appendix D first, then the folds the words of the tables and the
        /// value modules compute with, as the checkers read them
        /// ([`super::iteration::CHECKED`]; the prover reads them as
        /// [`super::document_model::semantics_read_by`] gives them), then the words of
        /// the tables and the value modules in the order each extends the one before
        /// (docs/adr/0156, D17), then Appendix D with a clock, which extends Appendix D,
        /// and last the clock it and every document's timed module read
        /// (docs/adr/0115, D15).
        pub const SEMANTICS_MODULES: [(&str, &str); [$($module),+].len()] =
            [$(($module, checkout_file!($path))),+];
    };
}

semantics_modules! {
    "AppendixD" => "docs/formal/AppendixD.tla",
    "Iteration" => "sce-build/crates/formal/src/formal/iteration/Iteration.tla",
    "DocumentTables" => "docs/formal/DocumentTables.tla",
    "Values" => "docs/formal/Values.tla",
    "Checked" => "docs/formal/Checked.tla",
    "Decimal" => "docs/formal/Decimal.tla",
    "Map" => "docs/formal/Map.tla",
    "Effects" => "docs/formal/Effects.tla",
    "AppendixDTimed" => "docs/formal/AppendixDTimed.tla",
    "Clock" => "docs/formal/Clock.tla",
}

/// What opens the line of a module `sce-codegen model` writes that names the
/// modules of the semantics it was written against: after it, their digest
/// ([`semantics_digest`]).
pub(super) const SEMANTICS_MARK: &str = "\\* sce-semantics-sha256: ";

/// What the head of every module `sce-codegen model` writes says of who
/// wrote it, whichever it is (a document's model, its flat module, its
/// assumptions or its timed module), read with the head's lines joined: each
/// head is wrapped its own way.
pub(super) const WRITTEN_BY_MODEL: &str = "`sce-codegen model";

/// What the same head says of how the module is changed.
pub(super) const NEVER_EDITED: &str = "regenerate it, never edit it";

/// The digest of the modules of the semantics this judge carries
/// ([`SEMANTICS_MODULES`]): the lowercase hex SHA-256 of each one's name and
/// text, in their order, each ended by a zero byte, which no module holds.
static SEMANTICS_DIGEST: std::sync::LazyLock<String> = std::sync::LazyLock::new(|| {
    let mut bytes = Vec::new();
    for (module, text) in SEMANTICS_MODULES {
        bytes.extend_from_slice(module.as_bytes());
        bytes.push(0);
        bytes.extend_from_slice(text.as_bytes());
        bytes.push(0);
    }
    discharge::sha256_hex(&bytes)
});

/// The digest of the modules of the semantics this judge carries, which a
/// module `sce-codegen model` writes names in its head (`semantics_mark`)
/// and the judge holds it to (docs/adr/0211, D6).
pub fn semantics_digest() -> &'static str {
    &SEMANTICS_DIGEST
}

/// The line of its head in which a module `sce-codegen model` writes names
/// the semantics it was written against: a comment, so no tool reads it.
pub(crate) fn semantics_mark() -> String {
    format!("{SEMANTICS_MARK}{}", semantics_digest())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::formal::document_model::{EXTENDED, SEMANTICS};
    use crate::formal::{iteration, tla_lex};

    /// Turns red if the list stops opening with Appendix D, leaves out a module
    /// every document's flat module extends or the folds they compute with, or
    /// gives a module the file of another.
    #[test]
    fn every_module_of_the_list_is_the_one_its_file_holds() {
        let names: Vec<&str> = SEMANTICS_MODULES.iter().map(|(name, _)| *name).collect();
        assert_eq!(names.first(), Some(&SEMANTICS));
        for module in EXTENDED.into_iter().chain([iteration::MODULE]) {
            assert!(names.contains(&module), "{module} is not in {names:?}");
        }
        for (module, text) in SEMANTICS_MODULES {
            assert_eq!(tla_lex::read(text).name.as_deref(), Some(module));
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The names the folds of an identifier are asked with, and what a test holds a
//! spelling the generator gives a name to (docs/adr/0213, D9).
//!
//! One source for the unit tests of each crate of the generator that spells a
//! name, which include this file by path: `crate::name_folds` is the rule, of the
//! crate itself or of the one it stands on.

#![allow(dead_code)]

use std::collections::BTreeMap;

use crate::name_folds::Apart;
use crate::scxml_identifier::is_code_identifier;

/// Every code identifier of up to four characters over a lower-case letter, a
/// capital, an underscore and a digit: each shape a fold tells apart or does
/// not, short enough to ask every pair.
pub fn short_names() -> Vec<String> {
    let mut names = vec![String::new()];
    let mut all = Vec::new();
    for _ in 0..4 {
        names = names
            .iter()
            .flat_map(|name| ['a', 'b', 'B', '_', '1'].map(|c| format!("{name}{c}")))
            .collect();
        all.extend(
            names
                .iter()
                .filter(|name| is_code_identifier(name))
                .cloned(),
        );
    }
    all
}

/// Hold one spelling the generator gives a name of a kind this rule holds
/// to the rule: of the names the rule takes on their own, `spell` gives none
/// an empty spelling or one that begins with a digit, and gives two the same
/// spelling only where the rule refuses the second beside the first. `spell`
/// answers `None` for a name it writes nothing for.
pub fn assert_no_spelling_joins_what_the_folds_keep_apart(
    what: &str,
    spell: impl Fn(&str) -> Option<String>,
) {
    let mut spelled_as: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for name in short_names() {
        if Apart::default().take(&name).is_some() {
            continue;
        }
        let Some(spelled) = spell(&name) else {
            continue;
        };
        assert!(
            !spelled.is_empty() && !spelled.starts_with(|c: char| c.is_ascii_digit()),
            "{what} spells `{name}` as `{spelled}`, which is no name"
        );
        spelled_as.entry(spelled).or_default().push(name);
    }
    assert!(
        spelled_as.len() > 1,
        "{what} spells the names it is asked: {spelled_as:?}"
    );
    for (spelled, names) in &spelled_as {
        for (at, later) in names.iter().enumerate() {
            for earlier in &names[..at] {
                let mut apart = Apart::default();
                assert_eq!(apart.take(earlier), None);
                assert!(
                    apart.take(later).is_some(),
                    "{what} spells `{earlier}` and `{later}` alike (`{spelled}`), and \
                     the rule of docs/adr/0213, D9 takes both"
                );
            }
        }
    }
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
//! The one printed form of each construct the judge writes into a TLA+
//! module for TLAPS (docs/adr/0179, D2): the forms a consumer measured to
//! parse as written and to discharge.
//!
//! - A conjunction or a disjunction of several lines is a list of bullets
//!   (`/\` or `\/`), every bullet in one column and every line of an item to
//!   the right of its bullet ([`bullets`]). TLA+ reads a bullet list by its
//!   columns (Lamport, Specifying Systems, 2002, 15.2.2): a bullet out of line
//!   ends the list it seems to continue, and the text parses, silently, as
//!   another formula.
//! - A choice among cases is a chain of `IF .. THEN .. ELSE` ([`if_chain`]),
//!   never `CASE` arms, which may overlap: an `IF` chain is a function of its
//!   conditions in order and discharges where overlapping arms do not.
//! - `UNCHANGED` is of a flat tuple of variables ([`unchanged`]), never of a
//!   name whose definition is a tuple, so a back end sees each variable.
//!
//! Each form is held to the formula it means by TLC over every value of its
//! parts, and the skeletons the judge prints are parsed by SANY
//! (`sce-build/tests/formal_judge.rs`).

/// The junction of a bullet list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Junction {
    /// `/\`: every item holds.
    And,
    /// `\/`: some item holds.
    Or,
}

impl Junction {
    fn bullet(self) -> &'static str {
        match self {
            Junction::And => "/\\",
            Junction::Or => "\\/",
        }
    }

    /// The formula of no items: the unit of the junction.
    fn empty(self) -> &'static str {
        match self {
            Junction::And => "TRUE",
            Junction::Or => "FALSE",
        }
    }
}

/// `items` as a bullet list of `junction` whose bullets stand at `column`:
/// one item per bullet, an item of several lines with every line after its
/// first indented past the bullet, so it stays inside its item. The first line
/// is not indented, for it follows what the caller printed before it; every
/// other line is. A list of no items is the unit of the junction.
pub fn bullets(junction: Junction, items: &[String], column: usize) -> String {
    if items.is_empty() {
        return junction.empty().to_string();
    }
    let pad = " ".repeat(column);
    let inside = " ".repeat(column + 3);
    let mut out = String::new();
    for (at, item) in items.iter().enumerate() {
        if at > 0 {
            out.push('\n');
            out.push_str(&pad);
        }
        out.push_str(junction.bullet());
        out.push(' ');
        for (row, line) in item.lines().enumerate() {
            if row > 0 {
                out.push('\n');
                out.push_str(&inside);
            }
            out.push_str(line);
        }
    }
    out
}

/// The column a text ends at, when its first line starts at `start` and every
/// other line carries its own indentation.
fn column_after(start: usize, text: &str) -> usize {
    match text.rfind('\n') {
        Some(at) => text[at + 1..].chars().count(),
        None => start + text.chars().count(),
    }
}

/// `text` as one operand that starts at `column`: parenthesized where it is
/// of several lines or starts with a bullet, whose list would otherwise take in
/// what follows it, each line after its first indented to stand under the
/// first, past the parenthesis.
fn operand(text: &str, column: usize) -> String {
    let trimmed = text.trim();
    if !trimmed.contains('\n') && !trimmed.starts_with("/\\") && !trimmed.starts_with("\\/") {
        return trimmed.to_string();
    }
    let inside = " ".repeat(column + 1);
    let mut out = String::from("(");
    for (row, line) in trimmed.lines().enumerate() {
        if row > 0 {
            out.push('\n');
            out.push_str(&inside);
        }
        out.push_str(line);
    }
    out.push(')');
    out
}

/// A choice among `arms` (each a condition and the value where it is the
/// first that holds) and `otherwise`, where none holds, as a chain of
/// `IF .. THEN .. ELSE` whose first line starts at `column` and is not
/// indented here, and whose every `ELSE` stands at `column`.
pub fn if_chain(arms: &[(String, String)], otherwise: &str, column: usize) -> String {
    let pad = " ".repeat(column);
    let mut out = String::new();
    for (at, (condition, value)) in arms.iter().enumerate() {
        if at > 0 {
            out.push('\n');
            out.push_str(&pad);
            out.push_str("ELSE ");
        }
        out.push_str("IF ");
        let here = column_after(column, &out);
        out.push_str(&operand(condition, here));
        out.push_str(" THEN ");
        let here = column_after(column, &out);
        out.push_str(&operand(value, here));
    }
    if !arms.is_empty() {
        out.push('\n');
        out.push_str(&pad);
        out.push_str("ELSE ");
    }
    let here = column_after(column, &out);
    out.push_str(&operand(otherwise, here));
    out
}

/// `UNCHANGED` of `variables`, as a flat tuple of them.
pub fn unchanged(variables: &[String]) -> String {
    format!("UNCHANGED <<{}>>", variables.join(", "))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn items(texts: &[&str]) -> Vec<String> {
        texts.iter().map(|t| t.to_string()).collect()
    }

    /// Turns red if a bullet leaves its column or a line of an item is not
    /// past its bullet.
    #[test]
    fn a_bullet_list_keeps_every_bullet_in_one_column() {
        let printed = bullets(Junction::And, &items(&["a", "\\/ b\n\\/ c", "d"]), 4);
        assert_eq!(printed, "/\\ a\n    /\\ \\/ b\n       \\/ c\n    /\\ d");
        assert_eq!(
            bullets(Junction::Or, &items(&["a", "b"]), 2),
            "\\/ a\n  \\/ b"
        );
        assert_eq!(bullets(Junction::And, &[], 4), "TRUE");
        assert_eq!(bullets(Junction::Or, &[], 4), "FALSE");
    }

    #[test]
    fn a_choice_is_a_chain_of_ifs_and_never_case_arms() {
        let printed = if_chain(
            &[
                ("a".to_string(), "1".to_string()),
                ("b".to_string(), "2".to_string()),
            ],
            "3",
            4,
        );
        assert_eq!(printed, "IF a THEN 1\n    ELSE IF b THEN 2\n    ELSE 3");
        assert!(!printed.contains("CASE"));
        assert_eq!(if_chain(&[], "3", 4), "3");
        let nested = if_chain(&[("/\\ a\n/\\ b".to_string(), "1".to_string())], "2", 0);
        assert_eq!(nested, "IF (/\\ a\n    /\\ b) THEN 1\nELSE 2");
    }

    #[test]
    fn unchanged_is_of_a_flat_tuple_of_variables() {
        assert_eq!(unchanged(&items(&["pc", "lock"])), "UNCHANGED <<pc, lock>>");
        assert_eq!(unchanged(&items(&["x"])), "UNCHANGED <<x>>");
    }
}

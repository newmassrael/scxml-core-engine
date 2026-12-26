// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The tables the rules of the chains of a generated set name what each chain
//! is scanned and judged by in (docs/adr/0225, D7, fifth amendment).
//!
//! The rule of the site of a chain a view scans by its table is a value of the
//! site and of places: the place of its scan in a table of scans, the place of
//! what it admits in a table of admissions, and where the runs of the slot and
//! the kind its view keeps and notes the entry of each rank in start in a
//! table of places. A rule is a constant a read hands its walk, and none of it
//! is an address, the site's number no more than the places (docs/adr/0225, D7,
//! sixteenth amendment), so no image relocates one.
//!
//! Each value is printed once in its table, named by the digest of the
//! expression that makes it ([`ChainTableEntry::name`]), and a codec's rule
//! names its place by that name, a constant of the tables' type: so a codec's
//! text does not move with the place another codec's value takes, and two
//! chains that state one value hold one entry. A set with a module of shared
//! bodies prints one type of them for the chains of all its codecs
//! ([`SET_TABLES`]), which each codec hands its entries up to, so every chain
//! over one entry is walked by one instance of the runtime's walker; a codec
//! generated alone prints its own ([`own_tables_name`]).

use std::collections::BTreeMap;

/// The name of the type of the tables of a set's chains in its module of
/// shared bodies ([`crate::forge::shared_bodies::MODULE`]).
pub(crate) const SET_TABLES: &str = "SetChains";

/// The name of the type of the tables of the chains of the codec `codec`
/// where its module prints its own: `{Codec}Chains`.
pub(crate) fn own_tables_name(codec: &str) -> String {
    format!(
        "{}Chains",
        crate::filters::to_pascal_case(codec.to_string())
    )
}

/// Which table an entry is of.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum ChainTableKind {
    /// A chain's scan (`ChainTables::SCANS`).
    Scan,
    /// What a chain admits (`ChainTables::ADMITS`).
    Admit,
    /// The run of the slot or the kind a view keeps or notes the entry of each
    /// rank in (`ChainTables::PLACES`).
    Places,
}

impl ChainTableKind {
    /// The start of the name of an entry of this table.
    fn prefix(self) -> &'static str {
        match self {
            Self::Scan => "SCAN",
            Self::Admit => "ADMIT",
            Self::Places => "PLACES",
        }
    }
}

/// One entry of the tables of a set's chains: the expression that makes its
/// value, as the impl of the tables prints it, `Self` the tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ChainTableEntry {
    /// The table it is an entry of.
    pub(crate) kind: ChainTableKind,
    /// How many places a run of places holds, and 0 for a scan or an
    /// admission.
    pub(crate) len: usize,
    /// The expression of its value.
    pub(crate) expr: String,
}

impl ChainTableEntry {
    /// A chain's scan, made by `expr`.
    pub(crate) fn scan(expr: String) -> Self {
        Self {
            kind: ChainTableKind::Scan,
            len: 0,
            expr,
        }
    }

    /// What a chain admits, made by `expr`.
    pub(crate) fn admit(expr: String) -> Self {
        Self {
            kind: ChainTableKind::Admit,
            len: 0,
            expr,
        }
    }

    /// A run of `len` places, made by `expr`, an array of that length.
    pub(crate) fn places(len: usize, expr: String) -> Self {
        Self {
            kind: ChainTableKind::Places,
            len,
            expr,
        }
    }

    /// The name of the constant the tables' type holds the entry's place in:
    /// `SCAN_`, `ADMIT_` or `PLACES_` and the digest of its expression, so
    /// equal values are one entry and the name does not move when another
    /// entry joins the table.
    pub(crate) fn name(&self) -> String {
        format!(
            "{}_{}",
            self.kind.prefix(),
            crate::forge::shared_bodies::upper_digest(&self.expr)
        )
    }
}

/// The entries of the tables of one type, each once, in the order of their
/// names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ChainTableSet {
    entries: BTreeMap<String, ChainTableEntry>,
}

impl ChainTableSet {
    /// Hold `entry` once, and answer its name.
    pub(crate) fn add(&mut self, entry: ChainTableEntry) -> String {
        let name = entry.name();
        self.entries.entry(name.clone()).or_insert(entry);
        name
    }

    /// Whether the tables hold no entry.
    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// The entries, in the order of their names.
    pub(crate) fn entries(&self) -> impl Iterator<Item = &ChainTableEntry> {
        self.entries.values()
    }

    /// What the template `chain_tables` prints the tables of the type `ty`
    /// from, the tables of `scope`: each table's entries in the order of
    /// their names, each with its place, a run of places with where it
    /// starts, and how many places the runs hold in all.
    pub(crate) fn context(&self, ty: &str, scope: &str) -> serde_json::Value {
        let mut scans: Vec<serde_json::Value> = Vec::new();
        let mut admits: Vec<serde_json::Value> = Vec::new();
        let mut places: Vec<serde_json::Value> = Vec::new();
        let mut places_len = 0;
        for (name, entry) in &self.entries {
            let at = match entry.kind {
                ChainTableKind::Scan => scans.len(),
                ChainTableKind::Admit => admits.len(),
                ChainTableKind::Places => places_len,
            };
            let item = serde_json::json!({ "name": name, "expr": entry.expr, "at": at });
            match entry.kind {
                ChainTableKind::Scan => scans.push(item),
                ChainTableKind::Admit => admits.push(item),
                ChainTableKind::Places => {
                    places.push(item);
                    places_len += entry.len;
                }
            }
        }
        serde_json::json!({
            "ty": ty,
            "scope": scope,
            "scans": scans,
            "admits": admits,
            "places": places,
            "places_len": places_len,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An entry is named by its table and the digest of its expression, so
    /// two chains that state one value hold one entry, and two values two.
    ///
    /// Turns red where `ChainTableEntry::name` names an entry by anything
    /// but its table and its expression, or `ChainTableSet::add` holds a
    /// value twice.
    #[test]
    fn an_entry_is_named_by_its_table_and_its_value() {
        let scan = ChainTableEntry::scan("A".to_string());
        assert!(scan.name().starts_with("SCAN_"));
        assert_ne!(scan.name(), ChainTableEntry::admit("A".to_string()).name());
        let mut set = ChainTableSet::default();
        let first = set.add(scan.clone());
        assert_eq!(set.add(scan), first);
        assert_ne!(set.add(ChainTableEntry::scan("B".to_string())), first);
        assert_eq!(set.entries().count(), 2);
    }

    /// Each table numbers its entries from 0 in the order of their names, and
    /// a run of places starts where the runs before it end.
    ///
    /// Turns red where `ChainTableSet::context` numbers one table's entries
    /// by another's, or starts a run anywhere but after the runs before it.
    #[test]
    fn each_table_numbers_its_entries_and_runs_follow_one_another() {
        let mut set = ChainTableSet::default();
        let scans = [
            set.add(ChainTableEntry::scan("one".to_string())),
            set.add(ChainTableEntry::scan("two".to_string())),
        ];
        let admit = set.add(ChainTableEntry::admit("one".to_string()));
        let runs = [
            set.add(ChainTableEntry::places(3, "three".to_string())),
            set.add(ChainTableEntry::places(2, "two".to_string())),
        ];
        let context = set.context("Tables", "the chains of a test");
        let at = |table: &str, name: &str| {
            context[table]
                .as_array()
                .and_then(|entries| entries.iter().find(|entry| entry["name"] == name))
                .map(|entry| entry["at"].clone())
        };
        let mut sorted = scans.clone();
        sorted.sort();
        assert_eq!(at("scans", &sorted[0]), Some(0.into()));
        assert_eq!(at("scans", &sorted[1]), Some(1.into()));
        assert_eq!(at("admits", &admit), Some(0.into()));
        let mut ordered = runs.clone();
        ordered.sort();
        let first_len = if ordered[0] == runs[0] { 3 } else { 2 };
        assert_eq!(at("places", &ordered[0]), Some(0.into()));
        assert_eq!(at("places", &ordered[1]), Some(first_len.into()));
        assert_eq!(context["places_len"], 5);
        assert_eq!(context["ty"], "Tables");
    }
}

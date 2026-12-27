// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The rules the chains of a generated set are scanned by, each rule several
//! chains state counted once (docs/adr/0225, D3, amendment of 2026-12-17).
//!
//! A chain whose rule is a bit range of its entry's carrier is scanned by the
//! runtime's one scan over a `ChainScanTable` (docs/adr/0173 decision 4):
//! where the chain ends, its depth, the bits of the carrier that end it, the
//! inputs each entry is handed and the carrier's place among the entry's fields.
//! The site a hook is shown each entry at and the admission each entry is judged
//! by are handed to the scan beside the table, so the table is a value of the
//! chain's rule alone and names no codec: two chains that state one rule are
//! scanned alike, whatever codec their entries are of and whatever each admits.
//!
//! The tables are counted once per set, as the bodies a set reads twice are
//! (docs/adr/0137): a table two chains or more of the set state is one the
//! views of a shape may be read by alike, by one body of the set
//! ([`crate::forge::shared_view_reads`]). Each table is printed once, in the
//! tables of the set's chains, whatever chains state it
//! ([`crate::forge::chain_tables`], docs/adr/0225, D7, fifth amendment). A
//! document generated alone is a set of one, which shares nothing.

use std::collections::BTreeMap;

use crate::forge::body_reads::SetCodec;
use crate::forge::model::BitSize;

/// The scan table of a chain, whole, as its set compares it with another's: what
/// the printed `ChainScanTable` is made of, and nothing of the chain's site or of
/// what it admits (docs/adr/0225, D3).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct SharedScan {
    /// Whether the chain ends on the flag of its entries, and not with its frame.
    flag: bool,
    /// The most entries the chain holds, `None` where the protocol states none.
    depth: Option<u32>,
    /// The lowest bit and the width of the flag that ends the chain.
    follows: (u32, u32),
    /// The place of the carrier the scan reads among the entry codec's fields.
    carrier: u8,
    /// How many inputs an entry is handed.
    inputs: usize,
}

impl SharedScan {
    /// The table of a chain that ends on its entries' flag where `flag`, holds
    /// at most `depth` entries, ends on the bits `follows` of the carrier at
    /// `carrier` and hands each entry `inputs` inputs.
    pub(crate) fn new(
        flag: bool,
        depth: Option<u32>,
        follows: (u32, u32),
        carrier: u8,
        inputs: usize,
    ) -> Self {
        Self {
            flag,
            depth,
            follows,
            carrier,
            inputs,
        }
    }

    /// The table's value as one text, each part named, which its name is the
    /// digest of.
    fn canonical(&self) -> String {
        format!(
            "end={};depth={};follows={}:{};carrier={};inputs={}",
            if self.flag { "flag" } else { "frame" },
            self.depth
                .map(|depth| depth.to_string())
                .unwrap_or_default(),
            self.follows.0,
            self.follows.1,
            self.carrier,
            self.inputs,
        )
    }

    /// The first 64 bits of the SHA-256 of the table's value, in upper-case
    /// hexadecimal ([`crate::forge::shared_bodies::upper_digest`]), by which
    /// the set tells one table from another.
    fn digest(&self) -> String {
        crate::forge::shared_bodies::upper_digest(&self.canonical())
    }
}

/// The scan tables the chains of a set state, each with the number of chains that
/// state it (docs/adr/0225, D3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct SetScans {
    counted: BTreeMap<SharedScan, u32>,
}

impl SetScans {
    /// The scan tables the chains of `set` state, each chain of a codec
    /// generated with its view whose entry codec is one of the set and whose
    /// scan reads its rule as data. A set a codec of which bears the name of the
    /// module of shared bodies ([`crate::forge::shared_bodies::MODULE`]) has no
    /// room for that module beside its codecs, and shares no table.
    pub(crate) fn count(set: &[SetCodec<'_>]) -> Self {
        let mut counted: BTreeMap<SharedScan, u32> = BTreeMap::new();
        if crate::forge::shared_bodies::names_the_module(set) {
            return Self { counted };
        }
        for parent in set.iter().filter(|member| member.views) {
            for field in &parent.codec.fields {
                if !matches!(field.bit_size, BitSize::TlvChain { .. }) {
                    continue;
                }
                let Some(entry) = crate::forge::codec_totality::child_alias(field)
                    .and_then(|alias| parent.imports.get(alias))
                    .and_then(|name| set.iter().find(|member| &member.codec.name == name))
                else {
                    continue;
                };
                if let Some(scan) = crate::forge::chain_scan::chain_shared_scan(
                    field,
                    &entry.codec.fields,
                    entry.codec.flag_inputs.len(),
                ) {
                    *counted.entry(scan).or_default() += 1;
                }
            }
        }
        Self { counted }
    }

    /// Whether the set states `scan` alike for its chains: two chains or more
    /// of it state it, and no other table two chains or more state has its
    /// digest (a digest two values share leaves both apart).
    pub(crate) fn shares(&self, scan: &SharedScan) -> bool {
        let twice = |chains: &u32| *chains >= 2;
        self.counted.get(scan).is_some_and(twice)
            && !self.counted.iter().any(|(other, chains)| {
                other != scan && twice(chains) && other.digest() == scan.digest()
            })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A table of a chain that ends on its entries' flag at bit 7 of the
    /// carrier at `carrier`.
    fn scan(carrier: u8) -> SharedScan {
        SharedScan::new(true, None, (7, 1), carrier, 0)
    }

    /// A table two chains state is shared; one a single chain states is not,
    /// nor is one no chain of the set states.
    #[test]
    fn a_scan_two_chains_state_is_shared_and_one_chain_keeps_its_own() {
        let twice = scan(0);
        let once = scan(1);
        let set = SetScans {
            counted: BTreeMap::from([(twice.clone(), 2), (once.clone(), 1)]),
        };
        assert!(set.shares(&twice));
        assert!(!set.shares(&once));
        assert!(!set.shares(&scan(2)));
    }

    /// A table is told from another by the digest of its value: equal values
    /// are one digest, and a value that differs in any part is another.
    #[test]
    fn a_scan_is_told_by_the_digest_of_its_value() {
        let one = scan(0);
        assert_eq!(one.digest(), scan(0).digest());
        assert_eq!(one.digest().len(), 16);
        for other in [
            SharedScan::new(false, None, (7, 1), 0, 0),
            SharedScan::new(true, Some(4), (7, 1), 0, 0),
            SharedScan::new(true, None, (6, 1), 0, 0),
            SharedScan::new(true, None, (7, 1), 1, 0),
            SharedScan::new(true, None, (7, 1), 0, 1),
        ] {
            assert_ne!(one.digest(), other.digest(), "{other:?}");
        }
    }
}

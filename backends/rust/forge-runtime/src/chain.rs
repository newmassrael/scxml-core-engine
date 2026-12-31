// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! The one read of a `<sce:tlv-chain>` into its list, and the one scan of a
//! chain a view keeps as its bytes (docs/adr/0136).
//!
//! A chain is read by a loop: read an entry, read off it where the chain ends
//! and what the next entry is handed, note the kinds of entry the gates ask
//! for, hold the entry where the list has room, and judge how the chain ended.
//! Written into each codec that holds a chain, that loop was a copy for every
//! such codec, printed in full. Here it is one function, out of line, and what
//! differs from chain to chain is the rule of the chain: how an entry is read
//! with the inputs the chain hands it, where the chain ends, what it carries
//! from one entry to the next, and which kinds of entry the gates on it ask
//! for. The rule is a type, a marker the generated codec declares for each
//! chain ([`ChainRule`], [`ChainScanRule`]), and each part of it a function or
//! a constant of that type: the routine is instantiated at the rule and calls
//! each part by name. No part is a function pointer, so a bare-metal image keeps
//! a call graph every call of which has its callee, and its stack bound is one
//! a tool can prove.
//!
//! A view's scan of a chain is one routine per entry walk, hook and admission
//! ([`walk_chain_with`], docs/adr/0173 decision 4), which every generated read
//! reaches through the hook it reads with, as the one provided method of its
//! trait ([`ChainHook::walk`], docs/adr/0225, D7), so a hook may name a walker
//! of its own. Its rule is data, a [`ChainScanTable`] the generated codec holds
//! in a `static`, whose ranges are bits of a number the entry answers
//! ([`EntryCarriers`]), so chains that state one rule share one table
//! (docs/adr/0225). What each site states apart is one `static` of the site
//! beside it ([`ChainSiteRule`]): the site its entries are shown at, what the
//! chain admits of them, which is no part of the rule, and the place of each
//! rank among the slots and the kinds the site's view keeps and notes. Every
//! chain of one entry read with one hook is scanned by one instance of the
//! walker, whatever its site, end, depth and flag, and whatever bodies of its
//! known identities a codec reads: every chain over one entry that states an
//! admission admits at the one type that reads the bodies of a set over that
//! entry, each chain's bodies the numbers that type's table holds by rank from
//! the place its admission holds, none where it reads none ([`AdmitsReading`],
//! [`ChainBodies`]); and what the rule decides, and the read of a body, are
//! made out of that loop, one copy for every instance (`RuleScan`,
//! [`judge_entry_body`], [`read_entry_body`]). Whether a
//! chain states which entries it admits is the type of the admission its site
//! rule holds ([`Admits`]), so a program none of whose chains states it links
//! no judgement of it. What the walker hands each entry it counts beside the
//! count is the keep its site hands it ([`Kept`]): the inputs the first entry
//! is read with, the slots it keeps entries in by rank, where the first entry
//! of each kind stands, the chain's first entry and where it ends, and, where
//! a site judges by what no rank says, a law's judgement or the kinds a gate
//! tests entry by entry, one [`Judge`] as a trait object (docs/adr/0195), whose
//! callees are the law's [`crate::law::Judging`] and the runtime's
//! `NoteKinds`, none of which reads the frame, so a tool that bounds the stack
//! resolves it by the impls of [`Judge`] a generated tree holds. It hands the
//! read of a body the places the view keeps bodies as their views in, data
//! too, of one type for every chain of a set ([`ChainBodies::Keeps`],
//! [`KeptBodies`]), so a view that keeps a body asks for no walker of its own.
//! A chain whose rule is no such data is scanned by [`walk_chain`],
//! instantiated at its rule as a type, and handed the same keep.
//!
//! Both read through the frame's reader (docs/adr/0128): every read is total
//! and the first refusal sticks, so the loop tests the failure at its head and
//! nowhere else, and records every refusal of the chain in the reader.

use crate::codec::{push_keeping, CodecError, EntryKinds};
use crate::law::Judge;
use crate::reader::SceReader;
use core::convert::Infallible;
use core::marker::PhantomData;

use crate::records::{
    show_entry, AdmissionSet, BodyHook, ChainHook, ChainSite, EntryRefused, Refusal, RefusedEntry,
    ReservedRule, SetBody,
};
use crate::storage::HeldList;
use crate::table::{ChainTable, Maybe, Span};
use crate::view::{ListWalk, ListWalkWith};

/// How a chain ends (`sce:terminate-on`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainEnd {
    /// With its frame, or at its depth: an entry is read while bytes remain.
    Frame,
    /// After the first entry whose flag, which the rule reads off the entry
    /// ([`ChainRule::follows`], [`ChainScanRule::follows`]), is clear. Such a
    /// chain is one entry or more (docs/adr/0065 §6 R7), so its first entry is
    /// read whatever follows.
    Flag,
}

impl ChainEnd {
    /// Whether the chain ends with its frame, so that no entry is read once no
    /// byte remains.
    pub(crate) const fn with_frame(self) -> bool {
        matches!(self, ChainEnd::Frame)
    }
}

/// Where one chain ends, whatever form of its entry it is read as: what the
/// eager read of the chain ([`ChainRule`]) and a view's scan of it
/// ([`ChainScanRule`]) share. A generated codec implements it on the marker
/// type it declares for the chain.
pub trait ChainEnds {
    /// How the chain ends.
    const END: ChainEnd;
    /// The most entries the chain holds, `None` where the protocol states no
    /// depth (docs/adr/0077 §7).
    const DEPTH: Option<u32>;
}

/// How one chain of an eager decode is read ([`read_chain_into`]): the rule of
/// the chain whose entries are `E`, each read with `K` inputs, from a frame of
/// the lifetime `'f`. A generated codec implements it on the marker type it
/// declares for the chain, beside [`ChainEnds`].
pub trait ChainRule<'f, E, const K: usize>: ChainEnds {
    /// The kinds of entry the gates on the chain ask for (docs/adr/0065 §6 R6):
    /// [`NoKinds`](crate::codec::NoKinds) for a chain no gate reads.
    type Kinds: EntryKinds<E>;

    /// Read one entry from `reader`, handed the inputs `args` in the order the
    /// entry declares them: what the parent hands every entry, and what the
    /// chain carried from the entry before.
    fn read(reader: &mut SceReader<'f>, args: &[u8; K]) -> E;

    /// Whether `entry` declares an entry after it: the flag a chain that ends
    /// on a flag ([`ChainEnd::Flag`]) ends where it is clear. A chain that ends
    /// with its frame asks it of no entry, and keeps this answer.
    fn follows(_entry: &E) -> bool {
        false
    }

    /// Rewrite the values the chain carries from `entry`, the entry just read
    /// (`<sce:entry-flag-bind>`), in `args`. A chain that carries nothing
    /// keeps this, which rewrites none.
    fn carry(_entry: &E, _args: &mut [u8; K]) {}
}

/// How a view's scan reads one chain beside its walk ([`walk_chain`]): where
/// the chain ends, read off the entry as the walk reads it, `E`, and the site
/// its entries are shown to a hook as. The walk reads each entry and carries
/// what the chain carries ([`ListWalk`]); a generated
/// codec implements this on the marker type of the chain, beside
/// [`ChainEnds`].
pub trait ChainScanRule<E>: ChainEnds {
    /// The chain each entry is shown to the hook as (docs/adr/0130): a
    /// constant of the rule, so in each instance of [`walk_chain`] the site a
    /// hook is shown is a constant, and a hook's comparison of it with another
    /// site's constant folds (docs/adr/0171).
    const SITE: ChainSite;

    /// Whether `entry` declares an entry after it, as [`ChainRule::follows`]
    /// says of the eager form of the entry.
    fn follows(_entry: &E) -> bool {
        false
    }
}

/// Whether one more entry may be read under `left`, the entries the chain's
/// depth still allows (`None` where it has none), and that entry counted.
pub(crate) fn take_one(left: &mut Option<u32>) -> bool {
    match left {
        Some(0) => false,
        Some(n) => {
            *n -= 1;
            true
        }
        None => true,
    }
}

/// Judge how a chain ended, once its loop is left: the guards
/// `tlv_chain_guard` prints for every other backend.
///
/// A chain that ends with its frame owns the rest of it, so a byte left after
/// the loop stopped at the depth is an entry past it. A chain closed by an
/// entry flag is followed by other fields, so bytes left prove nothing; what
/// proves it unfinished is `more`, the last entry read declaring a successor
/// the loop did not take: with no byte left the frame ended inside the chain,
/// and with bytes left the chain ran past its depth. A chain with no depth has
/// no entry past it.
pub(crate) fn close_chain(
    reader: &mut SceReader<'_>,
    end: ChainEnd,
    depth: Option<u32>,
    more: bool,
) {
    match end {
        ChainEnd::Frame => {
            if depth.is_some() && reader.remaining() > 0 {
                reader.fail(CodecError::TooManyElements);
            }
        }
        ChainEnd::Flag => {
            if more && reader.remaining() == 0 {
                reader.fail(CodecError::NeedMoreBytes);
            }
            if more && depth.is_some() {
                reader.fail(CodecError::TooManyElements);
            }
        }
    }
}

/// Read the chain whose rule is `C` from `reader` into `list`, which the
/// list's `refill` hands over cleared, its first entry read with `args`: the
/// loop of every `<sce:tlv-chain>` of an eager decode, one function instantiated
/// at each chain's rule (docs/adr/0136).
///
/// Each entry is read until the chain ends, the loop being left where the
/// frame has failed, so a refusal makes no loop of reads that read nothing
/// (docs/adr/0128). An entry is held where the list has room and read on and
/// not held where it has none (docs/adr/0077 §7, [`push_keeping`]), and
/// `found[i]` is set where an entry read, held or not, is of the kind `i` of
/// the rule's [`ChainRule::Kinds`]: the kinds a gate after the chain reads.
/// Every refusal of the frame is recorded in `reader`; the answer is
/// `CapacityExceeded` where an entry was read and not held, which the list's
/// fill answers once the chain is read whole, and `Ok` otherwise.
#[inline(never)]
pub fn read_chain_into<'f, C, L, const K: usize>(
    reader: &mut SceReader<'f>,
    list: &mut L,
    mut args: [u8; K],
    found: &mut [bool],
) -> Result<(), CodecError>
where
    L: HeldList,
    C: ChainRule<'f, L::Entry, K>,
{
    let mut full = false;
    let mut chain = RuleScan::ending(C::END, C::DEPTH);
    let mut another = chain.next(reader);
    while another {
        let entry = C::read(reader, &args);
        let more = !C::END.with_frame() && C::follows(&entry);
        C::carry(&entry, &mut args);
        let kinds = <C::Kinds as EntryKinds<L::Entry>>::COUNT;
        for (kind, seen) in found.iter_mut().enumerate().take(kinds) {
            *seen |= <C::Kinds as EntryKinds<L::Entry>>::is(&entry, kind);
        }
        push_keeping::<L, C::Kinds>(list, entry, &mut full);
        another = chain.declared(reader, more);
    }
    chain.close(reader);
    if full {
        Err(CodecError::CapacityExceeded)
    } else {
        Ok(())
    }
}

/// What an entry of a chain answers to a scan that reads its rule as data
/// ([`walk_chain_with`], docs/adr/0173 decision 4): the number each of its
/// carriers holds, the number the rule's ranges ([`crate::table::Span`]) are
/// bits of. A generated view implements it for its own type, each carrier told
/// by its place among the codec's fields, so every chain of that entry reads
/// its carrier through the one implementation whatever the chain.
pub trait EntryCarriers {
    /// The number the carrier the entry's codec declares as its field at the
    /// place `field` (in wire order, from 0) holds; 0 where that field is no
    /// carrier, which no rule names.
    fn carrier(&self, field: u8) -> u64;
}

/// The rule of a view's scan of one chain, as data (docs/adr/0173 decision 4):
/// the chain's [`ChainTable`] (docs/adr/0180, D4), which says how it ends, its
/// depth and the range of the entry's carrier that says another entry follows;
/// and the place, among the entry codec's fields, of the carrier that range is
/// bits of ([`EntryCarriers`]). A generated codec names one in a `static`, made
/// by [`ChainScanTable::new`].
///
/// The site the chain's entries are shown to a hook at (docs/adr/0171) is no
/// part of the rule, nor is what the chain admits of the entries it reads
/// (docs/adr/0173 decision 5): the rule of the site holds both beside it
/// ([`ChainSiteRule`]) and a table row holds both beside it, so the chains of
/// a set that state one rule, whichever codec and field each is and whatever
/// each admits, are scanned by one table, printed once (docs/adr/0225, D3,
/// amendment of 2026-12-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainScanTable {
    /// How the chain ends, its depth and its flag.
    chain: ChainTable,
    /// The place of the entry's identifier carrier among its codec's fields.
    carrier: u8,
}

impl ChainScanTable {
    /// The scan of a chain by the rule `chain`, whose ranges are bits of the
    /// entry's carrier at the place `carrier` among its codec's fields.
    ///
    /// The scan hands each entry what its walk's `advance` carries, as every
    /// later walk of the list does, so `chain` states no carry: a rule that
    /// states one would say the carry a second time, and is refused where the
    /// `static` that holds it is made, so it does not compile.
    pub const fn new(chain: ChainTable, carrier: u8) -> Self {
        assert!(
            chain.carries_nothing(),
            "a view's scan carries what its walk advances, and its rule states no carry"
        );
        Self { chain, carrier }
    }

    /// How the chain ends, its depth and its flag.
    pub(crate) const fn chain(&self) -> &ChainTable {
        &self.chain
    }

    /// The place of the entry's identifier carrier among its codec's fields:
    /// the row of the entry's table that holds it, where a table reads the
    /// chain (docs/adr/0180, D4).
    pub(crate) const fn carrier(&self) -> u8 {
        self.carrier
    }
}

/// What a chain does with a second entry of an identity it knows
/// (`<sce:known repeat="...">`, docs/adr/0173 decision 5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Repeat {
    /// Every occurrence is shown in chain order, so a hook that keeps by
    /// identity holds the last.
    Last,
    /// A second occurrence refuses the frame.
    Refuse,
}

/// The most identities a chain's admission knows: the width of the set the
/// scan notes which of them it has read in.
pub const KNOWN_IDENTITIES: usize = 64;

/// The place of a rank whose identity a view's table places nowhere
/// ([`ChainAdmit::by_rank`]): past every slot and kind a view has, since a
/// chain knows at most [`KNOWN_IDENTITIES`] identities. It is also the number
/// of no codec, which the table of the bodies of a set holds for a rank whose
/// body no codec reads ([`ChainBodies::NUMBERS`]): past every codec the
/// bodies of a set number.
pub const NO_PLACE: u8 = u8::MAX;

/// The identities an admission holds a bit each where every identity its chain
/// reads lies below this (docs/adr/0229, amendment of 2026-12-15): the bits of
/// two words.
const DENSE_IDENTITIES: u64 = 128;

/// The place of the mandatory mark of an admission whose entries bear none:
/// past every bit an identity has.
const NO_MARK: u8 = u8::MAX;

/// The bits of a carrier the range of `width` bits from its bit `shift` is,
/// where they lie; none where `width` is zero or the range lies past the
/// carrier's 64 bits.
const fn range_in_place(shift: u8, width: u8) -> u64 {
    if width == 0 {
        0
    } else {
        Span::range(shift, width).in_place()
    }
}

/// A field of a view its table reads that keeps the last entry of one known
/// identity of a chain (docs/adr/0180, D6): the offset of the field, a `Maybe`
/// of the entry's view, its flag first, and the offset of that `Maybe`'s value
/// from its flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptEntry {
    /// The offset of the field within the view.
    pub at: usize,
    /// The offset of the entry within the field (`Maybe::VALUE_OFFSET`).
    pub value_at: usize,
}

/// The fields a view its table reads keeps the entries of a chain's known
/// identities in, which the chain's row names beside its admission
/// (docs/adr/0180, D6; docs/adr/0229, D8): each field, and the place among
/// them of the one each rank's entries are kept in, the table a printed view's
/// scan keeps by ([`Kept`]), made alike ([`ChainAdmit::kept_by_rank`]). An
/// entry's identity is read once, by the admission that judges it, and the
/// walker keeps the entry by the rank it answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeptPlaces {
    /// The place in [`Self::places`] of each rank, [`NO_PLACE`] where the view
    /// keeps no entry of its identity.
    pub slot_of: &'static [u8],
    /// The fields, each of one identity.
    pub places: &'static [KeptEntry],
}

impl KeptPlaces {
    /// The field the entries of the identity of the rank `rank` are kept in,
    /// where the view keeps them.
    #[inline]
    pub(crate) fn of(&self, rank: u32) -> Option<&'static KeptEntry> {
        let slot = *self.slot_of.get(usize::try_from(rank).ok()?)?;
        self.places.get(usize::from(slot))
    }
}

/// What a chain admits of the entries it reads, as its document states it
/// (docs/adr/0173 decision 5): the identities it knows, each with what a
/// second entry of it does; the bits of the entry's identifier carrier that
/// are its identity, whole, the flag that marks it mandatory among them
/// (docs/adr/0199, amendment of 2026-12-10); and the value of the carrier it
/// reserves (docs/adr/0199, D2). The bodies of its known identities are read
/// by the code that knows their types, after this judgement
/// ([`ChainBodies`]), each by the codec of the number the table of those
/// bodies holds for its rank ([`ChainBodies::NUMBERS`]), from the place the
/// admission holds ([`Self::reading`]), so chains that state the same
/// admission and read their bodies by the same numbers share one constant
/// (docs/adr/0225, D1 and D7, amendments of 2026-12-20).
///
/// Its constant is numbers, so an image holds it as read-only data that no
/// relocation writes and no start-up copies (docs/adr/0229, amendment of
/// 2026-12-15), the place of a chain's numbers among them, which is no
/// pointer: where every identity the chain reads lies below 128, the
/// admission holds the identities it knows a bit each and whether each
/// refuses its repeat a bit each by its rank among them. A chain whose
/// identities lie past that holds them listed. Made by [`ChainAdmit::new`],
/// which chooses the form from the identities it is handed and checks them,
/// and [`ChainAdmit::ruled`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainAdmit {
    /// The identities the chain's document states, and what a second entry of
    /// each does.
    known: Known,
    /// Those of them this build does not know, a bit each by their rank: the
    /// ones the document states under a build feature it leaves out
    /// (docs/adr/0199, D3).
    unbuilt: u64,
    /// The reserved value, where it lies in the carrier; zero where the chain
    /// reserves none.
    reserved_bits: u64,
    /// The lowest bit of the carrier an entry's identity is read from.
    id_shift: u8,
    /// The bit of an entry's identity, read down, that marks it mandatory:
    /// one of its bits, so that an entry that bears another mark than a known
    /// identity is one the chain does not know; [`NO_MARK`] where no bit does.
    mark: u8,
    /// The lowest bit of the range of the carrier the reserved value is held
    /// in.
    reserved_shift: u8,
    /// The width of that range, zero where the chain reserves no value.
    reserved_width: u8,
    /// The rules of a set by which an entry of the reserved value refuses the
    /// frame, the bit of each ([`ReservedRule`]): none where the chain reserves
    /// no value, the set that refuses it where it does, and the set that leaves
    /// it to the document besides where the document refuses it
    /// ([`ChainRules::refusing_reserved`]). It lies in the constant's padding.
    reserved_by: u8,
    /// Where the numbers of the codecs the body of each rank is read by start
    /// in the table of the bodies of the chain's set
    /// ([`ChainBodies::NUMBERS`]), one for each rank, [`NO_BODIES`] where
    /// the chain reads no body: a number, held beside the four bytes above, so
    /// it neither grows the constant nor points anywhere.
    bodies_at: u16,
    /// Where an entry's body starts within the bytes it occupies, past its
    /// identifier carrier: a fact of the chain's entry codec, held here since
    /// the codecs a set's bodies number are read over entries of every codec
    /// of the set (docs/adr/0225, D7, fifth amendment). It too lies in the
    /// constant's padding.
    body_at: u8,
}

/// The place of the numbers of an admission that reads no body
/// ([`ChainAdmit::reading`]): past every place a table of bodies' numbers
/// holds.
pub const NO_BODIES: u16 = u16::MAX;

/// The identities a chain's admission knows ([`ChainAdmit`]), in the form its
/// constant holds them (docs/adr/0229, amendment of 2026-12-15).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Known {
    /// Every identity the chain reads lies below [`DENSE_IDENTITIES`]: the bits of the
    /// carrier an identity is, read down, all within the low seven; the
    /// identities the chain knows, a bit each; and those whose second entry
    /// refuses the frame, a bit each by their rank among the known ones.
    Dense {
        mask: u8,
        /// How many of the known identities lie below 64: the rank of the
        /// first in the second word, so a rank is one count of bits.
        below: u8,
        known: [u64; 2],
        refused: u64,
    },
    /// Otherwise: the bits of the carrier an identity is, read down, and the
    /// identities the chain knows, ascending, each with its repeat rule.
    Listed {
        mask: u64,
        known: &'static [(u64, Repeat)],
    },
}

/// How the known bodies of the chains of a generated set are read
/// (docs/adr/0199, D4; docs/adr/0225, D7, amendments of 2026-12-20 and fifth
/// amendment): one type for the set, which the admission of the site of each
/// of its chains that states one names ([`AdmitsReading`]), printed in the
/// set's module of shared bodies, and a codec's own for a document generated
/// alone. It numbers the codecs the set's chains read a body by once for the
/// set, and holds the table of the number each admission reads the body of
/// each rank by, the run of each admission laid in it end to end, each
/// distinct run once, and each admission holding where its own starts
/// ([`ChainAdmit::reading`]): a number and no pointer, which an image would
/// relocate. `()` reads no body, the bodies of the chains of a set none of
/// which reads one.
///
/// It judges a body without its hook ([`Self::judge`]): the body's read by
/// the walk of its codec alone ([`read_known_body`], one function for each
/// body codec, generic over nothing else), and the bytes it leaves unread, a
/// `match` on the number, one arm for each codec, each a call by name, so
/// every call has its callee. A hook that looks at a body is shown it by
/// [`ChainBodiesShown`], which no walk instantiates for a hook none of whose
/// body hooks shows anything ([`BodyHook::SHOWS`]): with every body hook
/// empty, a body costs its validation alone.
///
/// The walker asks it only of an entry its admission shows and judges by a
/// set (an observer's read judges none, so it reads no body), after the
/// admission's judgement, so a body is read once in a walk and never before
/// the entry's repeat is judged (docs/adr/0199, D5); and only of a chain whose
/// admission reads a body ([`ChainAdmit::reads_bodies`]), out of line
/// ([`body_step`]).
pub trait ChainBodies {
    /// Whether this type reads any body: `false` for `()` alone, so a walk at
    /// it holds no test and no call of a body's read.
    const READS: bool = true;

    /// The name of the document of each codec this type reads a body by, by
    /// its number: what a set's body names its codec from where its set is
    /// printed ([`crate::records::SetBody::of`]), and what a set of another
    /// generation is told by, whose numbers are none of these
    /// ([`codecs_numbered_from`]).
    const CODECS: &'static [&'static str];

    /// The number of the codec the body of each rank of each admission of the
    /// set is read by, [`NO_PLACE`] where no codec reads it, each admission's
    /// run from where it holds ([`ChainAdmit::reading`]).
    const NUMBERS: &'static [u8];

    /// Whether a set a read is judged by may name the codec a body this type
    /// reads is read by ([`AdmissionSet::bodies`]): `false` where no
    /// admission set of the documents whose chains read by this type names
    /// one, so the read of a body asks no set ([`ChainAdmit::known_body`],
    /// docs/adr/0225, D7, seventh amendment). A set built by hand that names
    /// a body of a chain read by such a type is read as one that names none.
    const CHOSEN_BY_SETS: bool = true;

    /// What a view keeps the bodies of a chain read by this type as their
    /// views in (`<sce:known keep body>`, docs/adr/0180, D6, amendments of
    /// 2026-12-22 and 2026-12-25), for a keep of the lifetime `'n` and a frame
    /// of `'f`: `()` where no view of the set keeps one, and else
    /// [`KeptBodies`] of a sum of the set's own, one arm for each codec whose
    /// view a view of the set keeps a body as, which borrows the place that
    /// view is kept in.
    ///
    /// One type for the set and not one for each view that keeps a body, so
    /// the keep of every chain walked at this type is of one type
    /// ([`Kept`], [`KeepsOf`]) and what a view keeps asks for no instance of
    /// the walker: which bodies it keeps, and where, is data its site hands the
    /// walk, as the slots of its entries are.
    type Keeps<'n, 'f: 'n>: KeepsBodies;

    /// Read the body `reader` holds, as a frame of its own, by the codec
    /// numbered `number`, its view read into `place` where that is the place
    /// of a view of that codec, and dropped elsewhere: `true` where a codec has
    /// the number, which leaves its refusal in `reader`, and `false` where none
    /// does, which reads nothing. `place` is the one the chain's view keeps the
    /// entry's body in ([`KeepsBodies::place`]), `None` where it keeps none.
    /// What the read of the body is judged by is its caller's
    /// ([`judge_entry_body`]), one copy for every codec, and so is the finding
    /// of the place, so the arm of a codec no view keeps a body by is the read
    /// of its view and nothing else ([`judge_known_body`]), as the read of a
    /// known body was before the sets chose a codec (docs/adr/0225, D7, seventh
    /// amendment), and the arm of one a view keeps a body by is that read into
    /// a place ([`judge_body_in_place`], [`judge_kept_body`], docs/adr/0225,
    /// D7, eleventh amendment).
    ///
    /// That the frame outlives the keep is stated, and not left to the type of
    /// `place`: a place that borrows nothing of the frame, as the one of `()`
    /// is, implies it of neither.
    fn judge<'n, 'f: 'n>(
        number: u8,
        reader: &mut SceReader<'f>,
        place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
    ) -> bool;
}

impl ChainBodies for () {
    const READS: bool = false;
    const CODECS: &'static [&'static str] = &[];
    const NUMBERS: &'static [u8] = &[];
    const CHOSEN_BY_SETS: bool = false;

    type Keeps<'n, 'f: 'n> = ();

    #[inline(always)]
    fn judge<'n, 'f: 'n>(
        _number: u8,
        _reader: &mut SceReader<'f>,
        _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
    ) -> bool {
        false
    }
}

/// What the views of a set keep the bodies of its chains as their views in
/// ([`ChainBodies::Keeps`]): `()`, in which none of them keeps one, or
/// [`KeptBodies`]. Its default keeps nothing, the keep of a view that keeps
/// no body of its chain and of a read that hands none ([`body_step`]).
pub trait KeepsBodies: Default {
    /// A place the body of one identity is kept in as its view: the sum a
    /// set's bodies state, and [`Infallible`], of which there is none, where
    /// no view of the set keeps a body.
    type Place: KeptPlace;

    /// The place the view keeps the body of the entry of the identity `id`,
    /// whole, in; `None` where it keeps none. Asked once for each body, before
    /// its codec is chosen, so one copy of the search serves every codec
    /// (docs/adr/0225, D7, eleventh amendment).
    fn place(&mut self, id: u64) -> Option<&mut Self::Place>;
}

impl KeepsBodies for () {
    type Place = Infallible;

    #[inline(always)]
    fn place(&mut self, _id: u64) -> Option<&mut Infallible> {
        None
    }
}

/// The place a view keeps one body in, of whatever codec its view is
/// ([`KeepsBodies::Place`]): what the body step does to it that names no
/// codec. Generated beside the sum of a set's places.
pub trait KeptPlace {
    /// Hold no view, whatever the place held.
    fn leave_none(&mut self);
}

impl KeptPlace for Infallible {
    fn leave_none(&mut self) {
        match *self {}
    }
}

/// The places a view keeps the bodies of one chain as their views in
/// (docs/adr/0180, D6, amendment of 2026-12-25): each an identity, whole, and
/// the place the view of its entry's body is kept in, a borrow of the view's
/// field or of the local its value is built of, as an arm of `P`, the sum of
/// the borrows a set's views keep bodies in, one arm for each codec whose view
/// one of them keeps ([`ChainBodies::Keeps`]).
///
/// It is data the site hands the walk beside the slots of its entries
/// ([`Kept::keeping_bodies`]), of one type for the set. The walk reads none
/// of it: the one body step of the set, out of line, looks for the entry's
/// identity among the places before the codec of its body is chosen, so the
/// walk of a chain that keeps no body holds no test of it and the body step
/// the one that finds no place.
pub struct KeptBodies<'n, P> {
    /// The places, or none: the keep of a view that keeps no body of its
    /// chain, which is most of them. None is one null word, stored with the
    /// zeros of the keep around it, where an empty slice is an address and a
    /// length that every such site writes (docs/adr/0225, D7, twelfth
    /// amendment). The test of it is the body step's, once for each body.
    places: Option<&'n mut [(u64, P)]>,
}

impl<'n, P> KeptBodies<'n, P> {
    /// The keep of the bodies of the identities of `places`, each in its
    /// place, which the caller makes none before the walk.
    #[inline]
    pub fn new(places: &'n mut [(u64, P)]) -> Self {
        Self {
            places: Some(places),
        }
    }
}

impl<P> Default for KeptBodies<'_, P> {
    #[inline]
    fn default() -> Self {
        Self { places: None }
    }
}

impl<P: KeptPlace> KeepsBodies for KeptBodies<'_, P> {
    type Place = P;

    /// The place of `id` among those the view named. An arm of a codec's read
    /// reads into it where it is the arm of that codec, and into none where it
    /// is another's, which a set that names a codec for the identity may read
    /// the body by.
    fn place(&mut self, id: u64) -> Option<&mut P> {
        self.places
            .as_deref_mut()?
            .iter_mut()
            .find_map(|(kept, place)| (*kept == id).then_some(place))
    }
}

/// The number of the codec whose document is named `codec` among `codecs`,
/// the names of the codecs a type of bodies reads by ([`ChainBodies::CODECS`]),
/// [`NO_PLACE`] where they name none: what the codec of a set's body is
/// numbered by ([`crate::records::SetBody::of`]), evaluated where the set's
/// `static` is, so the read of a body compares no name (docs/adr/0225, D7,
/// sixth amendment).
/// A set's codec the type numbers none of reads as the chain's own number for
/// the rank, as a set that names none.
///
/// ```
/// use sce_forge_runtime::codec::{codec_number, NO_PLACE};
///
/// const CODECS: &[&str] = &["codec_byte", "codec_word"];
/// assert_eq!(codec_number(CODECS, "codec_word"), 1);
/// assert_eq!(codec_number(CODECS, "codec_wor"), NO_PLACE);
/// ```
pub const fn codec_number(codecs: &[&str], codec: &str) -> u8 {
    let mut number = 0;
    while number < codecs.len() && number < NO_PLACE as usize {
        if same_name(codecs[number].as_bytes(), codec.as_bytes()) {
            return number as u8;
        }
        number += 1;
    }
    NO_PLACE
}

/// The number the codecs of `codecs`, the names of those a type of bodies
/// reads by ([`ChainBodies::CODECS`]) in the order of their places, are
/// numbered from among the codecs of every set of documents: the digest of the
/// list, the 64-bit FNV-1a of the names, each ended by a `\0`, its two halves
/// folded into one. A set's body holds this number and the place of its codec
/// in one ([`crate::records::SetBody::of`]), and the read of a body finds the
/// place again only from the same list
/// ([`crate::records::SetBody::number_among`], docs/adr/0225, D7, seventeenth
/// amendment). Evaluated in constants alone, so no name is read at run time.
///
/// ```
/// use sce_forge_runtime::codec::codecs_numbered_from;
///
/// const TWO: u32 = codecs_numbered_from(&["codec_byte", "codec_word"]);
/// assert_ne!(TWO, codecs_numbered_from(&["codec_word", "codec_byte"]));
/// assert_ne!(TWO, codecs_numbered_from(&["codec_bytecodec_word"]));
/// assert_ne!(TWO, codecs_numbered_from(&["codec_byte"]));
/// ```
pub const fn codecs_numbered_from(codecs: &[&str]) -> u32 {
    const PRIME: u64 = 0x0000_0100_0000_01b3;
    let mut digest: u64 = 0xcbf2_9ce4_8422_2325;
    let mut number = 0;
    while number < codecs.len() {
        let name = codecs[number].as_bytes();
        let mut at = 0;
        while at < name.len() {
            digest = (digest ^ name[at] as u64).wrapping_mul(PRIME);
            at += 1;
        }
        // The `\0` that ends the name, which leaves the digest as it is
        // before it is multiplied.
        digest = digest.wrapping_mul(PRIME);
        number += 1;
    }
    (digest >> 32) as u32 ^ digest as u32
}

/// Whether two names are one, byte by byte: the comparison [`codec_number`]
/// makes where a constant is evaluated.
const fn same_name(one: &[u8], other: &[u8]) -> bool {
    if one.len() != other.len() {
        return false;
    }
    let mut at = 0;
    while at < one.len() {
        if one[at] != other[at] {
            return false;
        }
        at += 1;
    }
    true
}

/// How the bodies of a set ([`ChainBodies`]) are read for a hook of the type
/// `H` that looks at one of them (docs/adr/0225, D7, fifth amendment): each
/// body read by the walk of its codec alone ([`read_known_body`]) and its
/// view shown to the hook where the hook's [`BodyHook`] of that view shows
/// anything ([`show_body`]), one `match` on the number for the set and the
/// hook. A walk asks it only where [`Self::SHOWN`] holds, so a hook all of
/// whose body hooks are empty instantiates none of it: its walk judges each
/// body by [`ChainBodies::judge`], one function for the set.
pub trait ChainBodiesShown<'f, H: ?Sized>: ChainBodies {
    /// Whether `H` looks at a body of any view this type reads a body as: the
    /// [`BodyHook::SHOWS`] of each, any of them.
    const SHOWN: bool;

    /// Read the body `body` of the entry of the identity `entry_of.1`, whole,
    /// of the chain at `entry_of.0` by the codec numbered `number`, the
    /// bytes it leaves unread refused where `refuse_unread` holds, show its
    /// view to `hook`, and keep it in `place`, the one the chain's view keeps
    /// the entry's body in ([`KeepsBodies::place`]), where that is the place of
    /// a view of that codec: `Err` where the body is refused, which keeps
    /// nothing; `Ok` where it is read whole or no codec has the number. What
    /// the hook refuses is recorded in `reader`, the frame's.
    fn read<'n>(
        reader: &mut SceReader<'f>,
        hook: &mut H,
        entry_of: (ChainSite, u64),
        number: u8,
        body: &'f [u8],
        refuse_unread: bool,
        place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
    ) -> Result<(), RefusedFor>
    where
        'f: 'n;
}

/// What an entry of a chain is refused for: why, and, where its body's codec
/// refused a tag, the rule that did, which no `CodecError` holds
/// (docs/adr/0100, §8, amendment of 2026-12-25). What the read of a known
/// identity's body answers where the body is refused ([`read_known_body`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefusedFor {
    /// Why the entry is refused: of a body, `Refusal::MalformedBody` or
    /// `Refusal::UnreadBody`.
    pub why: Refusal,
    /// The ordinal of the rule that refused a tag of the body, where the frame
    /// the entry is of answers it from ([`SceReader::refused_rule`]); `None`
    /// where something else refused the entry.
    pub rule: Option<u8>,
}

impl From<Refusal> for RefusedFor {
    /// An entry refused for `why`, by no rule of a codec.
    fn from(why: Refusal) -> Self {
        Self { why, rule: None }
    }
}

impl<'f, H: ?Sized> ChainBodiesShown<'f, H> for () {
    const SHOWN: bool = false;

    #[inline(always)]
    fn read<'n>(
        _reader: &mut SceReader<'f>,
        _hook: &mut H,
        _entry_of: (ChainSite, u64),
        _number: u8,
        _body: &'f [u8],
        _refuse_unread: bool,
        _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
    ) -> Result<(), RefusedFor>
    where
        'f: 'n,
    {
        Ok(())
    }
}

/// The one read of a known identity's body (docs/adr/0199, D4; docs/adr/0225,
/// D7, fifth amendment): `body` read as a frame of its own by the codec whose
/// lists read their entries by the walk `W`, the view that codec's lists
/// read, answered where the read is whole; its refusal is the entry's,
/// `Refusal::MalformedBody`, with the rule that refused a tag where one did,
/// and so are the bytes it leaves unread where `refuse_unread` holds,
/// `Refusal::UnreadBody`.
///
/// Generic over the walk alone, out of line: one function for each body
/// codec, whatever the chains, the entries and the hooks that read a body by
/// it, as the read of a body was before a hook was shown one. Its caller shows
/// the view to a hook that looks at it ([`show_body`]) and keeps it where the
/// chain's view does ([`KeepsBodies::place`]), or drops it.
#[inline(never)]
pub fn read_known_body<'f, W>(
    body: &'f [u8],
    refuse_unread: bool,
) -> Result<W::Entry<'f>, RefusedFor>
where
    W: ListWalk<0>,
{
    let mut part = SceReader::new(body);
    let view = W::read(&mut part, &[]);
    body_verdict(&part, refuse_unread).map(|()| view)
}

/// The read of a body no hook is shown ([`ChainBodies::judge`]): the view of
/// the codec whose lists read their entries by the walk `W`, read from
/// `reader`, the body as a frame of its own, as each entry of a list of it is
/// read, and dropped; what it refuses is left in `reader`. `true`, the arm's
/// answer that a codec has its number. In place in the one judgement of the
/// set's bodies ([`judge_entry_body`]), which makes the frame and judges what
/// is left of it for every codec alike.
#[inline(always)]
pub fn judge_known_body<W: ListWalk<0>>(reader: &mut SceReader<'_>) -> bool {
    let _ = W::read(reader, &[]);
    true
}

/// [`judge_known_body`] of a codec whose view a view of the set keeps a body
/// as (docs/adr/0180, D6, amendment of 2026-12-25), where that view is a value
/// of a few words its one read builds: stored whole in `place`, where the
/// chain's view keeps the body of the entry's identity as a view of this
/// codec, with no default of it made first, and dropped elsewhere. A view read
/// where it stands is kept by [`judge_body_in_place`].
///
/// The judgement of the body is its caller's, taken once after the arm: the
/// place of a body that is then refused holds what the read made of it, as
/// every view read into a place does of a refused frame (docs/adr/0227), and is
/// not to be read (docs/adr/0225, D7, eleventh amendment). In place, as
/// [`judge_known_body`] is.
#[inline(always)]
pub fn judge_kept_body<'f, W: ListWalk<0>>(
    reader: &mut SceReader<'f>,
    place: Option<&mut Maybe<W::Entry<'f>>>,
) -> bool {
    let view = W::read(reader, &[]);
    if let Some(place) = place {
        place.set(view);
    }
    true
}

/// [`judge_kept_body`] of a codec whose view is read into the place it stands
/// in (docs/adr/0227): by `read_into`, the read into its place of the view the
/// walk `W` reads, into `place`, made present holding the view's default
/// first as every body read where it stands is, or, where the chain's view
/// keeps no such body, into a place of the arm's own, dropped with it. So the
/// view is built once, where it is kept, and never moved (docs/adr/0225, D7,
/// eleventh amendment): built whole and then copied into its place, it cost
/// each such arm the stack the view takes and the copy of it. In place, and
/// `read_into` in it, so nothing is handed a function.
#[inline(always)]
pub fn judge_body_in_place<'f, W>(
    reader: &mut SceReader<'f>,
    place: Option<&mut Maybe<W::Entry<'f>>>,
    read_into: impl FnOnce(&mut SceReader<'f>, &mut W::Entry<'f>),
) -> bool
where
    W: ListWalk<0>,
    W::Entry<'f>: Default,
{
    let mut unkept = Maybe::none();
    let place = place.unwrap_or(&mut unkept);
    read_into(reader, place.insert(Default::default()));
    true
}

/// What a body read by `part` is judged by ([`read_known_body`],
/// [`judge_entry_body`]): its codec's refusal, and the bytes it leaves unread
/// where `refuse_unread` holds. Generic over nothing, one copy for every body
/// codec.
fn body_verdict(part: &SceReader<'_>, refuse_unread: bool) -> Result<(), RefusedFor> {
    if let Err(refused) = part.verdict() {
        return Err(RefusedFor {
            why: Refusal::MalformedBody(refused),
            rule: part.refused_rule(),
        });
    }
    if refuse_unread && part.remaining() != 0 {
        return Err(Refusal::UnreadBody.into());
    }
    Ok(())
}

/// Show `view`, the body of the entry of the identity `entry_of.1`, whole, of
/// the chain at `entry_of.0`, which occupies `bytes`, to `hook`, where its
/// [`BodyHook`] of the view shows anything ([`BodyHook::SHOWS`]); what it
/// refuses is recorded in `reader`, the frame's, as the refusal of an entry
/// it is shown is. The arm of the read of a set's bodies for a hook
/// ([`ChainBodiesShown::read`]) of each codec.
#[inline(always)]
pub fn show_body<'f, B, H>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    entry_of: (ChainSite, u64),
    view: &B,
    bytes: &'f [u8],
) where
    B: ?Sized,
    H: ?Sized + BodyHook<'f, B>,
{
    if !H::SHOWS {
        return;
    }
    if let Err(refused) = hook.body(entry_of.0, entry_of.1, view, bytes) {
        reader.fail(refused.into());
    }
}

/// The body of an entry of a known identity a codec reads, as its admission
/// finds it ([`ChainAdmit::known_body`]): what the read of the body takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KnownBody<'e> {
    /// The entry's identity, whole.
    pub id: u64,
    /// The number of the codec the body is read by ([`ChainBodies::CODECS`]).
    pub number: u8,
    /// The number of the codec the chain's document reads the body by
    /// ([`ChainBodies::NUMBERS`]), whose view the chain's view keeps where it
    /// keeps one: [`Self::number`] where the set the read is judged by names no
    /// codec for the identity, and [`NO_PLACE`] where the document names none.
    pub by_document: u8,
    /// The body: the entry's bytes from where its body starts.
    pub body: &'e [u8],
    /// Whether the set the read is judged by refuses the bytes a body leaves
    /// unread.
    pub refuse_unread: bool,
}

/// What a chain adds to the identities it knows (docs/adr/0199, D2): the value
/// of its carrier that is reserved, where it reserves one. Made by
/// [`ChainRules::new`] and [`ChainRules::reserving`] in the constant that
/// holds it, and joined to its admission by [`ChainAdmit::ruled`], which
/// checks it against the identities the chain knows and holds its numbers
/// itself (docs/adr/0229, amendment of 2026-12-15). The bodies of the known
/// identities are no part of it: the code that knows each body's type reads
/// them ([`ChainBodies`], docs/adr/0225, D7, amendment of 2026-12-20).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainRules {
    /// The lowest bit of the range of the carrier the reserved value is held
    /// in.
    reserved_shift: u8,
    /// The width of that range; zero where the chain reserves none.
    reserved_width: u8,
    /// The reserved value, where it lies in the carrier.
    reserved_bits: u64,
    /// The rules of a set by which an entry of it refuses the frame, the bit of
    /// each ([`ReservedRule`]); zero where the chain reserves none.
    reserved_by: u8,
}

impl Default for ChainRules {
    fn default() -> Self {
        Self::new()
    }
}

impl ChainRules {
    /// The rules of a chain that reserves no value.
    pub const fn new() -> Self {
        Self {
            reserved_shift: 0,
            reserved_width: 0,
            reserved_bits: 0,
            reserved_by: 0,
        }
    }

    /// These rules, the value `value` of the range `flag` of the entry's
    /// identifier carrier reserved (docs/adr/0199, D2): a set that refuses it
    /// refuses an entry that holds it, and one that leaves it to the chain's
    /// document reads the entry, unless these rules refuse it
    /// ([`Self::refusing_reserved`]). Made in the constant that holds it, so a
    /// value past its range, or a range that is no run of bits, does not
    /// compile.
    pub const fn reserving(self, flag: Span, value: u64) -> Self {
        assert!(
            flag.mask != 0 && flag.mask & flag.mask.wrapping_add(1) == 0,
            "a reserved value is held in a range of the carrier"
        );
        assert!(
            value & !flag.mask == 0,
            "a reserved value lies within the range it is held in"
        );
        // A range past the carrier's 64 bits is none of them, as a carrier's
        // range is read (`Span::in_place`).
        let lies = flag.shift < 64;
        Self {
            reserved_shift: flag.shift,
            reserved_width: if lies {
                flag.mask.count_ones() as u8
            } else {
                0
            },
            reserved_bits: if lies { value << flag.shift } else { 0 },
            reserved_by: if lies { ReservedRule::Refuse as u8 } else { 0 },
        }
    }

    /// These rules, an entry of the value they reserve refused by the chain's
    /// own document (`reserved="refuse"`, docs/adr/0199, D2): under every set
    /// that leaves the reserved value to it ([`ReservedRule::AsStated`]), which
    /// a read that names no set is judged by. Made in the constant that holds
    /// it, so rules that reserve no value do not compile.
    pub const fn refusing_reserved(self) -> Self {
        assert!(
            self.reserved_by != 0,
            "a chain that refuses its reserved value reserves one"
        );
        Self {
            reserved_by: self.reserved_by | ReservedRule::AsStated as u8,
            ..self
        }
    }
}

impl ChainAdmit {
    /// The admission that knows `known`, every identity the chain's document
    /// states (ascending, distinct, at most [`KNOWN_IDENTITIES`], each within the
    /// bits `id` reads), but for those [`Self::lacking`] says the build leaves
    /// out, reads an entry's
    /// identity as the range `id` of its carrier and its mark as the one bit
    /// `mandatory`, which lies within `id`: an identity is whole, its mark one
    /// of its bits, so an entry that bears another mark than a known identity
    /// is an entry of an identity the chain does not know (docs/adr/0199,
    /// amendment of 2026-12-10). Made in the `static` that holds it, so an
    /// admission that breaks one of these does not compile.
    ///
    /// Where every identity `id` reads lies below 128, the admission holds the
    /// identities of `known` a bit each and does not point at `known`; otherwise
    /// it holds `known` listed (docs/adr/0229, amendment of 2026-12-15). Either
    /// judges every entry alike.
    pub const fn new(known: &'static [(u64, Repeat)], id: Span, mandatory: Span) -> Self {
        assert!(
            known.len() <= KNOWN_IDENTITIES,
            "a chain knows at most KNOWN_IDENTITIES identities"
        );
        assert!(
            mandatory.mask == 1,
            "the flag that marks an entry mandatory is one bit of the carrier"
        );
        assert!(
            mandatory.in_place() & !id.in_place() == 0,
            "an entry's identity holds the flag that marks it mandatory"
        );
        let dense = id.mask < DENSE_IDENTITIES;
        let mut bits = [0u64; 2];
        let mut refused = 0u64;
        let mut at = 0;
        while at < known.len() {
            let identity = known[at].0;
            assert!(
                identity & !id.mask == 0,
                "a chain's known identities lie within the bits its identity is read from"
            );
            assert!(
                at == 0 || known[at - 1].0 < identity,
                "a chain's known identities are ascending and distinct"
            );
            if matches!(known[at].1, Repeat::Refuse) {
                refused |= 1u64 << at;
            }
            if dense {
                bits[(identity >> 6) as usize] |= 1u64 << (identity & 63);
            }
            at += 1;
        }
        let known = if dense {
            Known::Dense {
                mask: id.mask as u8,
                // At most KNOWN_IDENTITIES bits are set.
                below: bits[0].count_ones() as u8,
                known: bits,
                refused,
            }
        } else {
            Known::Listed {
                mask: id.mask,
                known,
            }
        };
        // The mark lies within the identity, so it is a bit of it read down.
        let mark = if mandatory.in_place() == 0 {
            NO_MARK
        } else {
            mandatory.shift - id.shift
        };
        Self {
            known,
            unbuilt: 0,
            reserved_bits: 0,
            id_shift: id.shift,
            mark,
            reserved_shift: 0,
            reserved_width: 0,
            reserved_by: 0,
            bodies_at: NO_BODIES,
            body_at: 0,
        }
    }

    /// This admission, the body of the identity of each rank read by the codec
    /// of the number the table of the bodies of the chain's set holds for it,
    /// its numbers starting at `at` in that table, one for each rank,
    /// [`NO_PLACE`] for a rank whose body no codec reads, and each body
    /// starting `body_at` bytes into the entry, past its identifier carrier
    /// (docs/adr/0225, D7, amendments of 2026-12-20 and fifth amendment): the
    /// numbers those bodies read each body by ([`ChainBodies::NUMBERS`]). An
    /// admission made by [`Self::new`] alone reads no body. Made in the
    /// constant that holds it; the admission's rule checks its numbers lie in
    /// the table ([`AdmitsReading::new`]).
    pub const fn reading(self, at: u16, body_at: u8) -> Self {
        assert!(
            at != NO_BODIES,
            "an admission's numbers start at a place of the table of its bodies"
        );
        Self {
            bodies_at: at,
            body_at,
            ..self
        }
    }

    /// Whether the chain reads the body of some identity by a codec
    /// ([`Self::reading`]): the one test a walker takes of an entry before it
    /// calls the read of its body, a comparison of a number.
    #[inline(always)]
    pub const fn reads_bodies(&self) -> bool {
        self.bodies_at != NO_BODIES
    }

    /// Whether the table of the bodies `B` of the chain's set numbers a codec
    /// for the body of the identity of the rank `rank` ([`ChainBodies::NUMBERS`]):
    /// what the body step tests before it calls the read of a body
    /// ([`body_step`]), one load at the place this admission holds.
    #[inline(always)]
    fn numbers_body<B: ChainBodies>(&self, rank: u32) -> bool {
        B::NUMBERS
            .get(self.body_place(rank))
            .is_some_and(|&number| number != NO_PLACE)
    }

    /// The place in the table of the bodies of the chain's set of the number of
    /// the codec the body of the identity of the rank `rank` is read by
    /// ([`ChainBodies::NUMBERS`]); past every place where the chain reads no
    /// body.
    #[inline(always)]
    fn body_place(&self, rank: u32) -> usize {
        match usize::try_from(rank) {
            Ok(rank) if self.reads_bodies() => usize::from(self.bodies_at).saturating_add(rank),
            _ => usize::MAX,
        }
    }

    /// This admission in a build that does not know the identities `unbuilt`,
    /// each one the chain's document states under a build feature the build
    /// leaves out (docs/adr/0199, D3). An entry of one is judged as of an
    /// identity the chain does not know and kept nowhere; its rank stays, so
    /// the scan notes it in every build and each rank is one number in all of
    /// them. Made in the constant that holds it, so an identity the document
    /// does not state does not compile.
    pub const fn lacking(self, unbuilt: &[u64]) -> Self {
        let mut bits = self.unbuilt;
        let mut at = 0;
        while at < unbuilt.len() {
            let Some(rank) = self.rank(unbuilt[at]) else {
                panic!("a build leaves out an identity its chain's document states");
            };
            bits |= 1u64 << rank;
            at += 1;
        }
        Self {
            unbuilt: bits,
            ..self
        }
    }

    /// This admission, judged by `rules` besides the identities it knows
    /// (docs/adr/0199, D2): where the reserved value lies within the bits of
    /// an identity, no known identity holds it. Made in the constant that
    /// holds it, so a rule that breaks it does not compile. The admission holds
    /// the reserved value itself and points at nothing (docs/adr/0229,
    /// amendment of 2026-12-15).
    pub const fn ruled(self, rules: &ChainRules) -> Self {
        let reserved = range_in_place(rules.reserved_shift, rules.reserved_width);
        let identity = self.id().in_place();
        if reserved != 0 && reserved & !identity == 0 {
            match self.known {
                Known::Dense { known, .. } => {
                    let mut id = 0;
                    while id < DENSE_IDENTITIES {
                        if (known[(id >> 6) as usize] >> (id & 63)) & 1 != 0 {
                            assert!(
                                !self.holds(id, reserved, rules.reserved_bits),
                                "no identity a chain knows holds its reserved value"
                            );
                        }
                        id += 1;
                    }
                }
                Known::Listed { known, .. } => {
                    let mut at = 0;
                    while at < known.len() {
                        assert!(
                            !self.holds(known[at].0, reserved, rules.reserved_bits),
                            "no identity a chain knows holds its reserved value"
                        );
                        at += 1;
                    }
                }
            }
        }
        Self {
            reserved_bits: rules.reserved_bits,
            reserved_shift: rules.reserved_shift,
            reserved_width: rules.reserved_width,
            reserved_by: rules.reserved_by,
            ..self
        }
    }

    /// The range of the carrier an entry's identity is.
    const fn id(&self) -> Span {
        Span {
            shift: self.id_shift,
            mask: match self.known {
                Known::Dense { mask, .. } => mask as u64,
                Known::Listed { mask, .. } => mask,
            },
        }
    }

    /// Whether an entry of the identity `id` holds the value `bits` of the
    /// range `range` of its carrier, each where it lies.
    const fn holds(&self, id: u64, range: u64, bits: u64) -> bool {
        let at = if self.id_shift >= 64 {
            0
        } else {
            id << self.id_shift
        };
        at & range == bits
    }

    /// The identity of the entry whose identifier carrier is `carrier`: the
    /// bits of it that are its identity, whole, the flag that marks it
    /// mandatory among them (docs/adr/0199, amendment of 2026-12-10). A
    /// printed view's scan keeps the entry of a known identity by it, as a
    /// table's read does (docs/adr/0180, D6).
    #[inline]
    pub fn identity(&self, carrier: u64) -> u64 {
        self.id().of(carrier)
    }

    /// Whether this build of the admission knows the identity `id`: an
    /// identity the document knows only under a build feature is known only in
    /// a build with it (docs/adr/0199, D3).
    pub const fn knows(&self, id: u64) -> bool {
        match self.rank(id) {
            Some(rank) => (self.unbuilt >> rank) & 1 == 0,
            None => false,
        }
    }

    /// How many identities the chain's document states.
    pub(crate) const fn stated(&self) -> usize {
        match self.known {
            Known::Dense { known, .. } => (known[0].count_ones() + known[1].count_ones()) as usize,
            Known::Listed { known, .. } => known.len(),
        }
    }

    /// The identity the chain's document states, whole, where it states one
    /// and no other, and `None` where it states several or none: what a site
    /// that reads its last entry in place compares an entry's identity with
    /// ([`Self::rank_held`]).
    const fn sole(&self) -> Option<u64> {
        if self.stated() != 1 {
            return None;
        }
        match self.known {
            Known::Dense { known, .. } => Some(if known[0] != 0 {
                known[0].trailing_zeros() as u64
            } else {
                64 + known[1].trailing_zeros() as u64
            }),
            Known::Listed { known, .. } => Some(known[0].0),
        }
    }

    /// [`Self::rank_of_identity`] at a site that reads its last entry in place
    /// ([`SoleLast`]), where this admission is a constant (docs/adr/0173,
    /// decision 4, amendment of 2026-12-25): the chain of such a site states
    /// one identity, so the rank is 0 by one comparison with it, a constant
    /// too, and no bit of the identity is looked for and none below it
    /// counted. Of any other chain, which no such site is of, it is the rank
    /// all the same. A walk out of line, which reads the admission it is
    /// handed, asks [`Self::rank_counted`]: there the one identity would be
    /// found at each entry.
    #[inline(always)]
    fn rank_held(&self, id: u64) -> Option<u32> {
        match self.sole() {
            Some(sole) => {
                #[cfg(test)]
                crate::calls::note(crate::calls::Body::SoleCompared);
                (id == sole).then_some(0)
            }
            None => self.rank_of_identity(id),
        }
    }

    /// The rank of the identity `id` among those the chain's document states,
    /// ascending, and `None` where it states none: the place of the identity in
    /// a view's tables of the slots it keeps entries in and of the kinds its
    /// gates ask for ([`Self::kept_by_rank`], [`Self::by_rank`]). It is one
    /// number in every build: an identity the document states under a build
    /// feature has it in a build without the feature too, where
    /// [`Self::knows`] says the build does not know it (docs/adr/0199, D3).
    ///
    /// What the constants of a chain are made by. A read asks the rank of an
    /// entry by [`Self::rank_of`].
    pub const fn rank(&self, id: u64) -> Option<u32> {
        self.rank_of_identity(id)
    }

    /// The rank of the identity `id` ([`Self::rank`]) for every read of an
    /// entry but the one its site reads in place ([`Self::rank_held`]):
    /// the judgement by a set ([`Self::admit`]), the straight read out of line
    /// (`walk_chain_by_document`) and a walker a hook names
    /// ([`Self::rank_of`]). One function out of line, generic over nothing, so
    /// a program holds the count of the bits below an identity once
    /// (docs/adr/0225, D7, twelfth amendment).
    ///
    /// `#[inline(never)]` is load-bearing: the count is several times the size
    /// of its call, and held in place it was a copy in every walk of every
    /// chain over each entry codec, as a consumer's x86_64 image showed.
    #[inline(never)]
    fn rank_counted(&self, id: u64) -> Option<u32> {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::RankCounted);
        self.rank_of_identity(id)
    }

    /// The body of [`Self::rank`], held in place in the one function every
    /// walk out of line reads a rank by ([`Self::rank_counted`]).
    #[inline(always)]
    const fn rank_of_identity(&self, id: u64) -> Option<u32> {
        match self.known {
            Known::Dense { below, known, .. } => {
                if id >= DENSE_IDENTITIES {
                    return None;
                }
                let word = (id >> 6) as usize;
                let bit = id & 63;
                if (known[word] >> bit) & 1 == 0 {
                    return None;
                }
                let before = if word == 0 { 0 } else { below as u32 };
                Some(before + (known[word] & ((1u64 << bit) - 1)).count_ones())
            }
            Known::Listed { known, .. } => {
                let mut at = 0;
                while at < known.len() {
                    if known[at].0 == id {
                        // At most KNOWN_IDENTITIES identities are listed.
                        return Some(at as u32);
                    }
                    at += 1;
                }
                None
            }
        }
    }

    /// A view's table of the places of the identities the chain's document
    /// states, by rank ([`Self::rank`]): `placed` names identities, whole, each
    /// once, with its place, the kind a gate on the chain asks for, and each
    /// rank no identity of it names is [`NO_PLACE`]. `R` is the count of the
    /// identities the document states. It is the same table in every build: the
    /// fields a gate decides follow the entries of the frame and not the
    /// build, so an entry of an identity the build does not know is noted as
    /// one it knows is (docs/adr/0229, D8, amendment of 2026-12-17). Made in a
    /// constant, so a table that breaks these does not compile.
    pub const fn by_rank<const R: usize>(&self, placed: &[(u64, u8)]) -> [u8; R] {
        assert!(
            R == self.stated(),
            "a view's table has a place for each identity the chain states"
        );
        let mut places = [NO_PLACE; R];
        let mut at = 0;
        while at < placed.len() {
            let (id, place) = placed[at];
            assert!(
                place != NO_PLACE,
                "an identity is placed in one of the view's places"
            );
            let Some(rank) = self.rank(id) else {
                panic!("a view places an identity its chain states");
            };
            assert!(
                places[rank as usize] == NO_PLACE,
                "a view places each identity once"
            );
            places[rank as usize] = place;
            at += 1;
        }
        places
    }

    /// [`Self::by_rank`] of the slots a view keeps entries in: an identity
    /// this build does not know is kept in none, so one statement of the table
    /// serves every build of the document (docs/adr/0199, D3). The scan and
    /// the walker of a table read each entry's slot by the rank the admission
    /// found its identity at ([`Kept`], [`KeptPlaces`]).
    pub const fn kept_by_rank<const R: usize>(&self, placed: &[(u64, u8)]) -> [u8; R] {
        let mut places = self.by_rank::<R>(placed);
        let mut rank = 0;
        while rank < R {
            if (self.unbuilt >> rank) & 1 != 0 {
                places[rank] = NO_PLACE;
            }
            rank += 1;
        }
        places
    }

    /// The rank of the identity of the entry whose identifier carrier is
    /// `carrier` among those the chain's document states, [`Self::rank`] of
    /// [`Self::identity`], and `None` where it states none: what the walker
    /// keeps and notes the entry by and [`Self::judge`] judges it by, so the
    /// entry's identity is read once (docs/adr/0225, D7). The identity is read
    /// off the carrier in place, and its rank by the one function out of line
    /// every walk of the runtime reads one by (`Self::rank_counted`).
    ///
    /// An admission that holds its identities a bit each answers by the bit
    /// and counts the bits below it; one that holds them listed searches them
    /// in order: a chain knows at most [`KNOWN_IDENTITIES`], and one pass over
    /// them is the least code a search of them can be, where a binary search
    /// over pairs of 64-bit keys is a loop of three-way comparisons of two
    /// words each on a 32-bit core.
    #[inline]
    pub fn rank_of(&self, carrier: u64) -> Option<u32> {
        self.rank_counted(self.identity(carrier))
    }

    /// Whether a second entry of the identity of the rank `rank` refuses the
    /// frame where the build knows it.
    #[inline]
    fn refuses(&self, rank: u32) -> bool {
        match self.known {
            Known::Dense { refused, .. } => refused.checked_shr(rank).unwrap_or(0) & 1 != 0,
            Known::Listed { known, .. } => usize::try_from(rank)
                .ok()
                .and_then(|at| known.get(at))
                .is_some_and(|&(_, repeat)| repeat == Repeat::Refuse),
        }
    }

    /// Whether the identity `id` bears the mark of an entry marked
    /// mandatory.
    #[inline]
    fn marked(&self, id: u64) -> bool {
        id.checked_shr(u32::from(self.mark)).unwrap_or(0) & 1 != 0
    }

    /// Whether the entry whose identifier carrier is `carrier` holds the
    /// reserved value and a set of the rule `rule` refuses it: one test of the
    /// rules the admission refuses by, which are none where the chain reserves
    /// no value, and one of the carrier.
    #[inline]
    fn refuses_reserved(&self, rule: ReservedRule, carrier: u64) -> bool {
        self.reserved_by & rule as u8 != 0
            && carrier & Span::range(self.reserved_shift, self.reserved_width).in_place()
                == self.reserved_bits
    }

    /// Judge the entry of the chain whose identifier carrier is `carrier`,
    /// whose identity has the rank `rank` among those the chain's document
    /// states ([`Self::rank_of`] of `carrier`), by `set`, `seen` holding the
    /// identities whose repeat the document refuses that the chain has read
    /// before it, a bit each by its rank, which this notes: whether it is shown
    /// (`true`) or read past (`false`), or the entry refused, its identity,
    /// whether it bears the mark of a mandatory one, and why. A step of the
    /// judgement for a walker a hook names ([`crate::codec::ChainHook::walk`]);
    /// the runtime's walkers judge an entry by [`Self::admit`], one call that
    /// reads its rank and judges it. No byte of the entry is read here, so
    /// recording the refusal is its caller's (docs/adr/0225, D7).
    ///
    /// The order is fixed (docs/adr/0199, D5): the reserved value, where `set`
    /// refuses it or leaves it to the chain's document and that does
    /// ([`ReservedRule`]), whatever the entry's mandatory flag says; then the identity,
    /// a known one by its repeat, an unknown one by its mandatory flag where
    /// `set` refuses such an entry, then for being unknown where `set` refuses
    /// every such entry. The body of a known identity a codec reads is judged
    /// after this, by the one read that hands it to the hook
    /// ([`ChainSiteRule::read_body`]), so it is read only once its repeat is
    /// judged. The identity is whole, its mandatory flag among its bits, so an
    /// entry that bears another mark than a known identity's is an unknown one:
    /// its repeat is not noted and its body not read. One the document states
    /// under a feature the build leaves out is unknown too (docs/adr/0199, D3):
    /// its repeat refuses nothing and its body is not read.
    #[inline(never)]
    pub fn judge(
        &self,
        set: &AdmissionSet,
        carrier: u64,
        rank: Option<u32>,
        seen: &mut u64,
    ) -> Result<bool, RefusedEntry> {
        let id = self.identity(carrier);
        self.verdict(set, carrier, (id, rank), seen)
            .map_err(|why| self.refused(id, why))
    }

    /// What [`Self::judge`] says of the entry whose identifier carrier is
    /// `carrier`, whose identity is `id` ([`Self::identity`] of `carrier`) of
    /// the rank `rank` ([`Self::rank`] of `id`), and why where it is refused:
    /// the one body of the judgement, held in place in each function of it, so
    /// that each reads the entry's identity once.
    ///
    /// `seen` notes an identity only where a second entry of it refuses the
    /// frame, which the admission's constant says of each rank, made where the
    /// program is compiled ([`Self::new`]): no other is asked whether it was
    /// read before, so a chain whose document refuses no repeat notes nothing.
    #[inline(always)]
    fn verdict(
        &self,
        set: &AdmissionSet,
        carrier: u64,
        (id, rank): (u64, Option<u32>),
        seen: &mut u64,
    ) -> Result<bool, Refusal> {
        debug_assert_eq!(
            rank,
            self.rank_of_identity(id),
            "an entry is judged by the rank of its own identity"
        );
        if self.refuses_reserved(set.reserved, carrier) {
            return Err(Refusal::Reserved);
        }
        if let Some(rank) = rank {
            // `rank` is below KNOWN_IDENTITIES, the width of `seen`.
            let bit = 1u64 << rank;
            if self.unbuilt & bit == 0 {
                if self.refuses(rank) {
                    if *seen & bit != 0 {
                        return Err(Refusal::Repeated);
                    }
                    *seen |= bit;
                }
                return Ok(true);
            }
        }
        if self.marked(id) && (set.refuse_unknown_mandatory || set.refuse_unknown) {
            return Err(Refusal::UnknownMandatory);
        }
        if set.refuse_unknown {
            return Err(Refusal::Unknown);
        }
        Ok(false)
    }

    /// The entry of the identity `id` refused for `why`: its identity, whole,
    /// and whether it bears the mark of a mandatory one.
    #[inline(always)]
    fn refused(&self, id: u64, why: Refusal) -> RefusedEntry {
        RefusedEntry {
            identity: id,
            mandatory: self.marked(id),
            why,
        }
    }

    /// Whether the entry of the chain at `site` whose identifier carrier is
    /// `carrier`, whose identity is `id` of the rank `rank`, is shown to the
    /// hook of the read, judged by the set `reader` carries: the body of
    /// [`Self::admits`], held in place there. [`Self::admit`] holds the same
    /// steps, its verdict answered on the branch of its refusal.
    #[inline(always)]
    fn admitted(
        &self,
        reader: &mut SceReader<'_>,
        site: ChainSite,
        carrier: u64,
        (id, rank): (u64, Option<u32>),
        seen: &mut u64,
    ) -> bool {
        let Some(set) = reader.admission() else {
            return true;
        };
        match self.verdict(set, carrier, (id, rank), seen) {
            Ok(shown) => shown,
            Err(why) => {
                reader.refuse_entry(site, self.refused(id, why), None);
                false
            }
        }
    }

    /// Whether the entry of the chain at `site` whose identifier carrier is
    /// `carrier` and whose identity has the rank `rank` ([`Self::rank_of`]) is
    /// shown to the hook of the read, judged by the set `reader` carries
    /// (docs/adr/0229, D2): [`Self::judge`]'s answer for a participant's, an
    /// entry it refuses recorded in `reader` as the frame's refusal
    /// (docs/adr/0199, D5) and not shown; an observer's reader carries none, so
    /// the entry is judged by nothing and shown. A step of the judgement for a
    /// walker a hook names, which reads the rank itself; out of line, generic
    /// over nothing.
    #[inline(never)]
    pub fn admits(
        &self,
        reader: &mut SceReader<'_>,
        site: ChainSite,
        carrier: u64,
        rank: Option<u32>,
        seen: &mut u64,
    ) -> bool {
        let id = self.identity(carrier);
        self.admitted(reader, site, carrier, (id, rank), seen)
    }

    /// [`Self::admits`] of the entry whose identifier carrier is `carrier`, and
    /// the rank of its identity ([`EntryAdmitted`]), its identity read once:
    /// what every walker of the runtime judges, keeps and notes an entry by,
    /// the view's scan ([`walk_chain_with`]) and the walker of a table's chain
    /// (docs/adr/0180, D4), one call for each entry (docs/adr/0225, D7,
    /// amendment of 2026-12-20). The body of a known identity is read after it
    /// ([`ChainSiteRule::read_body`]).
    ///
    /// The whole judgement, one function out of line, generic over nothing,
    /// for every chain (`Self::admit_judged`): no part of it is held in
    /// place in a walk. A consumer's x86_64 image measured a walk that answered
    /// the entry of a known identity in place, a count of the bits below its
    /// identity among others, at about fifty instructions more than the call
    /// it saved, in every walk of every chain (docs/adr/0225, D7, fifth
    /// amendment as amended).
    #[inline(always)]
    pub fn admit(
        &self,
        reader: &mut SceReader<'_>,
        site: ChainSite,
        carrier: u64,
        seen: &mut u64,
    ) -> EntryAdmitted {
        self.admit_judged(reader, site, carrier, seen)
    }

    /// [`Self::admit`] of every entry, by the whole judgement: the judgement
    /// held in place, so it calls the one count of a rank
    /// ([`Self::rank_counted`]) and the record of a refusal and nothing else.
    /// One function out of line, generic over nothing, for every chain that
    /// states its admission, and linked by no program none of whose chains
    /// states one.
    ///
    /// `#[inline(never)]` is load-bearing: a consumer's thumbv7em image
    /// measured the judgement held in place in each walk of its chains, two
    /// walks and more at once, the walks growing by more than the judgement
    /// shrank (docs/adr/0225, D7, amendment of 2026-12-20).
    ///
    /// Every entry of a frame that has failed, which a show shows nothing of
    /// and no walker keeps, is shown with no rank; an entry refused is not
    /// shown and has none.
    #[inline(never)]
    fn admit_judged(
        &self,
        reader: &mut SceReader<'_>,
        site: ChainSite,
        carrier: u64,
        seen: &mut u64,
    ) -> EntryAdmitted {
        #[cfg(test)]
        crate::calls::note(crate::calls::Body::AdmitJudged);
        if reader.failed() {
            return EntryAdmitted {
                shown: true,
                rank: None,
            };
        }
        let id = self.identity(carrier);
        let rank = self.rank_counted(id);
        // The frame has not failed, so the one way it fails here is the
        // refusal of this entry, answered on its own branch: the reader is
        // asked once whether it failed, and an observer's read, which judges
        // nothing, answers the rank it read.
        let Some(set) = reader.admission() else {
            return EntryAdmitted { shown: true, rank };
        };
        match self.verdict(set, carrier, (id, rank), seen) {
            Ok(shown) => EntryAdmitted { shown, rank },
            Err(why) => {
                reader.refuse_entry(site, self.refused(id, why), None);
                EntryAdmitted {
                    shown: false,
                    rank: None,
                }
            }
        }
    }

    /// [`Self::admit_judged`] of an entry of a frame that has not failed,
    /// read by the document's own set ([`ByDocument`]): the same steps, held
    /// in place, the set the constant [`AdmissionSet::DOCUMENT`], so the
    /// rules of a set are no loads. The judgement of the straight read
    /// (docs/adr/0225, D7, amendment of 2026-12-22 and ninth amendment); a
    /// refusal is recorded by one function out of line, on the path of a frame
    /// refused. Where the entry is the one its site reads in place
    /// (`in_place`), the rank is read in place too, as a constant admission's
    /// is ([`Self::rank_held`]), and in the walk out of line by the call every
    /// walk makes for it ([`Self::rank_counted`]).
    ///
    /// Where no chain of the read's set of documents refuses the value it
    /// reserves (`refuses_reserved`, [`ChainTables::REFUSES_RESERVED`]), the
    /// rule of that value is the constant that reads it, which answers alike
    /// and asks nothing of the entry (docs/adr/0199, D2).
    #[inline(always)]
    fn admit_by_document(
        &self,
        reader: &mut SceReader<'_>,
        site: ChainSite,
        carrier: u64,
        seen: &mut u64,
        (in_place, refuses_reserved): (bool, bool),
    ) -> EntryAdmitted {
        debug_assert!(
            !reader.failed(),
            "the walk judges an entry of a frame that has not failed"
        );
        debug_assert!(
            reader.admission() == Some(&AdmissionSet::DOCUMENT),
            "the straight read judges for a reader that judges by the document's set"
        );
        let id = self.identity(carrier);
        let rank = if in_place {
            self.rank_held(id)
        } else {
            self.rank_counted(id)
        };
        let set = if refuses_reserved {
            &AdmissionSet::DOCUMENT
        } else {
            const {
                &AdmissionSet {
                    reserved: ReservedRule::Read,
                    ..AdmissionSet::DOCUMENT
                }
            }
        };
        match self.verdict(set, carrier, (id, rank), seen) {
            Ok(shown) => EntryAdmitted { shown, rank },
            Err(why) => {
                self.record_refusal(reader, site, id, why.into());
                EntryAdmitted {
                    shown: false,
                    rank: None,
                }
            }
        }
    }

    /// The body of the entry of the chain at `entry_of.0` whose identifier
    /// carrier is `entry_of.1`, which [`Self::admit`] showed with the rank
    /// `rank` and which occupies `entry`, where the reader judges by a set and
    /// a codec reads it (docs/adr/0225, D7, fifth amendment): its identity,
    /// whole, read once here; the number of the codec it is read by, the one
    /// the set names for it ([`AdmissionSet::body_of`],
    /// [`crate::records::SetBody::number_among`]), a number its
    /// `static` holds, and else the one the table of `B` ([`ChainBodies::NUMBERS`])
    /// holds for its rank at the place this admission holds
    /// ([`Self::reading`]); and its bytes, from
    /// where its body starts. `None` where the rank is none, the reader
    /// observes and so judges by no set, or no codec reads the body: an
    /// observer's read reads no body.
    ///
    /// `None` as well where the set names a codec for the body by a number
    /// none of `B`'s codecs has, as a set of another generation may. No codec
    /// reads the body then, neither the one at that place here nor the
    /// document's, and the entry's refusal is recorded in `reader`
    /// ([`Refusal::ForeignSetBody`], docs/adr/0225, D7, seventeenth
    /// amendment).
    ///
    /// What the body step of every walker of the runtime does before it reads
    /// a body ([`body_step`]), at the bodies `B` of the chain's set: in place
    /// in the one function of the body step for `B` ([`judge_entry_body`],
    /// [`read_entry_body`]), so the finding and the read of a body are one
    /// function out of line and not two (docs/adr/0225, D7, seventh
    /// amendment). A set is asked for the codec it names only where a set may
    /// name one for `B` ([`ChainBodies::CHOSEN_BY_SETS`]) and this one names
    /// a body; a program whose sets name none holds no call of the set's
    /// lookup.
    #[inline(always)]
    pub fn known_body<'e, B: ChainBodies>(
        &self,
        reader: &mut SceReader<'_>,
        (site, carrier): (ChainSite, u64),
        rank: Option<u32>,
        entry: &'e [u8],
    ) -> Option<KnownBody<'e>> {
        let (Some(rank), Some(set)) = (rank, reader.admission()) else {
            return None;
        };
        let id = self.identity(carrier);
        // A set that names no body, as nearly every set, is asked nothing; one
        // that names one is asked out of line, and compares no name of a codec.
        let chosen = if !B::CHOSEN_BY_SETS || set.bodies.is_empty() {
            None
        } else {
            let named = set.body_of(site, id);
            match named.map_or(Ok(None), SetBody::number_among::<B>) {
                Ok(number) => number,
                Err(why) => {
                    self.record_refusal(reader, site, id, why.into());
                    return None;
                }
            }
        };
        let by_document = B::NUMBERS
            .get(self.body_place(rank))
            .copied()
            .unwrap_or(NO_PLACE);
        let number = chosen.unwrap_or(by_document);
        if number == NO_PLACE {
            return None;
        }
        Some(KnownBody {
            id,
            number,
            by_document,
            body: entry.get(usize::from(self.body_at)..).unwrap_or(&[]),
            refuse_unread: set.refuse_unread_body,
        })
    }

    /// Record in `reader` the refusal of the entry of the chain at `site`
    /// whose identity is `id`, whole, for what its body or, in the straight
    /// read, its admission ([`Self::admit_by_document`]) is refused for: out of
    /// line, one copy for every walker, on the path of a frame refused.
    #[cold]
    #[inline(never)]
    fn record_refusal(
        &self,
        reader: &mut SceReader<'_>,
        site: ChainSite,
        id: u64,
        refused: RefusedFor,
    ) {
        reader.refuse_entry(site, self.refused(id, refused.why), refused.rule);
    }
}

/// What a view's scan of one chain keeps and notes of the entries it counts
/// (docs/adr/0180, D6; docs/adr/0225, D2 and D7): the keep a site hands the
/// walker, a local of the site's read, which the walker fills as it counts
/// each entry and the read takes what it keeps from after the walk.
///
/// It holds the inputs the chain's first entry is read with, what the parent
/// hands every entry and 0 for each value the chain carries, which the walk's
/// `advance` rewrites entry by entry, so no call is handed them beside it; the
/// slots the view keeps the last entry of each identity it names a field for
/// in, by the slot the site's rule names for the rank the admission reads the
/// entry's identity at ([`ChainSiteRule`], [`ChainAdmit::kept_by_rank`]), each
/// a borrow of the place the entry is kept in, so a view read into the place
/// its caller names keeps each entry in its own field there and one read as a
/// value in the local its value is built of, with no array of slots copied
/// out after the walk (docs/adr/0227, amendment of 2026-12-22); where
/// the first entry of each kind a later gate asks for stands among the entries
/// counted, by the kind the rule names for that rank
/// ([`ChainAdmit::by_rank`]), which the view's notes of the chain are made of
/// ([`crate::codec::ChainNotes::scanned`]); where the view holds the chain as
/// its first entry and the list after it, that first entry and where it ends,
/// from where the scan began, which such a list is made of
/// ([`NonEmptyListView::scanned`](crate::view::NonEmptyListView::scanned)), so
/// the walker answers its count alone; and, where the site judges each entry
/// by what no rank says, a law's judgement or the kinds a gate tests entry by
/// entry, that judge.
///
/// Whether it judges and whether it holds the first entry apart are types of
/// the keep, `J` and `F`, not values (docs/adr/0225, D7, seventh amendment):
/// `()` judges nothing and [`NoFirst`] holds nothing, so the walk of a view
/// that does neither holds no call of a judge and no copy of an entry, and a
/// view that judges calls its judge by its type. A consumer's x86_64 image
/// measured the walk that asked both of the keep at run time: every walk of
/// its extension entries held the spill of the keep and the call of an
/// out-of-line keep that judged through a trait object and copied the entry by
/// its `Clone`, which no view of those walks asked for.
///
/// The identity is read once, by the admission, and an identity known only in
/// a build with a feature is kept only there and noted in every build
/// (docs/adr/0199, D3). An entry is moved into its slot once the walk has
/// carried what it carries: the one entry copied is a chain's first one that
/// the view keeps both as its first entry and in a slot. An entry the admission
/// or the hook refused is not counted, so it is neither kept nor noted. One type
/// for every view whose chain's entries are of one type and are read with as
/// many inputs, judges alike and holds its first entry alike, so no view
/// declares a keep of its own, and the read of a view and its form held in
/// place hand the same one (docs/adr/0140).
///
/// `B`, what the view keeps the bodies of its chain as their views in, is no
/// type of the view either: it is the one its chain's set states for every
/// chain of it ([`ChainBodies::Keeps`], [`KeepsOf`]), `()` where no view of
/// the set keeps one, and which bodies a view keeps is what it holds. A type
/// of each chain that keeps one made an instance of the walker of each: a
/// consumer's images grew by 5,792 to 8,048 bytes at it (docs/adr/0225, D7,
/// amendment of 2026-12-25).
pub struct Kept<'n, E, const K: usize, J = (), F = NoFirst, B = ()> {
    /// The inputs the next entry is read with.
    args: [u8; K],
    /// The slots, each a borrow of the place an entry of its identity is kept
    /// in, none there until the chain holds one.
    slots: &'n mut [&'n mut Maybe<E>],
    /// Where the first entry of each kind stands among the entries the scan
    /// counted, none until the chain holds one.
    first: &'n mut [Option<usize>],
    /// Where the view holds the chain's first entry, and where that ends
    /// ([`HoldsFirst`]).
    head: F,
    /// What judges each entry the scan counts by what no rank says, `()`
    /// where nothing does.
    judge: J,
    /// Where the bodies of the identities the view keeps as their views are
    /// kept ([`KeepsBodies`]), its default where it keeps none.
    bodies: B,
}

impl<E, const K: usize, B: Default> Kept<'_, E, K, (), NoFirst, B> {
    /// The keep of a site that keeps and notes nothing of its chain, whose
    /// first entry is read with `args`.
    #[inline]
    pub fn new(args: [u8; K]) -> Self {
        Self {
            args,
            slots: Default::default(),
            first: Default::default(),
            head: NoFirst,
            judge: (),
            bodies: B::default(),
        }
    }
}

impl<'n, E, const K: usize, J, F, B> Kept<'n, E, K, J, F, B> {
    /// This keep, putting each entry the walker counts in the slot of `slots`
    /// the site's rule names for the rank of its identity, each slot a borrow
    /// of the place the view keeps an entry of one identity in, which the
    /// caller makes none before the walk.
    #[inline]
    pub fn keeping(self, slots: &'n mut [&'n mut Maybe<E>]) -> Self {
        Self { slots, ..self }
    }

    /// This keep, noting besides in `first` where the first entry of each
    /// kind the site's rule names for the rank of its identity stands among
    /// the entries the walker counts, each kind one of them.
    #[inline]
    pub fn noting(self, first: &'n mut [Option<usize>]) -> Self {
        Self { first, ..self }
    }

    /// This keep, keeping besides the chain's first entry in `head`, which
    /// the caller makes none before the walk, and where it ends
    /// ([`Self::first_end`]): a keep of another type, whose walk holds the
    /// first entry it counts.
    #[inline]
    pub fn heading(self, head: &'n mut Option<E>) -> Kept<'n, E, K, J, HeldFirst<'n, E>, B> {
        Kept {
            args: self.args,
            slots: self.slots,
            first: self.first,
            head: HeldFirst {
                entry: head,
                end: 0,
            },
            judge: self.judge,
            bodies: self.bodies,
        }
    }

    /// This keep, handing besides each entry the walker counts to `judge`: a
    /// keep of another type, whose walk calls `judge` by its type.
    #[inline]
    pub fn judging<G: Judge<E>>(self, judge: G) -> Kept<'n, E, K, G, F, B> {
        Kept {
            args: self.args,
            slots: self.slots,
            first: self.first,
            head: self.head,
            judge,
            bodies: self.bodies,
        }
    }

    /// This keep, keeping besides the body of each identity `bodies` holds a
    /// place of as its view, in that place ([`KeptBodies`], docs/adr/0180,
    /// D6, amendments of 2026-12-22 and 2026-12-25): a keep of the same type,
    /// so the walk of a view that keeps a body is the walk of one that keeps
    /// none.
    #[inline]
    pub fn keeping_bodies(self, bodies: B) -> Self {
        Self { bodies, ..self }
    }
}

impl<E, const K: usize, J, B> Kept<'_, E, K, J, HeldFirst<'_, E>, B> {
    /// Where the first entry the walker counted ends, in bytes from where its
    /// scan began, 0 where it counted none. Asked of a keep that holds that
    /// entry ([`Self::heading`]) and of no other: what no view asks for is not
    /// noted (docs/adr/0225, D7, thirteenth amendment).
    #[inline]
    pub fn first_end(&self) -> usize {
        self.head.end
    }
}

impl<E: Clone, const K: usize, J: Judge<E>, F: HoldsFirst<E>, B> Kept<'_, E, K, J, F, B> {
    /// Whether this keep does anything with an entry, `by_rank` saying whether
    /// the site's rule places an entry by its rank
    /// ([`ChainSiteRule::places_by_rank`]): it judges entries, holds the first,
    /// or keeps or notes one by its rank. Asked once for each walk, so a walk
    /// whose view keeps nothing hands it no entry; whether it judges or holds
    /// the first is its type's, known where the walk is compiled.
    #[inline(always)]
    fn keeps(&self, by_rank: bool) -> bool {
        self.judge.judges() || F::HOLDS || by_rank
    }

    /// Note `entry`, the `count`th entry the scan counted, lent from where the
    /// walk read it, as the kind `kind` the site's rule places the rank of its
    /// identity in ([`ChainSiteRule::placed`]), past every kind where it places
    /// it in none: judge it, and note it as the first of its kind where a gate
    /// asks for it and none was before it.
    ///
    /// Held in place in the walk, and each part only where the keep's type
    /// asks for it: a judge that is `()` compiles to nothing, so the walk of a
    /// view that keeps by rank alone notes a kind.
    #[inline(always)]
    fn counted(&mut self, entry: &E, count: u32, kind: usize) {
        self.judge.judge(entry);
        note_kind(self.first, count, kind);
    }

    /// Hold `entry`, the entry the scan counted last ([`Self::counted`]), which
    /// ends `end` bytes from where the scan began, in the slot `slot` the
    /// site's rule places the rank of its identity in, past every slot where it
    /// places it in none: put it in its slot, in place of the entry of that
    /// identity kept before it, and, the first entry counted, where the view
    /// holds its chain's first entry, a copy where it puts it in a slot too.
    ///
    /// The one thing done with an entry that takes it, and so the last: all
    /// that looks at an entry is lent it before, from the one place the walk
    /// read it into, and the entry is moved once, to where the view holds it
    /// (docs/adr/0227, amendment of 2026-12-26). A first entry held by
    /// [`NoFirst`] compiles to nothing. No part asks whether the entry is the
    /// first counted ([`HoldsFirst`]).
    #[inline(always)]
    fn held(&mut self, entry: E, end: usize, slot: usize) {
        let slot = self.slots.get_mut(slot);
        if self.head.awaits() {
            match slot {
                Some(slot) => {
                    self.head.hold(entry.clone(), end);
                    slot.set(entry);
                }
                None => self.head.hold(entry, end),
            }
        } else if let Some(slot) = slot {
            slot.set(entry);
        }
    }
}

/// Where a keep ([`Kept`]) holds its chain's first entry and where that ends:
/// nowhere ([`NoFirst`]), or in the `Option` a view holds it in
/// ([`HeldFirst`]), where the view holds the chain as its first entry and the
/// list after it ([`Kept::heading`]). A type of the keep, so the walk of a view
/// that holds no first entry apart holds no test of it and no copy
/// (docs/adr/0225, D7, seventh amendment).
///
/// Whether an entry is the first is asked of what holds one, and not of the
/// count: "is this entry the first counted" is true in the first turn of a
/// walk's loop and in no later one, and a compiler that sees that takes the
/// first turn out of the loop, so a walk held the read, the judgement and the
/// show of an entry twice. A consumer's x86_64 image showed it in both walks
/// of its extension entries, whose views hold no first entry apart: the count
/// was asked for where the first entry ends, which those views never read
/// (docs/adr/0225, D7, thirteenth amendment). `scripts/codec_frame_probe.sh`
/// holds each walk of its image to one call of the rank or the judgement of
/// an entry.
pub trait HoldsFirst<E> {
    /// Whether the keep holds the first entry.
    const HOLDS: bool;

    /// Whether the first entry is still to be held: true until the walk hands
    /// one, where the keep holds one, and never true where it holds none.
    fn awaits(&self) -> bool;

    /// Hold `entry`, the first entry the walk counted, which ends `end` bytes
    /// from where the walk began.
    fn hold(&mut self, entry: E, end: usize);
}

/// The keep of a view that holds no first entry apart ([`HoldsFirst`]).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct NoFirst;

impl<E> HoldsFirst<E> for NoFirst {
    const HOLDS: bool = false;

    #[inline(always)]
    fn awaits(&self) -> bool {
        false
    }

    #[inline(always)]
    fn hold(&mut self, _entry: E, _end: usize) {}
}

/// The first entry held where a view holds it, and where it ends, which the
/// list after it starts at ([`HoldsFirst`], [`Kept::first_end`]).
#[derive(Debug)]
pub struct HeldFirst<'n, E> {
    /// The place the view holds the entry in, none there until the walk counts
    /// one.
    entry: &'n mut Option<E>,
    /// Where it ends, in bytes from where the walk began; 0 while there is
    /// none.
    end: usize,
}

impl<E> HoldsFirst<E> for HeldFirst<'_, E> {
    const HOLDS: bool = true;

    #[inline(always)]
    fn awaits(&self) -> bool {
        self.entry.is_none()
    }

    #[inline(always)]
    fn hold(&mut self, entry: E, end: usize) {
        *self.entry = Some(entry);
        self.end = end;
    }
}

/// What the walk of a chain admitted by `A` keeps the bodies the chain's view
/// keeps as their views in, for a keep of the lifetime `'n` and a frame of
/// `'f`: the type the bodies of the chain's set state ([`ChainBodies::Keeps`]),
/// the last parameter of the [`Kept`] a site hands the walker and a hook's
/// own walk ([`ChainHook::walk`]).
pub type KeepsOf<'n, 'f, A> = <<A as Admits>::Bodies as ChainBodies>::Keeps<'n, 'f>;

/// The place a view keeps one body of a chain read by the bodies `B` in, for a
/// keep of the lifetime `'n` and a frame of `'f`: the sum the bodies of the
/// set state, of a borrow for each codec whose view one of its views keeps a
/// body as ([`KeepsBodies::Place`]). What a body's codec is chosen with and
/// handed, found once before it ([`ChainBodies::judge`],
/// [`ChainBodiesShown::read`]).
pub type KeptPlaceOf<'n, 'f, B> = <<B as ChainBodies>::Keeps<'n, 'f> as KeepsBodies>::Place;

/// Note in `first` that the `count`th entry a scan counted is the first of
/// the kind `kind`, where a gate asks for that kind ([`Kept::noting`]) and
/// none was noted before it: the note every keep takes of an entry.
#[inline(always)]
fn note_kind(first: &mut [Option<usize>], count: u32, kind: usize) {
    if let Some(noted) = first.get_mut(kind) {
        if noted.is_none() {
            // The entry stands last among those counted.
            *noted = Some(usize::try_from(count - 1).unwrap_or(usize::MAX));
        }
    }
}

/// What a view's scan of one chain admits of the entries it reads, as the type
/// of the admission its site's rule holds (docs/adr/0173 decisions 4 and 5;
/// docs/adr/0225, D3 and D7): a chain whose document states none admits every
/// entry ([`AdmitsEvery`]), and its scan calls no judgement, so a program none
/// of whose chains states one links none; a chain that states it judges each
/// entry by its [`ChainAdmit`], each entry judged by the one function out of
/// line that every such chain shares ([`ChainAdmit::admit`]), and reads the
/// bodies of its
/// known identities by the bodies of its entry codec ([`AdmitsReading`]).
/// Sealed: these two are the admissions a rule holds.
pub trait Admits: sealed::Sealed + Copy {
    /// How the bodies of the chain's known identities are read
    /// ([`ChainBodies`]): `()`, which reads none, for [`AdmitsEvery`], and the
    /// bodies of the chain's set for [`AdmitsReading`] (docs/adr/0225, D7,
    /// amendments of 2026-12-20 and fifth amendment).
    type Bodies;

    /// The scans and the admissions of the chain's set, which the rule of its
    /// site and this name by place ([`ChainTables`], docs/adr/0225, D7, fifth
    /// amendment).
    type Tables: ChainTables;

    /// The admission a walk judges by: this one, and for [`SoleLast`] the
    /// admission it wraps, so a site that reads its last entry in place is
    /// walked for every other frame by the instance every other site of that
    /// admission shares ([`Admission`]).
    type Walked: Admits<Bodies = Self::Bodies, Tables = Self::Tables>;

    /// The rule a walk out of line is handed for the chain at `rule`, its
    /// admission the one that walk judges by ([`Self::Walked`]). It is `rule`
    /// itself of every admission a walk judges by as it is, so what a site
    /// hands its walk is the constant its codec states and nothing made of its
    /// parts: a compiler then hands the address of that constant, where a rule
    /// made at the site is built in its frame at each of them (docs/adr/0225,
    /// D7, eleventh amendment). [`SoleLast`] alone makes one, of the
    /// admission it wraps.
    fn walked(rule: ChainSiteRule<Self>) -> ChainSiteRule<Self::Walked>;

    /// What the chain admits, where its document states it: the admission of
    /// its set's table this names ([`ChainTables::ADMITS`]). What a walker a
    /// hook names judges each entry by ([`ChainAdmit::admits`]).
    fn admission(self) -> Option<&'static ChainAdmit>;

    /// Whether the chain's view keeps or notes an entry by the rank of its
    /// identity at all: whether this names a run of its set's table of places
    /// ([`ChainTables::PLACES`]). A walker asks it once for each walk.
    fn places_by_rank(self) -> bool;

    /// The slot and the kind the chain's view keeps and notes the entry of the
    /// rank `rank` in: the place each run of its set's table of places this
    /// names holds at the rank ([`ChainTables::PLACES`]), [`NO_PLACE`] where
    /// the run places the rank nowhere, and `usize::MAX` where this names no
    /// run or the entry has no rank, each past every slot and kind a view has.
    /// Read entry by entry where the walker keeps it, a load at the run's
    /// start and the rank: nothing of a run is read before the walk, so no
    /// count of the identities the admission states is taken in it
    /// (docs/adr/0225, D7, sixth amendment). A rank is the witness this
    /// admission's judgement made ([`Rank`], [`ChainSiteRule::admit`]), below
    /// the count of identities it states, so the run, which holds a place for
    /// each, is read with no test of the table's bound (docs/adr/0225, D7,
    /// seventh amendment); a rank another admission of the set made places
    /// the entry nowhere.
    fn placed(self, rank: Option<Rank<Self::Tables>>) -> (usize, usize);

    /// Read the body of the entry of the chain at `site` whose identifier
    /// carrier is `carrier`, `entry_of`, which [`ChainSiteRule::admit`] showed
    /// with the rank `rank` and which occupies `entry`, by [`Self::Bodies`], and
    /// show it to `hook` where it looks at it, judged by the set `reader`
    /// carries; a body refused is recorded in `reader` as the entry's refusal
    /// (docs/adr/0199, D4 and D5; docs/adr/0225, D7, amendment of 2026-12-20,
    /// [`body_step`]). An admission whose bodies are `()` reads none.
    fn read_body<'f, H>(
        self,
        reader: &mut SceReader<'f>,
        hook: &mut H,
        entry_of: (ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) where
        Self::Bodies: ChainBodiesShown<'f, H>,
        H: ?Sized;
}

/// What the admission of a chain answers of an entry a walker of the runtime
/// has read ([`ChainAdmit::admit`]): whether the entry is
/// shown to the hook, and the rank of its identity among those the chain's
/// document states ([`ChainAdmit::rank_of`]), by which the walker keeps and
/// notes it ([`Kept`], [`KeptPlaces`]), `None` for an identity it does not
/// state (docs/adr/0225, D2, amendment of 2026-12-17).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryAdmitted {
    /// Whether the entry is shown to the hook.
    pub shown: bool,
    /// The rank of its identity among those the document states, in a build
    /// that leaves the identity out too, where the entry is read past and kept
    /// in no slot.
    pub rank: Option<u32>,
}

mod sealed {
    use super::{ChainBodiesShown, EntryCarriers, HoldsFirst, KeepsOf, Kept};
    use crate::law::Judge;
    use crate::reader::SceReader;
    use crate::records::ChainHook;
    use crate::view::ListWalkWith;

    /// The admissions a rule holds.
    pub trait Sealed {
        /// Whether a read by the document's own set reads the one entry a
        /// chain of this admission nearly always ends with where its site
        /// stands, at an admission that is a constant of the type: of
        /// [`super::SoleLast`] alone.
        const SOLE_LAST: bool = false;

        /// The place of the scan this admission is read at, where it states
        /// one: the scan the rule of its site names ([`super::ChainSiteRule::new`]).
        const SCAN: Option<u16> = None;

        /// The place of the admission in its set's table, [`super::NO_PLACES`]
        /// where it holds none: what a [`super::Rank`] it makes is of.
        fn admission_place(self) -> u16;

        /// The walk of the chain at `rule` for a read by the document's own
        /// set ([`super::ByDocument`], docs/adr/0225, D7, ninth amendment):
        /// the straight read out of line, one instance every site of the
        /// admission it judges by shares (`super::walk_chain_by_document`),
        /// and before it, at a site that reads the chain's one last entry in
        /// place ([`super::SoleLast`]), the read of that entry.
        #[inline(always)]
        fn walk_by_document<'f, W, H, const K: usize>(
            reader: &mut SceReader<'f>,
            hook: &mut H,
            rule: super::ChainSiteRule<Self>,
            keep: &mut Kept<
                '_,
                W::Entry<'f>,
                K,
                impl Judge<W::Entry<'f>>,
                impl HoldsFirst<W::Entry<'f>>,
                KeepsOf<'_, 'f, Self>,
            >,
        ) -> u32
        where
            Self: super::Admits,
            W: ListWalkWith<'f, H, K>,
            W::Entry<'f>: EntryCarriers + Clone,
            H: ChainHook<'f, W::Entry<'f>>,
            <Self as super::Admits>::Bodies: ChainBodiesShown<'f, H>,
        {
            super::walk_chain_by_document::<W, H, <Self as super::Admits>::Walked, K>(
                reader,
                hook,
                rule.walked(),
                keep,
            )
        }
    }
    impl<T> Sealed for super::AdmitsEvery<T> {
        #[inline(always)]
        fn admission_place(self) -> u16 {
            super::NO_PLACES
        }
    }
    impl<T, B> Sealed for super::AdmitsReading<T, B> {
        #[inline(always)]
        fn admission_place(self) -> u16 {
            self.at
        }
    }
    impl<T: super::ChainTables, B: super::ChainBodies, const ADMIT: u16, const SCAN: u16> Sealed
        for super::SoleLast<T, B, ADMIT, SCAN>
    {
        const SOLE_LAST: bool = true;
        const SCAN: Option<u16> = Some(SCAN);

        #[inline(always)]
        fn admission_place(self) -> u16 {
            self.0.admission_place()
        }

        #[inline(always)]
        fn walk_by_document<'f, W, H, const K: usize>(
            reader: &mut SceReader<'f>,
            hook: &mut H,
            rule: super::ChainSiteRule<Self>,
            keep: &mut Kept<
                '_,
                W::Entry<'f>,
                K,
                impl Judge<W::Entry<'f>>,
                impl HoldsFirst<W::Entry<'f>>,
                KeepsOf<'_, 'f, Self>,
            >,
        ) -> u32
        where
            Self: super::Admits,
            W: ListWalkWith<'f, H, K>,
            W::Entry<'f>: EntryCarriers + Clone,
            H: ChainHook<'f, W::Entry<'f>>,
            <Self as super::Admits>::Bodies: ChainBodiesShown<'f, H>,
        {
            match Self::begins(reader) {
                Some(carrier) => {
                    super::read_sole_last::<W, H, Self, K>(reader, hook, rule, carrier, keep)
                }
                None => super::walk_chain_by_document::<W, H, <Self as super::Admits>::Walked, K>(
                    reader,
                    hook,
                    rule.walked(),
                    keep,
                ),
            }
        }
    }
}

/// The rank of a known identity among those the admission at a place of the
/// set's tables `T` states, as that admission's judgement answered it
/// ([`ChainSiteRule::admit`]): a witness that the rank is below their count,
/// so the places a view keeps the entry of each rank in are read by it with no
/// test of their table's bound ([`ChainSiteRule::placed`], docs/adr/0225, D7,
/// seventh amendment). Only the runtime makes one, and only of a rank its
/// admission answered.
pub struct Rank<T> {
    /// The place of the admission that made it in `T`'s table of admissions.
    at: u16,
    /// The rank, below the count of the identities that admission states.
    rank: u32,
    /// The tables the place is in.
    tables: PhantomData<fn() -> T>,
}

impl<T> Rank<T> {
    /// The rank `rank` of the admission at the place `at` of `T`'s table.
    ///
    /// # Safety
    ///
    /// `at` is the place of an admission in `T::ADMITS` and `rank` is below
    /// the count of the identities it states (`ChainAdmit::stated`).
    #[inline(always)]
    pub(crate) const unsafe fn stated_at(at: u16, rank: u32) -> Self {
        Self {
            at,
            rank,
            tables: PhantomData,
        }
    }

    /// The rank, a number below the count of the identities its admission
    /// states.
    #[inline(always)]
    pub const fn get(self) -> u32 {
        self.rank
    }
}

impl<T> Clone for Rank<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for Rank<T> {}

impl<T> PartialEq for Rank<T> {
    fn eq(&self, other: &Self) -> bool {
        (self.at, self.rank) == (other.at, other.rank)
    }
}

impl<T> Eq for Rank<T> {}

impl<T> core::fmt::Debug for Rank<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Rank")
            .field("at", &self.at)
            .field("rank", &self.rank)
            .finish()
    }
}

/// What the admission of a chain's site answers of an entry
/// ([`ChainSiteRule::admit`]): whether it is shown to the hook, and the rank
/// of its identity as the witness its view's places are read by, `None` for
/// an identity the admission does not state or a site that states none.
pub struct SiteAdmitted<T> {
    /// Whether the entry is shown to the hook.
    pub shown: bool,
    /// The rank of its identity ([`Rank`]).
    pub rank: Option<Rank<T>>,
}

// `T` only names the tables a rank's place is in, so these hold for every
// `T`, as they do for `Rank`; a derive would bound `T` itself.
impl<T> Clone for SiteAdmitted<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for SiteAdmitted<T> {}

impl<T> PartialEq for SiteAdmitted<T> {
    fn eq(&self, other: &Self) -> bool {
        self.shown == other.shown && self.rank == other.rank
    }
}

impl<T> Eq for SiteAdmitted<T> {}

impl<T> core::fmt::Debug for SiteAdmitted<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("SiteAdmitted")
            .field("shown", &self.shown)
            .field("rank", &self.rank)
            .finish()
    }
}

/// The scans and the admissions of the chains of a generated set
/// (docs/adr/0225, D1, D3 and D7, fifth amendment): each distinct scan once in
/// one table, and each distinct admission once in another, which the rule of
/// each chain's site names by place ([`ChainSiteRule`], [`AdmitsReading`]),
/// so no rule points at a scan or an admission, and a rule is a pointer to its
/// site and a few numbers. The set's module of shared bodies prints one
/// type of them for the set, and a document generated alone one of its own;
/// each is a type and not a value, so a walk at it reads them as constants.
pub trait ChainTables {
    /// The scans of the set's chains ([`ChainScanTable`]).
    const SCANS: &'static [ChainScanTable];
    /// The admissions of the set's chains that state one ([`ChainAdmit`]).
    const ADMITS: &'static [ChainAdmit];
    /// The places the views of the set's chains keep and note an entry in by
    /// the rank of its identity, each view's run of a slot or a kind for each
    /// rank its chain's admission states ([`ChainAdmit::kept_by_rank`],
    /// [`ChainAdmit::by_rank`]), each run once, which an admission names by
    /// where it starts ([`AdmitsReading::placing`], [`places_of`]).
    const PLACES: &'static [u8];
    /// Whether a chain of the set refuses the value it reserves by its own
    /// document ([`ChainRules::refusing_reserved`]), told from
    /// [`Self::ADMITS`]: a read by the document's own set ([`ByDocument`]) asks
    /// its entries for that value only where one does, so the read of a set no
    /// chain of which does holds no test of it (docs/adr/0199, D2).
    const REFUSES_RESERVED: bool = refuse_reserved(Self::ADMITS);
}

/// Whether one of `admits` refuses the value its chain reserves under a set
/// that leaves it to the chain's document ([`ChainTables::REFUSES_RESERVED`]).
const fn refuse_reserved(admits: &[ChainAdmit]) -> bool {
    let mut at = 0;
    while at < admits.len() {
        if admits[at].reserved_by & ReservedRule::AsStated as u8 != 0 {
            return true;
        }
        at += 1;
    }
    false
}

/// Where an admission names the run of a view that keeps or notes nothing by
/// rank in its set's table of places ([`ChainTables::PLACES`],
/// [`AdmitsReading::placing`]).
pub const NO_PLACES: u16 = u16::MAX;

/// The table of places of a set ([`ChainTables::PLACES`]): `runs`, one after
/// the other, `N` places in all, each run made by the admission it ranks by
/// in a constant ([`ChainAdmit::kept_by_rank`], [`ChainAdmit::by_rank`]), so a
/// run that breaks what those check, or a count of places that is not
/// theirs, does not compile.
pub const fn places_of<const N: usize>(runs: &[&[u8]]) -> [u8; N] {
    let mut places = [NO_PLACE; N];
    let mut at = 0;
    let mut run = 0;
    while run < runs.len() {
        let mut place = 0;
        while place < runs[run].len() {
            assert!(at < N, "a set's table holds every place of its runs");
            places[at] = runs[run][place];
            at += 1;
            place += 1;
        }
        run += 1;
    }
    assert!(at == N, "a set's table holds its runs' places and no other");
    places
}

/// The admission of a chain whose document states none: every entry it reads
/// is shown, none has a rank, and nothing is judged. `T` holds the scan of the
/// chain ([`ChainTables`]).
pub struct AdmitsEvery<T> {
    tables: PhantomData<fn() -> T>,
}

impl<T> AdmitsEvery<T> {
    /// The admission of every entry, of a chain of the set `T`.
    pub const fn new() -> Self {
        Self {
            tables: PhantomData,
        }
    }
}

impl<T> Default for AdmitsEvery<T> {
    fn default() -> Self {
        Self::new()
    }
}

impl<T> Clone for AdmitsEvery<T> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T> Copy for AdmitsEvery<T> {}

impl<T> core::fmt::Debug for AdmitsEvery<T> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AdmitsEvery")
            .field("tables", &core::any::type_name::<T>())
            .finish()
    }
}

impl<T: ChainTables> Admits for AdmitsEvery<T> {
    type Bodies = ();
    type Tables = T;
    type Walked = Self;

    #[inline(always)]
    fn walked(rule: ChainSiteRule<Self>) -> ChainSiteRule<Self> {
        rule
    }

    #[inline(always)]
    fn admission(self) -> Option<&'static ChainAdmit> {
        None
    }

    /// None: an entry admitted by none has no rank.
    #[inline(always)]
    fn places_by_rank(self) -> bool {
        false
    }

    #[inline(always)]
    fn placed(self, _rank: Option<Rank<T>>) -> (usize, usize) {
        (usize::MAX, usize::MAX)
    }

    #[inline(always)]
    fn read_body<'f, H: ?Sized>(
        self,
        _reader: &mut SceReader<'f>,
        _hook: &mut H,
        _entry_of: (ChainSite, u64),
        _rank: Option<u32>,
        _entry: &'f [u8],
    ) where
        Self::Bodies: ChainBodiesShown<'f, H>,
    {
    }
}

/// The admission of a chain whose document states one (docs/adr/0199, D4;
/// docs/adr/0225, D7, amendments of 2026-12-20 and fifth amendment): the
/// chain's [`ChainAdmit`], which judges each entry and holds, as data, where
/// the numbers of the codecs the body of each rank is read by start in `B`'s
/// table ([`ChainAdmit::reading`], [`ChainBodies::NUMBERS`]), and the type
/// `B` that reads each such body by the codec that knows its type once the
/// entry is judged ([`ChainBodies`]): the bodies of the chain's set, one type
/// for every chain of the set that states an admission, whether the chain
/// reads a body or none, and `()` where no chain of the set reads one. A type
/// and not a value besides the admission, so the walker's instance at it
/// calls each body's read by name; numbers in the admission and not a type of
/// the chain's own, so every chain over one entry is walked by one instance of
/// the walker, whatever bodies it reads.
///
/// The walker's body step of an entry ([`body_step`]) is one test of the
/// admission's place where the chain reads no body, and a call of one function
/// out of line where it reads one: [`judge_entry_body`], one for the set,
/// where the hook looks at no body, and [`read_entry_body`], one for the set
/// and the hook, where it looks at one. No body's read is held in place in a
/// walk.
pub struct AdmitsReading<T, B> {
    /// The place of what the chain admits in `T`'s table of admissions,
    /// which holds where the numbers its bodies are read by start in `B`'s
    /// table.
    at: u16,
    /// Where the run of the slot the view keeps the entry of each rank in
    /// starts in `T`'s table of places, [`NO_PLACES`] where it keeps none.
    slot_of: u16,
    /// Where the run of the kind the view notes the entry of each rank as
    /// starts in `T`'s table of places, [`NO_PLACES`] where it notes none.
    kind_of: u16,
    /// The tables of the chain's set and how the bodies of its known
    /// identities are read.
    tables: PhantomData<fn() -> (T, B)>,
}

impl<T: ChainTables, B: ChainBodies> AdmitsReading<T, B> {
    /// The admission at the place `at` of `T`'s table of admissions, the body
    /// of each rank of its known identities read by `B` at the number `B`'s
    /// table holds for the rank, from where the admission holds its numbers
    /// start ([`ChainAdmit::reading`]). Made in the constant of the chain's
    /// rule, so a place past the table, or an admission whose numbers run past
    /// the table of its bodies, does not compile.
    pub const fn new(at: u16) -> Self {
        assert!(
            (at as usize) < T::ADMITS.len(),
            "an admission is one of its set's table"
        );
        let admit = &T::ADMITS[at as usize];
        assert!(
            !admit.reads_bodies() || admit.bodies_at as usize + admit.stated() <= B::NUMBERS.len(),
            "an admission's numbers lie in the table of the bodies it reads by"
        );
        Self {
            at,
            slot_of: NO_PLACES,
            kind_of: NO_PLACES,
            tables: PhantomData,
        }
    }

    /// This admission, its view keeping the entry of each rank in the slot
    /// the run of `T`'s table of places from `slot_of` holds for the rank,
    /// and noting it as the kind the run from `kind_of` holds, each
    /// [`NO_PLACES`] where the view keeps or notes nothing by rank. Made in
    /// the constant of the chain's rule, so a run past the table does not
    /// compile.
    pub const fn placing(self, slot_of: u16, kind_of: u16) -> Self {
        let stated = T::ADMITS[self.at as usize].stated();
        assert!(
            slot_of == NO_PLACES || slot_of as usize + stated <= T::PLACES.len(),
            "a view's slots by rank are a run of its set's table"
        );
        assert!(
            kind_of == NO_PLACES || kind_of as usize + stated <= T::PLACES.len(),
            "a view's kinds by rank are a run of its set's table"
        );
        Self {
            slot_of,
            kind_of,
            ..self
        }
    }
}

impl<T, B> Clone for AdmitsReading<T, B> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, B> Copy for AdmitsReading<T, B> {}

impl<T, B> core::fmt::Debug for AdmitsReading<T, B> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("AdmitsReading")
            .field("at", &self.at)
            .field("slot_of", &self.slot_of)
            .field("kind_of", &self.kind_of)
            .field("tables", &core::any::type_name::<T>())
            .field("bodies", &core::any::type_name::<B>())
            .finish()
    }
}

impl<T: ChainTables, B> Admits for AdmitsReading<T, B> {
    type Bodies = B;
    type Tables = T;
    type Walked = Self;

    #[inline(always)]
    fn walked(rule: ChainSiteRule<Self>) -> ChainSiteRule<Self> {
        rule
    }

    /// The admission at the place this holds: within the table by
    /// [`Self::new`], which made it, so it is read with no test of the
    /// table's bound (docs/adr/0225, D7, seventh amendment).
    #[inline(always)]
    fn admission(self) -> Option<&'static ChainAdmit> {
        let at = usize::from(self.at);
        debug_assert!(at < T::ADMITS.len());
        // SAFETY: `Self::new`, the one maker of this value, whose fields are
        // private, asserts `at` within `T::ADMITS`, and nothing changes `at`
        // afterwards.
        Some(unsafe { T::ADMITS.get_unchecked(at) })
    }

    /// Whether this names a run of `T`'s table of places for the slots or the
    /// kinds of its view.
    #[inline(always)]
    fn places_by_rank(self) -> bool {
        self.slot_of != NO_PLACES || self.kind_of != NO_PLACES
    }

    /// The places each run this names holds at `rank`: within the table for
    /// every rank the admission states, by [`Self::placing`], which made the
    /// runs, so a rank this admission made ([`Rank`]) is read at its run's
    /// start and the rank, with no test of the table's bound. The test that
    /// the rank is this admission's is of two equal values in a walk, which
    /// takes the rank from the rule it hands it back to.
    #[inline(always)]
    fn placed(self, rank: Option<Rank<T>>) -> (usize, usize) {
        let Some(rank) = rank.filter(|rank| rank.at == self.at) else {
            return (usize::MAX, usize::MAX);
        };
        let rank = rank.get() as usize;
        debug_assert!(rank < self.admission().map_or(0, ChainAdmit::stated));
        let at = |from: u16| {
            if from == NO_PLACES {
                return usize::MAX;
            }
            let place = usize::from(from) + rank;
            debug_assert!(place < T::PLACES.len());
            // SAFETY: `Self::placing`, the one maker of a run, whose fields are
            // private, asserts that the run from `from` holds a place for each
            // rank the admission at `self.at` states within `T::PLACES`, and a
            // `Rank` made at `self.at` is below that count (`Rank::stated_at`,
            // whose callers make one of a rank that admission answered).
            usize::from(unsafe { *T::PLACES.get_unchecked(place) })
        };
        (at(self.slot_of), at(self.kind_of))
    }

    /// One test of the admission's place, held in place in the walk, and
    /// where the chain reads a body, one call out of line ([`body_step`]): a
    /// chain that reads none, or a walk at bodies that read none (`()`), calls
    /// nothing.
    #[inline(always)]
    fn read_body<'f, H: ?Sized>(
        self,
        reader: &mut SceReader<'f>,
        hook: &mut H,
        entry_of: (ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) where
        B: ChainBodiesShown<'f, H>,
    {
        if let Some(admit) = self.admission() {
            body_step::<B, H>(admit, reader, hook, entry_of, rank, entry);
        }
    }
}

/// The admission of the chain of a site its build names to read its last entry
/// in place (docs/adr/0225, D7, fifteenth amendment): the chain of the
/// admission at the place `ADMIT` and of the scan at the place `SCAN` of its
/// set's tables, which states one identity and ends on a flag of its entries,
/// so its first byte says whether the frame holds what nearly every frame of a
/// hot path does there, one entry, of that identity, and the last. A read by
/// the document's own set ([`ByDocument`]) reads that entry where the site
/// stands, by one turn of the walk every road takes (`read_entry`), its
/// identity and its rank constants of the site, and its body by the step every
/// road calls. Every other frame, and a build that leaves the identity out, is read by the
/// straight read every site of the admission shares
/// (`walk_chain_by_document`), and a read by a set named at run time
/// ([`BySet`]), or by a hook that names no admission, by the walker every site
/// shares. What it admits, keeps and reads is [`AdmitsReading`]'s of the same
/// place; it says only where one entry is read.
///
/// The two places are constants of the type and not of the rule alone, so that
/// what the entry is told by is a constant (`SoleLast::HEAD`) in every build,
/// whatever the compiler knows of the rule it is handed.
///
/// It is a copy of one entry's read in each function that reads the site by the
/// document's own set, and no loop, so a site has it by this name alone: a
/// chain on a build's hot path whose rule does not name it is read as every
/// other chain is.
pub struct SoleLast<T, B, const ADMIT: u16, const SCAN: u16>(AdmitsReading<T, B>);

/// The first byte of the entry a site reads in place ([`SoleLast`]): the bits
/// of it that tell the entry, those of its identity and the flag that says
/// another entry follows, and what they hold, the identity the chain states
/// and no flag.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct SoleHead {
    bits: u8,
    value: u8,
}

/// The first byte of the one last entry of the chain that admits `admit` and is
/// scanned by `scan`, and `None` in a build that leaves the one identity the
/// chain states out, which has no entry to read so. Evaluated in the constant
/// of the chain's rule, so a chain with no such entry in any build does not
/// compile: one that states several identities or none, that ends with its
/// frame, whose entry starts with another field than its identifier carrier or
/// is told by more than its first byte, or whose one identity holds the flag
/// that says another entry follows.
const fn sole_head(admit: &ChainAdmit, scan: &ChainScanTable) -> Option<SoleHead> {
    let Some(sole) = admit.sole() else {
        panic!("a chain whose last entry its site reads in place states one identity");
    };
    assert!(
        !scan.chain.end.with_frame(),
        "a chain whose last entry its site reads in place ends on a flag of its entries"
    );
    assert!(
        !matches!(scan.chain.depth, Some(0)),
        "a chain whose last entry its site reads in place holds an entry"
    );
    assert!(
        scan.carrier == 0,
        "an entry its site reads in place starts with its identifier carrier"
    );
    let (identity, follows) = (admit.id().in_place(), scan.chain.continues());
    assert!(
        identity != 0 && (identity | follows) <= u8::MAX as u64,
        "an entry its site reads in place is told by its first byte"
    );
    // The identity lies within the first byte, so its shift is below eight.
    let value = sole << admit.id_shift;
    assert!(
        value & follows == 0,
        "the one identity of a chain whose last entry its site reads in place says no other follows"
    );
    if !admit.knows(sole) {
        return None;
    }
    // Each lies within the first byte, as asserted above.
    Some(SoleHead {
        bits: (identity | follows) as u8,
        value: value as u8,
    })
}

impl<T: ChainTables, B: ChainBodies, const ADMIT: u16, const SCAN: u16>
    SoleLast<T, B, ADMIT, SCAN>
{
    /// What the chain admits: the admission at the place `ADMIT`.
    const ADMITTED: &'static ChainAdmit = &T::ADMITS[ADMIT as usize];

    /// The first byte of the entry read in place, `None` in a build that
    /// leaves the identity out ([`sole_head`]).
    const HEAD: Option<SoleHead> = sole_head(Self::ADMITTED, &T::SCANS[SCAN as usize]);

    /// The admission at the place `ADMIT` of `T`'s table, its site reading its
    /// one last entry in place. Made in the constant of the chain's rule, so a
    /// place past a table, and a chain that has no such entry
    /// (`sole_head`), does not compile.
    pub const fn new() -> Self {
        let _told_by = Self::HEAD;
        Self(AdmitsReading::new(ADMIT))
    }

    /// This admission, its view keeping and noting the entry of each rank where
    /// the runs from `slot_of` and `kind_of` hold ([`AdmitsReading::placing`]).
    pub const fn placing(self, slot_of: u16, kind_of: u16) -> Self {
        Self(self.0.placing(slot_of, kind_of))
    }

    /// The identifier carrier of the entry `reader` stands at, where the frame
    /// holds there the one entry this site reads in place, and `None` where it
    /// holds another, or no byte: one comparison of the frame's next byte with
    /// a constant. The carrier is that constant too where the identity and the
    /// flag are the whole byte.
    #[inline(always)]
    fn begins(reader: &SceReader<'_>) -> Option<u64> {
        let head = Self::HEAD?;
        let first = *reader.rest().first()?;
        if first & head.bits != head.value {
            return None;
        }
        Some(u64::from(if head.bits == u8::MAX {
            head.value
        } else {
            first
        }))
    }
}

impl<T: ChainTables, B: ChainBodies, const ADMIT: u16, const SCAN: u16> Default
    for SoleLast<T, B, ADMIT, SCAN>
{
    fn default() -> Self {
        Self::new()
    }
}

impl<T, B, const ADMIT: u16, const SCAN: u16> Clone for SoleLast<T, B, ADMIT, SCAN> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<T, B, const ADMIT: u16, const SCAN: u16> Copy for SoleLast<T, B, ADMIT, SCAN> {}

impl<T, B, const ADMIT: u16, const SCAN: u16> core::fmt::Debug for SoleLast<T, B, ADMIT, SCAN> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_tuple("SoleLast").field(&self.0).finish()
    }
}

impl<T: ChainTables, B: ChainBodies, const ADMIT: u16, const SCAN: u16> Admits
    for SoleLast<T, B, ADMIT, SCAN>
{
    type Bodies = B;
    type Tables = T;
    type Walked = AdmitsReading<T, B>;

    /// The rule of the admission this wraps, so a site that reads an entry in
    /// place is walked out of line by the instance every other site of that
    /// admission shares.
    #[inline(always)]
    fn walked(rule: ChainSiteRule<Self>) -> ChainSiteRule<AdmitsReading<T, B>> {
        rule.admitting(rule.admit.0)
    }

    #[inline(always)]
    fn admission(self) -> Option<&'static ChainAdmit> {
        Some(Self::ADMITTED)
    }

    #[inline(always)]
    fn places_by_rank(self) -> bool {
        self.0.places_by_rank()
    }

    #[inline(always)]
    fn placed(self, rank: Option<Rank<T>>) -> (usize, usize) {
        self.0.placed(rank)
    }

    #[inline(always)]
    fn read_body<'f, H: ?Sized>(
        self,
        reader: &mut SceReader<'f>,
        hook: &mut H,
        entry_of: (ChainSite, u64),
        rank: Option<u32>,
        entry: &'f [u8],
    ) where
        B: ChainBodiesShown<'f, H>,
    {
        self.0.read_body(reader, hook, entry_of, rank, entry);
    }
}

/// The body step of every walker of the runtime (docs/adr/0225, D7, fifth
/// amendment): where the entry of the chain at `entry_of.0` whose identifier
/// carrier is `entry_of.1` was shown by `admit` with the rank `rank` and
/// occupies `entry`, its body is read by `B`, the bodies of the chain's set,
/// and a body refused is recorded in `reader` as the entry's refusal
/// (docs/adr/0199, D4 and D5). A chain whose admission reads no body, or a set
/// whose bodies read none, takes one test here and calls nothing; so does an
/// entry of such a chain whose body no codec reads, an entry of no rank, an
/// observer's, or one whose rank the table of the bodies numbers no codec for
/// where no set may choose one, by a load of that number. An entry whose body
/// a codec reads calls one function out of line: [`read_entry_body`] where the
/// hook looks at a body of the set ([`ChainBodiesShown::SHOWN`]), and else
/// [`judge_entry_body`], which no hook instantiates. A consumer counted the
/// call made for an entry whose identity reads no body, its finding of no
/// codec in the tables done out of line, in every judged entry of its
/// receive path.
///
/// The view's scan ([`walk_chain_with`]), a walker a hook names
/// ([`Admits::read_body`]) and the walker of a table's chain
/// (`TableHook::read_body`) take this one step, the first with what the
/// chain's view keeps its bodies in (`body_step_keeping`) and the others, whose
/// views keep none, with a keep that holds no place.
#[inline(always)]
pub fn body_step<'f, B, H>(
    admit: &ChainAdmit,
    reader: &mut SceReader<'f>,
    hook: &mut H,
    entry_of: (ChainSite, u64),
    rank: Option<u32>,
    entry: &'f [u8],
) where
    B: ChainBodiesShown<'f, H>,
    H: ?Sized,
{
    body_step_keeping::<B, H>(
        admit,
        reader,
        hook,
        entry_of,
        rank,
        entry,
        &mut Default::default(),
    );
}

/// [`body_step`] of the walk of a chain whose view keeps the bodies `keeps`
/// holds a place of as their views (docs/adr/0180, D6, amendment of
/// 2026-12-25): each is kept by the one read of it, out of line, by the
/// function that reads every body of the set, which is handed `keeps`. The
/// step tests nothing of `keeps`, so it is the step of a chain that keeps no
/// body as of one that does.
#[inline(always)]
fn body_step_keeping<'f, B, H>(
    admit: &ChainAdmit,
    reader: &mut SceReader<'f>,
    hook: &mut H,
    entry_of: (ChainSite, u64),
    rank: Option<u32>,
    entry: &'f [u8],
    keeps: &mut <B as ChainBodies>::Keeps<'_, 'f>,
) where
    B: ChainBodiesShown<'f, H>,
    H: ?Sized,
{
    if !<B as ChainBodies>::READS || !admit.reads_bodies() {
        return;
    }
    // An entry no codec reads the body of is answered here, with no call: one
    // with no rank, an observer's, which judges no body, and one whose rank
    // the table of the set's bodies numbers no codec for where no set may
    // choose one, as nearly every entry of a chain is.
    let (Some(rank), Some(set)) = (rank, reader.admission()) else {
        return;
    };
    let chosen_by_set = <B as ChainBodies>::CHOSEN_BY_SETS && !set.bodies.is_empty();
    if !chosen_by_set && !admit.numbers_body::<B>(rank) {
        return;
    }
    let rank = Some(rank);
    if <B as ChainBodiesShown<'f, H>>::SHOWN {
        read_entry_body::<B, H>(admit, reader, hook, entry_of, rank, entry, keeps);
    } else {
        judge_entry_body::<B>(admit, reader, entry_of, rank, entry, keeps);
    }
}

/// The body step of an entry whose hook looks at no body of its set
/// ([`body_step`]): the body found by its admission ([`ChainAdmit::known_body`]),
/// read as a frame of its own by the codec of its number among the bodies of
/// the set ([`ChainBodies::judge`]), judged by what that codec refused and the
/// bytes it left unread, and a body refused recorded in `reader` as the
/// entry's refusal. The finding of the body and of the place `keeps` holds of
/// the entry's identity, the frame and its judgement are held in place here
/// once for every codec, and each codec's arm is the read of its view alone
/// (docs/adr/0225, D7, seventh amendment), into that place where it is one of
/// a view of that codec (docs/adr/0180, D6, amendment of 2026-12-25;
/// docs/adr/0225, D7, eleventh amendment).
///
/// One function for each set's bodies, generic over no walk and no hook, and
/// over no view that keeps a body, whose places are what `keeps` holds:
/// with every body hook of a consumer's empty, a body costs what its
/// validation costs, the read by its codec's walk (docs/adr/0225, D7, fifth
/// amendment). `#[inline(never)]` is load-bearing: held in place, it is a
/// copy in each walk of every chain over each entry codec.
#[inline(never)]
pub fn judge_entry_body<'f, B: ChainBodies>(
    admit: &ChainAdmit,
    reader: &mut SceReader<'_>,
    entry_of: (ChainSite, u64),
    rank: Option<u32>,
    entry: &'f [u8],
    keeps: &mut B::Keeps<'_, 'f>,
) {
    #[cfg(test)]
    crate::calls::note(crate::calls::Body::EntryJudged);
    let Some(known) = admit.known_body::<B>(reader, entry_of, rank, entry) else {
        return;
    };
    let mut place = keeps.place(known.id);
    match judge_body::<B>(&known, known.number, place.as_deref_mut()) {
        Ok(()) => keep_by_document::<B>(&known, place),
        Err(refused) => admit.record_refusal(reader, entry_of.0, known.id, refused),
    }
}

/// The body `known` read as a frame of its own by the codec numbered
/// `number` and judged by what that codec refused and the bytes it left
/// unread, its view read into `place` where that is one of a view of the
/// codec; read by none and judged whole where no codec has the number. The one
/// judgement of it, whatever codec read it. Called where it is judged for
/// its entry ([`judge_entry_body`]) and, of a set that may name another codec
/// than the document's, where it is kept by the document's
/// ([`keep_by_document`]), so an image none of whose sets names one holds it
/// in the first alone.
fn judge_body<'n, 'f: 'n, B: ChainBodies>(
    known: &KnownBody<'f>,
    number: u8,
    place: Option<&mut KeptPlaceOf<'n, 'f, B>>,
) -> Result<(), RefusedFor> {
    let mut part = SceReader::new(known.body);
    if !B::judge(number, &mut part, place) {
        return Ok(());
    }
    body_verdict(&part, known.refuse_unread)
}

/// Keep the body `known`, read whole by the codec its reader's set names,
/// where the chain's view keeps the body of its identity in `place` and the
/// document reads it by another codec, the one whose view the place holds:
/// read into it by that codec, none where it refuses it, a refusal that is no
/// refusal of the entry, so the place holds the view of the last entry's body
/// by the document's codec under every set (docs/adr/0180, D6, amendment of
/// 2026-12-22). It is the one body read twice, by two codecs, and the one
/// refusal of a body that leaves its place none, since the frame it is of is
/// still read; one the set names no codec for was kept by the read that judged
/// it, and bodies no set chooses a codec of ([`ChainBodies::CHOSEN_BY_SETS`])
/// hold nothing of this.
#[inline(always)]
fn keep_by_document<'n, 'f: 'n, B: ChainBodies>(
    known: &KnownBody<'f>,
    place: Option<&mut KeptPlaceOf<'n, 'f, B>>,
) {
    if !B::CHOSEN_BY_SETS || known.number == known.by_document {
        return;
    }
    if let Some(place) = place {
        if judge_body::<B>(known, known.by_document, Some(&mut *place)).is_err() {
            place.leave_none();
        }
    }
}

/// The body step of an entry whose hook looks at a body of its set
/// ([`body_step`]): the body found by its admission ([`ChainAdmit::known_body`])
/// read by the bodies of the set, its view shown to `hook`, and kept in `keeps`
/// where it holds a place of the entry's identity for it
/// ([`ChainBodiesShown::read`]), and a body refused recorded in `reader` as
/// the entry's refusal.
///
/// One function out of line for each set's bodies and each hook that looks at
/// a body, which the walks of every chain of the set call, so no walk holds
/// the `match` on the number in place: a consumer's image measured each walk
/// at about twice its size where they were (docs/adr/0225, D7, amendment of
/// 2026-12-20).
#[inline(never)]
pub fn read_entry_body<'f, B, H>(
    admit: &ChainAdmit,
    reader: &mut SceReader<'f>,
    hook: &mut H,
    entry_of: (ChainSite, u64),
    rank: Option<u32>,
    entry: &'f [u8],
    keeps: &mut <B as ChainBodies>::Keeps<'_, 'f>,
) where
    B: ChainBodiesShown<'f, H>,
    H: ?Sized,
{
    #[cfg(test)]
    crate::calls::note(crate::calls::Body::EntryRead);
    let Some(known) = admit.known_body::<B>(reader, entry_of, rank, entry) else {
        return;
    };
    let mut place = keeps.place(known.id);
    let read = B::read(
        reader,
        hook,
        (entry_of.0, known.id),
        known.number,
        known.body,
        known.refuse_unread,
        place.as_deref_mut(),
    );
    match read {
        Ok(()) => keep_by_document::<B>(&known, place),
        Err(refused) => admit.record_refusal(reader, entry_of.0, known.id, refused),
    }
}

/// Scan the chain whose rule is the type `C` from `reader`, each entry read by
/// the walk `W` with the inputs `keep` holds and shown to `hook`, and answer
/// how many entries a walk of it yields: the scan of a `<sce:tlv-chain>` of a
/// view whose rule is no data [`walk_chain_with`] reads, one function
/// instantiated at each chain's walk and rule (docs/adr/0136).
///
/// Each entry is shown to `hook` right after it is read and before the next
/// is, as the walk decoded it and as the bytes it occupies, at the rule's site
/// (docs/adr/0171), and what the hook refuses is the frame's refusal
/// (docs/adr/0130); the entry's own body reads with the same hook. An entry is
/// counted only where its read and its show were whole: one whose read recorded
/// a refusal is the zeros a total read returns, and the walk, which reads the
/// span again from its first entry, stops at it, so the scan ends there, and a
/// count that held it would be one the walk never reaches. The values the chain
/// carries are rewritten by the walk's own `advance`, as every later walk of
/// the list rewrites them. The guards after the loop are [`read_chain_into`]'s.
///
/// Each entry counted is handed to `keep` as the scan has it ([`Kept`]), which
/// judges it by a law where the list is held to one ([`crate::law::Judging`],
/// docs/adr/0065 §6 R8), and holds the first one and where it ends where the
/// view holds the chain as its first entry and the list after it.
/// A typed rule states no admission, so no entry has a rank and none is kept in
/// a slot.
#[inline(never)]
pub fn walk_chain<'f, W, C, H, const K: usize>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    keep: &mut Kept<'_, W::Entry<'f>, K, impl Judge<W::Entry<'f>>, impl HoldsFirst<W::Entry<'f>>>,
) -> u32
where
    W: ListWalkWith<'f, H, K>,
    W::Entry<'f>: Clone,
    C: ChainScanRule<W::Entry<'f>>,
    H: ChainHook<'f, W::Entry<'f>>,
{
    let start = reader.position();
    let mut count = 0u32;
    let mut chain = RuleScan::ending(C::END, C::DEPTH);
    let mut another = chain.next(reader);
    while another {
        let at = reader.mark();
        // Read into its one place and lent from there, as [`walk_chain_by`]
        // reads an entry.
        let mut entry = <W::Entry<'f>>::default();
        W::read_into_with(reader, &mut entry, &keep.args, hook);
        // A frame refused is left at once, as [`walk_chain_by`] leaves one.
        if reader.failed() {
            return count;
        }
        show_entry(reader, hook, C::SITE, &entry, at);
        if reader.failed() {
            return count;
        }
        count += 1;
        W::advance(&entry, &mut keep.args);
        let more = !C::END.with_frame() && C::follows(&entry);
        let end = reader.position() - start;
        keep.counted(&entry, count, usize::MAX);
        keep.held(entry, end, usize::MAX);
        another = chain.declared(reader, more);
    }
    chain.close(reader);
    count
}

/// The decisions of the read of one chain, made in the loop that reads its
/// entries, by every loop of this runtime (docs/adr/0173 decision 4): whether
/// another entry is read, whether the entry just read declares another, and
/// whether how the chain ended is judged. A scan by a rule as data
/// ([`walk_chain_with`]) reads them of the chain's [`ChainTable`], how it ends,
/// its depth and the bits of its flag, once, where it starts, into the scan's
/// own fields, so no turn of the loop reads the table; a read by a rule that is
/// a type ([`read_chain_into`], [`walk_chain`]) has them as constants and asks
/// its rule for the flag of an entry ([`Self::ending`], [`Self::declared`]).
///
/// Whether another entry is read is held in place in the loop, and its tests of
/// how the chain ends are combined without a branch, so the loop of an instance
/// holds no branch on the rule for the compiler to copy the loop per value of
/// it; how the chain ended is judged once, out of line and generic over
/// nothing, and only where there is anything to judge ([`Self::close`]). What
/// the chain admits is the admission its site's rule holds ([`Admits`]), what
/// it carries is its walk's `advance`, and its count is the instance's, kept
/// where the entry is judged. The walker of a table's chain makes the same
/// decisions by the same code (docs/adr/0180, D4).
///
/// A consumer counted the two calls a turn made of the decisions out of line,
/// each reading the table again, in every chain of its receive path.
pub(crate) struct RuleScan {
    /// How the chain ends.
    end: ChainEnd,
    /// Whether the chain ends with its frame: a byte must remain for another
    /// entry, and no flag is asked.
    with_frame: bool,
    /// The bits of an entry's carrier, where they lie in it, that say another
    /// entry follows; none where the chain ends with its frame, or where its
    /// rule is a type.
    follows: u64,
    /// The chain's depth, `None` where it has none.
    depth: Option<u32>,
    /// The entries the chain's depth still allows, `None` where it has none.
    left: Option<u32>,
    /// Whether the last entry read declares another after it: written by each
    /// turn ([`Self::after`]) and read once, after the last ([`Self::close`]).
    /// A turn that read what the turn before it declared would find it false
    /// before the first entry and, on a chain that ends on a flag, true before
    /// every other, and a compiler that sees that takes the first turn out of
    /// the loop (docs/adr/0225, D7, fourteenth amendment).
    more: bool,
}

impl RuleScan {
    /// The scan of the chain whose rule is `chain`, before its first entry:
    /// what it reads of the rule, read once.
    #[inline(always)]
    pub(crate) fn new(chain: &ChainTable) -> Self {
        Self {
            follows: chain.continues(),
            ..Self::ending(chain.end, chain.depth)
        }
    }

    /// The scan of a chain that ends as `end` at the depth `depth`, before its
    /// first entry, whose rule is a type and says itself whether an entry
    /// declares another ([`Self::declared`]).
    #[inline(always)]
    fn ending(end: ChainEnd, depth: Option<u32>) -> Self {
        Self {
            end,
            with_frame: end.with_frame(),
            follows: 0,
            depth,
            left: depth,
            more: false,
        }
    }

    /// Whether another entry is read: the chain's depth allows it, counted
    /// here, the frame has not failed, and a chain that ends with its frame
    /// has a byte left.
    #[inline(always)]
    pub(crate) fn next(&mut self, reader: &SceReader<'_>) -> bool {
        self.another(reader)
    }

    /// The body of [`Self::next`] and [`Self::after`]: each test taken, and
    /// the answers combined with no branch on how the chain ends.
    #[inline(always)]
    fn another(&mut self, reader: &SceReader<'_>) -> bool {
        let room = !self.with_frame | (reader.remaining() != 0);
        take_one(&mut self.left) & !reader.failed() & room
    }

    /// Note whether the entry whose identifier carrier is `carrier`, the entry
    /// just read, declares another after it, and answer whether another entry
    /// is read: on a chain that ends on a flag only where it does, and then as
    /// [`Self::next`] answers. A chain that ends with its frame notes no flag,
    /// its bits being none.
    #[inline(always)]
    pub(crate) fn after(&mut self, reader: &SceReader<'_>, carrier: u64) -> bool {
        self.declared(reader, carrier & self.follows != 0)
    }

    /// [`Self::after`] where the entry just read declares another as `more`
    /// says, which is false of every entry of a chain that ends with its frame.
    #[inline(always)]
    fn declared(&mut self, reader: &SceReader<'_>, more: bool) -> bool {
        self.more = more;
        let declared = self.with_frame | more;
        declared & self.another(reader)
    }

    /// Judge how the chain ended, where there is anything to judge
    /// ([`close_chain`]): the last entry read declares another, or the chain
    /// ends with its frame at a depth. A chain whose last entry declares none
    /// after it ended whole, and so did one that ends with its frame and has no
    /// depth: they are answered here, with no call. Of a frame that is refused
    /// already there is nothing to judge, since [`SceReader::fail`] keeps the
    /// first refusal, so a walk that is refused leaves without asking.
    ///
    /// The judgement is one function out of line that is handed three values
    /// and not the scan (docs/adr/0173, decision 4, amendment of 2026-12-25), so
    /// no walk keeps its scan in memory for the call it ends with.
    #[inline(always)]
    pub(crate) fn close(self, reader: &mut SceReader<'_>) {
        if self.more | (self.with_frame & self.depth.is_some()) {
            close_by_rule(reader, self.end, self.depth, self.more);
        }
    }
}

/// [`close_chain`], out of line and generic over nothing: one copy for every
/// loop that decides by a [`RuleScan`].
#[inline(never)]
fn close_by_rule(reader: &mut SceReader<'_>, end: ChainEnd, depth: Option<u32>, more: bool) {
    #[cfg(test)]
    crate::calls::note(crate::calls::Body::ChainClosed);
    close_chain(reader, end, depth, more);
}

/// What one site of a chain states apart from every other chain scanned by its
/// rule (docs/adr/0225, D7, fifth amendment): the site its entries are shown
/// to a hook at (docs/adr/0171); the place of the chain's rule as data in the
/// table of the scans of its set, which every chain that states it shares
/// ([`ChainScanTable`], [`ChainTables::SCANS`], docs/adr/0225, D3); and what
/// the chain admits of the entries it reads ([`Admits`]: [`AdmitsReading`] of
/// the place of its [`ChainAdmit`] in the table of the admissions of its set,
/// or [`AdmitsEvery`] where its document states none), with where the runs
/// of the slot and the kind the site's view keeps and notes the entry of each
/// rank in start in the table of the places of its set ([`Admits::placed`],
/// [`AdmitsReading::placing`], [`ChainTables::PLACES`]).
///
/// A value of numbers and of no address, the site's among them, so no constant
/// that holds it is one a position-independent image relocates (docs/adr/0225,
/// D7, sixteenth amendment). A generated codec names it in a
/// constant for each chain its view scans by a table, made by
/// [`ChainSiteRule::new`], and its read hands the walker that value and its
/// keep ([`ChainHook::walk`]): a call is the hook, the reader, the site's rule
/// and the keep. The rule is held in no `static`, and it reaches the walk as
/// the constant it is ([`Admits::walked`]), so an image that hands it by its
/// address holds it once, however many sites hand it. The bodies of the
/// chain's known identities are read by what it admits
/// ([`Admits::Bodies`]): every chain over one entry that states an admission
/// names [`AdmitsReading`] of the bodies of its set, whether it reads a body
/// or none, so the chains over one entry are walked by one instance
/// (docs/adr/0225, D7, amendments of 2026-12-20).
#[derive(Debug, Clone, Copy)]
pub struct ChainSiteRule<A> {
    /// The site the chain's entries are shown to a hook at.
    site: ChainSite,
    /// The place of how the chain ends, its depth and its flag, and the
    /// carrier they are bits of, in the table of the scans of its set.
    scan: u16,
    /// What the chain admits of the entries it reads, and how the bodies of
    /// its known identities are read ([`Admits::Bodies`]).
    admit: A,
}

impl<A: Admits> ChainSiteRule<A> {
    /// That a rule judged by `A` holds no address, asked where [`Self::new`]
    /// makes one, so of every rule a generated codec names: the constants of
    /// a codec's chains are then none a position-independent image relocates
    /// (docs/adr/0225, D7, sixteenth amendment). A type that holds an address
    /// is aligned as one; so is a number of 32 bits where an address is no
    /// wider, so the alignment says it only of a target whose address is.
    const HOLDS_NO_ADDRESS: () = assert!(
        core::mem::size_of::<usize>() <= 4
            || core::mem::align_of::<Self>() < core::mem::align_of::<&'static ()>(),
        "the rule of a chain's site holds no address"
    );

    /// The rule of the chain at `site`, scanned by the scan at the place
    /// `scan` of its set's table and judged by `admit`. Made in a constant,
    /// so a place past the table does not compile.
    pub const fn new(site: ChainSite, scan: u16, admit: A) -> Self {
        let () = Self::HOLDS_NO_ADDRESS;
        assert!(
            (scan as usize) < <A::Tables as ChainTables>::SCANS.len(),
            "a chain's scan is one of its set's table"
        );
        assert!(
            match <A as sealed::Sealed>::SCAN {
                Some(told_by) => told_by == scan,
                None => true,
            },
            "a chain read in place is scanned by the scan its admission names"
        );
        Self { site, scan, admit }
    }

    /// This rule, judged by `admit`, the admission this one's wraps: the rule a
    /// walk out of line is handed for a site read in place, the one rule the
    /// runtime makes of the parts of another ([`Admits::walked`]).
    #[inline(always)]
    fn admitting<O>(self, admit: O) -> ChainSiteRule<O> {
        ChainSiteRule {
            site: self.site,
            scan: self.scan,
            admit,
        }
    }

    /// The site the chain's entries are shown to a hook at, by which a hook
    /// that walks its chains by a walker of its own tells them apart.
    pub const fn site(&self) -> ChainSite {
        self.site
    }

    /// How the chain is scanned: the scan at the place the rule holds, within
    /// the table by [`Self::new`], which made it.
    #[inline(always)]
    pub fn scan(&self) -> Option<&'static ChainScanTable> {
        <A::Tables as ChainTables>::SCANS.get(usize::from(self.scan))
    }

    /// What the chain admits ([`Admits::admission`]), where its document
    /// states it: what a walker a hook names judges each entry by
    /// ([`ChainAdmit::admits`]).
    #[inline(always)]
    pub fn admission(&self) -> Option<&'static ChainAdmit> {
        self.admit.admission()
    }

    /// Whether the site's view keeps or notes an entry by the rank of its
    /// identity at all ([`Admits::places_by_rank`]): what a walker asks once
    /// for each walk, before it hands its keep any entry ([`Kept`]).
    #[inline(always)]
    pub fn places_by_rank(&self) -> bool {
        self.admit.places_by_rank()
    }

    /// The slot and the kind the site's view keeps and notes the entry of the
    /// rank `rank` in ([`Admits::placed`]), by which a walker keeps and notes
    /// what it counts ([`Kept`]): the rank [`Self::admit`] answered.
    #[inline(always)]
    pub fn placed(&self, rank: Option<Rank<A::Tables>>) -> (usize, usize) {
        self.admit.placed(rank)
    }

    /// What the site's admission answers of the entry whose identifier
    /// carrier is `carrier` ([`ChainAdmit::admit`], judged by the set
    /// `reader` carries, `seen` the identities read so far a bit each by
    /// rank): whether it is shown, and the rank of its identity as the witness
    /// [`Self::placed`] reads the view's places by ([`Rank`]). Every entry
    /// is shown with no rank where the site states no admission.
    #[inline(always)]
    pub fn admit(
        &self,
        reader: &mut SceReader<'_>,
        carrier: u64,
        seen: &mut u64,
    ) -> SiteAdmitted<A::Tables> {
        let Some(admission) = self.admission() else {
            return SiteAdmitted {
                shown: true,
                rank: None,
            };
        };
        self.ranked(admission.admit(reader, self.site, carrier, seen))
    }

    /// [`Self::admit`] for a read by the document's own set ([`ByDocument`]),
    /// the judgement held in place ([`ChainAdmit::admit_by_document`]): the
    /// step of the straight read, told whether the entry is the one the rule's
    /// site reads in place ([`SoleLast`]).
    #[inline(always)]
    fn admit_by_document(
        &self,
        reader: &mut SceReader<'_>,
        carrier: u64,
        seen: &mut u64,
    ) -> SiteAdmitted<A::Tables> {
        let Some(admission) = self.admission() else {
            return SiteAdmitted {
                shown: true,
                rank: None,
            };
        };
        let how = (
            <A as sealed::Sealed>::SOLE_LAST,
            <A::Tables as ChainTables>::REFUSES_RESERVED,
        );
        self.ranked(admission.admit_by_document(reader, self.site, carrier, seen, how))
    }

    /// What the site's admission answered of an entry, `admitted`, its rank
    /// the witness [`Self::placed`] reads the view's places by.
    #[inline(always)]
    fn ranked(&self, admitted: EntryAdmitted) -> SiteAdmitted<A::Tables> {
        SiteAdmitted {
            shown: admitted.shown,
            // SAFETY: a rank `ChainAdmit::admit` or
            // `ChainAdmit::admit_by_document` answers is the rank of a known
            // identity among those the admission states, the count of the
            // known identities before it (`ChainAdmit::rank_of_identity`), 0
            // where it states one (`ChainAdmit::rank_held`), so below their
            // count, and the admission is the one at the place `self.admit`
            // names.
            rank: admitted
                .rank
                .map(|rank| unsafe { Rank::stated_at(self.admit.admission_place(), rank) }),
        }
    }

    /// The rule a walk out of line is handed for this chain
    /// ([`Admits::walked`]): this rule itself, whole, but for a site that reads
    /// its last entry in place, whose walk judges by the admission [`SoleLast`]
    /// wraps.
    #[inline(always)]
    pub fn walked(self) -> ChainSiteRule<A::Walked> {
        A::walked(self)
    }

    /// Read the body of the entry whose identifier carrier is `carrier`, which
    /// the chain's admission showed with the rank `rank` and which occupies
    /// `entry`, by the admission's bodies ([`Admits::Bodies`]), and show it to
    /// `hook` before the entry is shown, judged by the set `reader` carries: a
    /// body its codec refuses, or whose
    /// bytes left unread the set refuses, is recorded in `reader` as the
    /// entry's refusal, and the entry is then not shown ([`Admits::read_body`]).
    /// The body step of [`walk_chain_with`], and of a walker a hook names
    /// ([`ChainHook::walk`]), which takes it after [`ChainAdmit::admits`]
    /// where that shows the entry, so that every walker reads a body once.
    #[inline(always)]
    pub fn read_body<'f, H>(
        &self,
        reader: &mut SceReader<'f>,
        hook: &mut H,
        carrier: u64,
        rank: Option<u32>,
        entry: &'f [u8],
    ) where
        A::Bodies: ChainBodiesShown<'f, H>,
        H: ?Sized,
    {
        self.admit
            .read_body(reader, hook, (self.site, carrier), rank, entry);
    }
}

/// Scan the chain whose site's rule is `rule` from `reader`, each entry read
/// by the walk `W` with the inputs `keep` holds and shown to `hook`, and
/// answer how many entries a walk of it yields: the scan of every
/// `<sce:tlv-chain>` of a view whose rule is data, one function for every
/// chain of one entry walk, hook and admission (docs/adr/0173 decision 4), and
/// what [`ChainHook::walk`] does where the hook names no walker of its own and
/// the read names no admission or names a set ([`BySet`], docs/adr/0225, D7).
///
/// It is [`walk_chain`] with the rule read off the table the site's rule
/// points at: each entry answers its identifier carrier ([`EntryCarriers`]),
/// whose range the table names says whether another entry follows, and is
/// shown to `hook` at the rule's site, compared by value as the typed rule's
/// constant is. The site is no part of the table, so chains of one rule share
/// one table and one instance whatever codec and field each is
/// (docs/adr/0225). The values the chain carries are rewritten by the walk's
/// own `advance`, as [`walk_chain`] and every later walk of the list rewrite
/// them, so the scan counts the entries that walk yields.
///
/// Each entry is taken in one order: read; a read that failed ends the chain,
/// its entry the zeros a total read answers, which nothing judges, shows or
/// keeps; judged by what the chain admits, an admission its document states
/// ([`AdmitsReading`]) judging it by the set `reader` carries
/// (docs/adr/0229, D2) before the hook is shown it (docs/adr/0173 decision 5),
/// by the rank it reads the entry's identity at once: an entry of an identity
/// the chain does not know and marked mandatory, or a second entry of a known
/// identity whose repeat it refuses, is the frame's refusal,
/// `CodecError::ChainEntryRefused` recorded in the reader (docs/adr/0128); an
/// entry of an identity it does not know and not marked mandatory is read
/// past, carried and counted as the walk of the list yields it, and not shown;
/// a reader that observes carries no set, so its hook is shown every entry;
/// shown; a refusal of the admission or of the hook ends the chain uncounted;
/// counted; carried; handed to `keep` by its rank, which puts it in its slot
/// and notes where the first entry of each kind a gate asks for stands
/// ([`Kept`]), where the keep does anything with it, which the walk asks once;
/// and the chain ends on the entry's flag or the chain's depth.
///
/// What the rule decides is `RuleScan`'s, read off the rule once and held in
/// the loop with no branch on how the chain ends, the judgement
/// [`ChainAdmit::admit`]'s, one call out of line for each entry, and the read
/// of a body [`body_step`]'s, behind one test of the admission's place and,
/// for an entry whose body no codec reads, one load of its number: an
/// instance is the loop of the entry's read, its carrier, the hook's show and
/// the count, so its size is the walk's and the hook's and no copy of any
/// part of the judgement or a body's read. The bytes an entry occupies are
/// asked once, and whether the frame failed once after each step that may
/// fail it. What is constant over the chain, its site, its carrier's
/// place, its admission and whether the keep keeps anything, is read once;
/// the places of an entry's rank ([`ChainSiteRule::placed`]) once for each
/// entry its keep is handed. The bodies the chain's view keeps as their views
/// are kept by the body step, out of line, which the walk hands where its keep
/// keeps them ([`KeepsOf`]): a borrow of one type for every chain of the
/// admission, which the walk reads nothing of, so a chain that keeps a body
/// and one that keeps none are walked by one instance and by the same steps.
/// The answer is the count alone; where the first entry ends is noted by the
/// keep of a view that holds that entry apart ([`Kept::first_end`]).
#[inline(never)]
pub fn walk_chain_with<'f, W, H, A, const K: usize>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    rule: ChainSiteRule<A>,
    keep: &mut Kept<
        '_,
        W::Entry<'f>,
        K,
        impl Judge<W::Entry<'f>>,
        impl HoldsFirst<W::Entry<'f>>,
        KeepsOf<'_, 'f, A>,
    >,
) -> u32
where
    W: ListWalkWith<'f, H, K>,
    W::Entry<'f>: EntryCarriers + Clone,
    H: ChainHook<'f, W::Entry<'f>>,
    A: Admits,
    A::Bodies: ChainBodiesShown<'f, H>,
{
    walk_chain_by::<W, H, A, BySet, K>(reader, hook, rule, keep)
}

/// The rules the chains of a frame are judged by, named as a type by the
/// caller of its read (docs/adr/0225, D7, ninth amendment): [`ByDocument`],
/// the rules every document states and no set named at run time, and
/// [`BySet`], the set the read names at run time. A read by one
/// ([`crate::codec::SceCursor::read_frame_by`]) shows its hook as a
/// [`JudgedBy`] of it, whose walk of every chain is the admission's own:
/// for [`ByDocument`] the straight read, each entry judged by the document's
/// set held in place, and for [`BySet`] the walker every site shares
/// ([`walk_chain_with`]), each entry judged by the set the reader carries,
/// one call out of line ([`ChainAdmit::admit`]). The choice is the type's, so no walk tests the
/// set at run time: an image whose every read names [`ByDocument`] holds no
/// instance of the walker and no judgement of a set, and one whose reads
/// name [`BySet`] holds no straight read. A build names one, which a `cfg`
/// of its own may choose. Sealed: these two are the admissions of a read.
pub trait Admission: judging::Judging + Copy {
    /// The set a read by this admission judges by: [`AdmissionSet::DOCUMENT`]
    /// for [`ByDocument`], whose type holds no other, and the one a
    /// [`BySet`] holds.
    fn set(self) -> &'static AdmissionSet;
}

/// The admission of a read judged by the rules every document states
/// ([`AdmissionSet::DOCUMENT`]) and by no set named at run time
/// ([`Admission`]). It holds no set, so a read by it handed one does not
/// compile:
///
/// ```compile_fail,E0618
/// use sce_forge_runtime::codec::{AdmissionSet, ByDocument, SceCursor};
///
/// let mut cursor = SceCursor::new(&[0x00]);
/// let _ = cursor.read_frame_by(ByDocument(&AdmissionSet::DOCUMENT), &mut (), |_, _| ());
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ByDocument;

/// The admission of a read judged by the set it holds, named at run time
/// ([`Admission`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BySet(pub &'static AdmissionSet);

impl Admission for ByDocument {
    #[inline(always)]
    fn set(self) -> &'static AdmissionSet {
        &AdmissionSet::DOCUMENT
    }
}

impl Admission for BySet {
    #[inline(always)]
    fn set(self) -> &'static AdmissionSet {
        self.0
    }
}

mod judging {
    use super::{
        Admits, ChainBodiesShown, ChainSiteRule, EntryCarriers, HoldsFirst, KeepsOf, Kept,
        SiteAdmitted,
    };
    use crate::law::Judge;
    use crate::reader::SceReader;
    use crate::records::ChainHook;
    use crate::view::ListWalkWith;

    /// How a read by an admission ([`super::Admission`]) judges an entry and
    /// walks a chain.
    pub trait Judging {
        /// What the admission of the site of `rule` answers of the entry whose
        /// identifier carrier is `carrier`, `seen` the identities read so far
        /// a bit each by rank ([`ChainSiteRule::admit`]).
        fn admit<A: Admits>(
            rule: &ChainSiteRule<A>,
            reader: &mut SceReader<'_>,
            carrier: u64,
            seen: &mut u64,
        ) -> SiteAdmitted<A::Tables>;

        /// The walk of the chain at `rule` ([`crate::records::ChainHook::walk`]).
        fn walk<'f, W, H, A, const K: usize>(
            reader: &mut SceReader<'f>,
            hook: &mut H,
            rule: ChainSiteRule<A>,
            keep: &mut Kept<
                '_,
                W::Entry<'f>,
                K,
                impl Judge<W::Entry<'f>>,
                impl HoldsFirst<W::Entry<'f>>,
                KeepsOf<'_, 'f, A>,
            >,
        ) -> u32
        where
            W: ListWalkWith<'f, H, K>,
            W::Entry<'f>: EntryCarriers + Clone,
            H: ChainHook<'f, W::Entry<'f>>,
            A: Admits,
            A::Bodies: ChainBodiesShown<'f, H>;
    }
}

impl judging::Judging for ByDocument {
    #[inline(always)]
    fn admit<A: Admits>(
        rule: &ChainSiteRule<A>,
        reader: &mut SceReader<'_>,
        carrier: u64,
        seen: &mut u64,
    ) -> SiteAdmitted<A::Tables> {
        rule.admit_by_document(reader, carrier, seen)
    }

    /// The straight read, the one instance out of line every site of the rule's
    /// admission shares (`walk_chain_by_document`), and before it the read of
    /// the chain's last entry at a site that reads that in place
    /// ([`SoleLast`]), by what the site's admission is
    /// (`sealed::Sealed::walk_by_document`).
    #[inline(always)]
    fn walk<'f, W, H, A, const K: usize>(
        reader: &mut SceReader<'f>,
        hook: &mut H,
        rule: ChainSiteRule<A>,
        keep: &mut Kept<
            '_,
            W::Entry<'f>,
            K,
            impl Judge<W::Entry<'f>>,
            impl HoldsFirst<W::Entry<'f>>,
            KeepsOf<'_, 'f, A>,
        >,
    ) -> u32
    where
        W: ListWalkWith<'f, H, K>,
        W::Entry<'f>: EntryCarriers + Clone,
        H: ChainHook<'f, W::Entry<'f>>,
        A: Admits,
        A::Bodies: ChainBodiesShown<'f, H>,
    {
        <A as sealed::Sealed>::walk_by_document::<W, H, K>(reader, hook, rule, keep)
    }
}

impl judging::Judging for BySet {
    #[inline(always)]
    fn admit<A: Admits>(
        rule: &ChainSiteRule<A>,
        reader: &mut SceReader<'_>,
        carrier: u64,
        seen: &mut u64,
    ) -> SiteAdmitted<A::Tables> {
        rule.admit(reader, carrier, seen)
    }

    /// The walker every site of the rule's admission shares, a site that reads
    /// its last entry in place as any other ([`Admits::walked`]).
    #[inline(always)]
    fn walk<'f, W, H, A, const K: usize>(
        reader: &mut SceReader<'f>,
        hook: &mut H,
        rule: ChainSiteRule<A>,
        keep: &mut Kept<
            '_,
            W::Entry<'f>,
            K,
            impl Judge<W::Entry<'f>>,
            impl HoldsFirst<W::Entry<'f>>,
            KeepsOf<'_, 'f, A>,
        >,
    ) -> u32
    where
        W: ListWalkWith<'f, H, K>,
        W::Entry<'f>: EntryCarriers + Clone,
        H: ChainHook<'f, W::Entry<'f>>,
        A: Admits,
        A::Bodies: ChainBodiesShown<'f, H>,
    {
        walk_chain_with::<W, H, A::Walked, K>(reader, hook, rule.walked(), keep)
    }
}

/// The hook `H` of a read whose chains are judged by the admission `S`
/// ([`Admission`]), as a read by it shows the hook: each entry and each body is
/// shown to `H` as `H` is shown it, and each chain is walked by `S`'s walk,
/// not by one `H` names ([`ChainHook::walk`]). Only a read by an admission
/// makes one, of one frame ([`crate::codec::SceCursor::read_frame_by`]) or of
/// what is read from a cursor ([`crate::codec::SceCursor::judged_by`]), and
/// what it reads is judged by the set `S` states.
pub struct JudgedBy<'h, S, H: ?Sized> {
    hook: &'h mut H,
    admission: PhantomData<S>,
}

impl<'h, S: Admission, H: ?Sized> JudgedBy<'h, S, H> {
    /// `hook`, shown a read by `S`.
    #[inline(always)]
    pub(crate) fn of(hook: &'h mut H) -> Self {
        Self {
            hook,
            admission: PhantomData,
        }
    }

    /// The hook the read shows each entry and each body to.
    #[inline(always)]
    pub fn hook(&mut self) -> &mut H {
        self.hook
    }
}

impl<'f, E: ?Sized, S: Admission, H: ?Sized + ChainHook<'f, E>> ChainHook<'f, E>
    for JudgedBy<'_, S, H>
{
    #[inline(always)]
    fn entry(&mut self, site: ChainSite, entry: &E, bytes: &'f [u8]) -> Result<(), EntryRefused> {
        self.hook.entry(site, entry, bytes)
    }

    #[inline(always)]
    fn walk<W, A, const K: usize>(
        &mut self,
        reader: &mut SceReader<'f>,
        rule: ChainSiteRule<A>,
        keep: &mut Kept<'_, E, K, impl Judge<E>, impl HoldsFirst<E>, KeepsOf<'_, 'f, A>>,
    ) -> u32
    where
        Self: Sized,
        E: Sized + Clone + EntryCarriers,
        W: ListWalkWith<'f, Self, K> + ListWalk<K, Entry<'f> = E>,
        A: Admits,
        A::Bodies: ChainBodiesShown<'f, Self>,
    {
        <S as judging::Judging>::walk::<W, Self, A, K>(reader, self, rule, keep)
    }
}

impl<'f, B: ?Sized, S, H: ?Sized + BodyHook<'f, B>> BodyHook<'f, B> for JudgedBy<'_, S, H> {
    const SHOWS: bool = H::SHOWS;

    #[inline(always)]
    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        body: &B,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        self.hook.body(site, id, body, bytes)
    }
}

/// The straight read of the chain at `rule` for a read by the document's own
/// set ([`ByDocument`]) at every site, on a build's hot path or off it, of
/// every frame but the one a site reads in place ([`SoleLast`]): the loop of
/// [`walk_chain_with`], each entry judged by that set held in place
/// (`ChainAdmit::admit_by_document`), one instance out of line that every
/// site of the rule's admission shares, as the walker is. The straight
/// read is the walker specialized to that set, not a second walker: each
/// entry is read, judged, its body read once by the body step out of line
/// where a codec reads it, shown, counted, carried and kept in the walker's
/// order, so it answers what the walker answers of every frame, the count,
/// the verdict and the refusal, and keeps what it keeps. Of two entries of
/// one identity the last is kept where the document lets it repeat, and the
/// second is refused where it refuses a repeat, as the walker does.
#[inline(never)]
fn walk_chain_by_document<'f, W, H, A, const K: usize>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    rule: ChainSiteRule<A>,
    keep: &mut Kept<
        '_,
        W::Entry<'f>,
        K,
        impl Judge<W::Entry<'f>>,
        impl HoldsFirst<W::Entry<'f>>,
        KeepsOf<'_, 'f, A>,
    >,
) -> u32
where
    W: ListWalkWith<'f, H, K>,
    W::Entry<'f>: EntryCarriers + Clone,
    H: ChainHook<'f, W::Entry<'f>>,
    A: Admits,
    A::Bodies: ChainBodiesShown<'f, H>,
{
    walk_chain_by::<W, H, A, ByDocument, K>(reader, hook, rule, keep)
}

/// The loop of [`walk_chain_with`] and of the straight read
/// ([`walk_chain_by_document`]), one text: each entry judged by what the
/// admission of the read `S` judges by ([`judging::Judging::admit`]), the
/// set the reader carries by one call out of line for [`BySet`] and the
/// document's own set held in place for [`ByDocument`].
#[inline(always)]
fn walk_chain_by<'f, W, H, A, S, const K: usize>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    rule: ChainSiteRule<A>,
    keep: &mut Kept<
        '_,
        W::Entry<'f>,
        K,
        impl Judge<W::Entry<'f>>,
        impl HoldsFirst<W::Entry<'f>>,
        KeepsOf<'_, 'f, A>,
    >,
) -> u32
where
    W: ListWalkWith<'f, H, K>,
    W::Entry<'f>: EntryCarriers + Clone,
    H: ChainHook<'f, W::Entry<'f>>,
    A: Admits,
    A::Bodies: ChainBodiesShown<'f, H>,
    S: judging::Judging,
{
    // A rule's scan lies in its set's table by `ChainSiteRule::new`; a rule
    // with none would read nothing of the chain.
    let Some(scan) = rule.scan() else {
        return 0;
    };
    debug_assert_eq!(
        usize::from(scan.chain.args),
        K,
        "a chain's rule hands its entries the inputs its walk reads them with"
    );
    let walk = WalkOfChain::of(rule, scan.carrier, keep, reader);
    let mut count = 0u32;
    // The identities whose repeat the document refuses that the walk has
    // read, a bit each by rank.
    let mut seen = 0u64;
    let mut chain = RuleScan::new(&scan.chain);
    let mut another = chain.next(reader);
    while another {
        // A frame refused has its verdict, and how its chain ended cannot move
        // it (`RuleScan::close`): the turn that finds one leaves the walk
        // there, and not by the end of the loop, so no turn reads what the turn
        // before it declared (docs/adr/0225, D7, fourteenth amendment).
        let Some(carrier) =
            read_entry::<W, H, A, S, K>(reader, hook, &walk, keep, &mut seen, (count + 1, None))
        else {
            return count;
        };
        count += 1;
        another = chain.after(reader, carrier);
    }
    chain.close(reader);
    count
}

/// What is constant over the walk of one chain, read once before its first
/// entry ([`walk_chain_by`], [`read_sole_last`]) and lent to the read of each
/// ([`read_entry`]).
struct WalkOfChain<A> {
    /// The rule of the chain's site.
    rule: ChainSiteRule<A>,
    /// The place of the entry's identifier carrier among its codec's fields.
    place: u8,
    /// What the chain admits, where its document states it.
    admission: Option<&'static ChainAdmit>,
    /// Whether the keep does anything with an entry at all.
    keeps: bool,
    /// Where the chain starts in the reader's input.
    start: usize,
}

impl<A: Admits> WalkOfChain<A> {
    /// What is constant over the walk of the chain at `rule`, whose entries
    /// hold their identifier carrier at the place `place`, from where `reader`
    /// stands, before its first entry, handed to `keep`: the carrier's place,
    /// what the chain admits, read off its set's table once (each entry is
    /// judged by it where the chain states it, and shown where it states none),
    /// and whether the view keeps anything at all. The places of a rank are
    /// read where an entry of it is kept.
    #[inline(always)]
    fn of<E: Clone, const K: usize, J: Judge<E>, F: HoldsFirst<E>, B>(
        rule: ChainSiteRule<A>,
        place: u8,
        keep: &Kept<'_, E, K, J, F, B>,
        reader: &SceReader<'_>,
    ) -> Self {
        debug_assert!(
            (0..rule.admission().map_or(0, ChainAdmit::stated)).all(|rank| {
                // SAFETY: `rank` is below the count the admission at the rule's
                // place states.
                let rank = u32::try_from(rank)
                    .ok()
                    .map(|rank| unsafe { Rank::stated_at(rule.admit.admission_place(), rank) });
                let (slot, kind) = rule.placed(rank);
                let within = |place: usize, places: usize| {
                    place == usize::MAX || place == usize::from(NO_PLACE) || place < places
                };
                within(slot, keep.slots.len()) && within(kind, keep.first.len())
            }),
            "a kept identity's slot is one of the view's slots, and a noted one's kind one of its \
             kinds"
        );
        Self {
            place,
            admission: rule.admission(),
            keeps: keep.keeps(rule.places_by_rank()),
            start: reader.position(),
            rule,
        }
    }
}

/// The read of a chain by the document's own set at a site that reads its one
/// last entry in place ([`SoleLast`]), of a frame whose next byte is that
/// entry's identifier carrier, `carrier` (`SoleLast::begins`): the one turn
/// of the walk (`read_entry`), after which the chain has ended, since the
/// entry declares none after it and the chain ends on that flag, so there is no
/// loop and nothing to judge of how it ended. It answers how many entries the
/// walk of it yields: one, or none where the frame is refused at it.
#[inline(always)]
fn read_sole_last<'f, W, H, A, const K: usize>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    rule: ChainSiteRule<A>,
    carrier: u64,
    keep: &mut Kept<
        '_,
        W::Entry<'f>,
        K,
        impl Judge<W::Entry<'f>>,
        impl HoldsFirst<W::Entry<'f>>,
        KeepsOf<'_, 'f, A>,
    >,
) -> u32
where
    W: ListWalkWith<'f, H, K>,
    W::Entry<'f>: EntryCarriers + Clone,
    H: ChainHook<'f, W::Entry<'f>>,
    A: Admits,
    A::Bodies: ChainBodiesShown<'f, H>,
{
    debug_assert!(
        rule.scan()
            .is_some_and(|scan| usize::from(scan.chain.args) == K && scan.carrier == 0),
        "an entry read in place starts with its carrier and is read with the inputs of its walk"
    );
    let walk = WalkOfChain::of(rule, 0, keep, reader);
    let read = read_entry::<W, H, A, ByDocument, K>(
        reader,
        hook,
        &walk,
        keep,
        &mut 0u64,
        (1, Some(carrier)),
    );
    u32::from(read.is_some())
}

/// One turn of a walk of the chain `walk` is of, the one text of every
/// straight read and of the walker ([`walk_chain_by`]) and of an entry read
/// where its site stands ([`read_sole_last`]): the `nth` entry the walk counts
/// is read, judged as `S` judges, its body read, shown, its values carried,
/// and noted and kept. Its identifier carrier where the frame holds the entry,
/// and `None` where the frame is refused at it, which counts and keeps none.
///
/// `carrier` is that carrier where the walk knows it before the entry is read,
/// as a site that read the entry's first byte does, which the compiler then
/// folds the judgement at; elsewhere it is asked of the entry read.
///
/// Where the entry is the one its site reads in place
/// ([`sealed::Sealed::SOLE_LAST`]), it is read by the walk's read in place
/// ([`ListWalkWith::read_into_in_place`]); elsewhere by the read of the walk's
/// scan. Its body is read by the step every walk shares
/// ([`body_step_keeping`]), wherever the entry is: the codec's read, its
/// verdict and the keep of its view stand once in an image, out of line
/// (docs/adr/0225, D7, fifteenth amendment, amended 2026-12-27).
#[inline(always)]
fn read_entry<'f, W, H, A, S, const K: usize>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    walk: &WalkOfChain<A>,
    keep: &mut Kept<
        '_,
        W::Entry<'f>,
        K,
        impl Judge<W::Entry<'f>>,
        impl HoldsFirst<W::Entry<'f>>,
        KeepsOf<'_, 'f, A>,
    >,
    seen: &mut u64,
    (nth, carrier): (u32, Option<u64>),
) -> Option<u64>
where
    W: ListWalkWith<'f, H, K>,
    W::Entry<'f>: EntryCarriers + Clone,
    H: ChainHook<'f, W::Entry<'f>>,
    A: Admits,
    A::Bodies: ChainBodiesShown<'f, H>,
    S: judging::Judging,
{
    let WalkOfChain {
        rule,
        place,
        admission,
        keeps,
        start,
    } = walk;
    let site = rule.site;
    let at = reader.mark();
    // The entry is read into the one place the walk has for it and lent from
    // there to all that looks at it, the judgement, the hook, the carried
    // values and the keep's judge: none of them takes it, so no step copies it.
    // What the view holds of it is moved there last (`Kept::held`,
    // docs/adr/0227, amendment of 2026-12-26).
    let mut entry = <W::Entry<'f>>::default();
    if <A as sealed::Sealed>::SOLE_LAST {
        W::read_into_in_place(reader, &mut entry, &keep.args, hook);
    } else {
        W::read_into_with(reader, &mut entry, &keep.args, hook);
    }
    if reader.failed() {
        return None;
    }
    let carrier = match carrier {
        Some(carrier) => {
            debug_assert_eq!(
                carrier,
                entry.carrier(*place),
                "an entry's carrier is the byte its site read it by"
            );
            carrier
        }
        None => entry.carrier(*place),
    };
    let admitted = S::admit(rule, reader, carrier, seen);
    if admitted.shown {
        // An entry shown was read whole and not refused, so the frame has not
        // failed: the bytes it occupies are asked once, for its body and its
        // show, and the frame is asked again only where a body was read.
        let bytes = reader.since(at);
        if let Some(admit) = admission {
            let (entry_of, rank) = ((site, carrier), admitted.rank.map(Rank::get));
            body_step_keeping::<A::Bodies, H>(
                admit,
                reader,
                hook,
                entry_of,
                rank,
                bytes,
                &mut keep.bodies,
            );
            if reader.failed() {
                return None;
            }
        }
        if let Err(refused) = hook.entry(site, &entry, bytes) {
            reader.fail(refused.into());
            return None;
        }
    } else if reader.failed() {
        return None;
    }
    W::advance(&entry, &mut keep.args);
    if *keeps {
        let end = reader.position() - start;
        let (slot, kind) = rule.placed(admitted.rank);
        keep.counted(&entry, nth, kind);
        keep.held(entry, end, slot);
    }
    Some(carrier)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::NoKinds;
    use crate::records::EntryRefused;
    use crate::view::{ListView, ListWalk};

    /// An entry of one byte, and one more where its low bit is set; its high
    /// bit is the flag that says another entry follows.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    struct Entry {
        head: u8,
        extra: Option<u8>,
        /// The value the chain carried into this entry.
        carried: u8,
    }

    fn read_entry(r: &mut SceReader<'_>, a: &[u8; 1]) -> Entry {
        let head = r.take_array::<1>()[0];
        let extra = if head & 1 == 1 {
            Some(r.take_array::<1>()[0])
        } else {
            None
        };
        Entry {
            head,
            extra,
            carried: a[0],
        }
    }

    fn follows(e: &Entry) -> bool {
        e.head & 0x80 != 0
    }

    /// The next entry is handed whether this one's second bit was set.
    fn carry_second_bit(e: &Entry, a: &mut [u8; 1]) {
        a[0] = u8::from(e.head & 0x02 != 0);
    }

    /// A rule of a chain of [`Entry`] that ends as `$end` at the depth
    /// `$depth`, its entries read by [`read_entry`] and its flag [`follows`],
    /// for the eager read and the scan alike, as a generated codec declares one
    /// for each chain. A chain that ends with its frame has the flag too, which
    /// the routines ask of no entry of it.
    macro_rules! rule {
        ($name:ident, $end:expr, $depth:expr) => {
            struct $name;

            impl ChainEnds for $name {
                const END: ChainEnd = $end;
                const DEPTH: Option<u32> = $depth;
            }

            impl<'f> ChainRule<'f, Entry, 1> for $name {
                type Kinds = NoKinds;

                fn read(r: &mut SceReader<'f>, a: &[u8; 1]) -> Entry {
                    read_entry(r, a)
                }

                fn follows(e: &Entry) -> bool {
                    follows(e)
                }
            }

            impl ChainScanRule<Entry> for $name {
                const SITE: ChainSite = SITE;

                fn follows(e: &Entry) -> bool {
                    follows(e)
                }
            }
        };
    }

    rule!(FrameAt4, ChainEnd::Frame, Some(4));
    rule!(FrameAt2, ChainEnd::Frame, Some(2));
    rule!(FrameAny, ChainEnd::Frame, None);
    rule!(FlagAt4, ChainEnd::Flag, Some(4));
    rule!(FlagAt2, ChainEnd::Flag, Some(2));
    rule!(FlagAny, ChainEnd::Flag, None);

    type List = crate::storage::BoundedList<Entry, 4, sce_portable_bytes::Inline>;

    /// The list a chain was read into, the reader's verdict and what the
    /// routine answered.
    type Read = (List, Result<(), CodecError>, Result<(), CodecError>);

    fn read_all<C: ChainRule<'static, Entry, 1>>(bytes: &'static [u8]) -> Read {
        let mut r = SceReader::new(bytes);
        let mut list = List::new();
        let answer = read_chain_into::<C, _, 1>(&mut r, &mut list, [0], &mut []);
        (list, r.verdict(), answer)
    }

    fn heads(list: &List) -> heapless::Vec<u8, 4> {
        list.iter().map(|e| e.head).collect()
    }

    #[test]
    fn a_chain_to_the_end_of_its_frame_reads_every_entry() {
        let (list, verdict, answer) = read_all::<FrameAt4>(&[2, 3, 9, 4]);
        assert_eq!(heads(&list), [2, 3, 4]);
        assert_eq!(list[1].extra, Some(9));
        assert_eq!((verdict, answer), (Ok(()), Ok(())));
        let (list, verdict, _) = read_all::<FrameAt4>(&[]);
        assert!(list.is_empty());
        assert_eq!(verdict, Ok(()));
    }

    #[test]
    fn a_chain_that_ends_with_its_frame_reads_on_past_an_entry_whose_flag_is_clear() {
        // Every entry's flag is clear, and each is read all the same: the end
        // of the chain is its frame's, not an entry's.
        let (list, verdict, _) = read_all::<FrameAny>(&[0x02, 0x04, 0x06]);
        assert_eq!(heads(&list), [0x02, 0x04, 0x06]);
        assert_eq!(verdict, Ok(()));
        let mut r = SceReader::new(&[0x02, 0x04, 0x06]);
        assert_eq!(
            walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut (), &mut scan()),
            3
        );
        assert_eq!(r.verdict(), Ok(()));
    }

    #[test]
    fn a_byte_past_the_depth_of_a_chain_that_owns_its_frame_is_too_many() {
        let (list, verdict, _) = read_all::<FrameAt2>(&[2, 4, 6]);
        assert_eq!(heads(&list), [2, 4]);
        assert_eq!(verdict, Err(CodecError::TooManyElements));
        // With no depth the chain reads to the end of its frame.
        let (list, verdict, _) = read_all::<FrameAny>(&[2, 4, 6]);
        assert_eq!(heads(&list), [2, 4, 6]);
        assert_eq!(verdict, Ok(()));
    }

    #[test]
    fn a_chain_closed_by_a_flag_ends_after_the_entry_whose_flag_is_clear() {
        let (list, verdict, _) = read_all::<FlagAt4>(&[0x82, 0x04, 0x06]);
        assert_eq!(heads(&list), [0x82, 0x04]);
        assert_eq!(verdict, Ok(()));
    }

    #[test]
    fn a_chain_closed_by_a_flag_is_short_or_too_long_where_its_last_flag_is_set() {
        // The frame ends after an entry that says another follows.
        let (_, verdict, _) = read_all::<FlagAt4>(&[0x82]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
        let (_, verdict, _) = read_all::<FlagAny>(&[0x82]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
        // The depth is reached with another entry announced and bytes left.
        let (list, verdict, _) = read_all::<FlagAt2>(&[0x82, 0x84, 0x06]);
        assert_eq!(heads(&list), [0x82, 0x84]);
        assert_eq!(verdict, Err(CodecError::TooManyElements));
        // A chain with no depth has no entry past it, and reads on to the flag.
        let (list, verdict, _) = read_all::<FlagAny>(&[0x82, 0x84, 0x06]);
        assert_eq!(heads(&list), [0x82, 0x84, 0x06]);
        assert_eq!(verdict, Ok(()));
        // An empty frame is short: the chain is one entry or more.
        let (_, verdict, _) = read_all::<FlagAt4>(&[]);
        assert_eq!(verdict, Err(CodecError::NeedMoreBytes));
    }

    /// How many entries [`Counted`] has read.
    static READS: core::sync::atomic::AtomicUsize = core::sync::atomic::AtomicUsize::new(0);

    /// [`FlagAny`], counting the entries it reads.
    struct Counted;

    impl ChainEnds for Counted {
        const END: ChainEnd = ChainEnd::Flag;
        const DEPTH: Option<u32> = None;
    }

    impl<'f> ChainRule<'f, Entry, 1> for Counted {
        type Kinds = NoKinds;

        fn read(r: &mut SceReader<'f>, a: &[u8; 1]) -> Entry {
            READS.fetch_add(1, core::sync::atomic::Ordering::SeqCst);
            read_entry(r, a)
        }

        fn follows(e: &Entry) -> bool {
            follows(e)
        }
    }

    #[test]
    fn an_entry_whose_read_is_refused_ends_the_loop() {
        // The entry announces another and asks for a byte the frame does not
        // have: its read is refused, and the loop reads nothing after it.
        READS.store(0, core::sync::atomic::Ordering::SeqCst);
        let (_, verdict, answer) = read_all::<Counted>(&[0x83]);
        assert_eq!((verdict, answer), (Err(CodecError::NeedMoreBytes), Ok(())));
        assert_eq!(READS.load(core::sync::atomic::Ordering::SeqCst), 1);
    }

    /// [`FrameAny`], carrying each entry's second bit to the next.
    struct Carried;

    impl ChainEnds for Carried {
        const END: ChainEnd = ChainEnd::Frame;
        const DEPTH: Option<u32> = None;
    }

    impl<'f> ChainRule<'f, Entry, 1> for Carried {
        type Kinds = NoKinds;

        fn read(r: &mut SceReader<'f>, a: &[u8; 1]) -> Entry {
            read_entry(r, a)
        }

        fn carry(e: &Entry, a: &mut [u8; 1]) {
            carry_second_bit(e, a);
        }
    }

    #[test]
    fn a_chain_carries_a_value_from_each_entry_to_the_next() {
        let (list, verdict, _) = read_all::<Carried>(&[2, 4, 6]);
        assert_eq!(verdict, Ok(()));
        let carried: heapless::Vec<u8, 4> = list.iter().map(|e| e.carried).collect();
        // The first entry is handed the start, 0; then each entry's second bit.
        assert_eq!(carried, [0, 1, 0]);
    }

    #[test]
    fn a_chain_starts_from_the_inputs_its_call_hands_it() {
        // What the parent hands every entry is the call's, not the rule's.
        let mut r = SceReader::new(&[2, 4]);
        let mut list = List::new();
        let answer = read_chain_into::<FrameAny, _, 1>(&mut r, &mut list, [7], &mut []);
        assert_eq!((r.verdict(), answer), (Ok(()), Ok(())));
        let carried: heapless::Vec<u8, 4> = list.iter().map(|e| e.carried).collect();
        assert_eq!(carried, [7, 7]);
    }

    #[test]
    fn a_chain_past_its_list_reads_on_and_answers_its_capacity_once_read_whole() {
        let mut r = SceReader::new(&[2, 4, 6]);
        let mut list = crate::storage::BoundedList::<Entry, 1, sce_portable_bytes::Inline>::new();
        let answer = read_chain_into::<FrameAny, _, 1>(&mut r, &mut list, [0], &mut []);
        assert_eq!(answer, Err(CodecError::CapacityExceeded));
        // The frame is well formed and read to its end; the list holds what it can.
        assert_eq!(r.verdict(), Ok(()));
        assert_eq!(r.remaining(), 0);
        assert_eq!(list.len(), 1);
    }

    /// The kinds the gates on [`Kinded`] ask for: an entry whose head is 4, and
    /// one that says another follows.
    struct FourOrFollows;

    impl EntryKinds<Entry> for FourOrFollows {
        const COUNT: usize = 2;

        fn is(e: &Entry, kind: usize) -> bool {
            match kind {
                0 => e.head == 4,
                1 => follows(e),
                _ => false,
            }
        }
    }

    /// [`FrameAny`], its gates asking for [`FourOrFollows`].
    struct Kinded;

    impl ChainEnds for Kinded {
        const END: ChainEnd = ChainEnd::Frame;
        const DEPTH: Option<u32> = None;
    }

    impl<'f> ChainRule<'f, Entry, 1> for Kinded {
        type Kinds = FourOrFollows;

        fn read(r: &mut SceReader<'f>, a: &[u8; 1]) -> Entry {
            read_entry(r, a)
        }
    }

    #[test]
    fn the_kinds_of_every_entry_read_are_found_held_or_not() {
        let mut found = [false; 2];
        let mut r = SceReader::new(&[2, 4]);
        let mut list = crate::storage::BoundedList::<Entry, 1, sce_portable_bytes::Inline>::new();
        let answer = read_chain_into::<Kinded, _, 1>(&mut r, &mut list, [0], &mut found);
        assert_eq!(answer, Err(CodecError::CapacityExceeded));
        // The second entry, the only one of the first kind, was read past the
        // list's capacity and noted all the same; no entry is of the second.
        assert_eq!(found, [true, false]);
        // A full list keeps an entry of a kind it held none of in place of one
        // of no kind the gates ask for (docs/adr/0065 §6 R6).
        assert_eq!(list[0].head, 4);
    }

    /// A walk of the same entries.
    struct Walk;

    impl ListWalk<1> for Walk {
        type Entry<'b> = Entry;

        fn read<'b>(r: &mut SceReader<'b>, a: &[u8; 1]) -> Entry {
            read_entry(r, a)
        }

        fn advance(e: &Entry, a: &mut [u8; 1]) {
            carry_second_bit(e, a);
        }
    }

    impl<'f, H> ListWalkWith<'f, H, 1> for Walk {
        fn read_into_with(r: &mut SceReader<'f>, out: &mut Entry, a: &[u8; 1], _hook: &mut H) {
            *out = read_entry(r, a);
        }
    }

    const SITE: ChainSite = ChainSite::new(1);

    /// The keep of a scan that keeps and notes nothing, its first entry handed
    /// 0.
    fn scan<'n, B: Default>() -> Kept<'n, Entry, 1, (), NoFirst, B> {
        Kept::new([0])
    }

    /// Admits an entry whose head is below `limit`, and keeps what it saw.
    struct Below {
        limit: u8,
        seen: heapless::Vec<u8, 8>,
    }

    impl<'f> ChainHook<'f, Entry> for Below {
        fn entry(
            &mut self,
            site: ChainSite,
            entry: &Entry,
            bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            assert_eq!(site, SITE);
            // The entry shown is the one the walk decoded from those bytes.
            assert_eq!(bytes.first(), Some(&entry.head));
            let head = entry.head;
            let _ = self.seen.push(head);
            if head < self.limit {
                Ok(())
            } else {
                Err(EntryRefused)
            }
        }
    }

    /// Looks at no body and refuses none.
    impl<'f, B: ?Sized> BodyHook<'f, B> for Below {
        const SHOWS: bool = false;
    }

    /// A scan says where the first entry it counted ends, from where it began
    /// and not from the frame's start, so a list of one entry or more is made
    /// of it without reading it again (docs/adr/0180, D6).
    #[test]
    fn a_scan_answers_where_the_first_entry_it_counted_ends() {
        // A byte the scan does not read, then an entry of two bytes (its low
        // bit set) and one of one.
        let mut r = SceReader::new(&[0xAA, 0x03, 0x09, 0x04]);
        let _ = r.take_array::<1>();
        let mut first = None;
        let mut keep = scan().heading(&mut first);
        let count = walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut (), &mut keep);
        assert_eq!((count, keep.first_end()), (2, 2));
        assert_eq!(first.map(|entry: Entry| entry.head), Some(0x03));
        let mut r = SceReader::new(&[]);
        let mut first = None;
        let mut keep = scan().heading(&mut first);
        let count = walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut (), &mut keep);
        assert_eq!((count, keep.first_end()), (0, 0));
        assert!(first.is_none());
    }

    /// A keep whose view holds no first entry apart is its inputs, its slots
    /// and its kinds: it has no word for where the first entry ends, so its
    /// walk has nothing to do in its first turn alone, and no compiler takes
    /// that turn out of the loop (docs/adr/0225, D7, thirteenth amendment).
    /// Only the keep that holds the entry says where it ends.
    ///
    /// Turns red where `Kept` holds a word that a view without a first entry
    /// never reads: put `first_end` back beside its slots and the first
    /// assertion does not compile. What the compiler makes of the walk is read
    /// off an image by `scripts/codec_frame_probe.sh`.
    #[test]
    fn a_keep_that_holds_no_first_entry_has_no_word_for_where_it_ends() {
        type Slots<'n> = &'n mut [&'n mut Maybe<Entry>];
        type Kinds<'n> = &'n mut [Option<usize>];
        const {
            assert!(
                core::mem::size_of::<Kept<'_, Entry, 0>>()
                    == core::mem::size_of::<(Slots<'_>, Kinds<'_>)>()
            );
            assert!(
                core::mem::size_of::<Kept<'_, Entry, 0, (), HeldFirst<'_, Entry>>>()
                    == core::mem::size_of::<(Slots<'_>, Kinds<'_>, &mut Option<Entry>, usize)>()
            );
        }
        assert!(!HoldsFirst::<Entry>::awaits(&NoFirst));
        let mut first: Option<Entry> = None;
        let mut held = HeldFirst {
            entry: &mut first,
            end: 0,
        };
        assert!(held.awaits());
        let entry = read_entry(&mut SceReader::new(&[0x04]), &[0]);
        held.hold(entry, 3);
        assert!(!held.awaits());
        assert_eq!(held.end, 3);
        assert_eq!(first.map(|entry| entry.head), Some(0x04));
    }

    #[test]
    fn a_scan_counts_the_entries_a_walk_yields_and_judges_the_chain_as_the_read_does() {
        let mut r = SceReader::new(&[2, 3, 9, 4]);
        assert_eq!(
            walk_chain::<Walk, FrameAt4, _, 1>(&mut r, &mut (), &mut scan()),
            3
        );
        assert_eq!(r.verdict(), Ok(()));
        let mut r = SceReader::new(&[2, 4, 6]);
        assert_eq!(
            walk_chain::<Walk, FrameAt2, _, 1>(&mut r, &mut (), &mut scan()),
            2
        );
        assert_eq!(r.verdict(), Err(CodecError::TooManyElements));
        let mut r = SceReader::new(&[0x82, 0x04, 0x06]);
        assert_eq!(
            walk_chain::<Walk, FlagAt4, _, 1>(&mut r, &mut (), &mut scan()),
            2
        );
        assert_eq!((r.verdict(), r.remaining()), (Ok(()), 1));
        let mut r = SceReader::new(&[0x82]);
        assert_eq!(
            walk_chain::<Walk, FlagAny, _, 1>(&mut r, &mut (), &mut scan()),
            1
        );
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_scan_counts_an_entry_only_where_its_read_was_whole() {
        // The second entry asks for a byte the frame does not have: it is read,
        // refused, and not counted, so the count is the entries a walk yields.
        let mut r = SceReader::new(&[2, 3]);
        assert_eq!(
            walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut (), &mut scan()),
            1
        );
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
    }

    #[test]
    fn a_scan_shows_each_entry_to_its_hook_as_it_is_read() {
        let mut hook = Below {
            limit: 0xFF,
            seen: heapless::Vec::new(),
        };
        let mut r = SceReader::new(&[2, 3, 9, 4]);
        assert_eq!(
            walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut hook, &mut scan()),
            3
        );
        assert_eq!(hook.seen, [2, 3, 4]);
        assert_eq!(r.verdict(), Ok(()));
    }

    #[test]
    fn what_the_hook_refuses_is_the_frames_refusal_and_ends_the_scan() {
        let mut hook = Below {
            limit: 3,
            seen: heapless::Vec::new(),
        };
        let mut r = SceReader::new(&[2, 3, 9, 4]);
        // The refused entry is not counted, and no entry after it is read.
        assert_eq!(
            walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut hook, &mut scan()),
            1
        );
        assert_eq!(hook.seen, [2, 3]);
        assert_eq!(r.verdict(), Err(CodecError::ChainEntryRefused));
    }

    #[test]
    fn a_scan_reads_each_entry_with_what_the_walk_carried() {
        // The walk's `advance` carries each entry's second bit to the next; a
        // scan whose entries disagreed with a walk of them would count past
        // where the walk stops, so the two read with the same values.
        struct Strict;
        impl ListWalk<1> for Strict {
            type Entry<'b> = Entry;
            fn read<'b>(r: &mut SceReader<'b>, a: &[u8; 1]) -> Entry {
                let e = read_entry(r, a);
                // An entry handed 1 must have its second bit clear.
                if a[0] == 1 && e.head & 0x02 != 0 {
                    r.fail(CodecError::PresentIfMismatch);
                }
                e
            }
            fn advance(e: &Entry, a: &mut [u8; 1]) {
                carry_second_bit(e, a);
            }
        }
        impl<'f, H> ListWalkWith<'f, H, 1> for Strict {
            fn read_into_with(r: &mut SceReader<'f>, out: &mut Entry, a: &[u8; 1], _hook: &mut H) {
                *out = Self::read(r, a);
            }
        }
        let mut r = SceReader::new(&[2, 4, 2]);
        assert_eq!(
            walk_chain::<Strict, FrameAny, _, 1>(&mut r, &mut (), &mut scan()),
            3
        );
        assert_eq!(r.verdict(), Ok(()));
        let mut r = SceReader::new(&[2, 2]);
        assert_eq!(
            walk_chain::<Strict, FrameAny, _, 1>(&mut r, &mut (), &mut scan()),
            1
        );
        assert_eq!(r.verdict(), Err(CodecError::PresentIfMismatch));
    }

    /// An entry laid out as [`Entry`] is, read as its head and the bytes after
    /// it, which it borrows from the frame it was read from.
    #[derive(Debug, Clone, Copy, Default, PartialEq)]
    struct Lent<'b> {
        head: u8,
        rest: &'b [u8],
    }

    /// A walk of [`Lent`] entries, carrying nothing.
    struct LentWalk;

    impl ListWalk<1> for LentWalk {
        type Entry<'b> = Lent<'b>;

        fn read<'b>(r: &mut SceReader<'b>, _a: &[u8; 1]) -> Lent<'b> {
            let head = r.take_array::<1>()[0];
            let rest = r.take_slice(usize::from(head & 1));
            Lent { head, rest }
        }

        fn advance(_e: &Lent<'_>, _a: &mut [u8; 1]) {}
    }

    impl<'f, H> ListWalkWith<'f, H, 1> for LentWalk {
        fn read_into_with(r: &mut SceReader<'f>, out: &mut Lent<'f>, a: &[u8; 1], _hook: &mut H) {
            *out = Self::read(r, a);
        }
    }

    /// The site of the chain [`LentRule`] is the rule of, which no other rule
    /// here has.
    const LENT_SITE: ChainSite = ChainSite::new(3);

    /// A chain of [`Lent`] entries to the end of its frame.
    struct LentRule;

    impl ChainEnds for LentRule {
        const END: ChainEnd = ChainEnd::Frame;
        const DEPTH: Option<u32> = None;
    }

    impl ChainScanRule<Lent<'_>> for LentRule {
        const SITE: ChainSite = LENT_SITE;
    }

    /// Keeps each entry it is shown as the walk decoded it, the bytes it
    /// occupies and the site it was shown at, all for the frame's lifetime.
    struct Keeps<'f> {
        kept: heapless::Vec<(Lent<'f>, &'f [u8]), 4>,
        sites: heapless::Vec<ChainSite, 4>,
    }

    impl<'f> ChainHook<'f, Lent<'f>> for Keeps<'f> {
        fn entry(
            &mut self,
            site: ChainSite,
            entry: &Lent<'f>,
            bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            let _ = self.kept.push((*entry, bytes));
            let _ = self.sites.push(site);
            Ok(())
        }
    }

    #[test]
    fn a_hook_keeps_each_entry_as_the_walk_decoded_it_with_its_bytes_at_the_rules_site() {
        let frame: [u8; 5] = [2, 3, 9, 5, 7];
        let mut hook = Keeps {
            kept: heapless::Vec::new(),
            sites: heapless::Vec::new(),
        };
        let count = {
            let mut r = SceReader::new(&frame);
            let count =
                walk_chain::<LentWalk, LentRule, _, 1>(&mut r, &mut hook, &mut Kept::new([0]));
            assert_eq!(r.verdict(), Ok(()));
            count
        };
        assert_eq!(count, 3);
        // What the hook kept is what a walk of the same span yields, entry for
        // entry, and outlives the reader it was read through.
        let list: ListView<'_, LentWalk, 1> = ListView::new(&frame, count, [0]);
        let walked: heapless::Vec<Lent<'_>, 4> = list.iter().collect();
        let kept: heapless::Vec<Lent<'_>, 4> = hook.kept.iter().map(|(e, _)| *e).collect();
        assert_eq!(kept, walked);
        assert_eq!(kept[1].rest, &frame[2..3]);
        // Each entry's bytes are its span of the frame.
        let spans: heapless::Vec<&[u8], 4> = hook.kept.iter().map(|(_, b)| *b).collect();
        assert_eq!(spans, [&frame[0..1], &frame[1..3], &frame[3..5]]);
        // Every entry is shown at the site of the rule the walk is instantiated at.
        assert_eq!(hook.sites, [LENT_SITE; 3]);
    }

    /// The entry's head is its carrier at its first place, and the byte after
    /// it, where there is one, its carrier at the second.
    impl EntryCarriers for Entry {
        fn carrier(&self, field: u8) -> u64 {
            match field {
                0 => u64::from(self.head),
                1 => u64::from(self.extra.unwrap_or(0)),
                _ => 0,
            }
        }
    }

    /// The rule of a scan of a chain of [`Entry`] at [`SITE`] that ends as
    /// `end` at the depth `depth`, its flag the high bit of the head: the
    /// table a generated codec holds for such a chain.
    const fn scan_table(end: ChainEnd, depth: Option<u32>) -> ChainScanTable {
        ChainScanTable::new(
            ChainTable::new(end, depth, crate::table::Span::range(7, 1), &[], 1),
            0,
        )
    }

    const FRAME_AT_4: ChainScanTable = scan_table(ChainEnd::Frame, Some(4));
    const FRAME_AT_2: ChainScanTable = scan_table(ChainEnd::Frame, Some(2));
    const FRAME_ANY: ChainScanTable = scan_table(ChainEnd::Frame, None);
    const FLAG_AT_4: ChainScanTable = scan_table(ChainEnd::Flag, Some(4));
    const FLAG_ANY: ChainScanTable = scan_table(ChainEnd::Flag, None);

    /// A chain of [`Entry`] whose flag is the high bit of the byte after the
    /// head, the entry's carrier at its second place.
    const FLAG_OF_EXTRA: ChainScanTable = ChainScanTable::new(
        ChainTable::new(
            ChainEnd::Flag,
            None,
            crate::table::Span::range(7, 1),
            &[],
            1,
        ),
        1,
    );

    /// Scan `bytes` by the rule `rule` with `hook`, at [`SITE`]: the count
    /// and the reader's verdict and what it left.
    fn scan_by<H: for<'f> ChainHook<'f, Entry>>(
        rule: &'static ChainScanTable,
        bytes: &'static [u8],
        hook: &mut H,
    ) -> (u32, Result<(), CodecError>, usize) {
        scan_admitting(rule, EVERY, bytes, hook)
    }

    /// The chain whose admission knows identity 3 alone, which [`ADMIT`]
    /// does not know, read as [`ADMIT`] reads it.
    const ONLY_THREE: ChainAdmit =
        ChainAdmit::new(&[(3, Repeat::Last)], Span::range(2, 3), Span::range(4, 1));

    /// The chain whose admission knows identities 1 and 2, each body read at
    /// the numbers of [`RULED_READING`]'s place.
    const KNOWS_TWO: ChainAdmit = ChainAdmit::new(
        &[(1, Repeat::Last), (2, Repeat::Last)],
        Span::range(2, 3),
        Span::range(4, 1),
    )
    .reading(0, 1);

    /// The scans and the admissions of the chains these tests walk, as the
    /// tables a generated set prints ([`ChainTables`]): a rule names its scan
    /// and its admission by place in them.
    struct Tables;

    impl ChainTables for Tables {
        const SCANS: &'static [ChainScanTable] = &[
            FRAME_AT_4,
            FRAME_AT_2,
            FRAME_ANY,
            FLAG_AT_4,
            FLAG_ANY,
            FLAG_OF_EXTRA,
            FRAME_BY_EXTRA,
        ];
        const ADMITS: &'static [ChainAdmit] = &[
            ADMIT,
            FEATURE_OFF,
            ONLY_THREE,
            MANY_ADMIT,
            RULED,
            RULED_READING,
            KNOWS_TWO,
            // The places of [`RULED`]'s numbers the tests of bodies name.
            RULED.reading(2, 1),
            RULED.reading(4, 1),
            RULED.reading(5, 1),
            SOLE_ONCE,
            SOLE_OFF,
            SOLE_WHOLE,
            SOLE_LISTED,
        ];
        const PLACES: &'static [u8] =
            &places_of::<12>(&[&KEPT_ONE_TWO, &NOTED_FIVE_TWO, &KEPT_ONE, &KEPT_TWO_FIRST]);
    }

    /// The admission of every entry, of a chain of [`Tables`].
    const EVERY: AdmitsEvery<Tables> = AdmitsEvery::new();

    /// The place of `scan` in [`Tables`], by value: each scan the tests walk
    /// by is one of the table's.
    fn scan_at(scan: &ChainScanTable) -> u16 {
        let at = Tables::SCANS
            .iter()
            .position(|held| held == scan)
            .expect("a scan the tests walk by is one of their table's");
        u16::try_from(at).expect("the table holds few scans")
    }

    /// The place of `admit` in [`Tables`], by value: each admission the tests
    /// judge by is one of the table's.
    fn admit_at(admit: &ChainAdmit) -> u16 {
        let at = Tables::ADMITS
            .iter()
            .position(|held| held == admit)
            .expect("an admission the tests judge by is one of their table's");
        u16::try_from(at).expect("the table holds few admissions")
    }

    /// Where the run `run` of a slot or a kind for each rank of [`ADMIT`] or
    /// [`FEATURE_OFF`] starts in [`Tables`], by value: each run the tests
    /// keep or note by is one of the table's; [`NO_PLACES`] for none.
    fn places_at(run: &[u8]) -> u16 {
        if run.is_empty() {
            return NO_PLACES;
        }
        let at = Tables::PLACES
            .windows(run.len())
            .position(|held| held == run)
            .expect("a run the tests keep or note by is one of their table's");
        u16::try_from(at).expect("the table holds few places")
    }

    /// The admission `admit` as the rule of a chain over an entry whose set
    /// reads its bodies by `B`.
    fn reading<B: ChainBodies>(admit: &ChainAdmit) -> AdmitsReading<Tables, B> {
        AdmitsReading::new(admit_at(admit))
    }

    /// The rule of the chain at [`SITE`] scanned by `scan` and judged by
    /// `admit`.
    fn rule_of<A: Admits>(scan: &ChainScanTable, admit: A) -> ChainSiteRule<A> {
        ChainSiteRule::new(SITE, scan_at(scan), admit)
    }

    /// [`scan_by`], each entry judged by `admit`, handed beside the rule, and
    /// the set a participant's reader carries where it names none.
    fn scan_admitting<A, H>(
        rule: &'static ChainScanTable,
        admit: A,
        bytes: &'static [u8],
        hook: &mut H,
    ) -> (u32, Result<(), CodecError>, usize)
    where
        A: Admits,
        A::Bodies: for<'f> ChainBodiesShown<'f, H>,
        H: for<'f> ChainHook<'f, Entry>,
    {
        let mut r = SceReader::new(bytes);
        let count = scan_through(&mut r, rule, admit, hook);
        (count, r.verdict(), r.remaining())
    }

    /// The admission `admit` as the rule of a chain over an entry no chain of
    /// whose set reads a body holds it: at the bodies that read none.
    fn plain(admit: &ChainAdmit) -> AdmitsReading<Tables, ()> {
        reading(admit)
    }

    /// Scan the chain `r` stands at by the rule `rule` with `hook`, at
    /// [`SITE`], each entry judged by `admit` and the set `r` carries, the
    /// bodies of its known identities read by `admit`'s ([`AdmitsReading`]).
    fn scan_through<A, H>(
        r: &mut SceReader<'static>,
        rule: &'static ChainScanTable,
        admit: A,
        hook: &mut H,
    ) -> u32
    where
        A: Admits,
        A::Bodies: for<'f> ChainBodiesShown<'f, H>,
        H: for<'f> ChainHook<'f, Entry>,
    {
        hook.walk::<Walk, _, 1>(r, rule_of(rule, admit), &mut scan())
    }

    #[test]
    fn a_scan_by_a_table_counts_the_entries_a_walk_yields_and_judges_both_ends() {
        assert_eq!(scan_by(&FRAME_AT_4, &[2, 3, 9, 4], &mut ()), (3, Ok(()), 0));
        assert_eq!(
            scan_by(&FRAME_ANY, &[0x02, 0x04, 0x06], &mut ()),
            (3, Ok(()), 0)
        );
        assert_eq!(
            scan_by(&FRAME_AT_2, &[2, 4, 6], &mut ()),
            (2, Err(CodecError::TooManyElements), 0)
        );
        assert_eq!(
            scan_by(&FLAG_AT_4, &[0x82, 0x04, 0x06], &mut ()),
            (2, Ok(()), 1)
        );
        assert_eq!(
            scan_by(&FLAG_ANY, &[0x82], &mut ()),
            (1, Err(CodecError::NeedMoreBytes), 0)
        );
        assert_eq!(
            scan_by(&FLAG_AT_4, &[], &mut ()),
            (0, Err(CodecError::NeedMoreBytes), 0)
        );
    }

    #[test]
    fn a_scan_by_a_table_counts_an_entry_only_where_its_read_was_whole() {
        assert_eq!(
            scan_by(&FRAME_ANY, &[2, 3], &mut ()),
            (1, Err(CodecError::NeedMoreBytes), 0)
        );
    }

    #[test]
    fn a_scan_by_a_table_shows_each_entry_at_its_site_and_the_hooks_refusal_is_the_frames() {
        let mut hook = Below {
            limit: 0xFF,
            seen: heapless::Vec::new(),
        };
        assert_eq!(
            scan_by(&FRAME_ANY, &[2, 3, 9, 4], &mut hook),
            (3, Ok(()), 0)
        );
        assert_eq!(hook.seen, [2, 3, 4]);
        let mut hook = Below {
            limit: 3,
            seen: heapless::Vec::new(),
        };
        // The refused entry is not counted, and no entry after it is read.
        assert_eq!(
            scan_by(&FRAME_ANY, &[2, 3, 9, 4], &mut hook),
            (1, Err(CodecError::ChainEntryRefused), 0)
        );
        assert_eq!(hook.seen, [2, 3]);
    }

    /// Keeps the value the chain handed each entry it is shown.
    struct Handed {
        carried: heapless::Vec<u8, 4>,
    }

    impl<'f> ChainHook<'f, Entry> for Handed {
        fn entry(
            &mut self,
            _site: ChainSite,
            entry: &Entry,
            _bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            let _ = self.carried.push(entry.carried);
            Ok(())
        }
    }

    #[test]
    fn a_scan_by_a_table_carries_what_its_walk_advances() {
        // The rule states no carry: what each entry is handed is what [`Walk`]'s
        // `advance` carries, each entry's second bit.
        let frame: &'static [u8] = &[0x02, 0x00, 0x04];
        let mut hook = Handed {
            carried: heapless::Vec::new(),
        };
        assert_eq!(scan_by(&FRAME_ANY, frame, &mut hook), (3, Ok(()), 0));
        // The first entry is handed the start, 0; then each entry's second bit.
        assert_eq!(hook.carried, [0, 1, 0]);
        // A walk of the list, which carries by the same advance, reads each
        // entry with what the scan handed it.
        let list: ListView<'_, Walk, 1> = ListView::new(frame, 3, [0]);
        let walked: heapless::Vec<u8, 4> = list.iter().map(|e| e.carried).collect();
        assert_eq!(walked, hook.carried);
    }

    #[test]
    fn a_scan_by_a_table_reads_its_ranges_off_the_carrier_its_rule_names() {
        // Each entry's head has its low bit set, so a byte follows it; the flag
        // that ends the chain is that byte's high bit, set on the first entry
        // and clear on the second.
        assert_eq!(
            scan_by(&FLAG_OF_EXTRA, &[0x01, 0x80, 0x01, 0x00], &mut ()),
            (2, Ok(()), 0)
        );
        // Read off the head, whose high bit is clear, the chain is one entry.
        static FLAG_OF_HEAD: ChainScanTable = scan_table(ChainEnd::Flag, None);
        assert_eq!(
            scan_by(&FLAG_OF_HEAD, &[0x01, 0x80, 0x01, 0x00], &mut ()),
            (1, Ok(()), 2)
        );
    }
    /// The identities of [`Entry`] read from bits 2 to 4 of the head, bit 4
    /// the flag that marks an entry mandatory: 1 and 2, not marked, the second
    /// refused when it repeats, and 5, the number 1 marked, which is another
    /// identity (docs/adr/0199, amendment of 2026-12-10).
    const ADMIT: ChainAdmit = ChainAdmit::new(
        &[(1, Repeat::Last), (2, Repeat::Refuse), (5, Repeat::Last)],
        crate::table::Span::range(2, 3),
        crate::table::Span::range(4, 1),
    );

    fn below_all() -> Below {
        Below {
            limit: 0xFF,
            seen: heapless::Vec::new(),
        }
    }

    #[test]
    fn a_scan_shows_the_entries_its_chain_knows() {
        // Identities 5, the number 1 marked mandatory, and 2: each is known.
        let mut hook = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), &[0x14, 0x08], &mut hook),
            (2, Ok(()), 0)
        );
        assert_eq!(hook.seen, [0x14, 0x08]);
        // A repeat the chain keeps the last of is shown each time.
        let mut hook = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), &[0x04, 0x04], &mut hook),
            (2, Ok(()), 0)
        );
        assert_eq!(hook.seen, [0x04, 0x04]);
    }

    #[test]
    fn an_unknown_entry_not_marked_mandatory_is_read_past_and_counted_unshown() {
        let frame: &'static [u8] = &[0x04, 0x0C, 0x08];
        let mut hook = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), frame, &mut hook),
            (3, Ok(()), 0)
        );
        assert_eq!(hook.seen, [0x04, 0x08]);
        // The walk of the list yields every entry the scan counted, the one
        // not shown among them.
        let list: ListView<'_, Walk, 1> = ListView::new(frame, 3, [0]);
        let walked: heapless::Vec<u8, 4> = list.iter().map(|e| e.head).collect();
        assert_eq!(walked, [0x04, 0x0C, 0x08]);
    }

    #[test]
    fn an_unknown_entry_marked_mandatory_refuses_the_frame_before_the_hook_sees_it() {
        let mut hook = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), &[0x04, 0x1C, 0x08], &mut hook),
            (1, Err(CodecError::ChainEntryRefused), 0)
        );
        assert_eq!(hook.seen, [0x04]);
        // A read with no hook is judged as one with a hook is.
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), &[0x1C], &mut ()),
            (0, Err(CodecError::ChainEntryRefused), 0)
        );
    }

    #[test]
    fn a_second_entry_of_an_identity_whose_repeat_is_refused_refuses_the_frame() {
        let mut hook = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), &[0x08, 0x04, 0x08], &mut hook),
            (2, Err(CodecError::ChainEntryRefused), 0)
        );
        assert_eq!(hook.seen, [0x08, 0x04]);
    }

    #[test]
    fn an_observer_is_shown_every_entry_whatever_the_chain_admits() {
        let mut hook = below_all();
        let mut r = SceReader::new(&[0x04, 0x1C, 0x0C, 0x08, 0x08]).observing();
        let count = scan_through(&mut r, &FRAME_ANY, plain(&ADMIT), &mut hook);
        assert_eq!((count, r.verdict(), r.remaining()), (5, Ok(()), 0));
        assert_eq!(hook.seen, [0x04, 0x1C, 0x0C, 0x08, 0x08]);
    }

    #[test]
    #[should_panic(expected = "a chain's known identities are ascending and distinct")]
    fn an_admission_whose_identities_are_not_ascending_is_refused() {
        let _ = ChainAdmit::new(
            &[(2, Repeat::Last), (1, Repeat::Last)],
            crate::table::Span::range(2, 3),
            crate::table::Span::range(4, 1),
        );
    }

    #[test]
    #[should_panic(
        expected = "a chain's known identities lie within the bits its identity is read from"
    )]
    fn an_admission_whose_identity_lies_outside_its_bits_is_refused() {
        // Bits 2 to 4 of the carrier, read down, are 0 to 7: no entry is 8.
        let _ = ChainAdmit::new(
            &[(1, Repeat::Last), (8, Repeat::Last)],
            Span::range(2, 3),
            Span::range(4, 1),
        );
    }

    /// docs/adr/0199, amendment of 2026-12-10: an identity is whole, so the
    /// flag that marks an entry mandatory is one of its bits.
    #[test]
    #[should_panic(expected = "an entry's identity holds the flag that marks it mandatory")]
    fn an_admission_whose_mark_lies_outside_its_identity_is_refused() {
        let _ = ChainAdmit::new(&[(1, Repeat::Last)], Span::range(2, 2), Span::range(4, 1));
    }

    /// The identity of an entry is the bits of its carrier the admission
    /// reads, whole, its mandatory mark among them (docs/adr/0199, amendment
    /// of 2026-12-10).
    #[test]
    fn an_admission_reads_an_entrys_identity_whole() {
        // The head 0b0_1000: identity 2; the head 0b1_1000: the number 2
        // marked mandatory, the identity 6, which the chain does not know.
        assert_eq!(ADMIT.identity(0x08), 2);
        assert_eq!(ADMIT.identity(0x18), 6);
        assert!(ADMIT.knows(2) && !ADMIT.knows(6));
    }

    /// The identities of a chain whose every identity lies below 128, and of
    /// one whose identities lie past it: 0, 1, 6, 63, 64, 65, 100 and 127, the
    /// last five bearing bit 6, the mark of the admissions below, and 1, 0x7f,
    /// 0x80, 0xc1 and 0xff. Each is stated keeping the last of every repeat,
    /// refusing every repeat, and refusing the repeat of every other identity.
    const LOW: [u64; 8] = [0x00, 0x01, 0x06, 0x3f, 0x40, 0x41, 0x64, 0x7f];
    const HIGH: [u64; 5] = [0x01, 0x7f, 0x80, 0xc1, 0xff];

    /// `ids`, each stated with the repeat rule `rule` answers of its place.
    const fn stated<const N: usize>(ids: [u64; N], rule: u8) -> [(u64, Repeat); N] {
        let mut known = [(0, Repeat::Last); N];
        let mut at = 0;
        while at < N {
            let refuse = match rule {
                0 => false,
                1 => true,
                _ => at % 2 == 1,
            };
            known[at] = (ids[at], if refuse { Repeat::Refuse } else { Repeat::Last });
            at += 1;
        }
        known
    }

    static LOW_LAST: [(u64, Repeat); 8] = stated(LOW, 0);
    static LOW_REFUSED: [(u64, Repeat); 8] = stated(LOW, 1);
    static LOW_ALTERNATE: [(u64, Repeat); 8] = stated(LOW, 2);
    static HIGH_LAST: [(u64, Repeat); 5] = stated(HIGH, 0);
    static HIGH_REFUSED: [(u64, Repeat); 5] = stated(HIGH, 1);
    static HIGH_ALTERNATE: [(u64, Repeat); 5] = stated(HIGH, 2);

    /// Rules that reserve bit 7 of the carrier, the value 1.
    const RESERVING_BIT_7: &ChainRules = &ChainRules::new().reserving(Span::range(7, 1), 1);

    /// [`RESERVING_BIT_7`], the value refused by the chain's own document.
    const REFUSING_BIT_7: &ChainRules = &ChainRules::new()
        .reserving(Span::range(7, 1), 1)
        .refusing_reserved();

    /// An admission of identities below 128 ruled by [`RESERVING_BIT_7`]:
    /// every part of it numbers.
    static DENSE_RULED: ChainAdmit =
        ChainAdmit::new(&LOW_LAST, Span::range(0, 7), Span::range(6, 1)).ruled(RESERVING_BIT_7);

    /// docs/adr/0229, amendment of 2026-12-15: an admission whose every
    /// identity lies below 128 holds them a bit each, and with its reserved
    /// value is numbers alone, which an image holds as read-only data no
    /// relocation writes, whatever its rules; an admission whose identities lie
    /// past 128 holds them listed. The bodies of its known identities are read
    /// by the numbers of a table of the bodies of its entry codec, and the
    /// admission holds where its own start, a number beside its four bytes
    /// (docs/adr/0225, D7, amendments of 2026-12-20), so it points at no rules
    /// and no numbers. Its constant is at most seven words.
    ///
    /// Turns red where `ChainAdmit::new` keeps the list it is handed of an
    /// admission whose identities lie below 128, or where the admission grows
    /// back to the eight words a list, a table of kept entries and its rules
    /// took.
    #[test]
    fn an_admission_of_identities_below_128_points_at_nothing() {
        const DENSE: ChainAdmit = ChainAdmit::new(
            &[(0x21, Repeat::Last)],
            Span::range(0, 7),
            Span::range(4, 1),
        );
        assert!(matches!(DENSE.known, Known::Dense { .. }));
        assert!(matches!(DENSE_RULED.known, Known::Dense { .. }));
        assert!(matches!(RULED.known, Known::Dense { .. }));
        let wide = ChainAdmit::new(&HIGH_LAST, Span::range(0, 8), Span::range(6, 1));
        assert!(matches!(wide.known, Known::Listed { .. }));
        assert!(core::mem::size_of::<ChainAdmit>() <= 7 * core::mem::size_of::<u64>());
    }

    /// docs/adr/0225, D7, amendment of 2026-12-20, its numbers moved out of
    /// the admission, and its fifth amendment: an admission that reads a body
    /// differs from the one that reads none by the place its numbers start at
    /// and where an entry's body starts, numbers and no pointer, which an image
    /// holds with no relocation; and they lie in the padding beside the
    /// admission's four bytes, so the constant is the size it is without them.
    ///
    /// Turns red where `ChainAdmit` holds its numbers as a slice again, or a
    /// place that grows it, or where `ChainAdmit::reading` changes another
    /// part of the admission than the place and the body's start.
    #[test]
    fn an_admission_that_reads_a_body_holds_a_number_and_no_pointer() {
        /// The parts of [`ChainAdmit`] but the place of its numbers.
        #[allow(dead_code)]
        struct Unread {
            known: Known,
            unbuilt: u64,
            reserved_bits: u64,
            id_shift: u8,
            mark: u8,
            reserved_shift: u8,
            reserved_width: u8,
            reserved_by: u8,
        }
        static READS: ChainAdmit = RULED.reading(2, 3);
        assert!(READS.reads_bodies());
        assert!(!RULED.reads_bodies());
        assert_eq!((READS.bodies_at, READS.body_at), (2, 3));
        assert_eq!(
            ChainAdmit {
                bodies_at: NO_BODIES,
                body_at: 0,
                ..READS
            },
            RULED
        );
        assert_eq!(
            core::mem::size_of::<ChainAdmit>(),
            core::mem::size_of::<Unread>()
        );
        assert_eq!(READS.body_place(1), 3);
        assert_eq!(RULED.body_place(1), usize::MAX);
    }

    /// The bits of the carrier a chain reserves all set, none where it reserves
    /// nothing, and whether its own document refuses an entry that holds them.
    type Reserves = (u64, bool);

    /// What an admission of the identities `known`, read as the range `id` of
    /// the carrier, marked by its bit `mark` and reserving what `reserves`
    /// states, says of the entry whose carrier is `carrier` by `set`, `seen`
    /// holding the places among `known` of the identities read before it whose
    /// repeat the list refuses, the only ones noted: the stated rules read off
    /// the list itself, which every form of an admission is held to.
    fn stated_verdict(
        (known, id, mark, reserves): (&[(u64, Repeat)], Span, u32, Reserves),
        set: &AdmissionSet,
        carrier: u64,
        seen: &mut u64,
    ) -> Result<EntryAdmitted, Refusal> {
        let (reserved, refuses) = reserves;
        let refused = match set.reserved {
            ReservedRule::Read => false,
            ReservedRule::Refuse => true,
            ReservedRule::AsStated => refuses,
        };
        if refused && reserved != 0 && carrier & reserved == reserved {
            return Err(Refusal::Reserved);
        }
        let identity = (carrier >> id.shift) & id.mask;
        match known.iter().position(|&(stated, _)| stated == identity) {
            Some(at) => {
                if known[at].1 == Repeat::Refuse {
                    let bit = 1u64 << at;
                    if *seen & bit != 0 {
                        return Err(Refusal::Repeated);
                    }
                    *seen |= bit;
                }
                Ok(EntryAdmitted {
                    shown: true,
                    rank: Some(u32::try_from(at).expect("a chain knows at most 64 identities")),
                })
            }
            None if (carrier >> mark) & 1 == 1
                && (set.refuse_unknown_mandatory || set.refuse_unknown) =>
            {
                Err(Refusal::UnknownMandatory)
            }
            None if set.refuse_unknown => Err(Refusal::Unknown),
            None => Ok(EntryAdmitted {
                shown: false,
                rank: None,
            }),
        }
    }

    /// A stated list of known identities, the range of the carrier an identity
    /// is read from, and whether the admission of them holds them as bits.
    type Stated = (&'static [(u64, Repeat)], Span, bool);

    /// docs/adr/0229, amendment of 2026-12-15: an admission judges every
    /// entry as its stated list says, whichever form it holds the list in:
    /// each carrier from 0 to 255, so each identity of a seven and of an eight
    /// bit identity, read after each other such carrier, so that each repeat
    /// rule is met, by the strict set, by the document's and by the document's
    /// that refuses every unknown entry besides.
    /// An admission of identities below 128 read as seven bits holds them a bit
    /// each, the same identities read as eight bits are listed, and so are
    /// identities past 128; the first reserves bit 7, the value 1, which no
    /// identity it reads holds, and is read as a chain whose document refuses
    /// that value and as one whose document does not.
    ///
    /// Turns red where `ChainAdmit::rank_of` ranks a known identity otherwise
    /// than by its place in the stated list, `ChainAdmit::refuses` misreads its
    /// repeat rule, or either answers a bit of an identity outside the two
    /// words.
    #[test]
    fn an_admission_judges_alike_whether_it_holds_its_identities_as_bits_or_listed() {
        let seven = Span::range(0, 7);
        let eight = Span::range(0, 8);
        let cases: [Stated; 9] = [
            (&LOW_LAST, seven, true),
            (&LOW_REFUSED, seven, true),
            (&LOW_ALTERNATE, seven, true),
            (&LOW_LAST, eight, false),
            (&LOW_REFUSED, eight, false),
            (&LOW_ALTERNATE, eight, false),
            (&HIGH_LAST, eight, false),
            (&HIGH_REFUSED, eight, false),
            (&HIGH_ALTERNATE, eight, false),
        ];
        for (known, id, dense) in cases {
            let plain = ChainAdmit::new(known, id, Span::range(6, 1));
            assert_eq!(
                matches!(plain.known, Known::Dense { .. }),
                dense,
                "{known:?}"
            );
            let ruled = if dense {
                [
                    (plain.ruled(RESERVING_BIT_7), (0x80, false)),
                    (plain.ruled(REFUSING_BIT_7), (0x80, true)),
                ]
            } else {
                [(plain, (0, false)); 2]
            };
            let sets = [
                &STRICT,
                &AdmissionSet::DOCUMENT,
                &AdmissionSet::DOCUMENT.refusing_unknown(),
            ];
            let judged = ruled.iter().take(if dense { 2 } else { 1 });
            for (set, (admit, reserved)) in judged.flat_map(|by| sets.map(|set| (set, by))) {
                for first in 0..=255u64 {
                    for second in 0..=255u64 {
                        let (mut held, mut expected) = (0u64, 0u64);
                        for carrier in [first, second] {
                            let rank = admit.rank_of(carrier);
                            assert_eq!(
                                admit
                                    .verdict(
                                        set,
                                        carrier,
                                        (admit.identity(carrier), rank),
                                        &mut held
                                    )
                                    .map(|shown| (shown, rank)),
                                stated_verdict(
                                    (known, id, 6, *reserved),
                                    set,
                                    carrier,
                                    &mut expected
                                )
                                .map(|admitted| (admitted.shown, admitted.rank)),
                                "{known:?} as {id:?}: {first:#x} then {second:#x}"
                            );
                            assert_eq!(held, expected);
                        }
                    }
                }
            }
        }
    }

    /// The table of a view that keeps identity 1 in its first slot and 2 in
    /// its second, by the rank [`ADMIT`] holds each at, as a printed view
    /// states it (docs/adr/0225, D2, amendment of 2026-12-17): [`ADMIT`]
    /// knows three identities, and 5 is kept in no slot.
    const KEPT_ONE_TWO: [u8; 3] = ADMIT.kept_by_rank::<3>(&[(1, 0), (2, 1)]);

    /// The table of a view whose gates ask for identity 5, its first kind,
    /// and 2, its second.
    const NOTED_FIVE_TWO: [u8; 3] = ADMIT.by_rank::<3>(&[(5, 0), (2, 1)]);

    /// The table of a view that keeps identity 1 alone, in its first slot.
    const KEPT_ONE: [u8; 3] = ADMIT.kept_by_rank::<3>(&[(1, 0)]);

    /// The table of a view that keeps identity 2 in its first slot and 1 in
    /// its second.
    const KEPT_TWO_FIRST: [u8; 3] = ADMIT.kept_by_rank::<3>(&[(2, 0), (1, 1)]);

    /// The heads of the entries the slots `slots` hold, none where a slot
    /// holds none.
    fn kept_heads<const N: usize>(slots: &[Maybe<Entry>; N]) -> [Option<u8>; N] {
        core::array::from_fn(|at| slots[at].as_option().map(|e| e.head))
    }

    /// What a scan by [`ADMIT`] keeps and notes: the slots of the
    /// entries kept by identity, the chain's first entry, and where the first
    /// entry of each kind [`NOTED_FIVE_TWO`] names stands.
    struct KeptAndNoted {
        slots: [Maybe<Entry>; 2],
        first: Option<Entry>,
        kinds: [Option<usize>; 2],
    }

    /// Scan `bytes` by [`ADMIT`] with `hook`, keeping the entries
    /// `slot_of` names a slot for, the chain's first entry, and noting the
    /// kinds of [`NOTED_FIVE_TWO`]: the count, the reader's verdict, and what
    /// the scan kept and noted.
    fn scan_keeping<H: for<'f> ChainHook<'f, Entry>>(
        bytes: &'static [u8],
        hook: &mut H,
        slot_of: &'static [u8],
    ) -> (u32, Result<(), CodecError>, KeptAndNoted) {
        keeping_through(SceReader::new(bytes), hook, slot_of)
    }

    /// [`scan_keeping`] of the chain `r` stands at, by the set it carries.
    fn keeping_through<H: for<'f> ChainHook<'f, Entry>>(
        mut r: SceReader<'static>,
        hook: &mut H,
        slot_of: &'static [u8],
    ) -> (u32, Result<(), CodecError>, KeptAndNoted) {
        let mut keeps = KeptAndNoted {
            slots: [Maybe::none(), Maybe::none()],
            first: None,
            kinds: [None; 2],
        };
        let count = hook.walk::<Walk, _, 1>(
            &mut r,
            rule_of(
                &FRAME_ANY,
                plain(&ADMIT).placing(places_at(slot_of), places_at(&NOTED_FIVE_TWO)),
            ),
            &mut scan()
                .keeping(&mut keeps.slots.each_mut())
                .noting(&mut keeps.kinds)
                .heading(&mut keeps.first),
        );
        (count, r.verdict(), keeps)
    }

    /// A rank is an identity's place among those the chain's document states,
    /// ascending, in either form the admission holds them in, and a view's
    /// table of places is read by it (docs/adr/0225, D2, amendment of
    /// 2026-12-17).
    ///
    /// Turns red where `ChainAdmit::rank` counts the bits of a dense
    /// admission otherwise than below the identity's own, or where
    /// `ChainAdmit::by_rank` puts a place at another rank than its identity's.
    #[test]
    fn a_rank_is_an_identitys_place_among_those_the_chain_states() {
        assert!(matches!(ADMIT.known, Known::Dense { .. }));
        assert_eq!(
            [1, 2, 3, 5].map(|id| ADMIT.rank(id)),
            [Some(0), Some(1), None, Some(2)]
        );
        assert_eq!(KEPT_ONE_TWO, [0, 1, NO_PLACE]);
        assert_eq!(NOTED_FIVE_TWO, [NO_PLACE, 1, 0]);
        // Identities past 128 are listed and ranked by their place.
        static LISTED: ChainAdmit = ChainAdmit::new(
            &[
                (3, Repeat::Last),
                (200, Repeat::Last),
                (201, Repeat::Refuse),
            ],
            Span::range(0, 8),
            Span::range(6, 1),
        );
        assert!(matches!(LISTED.known, Known::Listed { .. }));
        assert_eq!(
            [3, 200, 201, 4].map(|id| LISTED.rank(id)),
            [Some(0), Some(1), Some(2), None]
        );
        const LISTED_KEPT: [u8; 3] = LISTED.kept_by_rank::<3>(&[(201, 0), (3, 1)]);
        assert_eq!(LISTED_KEPT, [1, NO_PLACE, 0]);
        // An identity in the second word of a dense admission ranks above
        // those of the first.
        static HIGH: ChainAdmit = ChainAdmit::new(
            &[(3, Repeat::Last), (70, Repeat::Last), (100, Repeat::Last)],
            Span::range(0, 7),
            Span::range(6, 1),
        );
        assert!(matches!(HIGH.known, Known::Dense { .. }));
        assert_eq!(
            [3, 70, 100, 64].map(|id| HIGH.rank(id)),
            [Some(0), Some(1), Some(2), None]
        );
    }

    /// A walk asks once whether its keep does anything with an entry, and
    /// hands each entry to a keep that only notes kinds or only holds the
    /// chain's first entry as to one that keeps slots besides; a keep that does
    /// nothing is handed none, and its walk counts the chain all the same
    /// (docs/adr/0225, D7, fifth and thirteenth amendments).
    ///
    /// Turns red where `Kept::keeps` leaves out the kinds a keep notes or the
    /// first entry it holds.
    #[test]
    fn a_keep_that_only_notes_or_only_holds_the_first_entry_is_handed_each_entry() {
        // Identities 2, 5 and 1 of [`ADMIT`], to the end of the frame.
        const FRAME: &[u8] = &[0x08, 0x14, 0x04];
        fn walked<F: HoldsFirst<Entry>>(
            slot_of: &[u8],
            kind_of: &[u8],
            keep: &mut Kept<'_, Entry, 1, (), F>,
        ) -> (u32, Result<(), CodecError>) {
            let admit = plain(&ADMIT).placing(places_at(slot_of), places_at(kind_of));
            let mut r = SceReader::new(FRAME);
            let count = walk_chain_with::<Walk, (), _, 1>(
                &mut r,
                &mut (),
                rule_of(&FRAME_ANY, admit),
                keep,
            );
            (count, r.verdict())
        }
        let mut kinds = [None; 2];
        let mut noting = scan().noting(&mut kinds);
        assert_eq!(walked(&[], &NOTED_FIVE_TWO, &mut noting), (3, Ok(())));
        // 2 is the second kind, first at 0; 5 the first, at 1.
        assert_eq!(kinds, [Some(1), Some(0)]);
        let mut first = None;
        let mut heading = scan().heading(&mut first);
        assert_eq!(walked(&[], &[], &mut heading), (3, Ok(())));
        assert_eq!(heading.first_end(), 1);
        assert_eq!(first.map(|entry| entry.head), Some(0x08));
        let mut nothing = scan();
        assert_eq!(walked(&[], &[], &mut nothing), (3, Ok(())));
    }

    /// Every set a reader may judge by, each rule on or off and the reserved
    /// value read, refused and left to the chain's document: the low three bits
    /// of the index name the rules that refuse, and what is above them the rule
    /// of the reserved value.
    const fn set_of(rules: u8) -> AdmissionSet {
        AdmissionSet {
            refuse_unknown_mandatory: rules & 1 != 0,
            refuse_unknown: rules & 2 != 0,
            reserved: match rules >> 3 {
                0 => ReservedRule::Read,
                1 => ReservedRule::Refuse,
                _ => ReservedRule::AsStated,
            },
            refuse_unread_body: rules & 4 != 0,
            bodies: &[],
        }
    }

    static EVERY_SET: [AdmissionSet; 24] = [
        set_of(0),
        set_of(1),
        set_of(2),
        set_of(3),
        set_of(4),
        set_of(5),
        set_of(6),
        set_of(7),
        set_of(8),
        set_of(9),
        set_of(10),
        set_of(11),
        set_of(12),
        set_of(13),
        set_of(14),
        set_of(15),
        set_of(16),
        set_of(17),
        set_of(18),
        set_of(19),
        set_of(20),
        set_of(21),
        set_of(22),
        set_of(23),
    ];

    /// Sixty-four identities, every second one below 128, every second of
    /// them refusing its repeat: the most a dense admission knows, over both
    /// its words.
    static SIXTY_FOUR: [(u64, Repeat); 64] = {
        let mut known = [(0, Repeat::Last); 64];
        let mut at = 0;
        while at < 64 {
            let repeat = if at % 2 == 0 {
                Repeat::Refuse
            } else {
                Repeat::Last
            };
            known[at] = (at as u64 * 2, repeat);
            at += 1;
        }
        known
    };

    /// What an admission answers of one entry, what `seen` holds after it, and
    /// what the reader recorded.
    type Outcome = (
        EntryAdmitted,
        u64,
        Result<(), CodecError>,
        Option<(ChainSite, RefusedEntry)>,
    );

    /// A reader of nothing that judges by the set `which` names: 0 an
    /// observer's, which carries none, 1 the reader's own, and each after them
    /// one of [`EVERY_SET`]; its frame failed already where `failed`.
    fn judging(which: usize, failed: bool) -> SceReader<'static> {
        let reader = SceReader::new(&[]);
        let mut reader = match which {
            0 => reader.observing(),
            1 => reader,
            set => reader.admitting(&EVERY_SET[set - 2]),
        };
        if failed {
            reader.fail(CodecError::TooManyElements);
        }
        reader
    }

    /// The outcome of the entry whose carrier is `carrier` by `admit` of
    /// `ChainAdmit` under the reader `judging` makes, `seen` held before it.
    fn outcome(
        admit: fn(&ChainAdmit, &mut SceReader<'static>, u64, &mut u64) -> EntryAdmitted,
        admission: &ChainAdmit,
        (which, failed): (usize, bool),
        carrier: u64,
        seen: u64,
    ) -> Outcome {
        let mut reader = judging(which, failed);
        let mut seen = seen;
        let admitted = admit(admission, &mut reader, carrier, &mut seen);
        (admitted, seen, reader.verdict(), reader.refused())
    }

    /// docs/adr/0225, D7, sixth amendment: the walker admits every
    /// entry by the whole judgement, one call out of line, and answers no entry
    /// in place, so what it answers is what the judgement says of it, for
    /// every identity of a dense admission and of a listed one, marked or not,
    /// known, unknown or left out by the build, every value of its carrier's
    /// other bits, the reserved value among them, every earlier entry `seen`
    /// holds, every set a reader judges by and an observer's none, and a frame
    /// failed or not.
    ///
    /// Turns red where `ChainAdmit::admit` answers an entry otherwise than
    /// `ChainAdmit::admit_judged` does: where a part of the judgement is held
    /// in place in the walk again and leaves out the test of the build's
    /// identities, of `seen`, of the reserved value or of a failed frame.
    #[test]
    fn an_entry_a_walk_admits_is_judged_as_the_whole_judgement_judges_it() {
        static LOW_REFUSING: ChainAdmit =
            ChainAdmit::new(&LOW_ALTERNATE, Span::range(0, 7), Span::range(6, 1))
                .ruled(RESERVING_BIT_7)
                .lacking(&[0x06, 0x41]);
        static WIDE: ChainAdmit =
            ChainAdmit::new(&SIXTY_FOUR, Span::range(0, 7), Span::range(6, 1))
                .ruled(RESERVING_BIT_7);
        static LISTED: ChainAdmit =
            ChainAdmit::new(&HIGH_ALTERNATE, Span::range(0, 8), Span::range(6, 1));
        let whole =
            |admission: &ChainAdmit,
             reader: &mut SceReader<'static>,
             carrier: u64,
             seen: &mut u64| { admission.admit_judged(reader, SITE, carrier, seen) };
        let walked =
            |admission: &ChainAdmit,
             reader: &mut SceReader<'static>,
             carrier: u64,
             seen: &mut u64| { admission.admit(reader, SITE, carrier, seen) };
        let cases: [(&ChainAdmit, bool); 8] = [
            (&ADMIT, true),
            (&RULED, true),
            (&REFUSING, true),
            (&FEATURE_OFF, true),
            (&DENSE_RULED, true),
            (&LOW_REFUSING, true),
            (&WIDE, true),
            (&LISTED, false),
        ];
        for (admission, dense) in cases {
            assert_eq!(matches!(admission.known, Known::Dense { .. }), dense);
            for carrier in 0..=255u64 {
                let own = admission.rank_of(carrier).map_or(0, |rank| 1u64 << rank);
                for seen in
                    (0..16u64).chain([own, !0, 0x5555_5555_5555_5555, 0xaaaa_aaaa_aaaa_aaaa])
                {
                    for which in 0..EVERY_SET.len() + 2 {
                        for failed in [false, true] {
                            let judged = (which, failed);
                            let expected = outcome(whole, admission, judged, carrier, seen);
                            assert_eq!(
                                outcome(walked, admission, judged, carrier, seen),
                                expected,
                                "{carrier:#x} seen {seen:#x} set {which} failed {failed}"
                            );
                        }
                    }
                }
            }
        }
    }

    /// [`ADMIT`] as a build without the feature its identities 2 and 5 are
    /// stated under makes it (docs/adr/0199, D3): it knows 1 alone.
    const FEATURE_OFF: ChainAdmit = ADMIT.lacking(&[2, 5]);

    /// docs/adr/0229, D8, amendment of 2026-12-17: an identity the document
    /// states under a feature the build leaves out has its rank in that build
    /// too, so a view's gates note it at the same rank in every build, and the
    /// view keeps no entry of it.
    ///
    /// Turns red where `ChainAdmit::lacking` moves a rank,
    /// `ChainAdmit::kept_by_rank` keeps an identity the build leaves out, or
    /// `ChainAdmit::by_rank` leaves one out.
    #[test]
    fn an_identity_a_build_leaves_out_keeps_its_rank_and_is_kept_nowhere() {
        for id in 0..8 {
            assert_eq!(FEATURE_OFF.rank(id), ADMIT.rank(id), "{id}");
            assert_eq!(FEATURE_OFF.knows(id), id == 1, "{id}");
        }
        const KEPT: [u8; 3] = FEATURE_OFF.kept_by_rank::<3>(&[(1, 0), (2, 1)]);
        assert_eq!(KEPT, [0, NO_PLACE, NO_PLACE]);
        const NOTED: [u8; 3] = FEATURE_OFF.by_rank::<3>(&[(5, 0), (2, 1)]);
        assert_eq!(NOTED, NOTED_FIVE_TWO);
        // Nothing left out is the admission itself.
        assert_eq!(ADMIT.lacking(&[]), ADMIT);
    }

    /// A build that leaves an identity out judges its entries as of an
    /// identity the chain does not know, whatever the document states of it,
    /// notes where the first of them stands as a build that knows it does, and
    /// keeps none: the fields a gate on the identity decides follow the frame
    /// and not the build.
    ///
    /// Turns red where `ChainAdmit::rank_of` answers no rank of an identity the
    /// build leaves out, shows its entry, or refuses its repeat.
    #[test]
    fn a_build_without_a_feature_notes_the_identity_it_leaves_out_and_shows_none_of_it() {
        // Each admission's tables, as a view states them in its site's rule.
        const BUILT_KEPT: [u8; 3] = ADMIT.kept_by_rank::<3>(&[(1, 0), (2, 1)]);
        const BUILT_NOTED: [u8; 3] = ADMIT.by_rank::<3>(&[(5, 0), (2, 1)]);
        const OFF_KEPT: [u8; 3] = FEATURE_OFF.kept_by_rank::<3>(&[(1, 0), (2, 1)]);
        const OFF_NOTED: [u8; 3] = FEATURE_OFF.by_rank::<3>(&[(5, 0), (2, 1)]);
        let scan_in = |admit: &'static ChainAdmit, observe: bool, bytes: &'static [u8]| {
            let mut slots = [Maybe::none(), Maybe::none()];
            let mut kinds = [None; 2];
            let mut hook = below_all();
            let mut r = SceReader::new(bytes);
            if observe {
                r = r.observing();
            }
            let (slot_of, kind_of): (&'static [u8], &'static [u8]) = if *admit == FEATURE_OFF {
                (&OFF_KEPT, &OFF_NOTED)
            } else {
                (&BUILT_KEPT, &BUILT_NOTED)
            };
            let count = hook.walk::<Walk, _, 1>(
                &mut r,
                rule_of(
                    &FRAME_ANY,
                    plain(admit).placing(places_at(slot_of), places_at(kind_of)),
                ),
                &mut scan().keeping(&mut slots.each_mut()).noting(&mut kinds),
            );
            (
                (count, r.verdict()),
                kinds,
                kept_heads(&slots),
                heapless::Vec::<u8, 8>::from_slice(&hook.seen).expect("at most eight entries"),
            )
        };
        let heads = |heads: &[u8]| {
            heapless::Vec::<u8, 8>::from_slice(heads).expect("at most eight entries")
        };
        // 0x04 is identity 1 and 0x08 is 2, whose repeat the document refuses.
        let frame: &'static [u8] = &[0x04, 0x08];
        assert_eq!(
            scan_in(&ADMIT, false, frame),
            (
                (2, Ok(())),
                [None, Some(1)],
                [Some(0x04), Some(0x08)],
                heads(&[0x04, 0x08])
            )
        );
        assert_eq!(
            scan_in(&FEATURE_OFF, false, frame),
            (
                (2, Ok(())),
                [None, Some(1)],
                [Some(0x04), None],
                heads(&[0x04])
            )
        );
        // An observer is shown every entry, and notes and keeps alike.
        assert_eq!(
            scan_in(&FEATURE_OFF, true, frame),
            (
                (2, Ok(())),
                [None, Some(1)],
                [Some(0x04), None],
                heads(&[0x04, 0x08])
            )
        );
        // A second entry of 2 refuses the frame only where the build knows 2.
        let twice: &'static [u8] = &[0x08, 0x08];
        assert_eq!(
            scan_in(&ADMIT, false, twice).0,
            (1, Err(CodecError::ChainEntryRefused))
        );
        assert_eq!(scan_in(&FEATURE_OFF, false, twice).0, (2, Ok(())));
        // 0x14 is 5, marked mandatory: unknown in the build without it, so it
        // refuses the frame there.
        assert_eq!(scan_in(&ADMIT, false, &[0x14]).0, (1, Ok(())));
        assert_eq!(
            scan_in(&FEATURE_OFF, false, &[0x14]).0,
            (0, Err(CodecError::ChainEntryRefused))
        );
    }

    // A view's table and a build's leavings name identities the document
    // states, each once: a name of another is a defect of the one who wrote
    // it, in every build alike.
    #[test]
    #[should_panic(expected = "a view places an identity its chain states")]
    fn a_views_table_that_places_an_identity_its_chain_does_not_state_is_refused() {
        let _ = ADMIT.by_rank::<3>(&[(3, 0)]);
    }

    #[test]
    #[should_panic(expected = "a view places each identity once")]
    fn a_views_table_that_places_an_identity_twice_is_refused() {
        let _ = ADMIT.kept_by_rank::<3>(&[(1, 0), (1, 1)]);
    }

    #[test]
    #[should_panic(expected = "a view's table has a place for each identity the chain states")]
    fn a_views_table_of_another_count_than_the_stated_identities_is_refused() {
        let _ = ADMIT.by_rank::<2>(&[(1, 0)]);
    }

    #[test]
    #[should_panic(expected = "a build leaves out an identity its chain's document states")]
    fn a_build_that_leaves_out_an_identity_its_chain_does_not_state_is_refused() {
        let _ = ADMIT.lacking(&[3]);
    }

    /// A printed view keeps the last entry of each identity it names, by the
    /// rank its admission read off the carrier, in the slot its table names,
    /// keeps no entry of an identity it names no slot for, and notes where the
    /// first entry of each kind its gates ask for stands among those counted.
    ///
    /// Turns red where `walk_chain_with` keeps an entry by a rank other than
    /// the one its admission answered, keeps one it did not count, or notes a
    /// kind at another place than the first entry of it counted.
    #[test]
    fn a_view_keeps_the_last_entry_of_each_identity_it_names_in_its_slot() {
        // The heads 0x24 and 0x04 are both identity 1 (bit 5 is no bit of
        // it), 0x08 is 2, 0x14 is 5, which the view keeps nowhere, and 0x0C is
        // 3, which the chain does not know and reads past.
        let frame = &[0x24, 0x08, 0x14, 0x0C, 0x04];
        let (count, verdict, keeps) = scan_keeping(frame, &mut below_all(), &KEPT_ONE_TWO);
        assert_eq!((count, verdict), (5, Ok(())));
        assert_eq!(kept_heads(&keeps.slots), [Some(0x04), Some(0x08)]);
        assert_eq!(keeps.kinds, [Some(2), Some(1)]);
        // A chain that holds no entry of a kept identity leaves its slot none,
        // and notes no kind it holds none of.
        let (count, _, keeps) = scan_keeping(&[0x14, 0x24], &mut below_all(), &KEPT_ONE_TWO);
        assert_eq!(count, 2);
        assert_eq!(kept_heads(&keeps.slots), [Some(0x24), None]);
        assert_eq!(keeps.kinds, [Some(0), None]);
        // A refused entry is neither kept nor noted: the second 2 refuses the
        // frame.
        let (count, verdict, keeps) =
            scan_keeping(&[0x04, 0x08, 0x08], &mut below_all(), &KEPT_ONE_TWO);
        assert_eq!((count, verdict), (2, Err(CodecError::ChainEntryRefused)));
        assert_eq!(kept_heads(&keeps.slots), [Some(0x04), Some(0x08)]);
        assert_eq!(keeps.kinds, [None, Some(1)]);
    }

    /// A view read for an observer keeps and notes the entries of the
    /// identities its admission knows as a participant's read does, by the rank
    /// its admission reads and judging nothing: every entry is shown, a repeat
    /// the participant would refuse among them, and the last of it is kept.
    ///
    /// Turns red where the walker keeps by no rank an entry it shows a reader
    /// that carries no set, or `ChainAdmit::admits` judges such an entry.
    #[test]
    fn a_view_read_for_an_observer_keeps_and_notes_what_a_participants_does() {
        let mut shown = below_all();
        let observer = SceReader::new(&[0x08, 0x24, 0x1C, 0x0C, 0x09, 0x02]).observing();
        let (count, verdict, keeps) = keeping_through(observer, &mut shown, &KEPT_ONE_TWO);
        assert_eq!((count, verdict), (5, Ok(())));
        assert_eq!(kept_heads(&keeps.slots), [Some(0x24), Some(0x09)]);
        assert_eq!(keeps.kinds, [None, Some(0)]);
        assert_eq!(shown.seen, [0x08, 0x24, 0x1C, 0x0C, 0x09]);
    }

    /// The identity a view keeps by is the whole one its admission reads, its
    /// mandatory mark among its bits: the number 1 marked mandatory is
    /// identity 5, which a view that keeps 1 does not keep in 1's slot.
    #[test]
    fn a_view_keeps_an_entry_by_its_whole_identity() {
        let (_, _, keeps) = scan_keeping(&[0x14], &mut below_all(), &KEPT_ONE);
        assert_eq!(kept_heads(&keeps.slots), [None, None]);
        assert_eq!(keeps.kinds, [Some(0), None]);
        let (_, _, keeps) = scan_keeping(&[0x04], &mut below_all(), &KEPT_ONE);
        assert_eq!(kept_heads(&keeps.slots), [Some(0x04), None]);
        assert_eq!(keeps.kinds, [None, None]);
    }

    /// A view that holds its chain as its first entry and the list after it
    /// keeps that first entry by the runtime's keep of the first entry beside
    /// the entries it keeps by identity, and keeps it once: a later entry, of
    /// a kept identity or not, does not take its place.
    #[test]
    fn a_view_keeps_its_chains_first_entry_beside_its_entries_by_identity() {
        let (count, verdict, keeps) =
            scan_keeping(&[0x14, 0x08, 0x04], &mut below_all(), &KEPT_ONE_TWO);
        assert_eq!((count, verdict), (3, Ok(())));
        assert_eq!(keeps.first.map(|e| e.head), Some(0x14));
        assert_eq!(kept_heads(&keeps.slots), [Some(0x04), Some(0x08)]);
        // A first entry of a kept identity is kept both as the first entry and
        // in its slot, and a later entry of it takes the slot alone.
        let (count, verdict, keeps) =
            scan_keeping(&[0x04, 0x08, 0x24], &mut below_all(), &KEPT_ONE_TWO);
        assert_eq!((count, verdict), (3, Ok(())));
        assert_eq!(keeps.first.map(|e| e.head), Some(0x04));
        assert_eq!(kept_heads(&keeps.slots), [Some(0x24), Some(0x08)]);
    }

    /// A view that keeps nothing of its chain but its first entry keeps it by
    /// the runtime's keep of the first entry, and keeps it once: a later entry
    /// does not take its place.
    #[test]
    fn a_view_that_keeps_only_its_chains_first_entry_keeps_it_once() {
        let mut first: Option<Entry> = None;
        let mut r = SceReader::new(&[0x14, 0x08, 0x04]);
        let rule = rule_of(&FRAME_ANY, plain(&ADMIT));
        let mut keep = scan().heading(&mut first);
        let count = below_all().walk::<Walk, _, 1>(&mut r, rule, &mut keep);
        assert_eq!((count, r.verdict(), keep.first_end()), (3, Ok(()), 1));
        assert_eq!(first.map(|e| e.head), Some(0x14));
    }

    /// Two views that keep different identities of chains of one entry type
    /// keep them by one function of the scan, each by its own table
    /// (docs/adr/0225, D2): what differs between them is data, and neither
    /// declares a judge.
    #[test]
    fn two_views_keep_their_entries_by_one_function_and_two_tables() {
        let (_, _, one) = scan_keeping(&[0x04, 0x08], &mut below_all(), &KEPT_ONE_TWO);
        let (_, _, two) = scan_keeping(&[0x04, 0x08], &mut below_all(), &KEPT_TWO_FIRST);
        assert_eq!(kept_heads(&one.slots), [Some(0x04), Some(0x08)]);
        assert_eq!(kept_heads(&two.slots), [Some(0x08), Some(0x04)]);
    }

    /// The notes a scan takes by rank are the notes a gate and a group read:
    /// the count it counted, and the first entry of each kind.
    #[test]
    fn notes_taken_by_rank_answer_as_notes_taken_entry_by_entry() {
        let (count, _, keeps) = scan_keeping(&[0x24, 0x08, 0x14], &mut below_all(), &KEPT_ONE_TWO);
        let scanned = crate::codec::ChainNotes::<2>::scanned(count, keeps.kinds);
        let mut noted = crate::codec::ChainNotes::<2>::new();
        for head in [0x24u8, 0x08, 0x14] {
            let id = (head >> 2) & 7;
            noted.note([id == 5, id == 2]);
        }
        for kind in 0..2 {
            assert_eq!(scanned.first(kind), noted.first(kind), "{kind}");
        }
        assert_eq!(scanned.count(), noted.count());
    }

    #[test]
    fn a_rule_that_states_no_admission_shows_a_participant_every_entry() {
        // The entries [`ADMIT`] refuses and reads past, by the same
        // rule with no admission: the scan is handed the type that
        // judges nothing, and every entry is shown and counted.
        let mut hook = below_all();
        assert_eq!(
            scan_by(&FRAME_ANY, &[0x1C, 0x0C, 0x08, 0x08], &mut hook),
            (4, Ok(()), 0)
        );
        assert_eq!(hook.seen, [0x1C, 0x0C, 0x08, 0x08]);
    }

    /// One table of a rule scans chains that admit differently: each chain's
    /// admission is what its scan is handed beside the table, and no part of it
    /// (docs/adr/0225, D3, amendment of 2026-12-17).
    ///
    /// Turns red where `walk_chain_with` judges an entry by anything but the
    /// admission it is handed.
    #[test]
    fn one_table_of_a_rule_scans_chains_that_admit_differently() {
        // Identities 1 and 3, neither marked mandatory.
        let frame: &'static [u8] = &[0x04, 0x0C];
        let mut first = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ADMIT), frame, &mut first),
            (2, Ok(()), 0)
        );
        assert_eq!(first.seen, [0x04]);
        let mut second = below_all();
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&ONLY_THREE), frame, &mut second),
            (2, Ok(()), 0)
        );
        assert_eq!(second.seen, [0x0C]);
    }

    /// The rank an entry is judged by is the one the walker reads off its
    /// carrier once, and a judgement answers whether the entry is shown or read
    /// past, or the entry refused with its identity, its mark and why, so a
    /// walker records the refusal itself (docs/adr/0225, D7).
    ///
    /// Turns red where `ChainAdmit::judge` answers another identity or mark of
    /// an entry it refuses than `ChainAdmit::identity` reads, or where
    /// `ChainAdmit::rank_of` reads the rank off another range of the carrier.
    #[test]
    fn a_judgement_by_an_entrys_rank_answers_the_entry_it_refuses() {
        // 0x04 is identity 1, 0x0C is 3, which the chain does not know, and
        // 0x1C is 7, 3 marked mandatory.
        assert_eq!(
            [0x04, 0x0C, 0x1C, 0x24].map(|carrier| ADMIT.rank_of(carrier)),
            [Some(0), None, None, Some(0)]
        );
        let judge = |carrier: u64, seen: &mut u64| {
            ADMIT.judge(&STRICT, carrier, ADMIT.rank_of(carrier), seen)
        };
        let mut seen = 0;
        assert_eq!(judge(0x04, &mut seen), Ok(true));
        assert_eq!(judge(0x0C, &mut seen), Ok(false));
        assert_eq!(
            judge(0x1C, &mut seen),
            Err(RefusedEntry {
                identity: 7,
                mandatory: true,
                why: Refusal::UnknownMandatory,
            })
        );
        // Identity 2 refuses its repeat.
        assert_eq!(judge(0x08, &mut seen), Ok(true));
        assert_eq!(
            judge(0x08, &mut seen),
            Err(RefusedEntry {
                identity: 2,
                mandatory: false,
                why: Refusal::Repeated,
            })
        );
        // Only identity 2, of rank 1, refuses its repeat, so only it is noted.
        assert_eq!(seen, 0b010);
    }

    /// A hook that names a walker of its own walks every chain a generated
    /// read hands it, and one that names none walks it by the runtime's
    /// (docs/adr/0225, D7): `ChainHook::walk` is the one place a read reaches
    /// the walker through.
    ///
    /// Turns red where `ChainHook::walk` does other than `walk_chain_with`
    /// does, or a hook's own `walk` is not the one called.
    #[test]
    fn a_hook_walks_its_chains_by_the_walker_it_names() {
        /// Counts the chains it walks, each by the runtime's walker.
        struct Walks(u32);

        impl<'f> ChainHook<'f, Entry> for Walks {
            fn entry(
                &mut self,
                _site: ChainSite,
                _entry: &Entry,
                _bytes: &'f [u8],
            ) -> Result<(), EntryRefused> {
                Ok(())
            }

            fn walk<W, A, const K: usize>(
                &mut self,
                reader: &mut SceReader<'f>,
                rule: ChainSiteRule<A>,
                keep: &mut Kept<
                    '_,
                    Entry,
                    K,
                    impl Judge<Entry>,
                    impl HoldsFirst<Entry>,
                    KeepsOf<'_, 'f, A>,
                >,
            ) -> u32
            where
                W: ListWalkWith<'f, Self, K> + ListWalk<K, Entry<'f> = Entry>,
                A: Admits,
                A::Bodies: ChainBodiesShown<'f, Self>,
            {
                self.0 += 1;
                assert_eq!(rule.site(), SITE);
                walk_chain_with::<W, Self, A, K>(reader, self, rule, keep)
            }
        }

        let rule = rule_of(&FRAME_ANY, plain(&ADMIT));
        let mut walks = Walks(0);
        let mut r = SceReader::new(&[0x04, 0x0C, 0x08]);
        assert_eq!(walks.walk::<Walk, _, 1>(&mut r, rule, &mut scan()), 3);
        assert_eq!(walks.0, 1);
        // The runtime's own walker answers alike for a hook that names none.
        let mut r = SceReader::new(&[0x04, 0x0C, 0x08]);
        assert_eq!(below_all().walk::<Walk, _, 1>(&mut r, rule, &mut scan()), 3);
    }

    #[test]
    #[should_panic(expected = "a view's scan carries what its walk advances")]
    fn a_scan_table_whose_rule_states_a_carry_is_refused() {
        // The carry [`Walk`]'s `advance` makes, stated a second time by the rule.
        const SECOND_BIT: &[crate::table::Carry] = &[crate::table::Carry {
            arg: 0,
            span: Span::range(1, 1),
        }];
        let _ = ChainScanTable::new(
            ChainTable::new(ChainEnd::Frame, None, Span::range(7, 1), SECOND_BIT, 1),
            0,
        );
    }

    /// The identities 0 to 39, read from the low seven bits of the byte after
    /// the head, bit 6 of which marks an entry mandatory, none of them marked;
    /// the last is refused when it repeats. The last lies past the first 32
    /// bits of what the scan notes.
    const MANY: [(u64, Repeat); 40] = {
        let mut known = [(0, Repeat::Last); 40];
        let mut at = 0;
        while at < 40 {
            known[at].0 = at as u64;
            at += 1;
        }
        known[39].1 = Repeat::Refuse;
        known
    };

    const MANY_ADMIT: ChainAdmit = ChainAdmit::new(&MANY, Span::range(0, 7), Span::range(6, 1));

    /// A chain of [`Entry`] to the end of its frame, its carrier the entry's at its
    /// second place.
    const FRAME_BY_EXTRA: ChainScanTable = ChainScanTable::new(
        ChainTable::new(ChainEnd::Frame, None, Span::range(0, 0), &[], 1),
        1,
    );

    /// A participant that keeps the byte after the head of each entry it is
    /// shown.
    struct Extras {
        seen: heapless::Vec<u8, 4>,
    }

    impl<'f> ChainHook<'f, Entry> for Extras {
        fn entry(
            &mut self,
            _site: ChainSite,
            entry: &Entry,
            _bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            let _ = self.seen.push(entry.extra.unwrap_or(0));
            Ok(())
        }
    }

    fn extras() -> Extras {
        Extras {
            seen: heapless::Vec::new(),
        }
    }

    #[test]
    fn an_admission_of_many_identities_judges_each_wherever_it_lies_among_them() {
        // An identity whose repeat is kept is shown each time.
        let mut hook = extras();
        assert_eq!(
            scan_admitting(
                &FRAME_BY_EXTRA,
                plain(&MANY_ADMIT),
                &[0x01, 38, 0x01, 38],
                &mut hook
            ),
            (2, Ok(()), 0)
        );
        assert_eq!(hook.seen, [38, 38]);
        // The last identity, the fortieth, refuses its repeat after another
        // known one.
        let mut hook = extras();
        assert_eq!(
            scan_admitting(
                &FRAME_BY_EXTRA,
                plain(&MANY_ADMIT),
                &[0x01, 39, 0x01, 5, 0x01, 39],
                &mut hook
            ),
            (2, Err(CodecError::ChainEntryRefused), 0)
        );
        assert_eq!(hook.seen, [39, 5]);
        // A known number marked mandatory is an identity the chain does not
        // know, and refuses the frame.
        assert_eq!(
            scan_admitting(
                &FRAME_BY_EXTRA,
                plain(&MANY_ADMIT),
                &[0x01, 0x40 | 5],
                &mut extras()
            ),
            (0, Err(CodecError::ChainEntryRefused), 0)
        );
        // An identity past every known one is read past, or refuses the frame
        // where it is marked mandatory.
        let mut hook = extras();
        assert_eq!(
            scan_admitting(
                &FRAME_BY_EXTRA,
                plain(&MANY_ADMIT),
                &[0x01, 50, 0x01, 1],
                &mut hook
            ),
            (2, Ok(()), 0)
        );
        assert_eq!(hook.seen, [1]);
        assert_eq!(
            scan_admitting(
                &FRAME_BY_EXTRA,
                plain(&MANY_ADMIT),
                &[0x01, 0x40 | 50],
                &mut extras()
            ),
            (0, Err(CodecError::ChainEntryRefused), 0)
        );
    }

    /// Keeps the head of each entry a scan hands its judge.
    struct Tally {
        judged: heapless::Vec<u8, 4>,
    }

    impl Judge<Entry> for Tally {
        fn judge(&mut self, entry: &Entry) {
            let _ = self.judged.push(entry.head);
        }
    }

    fn tally() -> Tally {
        Tally {
            judged: heapless::Vec::new(),
        }
    }

    #[test]
    fn a_scan_judges_exactly_the_entries_it_counts() {
        // By a rule as a type: an entry the hook refuses is neither counted nor
        // judged, and no entry after it is read.
        let mut judge = tally();
        let mut hook = Below {
            limit: 3,
            seen: heapless::Vec::new(),
        };
        let mut r = SceReader::new(&[2, 3, 9, 4]);
        let count =
            walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut hook, &mut scan().judging(&mut judge));
        assert_eq!((count, judge.judged.as_slice()), (1, &[2][..]));
        // An entry whose read is cut short is neither.
        let mut judge = tally();
        let mut r = SceReader::new(&[2, 3]);
        let count =
            walk_chain::<Walk, FrameAny, _, 1>(&mut r, &mut (), &mut scan().judging(&mut judge));
        assert_eq!((count, judge.judged.as_slice()), (1, &[2][..]));
        // By a rule as data: an entry read past unshown is counted and judged,
        // as the walk of the list yields it; a refused one is neither.
        let rule = rule_of(&FRAME_ANY, plain(&ADMIT));
        let mut judge = tally();
        let mut hook = below_all();
        let mut r = SceReader::new(&[0x04, 0x0C, 0x08]);
        let count = hook.walk::<Walk, _, 1>(&mut r, rule, &mut scan().judging(&mut judge));
        assert_eq!(
            (count, judge.judged.as_slice()),
            (3, &[0x04, 0x0C, 0x08][..])
        );
        assert_eq!(hook.seen, [0x04, 0x08]);
        let mut judge = tally();
        let mut r = SceReader::new(&[0x04, 0x1C, 0x08]);
        let count = below_all().walk::<Walk, _, 1>(&mut r, rule, &mut scan().judging(&mut judge));
        assert_eq!((count, judge.judged.as_slice()), (1, &[0x04][..]));
    }

    /// Counts the entries a scan hands its judge.
    struct Counts(u32);

    impl Judge<Entry> for Counts {
        fn judge(&mut self, _entry: &Entry) {
            self.0 += 1;
        }
    }

    /// docs/adr/0225, D7, seventh amendment: the judge is a type of the scan's
    /// keep, so a scan calls its judge by its type and a scan handed none
    /// (`()`) holds no call of one. Each judge a scan is handed is handed every
    /// entry it counts, by the rule as data and as a type alike, and a pair of
    /// judges judges where either does.
    ///
    /// Turns red where `Kept::counted` leaves out the call of its judge, where
    /// `Judge::judges` says `()` judges or another judge does not, or where
    /// `Kept::keeps` hands no entry to a keep that judges and keeps nothing by
    /// rank.
    #[test]
    fn a_scan_calls_the_judge_its_keep_holds_by_its_type() {
        let frame: &'static [u8] = &[2, 3, 9, 4];
        let rule = rule_of(&FRAME_ANY, EVERY);
        let mut tallied = tally();
        let mut counted = Counts(0);
        let mut r = SceReader::new(frame);
        assert_eq!(
            walk_chain_with::<Walk, (), _, 1>(
                &mut r,
                &mut (),
                rule,
                &mut scan().judging(&mut tallied)
            ),
            3
        );
        let mut r = SceReader::new(frame);
        assert_eq!(
            walk_chain_with::<Walk, (), _, 1>(
                &mut r,
                &mut (),
                rule,
                &mut scan().judging(&mut counted)
            ),
            3
        );
        let mut r = SceReader::new(frame);
        assert_eq!(
            walk_chain_with::<Walk, (), _, 1>(&mut r, &mut (), rule, &mut scan()),
            3
        );
        assert_eq!(tallied.judged.as_slice(), &[2, 3, 4][..]);
        assert_eq!(counted.0, 3);
        let mut tallied = tally();
        let mut counted = Counts(0);
        let mut r = SceReader::new(frame);
        assert_eq!(
            walk_chain::<Walk, FrameAny, (), 1>(
                &mut r,
                &mut (),
                &mut scan().judging((&mut tallied, &mut counted))
            ),
            3
        );
        let mut r = SceReader::new(frame);
        assert_eq!(
            walk_chain::<Walk, FrameAny, (), 1>(&mut r, &mut (), &mut scan()),
            3
        );
        assert_eq!(tallied.judged.as_slice(), &[2, 3, 4][..]);
        assert_eq!(counted.0, 3);
        let mut counted = Counts(0);
        assert!(!Judge::<Entry>::judges(&()));
        assert!(Judge::<Entry>::judges(&&mut counted));
        assert!(Judge::<Entry>::judges(&((), &mut counted)));
        assert!(!Judge::<Entry>::judges(&((), ())));
        const { assert!(!<NoFirst as HoldsFirst<Entry>>::HOLDS) };
        const { assert!(<HeldFirst<'_, Entry> as HoldsFirst<Entry>>::HOLDS) };
    }

    /// docs/adr/0227, amendment of 2026-12-26: a scan reads each entry into one
    /// place and lends it from there to its hook and to its keep's judge, by a
    /// rule as a type and by a rule as data, judged by a set and by the
    /// document's own rules, so no step of a walk copies an entry to look at it.
    ///
    /// Turns red where a walker reads an entry as a value and binds it anew, or
    /// where `Kept::counted` takes the entry it judges.
    #[test]
    fn a_scan_lends_each_entry_from_the_one_place_it_was_read_into() {
        use core::cell::Cell;
        /// The hook and the judge of a scan by [`PlaceWalk`]: where the last
        /// entry was read into, and how many times one was lent from there.
        #[derive(Clone, Copy)]
        struct Lends<'c> {
            read_at: &'c Cell<usize>,
            lent: &'c Cell<u32>,
        }
        impl Lends<'_> {
            fn lent(&self, entry: &Entry) {
                assert_eq!(
                    core::ptr::from_ref(entry).addr(),
                    self.read_at.get(),
                    "an entry is lent from another place than it was read into"
                );
                self.lent.set(self.lent.get() + 1);
            }
        }
        impl<'f> ChainHook<'f, Entry> for Lends<'_> {
            fn entry(
                &mut self,
                _site: ChainSite,
                entry: &Entry,
                _bytes: &'f [u8],
            ) -> Result<(), EntryRefused> {
                self.lent(entry);
                Ok(())
            }
        }
        impl Judge<Entry> for Lends<'_> {
            fn judge(&mut self, entry: &Entry) {
                self.lent(entry);
            }
        }
        /// [`Walk`], noting where it reads each entry.
        struct PlaceWalk;
        impl ListWalk<1> for PlaceWalk {
            type Entry<'b> = Entry;

            fn read<'b>(r: &mut SceReader<'b>, a: &[u8; 1]) -> Entry {
                read_entry(r, a)
            }

            fn advance(e: &Entry, a: &mut [u8; 1]) {
                carry_second_bit(e, a);
            }
        }
        impl<'f, 'c> ListWalkWith<'f, Lends<'c>, 1> for PlaceWalk {
            fn read_into_with(
                r: &mut SceReader<'f>,
                out: &mut Entry,
                a: &[u8; 1],
                hook: &mut Lends<'c>,
            ) {
                hook.read_at.set(core::ptr::from_mut(out).addr());
                *out = read_entry(r, a);
            }
        }
        // Identities 2, 5 and 1 of [`ADMIT`], each shown, to the end of the
        // frame.
        const FRAME: &[u8] = &[0x08, 0x14, 0x04];
        let (read_at, lent) = (Cell::new(0), Cell::new(0));
        let lends = Lends {
            read_at: &read_at,
            lent: &lent,
        };
        // Each of the three entries is lent to the hook and to the judge.
        let mut hook = lends;
        let count = walk_chain::<PlaceWalk, FrameAny, _, 1>(
            &mut SceReader::new(FRAME),
            &mut hook,
            &mut scan().judging(lends),
        );
        assert_eq!((count, lent.take()), (3, 6), "by a rule as a type");
        let rule = rule_of(&FRAME_ANY, plain(&ADMIT));
        let count = walk_chain_with::<PlaceWalk, _, _, 1>(
            &mut SceReader::new(FRAME),
            &mut hook,
            rule,
            &mut scan().judging(lends),
        );
        assert_eq!((count, lent.take()), (3, 6), "judged by a set");
        let count = walk_chain_by_document::<PlaceWalk, _, _, 1>(
            &mut SceReader::new(FRAME),
            &mut hook,
            rule,
            &mut scan().judging(lends),
        );
        assert_eq!((count, lent.take()), (3, 6), "judged by the document");
    }

    /// The head's bits 5 and 6 hold the value 3 on an entry of the reserved
    /// encoding.
    const RESERVED: u8 = 0x60;

    /// The walk of a list of targets, each one byte, 0 to 2, that carries
    /// nothing: what a generated target codec's lists read its view by.
    struct TargetWalk;

    impl ListWalk<0> for TargetWalk {
        type Entry<'b> = u8;

        fn read<'b>(r: &mut SceReader<'b>, _args: &[u8; 0]) -> u8 {
            let value = r.take_array::<1>()[0];
            if value > 2 {
                r.fail(CodecError::UndeclaredEnumValue);
            }
            value
        }

        fn advance(_entry: &u8, _args: &mut [u8; 0]) {}
    }

    /// The walk of a codec of no field: its view reads nothing, so every byte
    /// of a body read by it is unread.
    struct EmptyWalk;

    impl ListWalk<0> for EmptyWalk {
        type Entry<'b> = ();

        fn read<'b>(_r: &mut SceReader<'b>, _args: &[u8; 0]) {}

        fn advance(_entry: &(), _args: &mut [u8; 0]) {}
    }

    /// The bodies of the chains over [`Entry`] (docs/adr/0199, D4), past the
    /// head, as the generated bodies of an entry codec read them: the codec
    /// `"target"` ([`TargetWalk`]) at the number 0, and the codec `"empty"`, of
    /// no field ([`EmptyWalk`]), at 1. Its table holds the numbers of three
    /// admissions of two ranks, end to end: at 0, identity 1, of rank 0, read as
    /// a target and identity 2, of rank 1, by the codec of no field, which the
    /// chain at [`SITE`] reads by ([`RULED_READING`]); at 2, the two swapped;
    /// at 4, identity 1 read by none and identity 2 by the codec of no field. A
    /// set that names `"empty"` for identity 1, or `"target"` for identity 2,
    /// reads it by that one instead. The views of its chains keep bodies as
    /// views of both codecs ([`KeptView`]).
    enum Bodies {}

    /// The places the views of the chains over [`Entry`] keep bodies in, as the
    /// sum a set's bodies state ([`ChainBodies::Keeps`]): one arm for each codec
    /// of [`Bodies`].
    enum KeptView<'n> {
        Target(&'n mut Maybe<u8>),
        Empty(&'n mut Maybe<()>),
    }

    impl KeptPlace for KeptView<'_> {
        fn leave_none(&mut self) {
            match self {
                Self::Target(at) => **at = Maybe::none(),
                Self::Empty(at) => **at = Maybe::none(),
            }
        }
    }

    impl ChainBodies for Bodies {
        const CODECS: &'static [&'static str] = &["target", "empty"];
        const NUMBERS: &'static [u8] = &[0, 1, 1, 0, NO_PLACE, 1];

        type Keeps<'n, 'f: 'n> = KeptBodies<'n, KeptView<'n>>;

        fn judge<'n, 'f: 'n>(
            number: u8,
            reader: &mut SceReader<'f>,
            place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> bool {
            match number {
                0 => judge_body_in_place::<TargetWalk>(
                    reader,
                    match place {
                        Some(KeptView::Target(at)) => Some(&mut **at),
                        _ => None,
                    },
                    |reader, view| *view = TargetWalk::read(reader, &[]),
                ),
                1 => judge_kept_body::<EmptyWalk>(
                    reader,
                    match place {
                        Some(KeptView::Empty(at)) => Some(&mut **at),
                        _ => None,
                    },
                ),
                _ => false,
            }
        }
    }

    impl<'f, H> ChainBodiesShown<'f, H> for Bodies
    where
        H: ?Sized + BodyHook<'f, u8> + BodyHook<'f, ()>,
    {
        const SHOWN: bool = <H as BodyHook<'f, u8>>::SHOWS || <H as BodyHook<'f, ()>>::SHOWS;

        fn read<'n>(
            reader: &mut SceReader<'f>,
            hook: &mut H,
            entry_of: (ChainSite, u64),
            number: u8,
            body: &'f [u8],
            refuse_unread: bool,
            place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> Result<(), RefusedFor>
        where
            'f: 'n,
        {
            match number {
                0 => read_known_body::<TargetWalk>(body, refuse_unread).map(|view| {
                    show_body(reader, hook, entry_of, &view, body);
                    if let Some(KeptView::Target(at)) = place {
                        at.set(view);
                    }
                }),
                1 => read_known_body::<EmptyWalk>(body, refuse_unread).map(|view| {
                    show_body(reader, hook, entry_of, &view, body);
                    if let Some(KeptView::Empty(at)) = place {
                        at.set(view);
                    }
                }),
                _ => Ok(()),
            }
        }
    }

    /// The reserved encoding of the chain (docs/adr/0199, D2).
    const RULES: &ChainRules = &ChainRules::new().reserving(Span::range(5, 2), 3);

    /// The identities 1 and 2 of [`ADMIT`], not marked mandatory, judged by
    /// [`RULES`] besides, whose bodies [`Bodies`] reads.
    const RULED: ChainAdmit = ChainAdmit::new(
        &[(1, Repeat::Last), (2, Repeat::Refuse)],
        Span::range(2, 3),
        Span::range(4, 1),
    )
    .ruled(RULES);

    /// [`RULED`], the body of each rank read by [`Bodies`] at the numbers its
    /// table holds from 0.
    const RULED_READING: ChainAdmit = RULED.reading(0, 1);

    /// [`RULES`], the value they reserve refused by the chain's own document
    /// (docs/adr/0199, D2).
    const REFUSING_RULES: &ChainRules = &ChainRules::new()
        .reserving(Span::range(5, 2), 3)
        .refusing_reserved();

    /// [`RULED_READING`], the chain's document refusing its reserved value.
    const REFUSING: ChainAdmit = RULED_READING.ruled(REFUSING_RULES);

    /// [`SOLE_ONCE`], the chain's document refusing its reserved value.
    const SOLE_REFUSING: ChainAdmit = SOLE_ONCE.ruled(REFUSING_RULES);

    /// The tables of a set two of whose chains refuse the value they reserve
    /// by their own documents, beside the two that say nothing of it: the scans
    /// of [`Tables`], no chain of which does.
    struct Refusing;

    impl ChainTables for Refusing {
        const SCANS: &'static [ChainScanTable] = Tables::SCANS;
        const ADMITS: &'static [ChainAdmit] = &[REFUSING, RULED_READING, SOLE_REFUSING, SOLE_ONCE];
        const PLACES: &'static [u8] = &[];
    }

    /// The strict set: every rule refuses.
    static STRICT: AdmissionSet = AdmissionSet {
        refuse_unknown_mandatory: true,
        refuse_unknown: false,
        reserved: ReservedRule::Refuse,
        refuse_unread_body: true,
        bodies: &[],
    };

    /// The set that reads past an unknown mandatory entry, as a reader of
    /// discovery traffic may.
    static READ_PAST: AdmissionSet = AdmissionSet {
        refuse_unknown_mandatory: false,
        ..AdmissionSet::DOCUMENT
    };

    /// What a scan under a set answers: the count, the verdict, the heads
    /// shown and the entry refused.
    type Judged = (
        u32,
        Result<(), CodecError>,
        heapless::Vec<u8, 8>,
        Option<RefusedEntry>,
    );

    /// Scan `bytes` by [`FRAME_ANY`] and [`RULED`] under `set`, the bodies read by
    /// [`Bodies`]: the count, the verdict, the heads shown and the entry refused.
    fn scan_under(set: &'static AdmissionSet, bytes: &'static [u8]) -> Judged {
        scan_under_by::<Bodies>(set, bytes)
    }

    /// [`scan_under`], the bodies read by `B`.
    fn scan_under_by<B>(set: &'static AdmissionSet, bytes: &'static [u8]) -> Judged
    where
        B: for<'f> ChainBodiesShown<'f, Below>,
    {
        let mut hook = below_all();
        let mut r = SceReader::new(bytes).admitting(set);
        let count = scan_through(&mut r, &FRAME_ANY, reading::<B>(&RULED_READING), &mut hook);
        let refusal = r.refused().map(|(site, refused)| {
            assert_eq!(site, SITE);
            refused
        });
        (count, r.verdict(), hook.seen, refusal)
    }

    fn refused(identity: u64, mandatory: bool, why: Refusal) -> Option<RefusedEntry> {
        Some(RefusedEntry {
            identity,
            mandatory,
            why,
        })
    }

    #[test]
    fn the_document_set_reads_as_the_admission_read_before_any_set() {
        assert_eq!(AdmissionSet::default(), AdmissionSet::DOCUMENT);
        // A reader that names no set carries the document's: the
        // reserved encoding read, an unknown mandatory entry refused.
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&RULED), &[RESERVED | 0x08], &mut ()),
            (1, Ok(()), 0)
        );
        assert_eq!(
            scan_admitting(&FRAME_ANY, plain(&RULED), &[0x1C], &mut ()),
            (0, Err(CodecError::ChainEntryRefused), 0)
        );
    }

    #[test]
    fn a_set_that_refuses_the_reserved_value_refuses_it_first_whatever_the_entry_is() {
        // A known identity of the reserved encoding.
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[RESERVED | 0x08]),
            (1, Ok(()), heapless::Vec::from_slice(&[0x68]).unwrap(), None)
        );
        assert_eq!(
            scan_under(&STRICT, &[RESERVED | 0x08]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(2, false, Refusal::Reserved)
            )
        );
        // An unknown one, not marked mandatory: read past by the document's
        // set, refused by the strict one.
        assert_eq!(scan_under(&AdmissionSet::DOCUMENT, &[RESERVED | 0x0C]).0, 1);
        assert_eq!(
            scan_under(&STRICT, &[RESERVED | 0x0C]).3,
            refused(3, false, Refusal::Reserved)
        );
        // An unknown one marked mandatory: the reserved value is judged first.
        // The identity refused is whole, its mark with it.
        assert_eq!(
            scan_under(&STRICT, &[RESERVED | 0x1C]).3,
            refused(7, true, Refusal::Reserved)
        );
    }

    #[test]
    fn a_set_chooses_whether_an_unknown_mandatory_entry_is_refused_or_read_past() {
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[0x1C]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(7, true, Refusal::UnknownMandatory)
            )
        );
        // Read past and counted, not shown.
        assert_eq!(
            scan_under(&READ_PAST, &[0x1C, 0x08]),
            (2, Ok(()), heapless::Vec::from_slice(&[0x08]).unwrap(), None)
        );
    }

    /// docs/adr/0199, amendment of 2026-12-17: a set that refuses every entry
    /// its chain does not know refuses one not marked mandatory, and says so;
    /// one marked is refused as it was, whether the set refuses the marked ones
    /// besides or not; a known entry and an entry of the reserved value are
    /// judged as by the set it was made of.
    ///
    /// Turns red where `ChainAdmit::judge` reads an unknown entry past without
    /// asking `AdmissionSet::refuse_unknown`, or asks it before the entry's mark.
    #[test]
    fn a_set_may_refuse_every_entry_its_chain_does_not_know() {
        static CLOSED: AdmissionSet = AdmissionSet::DOCUMENT.refusing_unknown();
        static CLOSED_OF_READ_PAST: AdmissionSet = READ_PAST.refusing_unknown();
        // 0x0C is identity 3, which the chain does not know, not marked.
        let shown = |heads: &[u8]| heapless::Vec::from_slice(heads).unwrap();
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[0x0C, 0x08]),
            (2, Ok(()), shown(&[0x08]), None)
        );
        for set in [&CLOSED, &CLOSED_OF_READ_PAST] {
            assert_eq!(
                scan_under(set, &[0x08, 0x0C]),
                (
                    1,
                    Err(CodecError::ChainEntryRefused),
                    shown(&[0x08]),
                    refused(3, false, Refusal::Unknown)
                )
            );
            assert_eq!(
                scan_under(set, &[0x1C]),
                (
                    0,
                    Err(CodecError::ChainEntryRefused),
                    shown(&[]),
                    refused(7, true, Refusal::UnknownMandatory)
                )
            );
            assert_eq!(
                scan_under(set, &[RESERVED | 0x08]),
                (1, Ok(()), shown(&[0x68]), None)
            );
        }
    }

    #[test]
    fn a_known_identitys_body_is_read_by_its_codec_and_its_refusal_is_the_frames() {
        // Identity 1 with its byte: a target of 2 is read, one of 3 refused as
        // its codec refuses it.
        assert_eq!(
            scan_under(&STRICT, &[0x05, 0x02]),
            (1, Ok(()), heapless::Vec::from_slice(&[0x05]).unwrap(), None)
        );
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[0x05, 0x03]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(
                    1,
                    false,
                    Refusal::MalformedBody(CodecError::UndeclaredEnumValue)
                )
            )
        );
        // No byte: the body is short.
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[0x04]).3,
            refused(1, false, Refusal::MalformedBody(CodecError::NeedMoreBytes))
        );
    }

    #[test]
    fn a_set_chooses_whether_the_bytes_a_body_leaves_unread_are_refused() {
        // Identity 2 carries a byte its body codec reads none of.
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[0x09, 0x07]),
            (1, Ok(()), heapless::Vec::from_slice(&[0x09]).unwrap(), None)
        );
        assert_eq!(
            scan_under(&STRICT, &[0x09, 0x07]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(2, false, Refusal::UnreadBody)
            )
        );
        // Without the byte, nothing is unread.
        assert_eq!(scan_under(&STRICT, &[0x08]).1, Ok(()));
    }

    #[test]
    fn a_repeat_is_refused_before_its_body_is_read() {
        assert_eq!(
            scan_under(&STRICT, &[0x08, 0x09, 0x07]).3,
            refused(2, false, Refusal::Repeated)
        );
    }

    /// docs/adr/0225, D7, amendment of 2026-12-20: the runtime's walkers judge
    /// an entry by one call, `ChainAdmit::admit`, and a walker a hook names
    /// takes the steps `ChainAdmit::rank_of` and then `ChainAdmit::admits` or
    /// `ChainAdmit::judge`. Each answers the same of every entry: the rank, the
    /// verdict, the entry refused and what is noted of the entries before it,
    /// for every verdict of the judgement the order of ADR 0199 D5 fixes (a
    /// known entry, a repeat, an unknown entry marked mandatory or not, the
    /// reserved value) under every set that tells them apart. The body of a
    /// known entry is read after either, by the rule's body step
    /// (`ChainSiteRule::read_body`), which no step of the judgement reads.
    ///
    /// Turns red where the one call and the steps judge an entry otherwise:
    /// where `ChainAdmit::admit` reads another rank or identity than
    /// `ChainAdmit::rank_of` and `ChainAdmit::identity`, or where a step
    /// leaves out a part of the judgement the call holds.
    #[test]
    fn the_steps_of_a_judgement_answer_what_its_one_call_answers() {
        static CLOSED: AdmissionSet = AdmissionSet::DOCUMENT.refusing_unknown();
        /// The carrier of each entry of identity 1, of 2, of 2 again, of 3, of
        /// 7 marked mandatory, of 2 in the reserved encoding, and of 1 again.
        const ENTRIES: [u64; 7] = [0x05, 0x09, 0x08, 0x0C, 0x1C, 0x68, 0x04];
        for set in [&AdmissionSet::DOCUMENT, &STRICT, &READ_PAST, &CLOSED] {
            let (mut by_call, mut by_admits, mut by_judge) = (0u64, 0u64, 0u64);
            for carrier in ENTRIES {
                let mut called = SceReader::new(&[]).admitting(set);
                let admitted = RULED.admit(&mut called, SITE, carrier, &mut by_call);
                let rank = RULED.rank_of(carrier);
                let mut stepped = SceReader::new(&[]).admitting(set);
                let shown = RULED.admits(&mut stepped, SITE, carrier, rank, &mut by_admits);
                let judged = RULED.judge(set, carrier, rank, &mut by_judge);
                let refused = called.refused().map(|(_, refused)| refused);
                assert_eq!(
                    (admitted, refused),
                    (
                        EntryAdmitted {
                            shown,
                            rank: if stepped.failed() { None } else { rank },
                        },
                        stepped.refused().map(|(_, refused)| refused)
                    ),
                    "{set:?}: {carrier:#x}"
                );
                assert_eq!(
                    judged,
                    refused.map_or(Ok(admitted.shown), Err),
                    "{set:?}: {carrier:#x}"
                );
                assert_eq!(
                    (by_admits, by_judge),
                    (by_call, by_call),
                    "{set:?}: {carrier:#x}"
                );
            }
        }
    }

    /// The identities whose repeat the chain refuses are the only ones its
    /// admission notes it has read, as its constant says of each rank where the
    /// program is compiled (`ChainAdmit::new`): a chain whose document keeps
    /// the last of every repeat notes nothing however often each identity
    /// repeats, whether its admission holds its identities a bit each or
    /// listed, and shows every entry; one that refuses the repeat of some notes
    /// those alone.
    ///
    /// Turns red where the judgement notes an identity whose repeat the
    /// document keeps the last of, or stops noting one whose repeat it refuses.
    #[test]
    fn an_admission_notes_only_the_identities_whose_repeat_it_refuses() {
        static DENSE_LAST: ChainAdmit = ChainAdmit::new(
            &[(1, Repeat::Last), (2, Repeat::Last), (5, Repeat::Last)],
            Span::range(2, 3),
            Span::range(4, 1),
        );
        static LISTED_LAST: ChainAdmit =
            ChainAdmit::new(&HIGH_LAST, Span::range(0, 8), Span::range(6, 1));
        static LISTED_ALTERNATE: ChainAdmit =
            ChainAdmit::new(&HIGH_ALTERNATE, Span::range(0, 8), Span::range(6, 1));
        assert!(matches!(DENSE_LAST.known, Known::Dense { .. }));
        assert!(matches!(LISTED_LAST.known, Known::Listed { .. }));
        // Identities 1, 2 and 5 of the first, each read twice.
        let dense: &[u64] = &[0x04, 0x08, 0x14, 0x04, 0x08, 0x14];
        for (admit, carriers) in [(&DENSE_LAST, dense), (&LISTED_LAST, &HIGH[..])] {
            let mut reader = SceReader::new(&[]);
            let mut seen = 0;
            for _ in 0..2 {
                for &carrier in carriers {
                    let admitted = admit.admit(&mut reader, SITE, carrier, &mut seen);
                    assert!(admitted.shown && admitted.rank.is_some(), "{carrier:#x}");
                }
            }
            assert_eq!((seen, reader.verdict()), (0, Ok(())));
        }
        // [`ADMIT`] refuses the repeat of 2 alone, of rank 1; the alternate
        // list refuses that of its second and fourth identities.
        let mut seen = 0;
        for carrier in [0x04, 0x08, 0x14, 0x04] {
            let mut reader = SceReader::new(&[]);
            assert!(ADMIT.admit(&mut reader, SITE, carrier, &mut seen).shown);
        }
        assert_eq!(seen, 0b010);
        let mut seen = 0;
        for carrier in HIGH {
            let mut reader = SceReader::new(&[]);
            assert!(
                LISTED_ALTERNATE
                    .admit(&mut reader, SITE, carrier, &mut seen)
                    .shown
            );
        }
        assert_eq!(seen, 0b01010);
    }

    /// An entry of a known identity whose body no codec reads is shown without
    /// a body read, where the chain reads the body of another identity: the
    /// bytes after its carrier are no body, so a set that refuses a body's
    /// unread bytes refuses none of them, while the body of the identity its
    /// bodies name is read and judged as before.
    ///
    /// Turns red where the walker reads, for an identity the chain's bodies
    /// name no codec of, the body of another, or none for the identity they
    /// name.
    #[test]
    fn an_identity_whose_body_no_codec_reads_is_shown_unread_beside_one_whose_body_is_read() {
        /// The bodies of a chain that reads the body of identity 1 alone, by the
        /// codec numbered 0.
        enum OneBody {}

        impl ChainBodies for OneBody {
            const CODECS: &'static [&'static str] = &["target"];
            const NUMBERS: &'static [u8] = &[0, NO_PLACE];

            type Keeps<'n, 'f: 'n> = ();

            fn judge<'n, 'f: 'n>(
                number: u8,
                reader: &mut SceReader<'f>,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> bool {
                match number {
                    0 => judge_known_body::<TargetWalk>(reader),
                    _ => false,
                }
            }
        }

        impl<'f, H: ?Sized + BodyHook<'f, u8>> ChainBodiesShown<'f, H> for OneBody {
            const SHOWN: bool = H::SHOWS;

            fn read<'n>(
                reader: &mut SceReader<'f>,
                hook: &mut H,
                entry_of: (ChainSite, u64),
                number: u8,
                body: &'f [u8],
                refuse_unread: bool,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> Result<(), RefusedFor>
            where
                'f: 'n,
            {
                match number {
                    0 => read_known_body::<TargetWalk>(body, refuse_unread)
                        .map(|view| show_body(reader, hook, entry_of, &view, body)),
                    _ => Ok(()),
                }
            }
        }

        let walked = |bytes: &'static [u8]| {
            let mut r = SceReader::new(bytes).admitting(&STRICT);
            let count = scan_through(
                &mut r,
                &FRAME_ANY,
                reading::<OneBody>(&KNOWS_TWO),
                &mut below_all(),
            );
            (count, r.refused().map(|(_, refused)| refused.why))
        };
        // Identity 2 with a byte after its carrier: no body, nothing unread.
        assert_eq!(walked(&[0x09, 0x07]), (1, None));
        // Identity 1: its body is a target, read and refused as its codec says.
        assert_eq!(walked(&[0x05, 0x02]), (1, None));
        assert_eq!(
            walked(&[0x05, 0x03]),
            (
                0,
                Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue))
            )
        );
    }

    /// docs/adr/0100, §8, amendment of 2026-12-25: the rule of a body's codec
    /// that refused a tag is answered beside the entry whose body it is, where
    /// the frame was read from, whether a hook looks at the body or none does,
    /// and an entry no rule of its body's codec refused answers none.
    ///
    /// Turns red where `body_verdict` leaves the rule in the body's own reader,
    /// or `record_refusal` or `SceReader::refuse_entry` drops it.
    #[test]
    fn the_rule_that_refused_a_tag_of_a_body_is_answered_beside_its_entry() {
        /// The walk of a codec whose variant's rule of the ordinal 1 refuses
        /// every tag past 2.
        struct RefusingWalk;

        impl ListWalk<0> for RefusingWalk {
            type Entry<'b> = u8;

            fn read<'b>(r: &mut SceReader<'b>, _args: &[u8; 0]) -> u8 {
                let tag = r.take_array::<1>()[0];
                if tag > 2 {
                    r.refuse_tag(1);
                }
                tag
            }

            fn advance(_entry: &u8, _args: &mut [u8; 0]) {}
        }

        /// The bodies of a chain that reads the body of identity 1 by
        /// [`RefusingWalk`].
        enum Refusing {}

        impl ChainBodies for Refusing {
            const CODECS: &'static [&'static str] = &["refusing"];
            const NUMBERS: &'static [u8] = &[0, NO_PLACE];

            type Keeps<'n, 'f: 'n> = ();

            fn judge<'n, 'f: 'n>(
                number: u8,
                reader: &mut SceReader<'f>,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> bool {
                match number {
                    0 => judge_known_body::<RefusingWalk>(reader),
                    _ => false,
                }
            }
        }

        impl<'f, H: ?Sized + BodyHook<'f, u8>> ChainBodiesShown<'f, H> for Refusing {
            const SHOWN: bool = H::SHOWS;

            fn read<'n>(
                reader: &mut SceReader<'f>,
                hook: &mut H,
                entry_of: (ChainSite, u64),
                number: u8,
                body: &'f [u8],
                refuse_unread: bool,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> Result<(), RefusedFor>
            where
                'f: 'n,
            {
                match number {
                    0 => read_known_body::<RefusingWalk>(body, refuse_unread)
                        .map(|view| show_body(reader, hook, entry_of, &view, body)),
                    _ => Ok(()),
                }
            }
        }

        fn walked<H>(bytes: &'static [u8], hook: &mut H) -> (Option<Refusal>, Option<u8>)
        where
            H: for<'f> ChainHook<'f, Entry> + for<'f> BodyHook<'f, u8>,
        {
            let mut r = SceReader::new(bytes).admitting(&STRICT);
            scan_through(&mut r, &FRAME_ANY, reading::<Refusing>(&KNOWS_TWO), hook);
            (
                r.refused().map(|(_, refused)| refused.why),
                r.refused_rule(),
            )
        }

        let refused = (
            Some(Refusal::MalformedBody(CodecError::TagRefused)),
            Some(1),
        );
        // No hook looks at the body, and one does.
        assert_eq!(walked(&[0x05, 0x03], &mut below_all()), refused);
        assert_eq!(walked(&[0x05, 0x03], &mut Bodied::default()), refused);
        // A body cut short, and an entry the chain does not know, marked
        // mandatory: no rule of a body's codec refused either.
        assert_eq!(
            walked(&[0x04], &mut below_all()),
            (
                Some(Refusal::MalformedBody(CodecError::NeedMoreBytes)),
                None
            )
        );
        assert_eq!(
            walked(&[0x1C], &mut below_all()),
            (Some(Refusal::UnknownMandatory), None)
        );
        assert_eq!(walked(&[0x05, 0x02], &mut below_all()), (None, None));
    }

    /// The reads of a body by [`CountedWalk`], which one test alone reads by.
    static BODY_READS: core::sync::atomic::AtomicU32 = core::sync::atomic::AtomicU32::new(0);

    /// [`TargetWalk`], each read of a body by it counted in [`BODY_READS`].
    struct CountedWalk;

    impl ListWalk<0> for CountedWalk {
        type Entry<'b> = u8;

        fn read<'b>(r: &mut SceReader<'b>, args: &[u8; 0]) -> u8 {
            BODY_READS.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
            <TargetWalk as ListWalk<0>>::read(r, args)
        }

        fn advance(_entry: &u8, _args: &mut [u8; 0]) {}
    }

    /// The bodies of a chain whose identity 1, of rank 0, is a target read by
    /// [`CountedWalk`], the codec numbered 0, and whose identity 2 is read by
    /// none.
    enum CountedBodies {}

    impl ChainBodies for CountedBodies {
        const CODECS: &'static [&'static str] = &[];
        const NUMBERS: &'static [u8] = &[0, NO_PLACE];

        type Keeps<'n, 'f: 'n> = ();

        fn judge<'n, 'f: 'n>(
            number: u8,
            reader: &mut SceReader<'f>,
            _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> bool {
            match number {
                0 => judge_known_body::<CountedWalk>(reader),
                _ => false,
            }
        }
    }

    impl<'f, H: ?Sized + BodyHook<'f, u8>> ChainBodiesShown<'f, H> for CountedBodies {
        const SHOWN: bool = H::SHOWS;

        fn read<'n>(
            reader: &mut SceReader<'f>,
            hook: &mut H,
            entry_of: (ChainSite, u64),
            number: u8,
            body: &'f [u8],
            refuse_unread: bool,
            _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> Result<(), RefusedFor>
        where
            'f: 'n,
        {
            match number {
                0 => read_known_body::<CountedWalk>(body, refuse_unread)
                    .map(|view| show_body(reader, hook, entry_of, &view, body)),
                _ => Ok(()),
            }
        }
    }

    /// [`RULED`], the body of each rank read by [`CountedBodies`] at the
    /// numbers its table holds from 0: identity 1's by [`CountedWalk`],
    /// identity 2's by none.
    const RULED_COUNTED: ChainAdmit = RULED.reading(0, 1);

    /// What a hook is shown, in the order it is shown it: each body, its
    /// identity, its view and the bytes it occupies, and each entry's head.
    #[derive(Default)]
    struct Bodied {
        shown: heapless::Vec<Shown, 16>,
        /// The identity of the body it refuses, where it refuses one.
        refusing: Option<u64>,
    }

    /// One show to a [`Bodied`].
    #[derive(Debug, Clone, Copy, PartialEq)]
    enum Shown {
        Body(u64, u8, usize),
        Entry(u8),
    }

    impl<'f> ChainHook<'f, Entry> for Bodied {
        fn entry(
            &mut self,
            _site: ChainSite,
            entry: &Entry,
            _bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            let _ = self.shown.push(Shown::Entry(entry.head));
            Ok(())
        }
    }

    impl<'f> BodyHook<'f, u8> for Bodied {
        const SHOWS: bool = true;

        fn body(
            &mut self,
            site: ChainSite,
            id: u64,
            body: &u8,
            bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            assert_eq!(site, SITE);
            let _ = self.shown.push(Shown::Body(id, *body, bytes.len()));
            if self.refusing == Some(id) {
                Err(EntryRefused)
            } else {
                Ok(())
            }
        }
    }

    /// Looks at no body read by the codec of no field.
    impl<'f> BodyHook<'f, ()> for Bodied {
        const SHOWS: bool = false;
    }

    /// docs/adr/0225, D7, amendment of 2026-12-20: in one walk, the body of
    /// each entry of a known identity a codec reads is read once, by the read
    /// that judges it, and the view that read answers is the one the hook is
    /// shown, before the entry; no body of an entry the admission refuses, or
    /// of an observer's read, which judges none, is read. A refusal of the
    /// body by the hook is the frame's, as a refusal of an entry is.
    ///
    /// Turns red where a known body is read twice in a walk (by the judgement
    /// and again for the hook, or by the hook itself), where the hook is shown
    /// another view than the read judged, or where a body is read before its
    /// entry's repeat is judged.
    #[test]
    fn a_known_body_is_read_once_in_a_walk_and_its_view_is_the_hooks() {
        use core::sync::atomic::Ordering;
        let walk = |r: &mut SceReader<'static>, hook: &mut Bodied| {
            BODY_READS.store(0, Ordering::Relaxed);
            let count = scan_through(
                r,
                &FRAME_ANY,
                reading::<CountedBodies>(&RULED_COUNTED),
                hook,
            );
            (count, r.verdict(), BODY_READS.load(Ordering::Relaxed))
        };
        // Identity 1 with the targets 2 and 1, then identity 2 twice, whose
        // repeat is refused: two bodies read, each once, each shown before its
        // entry; the repeat is refused, and nothing of it read.
        let mut hook = Bodied::default();
        let mut r = SceReader::new(&[0x05, 0x02, 0x05, 0x01, 0x08, 0x08]);
        assert_eq!(
            walk(&mut r, &mut hook),
            (3, Err(CodecError::ChainEntryRefused), 2)
        );
        assert_eq!(
            hook.shown.as_slice(),
            &[
                Shown::Body(1, 2, 1),
                Shown::Entry(0x05),
                Shown::Body(1, 1, 1),
                Shown::Entry(0x05),
                Shown::Entry(0x08),
            ][..]
        );
        assert_eq!(
            r.refused().map(|(_, refused)| refused.why),
            Some(Refusal::Repeated)
        );
        // A body its codec refuses is read once, refuses the entry, and is not
        // shown, nor is its entry.
        let mut hook = Bodied::default();
        let mut r = SceReader::new(&[0x05, 0x03]);
        assert_eq!(
            walk(&mut r, &mut hook),
            (0, Err(CodecError::ChainEntryRefused), 1)
        );
        assert!(hook.shown.is_empty());
        // The hook's refusal of a body is the frame's, and its entry is not
        // shown.
        let mut hook = Bodied {
            refusing: Some(1),
            ..Bodied::default()
        };
        let mut r = SceReader::new(&[0x05, 0x02, 0x08]);
        assert_eq!(
            walk(&mut r, &mut hook),
            (0, Err(CodecError::ChainEntryRefused), 1)
        );
        assert_eq!(hook.shown.as_slice(), &[Shown::Body(1, 2, 1)][..]);
        // An observer's read judges nothing, so it reads no body.
        let mut hook = Bodied::default();
        let mut r = SceReader::new(&[0x05, 0x03]).observing();
        assert_eq!(walk(&mut r, &mut hook), (1, Ok(()), 0));
        assert_eq!(hook.shown.as_slice(), &[Shown::Entry(0x05)][..]);
    }

    /// docs/adr/0225, D7, fifth amendment: a hook none of whose body hooks
    /// shows anything has each body judged by the bodies of the chain's set
    /// alone ([`judge_entry_body`]), read once by its codec's walk and refused
    /// as the read that shows a body refuses it, the view dropped; a hook that
    /// shows a body has it read for it ([`read_entry_body`]). Whether a walk
    /// takes the one or the other is a constant of the bodies and the hook.
    ///
    /// Turns red where `body_step` judges a body for a hook that shows one, or
    /// reads one for a hook that shows none; where `ChainBodiesShown::SHOWN`
    /// holds for a hook all of whose body hooks are empty; or where the
    /// judgement reads a body twice, reads none, or drops its refusal.
    #[test]
    fn a_hook_that_shows_no_body_has_each_body_judged_once_without_it() {
        use core::sync::atomic::{AtomicU32, Ordering};
        /// The reads of a body by [`JudgedWalk`], which this test alone reads
        /// by.
        static JUDGED: AtomicU32 = AtomicU32::new(0);
        /// [`TargetWalk`], each read counted in [`JUDGED`].
        struct JudgedWalk;
        impl ListWalk<0> for JudgedWalk {
            type Entry<'b> = u8;

            fn read<'b>(r: &mut SceReader<'b>, args: &[u8; 0]) -> u8 {
                JUDGED.fetch_add(1, Ordering::Relaxed);
                <TargetWalk as ListWalk<0>>::read(r, args)
            }

            fn advance(_entry: &u8, _args: &mut [u8; 0]) {}
        }
        /// The bodies of a chain whose identity 1, of rank 0, is a target read
        /// by [`JudgedWalk`], and whose identity 2 is read by none.
        enum JudgedBodies {}
        impl ChainBodies for JudgedBodies {
            const CODECS: &'static [&'static str] = &[];
            const NUMBERS: &'static [u8] = &[0, NO_PLACE];

            type Keeps<'n, 'f: 'n> = ();

            fn judge<'n, 'f: 'n>(
                number: u8,
                reader: &mut SceReader<'f>,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> bool {
                match number {
                    0 => judge_known_body::<JudgedWalk>(reader),
                    _ => false,
                }
            }
        }
        impl<'f, H: ?Sized + BodyHook<'f, u8>> ChainBodiesShown<'f, H> for JudgedBodies {
            const SHOWN: bool = H::SHOWS;

            fn read<'n>(
                _reader: &mut SceReader<'f>,
                _hook: &mut H,
                _entry_of: (ChainSite, u64),
                _number: u8,
                _body: &'f [u8],
                _refuse_unread: bool,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> Result<(), RefusedFor>
            where
                'f: 'n,
            {
                panic!("a hook that shows no body has no body read for it")
            }
        }
        const {
            assert!(!<JudgedBodies as ChainBodiesShown<'static, Below>>::SHOWN);
            assert!(<JudgedBodies as ChainBodiesShown<'static, Bodied>>::SHOWN);
            assert!(!<() as ChainBodiesShown<'static, Bodied>>::SHOWN);
        }
        let walk = |bytes: &'static [u8]| {
            JUDGED.store(0, Ordering::Relaxed);
            let mut hook = below_all();
            let mut r = SceReader::new(bytes);
            let count = scan_through(
                &mut r,
                &FRAME_ANY,
                reading::<JudgedBodies>(&RULED_COUNTED),
                &mut hook,
            );
            (
                count,
                r.refused().map(|(_, refused)| refused.why),
                JUDGED.load(Ordering::Relaxed),
                hook.seen,
            )
        };
        // Identity 1 with the targets 2 and 1, then identity 2: two bodies
        // judged, each once, and every entry shown.
        assert_eq!(
            walk(&[0x05, 0x02, 0x05, 0x01, 0x08]),
            (
                3,
                None,
                2,
                heapless::Vec::from_slice(&[0x05, 0x05, 0x08]).unwrap()
            )
        );
        // A body its codec refuses is judged once and refuses its entry, which
        // is not shown.
        assert_eq!(
            walk(&[0x05, 0x03]),
            (
                0,
                Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue)),
                1,
                heapless::Vec::new()
            )
        );
    }

    /// The out-of-line calls, and the asks of the bytes an entry occupies, a
    /// walk of a chain of two known entries makes: the first of an identity
    /// whose body a codec reads, the second of one whose body none reads, as
    /// a message's chain of a responder and a QoS entry is. A count of calls
    /// and of asks, not of instructions (`crate::calls`).
    ///
    /// Turns red where the body step is called for an entry whose identity no
    /// codec reads the body of, where an entry is judged by more than one call,
    /// or where the bytes an entry occupies are asked more than once.
    #[test]
    fn a_walk_of_two_known_entries_makes_this_many_calls() {
        use crate::calls::{take, Body};
        let _ = take();
        let mut hook = below_all();
        let mut r = SceReader::new(&[0x05, 0x02, 0x08]);
        let count = scan_through(
            &mut r,
            &FRAME_ANY,
            reading::<CountedBodies>(&RULED_COUNTED),
            &mut hook,
        );
        assert_eq!((count, r.verdict()), (2, Ok(())));
        assert_eq!(hook.seen.as_slice(), &[0x05, 0x08][..]);
        let calls = take();
        assert_eq!(
            (
                calls.of(Body::AdmitJudged),
                calls.of(Body::EntryJudged),
                calls.of(Body::EntryRead),
                calls.of(Body::Since),
            ),
            (2, 1, 0, 2)
        );
    }

    /// The body step answers an entry whose rank the table of the bodies
    /// numbers no codec for with no call, unless the set the reader carries
    /// may name a codec for it: a set that names one has the body read by it,
    /// as where the table numbers one.
    ///
    /// Turns red where `body_step` answers such an entry without asking
    /// whether the set names its codec, or calls the body step where neither
    /// the table nor the set names one.
    #[test]
    fn an_entry_whose_body_no_codec_reads_is_answered_with_no_call_unless_its_set_names_one() {
        use crate::calls::{take, Body};
        static TARGET_FOR_ONE: AdmissionSet = AdmissionSet {
            refuse_unknown_mandatory: true,
            refuse_unknown: false,
            reserved: ReservedRule::Refuse,
            refuse_unread_body: true,
            bodies: &[SetBody::of::<Bodies>(SITE, 1, "target")],
        };
        // Identity 1 read by no codec of the table, identity 2 by "empty".
        const NONE_FOR_ONE: ChainAdmit = RULED.reading(4, 1);
        let walk = |set: &'static AdmissionSet| {
            let _ = take();
            let mut hook = below_all();
            let mut r = SceReader::new(&[0x05, 0x03]).admitting(set);
            let count = scan_through(
                &mut r,
                &FRAME_ANY,
                reading::<Bodies>(&NONE_FOR_ONE),
                &mut hook,
            );
            (
                count,
                r.refused().map(|(_, refused)| refused.why),
                take().of(Body::EntryJudged),
            )
        };
        // Neither names a codec: the entry is shown, its body read by none,
        // and the body step is not called.
        assert_eq!(walk(&STRICT), (1, None, 0));
        // The set names "target": the body, the target 3, is read by it once
        // and refused.
        assert_eq!(
            walk(&TARGET_FOR_ONE),
            (
                0,
                Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue)),
                1
            )
        );
    }

    /// Walk the chain of `bytes` at [`SITE`] under `set`, its bodies read by
    /// [`Bodies`] and shown to `hook`, by a view that keeps the body of
    /// identity 1 as a target's view and the body of identity 2 as the view of
    /// the codec of no field: the count, why an entry was refused, and the two
    /// bodies kept, the second as whether it is.
    fn kept_under<H>(
        hook: &mut H,
        set: &'static AdmissionSet,
        bytes: &'static [u8],
    ) -> (u32, Option<Refusal>, Option<u8>, bool)
    where
        H: ChainHook<'static, Entry> + BodyHook<'static, u8> + BodyHook<'static, ()>,
    {
        let (mut target, mut empty) = (Maybe::none(), Maybe::none());
        let mut places = [
            (1, KeptView::Target(&mut target)),
            (2, KeptView::Empty(&mut empty)),
        ];
        let mut r = SceReader::new(bytes).admitting(set);
        let count = hook.walk::<Walk, _, 1>(
            &mut r,
            rule_of(&FRAME_ANY, reading::<Bodies>(&RULED_READING)),
            &mut scan().keeping_bodies(KeptBodies::new(&mut places)),
        );
        (
            count,
            r.refused().map(|(_, refused)| refused.why),
            target.as_option().copied(),
            empty.is_some(),
        )
    }

    /// docs/adr/0180, D6, amendments of 2026-12-22 and 2026-12-25: the body of
    /// an identity the view keeps as its view is read once, by the body step
    /// every chain of the set takes, and kept in its place as the body's view;
    /// a refused body is the entry's refusal and refuses the frame, whose view
    /// is not to be read, so no place of it is asked for here
    /// (docs/adr/0225, D7, eleventh amendment); an observer's read reads no
    /// body, so it keeps none. The calls are counted (`crate::calls`), not
    /// instructions: one call of the step that judges the body for each entry,
    /// which is the one that keeps it.
    ///
    /// Turns red where `body_step_keeping` hands the step no place, where the
    /// step reads a body a second time to keep it, where a body its codec
    /// refuses is not the entry's refusal, or where an observer's read reads a
    /// body to keep it.
    #[test]
    fn a_body_the_view_keeps_is_kept_as_its_view_by_the_walks_one_read() {
        use crate::calls::{take, Body};
        let walk = |bytes: &'static [u8], observe: bool| {
            let _ = take();
            let mut target = Maybe::none();
            let mut places = [(1, KeptView::Target(&mut target))];
            let mut hook = below_all();
            let mut r = SceReader::new(bytes).admitting(&STRICT);
            if observe {
                r = r.observing();
            }
            let count = hook.walk::<Walk, _, 1>(
                &mut r,
                rule_of(&FRAME_ANY, reading::<Bodies>(&RULED_READING)),
                &mut scan().keeping_bodies(KeptBodies::new(&mut places)),
            );
            let calls = take();
            (
                count,
                match r.refused() {
                    Some((_, refused)) => Err(refused.why),
                    None => Ok(target.as_option().copied()),
                },
                (calls.of(Body::EntryJudged), calls.of(Body::EntryRead)),
            )
        };
        let malformed = Err(Refusal::MalformedBody(CodecError::UndeclaredEnumValue));
        // Identity 1, its body the target 2: judged and kept as its view by
        // one call.
        assert_eq!(walk(&[0x05, 0x02], false), (1, Ok(Some(2)), (1, 0)));
        // The target 3 is refused, the entry's refusal.
        assert_eq!(walk(&[0x05, 0x03], false), (0, malformed, (1, 0)));
        // The last entry of the identity is the one kept, each read once.
        assert_eq!(
            walk(&[0x85, 0x01, 0x05, 0x02], false),
            (2, Ok(Some(2)), (2, 0))
        );
        // One refused after an entry kept refuses the frame as the first does.
        assert_eq!(
            walk(&[0x05, 0x02, 0x05, 0x03], false),
            (1, malformed, (2, 0))
        );
        // An observer's read reads no body, so the field is none.
        assert_eq!(walk(&[0x05, 0x02], true), (1, Ok(None), (0, 0)));
    }

    /// docs/adr/0225, D7, eleventh amendment: the arm of a codec a view keeps
    /// a body by reads the view where the chain's view keeps it, over whatever
    /// the place held, and one of a chain that keeps none in a place of its
    /// own, a view that is a value stored whole; and it judges nothing: a body
    /// its codec refuses is read as any other, and its refusal left in the
    /// reader for the one judgement of the body, which is the caller's.
    ///
    /// Turns red where `judge_body_in_place` builds the view elsewhere and
    /// moves it into its place or reads a body no view keeps into no view,
    /// where `judge_kept_body` stores no view, or where either asks the verdict
    /// of the body itself, which an image held once more in each arm.
    #[test]
    fn a_kept_body_is_read_where_its_view_is_kept_and_judged_by_no_arm() {
        let mut place = Maybe::some(1);
        let mut read_at: *const u8 = core::ptr::null();
        // The target 3, which the codec refuses.
        let mut r = SceReader::new(&[3]);
        assert!(judge_body_in_place::<TargetWalk>(
            &mut r,
            Some(&mut place),
            |reader, view| {
                read_at = core::ptr::from_ref::<u8>(view);
                assert_eq!(*view, 0, "the view starts as its default");
                *view = TargetWalk::read(reader, &[]);
            }
        ));
        assert_eq!(r.verdict(), Err(CodecError::UndeclaredEnumValue));
        let kept = place.as_option().expect("the place holds what was read");
        assert_eq!(*kept, 3);
        assert!(core::ptr::eq(read_at, kept), "the view was read elsewhere");

        let mut read = None;
        let mut r = SceReader::new(&[2]);
        assert!(judge_body_in_place::<TargetWalk>(
            &mut r,
            None,
            |reader, view| {
                *view = TargetWalk::read(reader, &[]);
                read = Some(*view);
            }
        ));
        assert_eq!((r.verdict(), read), (Ok(()), Some(2)));

        // The value of a view that is one, refused and read whole.
        for (bytes, value, verdict) in [
            (&[3], 3, Err(CodecError::UndeclaredEnumValue)),
            (&[2], 2, Ok(())),
        ] {
            let mut place = Maybe::some(1);
            let mut r = SceReader::new(bytes);
            assert!(judge_kept_body::<TargetWalk>(&mut r, Some(&mut place)));
            assert_eq!((r.verdict(), place.as_option()), (verdict, Some(&value)));
            let mut r = SceReader::new(bytes);
            assert!(judge_kept_body::<TargetWalk>(&mut r, None));
            assert_eq!(r.verdict(), verdict);
        }
    }

    /// docs/adr/0225, D7, eleventh amendment: the place of a body is looked for
    /// once, by the body step and before the body's codec is chosen, so one
    /// copy of the search serves the arm of every codec; the read of a body a
    /// second time, by the document's codec where a set reads it by another,
    /// takes the place that was found.
    ///
    /// Turns red where an arm looks for its place, or `keep_by_document`
    /// looks for it again: the keep is then asked twice.
    #[test]
    fn the_place_of_a_body_is_looked_for_once_whatever_codecs_read_it() {
        /// The places of a view, and each identity a place was asked of.
        #[derive(Default)]
        struct Asked<'n> {
            kept: KeptBodies<'n, KeptView<'n>>,
            of: heapless::Vec<u64, 4>,
        }

        impl<'n> KeepsBodies for Asked<'n> {
            type Place = KeptView<'n>;

            fn place(&mut self, id: u64) -> Option<&mut KeptView<'n>> {
                self.of.push(id).expect("a body asks for few places");
                self.kept.place(id)
            }
        }

        /// [`Bodies`], kept in places that say when they are asked for.
        enum AskedBodies {}

        impl ChainBodies for AskedBodies {
            const CODECS: &'static [&'static str] = Bodies::CODECS;
            const NUMBERS: &'static [u8] = Bodies::NUMBERS;

            type Keeps<'n, 'f: 'n> = Asked<'n>;

            fn judge<'n, 'f: 'n>(
                number: u8,
                reader: &mut SceReader<'f>,
                place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> bool {
                Bodies::judge(number, reader, place)
            }
        }

        /// A set that reads the body of identity 1 by the codec of no field.
        static EMPTY_FOR_ONE: AdmissionSet = AdmissionSet {
            refuse_unread_body: false,
            bodies: &[SetBody::of::<Bodies>(SITE, 1, "empty")],
            ..AdmissionSet::DOCUMENT
        };
        for set in [&STRICT, &EMPTY_FOR_ONE] {
            let mut target = Maybe::none();
            let mut places = [(1, KeptView::Target(&mut target))];
            let mut keeps = Asked {
                kept: KeptBodies::new(&mut places),
                of: heapless::Vec::new(),
            };
            let mut r = SceReader::new(&[]).admitting(set);
            // The entry whose carrier 0x05 holds identity 1, of rank 0, its
            // body the target 2.
            judge_entry_body::<AskedBodies>(
                &RULED_READING,
                &mut r,
                (SITE, 0x05),
                Some(0),
                &[0x05, 0x02],
                &mut keeps,
            );
            assert_eq!(r.verdict(), Ok(()));
            assert_eq!(keeps.of.as_slice(), &[1][..]);
            assert_eq!(target.as_option(), Some(&2));
        }
    }

    /// docs/adr/0225, D7, amendment of 2026-12-25: views that keep different
    /// bodies of chains of one set, and one that keeps none, hand the walk
    /// keeps of one type, the one the set's bodies state
    /// ([`ChainBodies::Keeps`]), so one instance of the walker scans them all;
    /// which bodies are kept, and where, is what each keep holds. A type of
    /// each view's in its keep made one instance of each.
    ///
    /// Turns red where the keep of a view that keeps a body is of another type
    /// than the keep of one that keeps another or none, which this array of
    /// them does not compile with, or where a walk keeps a body its keep holds
    /// no place of.
    #[test]
    fn views_that_keep_different_bodies_and_none_hand_the_walk_keeps_of_one_type() {
        let (mut target, mut empty) = (Maybe::none(), Maybe::none());
        let mut keeps_one = [(1, KeptView::Target(&mut target))];
        let mut keeps_two = [(2, KeptView::Empty(&mut empty))];
        let keeps = [
            scan().keeping_bodies(KeptBodies::new(&mut keeps_one)),
            scan().keeping_bodies(KeptBodies::new(&mut keeps_two)),
            scan(),
        ];
        for mut keep in keeps {
            // Identity 1, its body the target 2, then identity 2, its body
            // empty: whole whatever the view keeps.
            let mut hook = below_all();
            let mut r = SceReader::new(&[0x05, 0x02, 0x08]).admitting(&STRICT);
            let rule = rule_of(&FRAME_ANY, reading::<Bodies>(&RULED_READING));
            let count = hook.walk::<Walk, _, 1>(&mut r, rule, &mut keep);
            assert_eq!((count, r.verdict()), (2, Ok(())));
            assert_eq!(hook.seen.as_slice(), &[0x05, 0x08][..]);
        }
        assert_eq!(target.as_option(), Some(&2));
        assert!(empty.is_some());
    }

    /// docs/adr/0225, D7, twelfth amendment: the keep of a view that keeps no
    /// body of its chain holds no place, as one of an empty slice does, and to
    /// say so takes no word: every keep is an address and a length, so no frame
    /// that holds one is larger by it.
    ///
    /// Turns red where a keep of no places answers one, or where telling it
    /// apart takes a word of its own.
    #[test]
    fn a_keep_of_no_bodies_holds_no_place_and_takes_no_word_to_say_so() {
        use core::mem::size_of;
        assert_eq!(
            size_of::<KeptBodies<'_, KeptView<'_>>>(),
            size_of::<&mut [(u64, KeptView<'_>)]>()
        );
        assert!(KeptBodies::<KeptView<'_>>::default().place(1).is_none());
        assert!(KeptBodies::<KeptView<'_>>::new(&mut []).place(1).is_none());
        let mut target = Maybe::none();
        let mut places = [(1, KeptView::Target(&mut target))];
        let mut keep = KeptBodies::new(&mut places);
        assert!(keep.place(1).is_some());
        assert!(keep.place(2).is_none());
    }

    /// Two identities a view keeps the bodies of as views of one codec are
    /// kept each in its own place: the place of a body is its identity's, not
    /// its codec's.
    ///
    /// Turns red where `KeptBodies::place` answers a place of another identity
    /// than the one it is asked, or the body step asks for another than the
    /// entry's.
    #[test]
    fn two_bodies_kept_as_views_of_one_codec_are_kept_each_in_the_place_of_its_identity() {
        /// [`Bodies`], the bodies of both identities read as targets.
        enum BothTargets {}

        impl ChainBodies for BothTargets {
            const CODECS: &'static [&'static str] = Bodies::CODECS;
            const NUMBERS: &'static [u8] = &[0, 0];

            type Keeps<'n, 'f: 'n> = <Bodies as ChainBodies>::Keeps<'n, 'f>;

            fn judge<'n, 'f: 'n>(
                number: u8,
                reader: &mut SceReader<'f>,
                place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> bool {
                Bodies::judge(number, reader, place)
            }
        }

        impl<'f> ChainBodiesShown<'f, Below> for BothTargets {
            const SHOWN: bool = false;

            fn read<'n>(
                _reader: &mut SceReader<'f>,
                _hook: &mut Below,
                _entry_of: (ChainSite, u64),
                _number: u8,
                _body: &'f [u8],
                _refuse_unread: bool,
                _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
            ) -> Result<(), RefusedFor>
            where
                'f: 'n,
            {
                panic!("a hook that shows no body has no body read for it")
            }
        }

        let (mut one, mut two) = (Maybe::none(), Maybe::none());
        let mut places = [
            (1, KeptView::Target(&mut one)),
            (2, KeptView::Target(&mut two)),
        ];
        // Identity 1 with the target 2, then identity 2 with the target 1.
        let mut r = SceReader::new(&[0x05, 0x02, 0x09, 0x01]).admitting(&STRICT);
        let count = below_all().walk::<Walk, _, 1>(
            &mut r,
            rule_of(&FRAME_ANY, reading::<BothTargets>(&RULED_READING)),
            &mut scan().keeping_bodies(KeptBodies::new(&mut places)),
        );
        assert_eq!((count, r.verdict()), (2, Ok(())));
        assert_eq!((one.as_option(), two.as_option()), (Some(&2), Some(&1)));
    }

    /// The body of a kept identity a set reads by another codec than the
    /// document's is judged by the set's, which keeps nothing in a place of
    /// another codec's view, and is then read by the document's, whose view is
    /// kept where it reads the body whole; where it does not, the place is left
    /// none and the entry stays, since the set's codec judged it (docs/adr/0180,
    /// D6, amendment of 2026-12-22). It is one call of the step that judges the
    /// body all the same.
    ///
    /// Turns red where `keep_by_document` keeps nothing of such a body, refuses
    /// the entry for the document's codec, or leaves the view of an earlier
    /// entry's body in the place of one the document's codec refuses.
    #[test]
    fn a_kept_body_a_set_reads_by_another_codec_is_kept_as_the_view_of_the_documents() {
        use crate::calls::{take, Body};
        /// A set that reads the body of identity 1 by the codec of no field
        /// and the body of 2 as a target, no body refused for bytes it leaves
        /// unread.
        static SWAPPED: AdmissionSet = AdmissionSet {
            refuse_unread_body: false,
            bodies: &[
                SetBody::of::<Bodies>(SITE, 1, "empty"),
                SetBody::of::<Bodies>(SITE, 2, "target"),
            ],
            ..AdmissionSet::DOCUMENT
        };
        let walk = |set: &'static AdmissionSet, bytes: &'static [u8]| {
            let _ = take();
            let kept = kept_under(&mut below_all(), set, bytes);
            (kept, take().of(Body::EntryJudged))
        };
        // Identity 1, its body the target 2, whole by the set's codec of no
        // field and kept as the target the document reads it as.
        assert_eq!(
            walk(&SWAPPED, &[0x05, 0x02]),
            ((1, None, Some(2), false), 1)
        );
        // Identity 2, its body a byte: a target by the set's codec, kept as
        // the view of the document's codec of no field.
        assert_eq!(walk(&SWAPPED, &[0x09, 0x02]), ((1, None, None, true), 1));
        // The target 3 after the target 2: whole by the set's codec, so the
        // entry stays, and refused by the document's, so none is kept.
        assert_eq!(
            walk(&SWAPPED, &[0x05, 0x02, 0x05, 0x03]),
            ((2, None, None, false), 2)
        );
        // A set that refuses unread bytes judges the document's read by them
        // too: the byte is a target whole, and unread by the codec of no
        // field.
        assert_eq!(
            walk(&TARGET_BODY, &[0x09, 0x02]),
            ((1, None, None, false), 1)
        );
        // A set that names the codec of another identity alone changes nothing
        // of this one: kept by the one read that judged it.
        assert_eq!(
            walk(&TARGET_BODY, &[0x05, 0x02]),
            ((1, None, Some(2), false), 1)
        );
    }

    /// A kept body whose hook looks at it is shown and kept by the one read of
    /// it for the hook, shown before its entry; a refused one is neither, and
    /// one a set reads by another codec is shown as that codec reads it alone,
    /// not as the document's view it is kept as.
    ///
    /// Turns red where `read_entry_body` hands `ChainBodiesShown::read` no
    /// place, reads the body a second time to keep it, or shows the document's
    /// view of a body a set reads by another codec.
    #[test]
    fn a_kept_body_its_hook_looks_at_is_shown_and_kept_by_one_read() {
        use crate::calls::{take, Body};
        static EMPTY_FOR_ONE: AdmissionSet = AdmissionSet {
            refuse_unread_body: false,
            bodies: &[SetBody::of::<Bodies>(SITE, 1, "empty")],
            ..AdmissionSet::DOCUMENT
        };
        let walk = |set: &'static AdmissionSet, bytes: &'static [u8]| {
            let _ = take();
            let mut hook = Bodied::default();
            let kept = kept_under(&mut hook, set, bytes);
            let calls = take();
            let read = (calls.of(Body::EntryJudged), calls.of(Body::EntryRead));
            (kept, hook.shown, read)
        };
        let shown = |shown: &[Shown]| {
            heapless::Vec::<Shown, 16>::from_slice(shown).expect("at most sixteen shows")
        };
        // Identity 1 with the target 2, then identity 2, whose body the hook
        // does not look at.
        assert_eq!(
            walk(&STRICT, &[0x05, 0x02, 0x08]),
            (
                (2, None, Some(2), true),
                shown(&[Shown::Body(1, 2, 1), Shown::Entry(0x05), Shown::Entry(0x08)]),
                (0, 2)
            )
        );
        assert_eq!(
            walk(&STRICT, &[0x05, 0x03]),
            (
                (
                    0,
                    Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue)),
                    None,
                    false
                ),
                shown(&[]),
                (0, 1)
            )
        );
        assert_eq!(
            walk(&EMPTY_FOR_ONE, &[0x05, 0x02]),
            (
                (1, None, Some(2), false),
                shown(&[Shown::Entry(0x05)]),
                (0, 1)
            )
        );
    }

    /// A set of the document's own rules under a name of its own.
    static AS_DOCUMENT: AdmissionSet = AdmissionSet {
        ..AdmissionSet::DOCUMENT
    };

    /// The document's rules, the reserved value read whatever the chain's
    /// document says of it.
    static READS_RESERVED: AdmissionSet = AdmissionSet {
        reserved: ReservedRule::Read,
        ..AdmissionSet::DOCUMENT
    };

    /// The document's rules, the reserved value refused whatever the chain's
    /// document says of it.
    static REFUSES_RESERVED: AdmissionSet = AdmissionSet {
        reserved: ReservedRule::Refuse,
        ..AdmissionSet::DOCUMENT
    };

    /// The sets a read by a set named at run time ([`BySet`]) is held to the
    /// hook's own walk under, by name.
    const SETS: [(&str, &AdmissionSet); 5] = [
        ("document", &AdmissionSet::DOCUMENT),
        ("as the document", &AS_DOCUMENT),
        ("reads the reserved value", &READS_RESERVED),
        ("strict", &STRICT),
        ("read past", &READ_PAST),
    ];

    /// What one read of a chain answers: the count, the verdict, the refusal
    /// with its chain, what is left of the frame, the heads the hook was
    /// shown and the body kept of identity 1.
    type Answered = (
        u32,
        Result<(), CodecError>,
        Option<(ChainSite, RefusedEntry)>,
        usize,
        heapless::Vec<u8, 8>,
        Option<u8>,
    );

    /// How a read of the differential walks its chain: by the hook's own walk
    /// ([`ChainHook::walk`]), from a reader of the set, or by the walk of the
    /// admission a read names as a type ([`JudgedBy`]).
    #[derive(Clone, Copy)]
    enum How {
        Hook(&'static AdmissionSet),
        ByDocument,
        BySet(&'static AdmissionSet),
    }

    /// The bodies a chain of the differential reads, and the keep of the body
    /// of its identity 1 as a target in the place `places` holds: in that place
    /// where [`Bodies`] reads the bodies, and in none where no body is read.
    trait KeepsOne: ChainBodies {
        fn keeping<'n, 'f: 'n>(places: &'n mut [(u64, KeptView<'n>)]) -> Self::Keeps<'n, 'f>;
    }

    impl KeepsOne for () {
        fn keeping<'n, 'f: 'n>(_places: &'n mut [(u64, KeptView<'n>)]) -> Self::Keeps<'n, 'f> {}
    }

    impl KeepsOne for Bodies {
        fn keeping<'n, 'f: 'n>(places: &'n mut [(u64, KeptView<'n>)]) -> Self::Keeps<'n, 'f> {
            KeptBodies::new(places)
        }
    }

    /// Walk the chain of `r` by the rule of [`SITE`] scanned by `scan_table`
    /// and judged by `admit`, shown to `hook`, the body of identity 1 kept
    /// in `target` where `admit`'s bodies read it ([`KeepsOne`]).
    fn walked_by<'f, A, H>(
        hook: &mut H,
        r: &mut SceReader<'f>,
        (scan_table, admit): (&'static ChainScanTable, A),
        target: &mut Maybe<u8>,
    ) -> u32
    where
        A: Admits,
        A::Bodies: ChainBodiesShown<'f, H> + KeepsOne,
        H: ChainHook<'f, Entry>,
    {
        let mut places = [(1, KeptView::Target(target))];
        let mut keep = scan().keeping_bodies(<A::Bodies as KeepsOne>::keeping(&mut places));
        hook.walk::<Walk, _, 1>(r, rule_of(scan_table, admit), &mut keep)
    }

    /// Read `bytes` by the rule of [`SITE`] scanned by `scan_table` and
    /// judged by `admit`, the body of identity 1 kept as its view where
    /// `admit`'s bodies read it ([`KeepsOne`]), walked as `how` says: what it
    /// answers, and how many times the judgement of an entry was called out of
    /// line.
    fn read_by<A>(
        scan_table: &'static ChainScanTable,
        admit: A,
        bytes: &[u8],
        how: How,
    ) -> (Answered, u32)
    where
        A: Admits,
        A::Bodies: for<'f> ChainBodiesShown<'f, Below>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, ByDocument, Below>>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, BySet, Below>>
            + KeepsOne,
    {
        use crate::calls::{take, Body};
        let _ = take();
        let mut target = Maybe::none();
        let mut hook = below_all();
        let rule = (scan_table, admit);
        let (count, r) = match how {
            How::Hook(set) => {
                let mut r = SceReader::new(bytes).admitting(set);
                (walked_by(&mut hook, &mut r, rule, &mut target), r)
            }
            How::ByDocument => {
                let mut r = SceReader::new(bytes).admitting(ByDocument.set());
                let mut judged = JudgedBy::<ByDocument, _>::of(&mut hook);
                (walked_by(&mut judged, &mut r, rule, &mut target), r)
            }
            How::BySet(set) => {
                let mut r = SceReader::new(bytes).admitting(BySet(set).set());
                let mut judged = JudgedBy::<BySet, _>::of(&mut hook);
                (walked_by(&mut judged, &mut r, rule, &mut target), r)
            }
        };
        let answered = (
            count,
            r.verdict(),
            r.refused(),
            r.remaining(),
            hook.seen,
            target.as_option().copied(),
        );
        (answered, take().of(Body::AdmitJudged))
    }

    /// Hold the reads of `bytes` by `admit`, the admission of a site read as
    /// `place` says, to the hook's own walk of the same chain, which `walked`
    /// answers for a reader of a set ([`read_by`]): a read by the document's own
    /// set to the walk of a reader of that set, calling no judgement out of
    /// line, and a read by each set of [`SETS`] to the walk of a reader of it,
    /// call for call.
    fn held_to_the_walker<A>(
        place: &str,
        (scan_table, admit): (&'static ChainScanTable, A),
        bytes: &[u8],
        walked: &dyn Fn(&'static AdmissionSet) -> (Answered, u32),
    ) where
        A: Admits,
        A::Bodies: for<'f> ChainBodiesShown<'f, Below>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, ByDocument, Below>>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, BySet, Below>>
            + KeepsOne,
    {
        assert_eq!(
            read_by(scan_table, admit, bytes, How::ByDocument),
            (walked(&AdmissionSet::DOCUMENT).0, 0),
            "{place}: {bytes:02x?}"
        );
        for (name, set) in SETS {
            assert_eq!(
                read_by(scan_table, admit, bytes, How::BySet(set)),
                walked(set),
                "{name}, {place}: {bytes:02x?}"
            );
        }
    }

    /// Hold the reads of `bytes` by `admit` at a site read out of line to the
    /// hook's own walk ([`held_to_the_walker`]). Counts in `judged` the frames
    /// read by the document's set and the calls of the judgement their walker
    /// made.
    fn held_by_document<A>(
        scan_table: &'static ChainScanTable,
        admit: A,
        bytes: &[u8],
        judged: &mut (u32, u32),
    ) where
        A: Admits,
        A::Bodies: for<'f> ChainBodiesShown<'f, Below>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, ByDocument, Below>>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, BySet, Below>>
            + KeepsOne,
    {
        let walked = |set: &'static AdmissionSet| read_by(scan_table, admit, bytes, How::Hook(set));
        held_to_the_walker("out of line", (scan_table, admit), bytes, &walked);
        judged.0 += 1;
        judged.1 += walked(&AdmissionSet::DOCUMENT).1;
    }

    /// The admission of the chain that admits `admit` and is scanned by `scan`,
    /// its site reading its last entry in place ([`SoleLast`]), the bodies of
    /// its set `B`: `ADMIT` and `SCAN` are their places in [`Tables`].
    fn sole_last<B: ChainBodies, const ADMIT: u16, const SCAN: u16>(
        scan: &ChainScanTable,
        admit: &ChainAdmit,
    ) -> SoleLast<Tables, B, ADMIT, SCAN> {
        assert_eq!(
            (admit_at(admit), scan_at(scan)),
            (ADMIT, SCAN),
            "the places the type names are those of the chain"
        );
        SoleLast::new()
    }

    /// Hold the reads of `bytes` at a site that reads the last entry of the
    /// chain in place ([`SoleLast`]) to the hook's own walk of the chain as
    /// every other site admits it ([`held_to_the_walker`]).
    fn held_by_last_entry<B, const ADMIT: u16, const SCAN: u16>(
        scan_table: &'static ChainScanTable,
        admit: &ChainAdmit,
        bytes: &[u8],
    ) where
        B: for<'f> ChainBodiesShown<'f, Below>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, ByDocument, Below>>
            + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, BySet, Below>>
            + KeepsOne,
    {
        let walked = |set: &'static AdmissionSet| {
            read_by(scan_table, reading::<B>(admit), bytes, How::Hook(set))
        };
        let last = sole_last::<B, ADMIT, SCAN>(scan_table, admit);
        held_to_the_walker(
            "its last entry in place",
            (scan_table, last),
            bytes,
            &walked,
        );
    }

    /// Hold the reads of `bytes` by every admission the differential reads
    /// ([`held_by_document`]).
    fn held_by_every_admission(bytes: &[u8], judged: &mut (u32, u32)) {
        held_by_document(&FRAME_ANY, reading::<Bodies>(&RULED_READING), bytes, judged);
        held_by_document(&FRAME_ANY, plain(&ADMIT), bytes, judged);
        held_by_document(&FLAG_ANY, plain(&FEATURE_OFF), bytes, judged);
        held_by_document(&FRAME_AT_2, EVERY, bytes, judged);
        for refusing in [0, 1] {
            let admit = AdmitsReading::<Refusing, Bodies>::new(refusing);
            held_by_document(&FRAME_ANY, admit, bytes, judged);
        }
        // The site that reads its last entry in place, of the chain that refuses
        // its reserved value and of the one that says nothing of it.
        let other = |at: u16| {
            move |set: &'static AdmissionSet| {
                let admit = AdmitsReading::<Refusing, Bodies>::new(at);
                read_by(&FLAG_ANY, admit, bytes, How::Hook(set))
            }
        };
        let refusing = SoleLast::<Refusing, Bodies, 2, 4>::new();
        held_to_the_walker("in place", (&FLAG_ANY, refusing), bytes, &other(2));
        let reading = SoleLast::<Refusing, Bodies, 3, 4>::new();
        held_to_the_walker("in place", (&FLAG_ANY, reading), bytes, &other(3));
    }

    /// docs/adr/0199, D2, amendment of 2026-12-31: an entry of the value its
    /// chain reserves refuses the frame of a read judged by the document's own
    /// rules where the chain's document refuses it, walked out of line, read in
    /// place and by a set that leaves it to the document, and is judged as any
    /// other entry where the document says nothing of it; a set that refuses
    /// it or reads it does so of both chains. It is judged first (D5): of an
    /// identity the chain knows, of one it does not, and of one marked
    /// mandatory, whose refusal is the reserved value's and not its mark's. An
    /// observer's read, judged by no set, is shown it.
    ///
    /// Turns red where `ChainRules::refusing_reserved` or `ChainAdmit::ruled`
    /// drops what the document says, where `ChainAdmit::admit_by_document` reads
    /// the value in a set that has a chain that refuses it
    /// (`ChainTables::REFUSES_RESERVED`), where `ChainAdmit::refuses_reserved`
    /// refuses it of a chain that does not, or where `ChainAdmit::verdict` asks
    /// another part of the entry before it.
    #[test]
    fn a_chain_that_refuses_its_reserved_value_refuses_it_where_the_set_leaves_it_to_the_chain() {
        assert_eq!(
            [Tables::REFUSES_RESERVED, Refusing::REFUSES_RESERVED],
            [false, true]
        );
        // What a read answers: the entries counted, the entry refused and the
        // heads shown.
        type Said = (u32, Option<RefusedEntry>, heapless::Vec<u8, 8>);
        let said = |answered: Answered| -> Said {
            let refusal = answered.2.map(|(site, entry)| {
                assert_eq!(site, SITE);
                entry
            });
            (answered.0, refusal, answered.4)
        };
        let heads = |heads: &[u8]| heapless::Vec::<u8, 8>::from_slice(heads).unwrap();
        // Each entry, its identity, whether it is marked, and what the chain
        // answers of it where the reserved value is read.
        let entries: [(u8, u64, bool, Said); 3] = [
            (RESERVED | 0x08, 2, false, (1, None, heads(&[0x68]))),
            (RESERVED | 0x0C, 3, false, (1, None, heads(&[]))),
            (
                RESERVED | 0x1C,
                7,
                true,
                (0, refused(7, true, Refusal::UnknownMandatory), heads(&[])),
            ),
        ];
        for (at, stated) in [(0, true), (1, false)] {
            let admit = AdmitsReading::<Refusing, Bodies>::new(at);
            for (head, identity, mandatory, otherwise) in &entries {
                for (name, how, refuses) in [
                    ("by the document", How::ByDocument, stated),
                    (
                        "by a hook of the document's set",
                        How::Hook(&AdmissionSet::DOCUMENT),
                        stated,
                    ),
                    (
                        "by the document's set",
                        How::BySet(&AdmissionSet::DOCUMENT),
                        stated,
                    ),
                    ("by a set that refuses", How::BySet(&REFUSES_RESERVED), true),
                    ("by a set that reads", How::BySet(&READS_RESERVED), false),
                ] {
                    let expected = if refuses {
                        let refusal = refused(*identity, *mandatory, Refusal::Reserved);
                        (0, refusal, heads(&[]))
                    } else {
                        otherwise.clone()
                    };
                    assert_eq!(
                        said(read_by(&FRAME_ANY, admit, &[*head], how).0),
                        expected,
                        "{name}, the chain refusing: {stated}, {head:#x}"
                    );
                }
            }
        }
        // The one last entry a site reads in place, identity 1 and its body 2.
        let last: &[u8] = &[RESERVED | 0x05, 0x02];
        let refusing = SoleLast::<Refusing, Bodies, 2, 4>::new();
        assert_eq!(
            said(read_by(&FLAG_ANY, refusing, last, How::ByDocument).0),
            (0, refused(1, false, Refusal::Reserved), heads(&[]))
        );
        let reading = SoleLast::<Refusing, Bodies, 3, 4>::new();
        assert_eq!(
            said(read_by(&FLAG_ANY, reading, last, How::ByDocument).0),
            (1, None, heads(&[0x65]))
        );
        // An observer's read judges by nothing.
        let mut hook = below_all();
        let mut r = SceReader::new(&[RESERVED | 0x1C]).observing();
        let admit = AdmitsReading::<Refusing, Bodies>::new(0);
        assert_eq!(scan_through(&mut r, &FRAME_ANY, admit, &mut hook), 1);
        assert_eq!((r.verdict(), hook.seen), (Ok(()), heads(&[0x7C])));
    }

    /// docs/adr/0199, D2: rules that reserve no value have none to refuse.
    #[test]
    #[should_panic(expected = "a chain that refuses its reserved value reserves one")]
    fn rules_that_reserve_no_value_refuse_none() {
        let _ = ChainRules::new().refusing_reserved();
    }

    /// docs/adr/0225, D7, ninth amendment: a read by the document's own set
    /// ([`ByDocument`]) walks each chain by the straight read, the walker
    /// specialized to that set, so it answers what the walker answers of every frame for a
    /// reader of that set: the count, the verdict, the refusal and its entry,
    /// what is left, the entries the hook is shown and the body kept as its
    /// view; and a read by a set named at run time ([`BySet`]) is the walker
    /// itself, under the document's set, a set of its rules by another name
    /// and other sets. Every frame of up to two bytes and four thousand frames
    /// of three to eight bytes from a fixed generator are read, by admissions
    /// that read and keep a body, refuse a repeat and reserve a value, by one a
    /// build leaves identities out of, and by none. The calls are counted
    /// (`crate::calls`), not instructions: a read by the document's set calls
    /// no judgement of an entry out of line, where the walker calls it once
    /// for each entry it judges.
    ///
    /// Turns red where `walk_chain_by` judges an entry by another rule than
    /// its admission's (`judging::Judging::admit`), where
    /// `ChainAdmit::admit_by_document` answers another rank, refusal or repeat
    /// than `ChainAdmit::admit_judged`, where the walk of `ByDocument` reaches
    /// the walker or the walk of `BySet` a straight read, or where
    /// `JudgedBy` shows its hook an entry or a body otherwise than the hook
    /// is shown it.
    #[test]
    fn a_read_by_the_documents_set_answers_what_the_walker_answers_of_every_frame() {
        let mut judged = (0u32, 0u32);
        let mut buffer = [0u8; 8];
        for len in 0..=2usize {
            for n in 0..1usize << (8 * len) {
                for (at, byte) in buffer[..len].iter_mut().enumerate() {
                    *byte = (n >> (8 * at)) as u8;
                }
                held_by_every_admission(&buffer[..len], &mut judged);
            }
        }
        let mut state = 0x9E37_79B9_7F4A_7C15u64;
        let mut next = || {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            state
        };
        for _ in 0..4096 {
            let len = 3 + (next() % 6) as usize;
            for byte in &mut buffer[..len] {
                *byte = (next() >> 32) as u8;
            }
            held_by_every_admission(&buffer[..len], &mut judged);
        }
        assert!(
            judged.0 > 0 && judged.1 > 0,
            "no frame was read by the document's set where the walker judged an entry: {judged:?}"
        );
    }

    /// The chain that knows identity 1 alone, a second entry of it refused,
    /// its body read as a target ([`Bodies`]).
    const SOLE_ONCE: ChainAdmit =
        ChainAdmit::new(&[(1, Repeat::Refuse)], Span::range(2, 3), Span::range(4, 1))
            .ruled(RULES)
            .reading(0, 1);

    /// [`SOLE_ONCE`] in a build that leaves its identity out.
    const SOLE_OFF: ChainAdmit = SOLE_ONCE.lacking(&[1]);

    /// The chain that knows one identity alone, marked mandatory, which is the
    /// head whole but for the flag and lies above 64, so it is held in the
    /// second word of the identities; its body is read as a target.
    const SOLE_WHOLE: ChainAdmit = ChainAdmit::new(
        &[(0x55, Repeat::Last)],
        Span::range(0, 7),
        Span::range(4, 1),
    )
    .ruled(RULES)
    .reading(0, 1);

    /// [`SOLE_WHOLE`] whose identity is the whole head, the high bit with it,
    /// so the identities are held listed.
    const SOLE_LISTED: ChainAdmit = ChainAdmit::new(
        &[(0x55, Repeat::Last)],
        Span::range(0, 8),
        Span::range(4, 1),
    )
    .ruled(RULES)
    .reading(0, 1);

    /// Hold the reads of `bytes` by every chain that states one identity, in
    /// each form an admission holds its identities in and at each end, its body
    /// read and kept, read and not kept, and read by none
    /// ([`held_by_document`]), and, of those that end on a flag, at a site that
    /// reads the last entry in place ([`held_by_last_entry`]).
    fn held_by_every_sole_identity(bytes: &[u8], judged: &mut (u32, u32)) {
        held_by_last_entry::<Bodies, 10, 4>(&FLAG_ANY, &SOLE_ONCE, bytes);
        held_by_last_entry::<Bodies, 11, 4>(&FLAG_ANY, &SOLE_OFF, bytes);
        held_by_last_entry::<Bodies, 12, 3>(&FLAG_AT_4, &SOLE_WHOLE, bytes);
        held_by_last_entry::<Bodies, 13, 4>(&FLAG_ANY, &SOLE_LISTED, bytes);
        held_by_last_entry::<(), 2, 4>(&FLAG_ANY, &ONLY_THREE, bytes);
        let once = reading::<Bodies>(&SOLE_ONCE);
        held_by_document(&FLAG_ANY, once, bytes, judged);
        held_by_document(&FRAME_AT_2, once, bytes, judged);
        held_by_document(&FLAG_AT_4, reading::<Bodies>(&SOLE_WHOLE), bytes, judged);
        held_by_document(&FRAME_ANY, reading::<Bodies>(&SOLE_LISTED), bytes, judged);
        held_by_document(&FLAG_ANY, reading::<Bodies>(&SOLE_OFF), bytes, judged);
        held_by_document(&FLAG_ANY, plain(&ONLY_THREE), bytes, judged);
    }

    /// docs/adr/0225, D7, fifteenth amendment: a chain that states one
    /// identity, read by the document's own set at a site that reads its last
    /// entry in place and at every other, answers what the walker answers of
    /// every frame: the count, the verdict,
    /// the refusal and its entry, what is left, the entries the hook is shown
    /// and the body kept as its view. Every frame of up to two bytes is read,
    /// which holds every head and a body of every form of a target, whole,
    /// short and refused; and every frame of three and of four bytes drawn from
    /// ten: the bodies, the one identity with and without its flag, in a head
    /// of a body and of none, an unknown entry marked mandatory and one that is
    /// not, and a reserved value, so an entry is followed by a byte that is no
    /// entry of it, by a repeat of it and by each other entry.
    ///
    /// Turns red where `ChainAdmit::sole` answers another identity than the
    /// one stated, where `ChainAdmit::rank_held` answers a rank of an entry
    /// that is not of it, where `RuleScan::close` leaves a chain unjudged that
    /// its walker judges, where `SoleLast::begins` takes a frame whose first
    /// entry is of another identity or declares another entry, where
    /// `read_sole_last` counts an entry the frame is refused at or reads on
    /// after the last, or where the body of its entry is read by none.
    #[test]
    fn a_chain_of_one_identity_read_in_place_answers_what_the_walker_answers() {
        let mut judged = (0u32, 0u32);
        let mut buffer = [0u8; 4];
        for len in 0..=2usize {
            for n in 0..1usize << (8 * len) {
                for (at, byte) in buffer[..len].iter_mut().enumerate() {
                    *byte = (n >> (8 * at)) as u8;
                }
                held_by_every_sole_identity(&buffer[..len], &mut judged);
            }
        }
        const DRAWN: [u8; 10] = [0x00, 0x02, 0x03, 0x04, 0x05, 0x85, 0x1C, 0x55, 0xD5, 0x65];
        for len in 3..=4u32 {
            for n in 0..DRAWN.len().pow(len) {
                let mut rest = n;
                for byte in &mut buffer[..len as usize] {
                    *byte = DRAWN[rest % DRAWN.len()];
                    rest /= DRAWN.len();
                }
                held_by_every_sole_identity(&buffer[..len as usize], &mut judged);
            }
        }
        assert!(
            judged.0 > 0 && judged.1 > 0,
            "no frame was read by the document's set where the walker judged an entry: {judged:?}"
        );
    }

    /// docs/adr/0225, D7, eleventh amendment: the rule a walk out of line is
    /// handed is the rule the site states, and the admission it is walked at is
    /// one type for a site read in place and every other site of the
    /// admission, so handing the rule on whole makes no second instance of a
    /// walk.
    ///
    /// Turns red where `Admits::walked` answers another site, scan or
    /// admission than the rule's, or where `Admits::Walked` of an admission a
    /// walk judges by is another type than the admission itself, which does
    /// not compile here.
    #[test]
    fn a_site_read_in_place_and_every_other_hand_one_walk_one_rule() {
        fn walks_itself<A: Admits<Walked = A>>(rule: ChainSiteRule<A>) -> ChainSiteRule<A> {
            rule.walked()
        }
        fn walks_as<A, S: Admits<Walked = A>>(rule: ChainSiteRule<S>) -> ChainSiteRule<A> {
            rule.walked()
        }
        const ADMITTED: AdmitsReading<Tables, ()> = AdmitsReading::new(0).placing(0, 3);
        const OUT_OF_LINE: ChainSiteRule<AdmitsReading<Tables, ()>> =
            ChainSiteRule::new(SITE, 2, ADMITTED);
        const IN_PLACE: ChainSiteRule<SoleLast<Tables, (), 2, 4>> =
            ChainSiteRule::new(SITE, 4, SoleLast::new().placing(NO_PLACES, 3));
        const EVERY_ENTRY: ChainSiteRule<AdmitsEvery<Tables>> = ChainSiteRule::new(SITE, 6, EVERY);
        let said = |rule: ChainSiteRule<AdmitsReading<Tables, ()>>| {
            (
                rule.site(),
                rule.scan,
                (rule.admit.at, rule.admit.slot_of, rule.admit.kind_of),
            )
        };
        assert_eq!(said(walks_itself(OUT_OF_LINE)), (SITE, 2, (0, 0, 3)));
        assert_eq!(said(walks_as(IN_PLACE)), (SITE, 4, (2, NO_PLACES, 3)));
        let every = walks_itself(EVERY_ENTRY);
        assert_eq!((every.site(), every.scan), (SITE, 6));
    }

    /// docs/adr/0173, decision 4, amendment of 2026-12-25: the rank a site held
    /// in place reads is the rank the admission states, of every admission
    /// here and every identity a head holds, and one past them.
    ///
    /// Turns red where `ChainAdmit::sole` reads the identity from the wrong
    /// word or list, or answers one of several.
    #[test]
    fn the_rank_a_site_held_in_place_reads_is_the_rank_the_admission_states() {
        for admit in Tables::ADMITS {
            assert_eq!(admit.sole().is_some(), admit.stated() == 1, "{admit:?}");
            for id in 0..=0x100 {
                assert_eq!(admit.rank_held(id), admit.rank(id), "{admit:?}, {id:#x}");
            }
        }
    }

    /// docs/adr/0173, decision 4, amendment of 2026-12-25: what a chain of one
    /// entry of the one identity its document states costs in calls and asks,
    /// by the walker, by the straight read out of line and by the site that
    /// reads the last entry in place: the walker calls the judgement of the
    /// entry, no straight read does, and the one in place alone reads the rank
    /// by one comparison, where the others call the one count of it
    /// (docs/adr/0225, D7, twelfth amendment); each calls the body step once
    /// (fifteenth amendment, amended 2026-12-27), asks the entry's bytes once,
    /// and closes the chain with no call. A count of calls and of asks, not of
    /// instructions (`crate::calls`).
    ///
    /// Turns red where a site that reads its last entry in place walks by the
    /// admission every site shares and not by its own (`SoleLast`), where a
    /// straight read out of line is taken for one in place, or where the body of
    /// a last entry read in place is read by another step than every body.
    #[test]
    fn a_chain_of_one_identity_makes_this_many_calls() {
        use crate::calls::{take, Body};
        fn walked<A>(admit: A, by_document: bool) -> [u32; 6]
        where
            A: Admits,
            A::Bodies: for<'f> ChainBodiesShown<'f, Below>
                + for<'f, 'h> ChainBodiesShown<'f, JudgedBy<'h, ByDocument, Below>>
                + KeepsOne,
        {
            let _ = take();
            let mut target = Maybe::none();
            let mut hook = below_all();
            let mut r = SceReader::new(&[0x05, 0x02]).admitting(ByDocument.set());
            let rule = (&FLAG_ANY, admit);
            let count = if by_document {
                let mut judged = JudgedBy::<ByDocument, _>::of(&mut hook);
                walked_by(&mut judged, &mut r, rule, &mut target)
            } else {
                walked_by(&mut hook, &mut r, rule, &mut target)
            };
            assert_eq!((count, r.verdict()), (1, Ok(())));
            assert_eq!(target.as_option(), Some(&2));
            let calls = take();
            [
                Body::AdmitJudged,
                Body::RankCounted,
                Body::SoleCompared,
                Body::EntryJudged,
                Body::Since,
                Body::ChainClosed,
            ]
            .map(|body| calls.of(body))
        }
        let shared = reading::<Bodies>(&SOLE_ONCE);
        let last = sole_last::<Bodies, 10, 4>(&FLAG_ANY, &SOLE_ONCE);
        for (place, calls) in [
            ("a site as any other", walked(shared, false)),
            ("a last entry read in place", walked(last, false)),
        ] {
            assert_eq!(calls, [1, 1, 0, 1, 1, 0], "the walker, {place}");
        }
        assert_eq!(
            walked(shared, true),
            [0, 1, 0, 1, 1, 0],
            "straight, out of line"
        );
        assert_eq!(
            walked(last, true),
            [0, 0, 1, 1, 1, 0],
            "straight, the last entry in place"
        );
    }

    /// docs/adr/0225, D7, fifteenth amendment: the first byte a site reads the
    /// last entry of a chain in place by holds the identity the chain states
    /// and no flag, each where it lies: whole where the two are the whole byte,
    /// and else those bits of it alone. A build that leaves the identity out has
    /// none, so its site reads every entry as every other site does.
    ///
    /// Turns red where `sole_head` leaves a bit of the identity or the flag out,
    /// or answers a head of an identity the build does not know.
    #[test]
    fn the_last_entry_of_a_chain_of_one_identity_is_told_by_its_first_byte() {
        let head = |bits: u8, value: u8| Some(SoleHead { bits, value });
        assert_eq!(sole_head(&SOLE_ONCE, &FLAG_ANY), head(0x9C, 0x04));
        assert_eq!(sole_head(&SOLE_WHOLE, &FLAG_AT_4), head(0xFF, 0x55));
        assert_eq!(sole_head(&SOLE_LISTED, &FLAG_ANY), head(0xFF, 0x55));
        assert_eq!(sole_head(&ONLY_THREE, &FLAG_ANY), head(0x9C, 0x0C));
        assert_eq!(sole_head(&SOLE_OFF, &FLAG_ANY), None);
        type Last = SoleLast<Tables, Bodies, 10, 4>;
        let begins = |bytes: &[u8]| Last::begins(&SceReader::new(bytes));
        // The bits that tell nothing of the entry are the carrier's still: the
        // body, and the one the document reserves.
        for first in [0x04, 0x05, 0x06, 0x64] {
            assert_eq!(begins(&[first, 0x02]), Some(u64::from(first)));
        }
        // Another identity, another entry after it, and no byte.
        for bytes in [&[0x08][..], &[0x84, 0x04], &[]] {
            assert_eq!(begins(bytes), None, "{bytes:02x?}");
        }
        let mut failed = SceReader::new(&[0x04]);
        failed.fail(CodecError::NeedMoreBytes);
        assert_eq!(Last::begins(&failed), None);
    }

    /// docs/adr/0225, D7, fifteenth amendment: the one entry a site reads in
    /// place is read by its walk's read in place, and every other by the read
    /// each scan of the list makes: an entry another follows and the one after
    /// it, an entry of another identity, and each of a read by a set named at
    /// run time.
    ///
    /// Turns red where `read_entry` reads the entry of a site read in place by
    /// the scan's read, or an entry of a walk out of line by the read in place.
    #[test]
    fn the_entry_a_site_reads_in_place_is_read_by_its_walks_read_in_place() {
        /// The hook of a walk by [`TwoReads`]: how many entries each of the
        /// walk's two reads read.
        #[derive(Debug, Default, PartialEq)]
        struct Reads {
            scanned: u32,
            in_place: u32,
        }
        impl<'f> ChainHook<'f, Entry> for Reads {
            fn entry(
                &mut self,
                _site: ChainSite,
                _entry: &Entry,
                _bytes: &'f [u8],
            ) -> Result<(), EntryRefused> {
                Ok(())
            }
        }
        /// [`Walk`], its two reads told apart by its hook.
        struct TwoReads;
        impl ListWalk<1> for TwoReads {
            type Entry<'b> = Entry;

            fn read<'b>(r: &mut SceReader<'b>, a: &[u8; 1]) -> Entry {
                read_entry(r, a)
            }

            fn advance(e: &Entry, a: &mut [u8; 1]) {
                carry_second_bit(e, a);
            }
        }
        impl<'f> ListWalkWith<'f, Reads, 1> for TwoReads {
            fn read_into_with(
                r: &mut SceReader<'f>,
                out: &mut Entry,
                a: &[u8; 1],
                hook: &mut Reads,
            ) {
                hook.scanned += 1;
                *out = read_entry(r, a);
            }

            fn read_into_in_place(
                r: &mut SceReader<'f>,
                out: &mut Entry,
                a: &[u8; 1],
                hook: &mut Reads,
            ) {
                hook.in_place += 1;
                *out = read_entry(r, a);
            }
        }
        fn read<S: judging::Judging>(bytes: &[u8]) -> (u32, Reads) {
            // The chain that knows identity 3 alone ([`ONLY_THREE`]).
            const LAST: ChainSiteRule<SoleLast<Tables, (), 2, 4>> =
                ChainSiteRule::new(SITE, 4, SoleLast::new());
            let mut hook = Reads::default();
            let mut r = SceReader::new(bytes).admitting(ByDocument.set());
            let count = S::walk::<TwoReads, _, _, 1>(&mut r, &mut hook, LAST, &mut scan());
            assert_eq!(r.verdict(), Ok(()), "{bytes:02x?}");
            (count, hook)
        }
        let reads = |scanned, in_place| Reads { scanned, in_place };
        assert_eq!(read::<ByDocument>(&[0x0C]), (1, reads(0, 1)));
        assert_eq!(read::<ByDocument>(&[0x8C, 0x0C]), (2, reads(2, 0)));
        assert_eq!(read::<ByDocument>(&[0x04]), (1, reads(1, 0)));
        assert_eq!(read::<BySet>(&[0x0C]), (1, reads(1, 0)));
    }

    #[test]
    #[should_panic(expected = "states one identity")]
    fn a_chain_of_several_identities_has_no_last_entry_to_read_in_place() {
        let _ = sole_head(&KNOWS_TWO, &FLAG_ANY);
    }

    #[test]
    #[should_panic(expected = "ends on a flag of its entries")]
    fn a_chain_that_ends_with_its_frame_has_no_last_entry_to_read_in_place() {
        let _ = sole_head(&SOLE_ONCE, &FRAME_ANY);
    }

    #[test]
    #[should_panic(expected = "holds an entry")]
    fn a_chain_of_no_depth_has_no_last_entry_to_read_in_place() {
        let _ = sole_head(&SOLE_ONCE, &scan_table(ChainEnd::Flag, Some(0)));
    }

    #[test]
    #[should_panic(expected = "starts with its identifier carrier")]
    fn an_entry_whose_carrier_is_not_its_first_field_is_not_read_in_place() {
        let _ = sole_head(&SOLE_ONCE, &FLAG_OF_EXTRA);
    }

    #[test]
    #[should_panic(expected = "is told by its first byte")]
    fn an_entry_told_by_more_than_its_first_byte_is_not_read_in_place() {
        let wide = ChainAdmit::new(&[(1, Repeat::Last)], Span::range(4, 5), Span::range(4, 1));
        let _ = sole_head(&wide, &FLAG_ANY);
    }

    #[test]
    #[should_panic(expected = "says no other follows")]
    fn an_identity_that_says_another_follows_is_not_read_in_place() {
        let follows = ChainAdmit::new(
            &[(0x85, Repeat::Last)],
            Span::range(0, 8),
            Span::range(4, 1),
        );
        let _ = sole_head(&follows, &FLAG_ANY);
    }

    /// The rule of a site that reads the last entry in place holds the scan the
    /// type names, by which its frame is told.
    #[test]
    #[should_panic(expected = "the scan its admission names")]
    fn a_rule_scanned_by_another_scan_than_its_last_entry_is_told_by_is_refused() {
        let last = sole_last::<Bodies, 10, 4>(&FLAG_ANY, &SOLE_ONCE);
        let _ = ChainSiteRule::new(SITE, scan_at(&FLAG_AT_4), last);
    }

    /// docs/adr/0225, D7, twelfth amendment: the rank of an entry is read by
    /// one call of the one function that counts it, once for each entry, in the
    /// walker and in the straight read out of line alike. A walker a hook names
    /// reads it by the same function. A count of calls, not of instructions
    /// (`crate::calls`). The entry a site reads in place asks for none
    /// ([`a_chain_of_one_identity_makes_this_many_calls`]).
    ///
    /// Turns red where a walk out of line reads a rank by a count of its own.
    #[test]
    fn a_rank_is_read_by_one_shared_call_in_every_walk_out_of_line() {
        use crate::calls::{take, Body};
        const BYTES: &[u8] = &[0x05, 0x02, 0x08];
        let admit = reading::<Bodies>(&RULED_READING);
        let counted = |by_document: bool| {
            let _ = take();
            let mut target = Maybe::none();
            let mut hook = below_all();
            let mut r = SceReader::new(BYTES).admitting(ByDocument.set());
            let mut by_the_document = JudgedBy::<ByDocument, _>::of(&mut hook);
            let rule = (&FRAME_ANY, admit);
            let count = if by_document {
                walked_by(&mut by_the_document, &mut r, rule, &mut target)
            } else {
                walked_by(by_the_document.hook(), &mut r, rule, &mut target)
            };
            assert_eq!((count, r.verdict()), (2, Ok(())));
            take().of(Body::RankCounted)
        };
        assert_eq!(counted(false), 2, "the walker");
        assert_eq!(counted(true), 2, "the straight read");
        let _ = take();
        assert_eq!(RULED_READING.rank_of(0x08), Some(1));
        assert_eq!(take().of(Body::RankCounted), 1, "a walker a hook names");
    }

    /// docs/adr/0173, decision 4, amendment of 2026-12-25: how a chain ended is
    /// judged by a call only where there is anything to judge: the last entry
    /// read declares another, or the chain ends with its frame at a depth.
    ///
    /// Turns red where `RuleScan::close` calls the judgement of a chain that
    /// ended whole, or answers one with no call that is refused.
    #[test]
    fn how_a_chain_ended_is_judged_by_a_call_only_where_it_may_be_refused() {
        use crate::calls::{take, Body};
        let closed = |scan_table: &'static ChainScanTable, bytes: &'static [u8]| {
            let _ = take();
            let (count, verdict, _) = scan_by(scan_table, bytes, &mut ());
            (count, verdict, take().of(Body::ChainClosed))
        };
        assert_eq!(closed(&FLAG_ANY, &[0x04]), (1, Ok(()), 0));
        assert_eq!(closed(&FLAG_AT_4, &[0x84, 0x04, 0x04]), (2, Ok(()), 0));
        assert_eq!(closed(&FRAME_ANY, &[0x04, 0x04]), (2, Ok(()), 0));
        assert_eq!(closed(&FRAME_AT_2, &[0x04, 0x04]), (2, Ok(()), 1));
        assert_eq!(
            closed(&FRAME_AT_2, &[0x04, 0x04, 0x04]),
            (2, Err(CodecError::TooManyElements), 1)
        );
        // The frame ends where the entry declared would start: the read of
        // that entry refuses it, and there is nothing left to judge.
        assert_eq!(
            closed(&FLAG_ANY, &[0x84]),
            (1, Err(CodecError::NeedMoreBytes), 0)
        );
        // At its depth no entry is read after the last, which declares one: the
        // judgement refuses it, whether a byte is left or none.
        assert_eq!(
            closed(&FLAG_AT_4, &[0x84, 0x84, 0x84, 0x84]),
            (4, Err(CodecError::NeedMoreBytes), 1)
        );
        assert_eq!(
            closed(&FLAG_AT_4, &[0x84, 0x84, 0x84, 0x84, 0x04]),
            (4, Err(CodecError::TooManyElements), 1)
        );
    }

    /// docs/adr/0225, D7, fourteenth amendment: a walk leaves a chain at the
    /// entry that is refused, whichever step refuses it, and judges nothing of
    /// how the chain ended, though the entry before declared another: the frame
    /// has its verdict, and no turn reads what the turn before it declared.
    ///
    /// Turns red where a step of `walk_chain_by` that finds the frame refused
    /// leaves the loop for `RuleScan::close`, which then calls the judgement in
    /// every turn but the first. That a compiler holds the loop once for it is
    /// read off an image by `scripts/codec_frame_probe.sh`.
    #[test]
    fn a_walk_judges_no_end_of_a_chain_an_entry_of_which_is_refused() {
        use crate::calls::{take, Body};
        let closed = || take().of(Body::ChainClosed);
        let _ = take();
        // Each frame's first entry is whole and declares another, which is
        // refused by the step named.
        for (step, (count, verdict, _), judged, why) in [
            (
                "its read",
                scan_by(&FLAG_ANY, &[0x84, 0x05], &mut ()),
                closed(),
                CodecError::NeedMoreBytes,
            ),
            (
                "the admission",
                scan_admitting(&FLAG_ANY, plain(&ADMIT), &[0x84, 0x1C], &mut ()),
                closed(),
                CodecError::ChainEntryRefused,
            ),
            (
                "the codec of its body",
                scan_admitting(
                    &FLAG_ANY,
                    reading::<Bodies>(&RULED_READING),
                    &[0x85, 0x02, 0x05, 0x03],
                    &mut below_all(),
                ),
                closed(),
                CodecError::ChainEntryRefused,
            ),
            (
                "the hook",
                scan_by(
                    &FLAG_ANY,
                    &[0x84, 0x88],
                    &mut Below {
                        limit: 0x85,
                        seen: heapless::Vec::new(),
                    },
                ),
                closed(),
                CodecError::ChainEntryRefused,
            ),
        ] {
            assert_eq!((count, verdict), (1, Err(why)), "refused by {step}");
            assert_eq!(judged, 0, "refused by {step}");
        }
    }

    /// docs/adr/0225, D7, fourteenth amendment: a loop whose rule is a type
    /// decides by the scan every other loop decides by, so it judges how its
    /// chain ended by the same call and only where that may be refused, and a
    /// walk of it leaves a chain at the entry that is refused.
    ///
    /// Turns red where `read_chain_into` or `walk_chain` judges the end of a
    /// chain that ended whole, or by a judgement of its own; and, by its walks
    /// refused at their second entry, where such a walk leaves by the end of
    /// its loop.
    #[test]
    fn a_loop_whose_rule_is_a_type_judges_how_its_chain_ended_as_every_loop_does() {
        use crate::calls::{take, Body};
        /// The entries a loop read, the frame's verdict and the judgements made.
        type Judged = (usize, Result<(), CodecError>, u32);
        fn read<C: ChainRule<'static, Entry, 1>>(bytes: &'static [u8]) -> Judged {
            let _ = take();
            let (list, verdict, _) = read_all::<C>(bytes);
            (list.len(), verdict, take().of(Body::ChainClosed))
        }
        fn walk<C: ChainScanRule<Entry>>(bytes: &'static [u8], limit: u8) -> Judged {
            let _ = take();
            let mut r = SceReader::new(bytes);
            let mut hook = Below {
                limit,
                seen: heapless::Vec::new(),
            };
            let count = walk_chain::<Walk, C, _, 1>(&mut r, &mut hook, &mut scan());
            (count as usize, r.verdict(), take().of(Body::ChainClosed))
        }
        // Ended whole: at the entry whose flag is clear, with the frame, and
        // with the frame at a depth, which alone has a byte left to look for.
        assert_eq!(read::<FlagAny>(&[0x84, 0x04, 0x04]), (2, Ok(()), 0));
        assert_eq!(walk::<FlagAny>(&[0x84, 0x04, 0x04], 0xFF), (2, Ok(()), 0));
        assert_eq!(read::<FrameAny>(&[0x04, 0x04]), (2, Ok(()), 0));
        assert_eq!(walk::<FrameAny>(&[0x04, 0x04], 0xFF), (2, Ok(()), 0));
        assert_eq!(read::<FrameAt2>(&[0x04, 0x04]), (2, Ok(()), 1));
        assert_eq!(walk::<FrameAt2>(&[0x04, 0x04], 0xFF), (2, Ok(()), 1));
        // At its depth, the last entry declaring another.
        let past = Err(CodecError::TooManyElements);
        assert_eq!(read::<FlagAt2>(&[0x84, 0x84, 0x04]), (2, past, 1));
        assert_eq!(walk::<FlagAt2>(&[0x84, 0x84, 0x04], 0xFF), (2, past, 1));
        // Refused at the second entry, by its read and by the hook, after a
        // first that declares it.
        let short = Err(CodecError::NeedMoreBytes);
        assert_eq!(walk::<FlagAny>(&[0x84, 0x05], 0xFF), (1, short, 0));
        let refused = Err(CodecError::ChainEntryRefused);
        assert_eq!(walk::<FlagAny>(&[0x84, 0x88], 0x85), (1, refused, 0));
    }

    /// What a frame of one chain answers: the count where it was read whole,
    /// or its refusal, why the entry refused was, and the heads the hook was
    /// shown.
    type Framed = (
        Result<u32, CodecError>,
        Option<Refusal>,
        heapless::Vec<u8, 8>,
    );

    /// Read `frame`, one chain by the rule of [`SITE`] scanned by
    /// [`FRAME_ANY`] and judged by [`ADMIT`], from a cursor that carries
    /// `carried`, judged by `admission` ([`SceCursor::read_frame_by`]).
    fn framed<S: Admission>(admission: S, carried: &'static AdmissionSet, frame: &[u8]) -> Framed {
        let mut hook = below_all();
        let mut cursor = crate::codec::SceCursor::new(frame).admitting(carried);
        let rule = rule_of(&FRAME_ANY, plain(&ADMIT));
        let counted = cursor.read_frame_by(admission, &mut hook, |r, h| {
            h.walk::<Walk, _, 1>(r, rule, &mut scan())
        });
        (
            counted,
            cursor.refused().map(|(_, refused)| refused.why),
            hook.seen,
        )
    }

    /// [`framed`] by the hook's own walk, from a reader of `set`.
    fn hooked(set: &'static AdmissionSet, frame: &[u8]) -> Framed {
        let mut hook = below_all();
        let mut r = SceReader::new(frame).admitting(set);
        let count =
            hook.walk::<Walk, _, 1>(&mut r, rule_of(&FRAME_ANY, plain(&ADMIT)), &mut scan());
        (
            r.verdict().map(|()| count),
            r.refused().map(|(_, refused)| refused.why),
            hook.seen,
        )
    }

    /// docs/adr/0225, D7, ninth amendment: a frame read by an admission its
    /// caller names ([`SceCursor::read_frame_by`]) is judged by the set the
    /// admission states, whatever set the cursor carries, its hook shown each
    /// entry as the hook's own walk shows it, and the entry refused answered
    /// by the cursor: by the document's own set from a cursor that reads past
    /// an unknown mandatory entry, and by that set from a cursor of the
    /// document's, over every frame of up to two bytes.
    ///
    /// Turns red where `read_frame_by` leaves the frame's reader the cursor's
    /// set, hands `read` a hook that shows an entry otherwise, or keeps no
    /// refusal in the cursor.
    #[test]
    fn a_frame_read_by_an_admission_is_judged_by_the_set_it_states() {
        let mut differ = 0u32;
        let mut buffer = [0u8; 2];
        for len in 0..=2usize {
            for n in 0..1usize << (8 * len) {
                for (at, byte) in buffer[..len].iter_mut().enumerate() {
                    *byte = (n >> (8 * at)) as u8;
                }
                let frame = &buffer[..len];
                let (document, read_past) = (
                    hooked(&AdmissionSet::DOCUMENT, frame),
                    hooked(&READ_PAST, frame),
                );
                differ += u32::from(document != read_past);
                assert_eq!(
                    framed(ByDocument, &READ_PAST, frame),
                    document,
                    "by the document: {frame:02x?}"
                );
                assert_eq!(
                    framed(BySet(&READ_PAST), &AdmissionSet::DOCUMENT, frame),
                    read_past,
                    "by the set: {frame:02x?}"
                );
            }
        }
        assert!(differ > 0, "no frame is judged otherwise by the two sets");
    }

    /// [`framed`], the frame read from the cursor while `admission` judges
    /// what is read from it ([`SceCursor::judged_by`]), and the set the
    /// cursor carries after it.
    fn framed_from<S: Admission>(
        admission: S,
        carried: &'static AdmissionSet,
        frame: &[u8],
    ) -> (Framed, Option<&'static AdmissionSet>) {
        let mut hook = below_all();
        let mut cursor = crate::codec::SceCursor::new(frame).admitting(carried);
        let rule = rule_of(&FRAME_ANY, plain(&ADMIT));
        let counted = cursor.judged_by(admission, &mut hook, |cursor, h| {
            cursor.read_frame(|r| h.walk::<Walk, _, 1>(r, rule, &mut scan()))
        });
        (
            (
                counted,
                cursor.refused().map(|(_, refused)| refused.why),
                hook.seen,
            ),
            cursor.admission(),
        )
    }

    /// docs/adr/0202, amendment of 2026-12-25: a frame read from a cursor
    /// while an admission its caller names judges what is read from it
    /// ([`SceCursor::judged_by`]) answers what the frame read by that
    /// admission answers ([`SceCursor::read_frame_by`]), its refused entry the
    /// cursor's, and the cursor then carries the set it carried before, over
    /// every frame of one byte.
    ///
    /// Turns red where `judged_by` leaves the cursor its own set while it is
    /// read from or the admission's set after it, or shows the hook otherwise.
    #[test]
    fn a_cursor_judged_by_an_admission_reads_as_a_frame_read_by_it() {
        let mut differ = 0u32;
        for byte in 0..=u8::MAX {
            let frame = &[byte];
            let by_document = framed(ByDocument, &READ_PAST, frame);
            let by_set = framed(BySet(&READ_PAST), &AdmissionSet::DOCUMENT, frame);
            differ += u32::from(by_document != by_set);
            assert_eq!(
                framed_from(ByDocument, &READ_PAST, frame),
                (by_document, Some(&READ_PAST)),
                "by the document: {frame:02x?}"
            );
            assert_eq!(
                framed_from(BySet(&READ_PAST), &AdmissionSet::DOCUMENT, frame),
                (by_set, Some(&AdmissionSet::DOCUMENT)),
                "by the set: {frame:02x?}"
            );
        }
        assert!(differ > 0, "no frame is judged otherwise by the two sets");
    }

    /// docs/adr/0199, amendment of 2026-12-10: an entry that bears another
    /// mandatory mark than a known identity is an entry of an identity the
    /// chain does not know, whatever its other bits are.
    #[test]
    fn an_entry_whose_mark_differs_from_a_known_identitys_is_an_unknown_one() {
        // The number 2 marked mandatory, the identity 6: refused where the set
        // refuses an unknown mandatory entry, the identity refused whole.
        assert_eq!(
            scan_under(&AdmissionSet::DOCUMENT, &[0x18]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(6, true, Refusal::UnknownMandatory)
            )
        );
        // Read past where the set reads one past: counted, not shown, and no
        // repeat of the entry of 2 after it.
        assert_eq!(
            scan_under(&READ_PAST, &[0x18, 0x08]),
            (2, Ok(()), heapless::Vec::from_slice(&[0x08]).unwrap(), None)
        );
        // The number 1 marked mandatory, the identity 5, read past where the
        // set reads one past: its body is not read, so a target of 3, which
        // the body of 1 refuses, refuses nothing.
        assert_eq!(
            scan_under(&READ_PAST, &[0x15, 0x03, 0x08]),
            (2, Ok(()), heapless::Vec::from_slice(&[0x08]).unwrap(), None)
        );
    }

    /// The site of another chain than [`SITE`].
    const OTHER_SITE: ChainSite = ChainSite::new(2);

    /// A set that reads the body of identity 1 of the chain at [`SITE`] by a
    /// codec that reads none of it, every rule refusing.
    static EMPTY_BODY: AdmissionSet = AdmissionSet {
        refuse_unknown_mandatory: true,
        refuse_unknown: false,
        reserved: ReservedRule::Refuse,
        refuse_unread_body: true,
        bodies: &[SetBody::of::<Bodies>(SITE, 1, "empty")],
    };

    /// A set that reads the body of identity 2 by [`TargetWalk`] where the
    /// document reads none of it.
    static TARGET_BODY: AdmissionSet = AdmissionSet {
        refuse_unknown_mandatory: true,
        refuse_unknown: false,
        reserved: ReservedRule::Refuse,
        refuse_unread_body: true,
        bodies: &[SetBody::of::<Bodies>(SITE, 2, "target")],
    };

    /// The same reads as [`EMPTY_BODY`]'s, of another chain.
    static ELSEWHERE: AdmissionSet = AdmissionSet {
        refuse_unknown_mandatory: true,
        refuse_unknown: false,
        reserved: ReservedRule::Refuse,
        refuse_unread_body: true,
        bodies: &[SetBody::of::<Bodies>(OTHER_SITE, 1, "empty")],
    };

    /// docs/adr/0199, amendment of 2026-12-10: a set reads a known identity's
    /// body by the codec it names in place of the document's, and is judged by
    /// its rules as the document's codec would be; a set's body of another
    /// chain reads nothing of this one.
    #[test]
    fn a_set_reads_a_known_identitys_body_by_the_codec_it_names() {
        // The document's codec reads the target whole; the set's reads none
        // of it, and the set refuses what a body leaves unread.
        assert_eq!(scan_under(&STRICT, &[0x05, 0x02]).1, Ok(()));
        assert_eq!(
            scan_under(&EMPTY_BODY, &[0x05, 0x02]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(1, false, Refusal::UnreadBody)
            )
        );
        // A body too short for the document's codec is whole for the set's.
        assert_eq!(
            scan_under(&EMPTY_BODY, &[0x04]),
            (1, Ok(()), heapless::Vec::from_slice(&[0x04]).unwrap(), None)
        );
        // The set reads a body the document reads none of: identity 2 holds
        // the target 3, which the set's codec refuses.
        assert_eq!(scan_under(&STRICT, &[0x08]).1, Ok(()));
        assert_eq!(
            scan_under(&TARGET_BODY, &[0x09, 0x03]).3,
            refused(
                2,
                false,
                Refusal::MalformedBody(CodecError::UndeclaredEnumValue)
            )
        );
        assert_eq!(scan_under(&TARGET_BODY, &[0x09, 0x02]).1, Ok(()));
        // A set's body of another chain is not this chain's.
        assert_eq!(scan_under(&ELSEWHERE, &[0x05, 0x02]).1, Ok(()));
        let named = |set: &AdmissionSet, site, id| {
            set.body_of(site, id).map(SetBody::number_among::<Bodies>)
        };
        assert_eq!(named(&EMPTY_BODY, OTHER_SITE, 1), None);
        assert_eq!(named(&ELSEWHERE, OTHER_SITE, 1), Some(Ok(Some(1))));
        assert_eq!(named(&STRICT, SITE, 1), None);
        // A set's body is numbered by the name of its codec among those of
        // the chain's bodies, where its `static` is: [`Bodies`] numbers
        // "target" 0 and "empty" 1, and a name it holds no codec of none.
        assert_eq!(named(&EMPTY_BODY, SITE, 1), Some(Ok(Some(1))));
        assert_eq!(named(&TARGET_BODY, SITE, 2), Some(Ok(Some(0))));
        let unheld = SetBody::of::<Bodies>(SITE, 1, "emptyy");
        assert_eq!(unheld.number_among::<Bodies>(), Ok(None));
        assert_eq!(codec_number(Bodies::CODECS, "empt"), NO_PLACE);
        assert_eq!(codec_number(Bodies::CODECS, "emptyy"), NO_PLACE);
        assert_eq!(codec_number(&[], "empty"), NO_PLACE);
    }

    /// The codecs of [`Bodies`] as another generation of the same documents
    /// numbers them: "empty" 0 and "target" 1. Its sets alone are read here,
    /// and no chain by it.
    enum BodiesElsewhere {}

    impl ChainBodies for BodiesElsewhere {
        const CODECS: &'static [&'static str] = &["empty", "target"];
        const NUMBERS: &'static [u8] = &[];

        type Keeps<'n, 'f: 'n> = ();

        fn judge<'n, 'f: 'n>(
            _number: u8,
            _reader: &mut SceReader<'f>,
            _place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> bool {
            false
        }
    }

    /// docs/adr/0225, D7, seventeenth amendment: a set whose number for a body
    /// is none of the codecs the read's bodies number, as one another generation
    /// of the same documents printed, refuses the body's entry by name, and no
    /// codec reads the body: neither the one at the set's place here nor the
    /// document's, whether the hook looks at a body or at none and whether the
    /// view keeps it or not. An entry the set names no codec for is read as
    /// before.
    ///
    /// Turns red where `codecs_numbered_from` answers one number for every
    /// list, which reads the body 0x02 by "target", the codec at the place 0
    /// here, and admits it; where `SetBody::number_among` answers a number of
    /// another list as a body that names no codec, which admits it by the
    /// document's; or where `ChainAdmit::known_body` records no refusal, which
    /// shows the entry with its body unread.
    #[test]
    fn a_set_that_numbers_other_codecs_is_refused_and_no_codec_reads_the_body() {
        use crate::calls::{take, Body};
        static ELSEWHERES: AdmissionSet = AdmissionSet {
            bodies: &[SetBody::of::<BodiesElsewhere>(SITE, 1, "empty")],
            ..AdmissionSet::DOCUMENT
        };
        // Its place among its own codecs is one of the codecs here, and each
        // number of the other list, that of no codec among them, is refused.
        assert_eq!(
            ELSEWHERES.bodies[0].number_among::<BodiesElsewhere>(),
            Ok(Some(0))
        );
        for name in ["empty", "target", "none of its codecs"] {
            assert_eq!(
                SetBody::of::<BodiesElsewhere>(SITE, 1, name).number_among::<Bodies>(),
                Err(Refusal::ForeignSetBody)
            );
        }
        // The number stands where the alignment of the identity left room.
        assert_eq!(core::mem::size_of::<SetBody>(), 16);
        assert_eq!(
            scan_under(&ELSEWHERES, &[0x05, 0x02]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(1, false, Refusal::ForeignSetBody)
            )
        );
        assert_eq!(
            scan_under(&ELSEWHERES, &[0x08]),
            scan_under(&STRICT, &[0x08])
        );
        let refused = (0, Some(Refusal::ForeignSetBody), None, false);
        let _ = take();
        assert_eq!(
            kept_under(&mut below_all(), &ELSEWHERES, &[0x05, 0x02]),
            refused
        );
        assert_eq!(take().of(Body::EntryJudged), 1);
        let mut hook = Bodied::default();
        assert_eq!(kept_under(&mut hook, &ELSEWHERES, &[0x05, 0x02]), refused);
        assert_eq!(take().of(Body::EntryRead), 1);
        assert!(hook.shown.is_empty());
    }

    /// [`Bodies`], read where no set of the documents of its chains names the
    /// codec of a body ([`ChainBodies::CHOSEN_BY_SETS`]).
    enum UnchosenBodies {}

    impl ChainBodies for UnchosenBodies {
        const CODECS: &'static [&'static str] = Bodies::CODECS;
        const NUMBERS: &'static [u8] = Bodies::NUMBERS;
        const CHOSEN_BY_SETS: bool = false;

        type Keeps<'n, 'f: 'n> = <Bodies as ChainBodies>::Keeps<'n, 'f>;

        fn judge<'n, 'f: 'n>(
            number: u8,
            reader: &mut SceReader<'f>,
            place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> bool {
            Bodies::judge(number, reader, place)
        }
    }

    impl<'f, H> ChainBodiesShown<'f, H> for UnchosenBodies
    where
        H: ?Sized + BodyHook<'f, u8> + BodyHook<'f, ()>,
    {
        const SHOWN: bool = <Bodies as ChainBodiesShown<'f, H>>::SHOWN;

        fn read<'n>(
            reader: &mut SceReader<'f>,
            hook: &mut H,
            entry_of: (ChainSite, u64),
            number: u8,
            body: &'f [u8],
            refuse_unread: bool,
            place: Option<&mut KeptPlaceOf<'n, 'f, Self>>,
        ) -> Result<(), RefusedFor>
        where
            'f: 'n,
        {
            <Bodies as ChainBodiesShown<'f, H>>::read(
                reader,
                hook,
                entry_of,
                number,
                body,
                refuse_unread,
                place,
            )
        }
    }

    /// docs/adr/0225, D7, seventh amendment: bodies no set of their documents
    /// chooses a codec of read each body by the number the chain's table holds
    /// for its rank, whatever codec the reader's set names, so a set built by
    /// hand that names one is read as the set that names none.
    ///
    /// Turns red where `ChainAdmit::known_body` asks the set of bodies whose
    /// `CHOSEN_BY_SETS` is `false`, or leaves out asking it of bodies whose
    /// `CHOSEN_BY_SETS` holds.
    #[test]
    fn bodies_no_set_chooses_are_read_by_the_number_of_their_rank_alone() {
        for bytes in [&[0x05u8, 0x02][..], &[0x04], &[0x09, 0x03]] {
            assert_eq!(
                scan_under_by::<UnchosenBodies>(&EMPTY_BODY, bytes),
                scan_under(&STRICT, bytes)
            );
            assert_eq!(
                scan_under_by::<UnchosenBodies>(&TARGET_BODY, bytes),
                scan_under(&STRICT, bytes)
            );
        }
        assert_ne!(
            scan_under(&EMPTY_BODY, &[0x05, 0x02]),
            scan_under(&STRICT, &[0x05, 0x02])
        );
        assert_ne!(
            scan_under(&TARGET_BODY, &[0x09, 0x03]),
            scan_under(&STRICT, &[0x09, 0x03])
        );
    }

    /// docs/adr/0225, D7, amendment of 2026-12-20 at a downstream consumer's
    /// request: the chains over one entry codec read their bodies by one type,
    /// each chain's bodies the numbers that type's table holds by rank from the
    /// place its admission holds, so two chains that read one identity's body
    /// by two codecs differ by data alone and are walked by one instance. A
    /// rank whose number is `NO_PLACE` is read by no codec; a set that names a
    /// codec for an identity reads it by that codec, whatever the chain's
    /// number for its rank; and an admission that holds no place reads no
    /// body, whatever the set names, since the walker takes no body step of it.
    ///
    /// Turns red where `ChainAdmit::known_body` reads a rank by another
    /// number than the chain's, reads one the chain numbers none for, or reads
    /// by the chain's number where the set names a codec; where
    /// `ChainAdmit::body_place` reads a rank's number from another place than
    /// its admission's plus its rank; or where `AdmitsReading::read_body`
    /// calls the read of a body for an admission that holds no place.
    #[test]
    fn the_chains_over_one_entry_read_their_bodies_by_one_type_at_their_own_numbers() {
        /// [`RULED`], identity 1 read as a target and 2 by the codec of no
        /// field.
        static BY_TARGET: ChainAdmit = RULED.reading(0, 1);
        /// [`RULED`], identity 1 read by the codec of no field and 2 as a
        /// target.
        static SWAPPED: ChainAdmit = RULED.reading(2, 1);
        /// [`RULED`], identity 1 read by no codec.
        static BY_NONE: ChainAdmit = RULED.reading(4, 1);
        /// The entry refused of the chain at [`SITE`] that admits by `admit`
        /// and reads the body of each rank at the number it holds for it,
        /// `bytes` read under `set`.
        fn under(
            admit: &'static ChainAdmit,
            set: &'static AdmissionSet,
            bytes: &'static [u8],
        ) -> Option<Refusal> {
            let mut r = SceReader::new(bytes).admitting(set);
            scan_through(
                &mut r,
                &FRAME_ANY,
                reading::<Bodies>(admit),
                &mut below_all(),
            );
            r.refused().map(|(_, refused)| refused.why)
        }
        // Identity 1 holding the target 2: read whole as a target, and left
        // unread by the codec of no field, which the strict set refuses.
        assert_eq!(under(&BY_TARGET, &STRICT, &[0x05, 0x02]), None);
        assert_eq!(
            under(&SWAPPED, &STRICT, &[0x05, 0x02]),
            Some(Refusal::UnreadBody)
        );
        // Identity 1 holding the target 3, which a target refuses: read by
        // none where its rank has no number, or the admission holds no place.
        assert_eq!(
            under(&BY_TARGET, &STRICT, &[0x05, 0x03]),
            Some(Refusal::MalformedBody(CodecError::UndeclaredEnumValue))
        );
        assert_eq!(under(&BY_NONE, &STRICT, &[0x05, 0x03]), None);
        assert_eq!(under(&RULED, &STRICT, &[0x05, 0x03]), None);
        // The set's codec, whatever the chain's number.
        for admit in [&BY_TARGET, &BY_NONE] {
            assert_eq!(
                under(admit, &EMPTY_BODY, &[0x05, 0x02]),
                Some(Refusal::UnreadBody)
            );
        }
        // An admission that holds no place reads no body, the set's neither.
        assert_eq!(under(&RULED, &EMPTY_BODY, &[0x05, 0x02]), None);
    }

    /// An admission whose numbers run past the table of the bodies it reads by
    /// is no rule's: its `AdmitsReading` is refused where it is made, in the
    /// `static` of a generated rule as it compiles (docs/adr/0225, D7,
    /// amendment of 2026-12-20). [`Bodies`] holds six numbers, so the two of
    /// an admission of two ranks start at 4 at the latest.
    ///
    /// Turns red where `AdmitsReading::new` takes an admission whose place and
    /// ranks run past its bodies' table.
    #[test]
    #[should_panic(expected = "an admission's numbers lie in the table of the bodies it reads by")]
    fn an_admission_whose_numbers_run_past_its_bodies_table_is_refused() {
        static LAST: ChainAdmit = RULED.reading(4, 1);
        static PAST: ChainAdmit = RULED.reading(5, 1);
        let _ = reading::<Bodies>(&LAST);
        let _ = reading::<Bodies>(&PAST);
    }

    /// A site's rule is a value of the site and of places, the scan's, the
    /// admission's and those of the runs its view keeps and notes by in the
    /// tables of its set, so a generated codec holds it in a constant a read
    /// hands its walk; and none of them is an address, so no image relocates
    /// that constant, wherever it lies (docs/adr/0225, D7, fifth and sixteenth
    /// amendments); what the rule names is what its tables hold at those
    /// places.
    ///
    /// Turns red where `ChainSiteRule` holds its site, a scan, an admission or
    /// a table of places by address, where `ChainSiteRule::scan` or
    /// `AdmitsReading::admission` reads another place than the one named, or
    /// where `AdmitsReading::placed` reads a rank's place off another place
    /// than its run's start and the rank, or reads a rank another admission
    /// made, or where `ChainSiteRule::admit` answers a rank of another place
    /// or another rank than the admission's.
    #[test]
    fn a_sites_rule_is_its_site_and_two_places_in_its_sets_tables() {
        const RULE: ChainSiteRule<AdmitsReading<Tables, ()>> =
            ChainSiteRule::new(SITE, 2, AdmitsReading::new(4));
        const ALL: ChainSiteRule<AdmitsEvery<Tables>> = ChainSiteRule::new(SITE, 6, EVERY);
        // A number of 32 bits and four of 16, and the first two of them: of one
        // size on every target, which a rule that holds an address is not.
        assert_eq!(
            core::mem::size_of::<ChainSiteRule<AdmitsReading<Tables, ()>>>(),
            12
        );
        assert_eq!(
            core::mem::size_of::<ChainSiteRule<AdmitsEvery<Tables>>>(),
            8
        );
        assert_eq!(RULE.site(), SITE);
        assert_eq!(RULE.scan(), Some(&FRAME_ANY));
        assert_eq!(RULE.admission(), Some(&RULED));
        assert_eq!(ALL.scan(), Some(&FRAME_BY_EXTRA));
        assert_eq!(ALL.admission(), None);
        // The places of a view are two runs of the set's table, read at the
        // run's start and the rank; none where it names none, and none for an
        // entry with no rank.
        const PLACED: ChainSiteRule<AdmitsReading<Tables, ()>> =
            ChainSiteRule::new(SITE, 2, AdmitsReading::new(0).placing(0, 3));
        const NOTING: ChainSiteRule<AdmitsReading<Tables, ()>> =
            ChainSiteRule::new(SITE, 2, AdmitsReading::new(0).placing(NO_PLACES, 6));
        let none = usize::MAX;
        assert_eq!((ADMIT.stated(), RULED.stated()), (3, 2));
        for rank in 0..3u32 {
            let at = rank as usize;
            let (kept, noted) = (
                usize::from(KEPT_ONE_TWO[at]),
                usize::from(NOTED_FIVE_TWO[at]),
            );
            // SAFETY: each rank is below the three identities `ADMIT`, at the
            // place 0, states.
            let of_admit = Some(unsafe { Rank::stated_at(0, rank) });
            assert_eq!(PLACED.placed(of_admit), (kept, noted));
            assert_eq!(NOTING.placed(of_admit), (none, usize::from(KEPT_ONE[at])));
            assert_eq!(ALL.placed(of_admit), (none, none));
            if rank < 2 {
                // SAFETY: the rank is below the two `RULED`, at 4, states.
                let of_ruled = Some(unsafe { Rank::stated_at(4, rank) });
                assert_eq!(RULE.placed(of_ruled), (none, none));
                // A rank another admission of the set made places nothing.
                assert_eq!(PLACED.placed(of_ruled), (none, none));
            }
        }
        assert_eq!(PLACED.placed(None), (none, none));
        // A rule's admission answers the rank of an entry as a rank of its own
        // place; a site that states none shows the entry with no rank.
        let mut reader = SceReader::new(&[]);
        let mut seen = 0u64;
        let admitted = PLACED.admit(&mut reader, 0x08, &mut seen);
        assert!(admitted.shown);
        assert_eq!(admitted.rank.map(Rank::get), ADMIT.rank_of(0x08));
        assert_eq!(
            PLACED.placed(admitted.rank),
            (usize::from(KEPT_ONE_TWO[1]), usize::from(NOTED_FIVE_TWO[1]))
        );
        assert_eq!(
            ALL.admit(&mut reader, 0x08, &mut seen),
            SiteAdmitted {
                shown: true,
                rank: None
            }
        );
        assert!(PLACED.places_by_rank() && NOTING.places_by_rank());
        assert!(!RULE.places_by_rank() && !ALL.places_by_rank());
    }

    /// A set's table of places is its runs one after the other, and its
    /// length is theirs: a count of places that is not theirs is refused as
    /// the table is made.
    ///
    /// Turns red where `places_of` leaves a run out, puts one in another
    /// order, or takes a count other than the runs' places.
    #[test]
    fn a_sets_places_are_its_runs_one_after_the_other() {
        assert_eq!(
            Tables::PLACES,
            [0, 1, NO_PLACE, NO_PLACE, 1, 0, 0, NO_PLACE, NO_PLACE, 1, 0, NO_PLACE]
        );
        assert_eq!(places_of::<0>(&[]), [0u8; 0]);
        let short = std::panic::catch_unwind(|| places_of::<2>(&[&[1, 2, 3]]));
        let long = std::panic::catch_unwind(|| places_of::<4>(&[&[1, 2, 3]]));
        assert!(short.is_err() && long.is_err());
    }

    /// A view's run of places past its set's table is no rule's: it is
    /// refused where the rule is made, as a scan past the table is.
    ///
    /// Turns red where `AdmitsReading::placing` takes a run that ends past
    /// the table.
    #[test]
    #[should_panic(expected = "a view's slots by rank are a run of its set's table")]
    fn a_view_whose_places_run_past_its_sets_table_is_refused() {
        // [`ADMIT`] states three identities, so a run from the last place
        // ends two past the table.
        let last = u16::try_from(Tables::PLACES.len() - 1).expect("the table holds few places");
        let _ = AdmitsReading::<Tables, ()>::new(0).placing(last, NO_PLACES);
    }

    /// A rule whose scan lies past its set's table of scans is no rule: it is
    /// refused where it is made, in the constant of a generated rule as it
    /// compiles.
    ///
    /// Turns red where `ChainSiteRule::new` takes a place past the table.
    #[test]
    #[should_panic(expected = "a chain's scan is one of its set's table")]
    fn a_rule_whose_scan_lies_past_its_sets_table_is_refused() {
        let past = u16::try_from(Tables::SCANS.len()).expect("the table holds few scans");
        let _ = ChainSiteRule::new(SITE, past, EVERY);
    }

    /// An admission that lies past its set's table of admissions is no rule's:
    /// it is refused where it is made, as a rule's scan is.
    ///
    /// Turns red where `AdmitsReading::new` takes a place past the table.
    #[test]
    #[should_panic(expected = "an admission is one of its set's table")]
    fn an_admission_past_its_sets_table_is_refused() {
        let past = u16::try_from(Tables::ADMITS.len()).expect("the table holds few admissions");
        let _ = AdmitsReading::<Tables, ()>::new(past);
    }

    /// Two sets are one where they hold the same rules and read the same
    /// bodies by the same codecs: a set's body is the codec it names.
    #[test]
    fn sets_are_compared_by_their_rules_and_the_codecs_they_read_by() {
        static AGAIN: AdmissionSet = AdmissionSet {
            refuse_unknown_mandatory: true,
            refuse_unknown: false,
            reserved: ReservedRule::Refuse,
            refuse_unread_body: true,
            bodies: &[SetBody::of::<Bodies>(SITE, 1, "empty")],
        };
        assert_eq!(EMPTY_BODY, AGAIN);
        assert_ne!(EMPTY_BODY, STRICT);
        assert_ne!(EMPTY_BODY, ELSEWHERE);
    }

    #[test]
    fn the_first_entry_refused_is_the_frames() {
        // Both entries offend; the scan stops at the first.
        assert_eq!(
            scan_under(&STRICT, &[0x1C, RESERVED | 0x08]),
            (
                0,
                Err(CodecError::ChainEntryRefused),
                heapless::Vec::new(),
                refused(7, true, Refusal::UnknownMandatory)
            )
        );
    }

    /// An observer's reader carries no set, so nothing is judged: an unknown
    /// mandatory entry, the reserved value and a body its codec refuses are
    /// each read and shown, and no entry is refused (docs/adr/0229, D2).
    ///
    /// Turns red where `ChainAdmit::admits` judges an entry of a reader that
    /// carries no set.
    #[test]
    fn an_observer_is_judged_by_no_set() {
        let mut hook = below_all();
        let mut r = SceReader::new(&[0x1C, RESERVED | 0x08, 0x05, 0x03])
            .admitting(&STRICT)
            .observing();
        let count = scan_through(
            &mut r,
            &FRAME_ANY,
            reading::<Bodies>(&RULED_READING),
            &mut hook,
        );
        assert_eq!((count, r.verdict(), r.remaining()), (3, Ok(()), 0));
        assert_eq!(r.refused(), None);
        assert_eq!(hook.seen, [0x1C, 0x68, 0x05]);
    }

    /// A chain in a part of a frame a length names is judged by the set the
    /// frame's reader carries, and the entry it refuses is the frame's, with
    /// the chain it is of, where no refusal came before it (docs/adr/0229, D2).
    ///
    /// Turns red where `SceReader::begin_within` begins the part by another set
    /// than the reader's, where `SceReader::end_within` drops the entry the part
    /// refused, or where `SceReader::refuse_entry` records one on a failed frame.
    #[test]
    fn a_part_of_a_frame_is_judged_by_the_frames_set_and_hands_its_refusal_back() {
        let scan_part = |r: &mut SceReader<'static>, n: u8| {
            r.within(n, |part| {
                scan_through(
                    part,
                    &FRAME_ANY,
                    reading::<Bodies>(&RULED_READING),
                    &mut below_all(),
                )
            })
        };
        // The unknown mandatory entry the document's set refuses.
        let mut r = SceReader::new(&[0x08, 0x1C, 0x08]);
        assert_eq!(scan_part(&mut r, 2), 1);
        assert_eq!(r.verdict(), Err(CodecError::ChainEntryRefused));
        assert_eq!(
            r.refused(),
            refused(7, true, Refusal::UnknownMandatory).map(|entry| (SITE, entry))
        );
        // The frame's set is the part's.
        let mut r = SceReader::new(&[0x08, 0x1C, 0x08]).admitting(&READ_PAST);
        assert_eq!(scan_part(&mut r, 2), 2);
        assert_eq!((r.verdict(), r.refused()), (Ok(()), None));
        assert_eq!(r.remaining(), 1);
        // A part of an observer's frame is an observer's.
        let mut r = SceReader::new(&[RESERVED | 0x08, 0x1C]).observing();
        assert_eq!(scan_part(&mut r, 2), 2);
        assert_eq!((r.verdict(), r.refused()), (Ok(()), None));
        // A frame that failed before keeps its refusal, and no entry is it.
        let mut r = SceReader::new(&[0x1C]);
        r.fail(CodecError::TooManyElements);
        assert_eq!(scan_part(&mut r, 1), 0);
        assert_eq!(r.verdict(), Err(CodecError::TooManyElements));
        assert_eq!(r.refused(), None);
        // A part that fails otherwise after no entry was refused hands none.
        let mut r = SceReader::new(&[0x08, 0x05]);
        assert_eq!(scan_part(&mut r, 2), 1);
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
        assert_eq!(r.refused(), None);
    }

    /// A cursor answers the entry the last frame read from it was refused for,
    /// and every frame read from it is read by the set it carries
    /// (docs/adr/0229, D2).
    ///
    /// Turns red where `SceCursor::begin_frame` begins the frame by another set
    /// than the cursor's, or `SceCursor::end_frame` keeps the entry of an
    /// earlier frame or drops this one's.
    #[test]
    fn a_cursor_answers_the_entry_its_last_frame_was_refused_for() {
        let read = |cursor: &mut crate::codec::SceCursor<'static>| {
            cursor.read_frame(|r| {
                r.within(1u8, |entry| {
                    scan_through(
                        entry,
                        &FRAME_ANY,
                        reading::<Bodies>(&RULED_READING),
                        &mut below_all(),
                    )
                })
            })
        };
        let mut cursor = crate::codec::SceCursor::new(&[0x08, 0x1C]);
        assert_eq!(cursor.admission(), Some(&AdmissionSet::DOCUMENT));
        assert_eq!(read(&mut cursor), Ok(1));
        assert_eq!(cursor.refused(), None);
        assert_eq!(read(&mut cursor), Err(CodecError::ChainEntryRefused));
        assert_eq!(
            cursor.refused(),
            refused(7, true, Refusal::UnknownMandatory).map(|entry| (SITE, entry))
        );
        // The refused frame is read again from where it starts, by a set that
        // reads the entry past; the entry refused before is no longer answered.
        let mut cursor = cursor.admitting(&READ_PAST);
        assert_eq!(read(&mut cursor), Ok(1));
        assert_eq!((cursor.remaining(), cursor.refused()), (0, None));
        // A frame short of its bytes refuses no entry.
        assert_eq!(read(&mut cursor), Err(CodecError::NeedMoreBytes));
        assert_eq!(cursor.refused(), None);
    }

    #[test]
    #[should_panic(expected = "a reserved value lies within the range it is held in")]
    fn a_reserved_value_past_its_range_is_refused() {
        let _ = ChainRules::new().reserving(Span::range(5, 2), 4);
    }

    #[test]
    #[should_panic(expected = "no identity a chain knows holds its reserved value")]
    fn a_known_identity_that_holds_the_reserved_value_is_refused() {
        // The reserved value is bit 3 set, within the identity's bits 2 to 4:
        // identity 2 holds it.
        const BIT_3: &ChainRules = &ChainRules::new().reserving(Span::range(3, 1), 1);
        let _ = ChainAdmit::new(&[(2, Repeat::Last)], Span::range(2, 3), Span::range(4, 1))
            .ruled(BIT_3);
    }

    /// docs/adr/0199, D3: an admission knows the identities of its table, and
    /// an identity the build's table leaves out is one it does not know.
    #[test]
    fn an_admission_knows_the_identities_its_build_holds() {
        const KNOWN: ChainAdmit = ChainAdmit::new(
            &[(0x1, Repeat::Last), (0x2, Repeat::Refuse)],
            Span {
                shift: 0,
                mask: 0x7f,
            },
            Span::range(4, 1),
        );
        assert!(KNOWN.knows(0x1));
        assert!(KNOWN.knows(0x2));
        assert!(!KNOWN.knows(0x3));
        assert!(!KNOWN.knows(0x11));
    }
}

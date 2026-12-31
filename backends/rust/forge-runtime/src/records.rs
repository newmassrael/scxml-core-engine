// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael

//! A sequence of frames read one record at a time, and the hook a chain's
//! entries are shown to as they are read (docs/adr/0130).
//!
//! [`Records`] reads the frames of one codec laid one after the other, through
//! one [`SceReader`]: the first refusal of any record is the sequence's verdict
//! (docs/adr/0128). A generated `{Codec}Records` peeks each record's tag and
//! hands the consumer a [`Record`], a borrow of the reader and nothing else; the
//! body is read only when the consumer asks for it ([`Record::read`]), so the
//! stack under the consumer's call holds the view of the one kind it reads. A
//! record handed out and not read is skipped by the next head, as the kind it
//! was handed out as and no other: the stack under the skip holds that kind's
//! view, never the view of every kind. A spanned read
//! ([`Record::read_spanned`]) hands back, beside the view, the bytes the
//! record occupies, or the record's refusal and nothing of it.
//!
//! [`ChainHook`] is shown each entry of a `<sce:tlv-chain>` right after it is
//! read, in the one read of the frame, as the read decoded it and as the bytes
//! it occupies, and may refuse it ([`EntryRefused`]); what it refuses is the
//! frame's refusal, [`CodecError::ChainEntryRefused`] (docs/adr/0171).
//!
//! A chain that states which entries it admits is judged by the set of rules
//! its reader names on the cursor, the reader or the records the read starts
//! from ([`AdmissionSet`], [`crate::codec::SceCursor::admitting`],
//! docs/adr/0229, D2), and the entry it refused is answered there with its
//! identity and why ([`RefusedEntry`], [`crate::codec::SceCursor::refused`],
//! docs/adr/0199). A hook is shown entries and judges its own; what a chain
//! admits is none of its answers.

use core::marker::PhantomData;

use crate::chain::{
    codec_number, codecs_numbered_from, walk_chain_with, Admits, ChainBodies, ChainBodiesShown,
    ChainSiteRule, EntryCarriers, HoldsFirst, KeepsOf, Kept, NO_PLACE,
};
use crate::codec::CodecError;
use crate::law::Judge;
use crate::reader::SceReader;
use crate::view::{ListWalk, ListWalkWith};

/// The chain an entry belongs to: the number of the chain among the chains of
/// its document set (docs/adr/0225, D7, sixteenth amendment), which a hook
/// compares, or matches, with the constant the chain's codec names it by,
/// `{CODEC}_{FIELD}_SITE`.
///
/// It is a number of its set and of nothing else: two chains of one set are
/// two numbers, and the generator refuses a set two of whose chains are one;
/// chains of two sets may be one number, so a hook that reads the entries of
/// two sets tells them apart by which of the two it reads. It is on no wire,
/// and a set generated again from other documents may number a chain anew
/// where its codec or its field is renamed, so no store holds it. It holds no
/// address, so no constant that holds it is one a position-independent image
/// relocates; the names it stands for are the generated `chain_site_name`'s
/// to say.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ChainSite(u32);

impl ChainSite {
    /// The chain whose number in its set is `number`.
    pub const fn new(number: u32) -> Self {
        Self(number)
    }

    /// The chain's number in its set.
    pub const fn number(self) -> u32 {
        self.0
    }
}

/// Where the names of one chain end in the text that holds the names of the
/// chains of a set, each chain's codec and then its field, one after another
/// ([`chain_site_text`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainSiteNames {
    /// The chain.
    pub site: ChainSite,
    /// The byte the name of its codec ends before, which the name of its field
    /// starts at.
    pub codec_end: u32,
    /// The byte the name of its field ends before, which the name of the next
    /// chain's codec starts at.
    pub field_end: u32,
}

/// The document name of the codec that declares the chain `site` and the id of
/// the chain's field, read off `text`, which holds the names of each chain of
/// `names` in their order; `None` for a chain that is none of them.
///
/// The one text and the numbers of its ends are what a set's
/// `chain_site_name` holds, so the names of a set are no table of addresses,
/// and an image none of whose functions asks for a name holds none of them
/// (docs/adr/0225, D7, sixteenth amendment).
pub fn chain_site_text(
    site: ChainSite,
    text: &'static str,
    names: &[ChainSiteNames],
) -> Option<(&'static str, &'static str)> {
    let mut start = 0;
    for name in names {
        let (codec_end, field_end) = (name.codec_end as usize, name.field_end as usize);
        if name.site == site {
            return Some((text.get(start..codec_end)?, text.get(codec_end..field_end)?));
        }
        start = field_end;
    }
    None
}

/// A chain hook's refusal of an entry: the entry is well formed and the
/// consumer does not admit it. It is the one thing a hook can answer besides
/// admitting, so a hook cannot say a frame is short or malformed when the
/// frame is neither; why the hook refused is the hook's own to keep. The
/// frame's verdict says it as [`CodecError::ChainEntryRefused`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EntryRefused;

impl From<EntryRefused> for CodecError {
    #[inline]
    fn from(_: EntryRefused) -> Self {
        CodecError::ChainEntryRefused
    }
}

/// The rules a chain that states which entries it admits is judged by, as one
/// read chooses them (docs/adr/0199, D1): what an entry of an identity the
/// chain does not know and marked mandatory does, what one whose carrier
/// holds the chain's reserved value does, whether the bytes a known
/// identity's body leaves unread are refused, and the codec the set reads a
/// known identity's body by where it reads one by a codec of its own
/// (amendment of 2026-12-10). A document names its sets
/// (`<sce:admission-set>`), each a `static` of the codec's module, and a
/// reader names the one its read judges by
/// ([`crate::codec::SceCursor::admitting`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AdmissionSet {
    /// An entry of an identity the chain does not know and marked mandatory
    /// refuses the frame; otherwise it is read past and not shown.
    pub refuse_unknown_mandatory: bool,
    /// An entry of an identity the chain does not know refuses the frame
    /// whether it is marked mandatory or not. No set a document names says so:
    /// a reader that admits nothing it has no name for makes the set that does
    /// ([`AdmissionSet::refusing_unknown`]).
    pub refuse_unknown: bool,
    /// What an entry whose carrier holds the chain's reserved value does,
    /// whatever its mandatory flag says ([`ReservedRule`]).
    pub reserved: ReservedRule,
    /// The bytes a known identity's body leaves unread refuse the frame;
    /// otherwise they are read past.
    pub refuse_unread_body: bool,
    /// The known identities whose body the set reads by a codec of its own,
    /// each of a chain of the set's document, in place of the codec the
    /// document names for it, if it names one (`<sce:body>` of an
    /// `<sce:admission-set>`); empty for a set that reads every body by the
    /// document's codec.
    pub bodies: &'static [SetBody],
}

/// What a set says of an entry whose carrier holds the value its chain
/// reserves (docs/adr/0199, D2): it is read as any other entry is, it refuses
/// the frame, or it does what the chain's document says of it, which
/// [`crate::codec::ChainRules::refusing_reserved`] states and which reads it
/// where the document says nothing.
///
/// Its numbers are the bits an admission holds the rules it refuses by in, so
/// an entry is judged by one test of the two.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ReservedRule {
    /// The entry is judged as if its chain reserved nothing.
    Read = 0,
    /// The entry refuses the frame ([`Refusal::Reserved`]).
    Refuse = 0b01,
    /// The entry refuses the frame where the chain's document says so
    /// (`reserved="refuse"` of the `<sce:tlv-chain>`), and is judged as if
    /// nothing were reserved where it does not: the rule of
    /// [`AdmissionSet::DOCUMENT`], and of no set a document names.
    AsStated = 0b10,
}

impl AdmissionSet {
    /// The set a participant's read judges by where its reader names none: the
    /// rule of the document's admission as ADR 0173 decision 5 states it, an
    /// unknown mandatory entry refused and a body's unread bytes read, and the
    /// reserved value as each chain's document says of it.
    pub const DOCUMENT: Self = Self {
        refuse_unknown_mandatory: true,
        refuse_unknown: false,
        reserved: ReservedRule::AsStated,
        refuse_unread_body: false,
        bodies: &[],
    };

    /// This set, refusing besides every entry of an identity its chain does
    /// not know, marked mandatory or not: the `static` a reader that admits
    /// nothing it has no name for makes of a set of its document's.
    ///
    /// ```
    /// use sce_forge_runtime::codec::AdmissionSet;
    ///
    /// static CLOSED: AdmissionSet = AdmissionSet::DOCUMENT.refusing_unknown();
    /// assert!(CLOSED.refuse_unknown && CLOSED.refuse_unknown_mandatory);
    /// ```
    pub const fn refusing_unknown(self) -> Self {
        Self {
            refuse_unknown: true,
            ..self
        }
    }

    /// What this set reads the body of an entry of the known identity `id` of
    /// the chain at `site` by, if it reads it by a codec of its own: the
    /// number its `static` holds of the codec, which the read of the chain's
    /// bodies takes for one of its codecs ([`SetBody::number_among`],
    /// [`crate::codec::ChainAdmit::known_body`]), so no name of a codec is
    /// compared: the identity and the site are each an integer. Out of line,
    /// and asked only of a set that names a body.
    #[inline(never)]
    pub fn body_of(&self, site: ChainSite, id: u64) -> Option<&'static SetBody> {
        self.bodies
            .iter()
            .find(|body| body.id == id && body.site == site)
    }
}

/// A known identity whose body a set reads by a codec of its own
/// (`<sce:body>` of an `<sce:admission-set>`, docs/adr/0199, amendment of
/// 2026-12-10): the chain, the identity, whole, as the chain's admission knows
/// it, and the codec, a number. The body is the bytes the document's body
/// starts at, and the generated bodies of the chain's entry codec read it by
/// that codec where the set names it ([`AdmissionSet::body_of`],
/// docs/adr/0225, D7, amendment of 2026-12-20), judged as the document's
/// codec's read would be: its refusal is the entry's, and the bytes it leaves
/// unread are refused where the set refuses them. Data alone: no read is a
/// value of it, so a set is numbers.
///
/// The number is the codec's over the codecs of every set of documents, not
/// its place among those of its own: that place is a codec of the generation
/// that printed the set and another codec, or none, of any other. Made by
/// [`SetBody::of`] alone, so no set states a number of no codec, and read by
/// [`SetBody::number_among`], which refuses one that is no codec's of the
/// read's (docs/adr/0225, D7, seventeenth amendment).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetBody {
    /// The chain whose identity it is.
    pub site: ChainSite,
    /// The identity, one the chain knows.
    pub id: u64,
    /// The codec the body is read by: the number the codecs of the bodies of
    /// the chain's entry codec ([`crate::codec::ChainBodies::CODECS`]) are
    /// numbered from ([`crate::codec::codecs_numbered_from`]) and its place
    /// among them ([`crate::codec::codec_number`]), the place after the last
    /// where they hold none of its name, which reads the body as a set that
    /// names none. Evaluated where the set's `static` is.
    codec: u32,
}

impl SetBody {
    /// The body of the known identity `id` of the chain at `site`, read by the
    /// codec whose document is named `codec` among the codecs of `B`, the
    /// bodies the chain is read by: what a generated set is printed with, and
    /// what a set built by hand names a codec by.
    pub const fn of<B: ChainBodies>(site: ChainSite, id: u64, codec: &str) -> Self {
        let place = match codec_number(B::CODECS, codec) {
            NO_PLACE => B::CODECS.len() as u32,
            place => place as u32,
        };
        Self {
            site,
            id,
            codec: codecs_numbered_from(B::CODECS).wrapping_add(place),
        }
    }

    /// The number among the codecs of `B`, the bodies a read reads the chain
    /// by, of the codec this body names, `Ok(None)` where it names none of
    /// them by name ([`SetBody::of`]): what a read of the body reads it by
    /// ([`crate::codec::ChainAdmit::known_body`]). Two integers are compared,
    /// the one the codecs of `B` are numbered from a constant of the read.
    ///
    /// [`Refusal::ForeignSetBody`] where the number is of no place among
    /// them, as one a set of another generation states whose codecs are
    /// others: which codec it means is not known here.
    #[inline]
    pub const fn number_among<B: ChainBodies>(&self) -> Result<Option<u8>, Refusal> {
        let from = const { codecs_numbered_from(B::CODECS) };
        let place = self.codec.wrapping_sub(from);
        let codecs = B::CODECS.len() as u32;
        if place < codecs {
            Ok(Some(place as u8))
        } else if place == codecs {
            Ok(None)
        } else {
            Err(Refusal::ForeignSetBody)
        }
    }
}

impl Default for AdmissionSet {
    fn default() -> Self {
        Self::DOCUMENT
    }
}

/// Why a chain's admission refused an entry (docs/adr/0199, D5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Refusal {
    /// The chain does not know the entry's identity, the entry is marked
    /// mandatory, and the set refuses such an entry, or every unknown one.
    UnknownMandatory,
    /// The chain does not know the entry's identity, the entry is not marked
    /// mandatory, and the set refuses every entry the chain does not know
    /// ([`AdmissionSet::refuse_unknown`]).
    Unknown,
    /// The entry's carrier holds the chain's reserved value, and the set
    /// refuses it, or leaves it to the chain's document and that does
    /// ([`ReservedRule`]).
    Reserved,
    /// A second entry of a known identity whose repeat the chain refuses.
    Repeated,
    /// The codec of the known identity's body refused its bytes, as it says.
    MalformedBody(CodecError),
    /// The known identity's body left bytes unread, and the set refuses them.
    UnreadBody,
    /// The set names a codec for the known identity's body by a number none of
    /// the read's own codecs has, as a set another generation of the documents
    /// printed may: which codec it means is not known here, so none reads the
    /// body (docs/adr/0225, D7, seventeenth amendment).
    ForeignSetBody,
}

/// An entry a chain's admission refused, as the cursor of the read answers it
/// ([`crate::codec::SceCursor::refused`], docs/adr/0199, D5): its identity as
/// the admission reads it, whole, the flag that marks it mandatory among its
/// bits (amendment of 2026-12-10); whether it was marked mandatory; and why it
/// was refused.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RefusedEntry {
    /// The entry's identity, whole, its mandatory flag as the entry holds it.
    pub identity: u64,
    /// Whether the entry was marked mandatory.
    pub mandatory: bool,
    /// Why the admission refused it.
    pub why: Refusal,
}

/// What a refusal says besides the `CodecError` that names it, as a cursor and
/// a reader hold it, in four words of a 32-bit target: the entry a chain's
/// admission refused ([`crate::codec::SceCursor::refused`]), or the rule that
/// refused a tag ([`crate::codec::SceCursor::refused_rule`]). A frame has one
/// refusal, so a cursor holds one of the two and no room for the other. It is
/// held here and not in the `CodecError`, which every read answers and which is
/// one byte because it holds nothing else (docs/adr/0138, amendment of
/// 2026-12-25).
///
/// Every read carries the room for it on its stack, beside its cursor and
/// its reader, whether it refuses an entry or not (docs/adr/0229, D2), so the
/// chain is held by its site, a number, and the identity as two words, which a
/// `u64`'s alignment would pad.
#[derive(Debug, Clone, Copy)]
pub(crate) enum HeldRefusal {
    /// The entry a chain's admission refused, whose frame's refusal is
    /// `CodecError::ChainEntryRefused`.
    Entry {
        site: ChainSite,
        identity_high: u32,
        identity_low: u32,
        mandatory: bool,
        why: Refusal,
        /// The rule that refused a tag of the entry's body, where that is why
        /// its codec refused it (`Refusal::MalformedBody`).
        rule: Option<u8>,
    },
    /// The ordinal of the rule that refused the frame's tag, whose refusal is
    /// `CodecError::TagRefused` (docs/adr/0100, §2.2).
    Rule(u8),
}

// What the paragraph above says of a 32-bit target, where the stack is what a
// decode is measured by (`scripts/codec_frame_probe.sh`).
#[cfg(target_pointer_width = "32")]
const _: () = assert!(core::mem::size_of::<Option<HeldRefusal>>() == 16);

impl HeldRefusal {
    /// The entry `refused` of the chain `site`, with the rule `rule` that
    /// refused a tag of its body, where one did.
    pub(crate) const fn of(site: ChainSite, refused: RefusedEntry, rule: Option<u8>) -> Self {
        Self::Entry {
            site,
            identity_high: (refused.identity >> 32) as u32,
            identity_low: refused.identity as u32,
            mandatory: refused.mandatory,
            why: refused.why,
            rule,
        }
    }

    /// The chain and the entry of it that was refused, where that is what
    /// refused the frame.
    pub(crate) const fn entry(&self) -> Option<(ChainSite, RefusedEntry)> {
        match *self {
            Self::Entry {
                site,
                identity_high,
                identity_low,
                mandatory,
                why,
                rule: _,
            } => Some((
                site,
                RefusedEntry {
                    identity: ((identity_high as u64) << 32) | identity_low as u64,
                    mandatory,
                    why,
                },
            )),
            Self::Rule(_) => None,
        }
    }

    /// The rule that refused a tag, of the frame or of the refused entry's
    /// body.
    pub(crate) const fn rule(&self) -> Option<u8> {
        match *self {
            Self::Entry { rule, .. } => rule,
            Self::Rule(rule) => Some(rule),
        }
    }
}

/// What a generated read shows each entry of a chain whose entries are `E` to
/// (docs/adr/0171): `entry` is the entry as the read decoded it and `bytes`
/// the bytes it occupies in the frame, both of the frame's lifetime `'f`, so
/// a hook may keep either. It is shown right after the entry is read and
/// before the next one is. An `Err` refuses the frame there, its verdict
/// [`CodecError::ChainEntryRefused`]; an entry admitted is kept or skipped as
/// the reading form keeps it.
///
/// A hook is a hook of each entry type it is shown: a read that reaches the
/// chains of several entry types asks for one impl of each. `()` admits every
/// entry of every type, and a read with `()` is the read without a hook.
///
/// A chain whose document states which entries it admits (docs/adr/0173
/// decision 5) is judged by the scan before its hook is shown an entry: an
/// entry of an identity it does not know and marked mandatory, or a second
/// entry of an identity whose repeat it refuses, is the frame's refusal, and
/// one it does not know and not marked mandatory is read past and not shown.
/// That is the rule of a participant of the traffic, which a read is unless its
/// reader says it observes it ([`crate::codec::SceCursor::observing`]): the
/// hook of an observer's read is shown every entry, as of a chain that states
/// nothing. A reader names the set of rules its read judges by
/// ([`crate::codec::SceCursor::admitting`], docs/adr/0229, D2), and the hook
/// says nothing of it.
///
/// Every generated read of a chain whose rule is data walks it through the
/// hook it reads with ([`Self::walk`], docs/adr/0225, D7), so the hook is the
/// one place a reader names the walker of its chains: the runtime's, which
/// every hook that names none walks by, or one of its own.
pub trait ChainHook<'f, E: ?Sized> {
    /// Admit or refuse one entry of the chain `site`.
    fn entry(&mut self, site: ChainSite, entry: &E, bytes: &'f [u8]) -> Result<(), EntryRefused>;

    /// Scan the chain whose site's rule is `rule` from `reader`, each entry
    /// read by the walk `W` with the inputs `keep` holds, judged by what the
    /// rule admits, shown to this hook, and kept and noted in `keep`, and
    /// answer how many entries a walk of the chain yields (docs/adr/0225, D7).
    /// It walks by the runtime's one walker, the instance every site of the
    /// rule's admission shares ([`walk_chain_with`]), each entry judged by
    /// the set the reader carries: a read that names its admission as a type
    /// ([`crate::codec::SceCursor::read_frame_by`]) is walked by that
    /// admission's walk instead, the straight read for the document's own
    /// set ([`crate::codec::ByDocument`], docs/adr/0225, D7, ninth
    /// amendment). A hook that names a walker of its own answers what that one
    /// answers of each frame, shows each entry as it does and keeps and notes
    /// each in `keep` alike; it is handed the rule of a site that reads
    /// its last entry in place as of any other (`A` is then
    /// [`crate::codec::SoleLast`]).
    ///
    /// What the rule admits names how the bodies of the chain's known
    /// identities are read (`Admits::Bodies`, [`ChainSiteRule::read_body`]):
    /// each is read once, after the entry's judgement and before the entry is
    /// shown, and its view shown to this hook ([`BodyHook`]); a walker of the
    /// hook's own takes that step alike. They name besides what `keep` keeps
    /// the bodies the chain's view keeps as their views in ([`KeepsOf`]), one
    /// type for every chain of the set, which the runtime's walkers fill.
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
        walk_chain_with::<W, Self, A::Walked, K>(reader, self, rule.walked(), keep)
    }
}

impl<'f, E: ?Sized> ChainHook<'f, E> for () {
    #[inline(always)]
    fn entry(
        &mut self,
        _site: ChainSite,
        _entry: &E,
        _bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        Ok(())
    }
}

/// What a generated read shows the body of each entry of a known identity
/// whose body a codec reads to (docs/adr/0199, D4; docs/adr/0225, D7,
/// amendment of 2026-12-20): `body` is the body as that codec's view, `B`,
/// read whole, and `bytes` the bytes it occupies, of the frame's lifetime
/// `'f`, beside the chain's site and the entry's identity, whole. It is shown
/// once for each such entry, after the chain's admission judged the entry and
/// the body read whole, and before the entry is shown ([`ChainHook::entry`]),
/// in the one read of the frame: the read that judges the body is the read
/// whose view the hook is shown, so no hook reads a body again. An `Err`
/// refuses the frame there, as a refusal of [`ChainHook::entry`] does.
///
/// A read judged by a set reads the bodies ([`crate::codec::AdmissionSet`]);
/// an observer's read judges none, and shows no body
/// ([`crate::codec::SceCursor::observing`]). A hook is a hook of each body
/// view a read it reads with shows: the generated `{Codec}Hook` of a codec
/// one of whose chains reads a body asks for an impl of each view the bodies
/// of the chain's entry codec are read as, which in a set are the views its
/// chains over that entry read a body as, the codecs their documents and
/// their sets name (docs/adr/0225, D7, amendment of 2026-12-20), and in the
/// fifth amendment every view the chains of its set read a body as.
///
/// [`Self::SHOWS`] says whether the hook looks at a body of the view at all:
/// a read none of whose hook's body hooks shows anything reads each body by
/// its codec's walk alone and drops the view, so an empty hook costs the
/// body's validation and nothing else, no read generic over the hook
/// (docs/adr/0225, D7, fifth amendment). It is stated, not provided, so no
/// hook that states `body` is shown nothing for want of it. The provided
/// `body` shows nothing and refuses nothing, so a hook that does not look at
/// a body states `const SHOWS: bool = false;` and no method; `()` is a hook of
/// every body that shows none.
pub trait BodyHook<'f, B: ?Sized> {
    /// Whether [`Self::body`] looks at a body: `false` where it is the
    /// provided one, so no read shows a view to it.
    const SHOWS: bool;

    /// Look at the body `body` of an entry of the identity `id` of the
    /// chain `site`, which occupies `bytes`. Called only where
    /// [`Self::SHOWS`] holds.
    #[inline(always)]
    fn body(
        &mut self,
        site: ChainSite,
        id: u64,
        body: &B,
        bytes: &'f [u8],
    ) -> Result<(), EntryRefused> {
        let _ = (site, id, body, bytes);
        Ok(())
    }
}

impl<'f, B: ?Sized> BodyHook<'f, B> for () {
    const SHOWS: bool = false;
}

/// Show `hook` the entry `entry` of the chain `site`, which `reader` read
/// since `at`, a [`SceReader::mark`] taken before the entry, with the bytes it
/// occupies, and record what it refuses. A frame that has failed shows
/// nothing: its entry is not one the frame holds.
#[inline(always)]
pub fn show_entry<'f, E: ?Sized, H: ChainHook<'f, E>>(
    reader: &mut SceReader<'f>,
    hook: &mut H,
    site: ChainSite,
    entry: &E,
    at: usize,
) {
    if reader.failed() {
        return;
    }
    let bytes = reader.since(at);
    if let Err(refused) = hook.entry(site, entry, bytes) {
        reader.fail(refused.into());
    }
}

/// How a record of one kind is read: the view of that kind, read from where the
/// record starts, every chain entry admitted.
pub trait RecordRead {
    /// The view a record of this kind is read as.
    type View<'f>;
    /// Read one record of this kind.
    fn read<'f>(reader: &mut SceReader<'f>) -> Self::View<'f>;
}

/// How a record of one kind is read with its chains shown to a hook of the
/// type `H`: implemented for every hook that is a hook of each entry type the
/// kind's read reaches (docs/adr/0171).
pub trait RecordReadWith<'f, H>: RecordRead {
    /// Read one record of this kind, each chain entry shown to `hook`.
    fn read_with(reader: &mut SceReader<'f>, hook: &mut H) -> Self::View<'f>;
}

/// Read past one record of the kind `W`, as that kind's view, which is
/// dropped: the skip of a record handed out as `W` and not read. No reader
/// asked for the record, so its chains are judged by the rules every document
/// states ([`AdmissionSet::DOCUMENT`]), whatever set the records are read by.
/// Out of line, so the stack of the head that runs it holds no view.
#[cold]
#[inline(never)]
fn skip_record<W: RecordRead>(reader: &mut SceReader<'_>) {
    reader.judged_by(&AdmissionSet::DOCUMENT, |reader| {
        let _ = W::read(reader);
    });
}

/// How the head reads past a record handed out and not read: the skip of the
/// kind it was handed out as ([`skip_record`]).
type SkipRecord<'f> = fn(&mut SceReader<'f>);

/// The frames of one codec laid one after the other in `&'f [u8]`, read one
/// record at a time through one reader (docs/adr/0130).
#[derive(Debug, Clone)]
pub struct Records<'f> {
    reader: SceReader<'f>,
    whole: usize,
    /// The skip of the record handed out and not read, recorded when it was
    /// handed out; `None` when every record handed out was read.
    unread: Option<SkipRecord<'f>>,
}

impl<'f> Records<'f> {
    /// The records of `bytes`, none read.
    pub const fn new(bytes: &'f [u8]) -> Self {
        Self {
            reader: SceReader::new(bytes),
            whole: 0,
            unread: None,
        }
    }

    /// These records, the entries of every chain of each one read judged by
    /// `set` where the chain states which entries it admits (docs/adr/0199, D1;
    /// docs/adr/0229, D2).
    #[must_use]
    pub const fn admitting(self, set: &'static AdmissionSet) -> Self {
        Self {
            reader: self.reader.admitting(set),
            ..self
        }
    }

    /// These records, each one read judging nothing: an observer of the
    /// traffic reads every entry as its peer sent it (docs/adr/0229, D2).
    #[must_use]
    pub const fn observing(self) -> Self {
        Self {
            reader: self.reader.observing(),
            ..self
        }
    }

    /// The entry an admission refused, with the chain it is of, where that is
    /// the sequence's refusal (docs/adr/0199, D5).
    pub const fn refused(&self) -> Option<(ChainSite, RefusedEntry)> {
        self.reader.refused()
    }

    /// The rule that refused a tag, where that is the sequence's refusal
    /// (docs/adr/0100, §2.2), or the refusal of the body of the entry
    /// [`Self::refused`] answers.
    pub const fn refused_rule(&self) -> Option<u8> {
        self.reader.refused_rule()
    }

    /// The bytes of the records read whole: where a refused record, or the
    /// first byte no record of the codec starts with, begins.
    pub const fn consumed(&self) -> usize {
        self.whole
    }

    /// The sequence's verdict: the first refusal of any record read, or `Ok`.
    pub fn verdict(&self) -> Result<(), CodecError> {
        self.reader.verdict()
    }

    /// The first byte of the next record, the record handed out before and not
    /// read skipped first, as the kind it was handed out as; `None` at the end
    /// of the bytes and once a record was refused, the skipped one among them.
    #[inline]
    pub fn head(&mut self) -> Option<u8> {
        if let Some(skip) = self.unread {
            skip(&mut self.reader);
            self.close();
        }
        if self.reader.failed() || self.reader.remaining() == 0 {
            return None;
        }
        self.reader.rest().first().copied()
    }

    /// Refuse the sequence at the head with `refused`, its verdict: a record
    /// whose tag names an arm this build leaves out. The bytes read whole stay
    /// where they were, and the next head is `None`.
    pub fn fail(&mut self, refused: CodecError) {
        self.reader.fail(refused);
    }

    /// Refuse the sequence at the head for its tag, which the rule of the
    /// ordinal `rule` covers ([`Self::refused_rule`]), as [`Self::fail`]
    /// refuses it for another cause.
    pub fn refuse_tag(&mut self, rule: u8) {
        self.reader.refuse_tag(rule);
    }

    /// Read past the record at the head, of an arm the build crosses
    /// (docs/adr/0072, amendment of 2026-12-15), by the routine at `at` of
    /// `program`: its tag `tag` and its bytes, at most `MAX` of them. `None`
    /// where the record is refused, the sequence's verdict.
    pub fn cross<T: Copy + Default, const MAX: usize>(
        &mut self,
        program: &[u64],
        at: usize,
        tag: T,
    ) -> Option<crate::cross::Crossed<T, crate::bounded::Bytes<'f, MAX>>> {
        let crossed = crate::cross::read::<T, MAX>(&mut self.reader, program, at, tag);
        self.crossed(crossed)
    }

    /// [`Self::cross`], the record read past by `body`, the printed routine of
    /// the arm's body (`crate::cross::hold`).
    pub fn hold_crossed<T: Copy + Default, const MAX: usize>(
        &mut self,
        tag: T,
        body: fn(&mut SceReader<'f>),
    ) -> Option<crate::cross::Crossed<T, crate::bounded::Bytes<'f, MAX>>> {
        let crossed = crate::cross::hold::<T, MAX>(&mut self.reader, tag, body);
        self.crossed(crossed)
    }

    /// The record the head was read past as, where the sequence did not refuse
    /// it.
    fn crossed<C>(&mut self, crossed: C) -> Option<C> {
        self.close();
        (!self.reader.failed()).then_some(crossed)
    }

    /// Hand out the record at the head, of the kind `W` its tag says. Until it
    /// is read, the next head skips it as a `W`.
    #[inline]
    pub fn record<W: RecordRead>(&mut self) -> Record<'_, 'f, W> {
        self.unread = Some(skip_record::<W>);
        Record {
            records: self,
            kind: PhantomData,
        }
    }

    /// The record handed out has been read: the bytes read whole move past it
    /// where it was not refused.
    fn close(&mut self) {
        self.unread = None;
        if !self.reader.failed() {
            self.whole = self.reader.position();
        }
    }
}

/// One record of a [`Records`], not yet read: a borrow of the reader and
/// nothing else, so handing it out costs one pointer whatever its kind.
pub struct Record<'r, 'f, W> {
    records: &'r mut Records<'f>,
    kind: PhantomData<fn() -> W>,
}

impl<'r, 'f, W: RecordRead> Record<'r, 'f, W> {
    /// The record's first byte, the one its kind was told by.
    pub fn header(&self) -> u8 {
        self.records.reader.rest().first().copied().unwrap_or(0)
    }

    /// Read the record's view, admitting every chain entry. A record the read
    /// refuses gives the view the read made of it, and its refusal is the
    /// sequence's verdict.
    #[inline]
    pub fn read(self) -> W::View<'f> {
        self.read_by(W::read).0
    }

    /// Read the record's view, each chain entry shown to `hook`.
    #[inline]
    pub fn read_with<H>(self, hook: &mut H) -> W::View<'f>
    where
        W: RecordReadWith<'f, H>,
    {
        self.read_by(|reader| W::read_with(reader, hook)).0
    }

    /// Read the record's view, admitting every chain entry, beside the bytes
    /// the record occupies (docs/adr/0130, amendment of 2026-12-17): where it
    /// is refused, its refusal and neither view nor bytes.
    #[inline]
    pub fn read_spanned(self) -> Result<(W::View<'f>, &'f [u8]), CodecError> {
        self.read_spanned_by(W::read)
    }

    /// Read the record's view, each chain entry shown to `hook`, beside the
    /// bytes the record occupies (docs/adr/0130, amendment of 2026-12-17):
    /// where it is refused, its refusal and neither view nor bytes.
    #[inline]
    pub fn read_spanned_with<H>(self, hook: &mut H) -> Result<(W::View<'f>, &'f [u8]), CodecError>
    where
        W: RecordReadWith<'f, H>,
    {
        self.read_spanned_by(|reader| W::read_with(reader, hook))
    }

    /// The one read of a record, which every read of it is: `read` reads the
    /// view from where the record starts, and the sequence moves past the
    /// record where it was not refused. Answers the view, the sequence, and
    /// where the record started, a mark of the sequence's reader.
    #[inline(always)]
    fn read_by(
        self,
        read: impl FnOnce(&mut SceReader<'f>) -> W::View<'f>,
    ) -> (W::View<'f>, &'r Records<'f>, usize) {
        let records = self.records;
        let at = records.reader.mark();
        let view = read(&mut records.reader);
        records.close();
        (view, &*records, at)
    }

    /// [`Self::read_by`], answered as a spanned read answers: the view and
    /// the bytes from where the record started to where its read ended, or
    /// the refusal the read recorded and nothing of the record. A value past a
    /// capacity is no refusal of the record, which is read whole (docs/adr/0077
    /// §7): it stays the sequence's verdict, as it is for every read.
    #[inline(always)]
    fn read_spanned_by(
        self,
        read: impl FnOnce(&mut SceReader<'f>) -> W::View<'f>,
    ) -> Result<(W::View<'f>, &'f [u8]), CodecError> {
        let (view, records, at) = self.read_by(read);
        let reader = &records.reader;
        match reader.verdict() {
            Err(refused) if reader.failed() => Err(refused),
            _ => Ok((view, reader.since(at))),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chain::{ChainAdmit, Repeat};
    use crate::table::Span;

    /// The chain a [`Counted`] record's body is shown to a hook as.
    const SITE: ChainSite = ChainSite::new(1);

    /// docs/adr/0225, D7, sixteenth amendment: a site is its number and
    /// nothing else. It is as wide as the number, two sites are one where
    /// their numbers are, a constant site is a pattern a hook matches, and
    /// what it prints is the number.
    ///
    /// Turns red where `ChainSite` holds a name or an address beside its
    /// number, or is no type a constant of is a pattern.
    #[test]
    fn a_site_is_its_number() {
        const OTHER: ChainSite = ChainSite::new(2);
        let told = |site: ChainSite| match site {
            SITE => "the first",
            OTHER => "the second",
            _ => "neither",
        };
        assert_eq!(
            [told(SITE), told(OTHER), told(ChainSite::new(3))],
            ["the first", "the second", "neither"]
        );
        assert_eq!(core::mem::size_of::<ChainSite>(), 4);
        assert_eq!((SITE.number(), ChainSite::new(1)), (1, SITE));
        let mut printed = heapless::String::<32>::new();
        core::fmt::write(&mut printed, format_args!("{:?}", ChainSite::new(70_000)))
            .expect("the number fits");
        assert_eq!(printed, "ChainSite(70000)");
    }

    /// docs/adr/0225, D7, sixteenth amendment: the names of a chain are read
    /// off the one text of its set's by where they end, of the first chain,
    /// of one between two and of the last, whatever the order of the numbers;
    /// a chain the set does not hold has none, and so has one whose ends lie
    /// past the text, which no generator prints.
    ///
    /// Turns red where `chain_site_text` starts a chain's names anywhere but
    /// after those of the chain before it, or answers a chain it was not asked
    /// for.
    #[test]
    fn a_chains_names_are_read_off_the_one_text_by_where_they_end() {
        const TEXT: &str = "pushextsqueryitemsreplyexts";
        const NAMES: &[ChainSiteNames] = &[
            ChainSiteNames {
                site: ChainSite::new(9),
                codec_end: 4,
                field_end: 8,
            },
            ChainSiteNames {
                site: ChainSite::new(4),
                codec_end: 13,
                field_end: 18,
            },
            ChainSiteNames {
                site: ChainSite::new(7),
                codec_end: 23,
                field_end: 27,
            },
            ChainSiteNames {
                site: ChainSite::new(8),
                codec_end: 27,
                field_end: 28,
            },
        ];
        let named = |number| chain_site_text(ChainSite::new(number), TEXT, NAMES);
        assert_eq!(named(9), Some(("push", "exts")));
        assert_eq!(named(4), Some(("query", "items")));
        assert_eq!(named(7), Some(("reply", "exts")));
        assert_eq!(named(8), None);
        assert_eq!(named(1), None);
        assert_eq!(chain_site_text(SITE, "", &[]), None);
    }

    /// A record of a tag byte and a count of bytes after it, its body shown to
    /// a hook as an entry.
    struct Counted;

    impl RecordRead for Counted {
        type View<'f> = &'f [u8];

        fn read<'f>(r: &mut SceReader<'f>) -> &'f [u8] {
            <Self as RecordReadWith<'f, ()>>::read_with(r, &mut ())
        }
    }

    impl<'f, H: ChainHook<'f, [u8]>> RecordReadWith<'f, H> for Counted {
        fn read_with(r: &mut SceReader<'f>, hook: &mut H) -> &'f [u8] {
            let at = r.mark();
            let head = r.take_array::<2>();
            let body = r.take_slice(usize::from(head[1]));
            show_entry(r, hook, SITE, body, at);
            body
        }
    }

    /// A record of a tag byte and one byte after it, whatever that byte says.
    struct Pair;

    impl RecordRead for Pair {
        type View<'f> = &'f [u8; 2];

        fn read<'f>(r: &mut SceReader<'f>) -> &'f [u8; 2] {
            r.take_array::<2>()
        }
    }

    /// What the entry of a [`Tagged`] record is admitted by: the identity 1,
    /// its bit 4 the mark of an entry marked mandatory.
    static KNOWS_ONE: ChainAdmit =
        ChainAdmit::new(&[(1, Repeat::Last)], Span::range(0, 5), Span::range(4, 1));

    /// A record of a tag byte and one entry of a byte, judged by what
    /// [`KNOWS_ONE`] admits and the set the records are read by.
    struct Tagged;

    impl RecordRead for Tagged {
        type View<'f> = u8;

        fn read(r: &mut SceReader<'_>) -> u8 {
            r.take_array::<1>();
            let entry = r.take_array::<1>()[0];
            KNOWS_ONE.admit(r, SITE, u64::from(entry), &mut 0);
            entry
        }
    }

    /// The set that reads past an unknown mandatory entry.
    static READ_PAST: AdmissionSet = AdmissionSet {
        refuse_unknown_mandatory: false,
        ..AdmissionSet::DOCUMENT
    };

    /// The unknown mandatory entry of a [`Tagged`] record.
    const MARKED: u8 = 0x12;

    /// Every record of a sequence is judged by the one set the records carry,
    /// and the entry it refused is the sequence's (docs/adr/0229, D2).
    ///
    /// Turns red where `Records::admitting` or `Records::observing` leaves the
    /// reader the set it was begun with, or `Records::refused` answers nothing.
    #[test]
    fn records_are_judged_by_the_set_they_carry() {
        let bytes = [1u8, 0x01, 2, MARKED];
        let mut records = Records::new(&bytes);
        while records.head().is_some() {
            records.record::<Tagged>().read();
        }
        assert_eq!(records.verdict(), Err(CodecError::ChainEntryRefused));
        assert_eq!(
            records.refused(),
            Some((
                SITE,
                RefusedEntry {
                    identity: u64::from(MARKED),
                    mandatory: true,
                    why: Refusal::UnknownMandatory,
                }
            ))
        );
        for mut records in [
            Records::new(&bytes).admitting(&READ_PAST),
            Records::new(&bytes).observing(),
        ] {
            while records.head().is_some() {
                records.record::<Tagged>().read();
            }
            assert_eq!((records.verdict(), records.consumed()), (Ok(()), 4));
            assert_eq!(records.refused(), None);
        }
    }

    /// A record handed out and not read is skipped by the rules every document
    /// states, whatever set the records carry, and the records after it are
    /// read by theirs.
    ///
    /// Turns red where `skip_record` skips by the set the records carry, or
    /// `SceReader::judged_by` leaves its set in the reader.
    #[test]
    fn a_record_skipped_unread_is_judged_by_the_documents_rules() {
        let mut records = Records::new(&[1u8, MARKED, 2, 0x01]).observing();
        assert_eq!(records.head(), Some(1));
        let _unread = records.record::<Tagged>();
        assert_eq!(records.head(), None);
        assert_eq!(records.verdict(), Err(CodecError::ChainEntryRefused));
        assert_eq!(records.consumed(), 0);

        let mut records = Records::new(&[1u8, 0x01, 2, MARKED]).observing();
        assert_eq!(records.head(), Some(1));
        let _unread = records.record::<Tagged>();
        assert_eq!(records.head(), Some(2));
        assert_eq!(records.record::<Tagged>().read(), MARKED);
        assert_eq!((records.verdict(), records.consumed()), (Ok(()), 4));
    }

    /// The records of `bytes` whose tag is below 0x10, each read.
    fn read_all(bytes: &[u8]) -> (usize, Result<(), CodecError>, usize) {
        let mut records = Records::new(bytes);
        let mut read = 0;
        while let Some(tag) = records.head() {
            if tag >= 0x10 {
                break;
            }
            records.record::<Counted>().read();
            read += 1;
        }
        (read, records.verdict(), records.consumed())
    }

    #[test]
    fn records_are_read_one_after_the_other_to_the_end() {
        assert_eq!(read_all(&[1, 1, 9, 2, 0]), (2, Ok(()), 5));
        assert_eq!(read_all(&[]), (0, Ok(()), 0));
    }

    #[test]
    fn a_tag_no_record_starts_with_ends_the_sequence_before_it() {
        assert_eq!(read_all(&[1, 0, 0x20, 7]), (1, Ok(()), 2));
    }

    #[test]
    fn the_first_refusal_ends_the_sequence_where_the_last_whole_record_ended() {
        let (read, verdict, consumed) = read_all(&[1, 0, 2, 5, 1]);
        assert_eq!(
            (read, verdict, consumed),
            (2, Err(CodecError::NeedMoreBytes), 2)
        );
    }

    #[test]
    fn a_record_handed_out_and_not_read_is_skipped() {
        let bytes = [1u8, 1, 9, 2, 1, 8];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        let first = records.record::<Counted>();
        assert_eq!(first.header(), 1);
        assert_eq!(records.head(), Some(2));
        assert_eq!(records.consumed(), 3);
        assert_eq!(records.record::<Counted>().read(), &[8]);
        assert_eq!(records.head(), None);
        assert_eq!(records.consumed(), 6);
    }

    #[test]
    fn a_record_not_read_is_skipped_as_the_kind_it_was_handed_out_as() {
        // As a `Pair` the first record is two bytes; as a `Counted` it would
        // be five, and the head after it would be the end of the bytes.
        let bytes = [1u8, 3, 7, 0, 0];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        let _unread = records.record::<Pair>();
        assert_eq!(records.head(), Some(7));
        assert_eq!(records.consumed(), 2);
        // The same bytes handed out as a `Counted` are skipped as one.
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        let _unread = records.record::<Counted>();
        assert_eq!(records.head(), None);
        assert_eq!((records.verdict(), records.consumed()), (Ok(()), 5));
    }

    #[test]
    fn a_malformed_record_skipped_unread_refuses_the_sequence() {
        // The second record says five bytes follow and two do.
        let bytes = [1u8, 0, 2, 5, 9, 9];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        records.record::<Counted>().read();
        assert_eq!(records.head(), Some(2));
        let _unread = records.record::<Counted>();
        assert_eq!(records.head(), None);
        assert_eq!(records.verdict(), Err(CodecError::NeedMoreBytes));
        assert_eq!(records.consumed(), 2);
        assert_eq!(records.head(), None);
    }

    #[test]
    fn a_hooks_refusal_is_its_own_kind_of_verdict() {
        assert_eq!(
            CodecError::from(EntryRefused),
            CodecError::ChainEntryRefused
        );
        let mut r = SceReader::new(&[1u8, 0]);
        let at = r.mark();
        r.take_array::<2>();
        let mut hook = Below { limit: 0, seen: 0 };
        let entry: &[u8] = &[0];
        show_entry(&mut r, &mut hook, SITE, entry, at);
        assert_eq!(hook.seen, 1);
        assert_eq!(r.verdict(), Err(CodecError::ChainEntryRefused));
    }

    #[test]
    fn a_record_is_one_pointer() {
        assert_eq!(
            core::mem::size_of::<Record<'_, '_, Counted>>(),
            core::mem::size_of::<usize>()
        );
    }

    #[test]
    fn a_sequence_refused_at_its_head_keeps_what_it_read_whole() {
        let bytes = [1u8, 0, 2, 0];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        records.record::<Counted>().read();
        assert_eq!(records.head(), Some(2));
        records.fail(CodecError::VariantArmNotBuilt);
        assert_eq!(records.head(), None);
        assert_eq!(records.verdict(), Err(CodecError::VariantArmNotBuilt));
        assert_eq!(records.consumed(), 2);
    }

    /// Admits an entry whose first byte is below `limit`, and counts what it
    /// saw. The entry it is shown is the record's body, which ends the bytes
    /// the entry occupies.
    struct Below {
        limit: u8,
        seen: usize,
    }

    impl<'f> ChainHook<'f, [u8]> for Below {
        fn entry(
            &mut self,
            site: ChainSite,
            entry: &[u8],
            bytes: &'f [u8],
        ) -> Result<(), EntryRefused> {
            assert_eq!(site, SITE);
            assert!(bytes.ends_with(entry));
            self.seen += 1;
            match bytes.first() {
                Some(&b) if b < self.limit => Ok(()),
                _ => Err(EntryRefused),
            }
        }
    }

    #[test]
    fn a_hook_sees_each_entry_whole_and_its_refusal_is_the_verdict() {
        let bytes = [1u8, 1, 9, 3, 0];
        let mut records = Records::new(&bytes);
        let mut hook = Below { limit: 2, seen: 0 };
        while records.head().is_some() {
            records.record::<Counted>().read_with(&mut hook);
        }
        assert_eq!(hook.seen, 2);
        assert_eq!(records.verdict(), Err(CodecError::ChainEntryRefused));
        assert_eq!(records.consumed(), 3);
    }

    #[test]
    fn a_failed_frame_shows_the_hook_nothing() {
        let mut r = SceReader::new(&[1u8]);
        let at = r.mark();
        r.take_array::<2>();
        let mut hook = Below { limit: 0, seen: 0 };
        let entry: &[u8] = &[];
        show_entry(&mut r, &mut hook, SITE, entry, at);
        assert_eq!(hook.seen, 0);
        assert_eq!(r.verdict(), Err(CodecError::NeedMoreBytes));
    }

    /// A record of no bytes: its kind reads nothing.
    struct Empty;

    impl RecordRead for Empty {
        type View<'f> = ();

        fn read<'f>(_reader: &mut SceReader<'f>) -> Self::View<'f> {}
    }

    /// A record of a tag byte and one byte after it, whose value is past what
    /// a profile holds: read whole, the capacity noted.
    struct Capped;

    impl RecordRead for Capped {
        type View<'f> = &'f [u8; 2];

        fn read<'f>(r: &mut SceReader<'f>) -> &'f [u8; 2] {
            let pair = r.take_array::<2>();
            r.note_capacity();
            pair
        }
    }

    #[test]
    fn a_spanned_read_hands_back_the_bytes_of_its_record_and_no_other() {
        // Three records: two bodies of one and two bytes, and an empty one.
        let bytes = [1u8, 1, 9, 2, 2, 7, 8, 3, 0];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        assert_eq!(
            records.record::<Counted>().read_spanned(),
            Ok((&[9u8][..], &[1u8, 1, 9][..]))
        );
        assert_eq!(records.consumed(), 3);
        assert_eq!(records.head(), Some(2));
        assert_eq!(
            records.record::<Counted>().read_spanned(),
            Ok((&[7u8, 8][..], &[2u8, 2, 7, 8][..]))
        );
        assert_eq!(records.consumed(), 7);
        assert_eq!(records.head(), Some(3));
        let (body, span) = records
            .record::<Counted>()
            .read_spanned()
            .expect("the last record is whole");
        assert!(body.is_empty());
        assert_eq!(span, &[3u8, 0]);
        // The span is the record's own bytes where the sequence holds them,
        // and it ends where the sequence's bytes read whole end.
        assert_eq!(span.as_ptr(), bytes[7..].as_ptr());
        assert_eq!(records.head(), None);
        assert_eq!((records.verdict(), records.consumed()), (Ok(()), 9));
    }

    #[test]
    fn a_spanned_read_after_a_skip_starts_where_its_own_record_does() {
        let bytes = [1u8, 1, 9, 2, 0];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        let _unread = records.record::<Counted>();
        assert_eq!(records.head(), Some(2));
        assert_eq!(
            records.record::<Counted>().read_spanned(),
            Ok((&[][..], &[2u8, 0][..]))
        );
        assert_eq!(records.consumed(), 5);
    }

    #[test]
    fn an_empty_records_span_is_empty_and_lies_where_the_record_does() {
        let bytes = [1u8, 0, 4, 1];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        records.record::<Counted>().read();
        assert_eq!(records.head(), Some(4));
        let ((), span) = records
            .record::<Empty>()
            .read_spanned()
            .expect("a record of no bytes is whole");
        assert!(span.is_empty());
        assert_eq!(span.as_ptr(), bytes[2..].as_ptr());
        // Nothing was read, so the sequence stands where the record starts.
        assert_eq!(records.consumed(), 2);
        assert_eq!(records.head(), Some(4));
    }

    #[test]
    fn a_refused_spanned_read_hands_back_its_refusal_and_no_view_or_span() {
        // The second record says five bytes follow and two do.
        let bytes = [1u8, 0, 2, 5, 9, 9];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        assert_eq!(
            records.record::<Counted>().read_spanned(),
            Ok((&[][..], &[1u8, 0][..]))
        );
        assert_eq!(records.head(), Some(2));
        assert_eq!(
            records.record::<Counted>().read_spanned(),
            Err(CodecError::NeedMoreBytes)
        );
        assert_eq!(records.verdict(), Err(CodecError::NeedMoreBytes));
        assert_eq!(records.consumed(), 2);
        assert_eq!(records.head(), None);
    }

    #[test]
    fn a_spanned_read_with_a_hook_answers_the_hooks_refusal_as_the_records() {
        // The second record's entry starts with 3, which the hook refuses.
        let bytes = [1u8, 1, 9, 3, 0];
        let mut records = Records::new(&bytes);
        let mut hook = Below { limit: 2, seen: 0 };
        assert_eq!(records.head(), Some(1));
        assert_eq!(
            records.record::<Counted>().read_spanned_with(&mut hook),
            Ok((&[9u8][..], &[1u8, 1, 9][..]))
        );
        assert_eq!(records.head(), Some(3));
        assert_eq!(
            records.record::<Counted>().read_spanned_with(&mut hook),
            Err(CodecError::ChainEntryRefused)
        );
        assert_eq!(hook.seen, 2);
        assert_eq!(records.verdict(), Err(CodecError::ChainEntryRefused));
        assert_eq!(records.consumed(), 3);
    }

    #[test]
    fn a_record_past_a_capacity_is_read_whole_and_spanned() {
        let bytes = [1u8, 6, 1, 0];
        let mut records = Records::new(&bytes);
        assert_eq!(records.head(), Some(1));
        assert_eq!(
            records.record::<Capped>().read_spanned(),
            Ok((&[1u8, 6], &[1u8, 6][..]))
        );
        // The capacity is the sequence's verdict and no refusal: the sequence
        // goes on past the record.
        assert_eq!(records.verdict(), Err(CodecError::CapacityExceeded));
        assert_eq!(records.consumed(), 2);
        assert_eq!(records.head(), Some(1));
        assert_eq!(
            records.record::<Counted>().read_spanned(),
            Ok((&[][..], &[1u8, 0][..]))
        );
    }
}

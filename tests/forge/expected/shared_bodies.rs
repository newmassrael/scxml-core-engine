// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Do not edit — regenerate from the source SCXML files.
//
// The bodies the codecs of the set read or write alike, each printed once
// (docs/adr/0225, D6). A crate that compiles the set's codecs compiles this
// module beside them, under no feature of a codec's: each codec names its
// items as `super::shared_bodies::<item>`. The codecs an item reads or writes
// are compiled wherever this module is.
use sce_forge_runtime::codec::{CodecError, SceReader};
use sce_forge_runtime::codec::{Bounded, ListView};
use super::codec_zenoh_wireexpr::CodecZenohWireexprView;
use super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprView;

/// The scans, the admissions and the places the rules of the chains of the set name
/// by place (docs/adr/0225, D7, fifth amendment): each value once, named by the
/// digest of its expression, so the rule of a chain's site holds the site and
/// three numbers, and a read hands its walk the rule as a value.
pub struct SetChains;

impl ::sce_forge_runtime::codec::ChainTables for SetChains {
    const SCANS: &'static [::sce_forge_runtime::codec::ChainScanTable] = &[
        ::sce_forge_runtime::codec::ChainScanTable::new(
            ::sce_forge_runtime::codec::ChainTable::new(
                ::sce_forge_runtime::codec::ChainEnd::Frame,
                None,
                ::sce_forge_runtime::codec::Span::range(0, 0),
                &[],
                0,
            ),
            0,
        ),
        ::sce_forge_runtime::codec::ChainScanTable::new(
            ::sce_forge_runtime::codec::ChainTable::new(
                ::sce_forge_runtime::codec::ChainEnd::Flag,
                None,
                ::sce_forge_runtime::codec::Span::range(7, 1),
                &[],
                1,
            ),
            0,
        ),
        ::sce_forge_runtime::codec::ChainScanTable::new(
            ::sce_forge_runtime::codec::ChainTable::new(
                ::sce_forge_runtime::codec::ChainEnd::Flag,
                None,
                ::sce_forge_runtime::codec::Span::range(7, 1),
                &[],
                0,
            ),
            0,
        ),
    ];
    const ADMITS: &'static [::sce_forge_runtime::codec::ChainAdmit] = &[
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x43, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)).reading(2, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x41, ::sce_forge_runtime::codec::Repeat::Last), (0x43, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)).reading(3, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x4, ::sce_forge_runtime::codec::Repeat::Last), (0x22, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x4, ::sce_forge_runtime::codec::Repeat::Last), (0x41, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)).reading(7, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x41, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)).reading(7, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x4, ::sce_forge_runtime::codec::Repeat::Last), (0x22, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x12, ::sce_forge_runtime::codec::Repeat::Last), (0x41, ::sce_forge_runtime::codec::Repeat::Last), (0x43, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)).reading(9, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x3, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x4, ::sce_forge_runtime::codec::Repeat::Last), (0x25, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x16, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x2, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).reading(5, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Refuse), (0x3, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x22, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x4, ::sce_forge_runtime::codec::Repeat::Last), (0x43, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x22, ::sce_forge_runtime::codec::Repeat::Last), (0x43, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x2, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).reading(0, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x22, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).ruled(&::sce_forge_runtime::codec::ChainRules::new()    .reserving(::sce_forge_runtime::codec::Span::range(5, 2), 0x3)),
    ];
    const PLACES: &'static [u8] = &::sce_forge_runtime::codec::places_of::<12>(&[
        &Self::ADMITS[Self::ADMIT_B27A706064145390 as usize].kept_by_rank::<2>(&[(0x4, 0), (0x43, 1)]),
        &Self::ADMITS[Self::ADMIT_BCCBB73680434C68 as usize].kept_by_rank::<3>(&[(0x1, 0), (0x22, 1), (0x43, 2)]),
        &Self::ADMITS[Self::ADMIT_DB56CB348110BE33 as usize].by_rank::<2>(&[(0x22, 0)]),
        &Self::ADMITS[Self::ADMIT_43B8ADF922B0C361 as usize].kept_by_rank::<3>(&[(0x12, 0)]),
        &Self::ADMITS[Self::ADMIT_3EC9D27FA6E23876 as usize].kept_by_rank::<2>(&[(0x22, 0)]),
    ]);
}

#[allow(dead_code)]
impl SetChains {
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_3E5475184D6C1624: u16 = 0;
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_891402C943AB3983: u16 = 1;
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_E66935398A102169: u16 = 2;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_0301414A173326B5: u16 = 0;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_1884ECCF0B8B576E: u16 = 1;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_22530A14655AFB43: u16 = 2;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_34C456702DD542E3: u16 = 3;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_3B2D710654009A66: u16 = 4;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_3EC9D27FA6E23876: u16 = 5;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_43B8ADF922B0C361: u16 = 6;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_7A199FC7614ED338: u16 = 7;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_8044067B7F0DA15E: u16 = 8;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_84A270E1A32D53E0: u16 = 9;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_99C393E8AA648E9B: u16 = 10;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_A0BED56329A06711: u16 = 11;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_AB5AD92B826655CE: u16 = 12;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_B27A706064145390: u16 = 13;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_BCCBB73680434C68: u16 = 14;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_BE9C0DB7E2EBE21D: u16 = 15;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_DB56CB348110BE33: u16 = 16;
    /// Where a view's run of places starts in the table of places.
    pub const PLACES_10C9B6E0913E904B: u16 = 0;
    /// Where a view's run of places starts in the table of places.
    pub const PLACES_1A8E954522E85AA2: u16 = 2;
    /// Where a view's run of places starts in the table of places.
    pub const PLACES_AA4DDFA3EA3A9738: u16 = 5;
    /// Where a view's run of places starts in the table of places.
    pub const PLACES_D0791AACB5DA4CB2: u16 = 7;
    /// Where a view's run of places starts in the table of places.
    pub const PLACES_FC87D27B410EC0B7: u16 = 10;
}
/// What a hook of the bodies of the chains of the set is asked to be (docs/adr/0225,
/// D7, amendment of 2026-12-20): a `BodyHook` of each view a body is read as.
#[allow(dead_code)]
pub trait SetBodiesHook<'f>: ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_byte::CodecBodiesByteWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_walks_origin::CodecWalksOriginWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_walks_stamp::CodecWalksStampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> {}

impl<'f, H: ?Sized + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_byte::CodecBodiesByteWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_walks_origin::CodecWalksOriginWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_walks_stamp::CodecWalksStampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>> SetBodiesHook<'f> for H {}

/// How the bodies of the known identities of the chains of the set are read
/// (docs/adr/0199, D4; docs/adr/0225, D7, amendments of 2026-12-20 and fifth
/// amendment): each by the codec of the number its table holds for its rank
/// where its chain's admission holds, or the one the set the read is judged
/// by names for it, once, its view shown to a hook that looks at it before
/// the entry is. One type for every chain, so one walk for each entry and
/// one read of a body for each hook.
#[allow(dead_code)]
pub enum SetBodies {}

/// Where the views of the chains of the set keep the bodies they keep as
/// their views (docs/adr/0180, D6, amendment of 2026-12-25): a borrow of the
/// place of one, by the codec whose view it holds. One sum for every such
/// view, so each hands the walk of its chain a keep of one type.
#[allow(dead_code)]
pub enum SetBodiesKept<'n, 'f: 'n> {
    /// A body read by `codec_walks_origin`.
    CodecWalksOrigin(&'n mut ::sce_forge_runtime::codec::Maybe<<super::codec_walks_origin::CodecWalksOriginWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>),
    /// A body read by `codec_walks_stamp`.
    CodecWalksStamp(&'n mut ::sce_forge_runtime::codec::Maybe<<super::codec_walks_stamp::CodecWalksStampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>),
}

impl<'n, 'f: 'n> ::sce_forge_runtime::codec::KeptPlace for SetBodiesKept<'n, 'f> {
    fn leave_none(&mut self) {
        match self {
            Self::CodecWalksOrigin(at) => **at = ::sce_forge_runtime::codec::Maybe::none(),
            Self::CodecWalksStamp(at) => **at = ::sce_forge_runtime::codec::Maybe::none(),
        }
    }
}

impl ::sce_forge_runtime::codec::ChainBodies for SetBodies {
    const CODECS: &'static [&'static str] = &["codec_bodies_byte", "codec_bodies_word", "codec_walks_origin", "codec_walks_stamp"];
    const NUMBERS: &'static [u8] = &[0, ::sce_forge_runtime::codec::NO_PLACE, 2, 3, 2, ::sce_forge_runtime::codec::NO_PLACE, 1, ::sce_forge_runtime::codec::NO_PLACE, 3, ::sce_forge_runtime::codec::NO_PLACE, 3, 2];
    const CHOSEN_BY_SETS: bool = false;

    type Keeps<'n, 'f: 'n> = ::sce_forge_runtime::codec::KeptBodies<'n, SetBodiesKept<'n, 'f>>;

    #[inline(always)]
    fn judge<'n, 'f: 'n>(
        number: u8,
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        place: Option<&mut ::sce_forge_runtime::codec::KeptPlaceOf<'n, 'f, Self>>,
    ) -> bool {
        match number {
            0 => ::sce_forge_runtime::codec::judge_known_body::<super::codec_bodies_byte::CodecBodiesByteWalk>(reader),
            1 => ::sce_forge_runtime::codec::judge_known_body::<super::codec_bodies_word::CodecBodiesWordWalk>(reader),
            2 => ::sce_forge_runtime::codec::judge_body_in_place::<super::codec_walks_origin::CodecWalksOriginWalk>(
                reader,
                match place {
                    Some(SetBodiesKept::CodecWalksOrigin(at)) => Some(&mut **at),
                    _ => None,
                },
                |reader, view| <<super::codec_walks_origin::CodecWalksOriginWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>::read_into_with(reader, view, &mut ()),
            ),
            3 => ::sce_forge_runtime::codec::judge_body_in_place::<super::codec_walks_stamp::CodecWalksStampWalk>(
                reader,
                match place {
                    Some(SetBodiesKept::CodecWalksStamp(at)) => Some(&mut **at),
                    _ => None,
                },
                |reader, view| <<super::codec_walks_stamp::CodecWalksStampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>::read_into_with(reader, view, &mut ()),
            ),
            _ => false,
        }
    }
}

impl<'f, H: ?Sized + SetBodiesHook<'f>> ::sce_forge_runtime::codec::ChainBodiesShown<'f, H> for SetBodies {
    const SHOWN: bool = <H as ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_byte::CodecBodiesByteWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>>::SHOWS || <H as ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>>::SHOWS || <H as ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_walks_origin::CodecWalksOriginWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>>::SHOWS || <H as ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_walks_stamp::CodecWalksStampWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>>::SHOWS;

    #[inline(always)]
    fn read<'n>(
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        hook: &mut H,
        entry_of: (::sce_forge_runtime::codec::ChainSite, u64),
        number: u8,
        body: &'f [u8],
        refuse_unread: bool,
        place: Option<&mut ::sce_forge_runtime::codec::KeptPlaceOf<'n, 'f, Self>>,
    ) -> Result<(), ::sce_forge_runtime::codec::RefusedFor>
    where
        'f: 'n,
    {
        match number {
            0 => ::sce_forge_runtime::codec::read_known_body::<super::codec_bodies_byte::CodecBodiesByteWalk>(body, refuse_unread)
                .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body)),
            1 => ::sce_forge_runtime::codec::read_known_body::<super::codec_bodies_word::CodecBodiesWordWalk>(body, refuse_unread)
                .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body)),
            2 => ::sce_forge_runtime::codec::read_known_body::<super::codec_walks_origin::CodecWalksOriginWalk>(body, refuse_unread)
                .map(|view| {
                    ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body);
                    if let Some(SetBodiesKept::CodecWalksOrigin(at)) = place {
                        at.set(view);
                    }
                }),
            3 => ::sce_forge_runtime::codec::read_known_body::<super::codec_walks_stamp::CodecWalksStampWalk>(body, refuse_unread)
                .map(|view| {
                    ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body);
                    if let Some(SetBodiesKept::CodecWalksStamp(at)) = place {
                        at.set(view);
                    }
                }),
            _ => Ok(()),
        }
    }
}

/// The one read of the views of a set whose fields, imports and reads are
/// alike (docs/adr/0225, D4 and D6). It writes each field of the frame, and each
/// entry kept of its chains, into the place the view that calls it says it
/// stands at, and answers nothing (docs/adr/0225, D4, amendment of 2026-12-28).
#[doc(hidden)]
#[allow(dead_code)]
pub(super) struct ShapedView096097A100B992AF;

#[allow(dead_code)]
impl<'a> ShapedView096097A100B992AF {
    /// The read of every view of the shape: each chain walked through `_hook`
    /// by the rule of its site the calling view hands it, so the hook is shown
    /// each entry at the codec it read it for. One body in the source; whether a
    /// view's read holds it in place or calls it is the compiler's to decide at
    /// the build's optimization level (docs/adr/0225, D4, amendment of
    /// 2027-01-01).
    /// Each field is stored in the place the calling view hands, and a body the
    /// views embed read into its own by the inputs the view says
    /// (docs/adr/0225, D4, amendment of 2026-12-28).
    #[inline]
    pub(super) fn read_into_with<H: ::sce_forge_runtime::codec::ChainHook<'a, super::codec_walks_entry::CodecWalksEntryView<'a>> + super::shared_bodies::SetBodiesHook<'a> + super::codec_walks_entry::CodecWalksEntryHook<'a>>(cursor: &mut SceReader<'a>, _rule_extensions: ::sce_forge_runtime::codec::ChainSiteRule<::sce_forge_runtime::codec::AdmitsReading<super::shared_bodies::SetChains, super::shared_bodies::SetBodies>>, _place_kind: &mut u8, _place_extensions: &mut Bounded<::sce_forge_runtime::codec::NonEmptyListView<'a, super::codec_walks_entry::CodecWalksEntryWalk, 0>, { usize::MAX }, 1>, _place_trailer: &mut u8, _hook: &mut H) {
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let kind = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        #[allow(clippy::needless_late_init)]
        let extensions: Bounded<::sce_forge_runtime::codec::NonEmptyListView<'a, super::codec_walks_entry::CodecWalksEntryWalk, 0>, { usize::MAX }, 1>;
        {
            let _rest = cursor.rest();
            let mut _first = None;
            let mut _keep: ::sce_forge_runtime::codec::Kept<'_, super::codec_walks_entry::CodecWalksEntryView<'_>, 0, _, _, _> = ::sce_forge_runtime::codec::Kept::new([]).heading(&mut _first);
            let _count = ::sce_forge_runtime::codec::ChainHook::walk::<super::codec_walks_entry::CodecWalksEntryWalk, _, 0>(_hook, cursor, _rule_extensions, &mut _keep);
            let _first_end = _keep.first_end();
            extensions = cursor.require(::sce_forge_runtime::codec::NonEmptyListView::scanned(ListView::new(_rest, _count, []), _first, _first_end), CodecError::NeedMoreBytes).and_then(|_l| cursor.require(Bounded::new(_l), CodecError::TooManyElements)).unwrap_or_default();
        }
        let trailer = {
            let raw = cursor.take_array::<1>();
            raw[0]
        };
        *_place_kind = kind;
        *_place_extensions = extensions;
        *_place_trailer = trailer;

    }
}
/// The one read of the views of a set whose fields, imports and reads are
/// alike (docs/adr/0225, D4 and D6). It writes each field of the frame, and each
/// entry kept of its chains, into the place the view that calls it says it
/// stands at, and answers nothing (docs/adr/0225, D4, amendment of 2026-12-28).
#[doc(hidden)]
#[allow(dead_code)]
pub(super) struct ShapedView68A57D5C79F41533;

#[allow(dead_code)]
impl<'a> ShapedView68A57D5C79F41533 {
    /// The read of every view of the shape. No read of these views reaches a
    /// chain, so no hook is shown anything and no site is handed: each body
    /// the views hold is read with `()` (docs/adr/0195). One body in the
    /// source; whether a view's read holds it in place or calls it is the
    /// compiler's to decide at the build's optimization level (docs/adr/0225,
    /// D4, amendment of 2027-01-01).
    /// Each field is stored in the place the calling view hands, and a body the
    /// views embed read into its own by the inputs the view says
    /// (docs/adr/0225, D4, amendment of 2026-12-28).
    #[inline]
    pub(super) fn read_into(cursor: &mut SceReader<'a>, n: u8, _place_id: &mut u32, _place_wireexpr: &mut CodecZenohWireexprView<'a>) {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = n;
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let id = cursor.read_vle_u32();
        CodecZenohWireexprView::read_into_with(cursor, _place_wireexpr, n, _hook);
        *_place_id = id;

    }
}
/// The one read of the views of a set whose fields, imports and reads are
/// alike (docs/adr/0225, D4 and D6). It writes each field of the frame, and each
/// entry kept of its chains, into the place the view that calls it says it
/// stands at, and answers nothing (docs/adr/0225, D4, amendment of 2026-12-28).
#[doc(hidden)]
#[allow(dead_code)]
pub(super) struct ShapedViewC043D55B142D078E;

#[allow(dead_code)]
impl<'a> ShapedViewC043D55B142D078E {
    /// The read of every view of the shape. No read of these views reaches a
    /// chain, so no hook is shown anything and no site is handed: each body
    /// the views hold is read with `()` (docs/adr/0195). One body in the
    /// source; whether a view's read holds it in place or calls it is the
    /// compiler's to decide at the build's optimization level (docs/adr/0225,
    /// D4, amendment of 2027-01-01).
    /// Each field is stored in the place the calling view hands, and a body the
    /// views embed read into its own by the inputs the view says
    /// (docs/adr/0225, D4, amendment of 2026-12-28).
    #[inline]
    pub(super) fn read_into(cursor: &mut SceReader<'a>, z: u8, _place_id: &mut u32, _place_ext_keyexpr: &mut ::sce_forge_runtime::codec::Maybe<CodecZenohDeclExtKeyexprView<'a>>) {
        let _hook = &mut ();
        // Declared-but-unconsumed flag inputs: defensive suppress per declared
        // `<sce:flag-input>` so codecs that haven't (yet) consumed an
        // input via `present-if` compile cleanly. The validator enforces
        // declaration; consumption is a per-codec design choice.
        let _ = z;
        // Streaming decode (SSOT selection: `needs_streaming`).
        // The positional `raw[byte_off]` path is valid only when every
        // field's absolute offset is fixed at codegen time; this branch
        // handles every codec where it is not — present-if-gated fields
        // (runtime presence), VLE / repeat / TLV-chain / embed fields
        // (runtime width), string fields (UTF-8 decode), and a fixed field
        // after a variable-length payload (offset depends on the payload
        // length). Each field reads its own bytes from the reader and
        // consumes exactly what it read. Per-field `is_repeat` /
        // `is_tlv_chain` / `is_embed` route to their dedicated helpers;
        // every other field flows through `present_if_decode_stmt`, whose
        // non-gated arm covers plain fixed / tail / length-ref / VLE reads.
        let id = cursor.read_vle_u32();
        if (z & 0x01u8) != 0 {
            CodecZenohDeclExtKeyexprView::read_into_with(cursor, _place_ext_keyexpr.get_or_insert_with(CodecZenohDeclExtKeyexprView::default), _hook);
        } else {
            *_place_ext_keyexpr = Default::default();
        }
        *_place_id = id;

    }
}
/// The document name of the codec that declares the chain `site` and the id of
/// the chain's field, of the set; `None` for a site of none of
/// them (docs/adr/0225, D7, sixteenth amendment).
#[allow(dead_code)]
pub fn chain_site_name(
    site: ::sce_forge_runtime::codec::ChainSite,
) -> Option<(&'static str, &'static str)> {
    const NAMES: &[::sce_forge_runtime::codec::ChainSiteNames] = &[
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x36200f5e),
            codec_end: 22,
            field_end: 32,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xf04d779c),
            codec_end: 56,
            field_end: 66,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xb48c79f0),
            codec_end: 88,
            field_end: 98,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa634ce19),
            codec_end: 122,
            field_end: 132,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x1011a7e2),
            codec_end: 149,
            field_end: 159,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x397e9b3f),
            codec_end: 176,
            field_end: 186,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xf1c282d6),
            codec_end: 203,
            field_end: 213,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xb838b77c),
            codec_end: 230,
            field_end: 240,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x7013cf3f),
            codec_end: 257,
            field_end: 267,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xc1abe90c),
            codec_end: 284,
            field_end: 294,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x65cd6065),
            codec_end: 311,
            field_end: 321,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa5254d71),
            codec_end: 338,
            field_end: 348,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xf321ab56),
            codec_end: 365,
            field_end: 375,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x62a89f0c),
            codec_end: 392,
            field_end: 402,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x4fa070a7),
            codec_end: 419,
            field_end: 429,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xb40cfa9a),
            codec_end: 446,
            field_end: 456,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa5f6fc8b),
            codec_end: 473,
            field_end: 483,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x3bb2a800),
            codec_end: 500,
            field_end: 510,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x0b988021),
            codec_end: 527,
            field_end: 537,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x985aee9e),
            codec_end: 554,
            field_end: 564,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa09a42de),
            codec_end: 583,
            field_end: 593,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xde101c7f),
            codec_end: 608,
            field_end: 618,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x06314435),
            codec_end: 642,
            field_end: 652,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x88f6238b),
            codec_end: 672,
            field_end: 682,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa104e02f),
            codec_end: 701,
            field_end: 711,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xbf9494f0),
            codec_end: 730,
            field_end: 740,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x3283c0d2),
            codec_end: 755,
            field_end: 765,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x832e66a6),
            codec_end: 782,
            field_end: 792,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa5cb3261),
            codec_end: 815,
            field_end: 819,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x202a4086),
            codec_end: 836,
            field_end: 846,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xa78c8a71),
            codec_end: 865,
            field_end: 875,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x6c4d1f1f),
            codec_end: 895,
            field_end: 905,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x2a9b2aa7),
            codec_end: 931,
            field_end: 941,
        },
    ];
    ::sce_forge_runtime::codec::chain_site_text(site, "codec_bodies_one_plainextensionscodec_bodies_one_readingextensionscodec_bodies_two_plainextensionscodec_bodies_two_readingextensionscodec_walks_one_aextensionscodec_walks_one_bextensionscodec_walks_one_cextensionscodec_walks_one_dextensionscodec_walks_one_eextensionscodec_walks_one_fextensionscodec_walks_one_gextensionscodec_walks_one_hextensionscodec_walks_one_iextensionscodec_walks_one_jextensionscodec_walks_one_kextensionscodec_walks_one_lextensionscodec_walks_two_aextensionscodec_walks_two_bextensionscodec_walks_two_cextensionscodec_walks_two_dextensionscodec_zenoh_declareextensionscodec_zenoh_errextensionscodec_zenoh_ext_envelopeextensionscodec_zenoh_interestextensionscodec_zenoh_msg_delextensionscodec_zenoh_msg_putextensionscodec_zenoh_oamextensionscodec_zenoh_queryextensionscodec_zenoh_query_valueextscodec_zenoh_replyextensionscodec_zenoh_requestextensionscodec_zenoh_responseextensionscodec_zenoh_response_finalextensions", NAMES)
}

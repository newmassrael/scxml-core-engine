// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Do not edit — regenerate from the source SCXML files.
//
// The bodies the codecs of the set read or write alike, each printed once
// (docs/adr/0225, D6). A crate that compiles the set's codecs compiles this
// module beside them, under no feature of a codec's: each codec names its
// items as `super::shared_bodies::<item>`. The codecs an item reads or writes
// are compiled wherever this module is.
use sce_forge_runtime::codec::SceReader;
use super::codec_zenoh_decl_ext_keyexpr::CodecZenohDeclExtKeyexprView;
use super::codec_zenoh_wireexpr::CodecZenohWireexprView;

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
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x3, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Refuse), (0x3, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x2, ::sce_forge_runtime::codec::Repeat::Refuse)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).reading(0, 1),
        ::sce_forge_runtime::codec::ChainAdmit::new(
            &[(0x1, ::sce_forge_runtime::codec::Repeat::Last), (0x2, ::sce_forge_runtime::codec::Repeat::Last)],
            ::sce_forge_runtime::codec::Span { shift: 0, mask: 0x7f },
            ::sce_forge_runtime::codec::Span::range(4, 1),
        ).reading(2, 1),
    ];
    const PLACES: &'static [u8] = &::sce_forge_runtime::codec::places_of::<0>(&[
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
    pub const ADMIT_7A199FC7614ED338: u16 = 0;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_A0BED56329A06711: u16 = 1;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_BE9C0DB7E2EBE21D: u16 = 2;
    /// The place of what a chain admits in the table of admissions.
    pub const ADMIT_D128CEB8AEDD83DA: u16 = 3;
}
/// What a hook of the bodies of the chains of the set is asked to be (docs/adr/0225,
/// D7, amendment of 2026-12-20): a `BodyHook` of each view a body is read as.
#[allow(dead_code)]
pub trait SetBodiesHook<'f>: ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_byte::CodecBodiesByteWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> {}

impl<'f, H: ?Sized + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_byte::CodecBodiesByteWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>> + ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>> SetBodiesHook<'f> for H {}

/// How the bodies of the known identities of the chains of the set are read
/// (docs/adr/0199, D4; docs/adr/0225, D7, amendments of 2026-12-20 and fifth
/// amendment): each by the codec of the number its table holds for its rank
/// where its chain's admission holds, or the one the set the read is judged
/// by names for it, once, its view shown to a hook that looks at it before
/// the entry is. One type for every chain, so one walk for each entry and
/// one read of a body for each hook.
#[allow(dead_code)]
pub enum SetBodies {}

impl ::sce_forge_runtime::codec::ChainBodies for SetBodies {
    const CODECS: &'static [&'static str] = &["codec_bodies_byte", "codec_bodies_word"];
    const NUMBERS: &'static [u8] = &[0, ::sce_forge_runtime::codec::NO_PLACE, ::sce_forge_runtime::codec::NO_PLACE, 1];

    #[inline(always)]
    fn judge(number: u8, body: &[u8], refuse_unread: bool) -> Result<(), ::sce_forge_runtime::codec::Refusal> {
        match number {
            0 => ::sce_forge_runtime::codec::judge_known_body::<super::codec_bodies_byte::CodecBodiesByteWalk>(body, refuse_unread),
            1 => ::sce_forge_runtime::codec::judge_known_body::<super::codec_bodies_word::CodecBodiesWordWalk>(body, refuse_unread),
            _ => Ok(()),
        }
    }
}

impl<'f, H: ?Sized + SetBodiesHook<'f>> ::sce_forge_runtime::codec::ChainBodiesShown<'f, H> for SetBodies {
    const SHOWN: bool = <H as ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_byte::CodecBodiesByteWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>>::SHOWS || <H as ::sce_forge_runtime::codec::BodyHook<'f, <super::codec_bodies_word::CodecBodiesWordWalk as ::sce_forge_runtime::codec::ListWalk<0>>::Entry<'f>>>::SHOWS;

    #[inline(always)]
    fn read(
        reader: &mut ::sce_forge_runtime::codec::SceReader<'f>,
        hook: &mut H,
        entry_of: (&'static ::sce_forge_runtime::codec::ChainSite, u64),
        number: u8,
        body: &'f [u8],
        refuse_unread: bool,
    ) -> Result<(), ::sce_forge_runtime::codec::Refusal> {
        match number {
            0 => ::sce_forge_runtime::codec::read_known_body::<super::codec_bodies_byte::CodecBodiesByteWalk>(body, refuse_unread)
                .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body)),
            1 => ::sce_forge_runtime::codec::read_known_body::<super::codec_bodies_word::CodecBodiesWordWalk>(body, refuse_unread)
                .map(|view| ::sce_forge_runtime::codec::show_body(reader, hook, entry_of, &view, body)),
            _ => Ok(()),
        }
    }
}

/// What the one read of the views of a set whose fields, imports and reads are
/// alike reads (docs/adr/0225, D4 and D6): each field of the frame, and each
/// entry kept of its chains, at the type each of those views holds it.
#[doc(hidden)]
#[allow(dead_code)]
pub(super) struct ShapedView4CA2D97AAC73E266<'a> {
    pub(super) id: u32,
    pub(super) ext_keyexpr: ::sce_forge_runtime::codec::Maybe<CodecZenohDeclExtKeyexprView<'a>>,
}

#[allow(dead_code)]
impl<'a> ShapedView4CA2D97AAC73E266<'a> {
    /// The read of every view of the shape. No read of these views reaches a
    /// chain, so no hook is shown anything and no site is handed: each body
    /// the views hold is read with `()` (docs/adr/0195). Out of line, as a
    /// body read from two sites or more is (docs/adr/0137).
    #[inline(never)]
    pub(super) fn read(cursor: &mut SceReader<'a>, z: u8) -> Self {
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
        #[allow(clippy::needless_late_init)]
        let ext_keyexpr: Option<CodecZenohDeclExtKeyexprView<'a>>;
        if (z & 0x01u8) != 0 {
            ext_keyexpr = Some(CodecZenohDeclExtKeyexprView::read_with(cursor, _hook));
        } else {
            ext_keyexpr = Default::default();
        }
        Self {
            id,
            ext_keyexpr: ext_keyexpr.into(),
        }

    }
}
/// What the one read of the views of a set whose fields, imports and reads are
/// alike reads (docs/adr/0225, D4 and D6): each field of the frame, and each
/// entry kept of its chains, at the type each of those views holds it.
#[doc(hidden)]
#[allow(dead_code)]
pub(super) struct ShapedView65FC45E79CF2D05E<'a> {
    pub(super) id: u32,
    pub(super) wireexpr: CodecZenohWireexprView<'a>,
}

#[allow(dead_code)]
impl<'a> ShapedView65FC45E79CF2D05E<'a> {
    /// The read of every view of the shape. No read of these views reaches a
    /// chain, so no hook is shown anything and no site is handed: each body
    /// the views hold is read with `()` (docs/adr/0195). Out of line, as a
    /// body read from two sites or more is (docs/adr/0137).
    #[inline(never)]
    pub(super) fn read(cursor: &mut SceReader<'a>, n: u8) -> Self {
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
        #[allow(clippy::needless_late_init)]
        let wireexpr: CodecZenohWireexprView<'a>;
        wireexpr = CodecZenohWireexprView::read_with(cursor, n, _hook);
        Self {
            id,
            wireexpr,
        }

    }
}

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

/// How the chains of the set that state this rule alike are scanned
/// (docs/adr/0173, docs/adr/0225 D3): where they end, their depth, the bits of
/// the entry's carrier that end them and the place of that carrier, as data the
/// runtime's one scan reads, handed beside what each chain admits and the site
/// its entries are shown to a hook at.
#[allow(dead_code)]
pub(super) static CHAIN_SCAN_CEDD7133C16BC925: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    ::sce_forge_runtime::codec::ChainTable::new(
        ::sce_forge_runtime::codec::ChainEnd::Flag,
        None,
        ::sce_forge_runtime::codec::Span::range(7, 1),
        &[],
        0,
    ),
    0,
);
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

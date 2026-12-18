// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Do not edit — regenerate from the source SCXML files.
//
// The bodies the codecs of the set read or write alike, each printed once
// (docs/adr/0225, D6). A crate that compiles the set's codecs compiles this
// module beside them, under no feature of a codec's: each codec names its
// items as `super::shared_bodies::<item>`. The codecs an item reads or writes
// are compiled wherever this module is.

/// How the chains of the set that state this rule alike are scanned
/// (docs/adr/0173, docs/adr/0225 D3): where they end, their depth, the bits of
/// the entry's carrier that end them and the place of that carrier, as data the
/// runtime's one scan reads, handed beside what each chain admits and the site
/// its entries are shown to a hook at.
#[allow(dead_code)]
pub(super) static CHAIN_SCAN_21B383047489E0AE: ::sce_forge_runtime::codec::ChainScanTable = ::sce_forge_runtime::codec::ChainScanTable::new(
    ::sce_forge_runtime::codec::ChainTable::new(
        ::sce_forge_runtime::codec::ChainEnd::Flag,
        Some(4),
        ::sce_forge_runtime::codec::Span::range(7, 1),
        &[],
        2,
    ),
    0,
);

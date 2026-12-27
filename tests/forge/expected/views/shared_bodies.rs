// SCE Forge: Auto-generated from Extended SCXML (sce:kind="codec")
// Do not edit — regenerate from the source SCXML files.
//
// The bodies the codecs of the set read or write alike, each printed once
// (docs/adr/0225, D6). A crate that compiles the set's codecs compiles this
// module beside them, under no feature of a codec's: each codec names its
// items as `super::shared_bodies::<item>`. The codecs an item reads or writes
// are compiled wherever this module is.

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
                Some(8),
                ::sce_forge_runtime::codec::Span::range(0, 0),
                &[],
                0,
            ),
            0,
        ),
        ::sce_forge_runtime::codec::ChainScanTable::new(
            ::sce_forge_runtime::codec::ChainTable::new(
                ::sce_forge_runtime::codec::ChainEnd::Flag,
                Some(3),
                ::sce_forge_runtime::codec::Span::range(0, 1),
                &[],
                0,
            ),
            1,
        ),
        ::sce_forge_runtime::codec::ChainScanTable::new(
            ::sce_forge_runtime::codec::ChainTable::new(
                ::sce_forge_runtime::codec::ChainEnd::Flag,
                Some(4),
                ::sce_forge_runtime::codec::Span::range(7, 1),
                &[],
                2,
            ),
            0,
        ),
        ::sce_forge_runtime::codec::ChainScanTable::new(
            ::sce_forge_runtime::codec::ChainTable::new(
                ::sce_forge_runtime::codec::ChainEnd::Frame,
                Some(4),
                ::sce_forge_runtime::codec::Span::range(0, 0),
                &[],
                0,
            ),
            0,
        ),
    ];
    const ADMITS: &'static [::sce_forge_runtime::codec::ChainAdmit] = &[
    ];
    const PLACES: &'static [u8] = &::sce_forge_runtime::codec::places_of::<0>(&[
    ]);
}

#[allow(dead_code)]
impl SetChains {
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_02AB351F941E17C4: u16 = 0;
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_9BB3DD5C0E8065DD: u16 = 1;
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_E1C1EC650ABA8C09: u16 = 2;
    /// The place of a chain's scan in the table of scans.
    pub const SCAN_FBEE28CD0E886DCC: u16 = 3;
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
            site: ::sce_forge_runtime::codec::ChainSite::new(0x69e45889),
            codec_end: 22,
            field_end: 29,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x00871989),
            codec_end: 53,
            field_end: 60,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x9c9d546d),
            codec_end: 82,
            field_end: 89,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0xcdbe0bd5),
            codec_end: 110,
            field_end: 120,
        },
        ::sce_forge_runtime::codec::ChainSiteNames {
            site: ::sce_forge_runtime::codec::ChainSite::new(0x574a02c5),
            codec_end: 152,
            field_end: 159,
        },
    ];
    ::sce_forge_runtime::codec::chain_site_text(site, "codec_chain_has_taggedentriescodec_chain_prev_carrierentriescodec_chain_prev_gatedentriescodec_tlv_chain_basicextensionscodec_tlv_chain_present_if_basicentries", NAMES)
}

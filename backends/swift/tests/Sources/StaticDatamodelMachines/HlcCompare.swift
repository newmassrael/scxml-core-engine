// SCE-GENERATED — DO NOT EDIT
// source-hash: 436eea8c8d0150406f984eef5b598e7161bca475544c019fef48012635167920
// source: sce:std/merge/hlc_compare.scxml
// SCE-MAP: hlc_compare.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `HlcCompare`, a file of the
// module that calls it: a call is qualified by the enum
// (`HlcCompare.hlcCompare(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_HlcCompare_436eea8c8d015040 {}

public enum HlcCompare {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x436eea8c8d015040

    public static func hlcCompare(_ a: HlcTimestampPayload, _ b: HlcTimestampPayload) -> Int32 {
        if a.wallTime != b.wallTime {
            return a.wallTime < b.wallTime ? -1 : 1
        }
        if a.counter != b.counter {
            return a.counter < b.counter ? -1 : 1
        }
        if a.nodeId != b.nodeId {
            return a.nodeId < b.nodeId ? -1 : 1
        }
        return 0
    }
}

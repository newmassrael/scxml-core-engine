// SCE-GENERATED — DO NOT EDIT
// source-hash: 985a6d4930b4e050c1aabfd2a9bb101d85bd80aeeb3da8f8fee994553fd54d09
// source: sce:std/mesh/outbound_stale.scxml
// SCE-MAP: outbound_stale.scxml:18 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `OutboundStale`, a file of the
// module that calls it: a call is qualified by the enum
// (`OutboundStale.outboundStale(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_OutboundStale_985a6d4930b4e050 {}

public enum OutboundStale {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x985a6d4930b4e050

    public static func outboundStale(_ enqueuedAtMs: Int64, _ now: Int64, _ maxAgeMs: Int64) throws(AlgorithmError) -> Bool {
        var stale: Bool = false
        if maxAgeMs > 0 {
            stale = (try Checked.sub(now, enqueuedAtMs)) > maxAgeMs
        }
        return stale
    }
}

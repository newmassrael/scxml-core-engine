// SCE-GENERATED — DO NOT EDIT
// source-hash: 69ae82109505e7ccddcc2eab865bc72823f1617f345f01659ee57eb60a1025c9
// source: sce:std/mesh/retry_next_backoff.scxml
// SCE-MAP: retry_next_backoff.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RetryNextBackoff`, a file of the
// module that calls it: a call is qualified by the enum
// (`RetryNextBackoff.retryNextBackoff(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RetryNextBackoff_69ae82109505e7cc {}

public enum RetryNextBackoff {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x69ae82109505e7cc

    public static func retryNextBackoff(_ prevMs: Int64, _ multiplier: Double, _ maxMs: Int64) throws(AlgorithmError) -> Int64 {
        if !(multiplier >= 1.0 && prevMs > 0 && maxMs >= prevMs) {
            throw AlgorithmError.precondition
        }
        let grown: Double = Double(prevMs) * multiplier
        var next: Int64 = maxMs
        if grown < Double(maxMs) {
            next = Real.floor(grown, to: Int64.self)
        }
        return next
    }
}

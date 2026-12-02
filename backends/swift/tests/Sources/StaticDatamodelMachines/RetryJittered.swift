// SCE-GENERATED — DO NOT EDIT
// source-hash: 13deb0acefb3b70fcf7a93dcbae148c8188162b9687b2d646edb2a5e34f10afa
// source: sce:std/mesh/retry_jittered.scxml
// SCE-MAP: retry_jittered.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `RetryJittered`, a file of the
// module that calls it: a call is qualified by the enum
// (`RetryJittered.retryJittered(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_RetryJittered_13deb0acefb3b70f {}

public enum RetryJittered {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x13deb0acefb3b70f

    public static func retryJittered(_ baseMs: Int64, _ jitterPct: Int64, _ draw: Int64) throws(AlgorithmError) -> Int64 {
        if !(baseMs > 0 && jitterPct >= 0 && jitterPct <= 100 && draw >= 0) {
            throw AlgorithmError.precondition
        }
        let delta: Int64 = (try Checked.add(try Checked.mul(try Checked.div(baseMs, 100), jitterPct), try Checked.div(try Checked.mul(try Checked.rem(baseMs, 100), jitterPct), 100)))
        let waited: Int64 = (try Checked.add(try Checked.sub(baseMs, delta), try Checked.rem(draw, try Checked.add(try Checked.mul(2, delta), 1))))
        return waited < 1 ? 1 : waited
    }
}

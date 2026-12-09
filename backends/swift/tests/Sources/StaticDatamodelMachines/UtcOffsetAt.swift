// SCE-GENERATED — DO NOT EDIT
// source-hash: b16ce7f6e663abd35f86672569bd3d132ca7bdd392c4e8994b2fb320e71c0480
// source: sce:std/time/utc_offset_at.scxml
// SCE-MAP: utc_offset_at.scxml:25 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `UtcOffsetAt`, a file of the
// module that calls it: a call is qualified by the enum
// (`UtcOffsetAt.utcOffsetAt(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_UtcOffsetAt_b16ce7f6e663abd3 {}

public enum UtcOffsetAt {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb16ce7f6e663abd3

    public static func utcOffsetAt(_ starts: [Int64], _ offsets: [Int32], _ t: Int64) throws(AlgorithmError) -> Int32 {
        if !(starts.count == offsets.count && starts.count > 0) {
            throw AlgorithmError.precondition
        }
        if !(t >= starts[0]) {
            throw AlgorithmError.precondition
        }
        var k: UInt32 = 0
        var i: UInt32 = 0
        var before: Int64 = 0
        for start in starts {
            if i > 0 {
                if !(start > before) {
                    throw AlgorithmError.precondition
                }
                if start <= t {
                    k = i
                }
            }
            before = start
            i = (try Checked.add(i, 1))
        }
        return (try Checked.at(offsets, k))
    }
}

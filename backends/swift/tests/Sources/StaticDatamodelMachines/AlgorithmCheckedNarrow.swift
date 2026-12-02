// SCE-GENERATED — DO NOT EDIT
// source-hash: 87d3e94bc2f405de220bde6e6d0c02261996f1f92c26aeb21f714eb9ec191f13
// source: algorithm_checked_narrow.scxml
// SCE-MAP: algorithm_checked_narrow.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmCheckedNarrow`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmCheckedNarrow.algorithmCheckedNarrow(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmCheckedNarrow_87d3e94bc2f405de {}

public enum AlgorithmCheckedNarrow {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x87d3e94bc2f405de

    public static func algorithmCheckedNarrow(_ x: Int64, _ y: UInt32) throws(AlgorithmError) -> Int32 {
        let small: UInt8 = (try Checked.narrow(y, to: UInt8.self))
        let wide: Int64 = (try Checked.add(x, Int64(small)))
        return (try Checked.narrow(wide, to: Int32.self))
    }
}

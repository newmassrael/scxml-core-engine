// SCE-GENERATED — DO NOT EDIT
// source-hash: 4c7ab4a3c171675ffb982db3dda773b43258da55b747a5595b9ccd299108c265
// source: algorithm_remaining_wait.scxml
// SCE-MAP: algorithm_remaining_wait.scxml:12 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmRemainingWait`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmRemainingWait.algorithmRemainingWait(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmRemainingWait_4c7ab4a3c171675f {}

public enum AlgorithmRemainingWait {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x4c7ab4a3c171675f

    public static func algorithmRemainingWait(_ timeout: UInt32, _ spent: UInt32) -> UInt32 {
        return Swift.max(Saturating.sub(timeout, spent), 1)
    }
}

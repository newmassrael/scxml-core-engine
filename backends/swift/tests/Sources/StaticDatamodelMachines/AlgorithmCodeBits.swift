// SCE-GENERATED — DO NOT EDIT
// source-hash: a854012db617d66a7d3c3b1c0ad9993cb5428c2ac359699045c10837dff7fad6
// source: algorithm_code_bits.scxml
// SCE-MAP: algorithm_code_bits.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmCodeBits`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmCodeBits.algorithmCodeBits(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmCodeBits_a854012db617d66a {}

public enum AlgorithmCodeBits {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xa854012db617d66a

    public static func algorithmCodeBits(_ codes: [String], _ dict: [String]) throws(AlgorithmError) -> [UInt64] {
        var out: [UInt64] = []
        out.reserveCapacity(2)
        let one: UInt64 = 1
        var low: UInt64 = 0
        var high: UInt64 = 0
        var slot: UInt32 = 0
        for entry in dict {
            for code in codes {
                if code.utf8.elementsEqual(entry.utf8) && slot < 64 {
                    low = low | one << (slot % 64)
                }
                if code.utf8.elementsEqual(entry.utf8) && slot >= 64 {
                    high = high | one << (slot % 64)
                }
            }
            slot = (try Checked.add(slot, 1))
        }
        try Checked.append(&out, 2, low)
        try Checked.append(&out, 2, high)
        return out
    }
}

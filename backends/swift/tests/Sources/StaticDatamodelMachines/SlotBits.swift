// SCE-GENERATED — DO NOT EDIT
// source-hash: b3cd9f9d846e74a0e62fd5aa7cee12096f6c81385cec58b6391f247da5f93f86
// source: algorithm_slot_bits.scxml
// SCE-MAP: algorithm_slot_bits.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `SlotBits`, a file of the
// module that calls it: a call is qualified by the enum
// (`SlotBits.slotBits(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SlotBits_b3cd9f9d846e74a0 {}

public enum SlotBits {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xb3cd9f9d846e74a0

    public static func slotBits(_ first: UInt32, _ second: UInt32) throws(AlgorithmError) -> [UInt32] {
        if !(first < 64 && second < 64) {
            throw AlgorithmError.precondition
        }
        let one: UInt32 = 1
        var low: UInt32 = 0
        var high: UInt32 = 0
        if first < 32 {
            low = low | one << (first % 32)
        } else {
            high = high | one << (first % 32)
        }
        if second < 32 {
            low = low | one << (second % 32)
        } else {
            high = high | one << (second % 32)
        }
        var out: [UInt32] = []
        out.reserveCapacity(2)
        try Checked.append(&out, 2, low)
        try Checked.append(&out, 2, high)
        return out
    }
}

// SCE-GENERATED — DO NOT EDIT
// source-hash: 05c9c5105f4f53744c707e3bcc30045ab23368e39c745b42653d7ef8d652b913
// source: algorithm_literal_shift.scxml
// SCE-MAP: algorithm_literal_shift.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLiteralShift`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLiteralShift.algorithmLiteralShift(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLiteralShift_05c9c5105f4f5374 {}

public enum AlgorithmLiteralShift {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x05c9c5105f4f5374

    public static func algorithmLiteralShift(_ prev: UInt64, _ m: UInt8, _ op: UInt8) -> UInt64 {
        var r: UInt64 = prev
        if op == 0 {
            r = prev | UInt64(1) << m
        }
        if op == 1 {
            r = prev ^ UInt64(1) << m
        }
        if op == 2 {
            r = prev & ~(UInt64(1) << m)
        }
        if op == 3 {
            r = ~(UInt64(1) << m)
        }
        if op == 4 {
            r = prev | UInt64(4294967295) >> m
        }
        if op == 5 {
            r = prev | UInt64(1) << 40
        }
        return r
    }
}

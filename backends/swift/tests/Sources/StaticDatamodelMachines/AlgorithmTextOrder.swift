// SCE-GENERATED — DO NOT EDIT
// source-hash: 476751823cb057e4ba8da6753ec3ae7dabce9286614fdbf64db2fa5b46929011
// source: algorithm_text_order.scxml
// SCE-MAP: algorithm_text_order.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmTextOrder`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmTextOrder.algorithmTextOrder(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmTextOrder_476751823cb057e4 {}

public enum AlgorithmTextOrder {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x476751823cb057e4

    public static func algorithmTextOrder(_ a: String, _ b: String, _ op: UInt8) -> Bool {
        var r: Bool = false
        if op == 0 {
            r = a.utf8.lexicographicallyPrecedes(b.utf8)
        }
        if op == 1 {
            r = !b.utf8.lexicographicallyPrecedes(a.utf8)
        }
        if op == 2 {
            r = b.utf8.lexicographicallyPrecedes(a.utf8)
        }
        if op == 3 {
            r = !a.utf8.lexicographicallyPrecedes(b.utf8)
        }
        if op == 4 {
            r = a.utf8.elementsEqual(b.utf8)
        }
        if op == 5 {
            r = !a.utf8.elementsEqual(b.utf8)
        }
        return r
    }
}

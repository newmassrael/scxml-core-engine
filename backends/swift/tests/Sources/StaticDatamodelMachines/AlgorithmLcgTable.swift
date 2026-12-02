// SCE-GENERATED — DO NOT EDIT
// source-hash: 02e761b34f151e6391807a3f4b0814e276c83c0e491149540d9d76ab702f4b60
// source: algorithm_lcg_table.scxml
// SCE-MAP: algorithm_lcg_table.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLcgTable`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLcgTable.algorithmLcgTable(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLcgTable_02e761b34f151e63 {}

public enum AlgorithmLcgTable {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x02e761b34f151e63

    public static let LCG_TABLE: [UInt32] = [12345, 87628868, 71072467, 2332836374, 2726892157, 3908547000, 483019191, 2129828778, 2355140353, 2560230508, 3364893915, 171172990, 3194601925, 4148119648, 316399679, 3004788882]


    public static func algorithmLcgTable(_ n: UInt8) -> UInt32 {
        return LCG_TABLE[Int(n & 15)]
    }
}

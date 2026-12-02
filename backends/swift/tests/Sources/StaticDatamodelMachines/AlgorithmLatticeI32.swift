// SCE-GENERATED — DO NOT EDIT
// source-hash: 5d79591ca327806882273bc04db4a13d69cfb36382bf9414b577206a0467c462
// source: algorithm_lattice_i32.scxml
// SCE-MAP: algorithm_lattice_i32.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmLatticeI32`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmLatticeI32.algorithmLatticeI32(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmLatticeI32_5d79591ca3278068 {}

public enum AlgorithmLatticeI32 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x5d79591ca3278068

    public static func algorithmLatticeI32(_ a: Int32, _ b: Int32, _ op: UInt8) -> Int32 {
        var r: Int32 = 0
        if op == 0 {
            r = Swift.max(a, b)
        }
        if op == 1 {
            r = Swift.min(a, b)
        }
        return r
    }
}

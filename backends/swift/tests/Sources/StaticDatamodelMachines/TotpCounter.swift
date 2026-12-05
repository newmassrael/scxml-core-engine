// SCE-GENERATED — DO NOT EDIT
// source-hash: aca83624a3d0042daa26acdc421203255e4c19d30f1acf021ac8da7b22a738d2
// source: algorithm_totp_counter.scxml
// SCE-MAP: algorithm_totp_counter.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `TotpCounter`, a file of the
// module that calls it: a call is qualified by the enum
// (`TotpCounter.totpCounter(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_TotpCounter_aca83624a3d0042d {}

public enum TotpCounter {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xaca83624a3d0042d

    public static func totpCounter(_ step: UInt64) -> [UInt8] {
        var out: [UInt8] = []
        out.reserveCapacity(8)
        var k: UInt32 = 0
        while k < 8 {
            let b: UInt8 = UInt8(truncatingIfNeeded: step >> (56 - 8 * k) & 255)
            out.append(b)
            k = k + 1
        }
        return out
    }
}

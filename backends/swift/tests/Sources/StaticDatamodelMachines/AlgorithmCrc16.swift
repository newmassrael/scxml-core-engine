// SCE-GENERATED — DO NOT EDIT
// source-hash: 64d17b99e875a2ad1d068335b9e29d7ae94626dad4842bbf2fa7239e6c3d798b
// source: algorithm_crc16.scxml
// SCE-MAP: algorithm_crc16.scxml:11 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `AlgorithmCrc16`, a file of the
// module that calls it: a call is qualified by the enum
// (`AlgorithmCrc16.algorithmCrc16(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_AlgorithmCrc16_64d17b99e875a2ad {}

public enum AlgorithmCrc16 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x64d17b99e875a2ad

    public static func algorithmCrc16(_ data: [UInt8]) -> UInt16 {
        var crc: UInt16 = 0xFFFF
        for b in data {
            let hi: UInt16 = UInt16(b)
            crc = crc ^ hi << 8
            var i: UInt8 = 0
            while i < 8 {
                if crc & 0x8000 != 0 {
                    crc = crc << 1 ^ 0x1021
                } else {
                    crc = crc << 1
                }
                i = i + 1
            }
        }
        return crc
    }
}

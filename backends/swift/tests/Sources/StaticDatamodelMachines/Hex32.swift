// SCE-GENERATED — DO NOT EDIT
// source-hash: 23cfe73fada07bab482ff272cbaa9bc663d1eb09e7beec2cb10e37a7737a742c
// source: sce:std/text/hex_32.scxml
// SCE-MAP: hex_32.scxml:29 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `Hex32`, a file of the
// module that calls it: a call is qualified by the enum
// (`Hex32.hex32(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_Hex32_23cfe73fada07bab {}

public enum Hex32 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x23cfe73fada07bab

    public static func hex32(_ data: [UInt8]) -> String {
        var out: [UInt8] = []
        out.reserveCapacity(64)
        let n: UInt32 = UInt32(truncatingIfNeeded: data.count)
        var i: UInt32 = 0
        while i < n {
            let b: UInt32 = UInt32(data[Int(i)])
            var k: UInt32 = 0
            while k < 2 {
                let v: UInt32 = b >> (4 - 4 * k) & 15
                let c: UInt32 = v < 10 ? 48 + v : 87 + v
                TextBuffer.appendCodePoint(&out, c)
                k = k + 1
            }
            i = i + 1
        }
        return String(decoding: out, as: UTF8.self)
    }
}

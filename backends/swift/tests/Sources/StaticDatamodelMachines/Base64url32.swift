// SCE-GENERATED — DO NOT EDIT
// source-hash: 0d5838b8045b818b198df00b3d45c9411bffa149026f34859576502eabbdc8d5
// source: sce:std/text/base64url_32.scxml
// SCE-MAP: base64url_32.scxml:32 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `Base64url32`, a file of the
// module that calls it: a call is qualified by the enum
// (`Base64url32.base64url32(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_Base64url32_0d5838b8045b818b {}

public enum Base64url32 {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x0d5838b8045b818b

    public static func base64url32(_ data: [UInt8]) -> String {
        var out: [UInt8] = []
        out.reserveCapacity(43)
        let n: UInt32 = UInt32(truncatingIfNeeded: data.count)
        var i: UInt32 = 0
        while i < n {
            var b: UInt32 = UInt32(data[Int(i)])
            var group: UInt32 = b << 16
            var chars: UInt32 = 2
            i = i + 1
            if i < n {
                b = UInt32(data[Int(i)])
                group = group | b << 8
                chars = 3
                i = i + 1
                if i < n {
                    b = UInt32(data[Int(i)])
                    group = group | b
                    chars = 4
                    i = i + 1
                }
            }
            var k: UInt32 = 0
            while k < chars {
                let v: UInt32 = group >> (18 - 6 * k) & 63
                let c: UInt32 = v < 26 ? 65 + v : v < 52 ? 71 + v : v < 62 ? v - 4 : v == 62 ? 45 : 95
                TextBuffer.appendCodePoint(&out, c)
                k = k + 1
            }
        }
        return String(decoding: out, as: UTF8.self)
    }
}

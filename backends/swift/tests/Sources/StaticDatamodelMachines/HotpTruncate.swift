// SCE-GENERATED — DO NOT EDIT
// source-hash: 13d837626fe1e1f829f26da7ab5d044c52ccfcb69559a5f98fc1c5d7233de7d9
// source: algorithm_hotp_truncate.scxml
// SCE-MAP: algorithm_hotp_truncate.scxml:20 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `HotpTruncate`, a file of the
// module that calls it: a call is qualified by the enum
// (`HotpTruncate.hotpTruncate(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_HotpTruncate_13d837626fe1e1f8 {}

public enum HotpTruncate {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x13d837626fe1e1f8

    public static func hotpTruncate(_ tag: [UInt8]) -> UInt32 {
        let n: UInt32 = UInt32(truncatingIfNeeded: tag.count)
        var offset: UInt32 = 0
        if n > 0 {
            offset = UInt32(tag[Int(n - 1)] & 15)
        }
        var number: UInt32 = 0
        var i: UInt32 = offset
        while i < offset + 4 && i < n {
            number = number << 8 | UInt32(tag[Int(i)])
            i = i + 1
        }
        return number & 2147483647
    }
}

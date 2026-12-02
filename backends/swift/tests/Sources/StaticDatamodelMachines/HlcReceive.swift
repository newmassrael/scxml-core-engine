// SCE-GENERATED — DO NOT EDIT
// source-hash: 481975b2c243262cb818a63aee894338ec0ac5397d903473df4d853eb8fdb47a
// source: sce:std/merge/hlc_receive.scxml
// SCE-MAP: hlc_receive.scxml:19 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `HlcReceive`, a file of the
// module that calls it: a call is qualified by the enum
// (`HlcReceive.hlcReceive(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_HlcReceive_481975b2c243262c {}

public enum HlcReceive {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x481975b2c243262c

    public static func hlcReceive(_ prev: HlcTimestampPayload, _ msg: HlcTimestampPayload, _ now: Int64, _ node: UInt64) throws(AlgorithmError) -> HlcTimestampPayload {
        let seen: Int64 = prev.wallTime > msg.wallTime ? prev.wallTime : msg.wallTime
        var next: HlcTimestampPayload = HlcTimestampPayload(wallTime: now > seen ? now : seen, counter: 0, nodeId: node)
        if next.wallTime == prev.wallTime && next.wallTime == msg.wallTime {
            next.counter = (try Checked.add(prev.counter > msg.counter ? prev.counter : msg.counter, 1))
        } else {
            if next.wallTime == prev.wallTime {
                next.counter = (try Checked.add(prev.counter, 1))
            } else {
                if next.wallTime == msg.wallTime {
                    next.counter = (try Checked.add(msg.counter, 1))
                }
            }
        }
        return next
    }
}

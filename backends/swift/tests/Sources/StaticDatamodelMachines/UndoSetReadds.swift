// SCE-GENERATED — DO NOT EDIT
// source-hash: ca826033e63ba3fd01d06de86a863902c219ea888b5168cc0db7addb3a367350
// source: sce:std/merge/undo_set_readds.scxml
// SCE-MAP: undo_set_readds.scxml:23 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `UndoSetReadds`, a file of the
// module that calls it: a call is qualified by the enum
// (`UndoSetReadds.undoSetReadds(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_UndoSetReadds_ca826033e63ba3fd {}

public enum UndoSetReadds {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0xca826033e63ba3fd

    public static func undoSetReadds(_ batchTombstones: [OrsetEntryPayload], _ live: [OrsetEntryPayload]) throws(AlgorithmError) -> [UInt64] {
        if !(batchTombstones.count <= 256) {
            throw AlgorithmError.precondition
        }
        var out: [UInt64] = []
        out.reserveCapacity(256)
        for t in batchTombstones {
            var held: Bool = false
            for l in live {
                if l.element == t.element {
                    held = true
                }
            }
            var listed: Bool = false
            var i: UInt32 = 0
            while i < UInt32(truncatingIfNeeded: out.count) {
                if (try Checked.at(out, i)) == t.element {
                    listed = true
                }
                i = (try Checked.add(i, 1))
            }
            if !held && !listed {
                out.append(t.element)
            }
        }
        return out
    }
}

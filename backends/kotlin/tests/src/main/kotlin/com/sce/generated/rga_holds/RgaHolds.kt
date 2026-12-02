// SCE-GENERATED — DO NOT EDIT
// source-hash: 838c899db5708c0e2d2504fe81af92ed2fc772239976321217260b01890a5853
// source: sce:std/merge/rga_holds.scxml
// SCE-MAP: rga_holds.scxml:15 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.rga_holds`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.rga_holds

import com.sce.generated.rga_node.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x838c899db5708c0euL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_838c899db5708c0e: ULong = 0x838c899db5708c0euL

fun rgaHolds(nodes: List<RgaNodePayload>, key: ULong): Boolean {
    var found: Boolean = false
    for (n in nodes) {
        if (n.key == key) {
            found = true
        }
    }
    return found
}

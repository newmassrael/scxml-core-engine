// SCE-GENERATED — DO NOT EDIT
// source-hash: 995aa9af16119aad2413608ffca7e4c3a15245ed15530d1557b2e45d41afce9d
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
const val SCE_DOCUMENT_DIGEST: ULong = 0x995aa9af16119aaduL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_995aa9af16119aad: ULong = 0x995aa9af16119aaduL

fun rgaHolds(nodes: List<RgaNodePayload>, key: ULong): Boolean {
    var found: Boolean = false
    for (n in nodes) {
        if (n.key == key) {
            found = true
        }
    }
    return found
}

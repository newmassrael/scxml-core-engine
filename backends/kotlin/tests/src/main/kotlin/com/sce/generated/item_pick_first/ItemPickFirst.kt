// SCE-GENERATED — DO NOT EDIT
// source-hash: 955e16b263fba8189583f43bbd492cc15d2e3a617cfe9c64d08a2da1b4f5de3f
// source: algorithm_item_pick_first.scxml
// SCE-MAP: algorithm_item_pick_first.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.item_pick_first`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.item_pick_first

import com.sce.generated.schema_item_pick.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x955e16b263fba818uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_955e16b263fba818: ULong = 0x955e16b263fba818uL

fun itemPickFirst(items: List<SchemaItemPickPayload>, least: Int): SchemaItemPickPayload? {
    var found: SchemaItemPickPayload? = null
    for (it in items) {
        if (found == null && it.count >= least) {
            found = it
        }
    }
    return found
}

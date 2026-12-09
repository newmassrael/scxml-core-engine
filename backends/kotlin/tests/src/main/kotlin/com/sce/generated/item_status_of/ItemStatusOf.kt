// SCE-GENERATED — DO NOT EDIT
// source-hash: 8051929639a7566702fc970e1bf3248b3c0f3b17bc4c8863142758cc10771af6
// source: algorithm_item_status_of.scxml
// SCE-MAP: algorithm_item_status_of.scxml:9 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.item_status_of`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.item_status_of

import com.sce.generated.schema_item.*
import com.sce.generated.enum_item_status.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x8051929639a75667uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_8051929639a75667: ULong = 0x8051929639a75667uL

fun itemStatusOf(items: List<SchemaItemPayload>, id: UInt): EnumItemStatus {
    var found: EnumItemStatus = EnumItemStatus.OPEN
    for (e in items) {
        if (e.id == id) {
            found = e.status
        }
    }
    return found
}

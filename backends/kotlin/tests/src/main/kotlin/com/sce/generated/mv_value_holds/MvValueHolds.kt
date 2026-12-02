// SCE-GENERATED — DO NOT EDIT
// source-hash: d139efb45351acfb5bdcfc11b51988976c69dea447aeeb3f94896d79c1ce8a34
// source: sce:std/merge/mv_value_holds.scxml
// SCE-MAP: mv_value_holds.scxml:13 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.mv_value_holds`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.mv_value_holds

import com.sce.generated.mv_value.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xd139efb45351acfbuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_d139efb45351acfb: ULong = 0xd139efb45351acfbuL

fun mvValueHolds(values: List<MvValuePayload>, probe: MvValuePayload): Boolean {
    var found: Boolean = false
    for (v in values) {
        if (v.id == probe.id && v.field == probe.field && v.wallTime == probe.wallTime && v.counter == probe.counter && v.nodeId == probe.nodeId) {
            found = true
        }
    }
    return found
}

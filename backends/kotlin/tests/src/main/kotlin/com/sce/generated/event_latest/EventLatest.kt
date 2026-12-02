// SCE-GENERATED — DO NOT EDIT
// source-hash: 0e353a5de660b6ba8ffb94ccb0bee588ba57d684cd863696945ccb7706e808d8
// source: event_latest.scxml
// SCE-MAP: event_latest.scxml:10 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: none
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.event_latest`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.event_latest

import com.sce.generated.mv_value.*
import com.sce.generated.event_later.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x0e353a5de660b6bauL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_0e353a5de660b6ba: ULong = 0x0e353a5de660b6bauL

fun eventLatest(values: List<MvValuePayload>, id: ULong, field: ULong, none: Long): Long {
    var found: Boolean = false
    var bestWall: Long = 0
    var bestCounter: UInt = 0.toUInt()
    var bestNode: ULong = 0.toULong()
    var best: Long = none
    for (v in values) {
        if (v.id == id && v.field == field && (!found || eventLater(v.wallTime, v.counter, v.nodeId, bestWall, bestCounter, bestNode))) {
            found = true
            bestWall = v.wallTime
            bestCounter = v.counter
            bestNode = v.nodeId
            best = v.value
        }
    }
    return best
}

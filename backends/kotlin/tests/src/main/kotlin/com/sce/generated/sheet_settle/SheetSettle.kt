// SCE-GENERATED — DO NOT EDIT
// source-hash: 37a3c17174863523717017462b82717ab7f01d0c8ad200b0aa517d9f07194c76
// source: sce:std/merge/sheet_settle.scxml
// SCE-MAP: sheet_settle.scxml:69 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.sheet_settle`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.sheet_settle

import com.sce.forge.runtime.SceListBuf
import com.sce.generated.lww_cell.*
import com.sce.generated.rga_node.*
import com.sce.generated.rga_gone.*
import com.sce.generated.sheet_value.*
import com.sce.generated.sheet_apply.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0x37a3c17174863523uL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_37a3c17174863523: ULong = 0x37a3c17174863523uL

fun sheetSettle(cells: List<LwwCellPayload>, rows: List<RgaNodePayload>, gone: List<RgaGonePayload>, cols: List<RgaNodePayload>, goneCols: List<RgaGonePayload>): com.sce.forge.runtime.AlgorithmResult<LongArray> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val rowAt = SceListBuf(256)
        val colAt = SceListBuf(256)
        val hidden = SceListBuf(256)
        for (q in cells) {
            var qr: Long = 0
            var qc: Long = 0
            var qs: Long = 0
            for (rq in rows) {
                qs = com.sce.forge.runtime.SceChecked.add(qs, 1)
                if (rq.key == q.row) {
                    qr = qs
                }
            }
            qs = 0
            for (cq in cols) {
                qs = com.sce.forge.runtime.SceChecked.add(qs, 1)
                if (cq.key == q.col) {
                    qc = qs
                }
            }
            var qgone: Boolean = false
            for (gq in gone) {
                if (gq.key == q.row) {
                    qgone = true
                }
            }
            for (hq in goneCols) {
                if (hq.key == q.col) {
                    qgone = true
                }
            }
            rowAt.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(rowAt.size, 256, qr))
            colAt.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(colAt.size, 256, qc))
            hidden.add(com.sce.forge.runtime.SceChecked.roomFor<Boolean>(hidden.size, 256, qgone))
        }
        val opOf = SceListBuf(256)
        val litA = SceListBuf(256)
        val litB = SceListBuf(256)
        val readA = SceListBuf(256)
        val readB = SceListBuf(256)
        val fixed = SceListBuf(256)
        val need0 = SceListBuf(256)
        val need1 = SceListBuf(256)
        val need2 = SceListBuf(256)
        val need3 = SceListBuf(256)
        for (c in cells) {
            var w0: ULong = 0.toULong()
            var w1: ULong = 0.toULong()
            var w2: ULong = 0.toULong()
            var w3: ULong = 0.toULong()
            var sides: Long = if (c.op >= 1.toUByte() && c.op <= 5.toUByte()) if (c.op == 1.toUByte()) 1L else 2L else 0L
            var holdA: Long = if (sides >= 1 && c.aRef) -1L else -2L
            var holdB: Long = if (sides >= 2 && c.bRef) -1L else -2L
            var fault: UByte = if (c.op > 6.toUByte()) 5.toUByte() else 0.toUByte()
            if (sides > 0) {
                if (holdA == (-1).toLong() || holdB == (-1).toLong()) {
                    var j: Long = 0
                    for (probe in cells) {
                        if (holdA == (-1).toLong() && probe.row == c.aRow && probe.col == c.aCol) {
                            holdA = j
                        }
                        if (holdB == (-1).toLong() && probe.row == c.bRow && probe.col == c.bCol) {
                            holdB = j
                        }
                        j = com.sce.forge.runtime.SceChecked.add(j, 1)
                    }
                }
                var side: Long = 0
                while (side < 2) {
                    var hold: Long = if (side == 0L) holdA else holdB
                    if (hold >= 0) {
                        var holdBit: ULong = 1uL shl (hold % 64).toInt()
                        if (hold < 64) {
                            w0 = w0 or holdBit
                        } else {
                            if (hold < 128) {
                                w1 = w1 or holdBit
                            } else {
                                if (hold < 192) {
                                    w2 = w2 or holdBit
                                } else {
                                    w3 = w3 or holdBit
                                }
                            }
                        }
                    }
                    side = side + 1
                }
            } else {
                if (c.op == 6.toUByte()) {
                    var ra: Long = 0
                    var rb: Long = 0
                    var ca: Long = 0
                    var cb: Long = 0
                    var spin: Long = 0
                    for (rw in rows) {
                        spin = com.sce.forge.runtime.SceChecked.add(spin, 1)
                        if (rw.key == c.aRow) {
                            ra = spin
                        }
                        if (rw.key == c.bRow) {
                            rb = spin
                        }
                    }
                    spin = 0
                    for (cl in cols) {
                        spin = com.sce.forge.runtime.SceChecked.add(spin, 1)
                        if (cl.key == c.aCol) {
                            ca = spin
                        }
                        if (cl.key == c.bCol) {
                            cb = spin
                        }
                    }
                    if (!c.aRef || !c.bRef || ra == 0L || rb == 0L || ca == 0L || cb == 0L) {
                        fault = 4.toUByte()
                    } else {
                        var rowLow: Long = if (ra < rb) ra else rb
                        var rowHigh: Long = if (ra < rb) rb else ra
                        var colLow: Long = if (ca < cb) ca else cb
                        var colHigh: Long = if (ca < cb) cb else ca
                        var t: Long = 0
                        for (sceAt_tr in 0 until rowAt.size) {
                            val tr = rowAt.getLong(sceAt_tr)
                            if (tr >= rowLow && tr <= rowHigh && colAt.getLong(com.sce.forge.runtime.SceChecked.index(t.toLong(), colAt.size)) >= colLow && colAt.getLong(com.sce.forge.runtime.SceChecked.index(t.toLong(), colAt.size)) <= colHigh && !hidden.getBoolean(com.sce.forge.runtime.SceChecked.index(t.toLong(), hidden.size))) {
                                var takenBit: ULong = com.sce.forge.runtime.SceChecked.shl(1uL, t % 64)
                                if (t < 64) {
                                    w0 = w0 or takenBit
                                } else {
                                    if (t < 128) {
                                        w1 = w1 or takenBit
                                    } else {
                                        if (t < 192) {
                                            w2 = w2 or takenBit
                                        } else {
                                            w3 = w3 or takenBit
                                        }
                                    }
                                }
                            }
                            t = com.sce.forge.runtime.SceChecked.add(t, 1)
                        }
                    }
                }
            }
            opOf.add(com.sce.forge.runtime.SceChecked.roomFor<UByte>(opOf.size, 256, c.op))
            litA.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(litA.size, 256, if (c.op == 0.toUByte()) c.value else c.aVal))
            litB.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(litB.size, 256, c.bVal))
            readA.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(readA.size, 256, holdA))
            readB.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(readB.size, 256, holdB))
            fixed.add(com.sce.forge.runtime.SceChecked.roomFor<UByte>(fixed.size, 256, fault))
            need0.add(com.sce.forge.runtime.SceChecked.roomFor<ULong>(need0.size, 256, w0))
            need1.add(com.sce.forge.runtime.SceChecked.roomFor<ULong>(need1.size, 256, w1))
            need2.add(com.sce.forge.runtime.SceChecked.roomFor<ULong>(need2.size, 256, w2))
            need3.add(com.sce.forge.runtime.SceChecked.roomFor<ULong>(need3.size, 256, w3))
        }
        var done0: ULong = 0.toULong()
        var done1: ULong = 0.toULong()
        var done2: ULong = 0.toULong()
        var done3: ULong = 0.toULong()
        val order = SceListBuf(256)
        var moving: Boolean = true
        var passes: Long = 0
        while (moving && passes <= cells.size.toLong()) {
            moving = false
            passes = passes + 1
            var at: Long = 0
            for (sceAt_n0 in 0 until need0.size) {
                val n0 = need0.getULong(sceAt_n0)
                var own: ULong = com.sce.forge.runtime.SceChecked.shl(1uL, at % 64)
                var mine: ULong = if (at < 64) done0 else if (at < 128) done1 else if (at < 192) done2 else done3
                if (mine and own == 0.toULong() && n0 and done0 == n0 && need1.getULong(com.sce.forge.runtime.SceChecked.index(at.toLong(), need1.size)) and done1 == need1.getULong(com.sce.forge.runtime.SceChecked.index(at.toLong(), need1.size)) && need2.getULong(com.sce.forge.runtime.SceChecked.index(at.toLong(), need2.size)) and done2 == need2.getULong(com.sce.forge.runtime.SceChecked.index(at.toLong(), need2.size)) && need3.getULong(com.sce.forge.runtime.SceChecked.index(at.toLong(), need3.size)) and done3 == need3.getULong(com.sce.forge.runtime.SceChecked.index(at.toLong(), need3.size))) {
                    order.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(order.size, 256, at))
                    if (at < 64) {
                        done0 = done0 or own
                    } else {
                        if (at < 128) {
                            done1 = done1 or own
                        } else {
                            if (at < 192) {
                                done2 = done2 or own
                            } else {
                                done3 = done3 or own
                            }
                        }
                    }
                    moving = true
                }
                at = com.sce.forge.runtime.SceChecked.add(at, 1)
            }
        }
        val trail = SceListBuf(768)
        var top: Long = 9223372036854775807
        var bottom: Long = -top - 1
        for (sceAt_k in 0 until order.size) {
            val k = order.getLong(sceAt_k)
            var kop: UByte = opOf.getUByte(com.sce.forge.runtime.SceChecked.index(k.toLong(), opOf.size))
            var ka: Long = readA.getLong(com.sce.forge.runtime.SceChecked.index(k.toLong(), readA.size))
            var kb: Long = readB.getLong(com.sce.forge.runtime.SceChecked.index(k.toLong(), readB.size))
            var va: Long = if (ka == (-2).toLong()) litA.getLong(com.sce.forge.runtime.SceChecked.index(k.toLong(), litA.size)) else 0
            var fa: Long = 0
            var vb: Long = if (kb == (-2).toLong()) litB.getLong(com.sce.forge.runtime.SceChecked.index(k.toLong(), litB.size)) else 0
            var fb: Long = 0
            var f: Long = fixed.getUByte(com.sce.forge.runtime.SceChecked.index(k.toLong(), fixed.size)).toLong()
            var v: Long = 0
            var summing: Boolean = kop == 6.toUByte() && f == 0L
            var m0: ULong = need0.getULong(com.sce.forge.runtime.SceChecked.index(k.toLong(), need0.size))
            var m1: ULong = need1.getULong(com.sce.forge.runtime.SceChecked.index(k.toLong(), need1.size))
            var m2: ULong = need2.getULong(com.sce.forge.runtime.SceChecked.index(k.toLong(), need2.size))
            var m3: ULong = need3.getULong(com.sce.forge.runtime.SceChecked.index(k.toLong(), need3.size))
            var above: Long = 0
            var below: Long = 0
            var spilled: Boolean = false
            var worst: Long = 0
            if (summing) {
                var w: Long = 0
                while (w < trail.size.toLong()) {
                    var held: Long = trail.getLong(w.toInt())
                    var hv: Long = trail.getLong(com.sce.forge.runtime.SceChecked.index((w + 1).toLong(), trail.size))
                    var hf: Long = trail.getLong(com.sce.forge.runtime.SceChecked.index((w + 2).toLong(), trail.size))
                    var word: ULong = if (held < 64) m0 else if (held < 128) m1 else if (held < 192) m2 else m3
                    if (word and com.sce.forge.runtime.SceChecked.shl(1uL, held % 64) != 0.toULong()) {
                        if (hf != 0L) {
                            worst = if (worst == 0L) hf else if (hf < worst) hf else worst
                        } else {
                            if (hv > 0) {
                                if (above > top - hv) {
                                    spilled = true
                                } else {
                                    above = com.sce.forge.runtime.SceChecked.add(above, hv)
                                }
                            } else {
                                if (hv < 0) {
                                    if (below < bottom - hv) {
                                        spilled = true
                                    } else {
                                        below = com.sce.forge.runtime.SceChecked.add(below, hv)
                                    }
                                }
                            }
                        }
                    }
                    w = w + 3
                }
            } else {
                var u: Long = 0
                while (u < trail.size.toLong()) {
                    var took: Long = trail.getLong(u.toInt())
                    if (took == ka) {
                        va = trail.getLong(com.sce.forge.runtime.SceChecked.index((u + 1).toLong(), trail.size))
                        fa = trail.getLong(com.sce.forge.runtime.SceChecked.index((u + 2).toLong(), trail.size))
                    }
                    if (took == kb) {
                        vb = trail.getLong(com.sce.forge.runtime.SceChecked.index((u + 1).toLong(), trail.size))
                        fb = trail.getLong(com.sce.forge.runtime.SceChecked.index((u + 2).toLong(), trail.size))
                    }
                    u = u + 3
                }
            }
            if (kop == 0.toUByte()) {
                v = litA.getLong(com.sce.forge.runtime.SceChecked.index(k.toLong(), litA.size))
            }
            if (kop == 1.toUByte()) {
                v = va
                f = fa
            }
            if (kop >= 2.toUByte() && kop <= 5.toUByte()) {
                if (fa != 0L || fb != 0L) {
                    f = if (fa == 0L) fb else if (fb == 0L) fa else if (fa < fb) fa else fb
                } else {
                    var applied: SheetValuePayload = com.sce.forge.runtime.SceChecked.take(sheetApply(kop, va, vb))
                    v = applied.value
                    f = applied.fault.toLong()
                }
            }
            if (summing) {
                if (worst != 0L) {
                    f = worst
                } else {
                    if (spilled) {
                        f = 3
                    } else {
                        v = above + below
                    }
                }
            }
            trail.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(trail.size, 768, k))
            trail.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(trail.size, 768, v))
            trail.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(trail.size, 768, f))
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(trail.toLongArray())
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}

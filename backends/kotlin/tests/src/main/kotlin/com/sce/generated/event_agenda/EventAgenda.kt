// SCE-GENERATED — DO NOT EDIT
// source-hash: c78f2590bc23ad5cbf13e0a4af1496945046e61e1cb2ed601954d5f85109cef3
// source: event_agenda.scxml
// SCE-MAP: event_agenda.scxml:73 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `com.sce.generated.event_agenda`, no instance
// state. `bytes` parameters lower to `ByteArray` (RFC §synth-5-J-5 emitter
// table). Iteration over `ByteArray` yields signed `Byte`, so the
// foreach lowering inserts a `Byte → UByte` reinterpretation per
// iteration to match the SCXML type-ctx contract that
// `<sce:foreach item>` is `uint8`.

package com.sce.generated.event_agenda

import com.sce.forge.runtime.SceListBuf
import com.sce.generated.mv_value.*
import com.sce.generated.event_occurrence.*
import com.sce.generated.event_schedule.*
import com.sce.generated.event_later.*
import com.sce.generated.event_selects.*

/** The digest of the document this unit is generated from (docs/adr/0174): a unit that names this one by its path is held to it. */
const val SCE_DOCUMENT_DIGEST: ULong = 0xc78f2590bc23ad5cuL
/** The digest again, by name (docs/adr/0174): Kotlin compares no two constants as it compiles, so a unit that names this one by its path imports this name, which a unit of another revision of the document does not declare. */
const val SCE_DOCUMENT_DIGEST_c78f2590bc23ad5c: ULong = 0xc78f2590bc23ad5cuL

fun eventAgenda(s: EventSchedulePayload, values: List<MvValuePayload>, id: ULong, windowStart: Long, windowEnd: Long, skip: UInt): com.sce.forge.runtime.AlgorithmResult<List<EventOccurrencePayload>> {
    // SCE_FORGE.md §3.4.1: a checked operation throws its failure, and this
    // boundary hands it to the caller as a value — never as an exception.
    try {
        val out = ArrayList<EventOccurrencePayload>(64)
        var emitted: Long = 0
        var day: Long = 86400000
        var skipped: Long = skip.toLong()
        var startAt: Long = s.start
        var freq: Long = s.freq
        if (startAt >= 0 && s.gone != 1L && freq >= 0 && freq <= 4 && windowEnd > windowStart && windowEnd > 0) {
            var every: Long = if (s.interval < 1) 1 else s.interval
            var length: Long = s.length
            var count: Long = s.count
            var until: Long = s.until
            var hasSP: Boolean = s.spPos or s.spNeg != 0L
            var timeOfDay: Long = startAt % day
            var startDay: Long = (startAt - timeOfDay) / day
            var endDay: Long = (com.sce.forge.runtime.SceChecked.add(windowEnd, day) - 1) / day
            var startWeekday: Long = (startDay % 7 + 11) % 7
            var wkst0: Long = s.wkst
            var wkst: Long = if (wkst0 >= 0 && wkst0 <= 6) wkst0 else 1
            var week0Start: Long = startDay - (startWeekday - wkst + 7) % 7
            var z: Long = startDay + 719468
            var era: Long = z / 146097
            var doe: Long = z - era * 146097
            var yoe: Long = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365
            var doy: Long = doe - (365 * yoe + yoe / 4 - yoe / 100)
            var mp: Long = (5 * doy + 2) / 153
            var m0: Long = if (mp < 10) mp + 3 else mp - 9
            var y0: Long = if (m0 <= 2) yoe + era * 400 + 1 else yoe + era * 400
            var months0: Long = y0 * 12 + m0 - 1
            val leftDays = SceListBuf(512)
            val leftOut = SceListBuf(512)
            val leftTwice = SceListBuf(512)
            var leftCount: UInt = 0.toUInt()
            for (ev in values) {
                if (ev.id == id && ev.field >= 64.toULong() && ev.field < 65536.toULong()) {
                    leftCount = com.sce.forge.runtime.SceChecked.add(leftCount, 1.toUInt())
                }
            }
            var leftStarted: Boolean = false
            var leftLast: ULong = 0.toULong()
            while (leftCount > 0.toUInt()) {
                leftCount = leftCount - 1.toUInt()
                var leftChosen: Boolean = false
                var leftBest: ULong = 0.toULong()
                for (ew in values) {
                    if (ew.id == id && ew.field >= 64.toULong() && ew.field < 65536.toULong() && (!leftStarted || ew.field > leftLast) && (!leftChosen || ew.field < leftBest)) {
                        leftChosen = true
                        leftBest = ew.field
                    }
                }
                if (leftChosen) {
                    var xfound: Boolean = false
                    var xheld: Long = 0
                    var xw: Long = 0
                    var xc: UInt = 0.toUInt()
                    var xn: ULong = 0.toULong()
                    var xv: Long = 0
                    for (wx in values) {
                        if (wx.id == id && wx.field == leftBest) {
                            xheld = com.sce.forge.runtime.SceChecked.add(xheld, 1)
                            if (!xfound || eventLater(wx.wallTime, wx.counter, wx.nodeId, xw, xc, xn)) {
                                xfound = true
                                xw = wx.wallTime
                                xc = wx.counter
                                xn = wx.nodeId
                                xv = wx.value
                            }
                        }
                    }
                    leftDays.add(com.sce.forge.runtime.SceChecked.roomFor<Long>(leftDays.size, 512, com.sce.forge.runtime.SceChecked.narrowToLong(com.sce.forge.runtime.SceChecked.sub(leftBest, 64.toULong()))))
                    leftOut.add(com.sce.forge.runtime.SceChecked.roomFor<Boolean>(leftOut.size, 512, xfound && xv == 1L))
                    leftTwice.add(com.sce.forge.runtime.SceChecked.roomFor<Boolean>(leftTwice.size, 512, xheld > 1))
                    leftStarted = true
                    leftLast = leftBest
                } else {
                    leftCount = 0.toUInt()
                }
            }
            var p: Long = 0
            var nth: Long = 0
            var going: Boolean = true
            while (going) {
                var ps: Long = startDay
                var plen: Long = 1
                if (freq == 1L) {
                    ps = com.sce.forge.runtime.SceChecked.add(startDay, com.sce.forge.runtime.SceChecked.mul(p, every))
                }
                if (freq == 2L) {
                    ps = com.sce.forge.runtime.SceChecked.add(week0Start, com.sce.forge.runtime.SceChecked.mul(com.sce.forge.runtime.SceChecked.mul(p, every), 7))
                    plen = 7
                }
                if (freq == 3L || freq == 4L) {
                    var pty: Long = if (freq == 3L) com.sce.forge.runtime.SceChecked.add(months0, com.sce.forge.runtime.SceChecked.mul(p, every)) / 12 else com.sce.forge.runtime.SceChecked.add(y0, com.sce.forge.runtime.SceChecked.mul(p, every))
                    var ptm: Long = if (freq == 3L) com.sce.forge.runtime.SceChecked.add(months0, com.sce.forge.runtime.SceChecked.mul(p, every)) % 12 + 1 else 1
                    var pleap: Boolean = pty % 4 == 0L && pty % 100 != 0L || pty % 400 == 0L
                    var pcy: Long = if (ptm <= 2) com.sce.forge.runtime.SceChecked.sub(pty, 1) else pty
                    var pcera: Long = pcy / 400
                    var pcyoe: Long = com.sce.forge.runtime.SceChecked.sub(pcy, pcera * 400)
                    var pcmp: Long = if (ptm > 2) ptm - 3 else ptm + 9
                    var pcdoy: Long = (153 * pcmp + 2) / 5
                    ps = com.sce.forge.runtime.SceChecked.sub(com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.sub(com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.mul(pcera, 146097), com.sce.forge.runtime.SceChecked.mul(pcyoe, 365)), pcyoe / 4), pcyoe / 100), pcdoy), 719468)
                    plen = if (freq == 4L) if (pleap) 366L else 365L else if (ptm == 2L) if (pleap) 29L else 28L else if (ptm == 4L || ptm == 6L || ptm == 9L || ptm == 11L) 30L else 31L
                }
                if (ps >= endDay || until > 0 && com.sce.forge.runtime.SceChecked.mul(ps, day) > until) {
                    going = false
                } else {
                    var n: Long = 0
                    var k: Long = 0
                    while (k < plen) {
                        if (com.sce.forge.runtime.SceChecked.take(eventSelects(s, com.sce.forge.runtime.SceChecked.add(ps, k), startDay))) {
                            n = com.sce.forge.runtime.SceChecked.add(n, 1)
                        }
                        k = k + 1
                    }
                    var i: Long = 0
                    var rank: Long = 0
                    while (i < plen && going) {
                        var dd: Long = com.sce.forge.runtime.SceChecked.add(ps, i)
                        if (com.sce.forge.runtime.SceChecked.take(eventSelects(s, dd, startDay))) {
                            rank = com.sce.forge.runtime.SceChecked.add(rank, 1)
                            var keep: Boolean = true
                            if (hasSP) {
                                keep = rank <= 62 && com.sce.forge.runtime.SceChecked.shr(s.spPos, rank) and 1 == 1L || com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.sub(n, rank), 1) <= 62 && com.sce.forge.runtime.SceChecked.shr(s.spNeg, com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.sub(n, rank), 1)) and 1 == 1L
                            }
                            if (keep && dd >= startDay) {
                                var occStart: Long = com.sce.forge.runtime.SceChecked.add(com.sce.forge.runtime.SceChecked.mul(dd, day), timeOfDay)
                                var occEnd: Long = com.sce.forge.runtime.SceChecked.add(occStart, length)
                                if (occStart >= windowEnd || until > 0 && occStart > until) {
                                    going = false
                                } else {
                                    if (count > 0 && nth >= count) {
                                        going = false
                                    } else {
                                        if ((occEnd > windowStart || occStart >= windowStart) && emitted < 64 && nth >= skipped) {
                                            var excluded: Boolean = false
                                            var mark: UByte = com.sce.forge.runtime.SceChecked.narrowToUByte(s.flag)
                                            if (dd >= 0 && dd < 65472) {
                                                var lo: Long = 0
                                                var hi: Long = leftDays.size.toLong()
                                                while (lo < hi) {
                                                    var mid: Long = com.sce.forge.runtime.SceChecked.add(lo, hi) / 2
                                                    if (leftDays.getLong(com.sce.forge.runtime.SceChecked.index(mid.toLong(), leftDays.size)) < dd) {
                                                        lo = mid + 1
                                                    } else {
                                                        hi = mid
                                                    }
                                                }
                                                if (lo < leftDays.size.toLong()) {
                                                    if (leftDays.getLong(com.sce.forge.runtime.SceChecked.index(lo.toLong(), leftDays.size)) == dd) {
                                                        excluded = leftOut.getBoolean(com.sce.forge.runtime.SceChecked.index(lo.toLong(), leftOut.size))
                                                        if (leftTwice.getBoolean(com.sce.forge.runtime.SceChecked.index(lo.toLong(), leftTwice.size))) {
                                                            mark = 1.toUByte()
                                                        }
                                                    }
                                                }
                                            }
                                            if (!excluded) {
                                                var line = EventOccurrencePayload(id = id, start = occStart, end = occEnd, nth = com.sce.forge.runtime.SceChecked.narrowToUInt(nth), conflict = mark)
                                                out.add(com.sce.forge.runtime.SceChecked.roomFor<EventOccurrencePayload>(out.size, 64, line))
                                                emitted = emitted + 1
                                            }
                                        }
                                        nth = com.sce.forge.runtime.SceChecked.add(nth, 1)
                                    }
                                }
                            }
                        }
                        if (emitted >= 64) {
                            going = false
                        }
                        i = i + 1
                    }
                    if (freq == 0L) {
                        going = false
                    }
                }
                p = com.sce.forge.runtime.SceChecked.add(p, 1)
            }
        }
        return com.sce.forge.runtime.AlgorithmResult.Ok(out)
    } catch (failure: com.sce.forge.runtime.AlgorithmFailure) {
        return com.sce.forge.runtime.AlgorithmResult.Failed(failure.error)
    }
}

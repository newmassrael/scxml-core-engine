// SCE-GENERATED — DO NOT EDIT
// source-hash: 37a3c17174863523717017462b82717ab7f01d0c8ad200b0aa517d9f07194c76
// source: sce:std/merge/sheet_settle.scxml
// SCE-MAP: sheet_settle.scxml:69 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops, no instance
// state. A static function of the caseless enum `SheetSettle`, a file of the
// module that calls it: a call is qualified by the enum
// (`SheetSettle.sheetSettle(…)`), which a member of the calling type
// cannot hide as it would hide a free function of the same name.

import SceForgeRuntime

/// The digest of the document this unit is generated from again, by name (docs/adr/0174):
/// Swift compares no two constants as it compiles, so a unit of another module that names
/// this one by its path imports this type, which a unit of another revision of the document
/// does not declare.
public enum SceDocumentDigest_SheetSettle_37a3c17174863523 {}

public enum SheetSettle {
    /// The digest of the document this unit is generated from (docs/adr/0174): a unit
    /// that names this one by its path is held to it.
    public static let sceDocumentDigest: UInt64 = 0x37a3c17174863523

    public static func sheetSettle(_ cells: [LwwCellPayload], _ rows: [RgaNodePayload], _ gone: [RgaGonePayload], _ cols: [RgaNodePayload], _ goneCols: [RgaGonePayload]) throws(AlgorithmError) -> [Int64] {
        var rowAt: [Int64] = []
        rowAt.reserveCapacity(256)
        var colAt: [Int64] = []
        colAt.reserveCapacity(256)
        var hidden: [Bool] = []
        hidden.reserveCapacity(256)
        for q in cells {
            var qr: Int64 = 0
            var qc: Int64 = 0
            var qs: Int64 = 0
            for rq in rows {
                qs = (try Checked.add(qs, 1))
                if rq.key == q.row {
                    qr = qs
                }
            }
            qs = 0
            for cq in cols {
                qs = (try Checked.add(qs, 1))
                if cq.key == q.col {
                    qc = qs
                }
            }
            var qgone: Bool = false
            for gq in gone {
                if gq.key == q.row {
                    qgone = true
                }
            }
            for hq in goneCols {
                if hq.key == q.col {
                    qgone = true
                }
            }
            try Checked.append(&rowAt, 256, qr)
            try Checked.append(&colAt, 256, qc)
            try Checked.append(&hidden, 256, qgone)
        }
        var opOf: [UInt8] = []
        opOf.reserveCapacity(256)
        var litA: [Int64] = []
        litA.reserveCapacity(256)
        var litB: [Int64] = []
        litB.reserveCapacity(256)
        var readA: [Int64] = []
        readA.reserveCapacity(256)
        var readB: [Int64] = []
        readB.reserveCapacity(256)
        var fixed: [UInt8] = []
        fixed.reserveCapacity(256)
        var need0: [UInt64] = []
        need0.reserveCapacity(256)
        var need1: [UInt64] = []
        need1.reserveCapacity(256)
        var need2: [UInt64] = []
        need2.reserveCapacity(256)
        var need3: [UInt64] = []
        need3.reserveCapacity(256)
        for c in cells {
            var w0: UInt64 = 0
            var w1: UInt64 = 0
            var w2: UInt64 = 0
            var w3: UInt64 = 0
            let sides: Int64 = c.op >= 1 && c.op <= 5 ? c.op == 1 ? 1 : 2 : 0
            var holdA: Int64 = sides >= 1 && c.aRef ? -1 : -2
            var holdB: Int64 = sides >= 2 && c.bRef ? -1 : -2
            var fault: UInt8 = c.op > 6 ? 5 : 0
            if sides > 0 {
                if holdA == -1 || holdB == -1 {
                    var j: Int64 = 0
                    for probe in cells {
                        if holdA == -1 && probe.row == c.aRow && probe.col == c.aCol {
                            holdA = j
                        }
                        if holdB == -1 && probe.row == c.bRow && probe.col == c.bCol {
                            holdB = j
                        }
                        j = (try Checked.add(j, 1))
                    }
                }
                var side: Int64 = 0
                while side < 2 {
                    let hold: Int64 = side == 0 ? holdA : holdB
                    if hold >= 0 {
                        let holdBit: UInt64 = UInt64(1) << (hold % 64)
                        if hold < 64 {
                            w0 = w0 | holdBit
                        } else {
                            if hold < 128 {
                                w1 = w1 | holdBit
                            } else {
                                if hold < 192 {
                                    w2 = w2 | holdBit
                                } else {
                                    w3 = w3 | holdBit
                                }
                            }
                        }
                    }
                    side = side + 1
                }
            } else {
                if c.op == 6 {
                    var ra: Int64 = 0
                    var rb: Int64 = 0
                    var ca: Int64 = 0
                    var cb: Int64 = 0
                    var spin: Int64 = 0
                    for rw in rows {
                        spin = (try Checked.add(spin, 1))
                        if rw.key == c.aRow {
                            ra = spin
                        }
                        if rw.key == c.bRow {
                            rb = spin
                        }
                    }
                    spin = 0
                    for cl in cols {
                        spin = (try Checked.add(spin, 1))
                        if cl.key == c.aCol {
                            ca = spin
                        }
                        if cl.key == c.bCol {
                            cb = spin
                        }
                    }
                    if !c.aRef || !c.bRef || ra == 0 || rb == 0 || ca == 0 || cb == 0 {
                        fault = 4
                    } else {
                        let rowLow: Int64 = ra < rb ? ra : rb
                        let rowHigh: Int64 = ra < rb ? rb : ra
                        let colLow: Int64 = ca < cb ? ca : cb
                        let colHigh: Int64 = ca < cb ? cb : ca
                        var t: Int64 = 0
                        for tr in rowAt {
                            if (try Checked.and(try Checked.and(try Checked.and(tr >= rowLow && tr <= rowHigh, { () throws(AlgorithmError) -> Bool in (try Checked.at(colAt, t)) >= colLow }), { () throws(AlgorithmError) -> Bool in (try Checked.at(colAt, t)) <= colHigh }), { () throws(AlgorithmError) -> Bool in !(try Checked.at(hidden, t)) })) {
                                let takenBit: UInt64 = (try Checked.shl(UInt64(1), t % 64))
                                if t < 64 {
                                    w0 = w0 | takenBit
                                } else {
                                    if t < 128 {
                                        w1 = w1 | takenBit
                                    } else {
                                        if t < 192 {
                                            w2 = w2 | takenBit
                                        } else {
                                            w3 = w3 | takenBit
                                        }
                                    }
                                }
                            }
                            t = (try Checked.add(t, 1))
                        }
                    }
                }
            }
            try Checked.append(&opOf, 256, c.op)
            try Checked.append(&litA, 256, c.op == 0 ? c.value : c.aVal)
            try Checked.append(&litB, 256, c.bVal)
            try Checked.append(&readA, 256, holdA)
            try Checked.append(&readB, 256, holdB)
            try Checked.append(&fixed, 256, fault)
            try Checked.append(&need0, 256, w0)
            try Checked.append(&need1, 256, w1)
            try Checked.append(&need2, 256, w2)
            try Checked.append(&need3, 256, w3)
        }
        var done0: UInt64 = 0
        var done1: UInt64 = 0
        var done2: UInt64 = 0
        var done3: UInt64 = 0
        var order: [Int64] = []
        order.reserveCapacity(256)
        var moving: Bool = true
        var passes: Int64 = 0
        while moving && passes <= Int64(truncatingIfNeeded: cells.count) {
            moving = false
            passes = passes + 1
            var at: Int64 = 0
            for n0 in need0 {
                let own: UInt64 = (try Checked.shl(UInt64(1), at % 64))
                let mine: UInt64 = at < 64 ? done0 : at < 128 ? done1 : at < 192 ? done2 : done3
                if (try Checked.and(try Checked.and(try Checked.and(mine & own == 0 && n0 & done0 == n0, { () throws(AlgorithmError) -> Bool in (try Checked.at(need1, at)) & done1 == (try Checked.at(need1, at)) }), { () throws(AlgorithmError) -> Bool in (try Checked.at(need2, at)) & done2 == (try Checked.at(need2, at)) }), { () throws(AlgorithmError) -> Bool in (try Checked.at(need3, at)) & done3 == (try Checked.at(need3, at)) })) {
                    try Checked.append(&order, 256, at)
                    if at < 64 {
                        done0 = done0 | own
                    } else {
                        if at < 128 {
                            done1 = done1 | own
                        } else {
                            if at < 192 {
                                done2 = done2 | own
                            } else {
                                done3 = done3 | own
                            }
                        }
                    }
                    moving = true
                }
                at = (try Checked.add(at, 1))
            }
        }
        var trail: [Int64] = []
        trail.reserveCapacity(768)
        let top: Int64 = 9223372036854775807
        let bottom: Int64 = -top - 1
        for k in order {
            let kop: UInt8 = (try Checked.at(opOf, k))
            let ka: Int64 = (try Checked.at(readA, k))
            let kb: Int64 = (try Checked.at(readB, k))
            var va: Int64 = ka == -2 ? try Checked.at(litA, k) : 0
            var fa: Int64 = 0
            var vb: Int64 = kb == -2 ? try Checked.at(litB, k) : 0
            var fb: Int64 = 0
            var f: Int64 = Int64(try Checked.at(fixed, k))
            var v: Int64 = 0
            let summing: Bool = kop == 6 && f == 0
            let m0: UInt64 = (try Checked.at(need0, k))
            let m1: UInt64 = (try Checked.at(need1, k))
            let m2: UInt64 = (try Checked.at(need2, k))
            let m3: UInt64 = (try Checked.at(need3, k))
            var above: Int64 = 0
            var below: Int64 = 0
            var spilled: Bool = false
            var worst: Int64 = 0
            if summing {
                var w: Int64 = 0
                while w < Int64(truncatingIfNeeded: trail.count) {
                    let held: Int64 = trail[Int(w)]
                    let hv: Int64 = (try Checked.at(trail, w + 1))
                    let hf: Int64 = (try Checked.at(trail, w + 2))
                    let word: UInt64 = held < 64 ? m0 : held < 128 ? m1 : held < 192 ? m2 : m3
                    if word & (try Checked.shl(UInt64(1), held % 64)) != 0 {
                        if hf != 0 {
                            worst = worst == 0 ? hf : hf < worst ? hf : worst
                        } else {
                            if hv > 0 {
                                if above > top - hv {
                                    spilled = true
                                } else {
                                    above = (try Checked.add(above, hv))
                                }
                            } else {
                                if hv < 0 {
                                    if below < bottom - hv {
                                        spilled = true
                                    } else {
                                        below = (try Checked.add(below, hv))
                                    }
                                }
                            }
                        }
                    }
                    w = w + 3
                }
            } else {
                var u: Int64 = 0
                while u < Int64(truncatingIfNeeded: trail.count) {
                    let took: Int64 = trail[Int(u)]
                    if took == ka {
                        va = (try Checked.at(trail, u + 1))
                        fa = (try Checked.at(trail, u + 2))
                    }
                    if took == kb {
                        vb = (try Checked.at(trail, u + 1))
                        fb = (try Checked.at(trail, u + 2))
                    }
                    u = u + 3
                }
            }
            if kop == 0 {
                v = (try Checked.at(litA, k))
            }
            if kop == 1 {
                v = va
                f = fa
            }
            if kop >= 2 && kop <= 5 {
                if fa != 0 || fb != 0 {
                    f = fa == 0 ? fb : fb == 0 ? fa : fa < fb ? fa : fb
                } else {
                    let applied: SheetValuePayload = (try SheetApply.sheetApply(kop, va, vb))
                    v = applied.value
                    f = Int64(applied.fault)
                }
            }
            if summing {
                if worst != 0 {
                    f = worst
                } else {
                    if spilled {
                        f = 3
                    } else {
                        v = above + below
                    }
                }
            }
            try Checked.append(&trail, 768, k)
            try Checked.append(&trail, 768, v)
            try Checked.append(&trail, 768, f)
        }
        return trail
    }
}

// SCE-GENERATED — DO NOT EDIT
// source-hash: 37a3c17174863523717017462b82717ab7f01d0c8ad200b0aa517d9f07194c76
// source: sce:std/merge/sheet_settle.scxml
// SCE-MAP: sheet_settle.scxml:69 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `sheet_settle`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package sheet_settle

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
	sce_lww_cell "github.com/newmassrael/sce-go-tests/integration/static_datamodel/lww_cell"
	sce_rga_node "github.com/newmassrael/sce-go-tests/integration/static_datamodel/rga_node"
	sce_rga_gone "github.com/newmassrael/sce-go-tests/integration/static_datamodel/rga_gone"
	sce_sheet_value "github.com/newmassrael/sce-go-tests/integration/static_datamodel/sheet_value"
	sce_sheet_apply "github.com/newmassrael/sce-go-tests/integration/static_datamodel/sheet_apply"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x37a3c17174863523

func SheetSettle(cells []sce_lww_cell.LwwCellPayload, rows []sce_rga_node.RgaNodePayload, gone []sce_rga_gone.RgaGonePayload, cols []sce_rga_node.RgaNodePayload, goneCols []sce_rga_gone.RgaGonePayload) (sceValue []int64, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    rowAt := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    colAt := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    hidden := make([]bool, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, q := range cells {
        var qr int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var qc int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var qs int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        for _, rq := range rows {
            qs = scealgorithm.AddInt64(&sceFailure, qs, 1);
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if sceCond3 := rq.Key == q.Row; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                qr = qs;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
        qs = 0;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        for _, cq := range cols {
            qs = scealgorithm.AddInt64(&sceFailure, qs, 1);
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if sceCond3 := cq.Key == q.Col; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                qc = qs;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
        var qgone bool = false
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        for _, gq := range gone {
            if sceCond3 := gq.Key == q.Row; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                qgone = true;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
        for _, hq := range goneCols {
            if sceCond3 := hq.Key == q.Col; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                qgone = true;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
        rowAt = scealgorithm.Append(&sceFailure, rowAt, 256, int64(qr))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        colAt = scealgorithm.Append(&sceFailure, colAt, 256, int64(qc))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        hidden = scealgorithm.Append(&sceFailure, hidden, 256, bool(qgone))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    opOf := make([]uint8, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    litA := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    litB := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    readA := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    readB := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    fixed := make([]uint8, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    need0 := make([]uint64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    need1 := make([]uint64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    need2 := make([]uint64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    need3 := make([]uint64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, c := range cells {
        var w0 uint64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var w1 uint64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var w2 uint64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var w3 uint64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var sides int64 = func() int64 { if c.Op >= 1 && c.Op <= 5 { return func() int64 { if c.Op == 1 { return 1 }; return 2 }() }; return 0 }()
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var holdA int64 = func() int64 { if sides >= 1 && c.ARef { return -1 }; return -2 }()
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var holdB int64 = func() int64 { if sides >= 2 && c.BRef { return -1 }; return -2 }()
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var fault uint8 = func() uint8 { if c.Op > 6 { return 5 }; return 0 }()
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        if sceCond2 := sides > 0; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            if sceCond3 := holdA == -1 || holdB == -1; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                var j int64 = 0
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                for _, probe := range cells {
                    if sceCond5 := holdA == -1 && probe.Row == c.ARow && probe.Col == c.ACol; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        holdA = j;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                    if sceCond5 := holdB == -1 && probe.Row == c.BRow && probe.Col == c.BCol; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        holdB = j;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                    j = scealgorithm.AddInt64(&sceFailure, j, 1);
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                }
            }
            var side int64 = 0
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            for {
                sceCond3 := side < 2
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if !sceCond3 {
                    break
                }
                var hold int64 = func() int64 { if side == 0 { return holdA }; return holdB }()
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if sceCond4 := hold >= 0; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    var holdBit uint64 = uint64(1) << (hold % 64)
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    if sceCond5 := hold < 64; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        w0 = w0 | holdBit;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    } else {
                        if sceCond6 := hold < 128; sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        } else if sceCond6 {
                            w1 = w1 | holdBit;
                            if sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            }
                        } else {
                            if sceCond7 := hold < 192; sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            } else if sceCond7 {
                                w2 = w2 | holdBit;
                                if sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                }
                            } else {
                                w3 = w3 | holdBit;
                                if sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                }
                            }
                        }
                    }
                }
                side = side + 1;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        } else {
            if sceCond3 := c.Op == 6; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                var ra int64 = 0
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var rb int64 = 0
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var ca int64 = 0
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var cb int64 = 0
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var spin int64 = 0
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                for _, rw := range rows {
                    spin = scealgorithm.AddInt64(&sceFailure, spin, 1);
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    if sceCond5 := rw.Key == c.ARow; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        ra = spin;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                    if sceCond5 := rw.Key == c.BRow; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        rb = spin;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                }
                spin = 0;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                for _, cl := range cols {
                    spin = scealgorithm.AddInt64(&sceFailure, spin, 1);
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    if sceCond5 := cl.Key == c.ACol; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        ca = spin;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                    if sceCond5 := cl.Key == c.BCol; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        cb = spin;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                }
                if sceCond4 := !c.ARef || !c.BRef || ra == 0 || rb == 0 || ca == 0 || cb == 0; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    fault = 4;
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                } else {
                    var rowLow int64 = func() int64 { if ra < rb { return ra }; return rb }()
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    var rowHigh int64 = func() int64 { if ra < rb { return rb }; return ra }()
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    var colLow int64 = func() int64 { if ca < cb { return ca }; return cb }()
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    var colHigh int64 = func() int64 { if ca < cb { return cb }; return ca }()
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    var t int64 = 0
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    for _, tr := range rowAt {
                        if sceCond6 := tr >= rowLow && tr <= rowHigh && scealgorithm.At(&sceFailure, colAt[:], int64(t)) >= colLow && scealgorithm.At(&sceFailure, colAt[:], int64(t)) <= colHigh && !scealgorithm.At(&sceFailure, hidden[:], int64(t)); sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        } else if sceCond6 {
                            var takenBit uint64 = scealgorithm.ShlUint64(&sceFailure, uint64(1), int64(t % 64))
                            if sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            }
                            if sceCond7 := t < 64; sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            } else if sceCond7 {
                                w0 = w0 | takenBit;
                                if sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                }
                            } else {
                                if sceCond8 := t < 128; sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                } else if sceCond8 {
                                    w1 = w1 | takenBit;
                                    if sceFailure.Failed() {
                                        return sceValue, sceFailure.Err()
                                    }
                                } else {
                                    if sceCond9 := t < 192; sceFailure.Failed() {
                                        return sceValue, sceFailure.Err()
                                    } else if sceCond9 {
                                        w2 = w2 | takenBit;
                                        if sceFailure.Failed() {
                                            return sceValue, sceFailure.Err()
                                        }
                                    } else {
                                        w3 = w3 | takenBit;
                                        if sceFailure.Failed() {
                                            return sceValue, sceFailure.Err()
                                        }
                                    }
                                }
                            }
                        }
                        t = scealgorithm.AddInt64(&sceFailure, t, 1);
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    }
                }
            }
        }
        opOf = scealgorithm.Append(&sceFailure, opOf, 256, uint8(c.Op))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        litA = scealgorithm.Append(&sceFailure, litA, 256, int64(func() int64 { if c.Op == 0 { return c.Value }; return c.AVal }()))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        litB = scealgorithm.Append(&sceFailure, litB, 256, int64(c.BVal))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        readA = scealgorithm.Append(&sceFailure, readA, 256, int64(holdA))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        readB = scealgorithm.Append(&sceFailure, readB, 256, int64(holdB))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        fixed = scealgorithm.Append(&sceFailure, fixed, 256, uint8(fault))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        need0 = scealgorithm.Append(&sceFailure, need0, 256, uint64(w0))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        need1 = scealgorithm.Append(&sceFailure, need1, 256, uint64(w1))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        need2 = scealgorithm.Append(&sceFailure, need2, 256, uint64(w2))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        need3 = scealgorithm.Append(&sceFailure, need3, 256, uint64(w3))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    var done0 uint64 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var done1 uint64 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var done2 uint64 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var done3 uint64 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    order := make([]int64, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var moving bool = true
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var passes int64 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for {
        sceCond1 := moving && passes <= int64(len(cells))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        if !sceCond1 {
            break
        }
        moving = false;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        passes = passes + 1;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var at int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        for _, n0 := range need0 {
            var own uint64 = scealgorithm.ShlUint64(&sceFailure, uint64(1), int64(at % 64))
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            var mine uint64 = func() uint64 { if at < 64 { return done0 }; return func() uint64 { if at < 128 { return done1 }; return func() uint64 { if at < 192 { return done2 }; return done3 }() }() }()
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if sceCond3 := mine & own == 0 && n0 & done0 == n0 && scealgorithm.At(&sceFailure, need1[:], int64(at)) & done1 == scealgorithm.At(&sceFailure, need1[:], int64(at)) && scealgorithm.At(&sceFailure, need2[:], int64(at)) & done2 == scealgorithm.At(&sceFailure, need2[:], int64(at)) && scealgorithm.At(&sceFailure, need3[:], int64(at)) & done3 == scealgorithm.At(&sceFailure, need3[:], int64(at)); sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                order = scealgorithm.Append(&sceFailure, order, 256, int64(at))
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if sceCond4 := at < 64; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    done0 = done0 | own;
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                } else {
                    if sceCond5 := at < 128; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        done1 = done1 | own;
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    } else {
                        if sceCond6 := at < 192; sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        } else if sceCond6 {
                            done2 = done2 | own;
                            if sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            }
                        } else {
                            done3 = done3 | own;
                            if sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            }
                        }
                    }
                }
                moving = true;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
            at = scealgorithm.AddInt64(&sceFailure, at, 1);
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
    }
    trail := make([]int64, 0, 768)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var top int64 = 9223372036854775807
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var bottom int64 = -top - 1
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, k := range order {
        var kop uint8 = scealgorithm.At(&sceFailure, opOf[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var ka int64 = scealgorithm.At(&sceFailure, readA[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var kb int64 = scealgorithm.At(&sceFailure, readB[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var va int64 = func() int64 { if ka == -2 { return scealgorithm.At(&sceFailure, litA[:], int64(k)) }; return 0 }()
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var fa int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var vb int64 = func() int64 { if kb == -2 { return scealgorithm.At(&sceFailure, litB[:], int64(k)) }; return 0 }()
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var fb int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var f int64 = int64(scealgorithm.At(&sceFailure, fixed[:], int64(k)))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var v int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var summing bool = kop == 6 && f == 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var m0 uint64 = scealgorithm.At(&sceFailure, need0[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var m1 uint64 = scealgorithm.At(&sceFailure, need1[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var m2 uint64 = scealgorithm.At(&sceFailure, need2[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var m3 uint64 = scealgorithm.At(&sceFailure, need3[:], int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var above int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var below int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var spilled bool = false
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var worst int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        if sceCond2 := summing; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            var w int64 = 0
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            for {
                sceCond3 := w < int64(len(trail))
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if !sceCond3 {
                    break
                }
                var held int64 = trail[w]
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var hv int64 = scealgorithm.At(&sceFailure, trail[:], int64(w + 1))
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var hf int64 = scealgorithm.At(&sceFailure, trail[:], int64(w + 2))
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                var word uint64 = func() uint64 { if held < 64 { return m0 }; return func() uint64 { if held < 128 { return m1 }; return func() uint64 { if held < 192 { return m2 }; return m3 }() }() }()
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if sceCond4 := word & scealgorithm.ShlUint64(&sceFailure, uint64(1), int64(held % 64)) != 0; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    if sceCond5 := hf != 0; sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    } else if sceCond5 {
                        worst = func() int64 { if worst == 0 { return hf }; return func() int64 { if hf < worst { return hf }; return worst }() }();
                        if sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        }
                    } else {
                        if sceCond6 := hv > 0; sceFailure.Failed() {
                            return sceValue, sceFailure.Err()
                        } else if sceCond6 {
                            if sceCond7 := above > top - hv; sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            } else if sceCond7 {
                                spilled = true;
                                if sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                }
                            } else {
                                above = scealgorithm.AddInt64(&sceFailure, above, hv);
                                if sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                }
                            }
                        } else {
                            if sceCond7 := hv < 0; sceFailure.Failed() {
                                return sceValue, sceFailure.Err()
                            } else if sceCond7 {
                                if sceCond8 := below < bottom - hv; sceFailure.Failed() {
                                    return sceValue, sceFailure.Err()
                                } else if sceCond8 {
                                    spilled = true;
                                    if sceFailure.Failed() {
                                        return sceValue, sceFailure.Err()
                                    }
                                } else {
                                    below = scealgorithm.AddInt64(&sceFailure, below, hv);
                                    if sceFailure.Failed() {
                                        return sceValue, sceFailure.Err()
                                    }
                                }
                            }
                        }
                    }
                }
                w = w + 3;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        } else {
            var u int64 = 0
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            for {
                sceCond3 := u < int64(len(trail))
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if !sceCond3 {
                    break
                }
                var took int64 = trail[u]
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if sceCond4 := took == ka; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    va = scealgorithm.At(&sceFailure, trail[:], int64(u + 1));
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    fa = scealgorithm.At(&sceFailure, trail[:], int64(u + 2));
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                }
                if sceCond4 := took == kb; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    vb = scealgorithm.At(&sceFailure, trail[:], int64(u + 1));
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    fb = scealgorithm.At(&sceFailure, trail[:], int64(u + 2));
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                }
                u = u + 3;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
        if sceCond2 := kop == 0; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            v = scealgorithm.At(&sceFailure, litA[:], int64(k));
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        if sceCond2 := kop == 1; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            v = va;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            f = fa;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        if sceCond2 := kop >= 2 && kop <= 5; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            if sceCond3 := fa != 0 || fb != 0; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                f = func() int64 { if fa == 0 { return fb }; return func() int64 { if fb == 0 { return fa }; return func() int64 { if fa < fb { return fa }; return fb }() }() }();
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            } else {
                applied := scealgorithm.Take[sce_sheet_value.SheetValuePayload](&sceFailure)(sce_sheet_apply.SheetApply(kop, va, vb))
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                v = applied.Value;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                f = int64(applied.Fault);
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
        if sceCond2 := summing; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            if sceCond3 := worst != 0; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                f = worst;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            } else {
                if sceCond4 := spilled; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    f = 3;
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                } else {
                    v = above + below;
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                }
            }
        }
        trail = scealgorithm.Append(&sceFailure, trail, 768, int64(k))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        trail = scealgorithm.Append(&sceFailure, trail, 768, int64(v))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        trail = scealgorithm.Append(&sceFailure, trail, 768, int64(f))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    {
        var sceReturned []int64 = trail
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}

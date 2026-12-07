// SCE-MAP: algorithm_cobs_encode:46 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `algorithm_cobs_encode`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package algorithm_cobs_encode

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

func AlgorithmCobsEncode(data []byte) (sceValue []byte, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    var n uint32 = uint32(len(data))
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    out := make([]byte, 0, 32)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var p_ uint32 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var done bool = false
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for {
        sceCond1 := done == false
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        if !sceCond1 {
            break
        }
        var q uint32 = p_
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var run uint16 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        for {
            sceCond2 := q < n && run < 254 && scealgorithm.AtU(&sceFailure, data[:], uint64(q)) != 0
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if !sceCond2 {
                break
            }
            q = scealgorithm.AddUint32(&sceFailure, q, 1);
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            run = scealgorithm.AddUint16(&sceFailure, run, 1);
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        var code uint8 = scealgorithm.NarrowUint8FromUint(&sceFailure, uint64(scealgorithm.AddUint16(&sceFailure, run, 1)))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        out = append(out, byte(code))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        var k uint32 = p_
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        for {
            sceCond2 := k < q
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if !sceCond2 {
                break
            }
            out = append(out, byte(scealgorithm.AtU(&sceFailure, data[:], uint64(k))))
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            k = scealgorithm.AddUint32(&sceFailure, k, 1);
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        if sceCond2 := q >= n; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            done = true;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        } else {
            if sceCond3 := run < 254; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                p_ = scealgorithm.AddUint32(&sceFailure, q, 1);
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                if sceCond4 := p_ >= n; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    var last uint8 = 1
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    out = append(out, byte(last))
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    done = true;
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                }
            } else {
                p_ = q;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
    }
    {
        var sceReturned []byte = out
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}

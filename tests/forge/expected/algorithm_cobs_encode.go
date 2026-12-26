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
    // SCE_FORGE.md §3.4.1: each checked operation, and each text held to its
    // bound, records a failure here, and the statement around it returns it
    // before the next statement runs.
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
            sceCond2 := q < n && run < 254 && data[q] != 0
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if !sceCond2 {
                break
            }
            q = q + 1;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            run = run + 1;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        var code uint8 = uint8(run + 1)
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        out = scealgorithm.Append(&sceFailure, out, 32, byte(code))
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
            out = scealgorithm.Append(&sceFailure, out, 32, byte(data[k]))
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            k = k + 1;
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
                p_ = q + 1;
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
                    out = scealgorithm.Append(&sceFailure, out, 32, byte(last))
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

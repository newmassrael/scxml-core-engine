// SCE-GENERATED — DO NOT EDIT
// source-hash: 581134fd2ffef078241f039314004756317886354f614e98ca03fb826253a68d
// source: sce:std/time/utc_from_local.scxml
// SCE-MAP: utc_from_local.scxml:30 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `utc_from_local`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package utc_from_local

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x581134fd2ffef078

func UtcFromLocal(starts []int64, offsets []int32, local int64) (sceValue int64, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    if sceCond1 := !(len(starts) == len(offsets) && len(starts) > 0); sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        return sceValue, scealgorithm.Precondition
    }
    if sceCond1 := !(scealgorithm.SubInt64(&sceFailure, local, int64(offsets[0])) >= starts[0]); sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        return sceValue, scealgorithm.Precondition
    }
    var n uint32 = uint32(len(starts))
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var k uint32 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var before int64 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, start := range starts {
        if sceCond2 := k > 0; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            if sceCond3 := !(start > before); sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                return sceValue, scealgorithm.Precondition
            }
        }
        var u int64 = scealgorithm.SubInt64(&sceFailure, local, int64(scealgorithm.AtU(&sceFailure, offsets[:], uint64(k))))
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        if sceCond2 := u >= start && (scealgorithm.AddUint32(&sceFailure, k, 1) == n || u < scealgorithm.AtU(&sceFailure, starts[:], uint64(scealgorithm.AddUint32(&sceFailure, k, 1)))); sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            {
                var sceReturned int64 = u
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
                return sceReturned, nil
            }
        }
        before = start;
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        k = scealgorithm.AddUint32(&sceFailure, k, 1);
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    var g uint32 = 0
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, gapStart := range starts {
        if sceCond2 := g > 0; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            var early int64 = scealgorithm.SubInt64(&sceFailure, local, int64(scealgorithm.AtU(&sceFailure, offsets[:], uint64(g - 1))))
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if sceCond3 := early >= gapStart && scealgorithm.SubInt64(&sceFailure, local, int64(scealgorithm.AtU(&sceFailure, offsets[:], uint64(g)))) < gapStart; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                {
                    var sceReturned int64 = early
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    return sceReturned, nil
                }
            }
        }
        g = scealgorithm.AddUint32(&sceFailure, g, 1);
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    if sceCond1 := !(false); sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        return sceValue, scealgorithm.Precondition
    }
    {
        var sceReturned int64 = 0
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}

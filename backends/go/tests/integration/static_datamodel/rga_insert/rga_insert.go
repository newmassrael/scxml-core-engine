// SCE-GENERATED — DO NOT EDIT
// source-hash: 70ba1fcfd0abdc62482c6238342ca9a909600e9d554eaa1ea491ef979cff2bbe
// source: sce:std/merge/rga_insert.scxml
// SCE-MAP: rga_insert.scxml:25 :: _forge_body

// SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
// Runtime: sce_forge_runtime
// Do not edit — regenerate from the source SCXML file.
//
// RFC §synth-5-A: pure synchronous function with bounded loops. Free
// function in package `rga_insert`, no instance state. `bytes`
// parameters lower to `[]byte` (RFC §synth-5-J-5 emitter table).

package rga_insert

import (
	scealgorithm "github.com/newmassrael/sce-forge-runtime/algorithm"
	sce_rga_node "github.com/newmassrael/sce-go-tests/integration/static_datamodel/rga_node"
)

// SceDocumentDigest is the digest of the document this unit is generated from
// (docs/adr/0174): a unit that names this one by its path is held to it.
const SceDocumentDigest uint64 = 0x70ba1fcfd0abdc62

func RgaInsert(nodes []sce_rga_node.RgaNodePayload, node sce_rga_node.RgaNodePayload) (sceValue []sce_rga_node.RgaNodePayload, sceErr error) {
    // SCE_FORGE.md §3.4.1: each checked operation records a failure here, and
    // the statement around it returns it before the next statement runs.
    var sceFailure scealgorithm.Failure
    out := make([]sce_rga_node.RgaNodePayload, 0, 256)
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    var held bool = false
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, probe := range nodes {
        if sceCond2 := probe.Key == node.Key; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            held = true;
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
    }
    if sceCond1 := held; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        for _, same := range nodes {
            out = scealgorithm.Append(&sceFailure, out, 256, same)
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
        }
        {
            var sceReturned []sce_rga_node.RgaNodePayload = out
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            return sceReturned, nil
        }
    }
    var phase uint8 = func() uint8 { if node.After == 0 { return 1 }; return 0 }()
    if sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    }
    for _, n := range nodes {
        if sceCond2 := phase == 0; sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        } else if sceCond2 {
            out = scealgorithm.Append(&sceFailure, out, 256, n)
            if sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            }
            if sceCond3 := n.Key == node.After; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                phase = 1;
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        } else {
            if sceCond3 := phase == 1; sceFailure.Failed() {
                return sceValue, sceFailure.Err()
            } else if sceCond3 {
                if sceCond4 := n.Key > node.Key; sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                } else if sceCond4 {
                    out = scealgorithm.Append(&sceFailure, out, 256, n)
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                } else {
                    out = scealgorithm.Append(&sceFailure, out, 256, node)
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    out = scealgorithm.Append(&sceFailure, out, 256, n)
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                    phase = 2;
                    if sceFailure.Failed() {
                        return sceValue, sceFailure.Err()
                    }
                }
            } else {
                out = scealgorithm.Append(&sceFailure, out, 256, n)
                if sceFailure.Failed() {
                    return sceValue, sceFailure.Err()
                }
            }
        }
    }
    if sceCond1 := phase != 2; sceFailure.Failed() {
        return sceValue, sceFailure.Err()
    } else if sceCond1 {
        out = scealgorithm.Append(&sceFailure, out, 256, node)
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
    }
    {
        var sceReturned []sce_rga_node.RgaNodePayload = out
        if sceFailure.Failed() {
            return sceValue, sceFailure.Err()
        }
        return sceReturned, nil
    }
}

# SCE-MAP: algorithm_cobs_encode:46 :: _forge_body

# SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm")
# Runtime: sce_forge_runtime
# Do not edit — regenerate from the source SCXML file.
#
# RFC §synth-5-A: pure synchronous function with bounded loops. Free
# function, no instance state. `bytes` parameters lower to Python's
# native `bytes` (RFC §synth-5-J-5 emitter table); iteration over `bytes`
# yields `int` values 0..255, which line up with the SCXML type-ctx
# contract that `<sce:foreach item>` is `uint8`. Numeric arithmetic
# in Python is arbitrary-precision so unsigned-narrow truncation is
# the body author's responsibility (e.g. `crc & 0xFFFF`).
#
# SCE_FORGE.md §3.4.1: this algorithm declares may-fail. Each integer
# operation goes through `sce_algorithm`, which holds it to its declared
# width, and a failure raises `sce_algorithm.AlgorithmFailure` to the caller
# in place of a value.

from sce_forge_runtime import algorithm as sce_algorithm

def algorithm_cobs_encode(data: bytes) -> bytes:
    n: int = len(data)
    out = bytearray()
    p: int = 0
    done: bool = False
    while done == False:
        q: int = p
        run: int = 0
        while q < n and run < 254 and sce_algorithm.at(data, q) != 0:
            q = sce_algorithm.U32.add(q, 1)
            run = sce_algorithm.U16.add(run, 1)
        code: int = sce_algorithm.U8.narrow(sce_algorithm.U16.add(run, 1))
        out.append(code)
        k: int = p
        while k < q:
            out.append(sce_algorithm.at(data, k))
            k = sce_algorithm.U32.add(k, 1)
        if q >= n:
            done = True
        else:
            if run < 254:
                p = sce_algorithm.U32.add(q, 1)
                if p >= n:
                    last: int = 1
                    out.append(last)
                    done = True
            else:
                p = q
    return bytes(out)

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
# operation the build does not prove goes through `sce_algorithm`, which
# holds it to its declared width, and a failure raises
# `sce_algorithm.AlgorithmFailure` to the caller in place of a value.

from sce_forge_runtime import algorithm as sce_algorithm

def algorithm_cobs_encode(data: bytes) -> bytes:
    n: int = len(data)
    out = bytearray()
    p: int = 0
    done: bool = False
    while done == False:
        q: int = p
        run: int = 0
        while q < n and run < 254 and data[q] != 0:
            q = q + 1 & 0xFFFFFFFF
            run = run + 1 & 0xFFFF
        code: int = run + 1 & 0xFFFF & 0xFF
        sce_algorithm.append(out, 32, code)
        k: int = p
        while k < q:
            sce_algorithm.append(out, 32, data[k])
            k = k + 1 & 0xFFFFFFFF
        if q >= n:
            done = True
        else:
            if run < 254:
                p = q + 1 & 0xFFFFFFFF
                if p >= n:
                    last: int = 1
                    sce_algorithm.append(out, 32, last)
                    done = True
            else:
                p = q
    return bytes(out)

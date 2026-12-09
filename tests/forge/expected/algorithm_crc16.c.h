// SCE-MAP: algorithm_crc16:11 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="algorithm") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */
/* */
/* RFC §synth-5-A: free function with bounded loops, no allocs, no I/O. */
/* RFC §synth-5-J-5 emitter table: `static T <snake>(...)` with `bytes` */
/* lowered to the borrowed `sce_forge_bytes_view_t` (zero-copy). */

#ifndef SCE_C_GENERATED_ALGORITHM_CRC16_H
#define SCE_C_GENERATED_ALGORITHM_CRC16_H

#include <stdint.h>
#include <stdbool.h>
#include <stddef.h>
#include "sce/c/forge/bytes.h"  /* sce_forge_bytes_view_t */
static inline uint16_t algorithm_crc16(sce_forge_bytes_view_t data) {
    uint16_t crc = 0xFFFF;
    for (size_t __b_i = 0; __b_i < data.len; ++__b_i) {
        uint8_t b = data.data[__b_i];
        uint16_t hi = b;
        crc = crc ^ (uint16_t)(hi << 8);
        uint8_t i = 0;
        while (i < 8) {
            if ((crc & 0x8000) != 0) {
                crc = (uint16_t)(crc << 1) ^ 0x1021;
            } else {
                crc = (uint16_t)(crc << 1);
            }
            i = i + 1;
        }
    }
    return crc;
}

#endif  /* SCE_C_GENERATED_ALGORITHM_CRC16_H */

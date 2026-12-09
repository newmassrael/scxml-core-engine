/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The program of the `c11-mcu` gate's lent-map image (docs/adr/0110, D3, and
 * docs/adr/0154, D1 and D2): the generated algorithm `any_above`
 * (sce-build/tests/fixtures/static_datamodel/algorithm_any_above.scxml), which
 * reads a `map<uint32, uint64>` through the core every map begins with, lent a
 * map whose slots this program holds, as a host lends storage it sized at run
 * time: once over a run of slots and no index, and once over a run of slots and
 * a run of index cells. Each map is lent fewer slots than its bound, put to that
 * limit, read by the slot each entry is held in, written past a remove and lent
 * to the algorithm, so the code of both lent storages and of the slot reads is
 * in the image the gate weighs, and the run says they answer on the target what
 * `backends/c/tests/unit/forge_map_test.c` holds them to on the host.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include <sce/c/forge/map.h>

#include "any_above.h"
#include "sce_mcu_board.h"

/* The map type a caller of `any_above` keeps its table in: the bound 4, of
 * which each run below lends 3. */
SCE_MAP_DECLARE(mcu_lent_map, uint32_t, uint64_t, 4u, sce_map_key_uint32)

enum { MCU_LENT_BOUND = 4, MCU_LENT_LIMIT = 3 };

/* Whether a map lent `MCU_LENT_LIMIT` slots, with an index when `indexed`,
 * answers what the host holds it to: a fourth key is full at the limit, the
 * slot read for a removed entry names nothing, the entry put after the remove
 * takes that slot at its next generation, an entry left in place is named by
 * its slot, and the algorithm lent the map finds the value above 45 and none
 * above 50. */
static bool lent_map_answers(bool indexed) {
    static mcu_lent_map_lent_slot_t slots[MCU_LENT_BOUND];
    static uint32_t cells[2 * MCU_LENT_BOUND];
    static mcu_lent_map_lent_t map;
    const sce_map_seed_t seed = sce_map_seed_from_halves(UINT64_C(0x5CE0000000000001), UINT64_C(0x5CE0000000000002));
    sce_map_slot_t first = sce_slot_index_none();
    sce_map_slot_t kept = sce_slot_index_none();
    sce_map_slot_t again = sce_slot_index_none();
    const bool made = indexed ? mcu_lent_map_init_over_indexed(&map, seed, slots, MCU_LENT_BOUND, cells,
                                                               2u * MCU_LENT_BOUND, MCU_LENT_LIMIT)
                              : mcu_lent_map_init_over(&map, seed, slots, MCU_LENT_BOUND, MCU_LENT_LIMIT);
    if (!made || sce_map_limit(&map) != MCU_LENT_LIMIT) {
        return false;
    }
    if (mcu_lent_map_lent_put_slot(&map, 1u, 10u, &first) != SCE_MAP_PUT_INSERTED ||
        mcu_lent_map_lent_put(&map, 2u, 20u) != SCE_MAP_PUT_INSERTED ||
        mcu_lent_map_lent_put_slot(&map, 3u, 30u, &kept) != SCE_MAP_PUT_INSERTED ||
        mcu_lent_map_lent_put(&map, 4u, 40u) != SCE_MAP_PUT_FULL) {
        return false;
    }
    if (mcu_lent_map_lent_remove(&map, 1u) != SCE_MAP_REMOVE_REMOVED ||
        sce_map_at_slot(&map, first) != SCE_MAP_NO_ENTRY) {
        return false;
    }
    if (mcu_lent_map_lent_put_slot(&map, 5u, 50u, &again) != SCE_MAP_PUT_INSERTED || again.slot != first.slot ||
        again.generation != first.generation + 1u) {
        return false;
    }
    const uint32_t at = sce_map_at_slot(&map, kept);
    if (at == SCE_MAP_NO_ENTRY || *(const uint64_t *)sce_map_value_at(&map, at) != 30u) {
        return false;
    }
    return any_above(&map.core, 45u) && !any_above(&map.core, 50u);
}

int sce_mcu_main(void) {
    static const sce_mcu_text_t label = SCE_MCU_TEXT("lent_map_any_above");
    static const sce_mcu_text_t no_index = SCE_MCU_TEXT("a map lent slots and no index answers otherwise");
    static const sce_mcu_text_t with_index = SCE_MCU_TEXT("a map lent slots and index cells answers otherwise");
    static const sce_mcu_text_t held = SCE_MCU_TEXT("both lent storages answered as on the host");
    if (!lent_map_answers(false)) {
        sce_mcu_report(label, no_index);
        return 1;
    }
    if (!lent_map_answers(true)) {
        sce_mcu_report(label, with_index);
        return 1;
    }
    sce_mcu_report(label, held);
    return 0;
}

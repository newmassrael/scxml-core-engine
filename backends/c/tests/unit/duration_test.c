// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A <send> delay is read as one CSS2 time on every engine (ARCHITECTURE.md,
// "Durations (Single Source of Truth)"). The cases live in
// tests/durations/css2_time.json, read here with the event payload walker, and
// every case's `text` goes through sce_parse_delay_us, which must answer the
// table's `us` — or refuse it where `us` is null.

#include <sce/event_payload.h>
#include <sce/types.h>

#include "shared_table.h"

#include <inttypes.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef SCE_DURATION_TABLE
#error "SCE_DURATION_TABLE names tests/durations/css2_time.json; the build defines it"
#endif

enum { FIELD_CAP = 256, MIN_CASES = 20 };

// The case's `us`: false in `*present` for null, otherwise the count.
static const char *read_us(const char *object, bool *present, uint64_t *us) {
    sce_payload_fields_t fields = {object, NULL};
    const char *p = sce_payload_find(&fields, "us");
    if (p == NULL) {
        return SCE_PAYLOAD_REFUSE_MISSING;
    }
    p = sce_payload_skip_space(p);
    if (strncmp(p, "null", 4) == 0) {
        *present = false;
        return NULL;
    }
    if (*p < '0' || *p > '9') {
        return SCE_PAYLOAD_REFUSE_NOT_NUMBER;
    }
    *present = true;
    *us = (uint64_t)strtoull(p, NULL, 10);
    return NULL;
}

static int check_duration_case(const char *object, int index) {
    char name[FIELD_CAP];
    char text[FIELD_CAP];
    bool present = false;
    uint64_t want = 0u;
    const char *refusal = read_field(object, "name", name, sizeof(name), NULL);
    if (refusal == NULL) {
        refusal = read_field(object, "text", text, sizeof(text), NULL);
    }
    if (refusal == NULL) {
        refusal = read_us(object, &present, &want);
    }
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: case %d: the walker refused it: %s\n", index, refusal);
        return 1;
    }
    uint64_t got = 0u;
    const bool ok = sce_parse_delay_us(text, &got);
    if (!present && ok) {
        fprintf(stderr, "FAIL: %s: read \"%s\" as %" PRIu64 " us, the table says it is not a time\n", name, text, got);
        return 1;
    }
    if (present && !ok) {
        fprintf(stderr, "FAIL: %s: refused \"%s\", the table says %" PRIu64 " us\n", name, text, want);
        return 1;
    }
    if (present && got != want) {
        fprintf(stderr, "FAIL: %s: read \"%s\" as %" PRIu64 " us, the table says %" PRIu64 "\n", name, text, got, want);
        return 1;
    }
    return 0;
}

// A delay below a millisecond is held as its microseconds, and the machine's
// clock, which ticks in milliseconds, waits the next whole tick for it and never
// none (ARCHITECTURE.md, "Durations").
static int a_delay_below_a_tick_waits_a_whole_tick(void) {
    static const struct {
        uint64_t us;
        uint64_t ticks;
    } cases[] = {{300u, 1u}, {1500u, 2u}, {2000u, 2u}, {1u, 1u}, {0u, 0u}};

    int failures = 0;
    uint64_t us = 0u;
    if (!sce_parse_delay_us("0.3ms", &us) || us != 300u) {
        fprintf(stderr, "FAIL: \"0.3ms\" read as %" PRIu64 ", want 300\n", us);
        failures++;
    }
    for (size_t k = 0; k < sizeof(cases) / sizeof(cases[0]); ++k) {
        const uint64_t got = sce_delay_ticks_ms(cases[k].us);
        if (got != cases[k].ticks) {
            fprintf(stderr, "FAIL: sce_delay_ticks_ms(%" PRIu64 ") = %" PRIu64 ", want %" PRIu64 "\n", cases[k].us, got,
                    cases[k].ticks);
            failures++;
        }
    }
    return failures;
}

int main(void) {
    int failures = 0;
    const int cases = walk_table(SCE_DURATION_TABLE, check_duration_case, &failures);
    failures += a_delay_below_a_tick_waits_a_whole_tick();

    // A floor, not an equality: adding a case must not have to touch it, but
    // a table that stopped being read must not pass either.
    if (cases < MIN_CASES) {
        fprintf(stderr, "FAIL: the table produced only %d case(s)\n", cases);
        failures++;
    }
    if (failures != 0) {
        return 1;
    }
    printf("durations: %d case(s) read as one CSS2 time\n", cases);
    return 0;
}

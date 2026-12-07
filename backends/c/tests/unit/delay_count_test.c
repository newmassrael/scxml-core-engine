// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A `delayexpr` that joins an integer to the unit it counts (`wait + 'ms'`) is
// computed from the integer with no text in between (docs/adr/0134, decision 1),
// and its answer is the one reader's answer for the text the join spells, for
// every value of every integer type a data model declares. The literals a count
// may be joined to live in tests/durations/count_unit.json, read here with the
// event payload walker; each one the table reads as a unit is joined to every
// value of the 8- and 16-bit types and to every edge of the 32- and 64-bit ones,
// and sce_delay_of_signed_count and sce_delay_of_unsigned_count must answer what
// sce_delay_of_text answers for the joined text.

#include <sce/event_payload.h>
#include <sce/types.h>

#include "shared_table.h"

#include <inttypes.h>
#include <stdio.h>
#include <string.h>

#ifndef SCE_COUNT_UNIT_TABLE
#error "SCE_COUNT_UNIT_TABLE names tests/durations/count_unit.json; the build defines it"
#endif

// A literal fits FIELD_CAP with its terminator, or the walker refuses it as
// too long. The joined text is a count of at most COUNT_DIGITS characters (the
// sign and the 19 digits of INT64_MIN, or the 20 of UINT64_MAX) followed by a
// literal, so TEXT_CAP holds the longest join with its terminator.
enum { FIELD_CAP = 64, LITERAL_MAX = FIELD_CAP - 1, COUNT_DIGITS = 20, MAX_LITERALS = 32, MIN_CASES = 10 };

enum { TEXT_CAP = COUNT_DIGITS + LITERAL_MAX + 1 };

// The literals of the table the build reads as a unit, each with the
// microseconds one of its unit is, and how many the table holds of each kind.
static struct {
    char literal[FIELD_CAP];
    uint64_t unit_us;
} literals[MAX_LITERALS];

static size_t literal_count;
static int none_count;

// The case's `unit`: "ms", "s", or null for a literal the build reads as text.
static int read_case(const char *object, int index) {
    char literal[FIELD_CAP];
    const char *refusal = read_field(object, "literal", literal, sizeof(literal), NULL);
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: case %d: the walker refused its literal: %s\n", index, refusal);
        return 1;
    }
    sce_payload_fields_t fields = {object, NULL};
    const char *p = sce_payload_find(&fields, "unit");
    if (p == NULL) {
        fprintf(stderr, "FAIL: case %d has no unit\n", index);
        return 1;
    }
    p = sce_payload_skip_space(p);
    if (strncmp(p, "null", 4) == 0) {
        none_count++;
        return 0;
    }
    char unit[FIELD_CAP];
    refusal = read_field(object, "unit", unit, sizeof(unit), NULL);
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: case %d: the walker refused its unit: %s\n", index, refusal);
        return 1;
    }
    uint64_t unit_us = 0u;
    if (strcmp(unit, "ms") == 0) {
        unit_us = SCE_DELAY_UNIT_MS;
    } else if (strcmp(unit, "s") == 0) {
        unit_us = SCE_DELAY_UNIT_S;
    } else {
        fprintf(stderr, "FAIL: case %d: unit is \"ms\", \"s\" or null, got \"%s\"\n", index, unit);
        return 1;
    }
    if (literal_count == MAX_LITERALS) {
        fprintf(stderr, "FAIL: the table names more literals than the test keeps\n");
        return 1;
    }
    memcpy(literals[literal_count].literal, literal, sizeof(literal));
    literals[literal_count].unit_us = unit_us;
    literal_count++;
    return 0;
}

// The two readings of one join, equal or reported: the count's, and the text's.
static int agree(sce_delay_t counted, const char *text) {
    const sce_delay_t read = sce_delay_of_text(text);
    if (counted.is_time != read.is_time || (read.is_time && counted.us != read.us)) {
        fprintf(stderr, "FAIL: \"%s\": the count reads %s %" PRIu64 ", the text %s %" PRIu64 "\n", text,
                counted.is_time ? "a time of" : "no time,", counted.us, read.is_time ? "a time of" : "no time,",
                read.us);
        return 1;
    }
    return 0;
}

// Whether snprintf wrote the whole join: a join it cut short would hold the
// readers to a text the build never spells.
static int joined(int written, size_t k) {
    if (written < 0 || (size_t)written >= (size_t)TEXT_CAP) {
        fprintf(stderr, "FAIL: a count joined to literal %zu does not fit %d bytes\n", k, (int)TEXT_CAP);
        return 0;
    }
    return 1;
}

// A signed count joined to each literal with a unit.
static int signed_count_agrees(int64_t count) {
    int failures = 0;
    for (size_t k = 0; k < literal_count; ++k) {
        char text[TEXT_CAP];
        const int written =
            snprintf(text, sizeof(text), "%" PRId64 "%.*s", count, (int)LITERAL_MAX, literals[k].literal);
        if (!joined(written, k)) {
            failures++;
            continue;
        }
        failures += agree(sce_delay_of_signed_count(count, literals[k].unit_us), text);
    }
    return failures;
}

// An unsigned count joined to each literal with a unit.
static int unsigned_count_agrees(uint64_t count) {
    int failures = 0;
    for (size_t k = 0; k < literal_count; ++k) {
        char text[TEXT_CAP];
        const int written =
            snprintf(text, sizeof(text), "%" PRIu64 "%.*s", count, (int)LITERAL_MAX, literals[k].literal);
        if (!joined(written, k)) {
            failures++;
            continue;
        }
        failures += agree(sce_delay_of_unsigned_count(count, literals[k].unit_us), text);
    }
    return failures;
}

// The counts of seconds and of milliseconds whose microseconds are the largest
// delay, rounded down.
#define MOST_SECONDS (SCE_MAX_DELAY_US / 1000000u)
#define MOST_MILLIS (SCE_MAX_DELAY_US / 1000u)

// The values of a signed type from `lo` to `hi` at each edge either reading
// has: the type's own ends, a sign, zero, the counts of seconds and of
// milliseconds whose microseconds pass the largest delay, and the count of
// microseconds that does.
static int signed_edges_agree(int64_t lo, int64_t hi) {
    const int64_t edges[] = {
        lo,
        lo + 1,
        -1001,
        -1000,
        -1,
        0,
        1,
        2,
        999,
        1000,
        1001,
        (int64_t)MOST_SECONDS - 1,
        (int64_t)MOST_SECONDS,
        (int64_t)MOST_SECONDS + 1,
        (int64_t)MOST_MILLIS - 1,
        (int64_t)MOST_MILLIS,
        (int64_t)MOST_MILLIS + 1,
        INT64_MAX - 1,
        INT64_MAX,
        hi - 1,
        hi,
    };
    int failures = 0;
    for (size_t k = 0; k < sizeof(edges) / sizeof(edges[0]); ++k) {
        if (edges[k] >= lo && edges[k] <= hi) {
            failures += signed_count_agrees(edges[k]);
        }
    }
    return failures;
}

// The same of an unsigned type up to `hi`, whose edges pass the largest delay
// by one too.
static int unsigned_edges_agree(uint64_t hi) {
    const uint64_t edges[] = {
        0u,
        1u,
        2u,
        999u,
        1000u,
        1001u,
        MOST_SECONDS - 1u,
        MOST_SECONDS,
        MOST_SECONDS + 1u,
        MOST_MILLIS - 1u,
        MOST_MILLIS,
        MOST_MILLIS + 1u,
        SCE_MAX_DELAY_US - 1u,
        SCE_MAX_DELAY_US,
        SCE_MAX_DELAY_US + 1u,
        hi - 1u,
        hi,
    };
    int failures = 0;
    for (size_t k = 0; k < sizeof(edges) / sizeof(edges[0]); ++k) {
        if (edges[k] <= hi) {
            failures += unsigned_count_agrees(edges[k]);
        }
    }
    return failures;
}

// The agreement is between answers, and both kinds are among them: a time,
// and the argument error of a sign, of a count past the largest delay, and of
// microseconds past it.
static int answers_are_both_kinds(void) {
    int failures = 0;

    const struct {
        const char *name;
        sce_delay_t got;
        bool is_time;
        uint64_t us;
    } cases[] = {
        {"250 ms", sce_delay_of_unsigned_count(250u, SCE_DELAY_UNIT_MS), true, 250000u},
        {"3 s", sce_delay_of_signed_count(3, SCE_DELAY_UNIT_S), true, 3000000u},
        {"-1 ms", sce_delay_of_signed_count(-1, SCE_DELAY_UNIT_MS), false, 0u},
        {"the largest uint64 of ms", sce_delay_of_unsigned_count(UINT64_MAX, SCE_DELAY_UNIT_MS), false, 0u},
        {"the largest delay in whole ms", sce_delay_of_unsigned_count(MOST_MILLIS, SCE_DELAY_UNIT_MS), true,
         MOST_MILLIS * 1000u},
        {"one millisecond past the largest delay", sce_delay_of_unsigned_count(MOST_MILLIS + 1u, SCE_DELAY_UNIT_MS),
         false, 0u},
        {"one second past the largest delay", sce_delay_of_unsigned_count(MOST_SECONDS + 1u, SCE_DELAY_UNIT_S), false,
         0u},
    };

    for (size_t k = 0; k < sizeof(cases) / sizeof(cases[0]); ++k) {
        if (cases[k].got.is_time != cases[k].is_time || (cases[k].is_time && cases[k].got.us != cases[k].us)) {
            fprintf(stderr, "FAIL: %s: read as %s %" PRIu64 "\n", cases[k].name,
                    cases[k].got.is_time ? "a time of" : "no time,", cases[k].got.us);
            failures++;
        }
    }
    return failures;
}

int main(void) {
    int failures = 0;
    const int cases = walk_table(SCE_COUNT_UNIT_TABLE, read_case, &failures);

    // A floor, not an equality: adding a case must not have to touch it, but a
    // table that stopped being read must not pass either.
    if (cases < MIN_CASES) {
        fprintf(stderr, "FAIL: the table produced only %d case(s)\n", cases);
        failures++;
    }
    bool milliseconds = false;
    bool seconds = false;
    for (size_t k = 0; k < literal_count; ++k) {
        milliseconds = milliseconds || literals[k].unit_us == SCE_DELAY_UNIT_MS;
        seconds = seconds || literals[k].unit_us == SCE_DELAY_UNIT_S;
    }
    if (!milliseconds || !seconds || none_count == 0) {
        fprintf(stderr, "FAIL: the table names a literal of each unit and one of none\n");
        failures++;
    }

    for (int64_t v = INT8_MIN; v <= INT8_MAX; ++v) {
        failures += signed_count_agrees(v);
    }
    for (uint64_t v = 0u; v <= UINT8_MAX; ++v) {
        failures += unsigned_count_agrees(v);
    }
    for (int64_t v = INT16_MIN; v <= INT16_MAX; ++v) {
        failures += signed_count_agrees(v);
    }
    for (uint64_t v = 0u; v <= UINT16_MAX; ++v) {
        failures += unsigned_count_agrees(v);
    }
    failures += signed_edges_agree(INT32_MIN, INT32_MAX);
    failures += unsigned_edges_agree(UINT32_MAX);
    failures += signed_edges_agree(INT64_MIN, INT64_MAX);
    failures += unsigned_edges_agree(UINT64_MAX);
    failures += answers_are_both_kinds();

    if (failures != 0) {
        return 1;
    }
    printf("delay counts: %zu literal(s) read as the text each join spells\n", literal_count);
    return 0;
}

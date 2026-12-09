// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A string written into JSON text is written one way on every engine
// (ARCHITECTURE.md, "JSON Text (Single Source of Truth)"). The cases live in
// tests/json_text/string_escape.json. This backend both reads and writes the
// text an event's data carries, so the table measures both halves here: each
// case's `text` is read with the payload walker, and written back with the
// payload quoter, and what it writes must be the table's `escaped`.
//
// A float is written one way too (ARCHITECTURE.md, "JSON Number Text (Single
// Source of Truth)"). The cases live in tests/json_text/real_text.json, each
// value as its IEEE 754 bits, and the `sce-static` wire writer is held to them
// three ways: the number's own text, a pair of a data object, and the text a
// host request carries a param as.
//
// A `float32` is written from its own shortest digits (docs/adr/0163, D9): the
// cases live in tests/json_text/float32_text.json, each value as its binary32
// bits, and `sce_number_text_float32` is held to them.

#include <sce/c/forge/wire.h>
#include <sce/event_payload.h>
/* The spelling of a real the text unit writes with (docs/adr/0110, D2), which a
   machine's core reaches only through `_sce_real_text`. */
#include <sce/number_text.h>

#include "shared_table.h"

#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#ifndef SCE_JSON_TEXT_TABLE
#error "SCE_JSON_TEXT_TABLE names tests/json_text/string_escape.json; the build defines it"
#endif
#ifndef SCE_JSON_REAL_TEXT_TABLE
#error "SCE_JSON_REAL_TEXT_TABLE names tests/json_text/real_text.json; the build defines it"
#endif
#ifndef SCE_JSON_FLOAT32_TEXT_TABLE
#error "SCE_JSON_FLOAT32_TEXT_TABLE names tests/json_text/float32_text.json; the build defines it"
#endif

enum { FIELD_CAP = 256, MIN_CASES = 8, MIN_REAL_CASES = 40, MIN_FLOAT32_CASES = 30 };

static int check_string_case(const char *object, int index) {
    char name[FIELD_CAP];
    char text[FIELD_CAP];
    char escaped[FIELD_CAP];
    size_t name_len = 0u;
    size_t text_len = 0u;
    size_t escaped_len = 0u;
    const char *refusal = read_field(object, "name", name, sizeof(name), &name_len);
    if (refusal == NULL) {
        refusal = read_field(object, "text", text, sizeof(text), &text_len);
    }
    if (refusal == NULL) {
        refusal = read_field(object, "escaped", escaped, sizeof(escaped), &escaped_len);
    }
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: case %d: the walker refused it: %s\n", index, refusal);
        return 1;
    }
    // Room for a whole field and the two quotes around it.
    char written[FIELD_CAP + 2];
    char expected[FIELD_CAP + 2];
    snprintf(expected, sizeof(expected), "\"%s\"", escaped);
    if (!sce_payload_quote_span((const unsigned char *)text, text_len, false, written, sizeof(written))) {
        fprintf(stderr, "FAIL: %s: the quoter refused it\n", name);
        return 1;
    }
    if (strcmp(written, expected) != 0) {
        fprintf(stderr, "FAIL: %s: wrote %s, the table says %s\n", name, written, expected);
        return 1;
    }
    return 0;
}

// What the wire writer writes for `value`, as the table says it spells: the
// number's own text, the pair of a data object that carries it, and the text a
// host request carries a param as.
static int check_real_written(const char *name, double value, const char *text) {
    int failures = 0;
    char written[64];
    // The table's text is a field of up to FIELD_CAP bytes, so the pair that
    // carries it holds that and the braces, the name and the colon around it.
    char expected_pair[FIELD_CAP + 8];
    if (sce_number_text(value, written, sizeof(written)) == 0u || strcmp(written, text) != 0) {
        fprintf(stderr, "FAIL: %s: the number text is %s, the table says %s\n", name, written, text);
        failures++;
    }

    char object[96];
    sce_forge_wire_t wire;
    sce_forge_wire_begin(&wire, object, sizeof(object));
    sce_forge_wire_pair(&wire, "\"x\"", sce_forge_wire_real(value));
    snprintf(expected_pair, sizeof(expected_pair), "{\"x\":%s}", text);
    if (!sce_forge_wire_end(&wire) || strcmp(object, expected_pair) != 0) {
        fprintf(stderr, "FAIL: %s: as a pair wrote %s, the table says %s\n", name, object, expected_pair);
        failures++;
    }

    if (!sce_forge_wire_text(sce_forge_wire_real(value), written, sizeof(written)) || strcmp(written, text) != 0) {
        fprintf(stderr, "FAIL: %s: as a param's text wrote %s, the table says %s\n", name, written, text);
        failures++;
    }
    return failures;
}

static int check_real_case(const char *object, int index) {
    char name[FIELD_CAP];
    char bits[FIELD_CAP];
    char text[FIELD_CAP];
    size_t name_len = 0u;
    size_t bits_len = 0u;
    size_t text_len = 0u;
    const char *refusal = read_field(object, "name", name, sizeof(name), &name_len);
    if (refusal == NULL) {
        refusal = read_field(object, "bits", bits, sizeof(bits), &bits_len);
    }
    if (refusal == NULL) {
        refusal = read_field(object, "text", text, sizeof(text), &text_len);
    }
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: real case %d: the walker refused it: %s\n", index, refusal);
        return 1;
    }
    // The bits are the value: no engine's float parser is the one deciding.
    const uint64_t pattern = (uint64_t)strtoull(bits, NULL, 16);
    double value;
    memcpy(&value, &pattern, sizeof(value));
    return check_real_written(name, value, text);
}

// JSON has no spelling for a float that is not finite, so a pair carries `null`;
// a host request's text gives it the one ECMAScript does.
static int check_non_finite(void) {
    const struct {
        uint64_t bits;
        const char *text;
    } cases[] = {{UINT64_C(0x7FF8000000000000), "NaN"},
                 {UINT64_C(0x7FF0000000000000), "Infinity"},
                 {UINT64_C(0xFFF0000000000000), "-Infinity"}};

    int failures = 0;
    for (size_t i = 0u; i < sizeof(cases) / sizeof(cases[0]); i++) {
        double value;
        memcpy(&value, &cases[i].bits, sizeof(value));
        char object[32];
        sce_forge_wire_t wire;
        sce_forge_wire_begin(&wire, object, sizeof(object));
        sce_forge_wire_pair(&wire, "\"x\"", sce_forge_wire_real(value));
        if (!sce_forge_wire_end(&wire) || strcmp(object, "{\"x\":null}") != 0) {
            fprintf(stderr, "FAIL: %s as a pair wrote %s, want null\n", cases[i].text, object);
            failures++;
        }
        char written[32];
        if (!sce_forge_wire_text(sce_forge_wire_real(value), written, sizeof(written)) ||
            strcmp(written, cases[i].text) != 0) {
            fprintf(stderr, "FAIL: %s as a param's text wrote %s\n", cases[i].text, written);
            failures++;
        }
    }
    return failures;
}

// What the float32 writer writes for one case of the shared table, and that the
// text reads back as the value.
static int check_float32_case(const char *object, int index) {
    char name[FIELD_CAP];
    char bits[FIELD_CAP];
    char text[FIELD_CAP];
    size_t name_len = 0u;
    size_t bits_len = 0u;
    size_t text_len = 0u;
    const char *refusal = read_field(object, "name", name, sizeof(name), &name_len);
    if (refusal == NULL) {
        refusal = read_field(object, "bits", bits, sizeof(bits), &bits_len);
    }
    if (refusal == NULL) {
        refusal = read_field(object, "text", text, sizeof(text), &text_len);
    }
    if (refusal != NULL) {
        fprintf(stderr, "FAIL: float32 case %d: the walker refused it: %s\n", index, refusal);
        return 1;
    }
    // The bits are the value: no engine's float parser is the one deciding.
    const uint32_t pattern = (uint32_t)strtoul(bits, NULL, 16);
    float value;
    memcpy(&value, &pattern, sizeof(value));
    char written[64];
    if (sce_number_text_float32(value, written, sizeof(written)) == 0u || strcmp(written, text) != 0) {
        fprintf(stderr, "FAIL: %s: the float32 text is %s, the table says %s\n", name, written, text);
        return 1;
    }
    if (strtof(written, NULL) != value) {
        fprintf(stderr, "FAIL: %s: %s does not read back as the value\n", name, written);
        return 1;
    }
    return 0;
}

// Whether the binary32 `pattern`, when finite and not zero, is written as a text
// that reads back as the same pattern: 1 when it is not, 0 otherwise.
static int check_float32_reads_back(uint32_t pattern) {
    float value;
    memcpy(&value, &pattern, sizeof(value));
    if (value - value != 0.0f || value == 0.0f) {
        return 0;
    }
    char written[64];
    if (sce_number_text_float32(value, written, sizeof(written)) == 0u) {
        fprintf(stderr, "FAIL: the float32 %08x has no text\n", (unsigned)pattern);
        return 1;
    }
    const float read = strtof(written, NULL);
    uint32_t read_pattern;
    memcpy(&read_pattern, &read, sizeof(read_pattern));
    if (read_pattern != pattern) {
        fprintf(stderr, "FAIL: the float32 %08x is written %s, which reads back as %08x\n", (unsigned)pattern, written,
                (unsigned)read_pattern);
        return 1;
    }
    return 0;
}

// A float32 is printed by its own shortest digits (docs/adr/0163, D9): every case
// of the shared table, the digits of a binary32 and not those of the binary64
// that holds its value, and a sample of the binary32 patterns (every 65537th, and
// every power of two) read back from the text written for each. The number of
// cases of the table is written into `*cases`.
static int a_float32_is_printed_by_its_own_shortest_digits(int *cases) {
    int failures = 0;
    *cases = walk_table(SCE_JSON_FLOAT32_TEXT_TABLE, check_float32_case, &failures);

    char own[64];
    char binary64[64];
    const float tenth = 0.1f;
    (void)sce_number_text_float32(tenth, own, sizeof(own));
    (void)sce_number_text((double)tenth, binary64, sizeof(binary64));
    if (strcmp(own, "0.1") != 0 || strcmp(binary64, "0.10000000149011612") != 0) {
        fprintf(stderr, "FAIL: 0.1f is written %s, and as a binary64 %s\n", own, binary64);
        failures++;
    }

    for (uint64_t step = 0u; step <= UINT32_MAX / 65537u; step++) {
        failures += check_float32_reads_back((uint32_t)(step * 65537u));
    }
    for (uint32_t exponent = 1u; exponent < 255u; exponent++) {
        failures += check_float32_reads_back(exponent << 23);
    }
    return failures;
}

int main(void) {
    int failures = 0;
    const int cases = walk_table(SCE_JSON_TEXT_TABLE, check_string_case, &failures);
    const int real_cases = walk_table(SCE_JSON_REAL_TEXT_TABLE, check_real_case, &failures);
    failures += check_non_finite();
    int float32_cases = 0;
    failures += a_float32_is_printed_by_its_own_shortest_digits(&float32_cases);

    // A floor, not an equality: adding a case must not have to touch it, but
    // a table that stopped being read must not pass either.
    if (cases < MIN_CASES) {
        fprintf(stderr, "FAIL: the table produced only %d case(s)\n", cases);
        failures++;
    }
    if (real_cases < MIN_REAL_CASES) {
        fprintf(stderr, "FAIL: the real table produced only %d case(s)\n", real_cases);
        failures++;
    }
    if (float32_cases < MIN_FLOAT32_CASES) {
        fprintf(stderr, "FAIL: the float32 table produced only %d case(s)\n", float32_cases);
        failures++;
    }
    if (failures != 0) {
        return 1;
    }
    printf("json_text: %d case(s) written in the one form, %d float(s) spelled as ECMAScript spells them, "
           "%d float32(s) by their own digits\n",
           cases, real_cases, float32_cases);
    return 0;
}

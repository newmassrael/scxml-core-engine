// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// A replay scenario as the C replays read it (docs/SCE_ACCEPTED_SUBSET.md §2.18, "A replay
// scenario"; sce-build/crates/emit/src/scenario_replay.rs). A byte string is written `{"hex": "<digits>"}`,
// two hexadecimal digits a byte, either case, and a machine's wire writes one as the text of its
// bytes, each byte the character of that code point. A C replay reads a scenario as text, so the
// text is written into that spelling before it is read: each byte string becomes the JSON text of
// those characters as a JSON writer writes them, a byte below 0x20, `"` and `\` as its `\u00XX`
// escape, any other below 0x80 as itself and one above 0x7F as the UTF-8 of its character. A
// machine's reader is so handed a character written as itself, `C3 BF` for the byte 0xFF, and
// every reader here reads it, as it reads an escape, as that character. A replay then hands a
// step's data to the machine, and compares what it holds, as the wire writes them, with no type in
// hand. Shared by the replay of the static scenarios (static_scenario.h) and of the host feature
// scenarios (test_host_features.c). A scenario's `deployment` is the text of a configuration
// file, which the replay of the static scenarios hands a machine built from it as the file writes
// it, read out of the file's text before this writes it (`sce_scenario_top_member`).

#ifndef SCE_C_TESTS_SCENARIO_BYTES_H
#define SCE_C_TESTS_SCENARIO_BYTES_H

#include <stdbool.h>
#include <stddef.h>
#include <string.h>

// Whether `c` is a hexadecimal digit, of either case.
static bool sce_scenario_bytes_is_hex(char c) {
    return (c >= '0' && c <= '9') || (c >= 'a' && c <= 'f') || (c >= 'A' && c <= 'F');
}

// The value of the hexadecimal digit `c`, of either case.
static unsigned sce_scenario_bytes_digit(char c) {
    if (c >= '0' && c <= '9') {
        return (unsigned)(c - '0');
    }
    if (c >= 'a' && c <= 'f') {
        return (unsigned)(c - 'a') + 10u;
    }
    return (unsigned)(c - 'A') + 10u;
}

// `p` past the whitespace JSON allows between tokens.
static const char *sce_scenario_bytes_space(const char *p) {
    while (*p == ' ' || *p == '\n' || *p == '\r' || *p == '\t') {
        p++;
    }
    return p;
}

// Whether the object whose `{` is at `p` is a byte string, `{"hex": "<text>"}` with nothing else
// in it: its text and how long it is, and where the object ends. Every other object is copied as
// it is written.
static bool sce_scenario_bytes_object(const char *p, const char **digits, size_t *count, const char **after) {
    p = sce_scenario_bytes_space(p + 1);
    if (strncmp(p, "\"hex\"", 5u) != 0) {
        return false;
    }
    p = sce_scenario_bytes_space(p + 5);
    if (*p != ':') {
        return false;
    }
    p = sce_scenario_bytes_space(p + 1);
    if (*p != '"') {
        return false;
    }
    const char *start = ++p;
    while (*p != '\0' && *p != '"' && *p != '\\') {
        p++;
    }
    if (*p != '"') {
        return false;
    }
    const char *end = p;
    p = sce_scenario_bytes_space(p + 1);
    if (*p != '}') {
        return false;
    }
    *digits = start;
    *count = (size_t)(end - start);
    *after = p + 1;
    return true;
}

// `ch` written at `out[*n]`, false when it and the terminator do not both fit in `cap` bytes.
static bool sce_scenario_bytes_put(char *out, size_t cap, size_t *n, char ch) {
    if (*n + 1u >= cap) {
        return false;
    }
    out[(*n)++] = ch;
    return true;
}

// The byte whose two hexadecimal digits are at `pair` written at `out[*n]` as the character of its
// code point inside a JSON string, as a JSON writer writes it: a byte below 0x20, `"` and `\` as
// its `\u00XX` escape, any other below 0x80 as itself, and one above 0x7F as the two bytes of its
// UTF-8. False when it does not fit in `cap` bytes with the terminator.
static bool sce_scenario_bytes_put_byte(char *out, size_t cap, size_t *n, const char *pair) {
    const unsigned byte = (sce_scenario_bytes_digit(pair[0]) << 4u) | sce_scenario_bytes_digit(pair[1]);
    if (byte < 0x20u || byte == 0x22u || byte == 0x5Cu) {
        const char escape[6] = {'\\', 'u', '0', '0', pair[0], pair[1]};
        for (size_t k = 0; k < sizeof(escape); ++k) {
            if (!sce_scenario_bytes_put(out, cap, n, escape[k])) {
                return false;
            }
        }
        return true;
    }
    if (byte < 0x80u) {
        return sce_scenario_bytes_put(out, cap, n, (char)byte);
    }
    return sce_scenario_bytes_put(out, cap, n, (char)(0xC0u | (byte >> 6u))) &&
           sce_scenario_bytes_put(out, cap, n, (char)(0x80u | (byte & 0x3Fu)));
}

// The byte `byte` written at `out[*n]` as `sce_scenario_bytes_put_byte` writes the byte its digits
// spell, an escape in lowercase digits: what a driver writes of a byte string a machine handed its
// host, so a step's `host_calls` and what the host heard are one spelling of the same bytes. False
// when it does not fit in `cap` bytes with the terminator.
static inline bool sce_scenario_bytes_put_value(char *out, size_t cap, size_t *n, unsigned char byte) {
    static const char digits[] = "0123456789abcdef";
    const char pair[2] = {digits[byte >> 4u], digits[byte & 0x0Fu]};
    return sce_scenario_bytes_put_byte(out, cap, n, pair);
}

// `from` copied into `out` (`cap` bytes, the terminator included), every byte string in it written
// as the JSON text of its bytes (`sce_scenario_bytes_put_byte`). NULL when the copy is whole, and
// otherwise what went wrong: a byte string whose digits are not two a byte, which the vocabulary
// refuses (`bytes-hex`) and a replay that went on would hold the machine to a value nobody meant,
// or an `out` too small for the copy. A string is copied whole, so text that spells an object
// inside a string is not read as one.
static const char *sce_scenario_bytes_as_wire(const char *from, char *out, size_t cap) {
    static const char *const too_long = "the scenario, its byte strings written out, is longer than the reader keeps";
    size_t n = 0;
    const char *p = from;
    while (*p != '\0') {
        const char *digits = NULL;
        size_t count = 0;
        const char *after = NULL;
        if (*p == '"') {
            if (!sce_scenario_bytes_put(out, cap, &n, *p++)) {
                return too_long;
            }
            while (*p != '\0' && *p != '"') {
                if (*p == '\\' && p[1] != '\0' && !sce_scenario_bytes_put(out, cap, &n, *p++)) {
                    return too_long;
                }
                if (!sce_scenario_bytes_put(out, cap, &n, *p++)) {
                    return too_long;
                }
            }
            if (*p == '"' && !sce_scenario_bytes_put(out, cap, &n, *p++)) {
                return too_long;
            }
            continue;
        }
        if (*p == '{' && sce_scenario_bytes_object(p, &digits, &count, &after)) {
            if (count % 2u != 0u) {
                return "a byte string's hex is two digits a byte, and one is an odd number of digits";
            }
            for (size_t i = 0; i < count; ++i) {
                if (!sce_scenario_bytes_is_hex(digits[i])) {
                    return "a byte string's hex holds a pair that is no hexadecimal byte";
                }
            }
            if (!sce_scenario_bytes_put(out, cap, &n, '"')) {
                return too_long;
            }
            for (size_t i = 0; i < count; i += 2u) {
                if (!sce_scenario_bytes_put_byte(out, cap, &n, digits + i)) {
                    return too_long;
                }
            }
            if (!sce_scenario_bytes_put(out, cap, &n, '"')) {
                return too_long;
            }
            p = after;
            continue;
        }
        if (!sce_scenario_bytes_put(out, cap, &n, *p++)) {
            return too_long;
        }
    }
    out[n] = '\0';
    return NULL;
}

#endif

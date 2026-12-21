/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * A record whose byte string and whose record may each be absent (docs/adr/0055),
 * the C11 unit of sce-build/tests/fixtures/cbor_codec/cbor_sealed_entry.scxml. The
 * unit holds the byte string in the struct sce/c/forge/optional.h declares over the
 * buffer of its bound, `sce_optional_bytes_4_t`, the one a call of a seam carries a
 * byte string of that bound that may be absent in (docs/adr/0212, the order of work,
 * step 6): a variable of the runtime's own type receives the field by assignment,
 * which compiles only where the two are one type. An absent byte string and an
 * empty one are two values, which the struct's own equality tells apart. The record
 * that may be absent is held in the struct of a flag and the record's own unit's
 * struct, taken whole by a variable of that struct. C11 refuses by name the CBOR
 * codec that writes the record (a CBOR entry of a record), so its bytes are the Rust
 * and C++ lanes' (forge_cbor_sealed.rs, cbor_sealed_generated_test.cpp).
 */

#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "cbor_sealed_entry.h"

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

static const uint8_t kFour[4] = {1, 2, 3, 4};

/* The bytes `data`, `len` of them, in the buffer of the field's bound. */
static sce_static_bytes_4_t bytes_of(const uint8_t *data, size_t len) {
    sce_forge_bytes_view_t view;
    view.data = data;
    view.len = len;
    return sce_static_bytes_4_of(view);
}

/* The record of id 7 with every field that may be absent absent. */
static CborSealedEntryPayload_t absent_entry(void) {
    CborSealedEntryPayload_t e;
    memset(&e, 0, sizeof e);
    e.id = 7;
    e.seal = sce_optional_bytes_4_none();
    e.origin.present = false;
    return e;
}

static void the_byte_string_is_held_in_the_type_a_seam_call_carries_it_in(void) {
    CborSealedEntryPayload_t e = absent_entry();
    sce_optional_bytes_4_t held;
    e.seal = sce_optional_bytes_4_some(bytes_of(kFour, sizeof kFour));
    held = e.seal;
    CHECK(sizeof e.seal.value.data == 4, "the buffer is of the field's bound");
    CHECK(held.present && held.value.len == 4 && memcmp(held.value.data, kFour, 4) == 0,
          "the present byte string is taken whole");
}

static void an_absent_byte_string_and_an_empty_one_are_two_values(void) {
    CborSealedEntryPayload_t absent = absent_entry();
    CborSealedEntryPayload_t empty = absent_entry();
    empty.seal = sce_optional_bytes_4_some(bytes_of(kFour, 0));
    CHECK(!absent.seal.present, "the absent byte string holds no value");
    CHECK(empty.seal.present && empty.seal.value.len == 0, "the empty byte string is present and of no byte");
    CHECK(!sce_optional_bytes_4_eq(absent.seal, empty.seal), "absent and empty are two values");
    CHECK(sce_optional_bytes_4_eq(absent.seal, sce_optional_bytes_4_none()), "two absent byte strings are one value");
    CHECK(sce_optional_bytes_4_eq(empty.seal, sce_optional_bytes_4_some(bytes_of(kFour, 0))),
          "two empty byte strings are one value");
    CHECK(!sce_optional_bytes_4_eq(empty.seal, sce_optional_bytes_4_some(bytes_of(kFour, 1))),
          "an empty byte string is not one of a byte");
}

static void a_byte_string_is_held_to_its_bound(void) {
    static const uint8_t five[5] = {1, 2, 3, 4, 5};
    sce_optional_bytes_4_t held = sce_optional_bytes_4_some(bytes_of(five, sizeof five));
    CHECK(held.present && held.value.len == 4 && memcmp(held.value.data, five, 4) == 0,
          "the buffer is filled to its bound and no further");
}

static void the_record_that_may_be_absent_is_its_own_units_struct(void) {
    CborSealedEntryPayload_t e = absent_entry();
    CborSealedSpotPayload_t spot;
    CHECK(!e.origin.present, "the absent record holds no value");
    e.origin.present = true;
    e.origin.value.x = 1;
    e.origin.value.y = 300;
    spot = e.origin.value;
    CHECK(e.origin.present && spot.x == 1 && spot.y == 300, "the present record is taken whole");
}

int main(void) {
    the_byte_string_is_held_in_the_type_a_seam_call_carries_it_in();
    an_absent_byte_string_and_an_empty_one_are_two_values();
    a_byte_string_is_held_to_its_bound();
    the_record_that_may_be_absent_is_its_own_units_struct();
    if (failures != 0) {
        fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    printf("schema_optional_bytes_c: every check passed\n");
    return 0;
}

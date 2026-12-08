// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// What the checked caller of a seam reads a clause with (sce/seam_call.h,
// docs/adr/0170, the amendment for a C11 machine that calls a seam): the fault
// a call answers, the time between two readings of the deployment's clock, and
// the operations of a clause, each of which has a value or clears the flag the
// clause is judged by; and what an entry hands an answer out with (the
// amendment for a C++ machine that calls a seam). C gives no result to an overflow, a division by zero or
// a reading outside an array, so each edge where one would occur is pinned
// here as "no value", and the value beside the edge as the value.
//
// Header-only code; nothing here allocates.

#include <sce/seam_call.h>

#include <stdio.h>
#include <string.h>

static int failures = 0;

#define CHECK(condition, ...)                                                                                          \
    do {                                                                                                               \
        if (!(condition)) {                                                                                            \
            (void)fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                                 \
            (void)fprintf(stderr, __VA_ARGS__);                                                                        \
            (void)fputc('\n', stderr);                                                                                 \
            ++failures;                                                                                                \
        }                                                                                                              \
    } while (0)

// A breach of a clause names the seam, the operation and the clause, holds no
// time, and is answered as false, what the checked call returns with it.
static void a_contract_fault_names_its_clause_and_answers_false(void) {
    sce_seam_fault_t fault;
    memset(&fault, 0xA5, sizeof(fault));
    const bool kept = sce_seam_contract_fault(&fault, "stock", "reserve", "requires wanted > 0");
    CHECK(!kept, "a breach is answered as a call that kept its contract");
    CHECK(fault.kind == SCE_SEAM_FAULT_CONTRACT, "the kind is %d", (int)fault.kind);
    CHECK(strcmp(fault.seam, "stock") == 0, "the seam is %s", fault.seam);
    CHECK(strcmp(fault.operation, "reserve") == 0, "the operation is %s", fault.operation);
    CHECK(strcmp(fault.clause, "requires wanted > 0") == 0, "the clause is %s", fault.clause);
    CHECK(fault.within_us == 0u && fault.took_us == 0u, "a breach of a clause holds a time");
}

// A late return names the seam and the operation, holds the time allowed and
// the time taken, and names no clause.
static void a_timeout_fault_holds_both_times_and_no_clause(void) {
    sce_seam_fault_t fault;
    memset(&fault, 0xA5, sizeof(fault));
    const bool kept = sce_seam_timeout_fault(&fault, "label", "print", UINT64_C(500), UINT64_C(900));
    CHECK(!kept, "a late return is answered as a call that kept its contract");
    CHECK(fault.kind == SCE_SEAM_FAULT_TIMEOUT, "the kind is %d", (int)fault.kind);
    CHECK(strcmp(fault.seam, "label") == 0, "the seam is %s", fault.seam);
    CHECK(strcmp(fault.operation, "print") == 0, "the operation is %s", fault.operation);
    CHECK(fault.clause == NULL, "a late return names a clause");
    CHECK(fault.within_us == UINT64_C(500), "the time allowed is not the operation's");
    CHECK(fault.took_us == UINT64_C(900), "the time taken is not the call's");
}

// The time a call took is the difference of two readings, and zero where the
// clock went back, as the Rust caller's saturating difference is.
static void the_time_a_call_took_is_never_below_zero(void) {
    CHECK(sce_seam_elapsed(UINT64_C(100), UINT64_C(350)) == UINT64_C(250), "350 - 100 is not 250");
    CHECK(sce_seam_elapsed(UINT64_C(7), UINT64_C(7)) == 0u, "no time is not zero");
    CHECK(sce_seam_elapsed(UINT64_C(350), UINT64_C(100)) == 0u, "a clock that went back gave a time");
    CHECK(sce_seam_elapsed(0u, UINT64_MAX) == UINT64_MAX, "the whole range is not its width");
}

// The kinds an entry answers as an int are the numbers a C++ machine reads them
// by (core/HostProcessor.h, `SeamBreach::answered`), which includes no header of
// this runtime: a number moved here moves there.
_Static_assert(SCE_SEAM_FAULT_NONE == 0, "a C++ machine reads a call that kept its contract as 0");
_Static_assert(SCE_SEAM_FAULT_CONTRACT == 1, "a C++ machine reads a broken clause as 1");
_Static_assert(SCE_SEAM_FAULT_TIMEOUT == 2, "a C++ machine reads a late return as 2");

// The place of an answer is cleared byte by byte, and nothing beside it.
static void the_place_of_an_answer_is_cleared_and_nothing_beside_it(void) {
    unsigned char place[6];
    memset(place, 0xA5, sizeof(place));
    sce_seam_clear(place + 1, 4u);
    CHECK(place[0] == 0xA5u && place[5] == 0xA5u, "a byte beside the place was written");
    for (size_t i = 1u; i <= 4u; ++i) {
        CHECK(place[i] == 0u, "byte %zu of the place is %u", i, (unsigned)place[i]);
    }
    sce_seam_clear(place, 0u);
    CHECK(place[0] == 0xA5u, "a place of no byte was written");
}

// A byte string is handed out as far as both buffers reach, and its length is
// the body's own, never cut to what was copied: a caller that reads a length
// past its buffer was answered a byte string its type does not hold.
static void a_byte_string_is_handed_out_with_the_length_the_body_gave(void) {
    const uint8_t held[4] = {1u, 2u, 3u, 4u};
    uint8_t out[6];
    memset(out, 0xA5, sizeof(out));
    CHECK(sce_seam_copy_bytes(out, 4u, held, 3u, sizeof(held)) == 3u, "three bytes are not three");
    CHECK(out[0] == 1u && out[1] == 2u && out[2] == 3u, "the bytes are not the body's");
    CHECK(out[3] == 0xA5u, "a byte past the length was written");

    memset(out, 0xA5, sizeof(out));
    CHECK(sce_seam_copy_bytes(out, 2u, held, 4u, sizeof(held)) == 4u, "the length was cut to the buffer");
    CHECK(out[0] == 1u && out[1] == 2u && out[2] == 0xA5u, "a byte past the caller's buffer was written");

    // A length past the body's own buffer is answered as it is, and no byte
    // past that buffer is read.
    memset(out, 0xA5, sizeof(out));
    CHECK(sce_seam_copy_bytes(out, sizeof(out), held, 9u, sizeof(held)) == 9u, "the length was cut to the bound");
    CHECK(out[3] == 4u && out[4] == 0xA5u, "a byte past the body's buffer was read");

    CHECK(sce_seam_copy_bytes(NULL, 0u, held, 0u, sizeof(held)) == 0u, "no byte is not zero");
}

// A text is handed out with its terminator, as far as the caller's buffer
// holds it, and no byte past the body's buffer is read.
static void a_text_is_handed_out_ended_inside_the_caller_s_buffer(void) {
    char out[8];
    memset(out, 0x5A, sizeof(out));
    sce_seam_copy_text(out, sizeof(out), "tea", 4u);
    CHECK(strcmp(out, "tea") == 0, "the text is %s", out);
    CHECK(out[4] == 0x5A, "a byte past the terminator was written");

    // A body written in C may have filled its buffer to the last byte: the
    // text ends at the bound.
    const char full[4] = {'m', 'i', 'l', 'k'};
    memset(out, 0x5A, sizeof(out));
    sce_seam_copy_text(out, sizeof(out), full, sizeof(full));
    CHECK(strcmp(out, "milk") == 0, "a text that fills its buffer is %s", out);

    memset(out, 0x5A, sizeof(out));
    sce_seam_copy_text(out, 3u, "sugar", 8u);
    CHECK(strcmp(out, "su") == 0 && out[3] == 0x5A, "a text cut to the caller's buffer is %s", out);

    memset(out, 0x5A, sizeof(out));
    sce_seam_copy_text(out, 0u, "tea", 4u);
    CHECK(out[0] == 0x5A, "a buffer of no byte was written");
}

#ifdef SCE_SEAM_CHECKED_CALLS

// `value` computed by an operation that was defined: the flag it was handed is
// still set.
#define DEFINED(expression, expected, what)                                                                            \
    do {                                                                                                               \
        bool defined = true;                                                                                           \
        const sce_seam_int_t value = (expression);                                                                     \
        CHECK(defined, "%s has no value", what);                                                                       \
        CHECK(value == (expected), "%s is another value", what);                                                       \
    } while (0)

// An operation that has no value: it clears the flag it was handed.
#define UNDEFINED(expression, what)                                                                                    \
    do {                                                                                                               \
        bool defined = true;                                                                                           \
        (void)(expression);                                                                                            \
        CHECK(!defined, "%s has a value", what);                                                                       \
    } while (0)

static const sce_seam_int_t one = 1;

static void a_sum_and_a_difference_have_a_value_inside_the_128_bits(void) {
    DEFINED(sce_seam_add(2, 3, &defined), 5, "2 + 3");
    DEFINED(sce_seam_add(-2, -3, &defined), -5, "-2 + -3");
    DEFINED(sce_seam_add(SCE_SEAM_INT_MAX, 0, &defined), SCE_SEAM_INT_MAX, "max + 0");
    DEFINED(sce_seam_add(SCE_SEAM_INT_MAX, SCE_SEAM_INT_MIN, &defined), -1, "max + min");
    DEFINED(sce_seam_add(SCE_SEAM_INT_MAX - 1, 1, &defined), SCE_SEAM_INT_MAX, "(max - 1) + 1");
    UNDEFINED(sce_seam_add(SCE_SEAM_INT_MAX, 1, &defined), "max + 1");
    UNDEFINED(sce_seam_add(1, SCE_SEAM_INT_MAX, &defined), "1 + max");
    UNDEFINED(sce_seam_add(SCE_SEAM_INT_MIN, -1, &defined), "min + -1");
    UNDEFINED(sce_seam_add(-1, SCE_SEAM_INT_MIN, &defined), "-1 + min");

    DEFINED(sce_seam_sub(2, 3, &defined), -1, "2 - 3");
    DEFINED(sce_seam_sub(SCE_SEAM_INT_MIN, 0, &defined), SCE_SEAM_INT_MIN, "min - 0");
    DEFINED(sce_seam_sub(SCE_SEAM_INT_MIN + 1, 1, &defined), SCE_SEAM_INT_MIN, "(min + 1) - 1");
    DEFINED(sce_seam_sub(-1, SCE_SEAM_INT_MAX, &defined), SCE_SEAM_INT_MIN, "-1 - max");
    DEFINED(sce_seam_sub(SCE_SEAM_INT_MAX, SCE_SEAM_INT_MAX, &defined), 0, "max - max");
    UNDEFINED(sce_seam_sub(SCE_SEAM_INT_MIN, 1, &defined), "min - 1");
    UNDEFINED(sce_seam_sub(SCE_SEAM_INT_MAX, -1, &defined), "max - -1");
    UNDEFINED(sce_seam_sub(0, SCE_SEAM_INT_MIN, &defined), "0 - min");
}

static void a_negation_has_a_value_but_of_the_least_integer(void) {
    DEFINED(sce_seam_neg(5, &defined), -5, "-(5)");
    DEFINED(sce_seam_neg(0, &defined), 0, "-(0)");
    DEFINED(sce_seam_neg(SCE_SEAM_INT_MAX, &defined), SCE_SEAM_INT_MIN + 1, "-(max)");
    UNDEFINED(sce_seam_neg(SCE_SEAM_INT_MIN, &defined), "-(min)");
}

// The factors every integer a seam declares gives are multiplied with no
// division; the wider ones are judged by the quotient before they are
// multiplied. 2^64 lies outside the first and is the least such power of two.
static void a_product_has_a_value_inside_the_128_bits(void) {
    const sce_seam_int_t two_64 = one << 64;
    DEFINED(sce_seam_mul(6, -7, &defined), -42, "6 * -7");
    DEFINED(sce_seam_mul(0, SCE_SEAM_INT_MIN, &defined), 0, "0 * min");
    DEFINED(sce_seam_mul(SCE_SEAM_INT_MIN, 0, &defined), 0, "min * 0");
    DEFINED(sce_seam_mul(one << 63, one << 63, &defined), one << 126, "2^63 * 2^63");
    DEFINED(sce_seam_mul(-(one << 63), one << 63, &defined), -(one << 126), "-2^63 * 2^63");
    DEFINED(sce_seam_mul(two_64, one << 62, &defined), one << 126, "2^64 * 2^62");
    DEFINED(sce_seam_mul(-two_64, one << 63, &defined), SCE_SEAM_INT_MIN, "-2^64 * 2^63");
    DEFINED(sce_seam_mul(one << 63, -two_64, &defined), SCE_SEAM_INT_MIN, "2^63 * -2^64");
    DEFINED(sce_seam_mul(SCE_SEAM_INT_MAX, 1, &defined), SCE_SEAM_INT_MAX, "max * 1");
    DEFINED(sce_seam_mul(SCE_SEAM_INT_MAX, -1, &defined), SCE_SEAM_INT_MIN + 1, "max * -1");
    DEFINED(sce_seam_mul(SCE_SEAM_INT_MIN, 1, &defined), SCE_SEAM_INT_MIN, "min * 1");
    DEFINED(sce_seam_mul(-1, SCE_SEAM_INT_MAX, &defined), SCE_SEAM_INT_MIN + 1, "-1 * max");
    UNDEFINED(sce_seam_mul(two_64, one << 63, &defined), "2^64 * 2^63");
    UNDEFINED(sce_seam_mul(two_64, two_64, &defined), "2^64 * 2^64");
    UNDEFINED(sce_seam_mul(-two_64 - 1, one << 63, &defined), "(-2^64 - 1) * 2^63");
    UNDEFINED(sce_seam_mul(-two_64, -two_64, &defined), "-2^64 * -2^64");
    UNDEFINED(sce_seam_mul(SCE_SEAM_INT_MAX, 2, &defined), "max * 2");
    UNDEFINED(sce_seam_mul(2, SCE_SEAM_INT_MAX, &defined), "2 * max");
    UNDEFINED(sce_seam_mul(SCE_SEAM_INT_MIN, -1, &defined), "min * -1");
    UNDEFINED(sce_seam_mul(-1, SCE_SEAM_INT_MIN, &defined), "-1 * min");
    UNDEFINED(sce_seam_mul(SCE_SEAM_INT_MIN, 2, &defined), "min * 2");
    UNDEFINED(sce_seam_mul(SCE_SEAM_INT_MIN, SCE_SEAM_INT_MIN, &defined), "min * min");
}

// A quotient is truncated toward zero and its remainder has the dividend's
// sign, as the expression language's are; a division by zero has neither, and
// the least integer by minus one has no quotient the 128 bits hold.
static void a_quotient_and_a_remainder_have_a_value_but_by_zero(void) {
    DEFINED(sce_seam_div(7, 2, &defined), 3, "7 / 2");
    DEFINED(sce_seam_div(-7, 2, &defined), -3, "-7 / 2");
    DEFINED(sce_seam_div(7, -2, &defined), -3, "7 / -2");
    DEFINED(sce_seam_div(SCE_SEAM_INT_MIN, 1, &defined), SCE_SEAM_INT_MIN, "min / 1");
    DEFINED(sce_seam_div(SCE_SEAM_INT_MAX, -1, &defined), SCE_SEAM_INT_MIN + 1, "max / -1");
    UNDEFINED(sce_seam_div(7, 0, &defined), "7 / 0");
    UNDEFINED(sce_seam_div(0, 0, &defined), "0 / 0");
    UNDEFINED(sce_seam_div(SCE_SEAM_INT_MIN, -1, &defined), "min / -1");

    DEFINED(sce_seam_rem(7, 2, &defined), 1, "7 % 2");
    DEFINED(sce_seam_rem(-7, 2, &defined), -1, "-7 % 2");
    DEFINED(sce_seam_rem(7, -2, &defined), 1, "7 % -2");
    DEFINED(sce_seam_rem(SCE_SEAM_INT_MIN, 1, &defined), 0, "min % 1");
    UNDEFINED(sce_seam_rem(7, 0, &defined), "7 % 0");
    UNDEFINED(sce_seam_rem(SCE_SEAM_INT_MIN, -1, &defined), "min % -1");
}

// An operation that has a value leaves the flag as it found it, so a clause
// that evaluated one operation of no value does not hold whatever follows.
static void an_operation_of_a_value_never_sets_the_flag(void) {
    bool defined = false;
    CHECK(sce_seam_add(1, 2, &defined) == 3 && !defined, "a sum set the flag");
    CHECK(sce_seam_sub(1, 2, &defined) == -1 && !defined, "a difference set the flag");
    CHECK(sce_seam_mul(2, 2, &defined) == 4 && !defined, "a product set the flag");
    CHECK(sce_seam_div(4, 2, &defined) == 2 && !defined, "a quotient set the flag");
    CHECK(sce_seam_rem(5, 2, &defined) == 1 && !defined, "a remainder set the flag");
    CHECK(sce_seam_neg(1, &defined) == -1 && !defined, "a negation set the flag");
    CHECK(sce_seam_index(0, 1u, &defined) == 0u && !defined, "a place set the flag");
    const uint8_t bytes[2] = {1u, 2u};
    CHECK(sce_seam_slice(sce_seam_view(bytes, 2u), 0, 2, &defined).len == 2u && !defined, "a part set the flag");
}

// A byte string is read no further than its buffer, and a text no further than
// its bound nor past its terminator.
static void a_byte_string_and_a_text_are_read_inside_their_buffers(void) {
    const uint8_t buffer[4] = {9u, 8u, 7u, 6u};
    CHECK(sce_seam_bytes(buffer, 3u, sizeof(buffer)).len == 3u, "three bytes of four are not three");
    CHECK(sce_seam_bytes(buffer, 4u, sizeof(buffer)).len == 4u, "a full buffer is not its bound");
    CHECK(sce_seam_bytes(buffer, 5u, sizeof(buffer)).len == 4u, "a length past the bound is read past it");
    CHECK(sce_seam_bytes(buffer, SIZE_MAX, sizeof(buffer)).len == 4u, "the greatest length is read past the bound");
    CHECK(sce_seam_bytes(buffer, 0u, sizeof(buffer)).data == buffer, "a byte string is not at its buffer");

    const char terminated[5] = {'a', 'b', '\0', 'c', '\0'};
    CHECK(sce_seam_text(terminated, 4u).len == 2u, "a text is read past its terminator");
    const char unterminated[4] = {'a', 'b', 'c', 'd'};
    CHECK(sce_seam_text(unterminated, 4u).len == 4u, "a text of no terminator is not read to its bound");
    CHECK(sce_seam_text(unterminated, 0u).len == 0u, "a text of no room holds a byte");
    CHECK(sce_seam_text("", 8u).len == 0u, "the empty text holds a byte");
}

static void two_byte_strings_are_the_same_where_their_bytes_are(void) {
    const uint8_t a[3] = {1u, 2u, 3u};
    const uint8_t b[3] = {1u, 2u, 3u};
    const uint8_t c[3] = {1u, 2u, 4u};
    CHECK(sce_seam_same_bytes(sce_seam_view(a, 3u), sce_seam_view(b, 3u)), "equal bytes differ");
    CHECK(!sce_seam_same_bytes(sce_seam_view(a, 3u), sce_seam_view(c, 3u)), "a last byte is not compared");
    CHECK(!sce_seam_same_bytes(sce_seam_view(a, 2u), sce_seam_view(b, 3u)), "a prefix is the whole");
    CHECK(sce_seam_same_bytes(sce_seam_view(a, 2u), sce_seam_view(c, 2u)), "equal prefixes differ");
    CHECK(sce_seam_same_bytes(sce_seam_view(a, 0u), sce_seam_view(c, 0u)), "two empty byte strings differ");

    const uint16_t first[2] = {513u, 7u};
    const uint16_t second[2] = {513u, 7u};
    const uint16_t third[2] = {513u, 8u};
    CHECK(sce_seam_items(first, sizeof(first)).len == sizeof(first), "an array is not read as its bytes");
    CHECK(sce_seam_same_bytes(sce_seam_items(first, sizeof(first)), sce_seam_items(second, sizeof(second))),
          "equal arrays differ");
    CHECK(!sce_seam_same_bytes(sce_seam_items(first, sizeof(first)), sce_seam_items(third, sizeof(third))),
          "arrays of another last element are the same");
}

// A part of a byte string lies within it or has no value; one that has none is
// read as the empty byte string, so nothing outside the buffer is read.
static void a_part_of_a_byte_string_lies_within_it_or_has_no_value(void) {
    const uint8_t buffer[4] = {9u, 8u, 7u, 6u};
    const sce_seam_view_t whole = sce_seam_view(buffer, 4u);
    bool defined = true;

    sce_seam_view_t part = sce_seam_slice(whole, 1, 3, &defined);
    CHECK(defined && part.len == 2u && part.data == buffer + 1, "bytes 1 up to 3 are not two bytes at 1");
    part = sce_seam_slice(whole, 0, 4, &defined);
    CHECK(defined && part.len == 4u && part.data == buffer, "the whole is not a part of itself");
    part = sce_seam_slice(whole, 4, 4, &defined);
    CHECK(defined && part.len == 0u, "the empty part at the end has no value");
    part = sce_seam_slice(whole, 2, 2, &defined);
    CHECK(defined && part.len == 0u, "an empty part inside has no value");

    defined = true;
    part = sce_seam_slice(whole, 0, 5, &defined);
    CHECK(!defined && part.len == 0u, "a part past the end has a value");
    defined = true;
    part = sce_seam_slice(whole, 3, 2, &defined);
    CHECK(!defined && part.len == 0u, "a part that ends before it starts has a value");
    defined = true;
    part = sce_seam_slice(whole, -1, 2, &defined);
    CHECK(!defined && part.len == 0u, "a part from before the start has a value");
    defined = true;
    part = sce_seam_slice(whole, 5, 5, &defined);
    CHECK(!defined && part.len == 0u, "an empty part past the end has a value");
    defined = true;
    part = sce_seam_slice(whole, 0, one << 100, &defined);
    CHECK(!defined && part.len == 0u, "a part to a place no size holds has a value");
}

// A place of an array is one of its elements or has no value; one that has
// none is read as the first, so nothing outside the array is read.
static void a_place_of_an_array_is_one_of_its_elements_or_has_no_value(void) {
    bool defined = true;
    CHECK(sce_seam_index(0, 3u, &defined) == 0u && defined, "the first place has no value");
    CHECK(sce_seam_index(2, 3u, &defined) == 2u && defined, "the last place has no value");
    CHECK(sce_seam_index(3, 3u, &defined) == 0u && !defined, "the place past the last has a value");
    defined = true;
    CHECK(sce_seam_index(-1, 3u, &defined) == 0u && !defined, "the place before the first has a value");
    defined = true;
    CHECK(sce_seam_index(one << 100, 3u, &defined) == 0u && !defined, "a place no size holds has a value");
    defined = true;
    CHECK(sce_seam_index(0, 0u, &defined) == 0u && !defined, "an array of no element has a place");
}

#endif  // SCE_SEAM_CHECKED_CALLS

int main(void) {
    a_contract_fault_names_its_clause_and_answers_false();
    a_timeout_fault_holds_both_times_and_no_clause();
    the_time_a_call_took_is_never_below_zero();
    the_place_of_an_answer_is_cleared_and_nothing_beside_it();
    a_byte_string_is_handed_out_with_the_length_the_body_gave();
    a_text_is_handed_out_ended_inside_the_caller_s_buffer();
#ifdef SCE_SEAM_CHECKED_CALLS
    a_sum_and_a_difference_have_a_value_inside_the_128_bits();
    a_negation_has_a_value_but_of_the_least_integer();
    a_product_has_a_value_inside_the_128_bits();
    a_quotient_and_a_remainder_have_a_value_but_by_zero();
    an_operation_of_a_value_never_sets_the_flag();
    a_byte_string_and_a_text_are_read_inside_their_buffers();
    two_byte_strings_are_the_same_where_their_bytes_are();
    a_part_of_a_byte_string_lies_within_it_or_has_no_value();
    a_place_of_an_array_is_one_of_its_elements_or_has_no_value();
#endif
    if (failures != 0) {
        (void)fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
#ifdef SCE_SEAM_CHECKED_CALLS
    (void)puts("seam call: ok");
#else
    (void)puts("seam call: ok (this compiler has no 128-bit integer, so no clause is read here)");
#endif
    return 0;
}

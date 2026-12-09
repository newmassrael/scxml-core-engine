/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael */
/*
 * SCE C runtime — spellings that differ between C and C++.
 *
 * Every public header under `sce/`, and every header the C11 backend
 * generates, wraps its declarations in `#ifdef __cplusplus extern "C"`.
 * That wrapper is a contract: the same generated state machine an MCU
 * compiles as C11 is linkable from a C++ application on the AP side.
 * A contract of that shape is worth exactly what the compiler enforces,
 * and a single C-only keyword anywhere in the header voids it for the
 * whole file — `extern "C"` only fixes linkage, it does not make C
 * syntax parse as C++.
 *
 * `_Static_assert` is that keyword. C++ spells the same declaration
 * `static_assert`, so a header writing the C form stops compiling the
 * moment a C++ translation unit includes it, and it fails with a parse
 * error at the assertion rather than a diagnostic naming the real
 * problem. Deleting the assertions would trade a loud failure for a
 * silent one: the layout invariants they pin (slot-state discriminants,
 * bitmap widths, handle offsets) are what keep a generated pool header
 * and its consumers agreeing on wire layout.
 *
 * So the spelling is centralised here instead. `SCE_STATIC_ASSERT` is
 * correct in both languages, which means the invariants stay checked on
 * every consumer rather than only on the ones that speak C.
 *
 * This header includes nothing. It is safe in freestanding mode and
 * therefore usable from both `sce_c_runtime` and `sce_forge_runtime_c`,
 * whose policy (SCE_FORGE.md 2.1) admits only freestanding-safe headers.
 *
 * Comments here are block comments rather than the `//` form its
 * siblings use. Unlike them, this header carries a pre-C99 lowering
 * below, and a `//` comment would make the header itself unparseable
 * under `-std=c89 -Wpedantic`, leaving that lowering unreachable in
 * exactly the configuration it exists to serve.
 */

#ifndef SCE_PORTABILITY_H
#define SCE_PORTABILITY_H

/*
 * Compile-time assertion, spelled for whichever language is compiling.
 *
 * Three lowerings, in the order the preprocessor should prefer them:
 *
 *   * C++ (any standard from C++11): `static_assert`. C++17 and later
 *     also admit the single-argument form, but the two-argument form
 *     compiles under every C++ standard SCE targets and keeps the
 *     message text, so it is the one used.
 *
 *   * C11 and later: `_Static_assert`, the keyword this macro exists
 *     to stop headers from writing directly.
 *
 *   * Anything older: no keyword exists, so the check lowers to a
 *     negative-array-size typedef. Every conforming C compiler must
 *     diagnose an array declared with a negative bound, so the
 *     invariant is still verified rather than quietly dropped. What is
 *     lost is the message text, which no pre-C11 lowering can carry;
 *     the typedef name embeds the source line so the diagnostic still
 *     points at the assertion that failed.
 *
 * The last arm is a safety net, not a support claim: `sce_c_runtime`
 * and `sce_forge_runtime_c` both declare `c_std_11`. It exists because
 * an invariant that silently stops being checked is worse than one that
 * was never written — a consumer compiling this header on an older
 * toolchain gets a hard error at the drifted assertion instead of a
 * build that passes while the layout contract has already broken.
 */
#if defined(__cplusplus)
#define SCE_STATIC_ASSERT(cond, msg) static_assert(cond, msg)
#elif defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
#define SCE_STATIC_ASSERT(cond, msg) _Static_assert(cond, msg)
#else
/* Two levels of indirection so `__LINE__` expands before pasting. */
#define SCE_STATIC_ASSERT_PASTE_(a, b) a##b
#define SCE_STATIC_ASSERT_PASTE(a, b) SCE_STATIC_ASSERT_PASTE_(a, b)
#define SCE_STATIC_ASSERT(cond, msg)                                                                                   \
    typedef char SCE_STATIC_ASSERT_PASTE(sce_static_assert_line_, __LINE__)[(cond) ? 1 : -1]
#endif

/*
 * Alignment, spelled for whichever language is compiling.
 *
 * The same argument `SCE_STATIC_ASSERT` makes: C11 spells these
 * `_Alignas` / `_Alignof`, C++11 spells them `alignas` / `alignof`, and
 * neither keyword parses as the other. A generated header writing the C
 * form directly would stop compiling for every C++ consumer, which is
 * the contract the `extern "C"` wrapper exists to keep.
 *
 * These carry the DMA alignment of a `buffer-pool` slot.
 * `__attribute__((aligned(n)))` on the storage variable is the other
 * half of that contract, and it is not a substitute: it is GCC-family
 * syntax, and the host builds that verify
 * these headers compile it with `-D__attribute__(x)=`, which erases the
 * attribute and with it any alignment the emitted code depends on. A
 * standard alignment specifier on the slot type survives that erasure
 * and travels to toolchains outside the GCC family.
 *
 * Pre-C11 gets no lowering. Unlike an assertion, alignment cannot
 * degrade to a weaker check that still catches drift — a slot laid out
 * without it is silently misaligned, and DMA into a misaligned buffer
 * fails as corrupted data rather than as a diagnostic. `#error` is the
 * honest outcome: the two runtimes that ship these headers both declare
 * `c_std_11`, so reaching this arm means a consumer is building in a
 * configuration where the emitted pool cannot be made correct.
 */
#if defined(__cplusplus)
#define SCE_ALIGNAS(n) alignas(n)
#define SCE_ALIGNOF(t) alignof(t)
#elif defined(__STDC_VERSION__) && __STDC_VERSION__ >= 201112L
#define SCE_ALIGNAS(n) _Alignas(n)
#define SCE_ALIGNOF(t) _Alignof(t)
#else
#error                                                                                                                 \
    "SCE requires C11 or C++11 for alignment specifiers; buffer-pool slot alignment cannot be expressed on this toolchain"
#endif

/*
 * A result the caller must read: `warn_unused_result`, on C and C++, GCC
 * and Clang alike, and nothing on a compiler that does not know it.
 *
 * It is how a header states MISRA C:2012 Rule 17.7 in a form a compiler
 * enforces. `sce/sample.h` states its borrow contract with it, and every
 * machine the C11 backend generates states with it that a start can be
 * refused (`<machine>_start_status_t`, docs/adr/0096). Here rather than in
 * either of them because both include this header, and a generated machine
 * includes nothing of `sce/sample.h`.
 *
 * GCC does not let a `(void)` cast discard such a result. That is the
 * point: a caller that has nothing to do with a refused start still says
 * what happens to the machine it did not get.
 */
#if defined(__has_attribute)
#if __has_attribute(warn_unused_result)
#define SCE_WARN_UNUSED __attribute__((warn_unused_result))
#else
#define SCE_WARN_UNUSED
#endif
#else
#define SCE_WARN_UNUSED
#endif

/*
 * The end of a path the generated code proved no value reaches: a narrowing
 * that tested every case of a union, or a read the start site already checked.
 * Reaching it is a defect between two halves of generated code, and the program
 * stops there rather than hand on a value it does not hold.
 *
 * Not `abort()`: that is the hosted library's, and a machine's core calls none
 * of it (docs/adr/0110, D1). GCC and Clang stop with a trap instruction, which
 * needs no library and no seam; any other compiler stops by never leaving.
 * Either way the statement after it is never reached, so a function that ends
 * in it returns nothing there.
 */
#if defined(__GNUC__) || defined(__clang__)
#define SCE_UNREACHED() __builtin_trap()
#else
#define SCE_UNREACHED()                                                                                                \
    for (;;) {                                                                                                         \
    }
#endif

/*
 * A pointer through which a function writes what no other pointer of the call
 * reaches: `restrict`, spelled for whichever language is compiling.
 *
 * The same argument `SCE_STATIC_ASSERT` makes. C99 and later spell it
 * `restrict`; C++ has no such keyword, and a generated header that wrote it
 * would stop compiling for every C++ consumer, the contract its
 * `extern "C"` wrapper exists to keep. GCC, Clang and MSVC all take
 * `__restrict` in C++ with the meaning C gives `restrict`.
 *
 * It qualifies the place a generated algorithm writes the value it returns,
 * `sce_out_` (docs/adr/0175, D11): no argument of the call overlaps it, since
 * the body writes the place part by part while it still reads its arguments.
 * Any other C++ compiler, and C before C99, get nothing. The qualifier states
 * a rule the caller keeps either way, so dropping it loses an optimisation and
 * a diagnostic (GCC's `-Wrestrict` on one pointer handed twice), never a value.
 */
#if defined(__cplusplus)
#if defined(__GNUC__) || defined(__clang__) || defined(_MSC_VER)
#define SCE_RESTRICT __restrict
#else
#define SCE_RESTRICT
#endif
#elif defined(__STDC_VERSION__) && __STDC_VERSION__ >= 199901L
#define SCE_RESTRICT restrict
#else
#define SCE_RESTRICT
#endif

#endif /* SCE_PORTABILITY_H */

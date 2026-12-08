// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael
//
// §scxml-6.2 delayed-send clock primitive (sce-c-core tier).
//
// Generated C11 state machines reference `_sce_clock_now_ms` to drive the
// scheduled-event queue (`scheduled_pop_ready` / `_tick`); the symbol is
// resolved at link time by whichever implementation tier the consumer
// links in:
//
//   - `sce_c_runtime_posix` (backends/c/runtime/posix/clock.c) — POSIX
//     `clock_gettime(CLOCK_MONOTONIC)` reference impl. Default for the
//     W3C 204 conformance runner and any host-compatible consumer.
//
//   - Downstream `sce_c_runtime_<target>` (e.g. lwip, FreeRTOS) — bare-
//     metal / RTOS implementations supplied by the consumer's link
//     tree. Must satisfy the contract:
//
//   * Returns a monotonically non-decreasing millisecond counter.
//   * Origin is implementation-defined (epoch-since-boot, since-startup,
//     etc.); the generated code only ever takes deltas.
//   * Callable from several threads at once: a machine reads it on its
//     owner (ARCHITECTURE.md "Engine Threading"), and the machines of one
//     image may have different owners.
//
// The machine's clock counts microseconds (docs/adr/0134), and this counter is
// read as its whole milliseconds times a thousand: a tick source coarser than a
// delay reaches the delay's deadline at its next step, so a delayed event is
// late by at most one step of it and never early. A host that reads a finer
// source installs it per instance with `sce_clock_source_us`.
//
// Pre-1.0: this contract may evolve before SCE 1.0 (per
// `feedback_pre_release_no_compat.md`); downstream impls re-link
// against new releases.

#ifndef SCE_CLOCK_H
#define SCE_CLOCK_H

#include <stdbool.h>
// `NULL`, for the `read == NULL` default below. Neither <stdbool.h> nor
// <stdint.h> declares it, and this header opens `extern "C"` for C++
// consumers — where an undeclared `NULL` is an error rather than a warning
// (`c11_headers_are_cxx_consumable`).
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

uint64_t _sce_clock_now_ms(void);

// A reading function the host supplies, in microseconds since an origin of its
// own choosing. Must be non-decreasing, for the reason on `sce_clock_t`.
typedef uint64_t (*sce_clock_read_us_fn)(void *user_data);

// `ms` milliseconds in the clock's microseconds, held at the largest count
// rather than wrapped.
static inline uint64_t sce_clock_us_of_ms(uint64_t ms) {
    return ms > UINT64_MAX / 1000u ? UINT64_MAX : ms * 1000u;
}

// The whole milliseconds a wait of `us` microseconds lasts, rounded up: what a
// host that sleeps in milliseconds waits so as to wake no earlier than the
// deadline.
static inline uint64_t sce_clock_ms_ceil(uint64_t us) {
    return us / 1000u + (us % 1000u != 0u ? 1u : 0u);
}

// The deadline `wait_us` after `now_us`, held at the clock's maximum rather
// than wrapped, so the largest wait a delay can name is not one in the past.
static inline uint64_t sce_clock_deadline(uint64_t now_us, uint64_t wait_us) {
    return wait_us > UINT64_MAX - now_us ? UINT64_MAX : now_us + wait_us;
}

// §scxml-6.2.2: where a generated machine reads "now" from.
//
// The clause says a delay "indicates how long the processor should wait before
// dispatching the message", and says nothing about where the processor reads
// the time from. Leaving that hardwired to `_sce_clock_now_ms()` answers a
// question the spec left to the host, and answers it the one way that cannot be
// reproduced: a host descheduled between two statements of the same `<onentry>`
// gets two different readings for one instant, and the deadlines it computes
// from them can order the sends differently on every run.
//
// `_sce_clock_now_ms()` remains the default and stays the link-time seam a
// bare-metal consumer wires its tick source into — one clock for the image.
// This struct is the per-instance seam beside it: a value on the machine, so
// one generated machine serves a host on the wall clock and a host that owns
// time outright, chosen at run time rather than at link time.
//
// Zero-initialised means the default, which is what `_init`'s `memset` leaves.
typedef struct sce_clock {
    // NULL: read the link-time `_sce_clock_now_ms()`.
    sce_clock_read_us_fn read_us;
    void *user_data;
    // true: `now_us` below IS the time, in microseconds, and only the host
    // moves it.
    bool manual;
    uint64_t now_us;
} sce_clock_t;

// The default: the link-time monotonic clock.
static inline sce_clock_t sce_clock_monotonic(void) {
    sce_clock_t clock = {NULL, NULL, false, 0u};
    return clock;
}

// Host-owned time, starting at `start_us` microseconds. A machine driven through one of
// these reaches the same configuration on every run regardless of what else the
// machine it runs on is doing, which is what a simulation, a replay, a
// discrete-event scheduler and a deterministic test all need.
static inline sce_clock_t sce_clock_manual(uint64_t start_us) {
    sce_clock_t clock = {NULL, NULL, true, start_us};
    return clock;
}

// A host-supplied reading function, in microseconds — an RTOS tick counter
// reached through a different symbol, a media clock, a simulation running faster
// than real time.
static inline sce_clock_t sce_clock_source_us(sce_clock_read_us_fn read_us, void *user_data) {
    sce_clock_t clock = {read_us, user_data, false, 0u};
    return clock;
}

// Read `clock`, in microseconds. Never called by a host directly — the
// generated machine reads its own clock once per turn (see the generated
// `_set_clock` doc).
static inline uint64_t sce_clock_read(const sce_clock_t *clock) {
    if (clock->manual) {
        return clock->now_us;
    }
    if (clock->read_us != NULL) {
        return clock->read_us(clock->user_data);
    }
    return sce_clock_us_of_ms(_sce_clock_now_ms());
}

// The reading function behind `sce_clock_following`.
static inline uint64_t sce_clock_read_followed(void *followed) {
    return sce_clock_read((const sce_clock_t *)followed);
}

// A clock that reads another one, which must outlive it. §scxml-6.4: an
// invoked session runs in its parent's time — a `<send delay>` it arms is a
// wait on the same clock the parent's own delays wait on — so a parent hands
// its child this, over its own clock. A parent on host-owned time would
// otherwise have a child that ran on the wall, whose delays a host advancing
// time never reached.
static inline sce_clock_t sce_clock_following(const sce_clock_t *followed) {
    return sce_clock_source_us(sce_clock_read_followed, (void *)followed);
}

#ifdef __cplusplus
}
#endif

#endif  // SCE_CLOCK_H

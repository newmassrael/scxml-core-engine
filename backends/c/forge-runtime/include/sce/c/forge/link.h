/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2025 newmassrael */

/*
 * SCE Forge — byte-stream link contract (C11).
 *
 * Mirrors the Rust trait surface at `backends/rust/link-runtime/src/lib.rs`
 * (SCE Protocol-Synthesis RFC §synth-5-C). For C11 the polymorphic surface
 * uses the canonical Linux-kernel "trait in C" pattern: a per-instance
 * `sce_forge_link_t` carrying a pointer to a shared `const
 * sce_forge_link_ops_t` vtable plus the driver's per-instance state.
 * The const ops table can live in flash/ROM on MCU targets — only
 * the `void *self` and ops pointer cost RAM per instance.
 *
 * This header ships the contract surface only, plus a
 * generated wrapper struct per `<scxml sce:kind="link">` declaration.
 * Real per-platform impls (`sce_link_runtime_lwip` /
 * `sce_link_runtime_tokio` / QNX) live downstream
 * and supply concrete `sce_forge_link_ops_t` tables.
 *
 * Borrowed-slice lifetime (RFC §synth-5-C):
 *   The `data` pointer in `sce_forge_link_rx_frame_t` is owned by
 *   the impl and remains valid until the next call to `ops->rx`
 *   on the same instance. Callers must consume the bytes before
 *   the next poll. Buffer-pool-backed impls re-use this contract
 *   by backing the slice with a slot reference instead of a `Vec`.
 */

#ifndef SCE_C_FORGE_LINK_H
#define SCE_C_FORGE_LINK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* TX submission outcome. Mirrors the Rust `Result<(), LinkError>`
 * variants — `OK` is the success case, the others are the
 * `LinkError::Driver` / `LinkError::Backpressure` siblings. */
typedef enum {
    SCE_FORGE_LINK_OK = 0,
    /* Driver-level send failure (socket closed, ENOBUFS, ECONNRESET,
     * or platform-specific equivalents). */
    SCE_FORGE_LINK_ERR_DRIVER = 1,
    /* Outbound buffer is full and the link's `<sce:backpressure>`
     * policy is `block` or `drop` — the caller must retry or the
     * frame is dropped per policy. */
    SCE_FORGE_LINK_ERR_BACKPRESSURE = 2,
} sce_forge_link_status_t;

/* Borrowed-slice frame view returned by `ops->rx`. The `data`
 * pointer is owned by the impl — see the lifetime contract in the
 * file header. */
typedef struct {
    const uint8_t *data;
    size_t len;
} sce_forge_link_rx_frame_t;

/* Borrowed-slice frame queued through `ops->tx`. Same lifetime
 * contract as RX: the slice must outlive the call. */
typedef struct {
    const uint8_t *data;
    size_t len;
} sce_forge_link_tx_frame_t;

/* Pull the next decoded frame, if any is available without blocking.
 * Returns `true` and populates `*out` when a frame is ready; returns
 * `false` and leaves `*out` untouched when the underlying driver has
 * no pending bytes. The SCE-generated link wrapper polls in the
 * SCXML interpreter's idle slot. */
typedef bool (*sce_forge_link_rx_fn)(void *self, sce_forge_link_rx_frame_t *out);

/* Submit a frame for transmission. The implementation must honor
 * the link's `<sce:backpressure>` policy — `drop` returns
 * `SCE_FORGE_LINK_ERR_BACKPRESSURE` (the SCE-side wrapper ignores
 * it), `block` blocks until the driver accepts the frame. */
typedef sce_forge_link_status_t (*sce_forge_link_tx_fn)(void *self, sce_forge_link_tx_frame_t frame);

/* Budget-aware tick hook (SCE Protocol-Synthesis RFC §synth-5-N).
 * The cooperative scheduler invokes `poll(self, deadline_us)` once
 * per tick per link, with `deadline_us` capped to the deploy.yaml
 * `scheduler.per_link_budget_us` value the scheduler codegen (item C10) pins as
 * the per-machine `PER_LINK_BUDGET_US` macro. Implementations use
 * the deadline to bound internal work — drain wire bytes, decode
 * frames into an internal queue, run housekeeping. Decoded frames
 * are then retrieved via `ops->rx` from the driver's internal queue.
 * Split-responsibility (poll for work, rx for retrieval) keeps the
 * scheduler tick loop minimal. Required field (no NULL fallback)
 * per the pre-release no-shim rule. A no-op body is acceptable when
 * the driver pumps RX from a separate ISR / task — set the field
 * to a function that returns immediately. */
typedef void (*sce_forge_link_poll_fn)(void *self, uint32_t deadline_us);

/* The receive side of a world that writes where it is told (docs/adr/0111,
 * amendment of 2026-12-08), beside the table below until a seam `link_rx`
 * declares both: what a link pumped over its receive pool asks its world.
 * Write what is pending at the front of `room`, `room_len` bytes, and answer
 * true with how many bytes were taken off the wire in `*len`; false when
 * nothing is pending. Never waits.
 *
 * Of a stream they are its next bytes, at least one and no more than the room
 * holds: what the room has no place for stays with the world. Of datagrams
 * they are the next one, whole: one longer than the room is answered by its
 * own length, the room holding its front, and the rest of it is gone. */
typedef bool (*sce_forge_link_fill_fn)(void *self, uint8_t *room, size_t room_len, size_t *len);

/* Shared, const-qualifiable vtable. Per RFC §synth-5-J-1 + the watching-
 * zenoh MCU consumer, this lives in `.rodata` (flash/ROM on MCU)
 * so per-instance RAM cost is just `sizeof(void *) + sizeof(void *)`. */
typedef struct {
    sce_forge_link_rx_fn rx;
    sce_forge_link_tx_fn tx;
    sce_forge_link_poll_fn poll;
} sce_forge_link_ops_t;

/* Per-instance link handle. `ops` is the shared driver vtable;
 * `self` is the per-instance state (downstream `sce_link_runtime_<os>`
 * driver context). The generated `<snake>_link_t` wrapper composes
 * one of these by value. */
typedef struct {
    const sce_forge_link_ops_t *ops;
    void *self;
} sce_forge_link_t;

#ifdef __cplusplus
} /* extern "C" */
#endif

#endif /* SCE_C_FORGE_LINK_H */

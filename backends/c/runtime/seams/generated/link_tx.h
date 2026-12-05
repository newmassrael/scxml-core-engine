// SCE-GENERATED — DO NOT EDIT
// source-hash: 8696fd319569605d5d5c0ad6f6807f2df38e5a90a1d12f66104e584f8118375f
// source: link_tx.scxml
// SCE-MAP: link_tx.scxml:22 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_FORGE_LINK_TX_H
#define SCE_FORGE_LINK_TX_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "sce/forge/bytes.h"
#include "tx_result.h"
#include "init_outcome.h"

#ifdef __cplusplus
extern "C" {
#endif

#ifndef SCE_STATIC_BYTES_64
#define SCE_STATIC_BYTES_64
/* SCE Accepted Subset §2.15: a `bytes` of at most 64 bytes. */
typedef struct {
    uint8_t data[64];
    size_t len;
} sce_static_bytes_64_t;

static inline sce_static_bytes_64_t sce_static_bytes_64_of(sce_forge_bytes_view_t bytes) {
    sce_static_bytes_64_t value = { { 0 }, 0 };
    for (size_t i = 0; i < bytes.len && i < 64u; ++i) {
        value.data[i] = bytes.data[i];
    }
    value.len = bytes.len < 64u ? bytes.len : 64u;
    return value;
}
#endif

/* A `bytes[frame_max=64]`, named by the limit `frame_max`, not by its number, so code
 * that names it compiles unchanged at every number a deployment gives the limit. */
typedef sce_static_bytes_64_t link_tx_bytes_frame_max_t;

static inline link_tx_bytes_frame_max_t link_tx_bytes_frame_max_of(sce_forge_bytes_view_t bytes) {
    return sce_static_bytes_64_of(bytes);
}

/* The world below the seam `link_tx` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct link_tx_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `sent`, `bytes[frame_max=64]`, initially empty.
 * - `frames`, `uint64`, initially `0`.
 */
typedef struct link_tx_world link_tx_world_t;

/* The handle `frame_buffer`: a value the world gives and takes back, a pointer to the
 * struct only the world completes, NULL where an optional handle is none. An
 * implementation holds it and neither reads through it nor computes with it. */
typedef struct link_tx_frame_buffer *link_tx_frame_buffer_t;

/* The world call `transmit`.
 *
 * Ensures `result === tx_result.sent ? sent === bytes : sent === old(sent)`.
 * Ensures `result === tx_result.sent ? frames === old(frames) + 1 : frames === old(frames)`.
 */
TxResult_t link_tx_world_transmit(link_tx_world_t *world, const link_tx_bytes_frame_max_t *bytes);

/* The implementation of the seam `link_tx` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct link_tx`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct link_tx link_tx_t;

/* The initialisation: its success with the implementation's state made in `*self`, whose abstraction is `link_tx_initial_state()`, or the declared failure the world refused it with, `*self` made of nothing.
 *
 * Fails with `refused`, a declared failure the caller handles.
 */
InitOutcome_t link_tx_init(link_tx_t *self, link_tx_world_t *world);

/* The operation `tx`.
 *
 * Requires `open`.
 *
 * Ensures `result === tx_result.sent ? world.sent === frame : world.sent === old(world.sent)`.
 * Ensures `result === tx_result.sent ? world.frames === old(world.frames) + 1 : world.frames === old(world.frames)`.
 */
TxResult_t link_tx_tx(link_tx_t *self, link_tx_world_t *world, const link_tx_bytes_frame_max_t *frame);

/* The abstract state of the seam `link_tx` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `open`, `bool`, initially `true`.
 */
typedef struct link_tx_state {
    bool open;
} link_tx_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline link_tx_state_t link_tx_initial_state(void) {
    link_tx_state_t state = { .open = true };
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
link_tx_state_t link_tx_abstract(const link_tx_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool link_tx_invariant(const link_tx_t *self);

#ifdef __cplusplus
}
#endif

#endif  /* SCE_FORGE_LINK_TX_H */

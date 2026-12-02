// SCE-MAP: every_form:13 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_FORGE_EVERY_FORM_H
#define SCE_FORGE_EVERY_FORM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include "sce/forge/bytes.h"
#include "tx_result.h"
#include "init_outcome.h"

#ifdef __cplusplus
extern "C" {
#endif

#ifndef SCE_STATIC_BYTES_16
#define SCE_STATIC_BYTES_16
/* SCE Accepted Subset §2.15: a `bytes` of at most 16 bytes. */
typedef struct {
    uint8_t data[16];
    size_t len;
} sce_static_bytes_16_t;

static inline sce_static_bytes_16_t sce_static_bytes_16_of(sce_forge_bytes_view_t bytes) {
    sce_static_bytes_16_t value = { { 0 }, 0 };
    for (size_t i = 0; i < bytes.len && i < 16u; ++i) {
        value.data[i] = bytes.data[i];
    }
    value.len = bytes.len < 16u ? bytes.len : 16u;
    return value;
}
#endif

/* A `list<uint8>[3..3]`: its 3 elements held in a struct, so it is passed and returned as one value. */
typedef struct {
    uint8_t items[3];
} every_form_uint8_array_3_t;

/* The world below the seam `every_form` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct every_form_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `sent`, `bytes[16]`, initially empty.
 * - `lent`, `uint8`, initially `0`.
 */
typedef struct every_form_world every_form_world_t;

/* The handle `frame_buffer`: a value the world gives and takes back, a pointer to the
 * struct only the world completes, NULL where an optional handle is none. An
 * implementation holds it and neither reads through it nor computes with it. */
typedef struct every_form_frame_buffer *every_form_frame_buffer_t;

/* The world call `borrow`.
 *
 * Ensures `lent >= old(lent)`.
 */
every_form_frame_buffer_t every_form_world_borrow(every_form_world_t *world);

/* The world call `release`.
 *
 * Requires `lent > 0`.
 *
 * Ensures `lent + 1 === old(lent)`.
 */
void every_form_world_release(every_form_world_t *world, every_form_frame_buffer_t buffer);

/* The implementation of the seam `every_form` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct every_form`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct every_form every_form_t;

/* The initialisation: its success with the implementation's state made in `*self`, whose abstraction is `every_form_initial_state()`, or the declared failure the world refused it with, `*self` made of nothing.
 *
 * Requires `budget > 0`.
 *
 * Ensures `result === init_outcome.ready ? world.lent === 0 : true`.
 *
 * Fails with `refused`, a declared failure the caller handles.
 */
InitOutcome_t every_form_init(every_form_t *self, every_form_world_t *world, uint32_t budget);

/* The operation `tx`.
 *
 * Requires `open && len(frame) > 2`.
 *
 * Ensures `result === tx_result.sent ? slice(world.sent, 0, 2) === slice(frame, 0, 2) : world.sent === old(world.sent)`.
 * Ensures `last === result && count === old(count) + 1`.
 *
 * Fails with `dropped`, a declared failure the caller handles.
 *
 * Returns within 250 us.
 */
TxResult_t every_form_tx(every_form_t *self, every_form_world_t *world, const sce_static_bytes_16_t *frame);

/* The operation `close`.
 *
 * Ensures `!open`.
 */
void every_form_close(every_form_t *self, every_form_world_t *world);

/* The abstract state of the seam `every_form` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `open`, `bool`, initially `false`.
 * - `count`, `int16`, initially `-3`.
 * - `last`, `enum:tx_result`, initially `dropped`.
 * - `marks`, `list<uint8>[3..3]`, initially `1, 2, 3`.
 */
typedef struct every_form_state {
    bool open;
    int16_t count;
    TxResult_t last;
    every_form_uint8_array_3_t marks;
} every_form_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline every_form_state_t every_form_initial_state(void) {
    every_form_state_t state = { .open = false, .count = -3, .last = TX_RESULT_DROPPED, .marks = { { 1, 2, 3 } } };
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
every_form_state_t every_form_abstract(const every_form_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool every_form_invariant(const every_form_t *self);

#ifdef __cplusplus
}
#endif

#endif  /* SCE_FORGE_EVERY_FORM_H */

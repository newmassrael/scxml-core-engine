// SCE-GENERATED — DO NOT EDIT
// source-hash: 59455158f40fa25e2d038396054f408bb32624dd02696c3f14f0177f84c3c642
// source: monotonic_clock.scxml
// SCE-MAP: monotonic_clock.scxml:17 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_FORGE_MONOTONIC_CLOCK_H
#define SCE_FORGE_MONOTONIC_CLOCK_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* The world below the seam `monotonic_clock` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct monotonic_clock_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `seconds`, `uint32`, initially `0`.
 * - `nanoseconds`, `uint32`, initially `0`.
 * - `samples`, `uint32`, initially `0`.
 */
typedef struct monotonic_clock_world monotonic_clock_world_t;

/* The world call `sample`.
 *
 * Ensures `samples === old(samples) + 1`.
 * Ensures `nanoseconds < 1000000000`.
 * Ensures `seconds * 1000000000 + nanoseconds >= old(seconds) * 1000000000 + old(nanoseconds)`.
 */
void monotonic_clock_world_sample(monotonic_clock_world_t *world);

/* The world call `read_seconds`.
 *
 * Ensures `result === seconds && seconds === old(seconds)`.
 */
uint32_t monotonic_clock_world_read_seconds(monotonic_clock_world_t *world);

/* The world call `read_nanoseconds`.
 *
 * Ensures `result === nanoseconds && nanoseconds === old(nanoseconds)`.
 */
uint32_t monotonic_clock_world_read_nanoseconds(monotonic_clock_world_t *world);

/* The implementation of the seam `monotonic_clock` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct monotonic_clock`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct monotonic_clock monotonic_clock_t;

/* The operation `now_ms`.
 *
 * Ensures `world.samples === old(world.samples) + 1`.
 * Ensures `result === world.seconds * 1000 + world.nanoseconds / 1000000`.
 */
uint64_t monotonic_clock_now_ms(monotonic_clock_t *self, monotonic_clock_world_t *world);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool monotonic_clock_invariant(const monotonic_clock_t *self);

#ifdef __cplusplus
}
#endif

#endif  /* SCE_FORGE_MONOTONIC_CLOCK_H */

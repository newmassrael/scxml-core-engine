// SCE-GENERATED — DO NOT EDIT
// source-hash: cf07cba7e1e87654555ce22fdd04862d257895d82eaa09b668f55391b5e2185a
// source: badge.scxml
// SCE-MAP: badge.scxml:18 :: _forge_body

/* SCE Forge: Auto-generated from Extended SCXML (sce:kind="seam") */
/* Runtime: none */
/* Do not edit — regenerate from the source SCXML file. */

#ifndef SCE_FORGE_BADGE_H
#define SCE_FORGE_BADGE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

#ifndef SCE_STATIC_STRING_8
#define SCE_STATIC_STRING_8
/* SCE Accepted Subset §2.15: a `string` of at most 8 UTF-8 bytes. */
typedef struct {
    char data[8 + 1];
} sce_static_string_8_t;

static inline sce_static_string_8_t sce_static_string_8_of(const char *text) {
    sce_static_string_8_t value = { { 0 } };
    for (size_t i = 0; i < 8u && text[i] != '\0'; ++i) {
        value.data[i] = text[i];
    }
    return value;
}
#endif

/* The world below the seam `badge` (docs/adr/0170, D1 and D2): the calls an
 * implementation makes, each a precondition it keeps and a postcondition it may
 * assume. A deployment completes `struct badge_world` and defines each call, an
 * adapter to its stack below the seam.
 *
 * The world state its contracts read:
 * - `shown`, `string[8]`, initially empty.
 */
typedef struct badge_world badge_world_t;

/* The world call `show`.
 *
 * Ensures `shown === text`.
 */
void badge_world_show(badge_world_t *world, const sce_static_string_8_t *text);

/* The implementation of the seam `badge` (docs/adr/0170, D1 and D2), which a
 * deployment completes as `struct badge`: its fields are handles, NULL for none,
 * fixed arrays of them and values of the abstract state's bounded types. */
typedef struct badge badge_t;

/* The operation `issue`.
 *
 * Requires `len(name) > 0`.
 *
 * Ensures `holder === name && world.shown === name`.
 */
void badge_issue(badge_t *self, badge_world_t *world, const sce_static_string_8_t *name);

/* The operation `read`.
 *
 * Ensures `result === old(holder)`.
 */
sce_static_string_8_t badge_read(badge_t *self, badge_world_t *world);

/* The abstract state of the seam `badge` (docs/adr/0170, D1), what its
 * contracts read of an implementation's state:
 * - `holder`, `string[8]`, initially empty.
 */
typedef struct badge_state {
    sce_static_string_8_t holder;
} badge_state_t;

/* The abstract state before the first operation, each field's `initial`. */
static inline badge_state_t badge_initial_state(void) {
    badge_state_t state = { .holder = { { 0 } } };
    return state;
}

/* `abs` (docs/adr/0170, D3): the abstract state the implementation's state stands
 * for. It reads only fields of the production build. */
badge_state_t badge_abstract(const badge_t *self);

/* `inv` (docs/adr/0170, D3): whether the implementation's state is one a run of
 * it reaches, the representation invariant; an implementation that needs none
 * answers true. It reads only fields of the production build. */
bool badge_invariant(const badge_t *self);

#ifdef __cplusplus
}
#endif

#endif  /* SCE_FORGE_BADGE_H */

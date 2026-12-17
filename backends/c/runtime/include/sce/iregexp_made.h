/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * `regexp(t)` (docs/adr/0149, D3): a text made a value of `regexp[N]` at run time, or the
 * failure that says why it is none, which the statement that makes it raises as
 * error.execution.
 *
 * The check is the one every decode of a field of the type runs (`sce/iregexp.h`), so a value
 * is made exactly where a delivery of the same text is read: a text that is no I-Regexp fails
 * `invalid-regexp`, and one whose automaton has more states than the build's
 * `regexp_nfa_states` fails `regexp-too-large`. The failure is the forge runtime's
 * (`sce/c/forge/algorithm.h`), which a `sce-static` machine records its checked operations
 * in, so this header stands apart from `sce/iregexp.h`, which a payload reader includes
 * with no forge runtime beside it.
 *
 * Header-only, and it allocates nothing: the groups open while the text is read are frames
 * of an array the caller hands, one for each byte of the text the build proves it holds at
 * most.
 */
#ifndef SCE_IREGEXP_MADE_H
#define SCE_IREGEXP_MADE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/c/forge/algorithm.h"
#include "sce/iregexp.h"
#include "sce/text.h"

#if defined(__cplusplus)
extern "C" {
#endif

/* What `regexp(t)` answers: the text, or why it is no regular expression. */
typedef struct {
    const char *value;
    bool ok;
    sce_forge_algorithm_error_t why;
} sce_iregexp_made_t;

/* `text` made a regular expression held to `states`, read with the `frame_cap` frames at
 * `frames`. A text that opens more groups at once than the frames hold has more bytes than
 * the build proved of it, and fails `capacity-exceeded`, as a store past a bound does. */
static inline sce_iregexp_made_t sce_iregexp_made(const char *text, uint64_t states, sce_iregexp_frame_t *frames,
                                                  size_t frame_cap) {
    sce_iregexp_made_t made = {"", false, SCE_FORGE_ALGORITHM_INVALID_REGEXP};
    uint64_t counted = 0u;
    size_t stop = 0u;
    switch (sce_iregexp_check(text, sce_text_length(text), frames, frame_cap, &counted, &stop)) {
    case SCE_IREGEXP_VALID:
        if (counted > states) {
            made.why = SCE_FORGE_ALGORITHM_REGEXP_TOO_LARGE;
            return made;
        }
        made.value = text;
        made.ok = true;
        return made;
    case SCE_IREGEXP_INVALID:
        return made;
    case SCE_IREGEXP_SHORT:
        made.why = SCE_FORGE_ALGORITHM_CAPACITY_EXCEEDED;
        return made;
    }
    return made;
}

/* The text `made` holds, or "" with its failure recorded in `f`, which the statement around
 * it never uses: the take a failing call of `sce_iregexp_made` is spelled with. */
static inline const char *sce_iregexp_made_take(sce_forge_algorithm_failure_t *f, sce_iregexp_made_t made) {
    if (!made.ok) {
        sce_forge_algorithm_fail(f, made.why);
        return "";
    }
    return made.value;
}

#if defined(__cplusplus)
}
#endif

#endif /* SCE_IREGEXP_MADE_H */

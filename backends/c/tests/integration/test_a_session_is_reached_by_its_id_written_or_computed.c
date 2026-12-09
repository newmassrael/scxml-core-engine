// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// W3C SCXML C.1: a target that names a session by its id reaches the sender,
// its parent or a running child, written or computed alike, and any other is
// error.communication (docs/adr/0214, the amendment of 2026-12-09) — C11 AOT, on a manual clock.
//
// Fixture:
// integration_resources/a_session_is_reached_by_its_id_written_or_computed/a_session_is_reached_by_its_id_written_or_computed.scxml
// (canonical, shared with every other channel).
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_c_test(a_session_is_reached_by_its_id_written_or_computed ...)`
// in `backends/c/tests/CMakeLists.txt`.

#include <stdint.h>
#include <stdio.h>

#include "../require_started.h"
#include "a_session_is_reached_by_its_id_written_or_computed_sm.h"

typedef a_session_is_reached_by_its_id_written_or_computed_t sm_t;

typedef bool (*reader_t)(const sm_t *, int64_t *);

int main(void) {
    sm_t sm;
    REQUIRE_STARTED(a_session_is_reached_by_its_id_written_or_computed_init_with_clock(&sm, sce_clock_manual(0u)),
                    A_SESSION_IS_REACHED_BY_ITS_ID_WRITTEN_OR_COMPUTED_START_OK);
    for (int elapsed = 0; elapsed < 1000 && !a_session_is_reached_by_its_id_written_or_computed_is_in_final_state(&sm);
         elapsed += 10) {
        a_session_is_reached_by_its_id_written_or_computed_advance_time_ms(&sm, 10u);
    }

    int ok = 1;
    if (!a_session_is_reached_by_its_id_written_or_computed_ended_in(
            &sm, A_SESSION_IS_REACHED_BY_ITS_ID_WRITTEN_OR_COMPUTED_STATE_DONE)) {
        fprintf(stderr, "FAIL: the run must end in `done`\n");
        ok = 0;
    }

    const struct {
        const char *name;
        reader_t read;
        int64_t want;
    } observed[] = {
        {"selfBare", a_session_is_reached_by_its_id_written_or_computed_self_bare, 1},
        {"selfNamed", a_session_is_reached_by_its_id_written_or_computed_self_named, 1},
        {"selfLocated", a_session_is_reached_by_its_id_written_or_computed_self_located, 1},
        {"parentNamed", a_session_is_reached_by_its_id_written_or_computed_parent_named, 1},
        {"parentLocated", a_session_is_reached_by_its_id_written_or_computed_parent_located, 1},
        {"childLocated", a_session_is_reached_by_its_id_written_or_computed_child_located, 1},
        {"siblingRefused", a_session_is_reached_by_its_id_written_or_computed_sibling_refused, 1},
        {"siblingReached", a_session_is_reached_by_its_id_written_or_computed_sibling_reached, 0},
        {"commErrors", a_session_is_reached_by_its_id_written_or_computed_comm_errors, 6},
        {"afterMissing", a_session_is_reached_by_its_id_written_or_computed_after_missing, 0},
        {"afterMissingLocated", a_session_is_reached_by_its_id_written_or_computed_after_missing_located, 0},
        {"afterNonAscii", a_session_is_reached_by_its_id_written_or_computed_after_non_ascii, 0},
        {"afterNotText", a_session_is_reached_by_its_id_written_or_computed_after_not_text, 0},
        {"afterBarePrefix", a_session_is_reached_by_its_id_written_or_computed_after_bare_prefix, 0},
        {"afterInvokeName", a_session_is_reached_by_its_id_written_or_computed_after_invoke_name, 0},
    };

    for (size_t i = 0; i < sizeof(observed) / sizeof(observed[0]); ++i) {
        int64_t got = -1;
        if (!observed[i].read(&sm, &got) || got != observed[i].want) {
            fprintf(stderr, "FAIL: %s = %lld, want %lld\n", observed[i].name, (long long)got,
                    (long long)observed[i].want);
            ok = 0;
        }
    }
    a_session_is_reached_by_its_id_written_or_computed_destroy(&sm);
    if (!ok) {
        return 1;
    }
    printf("PASS: each session target reached what its id names\n");
    return 0;
}

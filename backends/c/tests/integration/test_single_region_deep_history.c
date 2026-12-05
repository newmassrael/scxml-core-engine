// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a parallel state of one region is
// entered with its region when its own deep history is taken from inside it.
// C11 AOT.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/single_region_deep_history/single_region_deep_history.scxml
// (canonical, shared with the C++ / Rust / Go / Kotlin / Python / Swift channels).
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_c_test(single_region_deep_history ...)`
// in `backends/c/tests/CMakeLists.txt`.

#include <stdio.h>

#include "../require_started.h"
#include "single_region_deep_history_sm.h"

static void send(single_region_deep_history_t *sm, single_region_deep_history_event_t event) {
    single_region_deep_history_event_with_meta_t carrier = {0};
    carrier.event = event;
    single_region_deep_history_raise_external(sm, &carrier);
    single_region_deep_history_run(sm);
}

// The run and its verdict. `main` starts the machine and destroys it, so a
// verdict returned early does not skip the `_destroy` that closes its Lua state.
static int judge(single_region_deep_history_t *sm) {
    single_region_deep_history_run(sm);

    send(sm, SINGLE_REGION_DEEP_HISTORY_EVENT_E);

    // The configuration Appendix D as docs/adr/0191 amends it gives.
    static const struct {
        single_region_deep_history_state_t state;
        const char *name;
        int active;
    } expected[] = {
        {SINGLE_REGION_DEEP_HISTORY_STATE_P, "p", 1},
        {SINGLE_REGION_DEEP_HISTORY_STATE_A, "a", 1},
        {SINGLE_REGION_DEEP_HISTORY_STATE_A1, "a1", 1},
        {SINGLE_REGION_DEEP_HISTORY_STATE_A2, "a2", 0},
    };

    for (size_t i = 0; i < sizeof expected / sizeof expected[0]; ++i) {
        if (single_region_deep_history_in_state(sm, expected[i].state) != (expected[i].active != 0)) {
            fprintf(stderr, "FAIL: after e, %s is %s, and Appendix D as docs/adr/0191 amends it has it %s\n",
                    expected[i].name, expected[i].active ? "inactive" : "active",
                    expected[i].active ? "active" : "inactive");
            return 1;
        }
    }

    send(sm, SINGLE_REGION_DEEP_HISTORY_EVENT_CHECK);

    if (!single_region_deep_history_ended_in(sm, SINGLE_REGION_DEEP_HISTORY_STATE_SETTLED)) {
        // The document lands each clause in a `<final>` of its own, so which
        // one it stopped at names the defect.
        const char *stopped = "no final at all: `check` was not answered";
        if (single_region_deep_history_ended_in(sm, SINGLE_REGION_DEEP_HISTORY_STATE_FAILPARENT)) {
            stopped = "failParent: p was not entered again: the recommendation's second domain, computed after h "
                      "recorded a1, is a, so the region was entered below a parallel state left inactive";
        } else if (single_region_deep_history_ended_in(sm, SINGLE_REGION_DEEP_HISTORY_STATE_FAILREGION)) {
            stopped = "failRegion: a or a1 was not entered exactly once more";
        }
        fprintf(stderr, "FAIL: `check` did not carry the machine to `settled`. It stopped at %s\n", stopped);
        return 1;
    }

    printf("PASS: a parallel state of one region is entered with its region when its own deep history is taken from "
           "inside it\n");
    return 0;
}

int main(void) {
    single_region_deep_history_t sm;
    REQUIRE_STARTED(single_region_deep_history_init(&sm), SINGLE_REGION_DEEP_HISTORY_START_OK);
    const int rc = judge(&sm);
    single_region_deep_history_destroy(&sm);
    return rc;
}

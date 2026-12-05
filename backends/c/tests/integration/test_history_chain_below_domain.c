// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Appendix D as docs/adr/0191 amends it: a deep history standing for another
// history enters none of the active ancestors of what it stands for. C11 AOT.
//
// The recommendation's computeEntrySet enters a state that is active and was
// not exited, or computes the transition's domain again after exitStates
// recorded a history; the amended one enters the ancestors of the targets that
// are not active, up to the scxml element, and what a history stands for with
// its ancestors that are not active. The fixture's header walks the step.
//
// Fixture: integration_resources/history_chain_below_domain/history_chain_below_domain.scxml
// (canonical, shared with the C++ / Rust / Go / Kotlin / Python / Swift channels).
//
// Regeneration: automatic at CMake build time via
// `sce_generate_static_integration_c_test(history_chain_below_domain ...)`
// in `backends/c/tests/CMakeLists.txt`.

#include <stdio.h>

#include "../require_started.h"
#include "history_chain_below_domain_sm.h"

static void send(history_chain_below_domain_t *sm, history_chain_below_domain_event_t event) {
    history_chain_below_domain_event_with_meta_t carrier = {0};
    carrier.event = event;
    history_chain_below_domain_raise_external(sm, &carrier);
    history_chain_below_domain_run(sm);
}

// The run and its verdict. `main` starts the machine and destroys it, so a
// verdict returned early does not skip the `_destroy` that closes its Lua state.
static int judge(history_chain_below_domain_t *sm) {
    history_chain_below_domain_run(sm);

    send(sm, HISTORY_CHAIN_BELOW_DOMAIN_EVENT_F);
    send(sm, HISTORY_CHAIN_BELOW_DOMAIN_EVENT_G);
    send(sm, HISTORY_CHAIN_BELOW_DOMAIN_EVENT_E);

    // The configuration Appendix D as docs/adr/0191 amends it gives.
    static const struct {
        history_chain_below_domain_state_t state;
        const char *name;
        int active;
    } expected[] = {
        {HISTORY_CHAIN_BELOW_DOMAIN_STATE_Z, "Z", 1},   {HISTORY_CHAIN_BELOW_DOMAIN_STATE_P, "P", 1},
        {HISTORY_CHAIN_BELOW_DOMAIN_STATE_A, "A", 1},   {HISTORY_CHAIN_BELOW_DOMAIN_STATE_A1, "A1", 1},
        {HISTORY_CHAIN_BELOW_DOMAIN_STATE_R, "R", 1},   {HISTORY_CHAIN_BELOW_DOMAIN_STATE_B2, "B2", 1},
        {HISTORY_CHAIN_BELOW_DOMAIN_STATE_A2, "A2", 0}, {HISTORY_CHAIN_BELOW_DOMAIN_STATE_B1, "B1", 0},
    };

    for (size_t i = 0; i < sizeof expected / sizeof expected[0]; ++i) {
        if (history_chain_below_domain_in_state(sm, expected[i].state) != (expected[i].active != 0)) {
            fprintf(stderr, "FAIL: after f, g, e, %s is %s, and Appendix D as docs/adr/0191 amends it has it %s\n",
                    expected[i].name, expected[i].active ? "inactive" : "active",
                    expected[i].active ? "active" : "inactive");
            return 1;
        }
    }

    send(sm, HISTORY_CHAIN_BELOW_DOMAIN_EVENT_CHECK);

    if (!history_chain_below_domain_ended_in(sm, HISTORY_CHAIN_BELOW_DOMAIN_STATE_SETTLED)) {
        // The document lands each clause in a `<final>` of its own, so which
        // one it stopped at names the defect.
        const char *stopped = "no final at all: `check` was not answered";
        if (history_chain_below_domain_ended_in(sm, HISTORY_CHAIN_BELOW_DOMAIN_STATE_FAILENTEREDAGAIN)) {
            stopped = "failEnteredAgain: a state was entered while it was active";
        } else if (history_chain_below_domain_ended_in(sm, HISTORY_CHAIN_BELOW_DOMAIN_STATE_FAILREFILLED)) {
            stopped = "failRefilled: B1 was entered again by the fill of a region that was active";
        } else if (history_chain_below_domain_ended_in(sm, HISTORY_CHAIN_BELOW_DOMAIN_STATE_FAILTARGET)) {
            stopped = "failTarget: A1 was not entered exactly twice";
        } else if (history_chain_below_domain_ended_in(sm, HISTORY_CHAIN_BELOW_DOMAIN_STATE_FAILSTEPS)) {
            stopped = "failSteps: A2 or B2 was not entered exactly once";
        }
        fprintf(stderr, "FAIL: `check` did not carry the machine to `settled`. It stopped at %s\n", stopped);
        return 1;
    }

    printf("PASS: a deep history standing for another history enters none of the active ancestors of what it stands "
           "for\n");
    return 0;
}

int main(void) {
    history_chain_below_domain_t sm;
    REQUIRE_STARTED(history_chain_below_domain_init(&sm), HISTORY_CHAIN_BELOW_DOMAIN_START_OK);
    const int rc = judge(&sm);
    history_chain_below_domain_destroy(&sm);
    return rc;
}

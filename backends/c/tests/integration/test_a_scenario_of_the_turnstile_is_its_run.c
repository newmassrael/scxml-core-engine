// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// Each scenario of the properties judge's turnstile, replayed by the C11 lane
// (docs/adr/0115, D15 and the converse of D8). A scenario is the run TLC gave
// of a violation or a witness, with the events its environment put on the
// external queue and the data each carries; this program gives the machine
// those events, on a manual clock, with its trace port on, and holds its run
// to the recorded one beside the scenario. How an input is given, and what of
// the model's order a harness can give, is scenario_replay.h.
//
// The scenarios are the arguments, as the build globs them
// (backends/c/tests/CMakeLists.txt): a property's, written by `sce-codegen
// formal properties --scenarios`, for `c11_a_scenario_of_the_turnstile_is_its_run`,
// and the paths the model gives as the turnstile's tests (docs/adr/0156, D16),
// written by `sce-codegen formal paths --suite`, for
// `c11_a_path_of_the_turnstile_is_its_run`. Recording again, after a change
// that moves a run on purpose:
// `UPDATE_EXPECT=1 ctest -R 'c11_a_(scenario|path)_of_the_turnstile'`.
//
// Fixture: sce-build/tests/fixtures/formal_properties/turnstile.scxml

#include <stdbool.h>
#include <stdint.h>
#include <string.h>

#include "../require_started.h"
#include "scenario_replay.h"
#include "turnstile_sm.h"

#if !TURNSTILE_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

static turnstile_t machine;
static bool told_another_machine;

void turnstile_trace_step(const turnstile_t *sm, const sce_trace_step_t *step) {
    if (sm != &machine) {
        told_another_machine = true;
    }
    run_trace_told(step);
}

static void start(void) {
    told_another_machine = false;
    REQUIRE_STARTED(turnstile_init_with_clock(&machine, sce_clock_manual(0u)), TURNSTILE_START_OK);
}

static bool arrive(const char *event, const char *data) {
    turnstile_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    if (!turnstile_resolve_event_by_name(event, &meta.event)) {
        return false;
    }
    meta.data = data;
    turnstile_raise_external(&machine, &meta);
    turnstile_step(&machine);
    return true;
}

static int64_t next_due_ms(void) {
    return turnstile_time_until_next_scheduled_ms(&machine);
}

static void advance_ms(uint64_t ms) {
    turnstile_advance_time_ms(&machine, ms);
}

static bool end(void) {
    turnstile_destroy(&machine);
    return !told_another_machine;
}

static const scenario_machine_t turnstile = {
    .name = "the turnstile",
    .start = start,
    .arrive = arrive,
    .arrive_at_child = NULL,
    .next_due_ms = next_due_ms,
    .advance_ms = advance_ms,
    .end = end,
};

int main(int argc, char **argv) {
    return each_scenario_is_its_run(&turnstile, argc, argv,
                                    "write them with 'sce-codegen formal properties --scenarios "
                                    "sce-build/tests/fixtures/formal_properties/scenarios' or 'sce-codegen formal "
                                    "paths --suite sce-build/tests/fixtures/formal_properties/paths'");
}

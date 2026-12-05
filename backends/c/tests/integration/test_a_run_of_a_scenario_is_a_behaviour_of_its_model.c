// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The C11 lane's runs of the scenarios of the sce-static fixtures that `docs/formal` has a model of
// (`StaticOverflow`, `StaticWrappingCounter`, `StaticHostCall`, docs/adr/0156, D17), each step's data
// with them, recorded as the trace `sce-codegen formal traces` judges a behaviour of the document's
// model. The twin of the Rust lane's `a_run_of_the_*_scenario_is_the_recorded_run_of_its_model`
// (backends/rust/tests/tests/a_run_is_a_behaviour_of_its_model.rs).
//
// Each scenario is replayed through the binding `test_static_scalars.c` replays it through
// (`static_modeled_scenarios.h`), which holds every value the scenario expects. This target builds
// the three machines with `SCE_TRACE_PORT=1`, so each tells the hook below every step it takes, from
// its start on, with the calls of its host; the hook writes each with the variables the machine's
// saved unit writes once the step is over (`run_trace_told_of`), and the run is held to the recorded
// run `docs/formal/traces.json` declares of the model, byte for byte (`run_trace_recording.h`).
//
// Recording again, after a change that moves a run on purpose:
//   UPDATE_EXPECT=1 ctest -R c11_a_run_of_a_scenario_is_a_behaviour_of_its_model
// then `sce-codegen formal traces --manifest docs/formal/traces.json`, and read the diff of the
// recorded runs.

#include <stdio.h>

#include <sce/trace_json.h>
#include <sce/trace_port.h>

#include "run_trace_recording.h"
#include "static_host_call_saved.h"
#include "static_modeled_scenarios.h"
#include "static_overflow_saved.h"
#include "static_wrapping_counter_saved.h"

#if !STATIC_OVERFLOW_TRACE_PORT || !STATIC_WRAPPING_COUNTER_TRACE_PORT || !STATIC_HOST_CALL_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

void static_overflow_trace_step(const static_overflow_t *sm, const sce_trace_step_t *step) {
    run_trace_told_of(step, static_overflow_trace_datamodel, sm);
}

void static_wrapping_counter_trace_step(const static_wrapping_counter_t *sm, const sce_trace_step_t *step) {
    run_trace_told_of(step, static_wrapping_counter_trace_datamodel, sm);
}

void static_host_call_trace_step(const static_host_call_t *sm, const sce_trace_step_t *step) {
    run_trace_told_of(step, static_host_call_trace_datamodel, sm);
}

// Replay the scenario `name` through `scenario`, which starts its machine anew, with the steps it
// has at the least, and hold the run its hook was told to the recorded run of `model`. 0 when both
// hold.
static int recorded_run_of(int (*scenario)(const char *, int), const char *name, int min_steps, const char *model) {
    run_trace_begin();
    int bad = scenario(name, min_steps);
    bad |= run_trace_holds_to_the_recorded_run(model);
    return bad;
}

int main(void) {
    int bad = 0;
    bad |= recorded_run_of(static_overflow_scenario, "static_overflow", 5, "StaticOverflow");
    bad |= recorded_run_of(static_wrapping_counter_scenario, "static_wrapping_counter", 8, "StaticWrappingCounter");
    bad |= recorded_run_of(static_host_call_scenario, "static_host_call", 5, "StaticHostCall");
    if (bad != 0) {
        return 1;
    }
    (void)printf("a run of a scenario is a behaviour of its model: ok\n");
    return 0;
}

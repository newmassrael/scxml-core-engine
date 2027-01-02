// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// An input of a scenario that names a child (docs/adr/0261, D5), replayed by
// the C11 lane on the placard of the properties judge's fixtures, whose child is
// the standard record list: the event reaches the child through the router the
// machine's host gave it, and the child tells its parent, as the model the judge
// composes has it. The twin of the Rust lane's test of the same name; what gives
// the machine its inputs and holds its run is scenario_replay.h, as it is for
// the turnstile's scenarios.
//
// The scenarios are the arguments, as the build globs them
// (backends/c/tests/CMakeLists.txt). Recording the lane's runs again, after a
// change that moves a run on purpose:
// `UPDATE_EXPECT=1 ctest -R c11_a_scenario_hands_a_child_what_a_peer_sent_it`.
//
// Fixture: sce-build/tests/fixtures/formal_properties/placard.scxml

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include "../require_started.h"
#include "placard_saved.h"
#include "placard_sm.h"
#include "scenario_replay.h"

#if !PLACARD_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

static placard_t machine;
static bool told_another_machine;

void placard_trace_step(const placard_t *sm, const sce_trace_step_t *step) {
    if (sm != &machine) {
        told_another_machine = true;
    }
    run_trace_told_of(step, placard_trace_datamodel, sm);
}

// The child is built with its trace port on too, as every machine of the
// program is. A recorded run is the machine's alone, as the model's is.
void placard__sce_synth_invoke__list_trace_step(const placard__sce_synth_invoke__list_t *sm,
                                                const sce_trace_step_t *step) {
    (void)sm;
    (void)step;
}

enum {
    ROUTERS_MAX = 4,
};

// The Mesh router of one child session: the path of the invokes that lead to
// it, and the event that came for it, held until its parent takes it.
typedef struct {
    char path[SCENARIO_CHILD_CAP];
    bool running;
    bool waiting;
    sce_mesh_call_t call;
} child_router_t;

static child_router_t routers[ROUTERS_MAX];
static size_t routers_open;

static bool router_open(const char *path, sce_child_mesh_router_t *out);

// What the child sends its peers is no part of the run.
static void router_send(void *user_data, const sce_host_send_request_t *request, sce_host_send_response_list_t *out) {
    (void)user_data;
    (void)request;
    (void)out;
}

static bool router_take_call(void *user_data, sce_mesh_call_t *out) {
    child_router_t *router = (child_router_t *)user_data;
    if (!router->waiting) {
        return false;
    }
    *out = router->call;
    router->waiting = false;
    return true;
}

static void router_detach(void *user_data) {
    ((child_router_t *)user_data)->running = false;
}

static bool router_of_grandchild(void *user_data, const char *invoke_id, const char *document,
                                 sce_child_mesh_router_t *out) {
    const child_router_t *router = (const child_router_t *)user_data;
    char path[SCENARIO_CHILD_CAP];
    (void)document;
    const size_t base = strlen(router->path);
    const size_t tail = strlen(invoke_id);
    if (base + 1u + tail >= sizeof(path)) {
        return false;
    }
    memcpy(path, router->path, base);
    path[base] = '/';
    memcpy(path + base + 1u, invoke_id, tail + 1u);
    return router_open(path, out);
}

static bool router_open(const char *path, sce_child_mesh_router_t *out) {
    if (routers_open >= ROUTERS_MAX || strlen(path) >= SCENARIO_CHILD_CAP) {
        return false;
    }
    child_router_t *router = &routers[routers_open++];
    memset(router, 0, sizeof(*router));
    memcpy(router->path, path, strlen(path) + 1u);
    router->running = true;
    out->user_data = router;
    out->send = router_send;
    out->invoke = NULL;
    out->take_call = router_take_call;
    out->detach = router_detach;
    out->child_router = router_of_grandchild;
    return true;
}

static bool router_of_child(void *user_data, const char *invoke_id, const char *document,
                            sce_child_mesh_router_t *out) {
    (void)user_data;
    (void)document;
    return router_open(invoke_id, out);
}

// Let the machine and its children take every step they can: a child's answer
// is its parent's event of the next round.
static void settle(void) {
    for (int round = 0; round < 5; ++round) {
        placard_step(&machine);
    }
}

static void start(void) {
    sce_host_processor_registry_t wiring;
    memset(&wiring, 0, sizeof(wiring));
    told_another_machine = false;
    routers_open = 0u;
    if (!sce_host_registry_register_child_mesh_routers(&wiring, router_of_child, NULL)) {
        (void)fprintf(stderr, "scenario: FAIL - the placard's host takes no factory of its children's routers\n");
    }
    REQUIRE_STARTED(placard_init_with_host_processors(&machine, &wiring), PLACARD_START_OK);
    settle();
}

static bool arrive(const char *event, const char *data) {
    placard_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    if (!placard_resolve_event_by_name(event, &meta.event)) {
        return false;
    }
    meta.data = data;
    placard_raise_external(&machine, &meta);
    settle();
    return true;
}

// The session started last at `child` is the one that runs, when one does.
static bool arrive_at_child(const char *child, const char *event, const char *data) {
    for (size_t i = routers_open; i > 0u; --i) {
        child_router_t *router = &routers[i - 1u];
        if (!router->running || strcmp(router->path, child) != 0) {
            continue;
        }
        if (strlen(event) >= sizeof(router->call.name)) {
            return false;
        }
        memset(&router->call, 0, sizeof(router->call));
        router->call.kind = SCE_MESH_CALL_RAISE;
        memcpy(router->call.name, event, strlen(event) + 1u);
        router->call.data = data;
        router->waiting = true;
        settle();
        return true;
    }
    return false;
}

static bool end(void) {
    placard_destroy(&machine);
    return !told_another_machine;
}

static const scenario_machine_t placard = {
    .name = "the placard",
    .start = start,
    .arrive = arrive,
    .arrive_at_child = arrive_at_child,
    .next_due_ms = NULL,
    .advance_ms = NULL,
    .end = end,
};

// A scenario whose input names a child the machine does not run is not replayed
// in part. 0 when it is refused, and the child that runs is found by its name.
static int an_event_for_a_child_that_does_not_run_is_refused(void) {
    static scenario_t scenario;
    memset(&scenario, 0, sizeof(scenario));
    scenario.count = 1u;
    scenario.inputs[0].kind = SCENARIO_ARRIVE;
    scenario.inputs[0].after = 1u;
    (void)snprintf(scenario.inputs[0].event, sizeof(scenario.inputs[0].event), "record_list.close");
    (void)snprintf(scenario.inputs[0].child, sizeof(scenario.inputs[0].child), "list");
    if (scenario_give(&placard, "an event for the child that runs", &scenario) != 0) {
        (void)fprintf(stderr, "scenario: FAIL - the placard's child was not given its event\n");
        return 1;
    }
    (void)snprintf(scenario.inputs[0].child, sizeof(scenario.inputs[0].child), "lists");
    (void)fprintf(stderr, "scenario: the next line is the refusal this case asks for\n");
    if (scenario_give(&placard, "an event for a child that does not run", &scenario) == 0) {
        (void)fprintf(stderr, "scenario: FAIL - an event for a child the placard does not run was taken\n");
        return 1;
    }
    return 0;
}

int main(int argc, char **argv) {
    int bad = an_event_for_a_child_that_does_not_run_is_refused();
    bad |= each_scenario_is_its_run(&placard, argc, argv,
                                    "the runs of the placard are in "
                                    "sce-build/tests/fixtures/formal_properties/child_scenarios");
    return bad;
}

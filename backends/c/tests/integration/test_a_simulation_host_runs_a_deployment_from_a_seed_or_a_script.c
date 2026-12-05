// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// docs/adr/0178: the C11 lane's simulation host (backends/c/sim), held to the
// hosts' conformance kit (tests/forge/conformance/sim_host/kit.json) and to
// what docs/SCE_SIM_HOST.md fixes to the bit.
//
// The program reads the kit and builds each run's deployment from the kit's own
// description: each machine the document it names (sim_door or sim_spin, beside
// the kit, generated with the sce-static data model and built with its inbox and
// trace ports on), each poster the inputs it lists. A deployment that names the
// lanes whose hosts run it and not this one (a seam answered by its simulated
// world, a host invocation, which this host does not have yet) is passed over
// with its runs. Then it holds:
//
//   * the generator: every vector of SplitMix64, of a number below n and of
//     pct's priorities and change points the kit holds, with the draws each
//     takes;
//   * each run of the kit: its schedule, byte for byte, and each machine's
//     steps, line for line. Among them are two machines and two posters over
//     the door under uniform and under pct, runs that end quiescent, at each
//     named bound and as a loop, and scripts refused, each by name, at an entry
//     not offered;
//   * each run under a seed, run again: the same schedule and the same steps;
//   * each run under a seed, its schedule replayed as a script under the run's
//     bounds: that schedule again, but for its strategy and an end a replay
//     does not meet (docs/SCE_SIM_HOST.md section 6), and the same steps;
//   * a machine that reads the wall clock: the run ends as wall_clock, the
//     schedule is written to its end and the process stops (ADR 0178, D4). It
//     runs in a child process the program waits for;
//   * the schedule's wire schema declares the status and the version this
//     host's header does.
//
// Built twice (backends/c/tests/CMakeLists.txt). The second build compiles the
// host with room for one thing told per machine step (SCE_SIM_MAX_TOLD=1) and
// holds only that a step that tells two ends the run at the bound told, with
// the step unwritten.

// fork, pipe, read, write and waitpid are POSIX, and the target is built with
// C_EXTENSIONS OFF, so the feature-test macro precedes every include.
#define _POSIX_C_SOURCE 200809L

#include <errno.h>
#include <inttypes.h>
#include <signal.h>
#include <stdarg.h>
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/types.h>
#include <sys/wait.h>
#include <unistd.h>

#include <sce/saved_json.h>
#include <sce/sim.h>
#include <sce/trace_json.h>
#include <sce/trace_port.h>

#include "../require_started.h"
#include "sim_door_saved.h"
#include "sim_door_sm.h"
#include "sim_spin_saved.h"
#include "sim_spin_sm.h"

#include <sce/sim_machine.h>

#ifndef SCE_SIM_KIT_DIR
#error "SCE_SIM_KIT_DIR names tests/forge/conformance/sim_host; the build defines it"
#endif
#ifndef SCE_SIM_SCHEMA_PATH
#error "SCE_SIM_SCHEMA_PATH names schemas/sce-sim-schedule.v1.schema.json; the build defines it"
#endif
#if !SIM_DOOR_TRACE_PORT || !SIM_SPIN_TRACE_PORT
#error "this target is built with SCE_TRACE_PORT=1 (backends/c/tests/CMakeLists.txt)"
#endif

SCE_SIM_MACHINE_TIMED(sim_door)
SCE_SIM_MACHINE_UNTIMED(sim_spin)

/* Room for a schedule, a script or the kit; for one machine's steps. */
#define TEXT_CAP 65536u
#define STEPS_CAP 8192u
/* The machines of each document a deployment may hold, and the inputs of all
   its posters. */
#define MAX_DOORS 4u
#define MAX_SPINS 2u
#define MAX_MACHINES (MAX_DOORS + MAX_SPINS)
#define MAX_INPUTS 16u
/* The entries of a script. */
#define MAX_SCRIPT 256u
/* A name the kit gives: a run's, a deployment's, a document's, an event's. */
#define WORD_CAP 128u
#define PATH_CAP 1024u
/* The runs the kit holds at its first entries, and the runs among them under a
   seed: a walk that found fewer stopped reading the kit. */
#define KIT_RUNS 12u
#define KIT_SEEDED_RUNS 7u
/* The lane this host is, as a deployment of the kit names the lanes whose hosts
   run it. */
#define LANE "c11"

static int g_failures;

static void fail(const char *format, ...) {
    va_list args;
    va_start(args, format);
    (void)fputs("FAIL: ", stderr);
    (void)vfprintf(stderr, format, args);
    (void)fputc('\n', stderr);
    va_end(args);
    g_failures++;
}

/* ── Files and the kit's JSON ──────────────────────────────────────────── */

static char g_kit_text[TEXT_CAP];
static char g_file[TEXT_CAP];
static char g_expected[TEXT_CAP];

/* The whole of the file at `path`, terminated; false when it cannot be read or
   does not fit. */
static bool read_file(const char *path, char *buf, size_t cap, size_t *len) {
    FILE *in = fopen(path, "rb");
    if (in == NULL) {
        return false;
    }
    const size_t got = fread(buf, 1u, cap - 1u, in);
    const bool whole = got < cap - 1u && ferror(in) == 0;
    (void)fclose(in);
    if (!whole) {
        return false;
    }
    buf[got] = '\0';
    *len = got;
    return true;
}

/* A file the kit names, relative to its directory. */
static bool read_kit_file(const char *relative, char *buf, size_t cap, size_t *len) {
    char path[PATH_CAP];
    const int n = snprintf(path, sizeof(path), "%s/%s", SCE_SIM_KIT_DIR, relative);
    if (n < 0 || (size_t)n >= sizeof(path) || !read_file(path, buf, cap, len)) {
        fail("%s/%s cannot be read whole", SCE_SIM_KIT_DIR, relative);
        return false;
    }
    return true;
}

static bool member(sce_jv_t object, const char *name, sce_jkind_t kind, sce_jv_t *out) {
    return sce_jv_kind(object) == SCE_JSON_OBJECT && sce_jv_get(object, name, out) && sce_jv_kind(*out) == kind;
}

/* A JSON number that is an unsigned decimal integer of 64 bits. */
static bool jv_u64(sce_jv_t v, uint64_t *out) {
    if (sce_jv_kind(v) != SCE_JSON_NUMBER) {
        return false;
    }
    const size_t n = sce_jv_number_len(v);
    uint64_t value = 0u;
    if (n == 0u) {
        return false;
    }
    for (size_t i = 0u; i < n; ++i) {
        const char c = v.p[i];
        if (c < '0' || c > '9') {
            return false;
        }
        const uint64_t digit = (uint64_t)(c - '0');
        if (value > (UINT64_MAX - digit) / 10u) {
            return false;
        }
        value = value * 10u + digit;
    }
    *out = value;
    return true;
}

static bool member_u64(sce_jv_t object, const char *name, uint64_t *out) {
    sce_jv_t v;
    return member(object, name, SCE_JSON_NUMBER, &v) && jv_u64(v, out);
}

/* A 64-bit value as the kit writes one: sixteen lowercase hexadecimal digits. */
static bool jv_hex64(sce_jv_t v, uint64_t *out) {
    char text[17];
    size_t len = 0u;
    if (sce_jv_kind(v) != SCE_JSON_STRING || !sce_jv_string(v, text, sizeof(text), &len) || len != 16u) {
        return false;
    }
    uint64_t value = 0u;
    for (size_t i = 0u; i < 16u; ++i) {
        const char c = text[i];
        uint64_t nibble;
        if (c >= '0' && c <= '9') {
            nibble = (uint64_t)(c - '0');
        } else if (c >= 'a' && c <= 'f') {
            nibble = (uint64_t)(c - 'a') + 10u;
        } else {
            return false;
        }
        value = (value << 4) | nibble;
    }
    *out = value;
    return true;
}

static bool member_hex64(sce_jv_t object, const char *name, uint64_t *out) {
    sce_jv_t v;
    return member(object, name, SCE_JSON_STRING, &v) && jv_hex64(v, out);
}

static bool member_word(sce_jv_t object, const char *name, char *out, size_t cap) {
    sce_jv_t v;
    return member(object, name, SCE_JSON_STRING, &v) && sce_jv_string(v, out, cap, NULL);
}

/* ── The generator (docs/SCE_SIM_HOST.md sections 1 and 4) ─────────────── */

static size_t the_draws_are_the_kit_s(sce_jv_t vectors) {
    sce_jiter_t it;
    sce_jv_t vector;
    size_t held = 0u;
    if (!sce_jv_iter(vectors, &it)) {
        return 0u;
    }
    while (sce_jiter_element(&it, &vector)) {
        uint64_t seed = 0u;
        sce_jv_t draws;
        sce_jiter_t at;
        sce_jv_t draw;
        if (!member_hex64(vector, "seed", &seed) || !member(vector, "draws", SCE_JSON_ARRAY, &draws) ||
            !sce_jv_iter(draws, &at)) {
            fail("a vector of SplitMix64 in the kit has no seed or no draws");
            return held;
        }
        sce_sim_rng_t rng;
        sce_sim_rng_seed(&rng, seed);
        size_t at_value = 0u;
        while (sce_jiter_element(&at, &draw)) {
            uint64_t want = 0u;
            if (!jv_hex64(draw, &want)) {
                fail("SplitMix64 from %016" PRIx64 ": draw %zu in the kit is no 64-bit value", seed, at_value);
                return held;
            }
            const uint64_t got = sce_sim_rng_next(&rng);
            if (got != want) {
                fail("SplitMix64 from %016" PRIx64 ": draw %zu is %016" PRIx64 ", where the kit has %016" PRIx64, seed,
                     at_value, got, want);
            }
            at_value++;
        }
        held++;
    }
    return held;
}

static size_t the_numbers_below_n_are_the_kit_s(sce_jv_t vectors) {
    sce_jiter_t it;
    sce_jv_t vector;
    size_t held = 0u;
    if (!sce_jv_iter(vectors, &it)) {
        return 0u;
    }
    while (sce_jiter_element(&it, &vector)) {
        uint64_t seed = 0u;
        uint64_t n = 0u;
        uint64_t draws = 0u;
        sce_jv_t values;
        sce_jiter_t at;
        sce_jv_t value;
        if (!member_hex64(vector, "seed", &seed) || !member_hex64(vector, "n", &n) ||
            !member_u64(vector, "draws", &draws) || !member(vector, "values", SCE_JSON_ARRAY, &values) ||
            !sce_jv_iter(values, &at)) {
            fail("a vector of a number below n in the kit lacks its seed, n, values or draws");
            return held;
        }
        sce_sim_rng_t rng;
        sce_sim_rng_seed(&rng, seed);
        size_t at_value = 0u;
        while (sce_jiter_element(&at, &value)) {
            uint64_t want = 0u;
            if (!jv_hex64(value, &want)) {
                fail("below(%" PRIu64 ") from %016" PRIx64 ": value %zu in the kit is no 64-bit value", n, seed,
                     at_value);
                return held;
            }
            const uint64_t got = sce_sim_rng_below(&rng, n);
            if (got != want) {
                fail("below(%" PRIu64 ") from %016" PRIx64 ": value %zu is %" PRIu64 ", where the kit has %" PRIu64, n,
                     seed, at_value, got, want);
            }
            at_value++;
        }
        if (rng.draws != draws) {
            fail("below(%" PRIu64 ") from %016" PRIx64 " took %" PRIu64 " draws, where the kit has %" PRIu64, n, seed,
                 rng.draws, draws);
        }
        held++;
    }
    return held;
}

/* The numbers of a JSON array, each a decimal integer, into `out`; their count,
   or SIZE_MAX when one is not such a number or there are more than `cap`. */
static size_t numbers_of(sce_jv_t array, uint64_t *out, size_t cap) {
    sce_jiter_t it;
    sce_jv_t v;
    size_t n = 0u;
    if (sce_jv_kind(array) != SCE_JSON_ARRAY || !sce_jv_iter(array, &it)) {
        return SIZE_MAX;
    }
    while (sce_jiter_element(&it, &v)) {
        if (n >= cap || !jv_u64(v, &out[n])) {
            return SIZE_MAX;
        }
        n++;
    }
    return n;
}

static size_t pct_draws_what_the_kit_says(sce_jv_t vectors) {
    sce_jiter_t it;
    sce_jv_t vector;
    size_t held = 0u;
    if (!sce_jv_iter(vectors, &it)) {
        return 0u;
    }
    while (sce_jiter_element(&it, &vector)) {
        uint64_t seed = 0u;
        uint64_t actors = 0u;
        uint64_t depth = 0u;
        uint64_t steps = 0u;
        uint64_t draws = 0u;
        uint64_t priorities[SCE_SIM_MAX_ACTORS];
        uint64_t change_points[SCE_SIM_MAX_PCT_CHANGE_POINTS];
        sce_jv_t list;
        size_t priority_count = SIZE_MAX;
        size_t change_point_count = SIZE_MAX;
        if (member(vector, "priorities", SCE_JSON_ARRAY, &list)) {
            priority_count = numbers_of(list, priorities, SCE_SIM_MAX_ACTORS);
        }
        if (member(vector, "change_points", SCE_JSON_ARRAY, &list)) {
            change_point_count = numbers_of(list, change_points, SCE_SIM_MAX_PCT_CHANGE_POINTS);
        }
        if (!member_hex64(vector, "seed", &seed) || !member_u64(vector, "actors", &actors) ||
            !member_u64(vector, "depth", &depth) || !member_u64(vector, "steps", &steps) ||
            !member_u64(vector, "draws", &draws) || priority_count == SIZE_MAX || change_point_count == SIZE_MAX ||
            priority_count != actors || depth > UINT32_MAX) {
            fail("a vector of pct in the kit lacks a member or holds one this host was not built for");
            return held;
        }
        sce_sim_rng_t rng;
        sce_sim_pct_t pct;
        sce_sim_rng_seed(&rng, seed);
        if (!sce_sim_pct_init(&pct, &rng, (size_t)actors, (uint32_t)depth, steps)) {
            fail("pct(%" PRIu64 ", %" PRIu64 ") of %" PRIu64 " actors from %016" PRIx64 " was refused", depth, steps,
                 actors, seed);
            held++;
            continue;
        }
        for (size_t a = 0u; a < priority_count; ++a) {
            if (pct.priority[a] != priorities[a]) {
                fail("pct from %016" PRIx64 ": actor %zu has the priority %" PRIu64 ", where the kit has %" PRIu64,
                     seed, a, pct.priority[a], priorities[a]);
            }
        }
        if ((size_t)pct.change_points != change_point_count) {
            fail("pct from %016" PRIx64 " drew %u change points, where the kit has %zu", seed,
                 (unsigned)pct.change_points, change_point_count);
        } else {
            for (size_t i = 0u; i < change_point_count; ++i) {
                if (pct.change_point[i] != change_points[i]) {
                    fail("pct from %016" PRIx64 ": change point %zu is %" PRIu64 ", where the kit has %" PRIu64, seed,
                         i + 1u, pct.change_point[i], change_points[i]);
                }
            }
        }
        if (rng.draws != draws) {
            fail("pct from %016" PRIx64 " took %" PRIu64 " draws, where the kit has %" PRIu64, seed, rng.draws, draws);
        }
        held++;
    }
    return held;
}

static void the_generator_gives_the_kit_s_vectors(sce_jv_t kit) {
    sce_jv_t generator;
    sce_jv_t vectors;
    size_t draws = 0u;
    size_t below = 0u;
    size_t pct = 0u;
    if (!member(kit, "generator", SCE_JSON_OBJECT, &generator)) {
        fail("the kit holds no generator vectors");
        return;
    }
    if (member(generator, "draws", SCE_JSON_ARRAY, &vectors)) {
        draws = the_draws_are_the_kit_s(vectors);
    }
    if (member(generator, "below", SCE_JSON_ARRAY, &vectors)) {
        below = the_numbers_below_n_are_the_kit_s(vectors);
    }
    if (member(generator, "pct", SCE_JSON_ARRAY, &vectors)) {
        pct = pct_draws_what_the_kit_says(vectors);
    }
    if (draws == 0u || below == 0u || pct == 0u) {
        fail("the kit's generator held %zu vectors of SplitMix64, %zu of a number below n and %zu of pct, where "
             "each is held to at least one",
             draws, below, pct);
    }
}

/* ── A deployment ───────────────────────────────────────────────────────── */

typedef enum { DOC_NONE = 0, DOC_DOOR, DOC_SPIN } doc_t;

/* An inbox input of either machine type, which a poster's input is. */
typedef union {
    sim_door_inbox_input_t door;
    sim_spin_inbox_input_t spin;
} any_input_t;

/* A machine of the deployment and the steps its trace port was told, one to a
   line as the run trace format lays a step out. */
typedef struct {
    doc_t doc;
    void *machine;
    char steps[STEPS_CAP];
    size_t len;
    bool lost;
} traced_t;

static sce_sim_t g_sim;
static sim_door_t g_doors[MAX_DOORS];
static sim_spin_t g_spins[MAX_SPINS];
static traced_t g_traced[MAX_MACHINES];
static size_t g_machines;
static bool g_tracing;
static any_input_t g_door_inputs[MAX_INPUTS];
static sce_sim_input_t g_inputs[MAX_INPUTS];

/* A step of `machine`, written with the variables `datamodel` writes of it once
   the step is over (docs/adr/0156, D17). */
static void told_step(const void *machine, const sce_trace_step_t *step, sce_trace_json_datamodel_fn datamodel) {
    if (!g_tracing) {
        return;
    }
    for (size_t k = 0u; k < g_machines; ++k) {
        traced_t *t = &g_traced[k];
        if (t->machine != machine) {
            continue;
        }
        sce_jw_t w;
        sce_jw_init(&w, t->steps + t->len, sizeof(t->steps) - t->len);
        if (!sce_trace_json_step_of(&w, step, datamodel, machine)) {
            t->lost = true;
            return;
        }
        sce_jw_raw(&w, "\n");
        if (!sce_jw_finish(&w)) {
            t->lost = true;
            return;
        }
        t->len += w.len;
        return;
    }
}

/* docs/adr/0115, D4: each machine type's trace port. */
void sim_door_trace_step(const sim_door_t *sm, const sce_trace_step_t *step) {
    told_step(sm, step, sim_door_trace_datamodel);
}

void sim_spin_trace_step(const sim_spin_t *sm, const sce_trace_step_t *step) {
    told_step(sm, step, sim_spin_trace_datamodel);
}

/* Track the steps of `machine`, which is about to start. */
static void track_steps(doc_t doc, void *machine) {
    traced_t *t = &g_traced[g_machines++];
    t->doc = doc;
    t->machine = machine;
    t->len = 0u;
    t->lost = false;
    t->steps[0] = '\0';
}

/* A poster's input `event` to a machine of the document `doc`, built in `in`. */
static bool make_input(doc_t doc, const char *event, any_input_t *in) {
    memset(in, 0, sizeof(*in));
    if (doc == DOC_DOOR) {
        in->door.kind = SIM_DOOR_INBOX_EXTERNAL_EVENT;
        return sim_door_resolve_event_by_name(event, &in->door.as.event.event);
    }
    if (doc == DOC_SPIN) {
        in->spin.kind = SIM_SPIN_INBOX_EXTERNAL_EVENT;
        return sim_spin_resolve_event_by_name(event, &in->spin.as.event.event);
    }
    return false;
}

/* Build `deployment` on a new host: its machines, started on the host's clock,
   and its posters. False, saying why, when the kit describes one this program
   cannot build. */
static bool deploy(sce_jv_t deployment) {
    uint64_t start_ms = 0u;
    uint64_t capacity = 0u;
    sce_jv_t actors;
    sce_jiter_t it;
    sce_jv_t actor;
    doc_t docs[SCE_SIM_MAX_ACTORS];
    size_t actor_count = 0u;
    size_t doors = 0u;
    size_t spins = 0u;
    size_t inputs = 0u;
    if (!member_u64(deployment, "start_ms", &start_ms) || !member_u64(deployment, "capacity", &capacity) ||
        !member(deployment, "actors", SCE_JSON_ARRAY, &actors) || !sce_jv_iter(actors, &it)) {
        fail("a deployment of the kit lacks its start_ms, capacity or actors");
        return false;
    }
    /* The inbox holds exactly SCE_MAX_INBOX inputs, which the build fixes. */
    if (capacity != (uint64_t)SCE_MAX_INBOX) {
        fail("a deployment of the kit gives its machines an inbox of %" PRIu64 ", and this target is built with %d",
             capacity, SCE_MAX_INBOX);
        return false;
    }
    sce_sim_init(&g_sim, start_ms);
    g_machines = 0u;
    g_tracing = true;
    while (sce_jiter_element(&it, &actor)) {
        char kind[WORD_CAP];
        if (actor_count >= SCE_SIM_MAX_ACTORS || !member_word(actor, "kind", kind, sizeof(kind))) {
            fail("a deployment of the kit names an actor with no kind, or more than the host holds");
            return false;
        }
        if (strcmp(kind, "machine") == 0) {
            char document[WORD_CAP];
            if (!member_word(actor, "document", document, sizeof(document))) {
                fail("a machine of the kit names no document");
                return false;
            }
            if (strcmp(document, "sim_door.scxml") == 0 && doors < MAX_DOORS) {
                sim_door_t *sm = &g_doors[doors++];
                track_steps(DOC_DOOR, sm);
                REQUIRE_STARTED(sim_door_init_with_clock(sm, sce_clock_following(sce_sim_clock(&g_sim))),
                                SIM_DOOR_START_OK);
                (void)sce_sim_add_machine(&g_sim, sm, &sim_door_sim_ops, (uint32_t)capacity, NULL);
                docs[actor_count++] = DOC_DOOR;
            } else if (strcmp(document, "sim_spin.scxml") == 0 && spins < MAX_SPINS) {
                sim_spin_t *sm = &g_spins[spins++];
                track_steps(DOC_SPIN, sm);
                REQUIRE_STARTED(sim_spin_init(sm), SIM_SPIN_START_OK);
                (void)sce_sim_add_machine(&g_sim, sm, &sim_spin_sim_ops, (uint32_t)capacity, NULL);
                docs[actor_count++] = DOC_SPIN;
            } else {
                fail("a machine of the kit is %s, which this program does not build, or one too many of it", document);
                return false;
            }
            continue;
        }
        if (strcmp(kind, "poster") != 0) {
            fail("an actor of the kit is a %s, which this host has none of", kind);
            return false;
        }
        sce_jv_t list;
        sce_jiter_t at;
        sce_jv_t item;
        const size_t first = inputs;
        if (!member(actor, "inputs", SCE_JSON_ARRAY, &list) || !sce_jv_iter(list, &at)) {
            fail("a poster of the kit lists no inputs");
            return false;
        }
        while (sce_jiter_element(&at, &item)) {
            uint64_t input = 0u;
            uint64_t session = 0u;
            char event[WORD_CAP];
            if (inputs >= MAX_INPUTS || !member_u64(item, "input", &input) || !member_u64(item, "session", &session) ||
                !member_word(item, "event", event, sizeof(event)) || session >= actor_count ||
                !make_input(docs[session], event, &g_door_inputs[inputs])) {
                fail("an input of a poster of the kit lacks a member, names no machine before it, or names an "
                     "event its machine does not have");
                return false;
            }
            g_inputs[inputs].input = input;
            g_inputs[inputs].session = (size_t)session;
            g_inputs[inputs].door_input = &g_door_inputs[inputs];
            inputs++;
        }
        (void)sce_sim_add_poster(&g_sim, &g_inputs[first], inputs - first, NULL);
        docs[actor_count++] = DOC_NONE;
    }
    if (g_sim.refused != NULL) {
        fail("the host refused an actor of the deployment: %s", g_sim.refused);
        return false;
    }
    return true;
}

/* Stop tracing, so a machine's exit is no step of the run, and end each machine. */
static void undeploy(void) {
    g_tracing = false;
    for (size_t k = 0u; k < g_machines; ++k) {
        if (g_traced[k].doc == DOC_DOOR) {
            sim_door_destroy((sim_door_t *)g_traced[k].machine);
        } else {
            sim_spin_destroy((sim_spin_t *)g_traced[k].machine);
        }
    }
    g_machines = 0u;
}

/* ── A run ─────────────────────────────────────────────────────────────── */

/* What one run wrote: its schedule and each machine's steps. */
typedef struct {
    char schedule[TEXT_CAP];
    size_t len;
    bool fit;
    char steps[MAX_MACHINES][STEPS_CAP];
    size_t steps_len[MAX_MACHINES];
    bool steps_lost[MAX_MACHINES];
    size_t machines;
    sce_sim_result_t result;
} outcome_t;

static outcome_t g_first;
static outcome_t g_again;
static sce_sim_entry_t g_script[MAX_SCRIPT];
static sce_sim_entry_t g_replay[MAX_SCRIPT];

static bool keep_text(void *context, const char *text, size_t len) {
    outcome_t *out = (outcome_t *)context;
    if (len >= sizeof(out->schedule) - out->len) {
        out->fit = false;
        return false;
    }
    memcpy(out->schedule + out->len, text, len);
    out->len += len;
    out->schedule[out->len] = '\0';
    return true;
}

/* Run `deployment` once as `spec` says, into `out`. */
static bool run_once(const char *name, sce_jv_t deployment, const sce_sim_run_t *spec, outcome_t *out) {
    out->len = 0u;
    out->schedule[0] = '\0';
    out->fit = true;
    out->machines = 0u;
    if (!deploy(deployment)) {
        undeploy();
        fail("%s: its deployment could not be built", name);
        return false;
    }
    sce_sim_run_t run = *spec;
    run.write = keep_text;
    run.write_context = out;
    out->result = sce_sim_run(&g_sim, &run);
    out->machines = g_machines;
    for (size_t k = 0u; k < g_machines; ++k) {
        memcpy(out->steps[k], g_traced[k].steps, g_traced[k].len);
        out->steps_len[k] = g_traced[k].len;
        out->steps_lost[k] = g_traced[k].lost;
    }
    undeploy();
    if (out->result.end == SCE_SIM_END_NOT_RUN) {
        fail("%s: the host did not run it: %s", name, out->result.not_run);
        return false;
    }
    if (!out->result.written || !out->fit) {
        fail("%s: the schedule was not written whole", name);
        return false;
    }
    for (size_t k = 0u; k < out->machines; ++k) {
        if (out->steps_lost[k]) {
            fail("%s: a step of machine %zu was not written whole", name, k);
            return false;
        }
    }
    return true;
}

static void same_text(const char *name, const char *what, const char *got, size_t got_len, const char *want,
                      size_t want_len) {
    if (got_len == want_len && memcmp(got, want, got_len) == 0) {
        return;
    }
    size_t at = 0u;
    while (at < got_len && at < want_len && got[at] == want[at]) {
        ++at;
    }
    fail("%s: %s parts from the one expected at byte %zu.\nWritten:\n%.*s\nExpected:\n%.*s", name, what, at,
         (int)got_len, got, (int)want_len, want);
}

/* The same steps of each machine. */
static void same_steps(const char *name, const char *what, const outcome_t *got, const outcome_t *want) {
    if (got->machines != want->machines) {
        fail("%s: %s ran %zu machines, where %zu were expected", name, what, got->machines, want->machines);
        return;
    }
    for (size_t k = 0u; k < got->machines; ++k) {
        same_text(name, what, got->steps[k], got->steps_len[k], want->steps[k], want->steps_len[k]);
    }
}

/* The deployment of the kit whose id is `id`. */
static bool find_deployment(sce_jv_t kit, const char *id, sce_jv_t *out) {
    sce_jv_t list;
    sce_jiter_t it;
    sce_jv_t deployment;
    if (!member(kit, "deployments", SCE_JSON_ARRAY, &list) || !sce_jv_iter(list, &it)) {
        return false;
    }
    while (sce_jiter_element(&it, &deployment)) {
        sce_jv_t v;
        if (member(deployment, "id", SCE_JSON_STRING, &v) && sce_jv_string_is(v, id)) {
            *out = deployment;
            return true;
        }
    }
    return false;
}

/* Whether this host runs `deployment`: one that names its lanes names this
   one. */
static bool runs_here(sce_jv_t deployment) {
    sce_jv_t lanes;
    sce_jiter_t it;
    sce_jv_t lane;
    if (!member(deployment, "lanes", SCE_JSON_ARRAY, &lanes)) {
        return true;
    }
    if (!sce_jv_iter(lanes, &it)) {
        return false;
    }
    while (sce_jiter_element(&it, &lane)) {
        if (sce_jv_kind(lane) == SCE_JSON_STRING && sce_jv_string_is(lane, LANE)) {
            return true;
        }
    }
    return false;
}

/* What a run of the kit says: its deployment, its strategy or script, its
   bounds. `deployment_id` holds the id the run's schedule names. */
static bool read_run(sce_jv_t kit, sce_jv_t run, const char *name, char *deployment_id, sce_jv_t *deployment,
                     sce_sim_run_t *spec, bool *seeded) {
    sce_jv_t strategy;
    sce_jv_t bounds;
    char script[WORD_CAP];
    memset(spec, 0, sizeof(*spec));
    if (!member_word(run, "deployment", deployment_id, WORD_CAP) || !find_deployment(kit, deployment_id, deployment)) {
        fail("%s: names no deployment of the kit", name);
        return false;
    }
    spec->deployment = deployment_id;
    if (member(run, "bounds", SCE_JSON_OBJECT, &bounds)) {
        (void)member_u64(bounds, "steps", &spec->bounds.steps);
        (void)member_u64(bounds, "entries", &spec->bounds.entries);
        (void)member_u64(bounds, "time_ms", &spec->bounds.time_ms);
        (void)member_u64(bounds, "machine_steps", &spec->bounds.machine_steps);
    }
    if (member(run, "strategy", SCE_JSON_OBJECT, &strategy)) {
        char kind[WORD_CAP];
        *seeded = true;
        if (!member_word(strategy, "kind", kind, sizeof(kind)) ||
            !member_hex64(strategy, "seed", &spec->strategy.seed)) {
            fail("%s: its strategy names no kind or no seed", name);
            return false;
        }
        if (strcmp(kind, "uniform") == 0) {
            spec->strategy.kind = SCE_SIM_UNIFORM;
            return true;
        }
        uint64_t depth = 0u;
        if (strcmp(kind, "pct") == 0 && member_u64(strategy, "depth", &depth) && depth <= UINT32_MAX &&
            member_u64(strategy, "steps", &spec->strategy.steps)) {
            spec->strategy.kind = SCE_SIM_PCT;
            spec->strategy.depth = (uint32_t)depth;
            return true;
        }
        fail("%s: its strategy is no uniform and no pct of a depth and steps", name);
        return false;
    }
    *seeded = false;
    size_t len = 0u;
    size_t count = 0u;
    char why[160];
    if (!member_word(run, "script", script, sizeof(script)) || !read_kit_file(script, g_file, sizeof(g_file), &len)) {
        fail("%s: gives neither a strategy nor a script that can be read", name);
        return false;
    }
    if (!sce_sim_script_read(g_file, len, g_script, MAX_SCRIPT, &count, why, sizeof(why))) {
        fail("%s: its script was refused: %s", name, why);
        return false;
    }
    spec->strategy.kind = SCE_SIM_SCRIPT;
    spec->script = g_script;
    spec->script_count = count;
    return true;
}

/* The run's schedule and its machines' steps are the kit's. */
static void holds_to_the_kit(sce_jv_t run, const char *name, const outcome_t *out) {
    char file[WORD_CAP];
    size_t len = 0u;
    sce_jv_t traces;
    sce_jiter_t it;
    sce_jv_t trace_of;
    size_t traced = 0u;
    if (!member_word(run, "schedule", file, sizeof(file)) ||
        !read_kit_file(file, g_expected, sizeof(g_expected), &len)) {
        fail("%s: names no schedule that can be read", name);
        return;
    }
    same_text(name, "its schedule", out->schedule, out->len, g_expected, len);
    if (!member(run, "traces", SCE_JSON_ARRAY, &traces) || !sce_jv_iter(traces, &it)) {
        fail("%s: lists no traces", name);
        return;
    }
    while (sce_jiter_element(&it, &trace_of)) {
        uint64_t actor = 0u;
        if (!member_u64(trace_of, "actor", &actor) || actor >= out->machines ||
            !member_word(trace_of, "steps", file, sizeof(file)) ||
            !read_kit_file(file, g_expected, sizeof(g_expected), &len)) {
            fail("%s: a trace names no machine of the run, or no steps that can be read", name);
            return;
        }
        same_text(name, file, out->steps[actor], out->steps_len[actor], g_expected, len);
        traced++;
    }
    if (traced != out->machines) {
        fail("%s: the kit traces %zu of the run's %zu machines", name, traced, out->machines);
    }
}

/* `text` with the line that begins with `prefix` put in place of by `line`,
   into `out`. */
static bool with_line(const char *text, size_t len, const char *prefix, const char *line, char *out, size_t cap,
                      size_t *out_len) {
    const size_t prefix_len = strlen(prefix);
    size_t start = 0u;
    while (start < len) {
        const char *newline = memchr(text + start, '\n', len - start);
        const size_t end = newline == NULL ? len : (size_t)(newline - text);
        if (end - start >= prefix_len && memcmp(text + start, prefix, prefix_len) == 0) {
            const size_t line_len = strlen(line);
            const size_t total = start + line_len + (len - end);
            if (total >= cap) {
                return false;
            }
            memmove(out, text, start);
            memcpy(out + start, line, line_len);
            memcpy(out + start + line_len, text + end, len - end);
            out[total] = '\0';
            *out_len = total;
            return true;
        }
        start = end + 1u;
    }
    return false;
}

/* docs/SCE_SIM_HOST.md section 6: the ends a replay meets where the run did. */
static bool a_replay_meets_the_same_end(const sce_sim_result_t *r) {
    return r->end == SCE_SIM_END_QUIESCENT || r->end == SCE_SIM_END_LOOP ||
           (r->end == SCE_SIM_END_BOUND && (r->bound == SCE_SIM_BOUND_STEPS || r->bound == SCE_SIM_BOUND_ENTRIES));
}

/* A run under a seed, run again and replayed as a script. `g_first` holds its
   first run. */
static void a_seed_gives_its_run_and_a_schedule_gives_it_again(sce_jv_t deployment, const sce_sim_run_t *spec,
                                                               const char *name) {
    if (run_once(name, deployment, spec, &g_again)) {
        same_text(name, "its schedule, run again under the same seed", g_again.schedule, g_again.len, g_first.schedule,
                  g_first.len);
        same_steps(name, "its steps, run again under the same seed", &g_again, &g_first);
    }

    size_t count = 0u;
    char why[160];
    if (!sce_sim_script_read(g_first.schedule, g_first.len, g_replay, MAX_SCRIPT, &count, why, sizeof(why))) {
        fail("%s: the schedule it wrote is no script: %s", name, why);
        return;
    }
    sce_sim_run_t replay = *spec;
    replay.strategy.kind = SCE_SIM_SCRIPT;
    replay.strategy.seed = 0u;
    replay.strategy.depth = 0u;
    replay.strategy.steps = 0u;
    replay.script = g_replay;
    replay.script_count = count;
    size_t len = 0u;
    if (!with_line(g_first.schedule, g_first.len, "  \"strategy\": ", "  \"strategy\": {\"kind\": \"script\"},", g_file,
                   sizeof(g_file), &len)) {
        fail("%s: the schedule it wrote has no strategy line", name);
        return;
    }
    if (a_replay_meets_the_same_end(&g_first.result)) {
        memcpy(g_expected, g_file, len + 1u);
    } else if (!with_line(g_file, len, "  \"end\": ", "  \"end\": {\"reason\": \"script_end\"}", g_expected,
                          sizeof(g_expected), &len)) {
        fail("%s: the schedule it wrote has no end line", name);
        return;
    }
    if (run_once(name, deployment, &replay, &g_again)) {
        same_text(name, "its schedule, replayed as a script", g_again.schedule, g_again.len, g_expected, len);
        same_steps(name, "its steps, replayed as a script", &g_again, &g_first);
    }
}

static void each_run_of_the_kit(sce_jv_t kit) {
    sce_jv_t runs;
    sce_jiter_t it;
    sce_jv_t run;
    size_t held = 0u;
    size_t seeded_held = 0u;
    if (!member(kit, "runs", SCE_JSON_ARRAY, &runs) || !sce_jv_iter(runs, &it)) {
        fail("the kit lists no runs");
        return;
    }
    while (sce_jiter_element(&it, &run)) {
        char name[WORD_CAP];
        char deployment_id[WORD_CAP];
        sce_jv_t deployment;
        sce_sim_run_t spec;
        bool seeded = false;
        if (!member_word(run, "name", name, sizeof(name))) {
            fail("a run of the kit has no name");
            continue;
        }
        /* A run of a deployment this host does not run is passed over before
           its script is read, which may name entries of a kind it has no host
           of. */
        if (member_word(run, "deployment", deployment_id, sizeof(deployment_id)) &&
            find_deployment(kit, deployment_id, &deployment) && !runs_here(deployment)) {
            continue;
        }
        if (!read_run(kit, run, name, deployment_id, &deployment, &spec, &seeded) ||
            !run_once(name, deployment, &spec, &g_first)) {
            continue;
        }
        holds_to_the_kit(run, name, &g_first);
        held++;
        if (seeded) {
            a_seed_gives_its_run_and_a_schedule_gives_it_again(deployment, &spec, name);
            seeded_held++;
        }
    }
    if (held < KIT_RUNS || seeded_held < KIT_SEEDED_RUNS) {
        fail("%zu runs of the kit were held, %zu of them under a seed, where the kit holds %u and %u", held,
             seeded_held, KIT_RUNS, KIT_SEEDED_RUNS);
    }
}

/* ── A machine on the wall clock (ADR 0178, D4) ────────────────────────── */

static const char k_wall_clock_schedule[] =
    "{\n"
    "  \"format\": \"sce-sim-schedule\",\n"
    "  \"version\": 1,\n"
    "  \"deployment\": \"a_machine_on_the_wall_clock\",\n"
    "  \"strategy\": {\"kind\": \"uniform\", \"seed\": \"0000000000000000\"},\n"
    "  \"entries\": [\n"
    "    {\"kind\": \"door\", \"actor\": 1, \"module\": \"InboxService\", \"action\": \"Begin\", \"args\": "
    "{\"session\": 0, \"input\": 0, \"door\": \"handle\"}, \"offered\": {\"actors\": 1, \"alternatives\": 1}},\n"
    "    {\"kind\": \"door\", \"actor\": 1, \"module\": \"InboxService\", \"action\": \"Post\", \"args\": "
    "{\"session\": 0, \"input\": 0, \"door\": \"handle\", \"outcome\": \"taken\"}, \"offered\": {\"actors\": 1, "
    "\"alternatives\": 1}}\n"
    "  ],\n"
    "  \"end\": {\"reason\": \"wall_clock\"}\n"
    "}\n";

static bool write_to_fd(void *context, const char *text, size_t len) {
    const int fd = *(const int *)context;
    while (len > 0u) {
        const ssize_t n = write(fd, text, len);
        if (n < 0) {
            if (errno == EINTR) {
                continue;
            }
            return false;
        }
        text += n;
        len -= (size_t)n;
    }
    return true;
}

/* In the child: a machine that reads the wall clock where the host's clock
   should be read, and a poster of one input to it. The program's link-time
   clock is the trap, which ends the run and stops the process. */
static _Noreturn void run_a_machine_on_the_wall_clock(int fd) {
    static any_input_t go;
    static sce_sim_input_t input;
    sce_sim_init(&g_sim, 0u);
    g_machines = 0u;
    g_tracing = false;
    REQUIRE_STARTED(sim_door_init_with_clock(&g_doors[0], sce_clock_following(sce_sim_clock(&g_sim))),
                    SIM_DOOR_START_OK);
    /* From here it reads the link-time clock, which is the trap. */
    g_doors[0].clock = sce_clock_monotonic();
    if (!sce_sim_add_machine(&g_sim, &g_doors[0], &sim_door_sim_ops, (uint32_t)SCE_MAX_INBOX, NULL) ||
        !make_input(DOC_DOOR, "go", &go)) {
        _exit(4);
    }
    input.input = 0u;
    input.session = 0u;
    input.door_input = &go;
    if (!sce_sim_add_poster(&g_sim, &input, 1u, NULL)) {
        _exit(4);
    }
    sce_sim_run_t run;
    memset(&run, 0, sizeof(run));
    run.deployment = "a_machine_on_the_wall_clock";
    run.strategy.kind = SCE_SIM_UNIFORM;
    run.strategy.seed = 0u;
    run.write = write_to_fd;
    run.write_context = &fd;
    (void)sce_sim_run(&g_sim, &run);
    /* No machine read the clock. */
    _exit(3);
}

static void a_machine_that_reads_the_wall_clock_ends_the_run(void) {
    int fds[2];
    if (pipe(fds) != 0) {
        fail("wall clock: no pipe to the child");
        return;
    }
    (void)fflush(NULL);
    const pid_t child = fork();
    if (child < 0) {
        fail("wall clock: the child could not be made");
        return;
    }
    if (child == 0) {
        (void)close(fds[0]);
        run_a_machine_on_the_wall_clock(fds[1]);
    }
    (void)close(fds[1]);
    size_t len = 0u;
    for (;;) {
        const ssize_t n = read(fds[0], g_file + len, sizeof(g_file) - 1u - len);
        if (n < 0 && errno == EINTR) {
            continue;
        }
        if (n <= 0) {
            break;
        }
        len += (size_t)n;
    }
    (void)close(fds[0]);
    g_file[len] = '\0';
    int status = 0;
    while (waitpid(child, &status, 0) < 0) {
        if (errno != EINTR) {
            fail("wall clock: the child could not be waited for");
            return;
        }
    }
    if (!WIFSIGNALED(status) || WTERMSIG(status) != SIGABRT) {
        fail("wall clock: the run of a machine that reads the wall clock ended with the status %d, where the trap "
             "stops it with SIGABRT",
             status);
    }
    same_text("a_machine_on_the_wall_clock", "its schedule", g_file, len, k_wall_clock_schedule,
              sizeof(k_wall_clock_schedule) - 1u);
}

/* ── The wire schema ───────────────────────────────────────────────────── */

static void the_schema_file_declares_the_status_this_host_does(void) {
    size_t len = 0u;
    sce_jv_t root;
    sce_jv_t status;
    sce_jv_t properties;
    sce_jv_t version;
    uint64_t constant = 0u;
    sce_saved_error_t err;
    if (!read_file(SCE_SIM_SCHEMA_PATH, g_file, sizeof(g_file), &len) || !sce_json_parse(g_file, len, &root, &err)) {
        fail("%s cannot be read as JSON", SCE_SIM_SCHEMA_PATH);
        return;
    }
    if (!member(root, "x-sce-schema-status", SCE_JSON_STRING, &status) ||
        !sce_jv_string_is(status, SCE_SIM_SCHEDULE_SCHEMA_STATUS)) {
        fail("%s does not declare the status %s, which sce/sim.h does (SCE_WIRE_CONTRACTS.md)", SCE_SIM_SCHEMA_PATH,
             SCE_SIM_SCHEDULE_SCHEMA_STATUS);
    }
    if (!member(root, "properties", SCE_JSON_OBJECT, &properties) ||
        !member(properties, "version", SCE_JSON_OBJECT, &version) || !member_u64(version, "const", &constant) ||
        constant != (uint64_t)SCE_SIM_SCHEDULE_VERSION) {
        fail("%s does not hold a schedule to the version %u this host writes", SCE_SIM_SCHEMA_PATH,
             (unsigned)SCE_SIM_SCHEDULE_VERSION);
    }
}

/* ── Room for what a step tells ────────────────────────────────────────── */

/* The schedule `text` cut to its first `entries` entries and ended with `end`,
   as the host lays it out (docs/SCE_SIM_HOST.md section 7). */
static bool cut(const char *text, size_t entries, const char *end, char *out, size_t cap, size_t *out_len) {
    static const char open[] = "  \"entries\": [";
    const char *list = strstr(text, open);
    if (list == NULL || entries == 0u) {
        return false;
    }
    const char *line = list + sizeof(open) - 1u;
    const char *line_end = line;
    for (size_t i = 0u; i < entries; ++i) {
        line = line_end + 1u;
        line_end = strchr(line, '\n');
        if (line_end == NULL) {
            return false;
        }
    }
    size_t kept = (size_t)(line_end - text);
    if (kept > 0u && text[kept - 1u] == ',') {
        kept--;
    }
    const int n = snprintf(out, cap, "%.*s\n  ],\n  \"end\": %s\n}\n", (int)kept, text, end);
    if (n < 0 || (size_t)n >= cap) {
        return false;
    }
    *out_len = (size_t)n;
    return true;
}

/* docs/SCE_SIM_HOST.md section 5: the run of uniform_seed_0 on a host with room
   for one thing told per step. Its first eleven entries tell at most one each;
   the twelfth, a step of machine 0 that enters inputs 0 and 3, tells two, and
   the run ends at the bound told, that step taken and counted and not written. */
static void a_step_that_tells_past_the_host_s_room_ends_the_run(sce_jv_t kit) {
    static const char name[] = "uniform_seed_0, with room for one thing told";
    sce_jv_t runs;
    sce_jiter_t it;
    sce_jv_t run;
    sce_jv_t run_name;
    char deployment_id[WORD_CAP];
    char file[WORD_CAP];
    sce_jv_t deployment;
    sce_sim_run_t spec;
    bool seeded = false;
    size_t len = 0u;
    if (!member(kit, "runs", SCE_JSON_ARRAY, &runs) || !sce_jv_iter(runs, &it) || !sce_jiter_element(&it, &run) ||
        !member(run, "name", SCE_JSON_STRING, &run_name) || !sce_jv_string_is(run_name, "uniform_seed_0")) {
        fail("the kit's first run is not uniform_seed_0, whose steps this build counts");
        return;
    }
    if (!read_run(kit, run, name, deployment_id, &deployment, &spec, &seeded) ||
        !run_once(name, deployment, &spec, &g_first)) {
        return;
    }
    const sce_sim_result_t *r = &g_first.result;
    if (r->end != SCE_SIM_END_BOUND || r->bound != SCE_SIM_BOUND_TOLD || r->limit != (uint64_t)SCE_SIM_MAX_TOLD ||
        r->entries != 11u || r->steps != 12u) {
        fail("%s: the run ended as %s after %" PRIu64 " steps and %" PRIu64 " entries, where the bound told of %u "
             "ends it after 12 and 11",
             name, sce_sim_end_name(r->end), r->steps, r->entries, (unsigned)SCE_SIM_MAX_TOLD);
    }
    char end[96];
    (void)snprintf(end, sizeof(end), "{\"reason\": \"bound\", \"bound\": \"told\", \"limit\": %u}",
                   (unsigned)SCE_SIM_MAX_TOLD);
    if (!member_word(run, "schedule", file, sizeof(file)) || !read_kit_file(file, g_file, sizeof(g_file), &len) ||
        !cut(g_file, 11u, end, g_expected, sizeof(g_expected), &len)) {
        fail("%s: the kit's schedule of the run cannot be cut to its first eleven entries", name);
        return;
    }
    same_text(name, "its schedule", g_first.schedule, g_first.len, g_expected, len);
}

int main(void) {
    size_t len = 0u;
    sce_jv_t kit;
    uint64_t version = 0u;
    sce_saved_error_t err;
    if (!read_kit_file("kit.json", g_kit_text, sizeof(g_kit_text), &len)) {
        return 1;
    }
    if (!sce_json_parse(g_kit_text, len, &kit, &err) || !member_u64(kit, "version", &version) || version != 1u) {
        (void)fprintf(stderr, "FAIL: %s/kit.json is not a kit of version 1\n", SCE_SIM_KIT_DIR);
        return 1;
    }
    if (SCE_SIM_MAX_TOLD < 2u) {
        a_step_that_tells_past_the_host_s_room_ends_the_run(kit);
    } else {
        the_generator_gives_the_kit_s_vectors(kit);
        each_run_of_the_kit(kit);
        a_machine_that_reads_the_wall_clock_ends_the_run();
        the_schema_file_declares_the_status_this_host_does();
    }
    if (g_failures != 0) {
        (void)fprintf(stderr, "FAIL: %d check(s) of the simulation host\n", g_failures);
        return 1;
    }
    (void)printf("PASS: the simulation host (SCE_SIM_MAX_TOLD %u)\n", (unsigned)SCE_SIM_MAX_TOLD);
    return 0;
}

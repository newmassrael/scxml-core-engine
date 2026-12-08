/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * The C11 lane's simulation host (sce/sim.h). Every rule it keeps is a section of
 * docs/SCE_SIM_HOST.md, named where it is kept.
 */
#include "sce/sim.h"

#include <stdio.h>
#include <string.h>

#include "sce/saved_json.h"

/* The run going on in this process: what the inbox port and the clock trap
 * reach. The host is one thread (ADR 0178, D5), so one run goes on at a time. */
static sce_sim_t *sim_current_ = NULL;

/* ── The generator (section 1) ─────────────────────────────────────────────── */

void sce_sim_rng_seed(sce_sim_rng_t *rng, uint64_t seed) {
    rng->state = seed;
    rng->draws = 0u;
}

uint64_t sce_sim_rng_next(sce_sim_rng_t *rng) {
    rng->state += UINT64_C(0x9E3779B97F4A7C15);
    uint64_t z = rng->state;
    z = (z ^ (z >> 30)) * UINT64_C(0xBF58476D1CE4E5B9);
    z = (z ^ (z >> 27)) * UINT64_C(0x94D049BB133111EB);
    rng->draws++;
    return z ^ (z >> 31);
}

/* Section 1.1: the draws under 2^64 mod n are refused, so what is left holds a
 * whole multiple of n values. */
uint64_t sce_sim_rng_below(sce_sim_rng_t *rng, uint64_t n) {
    if (n <= 1u) {
        return 0u;
    }
    const uint64_t threshold = (UINT64_C(0) - n) % n;
    for (;;) {
        const uint64_t x = sce_sim_rng_next(rng);
        if (x >= threshold) {
            return x % n;
        }
    }
}

/* ── pct (section 4.2) ─────────────────────────────────────────────────────── */

bool sce_sim_pct_init(sce_sim_pct_t *pct, sce_sim_rng_t *rng, size_t actors, uint32_t depth, uint64_t steps) {
    if (actors == 0u || actors > SCE_SIM_MAX_ACTORS || depth == 0u || depth - 1u > SCE_SIM_MAX_PCT_CHANGE_POINTS ||
        steps == 0u) {
        return false;
    }
    uint64_t order[SCE_SIM_MAX_ACTORS];
    for (size_t a = 0u; a < actors; ++a) {
        order[a] = (uint64_t)a;
    }
    /* Fisher-Yates (Knuth, TAOCP vol. 2, section 3.4.2, Algorithm P). */
    for (size_t i = actors - 1u; i >= 1u; --i) {
        const size_t j = (size_t)sce_sim_rng_below(rng, (uint64_t)i + 1u);
        const uint64_t held = order[i];
        order[i] = order[j];
        order[j] = held;
    }
    pct->depth = depth;
    for (size_t a = 0u; a < actors; ++a) {
        pct->priority[a] = (uint64_t)depth + order[a];
    }
    pct->change_points = depth - 1u;
    for (uint32_t i = 0u; i < pct->change_points; ++i) {
        pct->change_point[i] = 1u + sce_sim_rng_below(rng, steps);
    }
    return true;
}

/* ── Names ─────────────────────────────────────────────────────────────────── */

const char *sce_sim_end_name(sce_sim_end_t end) {
    switch (end) {
    case SCE_SIM_END_QUIESCENT:
        return "quiescent";
    case SCE_SIM_END_BOUND:
        return "bound";
    case SCE_SIM_END_LOOP:
        return "loop";
    case SCE_SIM_END_REFUSED:
        return "refused";
    case SCE_SIM_END_SCRIPT_END:
        return "script_end";
    case SCE_SIM_END_WALL_CLOCK:
        return "wall_clock";
    case SCE_SIM_END_NOT_RUN:
        return "not_run";
    }
    return "";
}

const char *sce_sim_bound_name(sce_sim_bound_t bound) {
    switch (bound) {
    case SCE_SIM_BOUND_STEPS:
        return "steps";
    case SCE_SIM_BOUND_ENTRIES:
        return "entries";
    case SCE_SIM_BOUND_TIME_MS:
        return "time_ms";
    case SCE_SIM_BOUND_TOLD:
        return "told";
    }
    return "";
}

const char *sce_sim_refusal_name(sce_sim_refusal_t why) {
    switch (why) {
    case SCE_SIM_NO_SUCH_ACTOR:
        return "no_such_actor";
    case SCE_SIM_ACTOR_NOT_RUNNABLE:
        return "actor_not_runnable";
    case SCE_SIM_ACTION_NOT_OFFERED:
        return "action_not_offered";
    case SCE_SIM_OUTCOME_NOT_OFFERED:
        return "outcome_not_offered";
    case SCE_SIM_TIME_NOT_OFFERED:
        return "time_not_offered";
    }
    return "";
}

static const char *sim_kind_name(sce_sim_kind_t kind) {
    switch (kind) {
    case SCE_SIM_KIND_MACHINE:
        return "machine";
    case SCE_SIM_KIND_DOOR:
        return "door";
    case SCE_SIM_KIND_TIME:
        return "time";
    case SCE_SIM_KIND_LINK:
        return "link";
    case SCE_SIM_KIND_MESH:
        return "mesh";
    case SCE_SIM_KIND_WORLD_CALL:
        return "world_call";
    case SCE_SIM_KIND_UPCALL:
        return "upcall";
    case SCE_SIM_KIND_HOST_INVOCATION:
        return "host_invocation";
    }
    return "";
}

static const char *sim_reason_name(sce_sim_outcome_t outcome) {
    switch (outcome) {
    case SCE_SIM_REFUSED_FULL:
        return "full";
    case SCE_SIM_REFUSED_ENDED:
        return "ended";
    case SCE_SIM_REFUSED_UNKNOWN:
        return "unknown";
    case SCE_SIM_TAKEN:
        break;
    }
    return "";
}

/* ── The host and its actors (section 2) ───────────────────────────────────── */

void sce_sim_init(sce_sim_t *sim, uint64_t start_ms) {
    memset(sim, 0, sizeof(*sim));
    /* The machines' clock counts microseconds; the schedule's, milliseconds. */
    sim->clock = sce_clock_manual(sce_clock_us_of_ms(start_ms));
}

/* What time it is on the schedule, in milliseconds: the whole ones of the
 * machines' clock, which only a whole millisecond of the schedule moves. */
static uint64_t sim_now_ms_(const sce_sim_t *sim) {
    return sim->clock.now_us / 1000u;
}

const sce_clock_t *sce_sim_clock(const sce_sim_t *sim) {
    return &sim->clock;
}

static bool sim_refuse_(sce_sim_t *sim, const char *why) {
    if (sim->refused == NULL) {
        sim->refused = why;
    }
    return false;
}

bool sce_sim_add_machine(sce_sim_t *sim, void *machine, const sce_sim_machine_ops_t *ops, uint32_t capacity,
                         size_t *actor) {
    if (sim->actor_count >= SCE_SIM_MAX_ACTORS) {
        return sim_refuse_(sim, "the deployment has more actors than SCE_SIM_MAX_ACTORS");
    }
    if (capacity == 0u || capacity > SCE_SIM_MAX_HELD) {
        return sim_refuse_(sim, "a machine's inbox holds no input, or more than SCE_SIM_MAX_HELD");
    }
    if (machine == NULL || ops == NULL || !ops->hold_to_one_event(machine)) {
        return sim_refuse_(sim, "a machine refused the external-event budget of one");
    }
    sce_sim_actor_t *added = &sim->actors[sim->actor_count];
    memset(added, 0, sizeof(*added));
    added->is_machine = true;
    added->machine = machine;
    added->ops = ops;
    added->capacity = capacity;
    if (actor != NULL) {
        *actor = sim->actor_count;
    }
    sim->actor_count++;
    return true;
}

bool sce_sim_add_poster(sce_sim_t *sim, const sce_sim_input_t *inputs, size_t count, size_t *actor) {
    if (sim->actor_count >= SCE_SIM_MAX_ACTORS) {
        return sim_refuse_(sim, "the deployment has more actors than SCE_SIM_MAX_ACTORS");
    }
    for (size_t i = 0u; i < count; ++i) {
        if (inputs[i].session >= sim->actor_count || !sim->actors[inputs[i].session].is_machine ||
            inputs[i].door_input == NULL) {
            return sim_refuse_(sim, "a poster's input names a session that is no machine added before it");
        }
    }
    sce_sim_actor_t *added = &sim->actors[sim->actor_count];
    memset(added, 0, sizeof(*added));
    added->is_machine = false;
    added->inputs = inputs;
    added->input_count = count;
    if (actor != NULL) {
        *actor = sim->actor_count;
    }
    sim->actor_count++;
    return true;
}

/* How long until the machine's next scheduled entry is due; -1 for none, and
 * for a machine whose run has ended, which takes no more steps. */
static int64_t sim_until_due_(const sce_sim_actor_t *a) {
    if (a->ended || a->ops->until_due_ms == NULL) {
        return -1;
    }
    return a->ops->until_due_ms(a->machine);
}

/* Section 2: whether an actor has a step to take at the present instant. */
static bool sim_runnable_(const sce_sim_actor_t *a) {
    if (!a->is_machine) {
        return a->next < a->input_count;
    }
    if (a->ended) {
        return false;
    }
    return a->held_count != 0u || a->ops->queued(a->machine) || sim_until_due_(a) == 0;
}

/* The other posts under way to the machine `session`, besides the one of the
 * poster `poster`: InboxService.tla's `UnderWay`. */
static size_t sim_under_way_(const sce_sim_t *sim, size_t poster, size_t session) {
    size_t n = 0u;
    for (size_t k = 0u; k < sim->actor_count; ++k) {
        const sce_sim_actor_t *a = &sim->actors[k];
        if (k != poster && !a->is_machine && a->under_way && a->inputs[a->next].session == session) {
            n++;
        }
    }
    return n;
}

/* Section 2.2: whether the decision of the poster `k`'s post under way offers a
 * refusal as full the door did not give: the inbox has room, and what it holds
 * with the other posts under way to it reaches its capacity. */
static bool sim_full_offered_(const sce_sim_t *sim, size_t k) {
    const sce_sim_actor_t *p = &sim->actors[k];
    const size_t session = p->inputs[p->next].session;
    const sce_sim_actor_t *m = &sim->actors[session];
    return m->held_count < (size_t)m->capacity && m->held_count + sim_under_way_(sim, k, session) >= m->capacity;
}

/* The alternatives of the actor `k`'s next step (section 2.2). */
static uint64_t sim_alternatives_(const sce_sim_t *sim, size_t k) {
    const sce_sim_actor_t *a = &sim->actors[k];
    if (a->is_machine || !a->under_way) {
        return 1u;
    }
    return sim_full_offered_(sim, k) ? 2u : 1u;
}

/* The earliest instant a machine's scheduled entry is due, in `*at`; false when
 * none is scheduled. */
static bool sim_earliest_due_(const sce_sim_t *sim, uint64_t *at) {
    bool any = false;
    for (size_t k = 0u; k < sim->actor_count; ++k) {
        const sce_sim_actor_t *a = &sim->actors[k];
        if (!a->is_machine) {
            continue;
        }
        const int64_t until = sim_until_due_(a);
        if (until < 0) {
            continue;
        }
        const uint64_t due = sim_now_ms_(sim) + (uint64_t)until;
        if (!any || due < *at) {
            *at = due;
            any = true;
        }
    }
    return any;
}

/* ── The schedule's text (section 7) ───────────────────────────────────────── */

static void sim_write_(sce_sim_t *sim, const char *text, size_t len) {
    if (!sim->writing) {
        return;
    }
    if (!sim->run->write(sim->run->write_context, text, len)) {
        sim->writing = false;
    }
}

/* Write the line `w` built into `sim->line`; a line past SCE_SIM_LINE_CAP is not
 * written, and the writer takes no more of the run. */
static void sim_write_line_(sce_sim_t *sim, sce_jw_t *w) {
    if (!sce_jw_finish(w)) {
        sim->writing = false;
        return;
    }
    sim_write_(sim, sim->line, w->len);
}

static void sim_write_seed_(sce_jw_t *w, uint64_t seed) {
    char hex[17];
    (void)snprintf(hex, sizeof(hex), "%016llx", (unsigned long long)seed);
    sce_jw_string(w, hex);
}

static void sim_write_header_(sce_sim_t *sim) {
    const sce_sim_run_t *run = sim->run;
    sce_jw_t w;
    sce_jw_init(&w, sim->line, sizeof(sim->line));
    sce_jw_raw(&w, "{\n  \"format\": \"sce-sim-schedule\",\n  \"version\": ");
    sce_jw_uint(&w, SCE_SIM_SCHEDULE_VERSION);
    sce_jw_raw(&w, ",\n  \"deployment\": ");
    sce_jw_string(&w, run->deployment != NULL ? run->deployment : "");
    sce_jw_raw(&w, ",\n  \"strategy\": ");
    switch (run->strategy.kind) {
    case SCE_SIM_UNIFORM:
        sce_jw_raw(&w, "{\"kind\": \"uniform\", \"seed\": ");
        sim_write_seed_(&w, run->strategy.seed);
        sce_jw_raw(&w, "}");
        break;
    case SCE_SIM_PCT:
        sce_jw_raw(&w, "{\"kind\": \"pct\", \"seed\": ");
        sim_write_seed_(&w, run->strategy.seed);
        sce_jw_raw(&w, ", \"depth\": ");
        sce_jw_uint(&w, run->strategy.depth);
        sce_jw_raw(&w, ", \"steps\": ");
        sce_jw_uint(&w, run->strategy.steps);
        sce_jw_raw(&w, "}");
        break;
    case SCE_SIM_SCRIPT:
        sce_jw_raw(&w, "{\"kind\": \"script\"}");
        break;
    }
    sce_jw_raw(&w, ",\n  \"entries\": [");
    sim_write_line_(sim, &w);
}

/* Begin an entry's line: what stands before it, and its kind. */
static void sim_entry_begin_(sce_sim_t *sim, sce_jw_t *w, sce_sim_kind_t kind) {
    sce_jw_init(w, sim->line, sizeof(sim->line));
    sce_jw_raw(w, sim->entries == 0u ? "\n    " : ",\n    ");
    sce_jw_raw(w, "{\"kind\": ");
    sce_jw_string(w, sim_kind_name(kind));
}

static void sim_write_offered_(sce_jw_t *w, uint64_t actors, uint64_t alternatives) {
    sce_jw_raw(w, ", \"offered\": {\"actors\": ");
    sce_jw_uint(w, actors);
    sce_jw_raw(w, ", \"alternatives\": ");
    sce_jw_uint(w, alternatives);
    sce_jw_raw(w, "}");
}

static void sim_entry_end_(sce_sim_t *sim, sce_jw_t *w) {
    sce_jw_raw(w, "}");
    sim_write_line_(sim, w);
    sim->entries++;
}

static void sim_write_machine_entry_(sce_sim_t *sim, size_t k, uint64_t actors) {
    sce_jw_t w;
    sim_entry_begin_(sim, &w, SCE_SIM_KIND_MACHINE);
    sce_jw_raw(&w, ", \"actor\": ");
    sce_jw_uint(&w, (uint64_t)k);
    sce_jw_raw(&w, ", \"module\": \"AppendixD\", \"action\": \"Macrostep\", \"args\": {}");
    sim_write_offered_(&w, actors, 1u);
    sce_jw_raw(&w, ", \"told\": [");
    for (size_t i = 0u; i < sim->told_count; ++i) {
        if (i > 0u) {
            sce_jw_raw(&w, ", ");
        }
        switch (sim->told[i]) {
        case SCE_SIM_TOLD_ENTER:
            sce_jw_raw(&w, "{\"action\": \"Enter\", \"input\": ");
            sce_jw_uint(&w, sim->told_input[i]);
            sce_jw_raw(&w, "}");
            break;
        case SCE_SIM_TOLD_OWN:
            sce_jw_raw(&w, "{\"action\": \"Own\"}");
            break;
        case SCE_SIM_TOLD_END:
            sce_jw_raw(&w, "{\"action\": \"End\"}");
            break;
        }
    }
    sce_jw_raw(&w, "]");
    sim_entry_end_(sim, &w);
}

static void sim_write_door_entry_(sce_sim_t *sim, size_t k, sce_sim_door_action_t action, const sce_sim_input_t *in,
                                  sce_sim_outcome_t outcome, uint64_t actors, uint64_t alternatives) {
    sce_jw_t w;
    sim_entry_begin_(sim, &w, SCE_SIM_KIND_DOOR);
    sce_jw_raw(&w, ", \"actor\": ");
    sce_jw_uint(&w, (uint64_t)k);
    sce_jw_raw(&w, ", \"module\": \"InboxService\", \"action\": ");
    sce_jw_raw(&w, action == SCE_SIM_DOOR_BEGIN ? "\"Begin\"" : "\"Post\"");
    sce_jw_raw(&w, ", \"args\": {\"session\": ");
    sce_jw_uint(&w, (uint64_t)in->session);
    sce_jw_raw(&w, ", \"input\": ");
    sce_jw_uint(&w, in->input);
    sce_jw_raw(&w, ", \"door\": \"handle\"");
    if (action == SCE_SIM_DOOR_POST) {
        if (outcome == SCE_SIM_TAKEN) {
            sce_jw_raw(&w, ", \"outcome\": \"taken\"");
        } else {
            sce_jw_raw(&w, ", \"outcome\": \"refused\", \"reason\": ");
            sce_jw_string(&w, sim_reason_name(outcome));
        }
    }
    sce_jw_raw(&w, "}");
    sim_write_offered_(&w, actors, alternatives);
    sim_entry_end_(sim, &w);
}

static void sim_write_time_entry_(sce_sim_t *sim, uint64_t to_ms) {
    sce_jw_t w;
    sim_entry_begin_(sim, &w, SCE_SIM_KIND_TIME);
    sce_jw_raw(&w, ", \"action\": \"Advance\", \"args\": {\"to_ms\": ");
    sce_jw_uint(&w, to_ms);
    sce_jw_raw(&w, "}");
    sim_write_offered_(&w, 0u, 1u);
    sim_entry_end_(sim, &w);
}

/* End the run as `result` says, and write its end (section 7). */
static void sim_end_(sce_sim_t *sim, sce_sim_result_t *result) {
    sce_jw_t w;
    sce_jw_init(&w, sim->line, sizeof(sim->line));
    sce_jw_raw(&w, sim->entries == 0u ? "],\n" : "\n  ],\n");
    sce_jw_raw(&w, "  \"end\": {\"reason\": ");
    sce_jw_string(&w, sce_sim_end_name(result->end));
    switch (result->end) {
    case SCE_SIM_END_BOUND:
        sce_jw_raw(&w, ", \"bound\": ");
        sce_jw_string(&w, sce_sim_bound_name(result->bound));
        sce_jw_raw(&w, ", \"limit\": ");
        sce_jw_uint(&w, result->limit);
        break;
    case SCE_SIM_END_LOOP:
        sce_jw_raw(&w, ", \"actor\": ");
        sce_jw_uint(&w, (uint64_t)result->actor);
        sce_jw_raw(&w, ", \"steps\": ");
        sce_jw_uint(&w, result->loop_steps);
        break;
    case SCE_SIM_END_REFUSED:
        sce_jw_raw(&w, ", \"entry\": ");
        sce_jw_uint(&w, (uint64_t)result->entry);
        sce_jw_raw(&w, ", \"why\": ");
        sce_jw_string(&w, sce_sim_refusal_name(result->why));
        break;
    case SCE_SIM_END_QUIESCENT:
    case SCE_SIM_END_SCRIPT_END:
    case SCE_SIM_END_WALL_CLOCK:
    case SCE_SIM_END_NOT_RUN:
        break;
    }
    sce_jw_raw(&w, "}\n}\n");
    sim_write_line_(sim, &w);
    sim->ended = true;
    result->steps = sim->steps;
    result->entries = sim->entries;
    result->now_ms = sim_now_ms_(sim);
    result->written = sim->writing;
}

/* ── Steps (sections 2 and 3) ──────────────────────────────────────────────── */

static void sim_tell_(sce_sim_t *sim, sce_sim_told_t told, uint64_t input) {
    if (sim->told_count >= SCE_SIM_MAX_TOLD) {
        sim->told_past_room = true;
        return;
    }
    sim->told[sim->told_count] = told;
    sim->told_input[sim->told_count] = input;
    sim->told_count++;
}

void sce_sim_tell_enqueue(const void *machine, bool posted, bool entered) {
    sce_sim_t *sim = sim_current_;
    if (sim == NULL || !sim->stepping || !entered) {
        return;
    }
    sce_sim_actor_t *a = &sim->actors[sim->stepping_actor];
    if (a->machine != machine) {
        return;
    }
    if (!posted) {
        sim_tell_(sim, SCE_SIM_TOLD_OWN, 0u);
        return;
    }
    /* The inputs enter in the order the inbox took them, which is the order the
       host posted them in. */
    if (a->held_count == 0u) {
        sim->told_past_room = true;
        return;
    }
    const uint64_t input = a->held[a->held_first];
    a->held_first = (a->held_first + 1u) % SCE_SIM_MAX_HELD;
    a->held_count--;
    sim_tell_(sim, SCE_SIM_TOLD_ENTER, input);
}

/* A machine's step: one drive, and what the door told during it (section 2.1).
 * False when it told more than the host has room for, and the run then ends at
 * the bound `told` with the step unwritten. */
static bool sim_machine_step_(sce_sim_t *sim, size_t k, uint64_t actors) {
    sce_sim_actor_t *a = &sim->actors[k];
    sim->told_count = 0u;
    sim->told_past_room = false;
    sim->stepping = true;
    sim->stepping_actor = k;
    a->ops->drive(a->machine);
    sim->stepping = false;
    if (!a->ended && a->ops->ended(a->machine)) {
        a->ended = true;
        sim_tell_(sim, SCE_SIM_TOLD_END, 0u);
    }
    a->streak++;
    if (sim->told_past_room) {
        return false;
    }
    sim_write_machine_entry_(sim, k, actors);
    return true;
}

static void sim_hold_(sce_sim_actor_t *m, uint64_t input) {
    m->held[(m->held_first + m->held_count) % SCE_SIM_MAX_HELD] = input;
    m->held_count++;
}

/* A poster's `Begin`. */
static void sim_begin_(sce_sim_t *sim, size_t k, uint64_t actors) {
    sce_sim_actor_t *p = &sim->actors[k];
    p->under_way = true;
    sim_write_door_entry_(sim, k, SCE_SIM_DOOR_BEGIN, &p->inputs[p->next], SCE_SIM_TAKEN, actors, 1u);
}

/* A poster's `Post`, decided by the alternative `alternative` of section 2.2:
 * the door's answer (0) or a refusal as full the door did not give (1). */
static void sim_post_(sce_sim_t *sim, size_t k, uint64_t alternative, uint64_t actors, uint64_t alternatives) {
    sce_sim_actor_t *p = &sim->actors[k];
    const sce_sim_input_t *in = &p->inputs[p->next];
    sce_sim_actor_t *m = &sim->actors[in->session];
    sce_sim_outcome_t outcome = SCE_SIM_REFUSED_FULL;
    if (alternative == 0u) {
        /* A post through a handle to an inbox that never closes is refused only
           for room (docs/adr/0147, D1). */
        if (m->ops->post(m->machine, in->door_input)) {
            sim_hold_(m, in->input);
            outcome = SCE_SIM_TAKEN;
        }
    } else {
        m->ops->count_refusal(m->machine);
    }
    p->under_way = false;
    p->next++;
    sim_write_door_entry_(sim, k, SCE_SIM_DOOR_POST, in, outcome, actors, alternatives);
}

/* After an actor's step: count it, and lower the priority of the actor that
 * reached a change point of pct (section 4.2). */
static void sim_after_actor_step_(sce_sim_t *sim, size_t k) {
    sim->steps++;
    if (sim->run->strategy.kind != SCE_SIM_PCT) {
        return;
    }
    for (uint32_t i = 0u; i < sim->pct.change_points; ++i) {
        if (sim->pct.change_point[i] == sim->steps) {
            sim->pct.priority[k] = (uint64_t)sim->pct.depth - ((uint64_t)i + 1u);
        }
    }
}

/* The runnable actors, in actor order. */
static size_t sim_runnable_actors_(const sce_sim_t *sim, size_t *runnable) {
    size_t n = 0u;
    for (size_t k = 0u; k < sim->actor_count; ++k) {
        if (sim_runnable_(&sim->actors[k])) {
            runnable[n++] = k;
        }
    }
    return n;
}

/* Take the step of the actor `k` with the alternative `alternative`, chosen
 * among `actors` runnable actors. False when the run ended in it. */
static bool sim_take_(sce_sim_t *sim, size_t k, uint64_t alternative, uint64_t actors, sce_sim_result_t *result) {
    sce_sim_actor_t *a = &sim->actors[k];
    if (a->is_machine) {
        if (!sim_machine_step_(sim, k, actors)) {
            sim->steps++;
            result->end = SCE_SIM_END_BOUND;
            result->bound = SCE_SIM_BOUND_TOLD;
            result->limit = SCE_SIM_MAX_TOLD;
            return false;
        }
    } else if (!a->under_way) {
        sim_begin_(sim, k, actors);
    } else {
        sim_post_(sim, k, alternative, actors, sim_alternatives_(sim, k));
    }
    sim_after_actor_step_(sim, k);
    return true;
}

/* ── A script's entry (section 6) ──────────────────────────────────────────── */

static bool sim_refused_(sce_sim_result_t *result, size_t entry, sce_sim_refusal_t why) {
    result->end = SCE_SIM_END_REFUSED;
    result->entry = entry;
    result->why = why;
    return false;
}

/* Replay the script's next entry, or refuse it. False when the run ended. */
static bool sim_replay_(sce_sim_t *sim, sce_sim_result_t *result) {
    const size_t at = sim->replayed;
    const sce_sim_entry_t *e = &sim->run->script[at];
    size_t runnable[SCE_SIM_MAX_ACTORS];
    const size_t n = sim_runnable_actors_(sim, runnable);
    if (e->kind == SCE_SIM_KIND_TIME) {
        uint64_t due = 0u;
        if (n != 0u || !sim_earliest_due_(sim, &due) || e->to_ms <= sim_now_ms_(sim) || e->to_ms > due) {
            return sim_refused_(result, at, SCE_SIM_TIME_NOT_OFFERED);
        }
        if (sim->run->bounds.time_ms != 0u && e->to_ms > sim->run->bounds.time_ms) {
            result->end = SCE_SIM_END_BOUND;
            result->bound = SCE_SIM_BOUND_TIME_MS;
            result->limit = sim->run->bounds.time_ms;
            return false;
        }
        sim->clock.now_us = sce_clock_us_of_ms(e->to_ms);
        sim_write_time_entry_(sim, e->to_ms);
        sim->replayed++;
        return true;
    }
    if (e->kind != SCE_SIM_KIND_MACHINE && e->kind != SCE_SIM_KIND_DOOR) {
        /* A kind of choice this deployment offers none of. */
        return sim_refused_(result, at, SCE_SIM_ACTION_NOT_OFFERED);
    }
    if (e->actor >= sim->actor_count || sim->actors[e->actor].is_machine != (e->kind == SCE_SIM_KIND_MACHINE)) {
        return sim_refused_(result, at, SCE_SIM_NO_SUCH_ACTOR);
    }
    const sce_sim_actor_t *a = &sim->actors[e->actor];
    if (!sim_runnable_(a)) {
        return sim_refused_(result, at, SCE_SIM_ACTOR_NOT_RUNNABLE);
    }
    uint64_t alternative = 0u;
    if (e->kind == SCE_SIM_KIND_DOOR) {
        const sce_sim_input_t *in = &a->inputs[a->next];
        const bool is_post = e->action == SCE_SIM_DOOR_POST;
        if (is_post != a->under_way || e->session != in->session || e->input != in->input ||
            e->via != SCE_SIM_VIA_HANDLE) {
            return sim_refused_(result, at, SCE_SIM_ACTION_NOT_OFFERED);
        }
        if (is_post) {
            const sce_sim_actor_t *m = &sim->actors[in->session];
            const bool room = m->held_count < (size_t)m->capacity;
            if (e->outcome == SCE_SIM_TAKEN) {
                if (!room) {
                    return sim_refused_(result, at, SCE_SIM_OUTCOME_NOT_OFFERED);
                }
            } else if (e->outcome == SCE_SIM_REFUSED_FULL) {
                if (room) {
                    if (!sim_full_offered_(sim, e->actor)) {
                        return sim_refused_(result, at, SCE_SIM_OUTCOME_NOT_OFFERED);
                    }
                    alternative = 1u;
                }
            } else {
                return sim_refused_(result, at, SCE_SIM_OUTCOME_NOT_OFFERED);
            }
        }
    }
    sim->replayed++;
    return sim_take_(sim, e->actor, alternative, (uint64_t)n, result);
}

/* ── A run (section 5) ─────────────────────────────────────────────────────── */

static sce_sim_result_t sim_not_run_(const char *why) {
    sce_sim_result_t result;
    memset(&result, 0, sizeof(result));
    result.end = SCE_SIM_END_NOT_RUN;
    result.not_run = why;
    return result;
}

/* Section 5, in order: a loop, quiescence, a named bound, a script, a seed. False
 * when the run ended before a step. */
static bool sim_step_(sce_sim_t *sim, sce_sim_result_t *result) {
    const sce_sim_run_t *run = sim->run;
    const uint64_t machine_steps =
        run->bounds.machine_steps != 0u ? run->bounds.machine_steps : (uint64_t)SCE_SIM_DEFAULT_MACHINE_STEPS;
    for (size_t k = 0u; k < sim->actor_count; ++k) {
        sce_sim_actor_t *a = &sim->actors[k];
        if (!a->is_machine) {
            continue;
        }
        if (!sim_runnable_(a)) {
            a->streak = 0u;
        } else if (a->streak >= machine_steps) {
            result->end = SCE_SIM_END_LOOP;
            result->actor = k;
            result->loop_steps = a->streak;
            return false;
        }
    }
    size_t runnable[SCE_SIM_MAX_ACTORS];
    const size_t n = sim_runnable_actors_(sim, runnable);
    uint64_t due = 0u;
    const bool any_due = sim_earliest_due_(sim, &due);
    const bool scripted = run->strategy.kind == SCE_SIM_SCRIPT;
    const bool script_left = scripted && sim->replayed < run->script_count;
    if (n == 0u && !any_due && !script_left) {
        result->end = SCE_SIM_END_QUIESCENT;
        return false;
    }
    if (run->bounds.steps != 0u && sim->steps >= run->bounds.steps) {
        result->end = SCE_SIM_END_BOUND;
        result->bound = SCE_SIM_BOUND_STEPS;
        result->limit = run->bounds.steps;
        return false;
    }
    if (run->bounds.entries != 0u && sim->entries >= run->bounds.entries) {
        result->end = SCE_SIM_END_BOUND;
        result->bound = SCE_SIM_BOUND_ENTRIES;
        result->limit = run->bounds.entries;
        return false;
    }
    if (scripted) {
        if (!script_left) {
            result->end = SCE_SIM_END_SCRIPT_END;
            return false;
        }
        return sim_replay_(sim, result);
    }
    if (n == 0u) {
        /* Next-event time advance (section 2.3): no choice, and no draw. */
        if (run->bounds.time_ms != 0u && due > run->bounds.time_ms) {
            result->end = SCE_SIM_END_BOUND;
            result->bound = SCE_SIM_BOUND_TIME_MS;
            result->limit = run->bounds.time_ms;
            return false;
        }
        sim->clock.now_us = sce_clock_us_of_ms(due);
        sim_write_time_entry_(sim, due);
        return true;
    }
    /* Section 3: which actor, then which alternative. */
    size_t k = runnable[0];
    if (run->strategy.kind == SCE_SIM_PCT) {
        for (size_t i = 1u; i < n; ++i) {
            if (sim->pct.priority[runnable[i]] > sim->pct.priority[k]) {
                k = runnable[i];
            }
        }
    } else {
        k = runnable[(size_t)sce_sim_rng_below(&sim->rng, (uint64_t)n)];
    }
    const uint64_t alternative = sce_sim_rng_below(&sim->rng, sim_alternatives_(sim, k));
    return sim_take_(sim, k, alternative, (uint64_t)n, result);
}

sce_sim_result_t sce_sim_run(sce_sim_t *sim, const sce_sim_run_t *run) {
    if (sim_current_ != NULL) {
        return sim_not_run_("another run is going on in this process");
    }
    if (sim->ran) {
        return sim_not_run_("a host runs its deployment once");
    }
    if (sim->refused != NULL) {
        return sim_not_run_(sim->refused);
    }
    if (sim->actor_count == 0u) {
        return sim_not_run_("the deployment has no actor");
    }
    if (run->strategy.kind == SCE_SIM_SCRIPT && run->script == NULL && run->script_count != 0u) {
        return sim_not_run_("a script of entries that are not given");
    }
    sce_sim_rng_seed(&sim->rng, run->strategy.seed);
    if (run->strategy.kind == SCE_SIM_PCT &&
        !sce_sim_pct_init(&sim->pct, &sim->rng, sim->actor_count, run->strategy.depth, run->strategy.steps)) {
        return sim_not_run_("pct's depth or steps is none, or past what the host was built for");
    }
    sim->ran = true;
    sim->run = run;
    sim->steps = 0u;
    sim->entries = 0u;
    sim->replayed = 0u;
    sim->writing = run->write != NULL;
    sim->ended = false;
    sim_current_ = sim;
    sim_write_header_(sim);
    sce_sim_result_t result;
    memset(&result, 0, sizeof(result));
    while (sim_step_(sim, &result)) {
    }
    sim_end_(sim, &result);
    sim_current_ = NULL;
    return result;
}

bool sce_sim_wall_clock_read(void) {
    sce_sim_t *sim = sim_current_;
    if (sim == NULL || sim->ended) {
        return false;
    }
    sce_sim_result_t result;
    memset(&result, 0, sizeof(result));
    result.end = SCE_SIM_END_WALL_CLOCK;
    sim->stepping = false;
    sim_end_(sim, &result);
    sim_current_ = NULL;
    return result.written;
}

/* ── Reading a script (section 6) ──────────────────────────────────────────── */

static bool sim_why_(char *why, size_t why_cap, const char *text) {
    if (why != NULL && why_cap > 0u) {
        (void)snprintf(why, why_cap, "%s", text);
    }
    return false;
}

/* A JSON number that is an unsigned decimal integer of 64 bits. */
static bool sim_json_u64_(sce_jv_t v, uint64_t *out) {
    if (sce_jv_kind(v) != SCE_JSON_NUMBER) {
        return false;
    }
    const size_t n = sce_jv_number_len(v);
    if (n == 0u || (n > 1u && v.p[0] == '0')) {
        return false;
    }
    uint64_t value = 0u;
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

static bool sim_member_u64_(sce_jv_t object, const char *name, uint64_t *out) {
    sce_jv_t v;
    return sce_jv_get(object, name, &v) && sim_json_u64_(v, out);
}

static bool sim_member_size_(sce_jv_t object, const char *name, size_t *out) {
    uint64_t value = 0u;
    if (!sim_member_u64_(object, name, &value) || value > (uint64_t)SIZE_MAX) {
        return false;
    }
    *out = (size_t)value;
    return true;
}

static bool sim_member_is_(sce_jv_t object, const char *name, const char *literal) {
    sce_jv_t v;
    return sce_jv_get(object, name, &v) && sce_jv_kind(v) == SCE_JSON_STRING && sce_jv_string_is(v, literal);
}

/* One entry of a schedule, as a script names its step. */
static bool sim_read_entry_(sce_jv_t v, sce_sim_entry_t *e) {
    static const sce_sim_kind_t kinds[] = {
        SCE_SIM_KIND_MACHINE,
        SCE_SIM_KIND_DOOR,
        SCE_SIM_KIND_TIME,
        SCE_SIM_KIND_LINK,
        SCE_SIM_KIND_MESH,
        SCE_SIM_KIND_UPCALL,
        SCE_SIM_KIND_HOST_INVOCATION,
        SCE_SIM_KIND_WORLD_CALL,
    };
    memset(e, 0, sizeof(*e));
    if (sce_jv_kind(v) != SCE_JSON_OBJECT) {
        return false;
    }
    bool known = false;
    for (size_t i = 0u; i < sizeof(kinds) / sizeof(kinds[0]); ++i) {
        if (sim_member_is_(v, "kind", sim_kind_name(kinds[i]))) {
            e->kind = kinds[i];
            known = true;
        }
    }
    if (!known) {
        return false;
    }
    sce_jv_t args;
    if (!sce_jv_get(v, "args", &args) || sce_jv_kind(args) != SCE_JSON_OBJECT) {
        return false;
    }
    if (e->kind == SCE_SIM_KIND_TIME) {
        return sim_member_is_(v, "action", "Advance") && sim_member_u64_(args, "to_ms", &e->to_ms);
    }
    if (!sim_member_size_(v, "actor", &e->actor)) {
        return false;
    }
    if (e->kind != SCE_SIM_KIND_DOOR) {
        return true;
    }
    if (sim_member_is_(v, "action", "Begin")) {
        e->action = SCE_SIM_DOOR_BEGIN;
    } else if (sim_member_is_(v, "action", "Post")) {
        e->action = SCE_SIM_DOOR_POST;
    } else {
        return false;
    }
    if (!sim_member_size_(args, "session", &e->session) || !sim_member_u64_(args, "input", &e->input)) {
        return false;
    }
    if (sim_member_is_(args, "door", "handle")) {
        e->via = SCE_SIM_VIA_HANDLE;
    } else if (sim_member_is_(args, "door", "addressed")) {
        e->via = SCE_SIM_VIA_ADDRESSED;
    } else {
        return false;
    }
    if (e->action == SCE_SIM_DOOR_BEGIN) {
        return true;
    }
    if (sim_member_is_(args, "outcome", "taken")) {
        e->outcome = SCE_SIM_TAKEN;
    } else if (!sim_member_is_(args, "outcome", "refused")) {
        return false;
    } else if (sim_member_is_(args, "reason", "full")) {
        e->outcome = SCE_SIM_REFUSED_FULL;
    } else if (sim_member_is_(args, "reason", "ended")) {
        e->outcome = SCE_SIM_REFUSED_ENDED;
    } else if (sim_member_is_(args, "reason", "unknown")) {
        e->outcome = SCE_SIM_REFUSED_UNKNOWN;
    } else {
        return false;
    }
    return true;
}

bool sce_sim_script_read(const char *text, size_t len, sce_sim_entry_t *entries, size_t cap, size_t *count, char *why,
                         size_t why_cap) {
    sce_jv_t root;
    sce_saved_error_t err;
    *count = 0u;
    if (!sce_json_parse(text, len, &root, &err)) {
        return sim_why_(why, why_cap, err.message);
    }
    uint64_t version = 0u;
    if (sce_jv_kind(root) != SCE_JSON_OBJECT || !sim_member_is_(root, "format", "sce-sim-schedule")) {
        return sim_why_(why, why_cap, "not a schedule: its format is not sce-sim-schedule");
    }
    if (!sim_member_u64_(root, "version", &version) || version != SCE_SIM_SCHEDULE_VERSION) {
        return sim_why_(why, why_cap, "a schedule of a version this host does not read");
    }
    sce_jv_t list;
    sce_jiter_t it;
    sce_jv_t element;
    if (!sce_jv_get(root, "entries", &list) || sce_jv_kind(list) != SCE_JSON_ARRAY || !sce_jv_iter(list, &it)) {
        return sim_why_(why, why_cap, "a schedule with no list of entries");
    }
    size_t n = 0u;
    while (sce_jiter_element(&it, &element)) {
        if (n >= cap) {
            return sim_why_(why, why_cap, "a schedule of more entries than the room it is read into");
        }
        if (!sim_read_entry_(element, &entries[n])) {
            char sentence[96];
            (void)snprintf(sentence, sizeof(sentence), "entry %zu is not an entry of a schedule", n);
            return sim_why_(why, why_cap, sentence);
        }
        n++;
    }
    *count = n;
    return true;
}

/*
 * SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
 * SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
 *
 * The C11 lane's simulation host (docs/adr/0178): it runs the generated machines
 * of one deployment, and the posters that post to them through their doors, on
 * one thread and one clock it alone moves, takes every choice the deployment
 * leaves open from one seed or one script, and writes every run's schedule
 * (`sce-sim-schedule.v1`). What it computes, to the bit, is
 * docs/SCE_SIM_HOST.md: the generator, the strategies, the order of draws, a
 * step of each actor, when a run ends and the text of the schedule. The
 * conformance kit (tests/forge/conformance/sim_host/kit.json) holds every lane's
 * host to it.
 *
 * It allocates nothing: the actors, a machine's posts the host tracks and what
 * one step tells are bounded by the macros below, which a deployment may raise.
 * It is no test framework (ADR 0178, D1): a caller gives it a deployment, a seed
 * or a script and the counts it waits for, and reads what the run did.
 *
 * A machine is added with the operations `sce/sim_machine.h` defines for its
 * generated type, which also defines the machine's inbox port: build every
 * machine of the host with `SCE_INBOX_PORT=1`. Start each machine that
 * schedules on `sce_clock_following(sce_sim_clock(&sim))`, so it reads the
 * host's clock, and link `sce_c_sim_wall_clock_trap` as the program's link-time
 * clock, so a machine that reads the wall clock ends the run (ADR 0178, D4).
 *
 * One run at a time in a process: the inbox port and the clock trap reach the
 * run that is going on, which is one. Consumable from C++.
 */
#ifndef SCE_SIM_H
#define SCE_SIM_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/clock.h"

#ifdef __cplusplus
extern "C" {
#endif

/* The stability status of the schedule's wire schema
 * (schemas/sce-sim-schedule.v1.schema.json, `x-sce-schema-status`;
 * SCE_WIRE_CONTRACTS.md). */
#define SCE_SIM_SCHEDULE_SCHEMA_STATUS "pre-release"

/* The version of the schedule format this host writes and reads. */
#define SCE_SIM_SCHEDULE_VERSION 1u

/* The actors one host runs: its machines and its posters. */
#ifndef SCE_SIM_MAX_ACTORS
#define SCE_SIM_MAX_ACTORS 16u
#endif

/* The posts one machine's inbox may hold that the host tracks, taken and not yet
 * entered; no fewer than the capacity of the inboxes the deployment declares. */
#ifndef SCE_SIM_MAX_HELD
#define SCE_SIM_MAX_HELD 64u
#endif

/* What one machine step may tell (docs/SCE_SIM_HOST.md section 2.1). A step that
 * tells more ends the run at the bound `told`. */
#ifndef SCE_SIM_MAX_TOLD
#define SCE_SIM_MAX_TOLD 64u
#endif

/* The most change points pct may draw: its depth less one. */
#ifndef SCE_SIM_MAX_PCT_CHANGE_POINTS
#define SCE_SIM_MAX_PCT_CHANGE_POINTS 8u
#endif

/* The room of one line of the schedule: an entry, the header's deployment and
 * strategy, or the end. */
#ifndef SCE_SIM_LINE_CAP
#define SCE_SIM_LINE_CAP (512u + 64u * SCE_SIM_MAX_TOLD)
#endif

/* The steps a machine may take on its own while it stays runnable before the run
 * ends as a loop, where a run names no bound of its own (the Rust world's
 * `PUMP_LIMIT`). */
#define SCE_SIM_DEFAULT_MACHINE_STEPS 10000u

/* ── The generator (docs/SCE_SIM_HOST.md section 1) ───────────────────────── */

/* SplitMix64: its state, and how many draws it gave. */
typedef struct sce_sim_rng_s {
    uint64_t state;
    uint64_t draws;
} sce_sim_rng_t;

/* The state is the seed. */
void sce_sim_rng_seed(sce_sim_rng_t *rng, uint64_t seed);

/* The next draw. */
uint64_t sce_sim_rng_next(sce_sim_rng_t *rng);

/* A number in `0..n-1`, each as likely as another; 0 for `n` of 0 or 1, and no
 * draw taken then (section 1.1). */
uint64_t sce_sim_rng_below(sce_sim_rng_t *rng, uint64_t n);

/* ── pct (docs/SCE_SIM_HOST.md section 4.2) ───────────────────────────────── */

typedef struct sce_sim_pct_s {
    uint32_t depth;
    /* By actor: `depth` to `depth + actors - 1`, each once, until a change point
     * lowers one to below `depth`. */
    uint64_t priority[SCE_SIM_MAX_ACTORS];
    /* `k_i` for `i` from 1 to `depth - 1`, at [i - 1]. */
    uint64_t change_point[SCE_SIM_MAX_PCT_CHANGE_POINTS];
    uint32_t change_points;
} sce_sim_pct_t;

/* Draw the priorities of `actors` actors and the change points of `pct(depth,
 * steps)` from `rng`, in that order. False, and nothing drawn, for no actor, more
 * than SCE_SIM_MAX_ACTORS, a depth of 0 or past SCE_SIM_MAX_PCT_CHANGE_POINTS + 1,
 * or no steps. */
bool sce_sim_pct_init(sce_sim_pct_t *pct, sce_sim_rng_t *rng, size_t actors, uint32_t depth, uint64_t steps);

/* ── A schedule's entries (docs/SCE_SIM_HOST.md sections 6 and 7) ──────────── */

/* The kinds of a step: ADR 0178 D2's rows. This host takes the first three; the
 * others are the rows whose hosts come in its later order steps, which a script
 * may name and is refused for. */
typedef enum sce_sim_kind_e {
    SCE_SIM_KIND_MACHINE = 0,
    SCE_SIM_KIND_DOOR,
    SCE_SIM_KIND_TIME,
    SCE_SIM_KIND_LINK,
    SCE_SIM_KIND_MESH,
    SCE_SIM_KIND_WORLD_CALL,
    SCE_SIM_KIND_UPCALL,
    SCE_SIM_KIND_HOST_INVOCATION
} sce_sim_kind_t;

/* A door step: `InboxService.tla`'s `Begin` or `Post`. */
typedef enum sce_sim_door_action_e { SCE_SIM_DOOR_BEGIN = 0, SCE_SIM_DOOR_POST } sce_sim_door_action_t;

/* What a `Post` decided. */
typedef enum sce_sim_outcome_e {
    SCE_SIM_TAKEN = 0,
    SCE_SIM_REFUSED_FULL,
    SCE_SIM_REFUSED_ENDED,
    SCE_SIM_REFUSED_UNKNOWN
} sce_sim_outcome_t;

/* The door a post goes through (docs/adr/0147, D1). */
typedef enum sce_sim_via_e { SCE_SIM_VIA_HANDLE = 0, SCE_SIM_VIA_ADDRESSED } sce_sim_via_t;

/* One entry of a script, as the host replays it: what a schedule's entry names
 * of its step, without what the host wrote beside it (`offered`, `told`). */
typedef struct sce_sim_entry_s {
    sce_sim_kind_t kind;
    /* Every kind but time. */
    size_t actor;
    /* A door step. */
    sce_sim_door_action_t action;
    size_t session;
    uint64_t input;
    sce_sim_via_t via;
    /* A `Post`. */
    sce_sim_outcome_t outcome;
    /* A time step. */
    uint64_t to_ms;
} sce_sim_entry_t;

/* Read the entries of the schedule `text` (`len` bytes) into `entries`, at most
 * `cap` of them, and their number into `*count`; its header but its format and
 * version, and its end, are not read (section 6). False when the text is not a
 * schedule of this version or holds more than `cap` entries, with why in `why`
 * (`why_cap` bytes, terminated) when it is not NULL. */
bool sce_sim_script_read(const char *text, size_t len, sce_sim_entry_t *entries, size_t cap, size_t *count, char *why,
                         size_t why_cap);

/* ── Machines and posters (docs/SCE_SIM_HOST.md section 2) ─────────────────── */

/* What the host does with a machine of a generated type. `sce/sim_machine.h`
 * defines one of these for a type, `<prefix>_sim_ops`. */
typedef struct sce_sim_machine_ops_s {
    /* Hold the machine to one external event per call (the external-event budget
     * one); false when the engine refuses it. Called once, when it is added. */
    bool (*hold_to_one_event)(void *machine);
    /* One drive of the engine: `tick` for a machine that schedules, `step` for
     * one that does not. */
    void (*drive)(void *machine);
    /* Whether its external or its internal queue holds an event. */
    bool (*queued)(const void *machine);
    /* How long until its next scheduled entry is due, in milliseconds: 0 when one
     * is due now, -1 when none is scheduled. NULL for a machine that schedules
     * nothing. */
    int64_t (*until_due_ms)(const void *machine);
    /* Post `input`, one of the machine's inbox inputs, through its handle;
     * whether the inbox took it. */
    bool (*post)(void *machine, const void *input);
    /* Count one refused post on the machine, as its door counts its own. */
    void (*count_refusal)(void *machine);
    /* Whether the machine's run has ended. */
    bool (*ended)(const void *machine);
} sce_sim_machine_ops_t;

/* One input a poster posts: the number the deployment gives it, the actor of the
 * machine it is posted to, and the machine's inbox input itself, which must
 * outlive the run. */
typedef struct sce_sim_input_s {
    uint64_t input;
    size_t session;
    const void *door_input;
} sce_sim_input_t;

/* An actor of the host; its members are the host's own. */
typedef struct sce_sim_actor_s {
    bool is_machine;
    /* A machine. */
    void *machine;
    const sce_sim_machine_ops_t *ops;
    uint32_t capacity;
    uint64_t held[SCE_SIM_MAX_HELD];
    size_t held_first;
    size_t held_count;
    uint64_t streak;
    bool ended;
    /* A poster. */
    const sce_sim_input_t *inputs;
    size_t input_count;
    size_t next;
    bool under_way;
} sce_sim_actor_t;

/* What one machine step told: an input entered, an event of its own entered, or
 * its run ended. */
typedef enum sce_sim_told_e { SCE_SIM_TOLD_ENTER = 0, SCE_SIM_TOLD_OWN, SCE_SIM_TOLD_END } sce_sim_told_t;

/* ── A run (docs/SCE_SIM_HOST.md sections 3 to 5) ──────────────────────────── */

typedef enum sce_sim_strategy_kind_e { SCE_SIM_UNIFORM = 0, SCE_SIM_PCT, SCE_SIM_SCRIPT } sce_sim_strategy_kind_t;

/* Where a run's choices come from: a seed under `uniform` or `pct(depth,
 * steps)`, or the run's script. */
typedef struct sce_sim_strategy_s {
    sce_sim_strategy_kind_t kind;
    uint64_t seed;
    uint32_t depth;
    uint64_t steps;
} sce_sim_strategy_t;

/* The bounds a run names (section 5); 0 is none, and `machine_steps` is then
 * SCE_SIM_DEFAULT_MACHINE_STEPS. */
typedef struct sce_sim_bounds_s {
    uint64_t steps;
    uint64_t entries;
    uint64_t time_ms;
    uint64_t machine_steps;
} sce_sim_bounds_t;

/* Where the schedule goes, a piece at a time, in order; false when it could not
 * take a piece, and the host then writes no more of the run. */
typedef bool (*sce_sim_write_fn)(void *context, const char *text, size_t len);

typedef struct sce_sim_run_s {
    /* The deployment's id, as the schedule names it. */
    const char *deployment;
    sce_sim_strategy_t strategy;
    /* The entries a run under `SCE_SIM_SCRIPT` replays. */
    const sce_sim_entry_t *script;
    size_t script_count;
    sce_sim_bounds_t bounds;
    /* NULL to write nothing. */
    sce_sim_write_fn write;
    void *write_context;
} sce_sim_run_t;

/* How a run ended (section 5). `SCE_SIM_END_NOT_RUN` is no end of a run: the run
 * was not started, and nothing was written. */
typedef enum sce_sim_end_e {
    SCE_SIM_END_QUIESCENT = 0,
    SCE_SIM_END_BOUND,
    SCE_SIM_END_LOOP,
    SCE_SIM_END_REFUSED,
    SCE_SIM_END_SCRIPT_END,
    SCE_SIM_END_WALL_CLOCK,
    SCE_SIM_END_NOT_RUN
} sce_sim_end_t;

/* The bound a run ended at: one a run names, or `told`, the host's room for what
 * one step tells (SCE_SIM_MAX_TOLD), whose step is not written. */
typedef enum sce_sim_bound_e {
    SCE_SIM_BOUND_STEPS = 0,
    SCE_SIM_BOUND_ENTRIES,
    SCE_SIM_BOUND_TIME_MS,
    SCE_SIM_BOUND_TOLD
} sce_sim_bound_t;

/* Why a script's entry was refused (section 6). */
typedef enum sce_sim_refusal_e {
    SCE_SIM_NO_SUCH_ACTOR = 0,
    SCE_SIM_ACTOR_NOT_RUNNABLE,
    SCE_SIM_ACTION_NOT_OFFERED,
    SCE_SIM_OUTCOME_NOT_OFFERED,
    SCE_SIM_TIME_NOT_OFFERED
} sce_sim_refusal_t;

typedef struct sce_sim_result_s {
    sce_sim_end_t end;
    /* `SCE_SIM_END_BOUND`: which bound, and its limit. */
    sce_sim_bound_t bound;
    uint64_t limit;
    /* `SCE_SIM_END_LOOP`: the machine, and the steps it took. */
    size_t actor;
    uint64_t loop_steps;
    /* `SCE_SIM_END_REFUSED`: the script's entry, by its index, and why. */
    size_t entry;
    sce_sim_refusal_t why;
    /* `SCE_SIM_END_NOT_RUN`: why the run was not started. */
    const char *not_run;
    /* The steps of actors taken, the entries written, and the clock at the end. */
    uint64_t steps;
    uint64_t entries;
    uint64_t now_ms;
    /* Whether the writer took the whole schedule. */
    bool written;
} sce_sim_result_t;

/* A host: its clock, its actors and the run going on. Its members are the host's
 * own. */
typedef struct sce_sim_s {
    sce_clock_t clock;
    sce_sim_actor_t actors[SCE_SIM_MAX_ACTORS];
    size_t actor_count;
    /* Why an actor was refused, or NULL: a host that refused one runs nothing. */
    const char *refused;
    bool ran;
    /* The run going on. */
    const sce_sim_run_t *run;
    sce_sim_rng_t rng;
    sce_sim_pct_t pct;
    uint64_t steps;
    uint64_t entries;
    size_t replayed;
    bool writing;
    bool ended;
    /* The machine step going on, and what it told. */
    bool stepping;
    size_t stepping_actor;
    sce_sim_told_t told[SCE_SIM_MAX_TOLD];
    uint64_t told_input[SCE_SIM_MAX_TOLD];
    size_t told_count;
    bool told_past_room;
    char line[SCE_SIM_LINE_CAP];
} sce_sim_t;

/* An empty host whose clock starts at `start_ms`. */
void sce_sim_init(sce_sim_t *sim, uint64_t start_ms);

/* The host's clock, for its machines to follow (`sce_clock_following`). */
const sce_clock_t *sce_sim_clock(const sce_sim_t *sim);

/* Add a machine, already started, whose inbox holds `capacity` inputs, as the
 * next actor; its number in `*actor` when that is not NULL. False, and the host
 * refuses to run, when the host has no room for another actor, when `capacity` is
 * 0 or past SCE_SIM_MAX_HELD, or when the engine refuses the budget of one
 * event. */
bool sce_sim_add_machine(sce_sim_t *sim, void *machine, const sce_sim_machine_ops_t *ops, uint32_t capacity,
                         size_t *actor);

/* Add a poster of `count` inputs, which must outlive the run, as the next actor;
 * its number in `*actor` when that is not NULL. False, and the host refuses to
 * run, when the host has no room for another actor or an input names a session
 * that is no machine added before it. */
bool sce_sim_add_poster(sce_sim_t *sim, const sce_sim_input_t *inputs, size_t count, size_t *actor);

/* Run the deployment once, as `run` says, writing its schedule as it goes. */
sce_sim_result_t sce_sim_run(sce_sim_t *sim, const sce_sim_run_t *run);

/* The machine `machine`'s inbox port (docs/adr/0147, D3), which
 * `sce/sim_machine.h` defines for each machine type to call: an event is
 * entering its external queue, from its inbox (`posted`) or its own, and
 * `entered` once it has. Heard only while the run steps that machine. */
void sce_sim_tell_enqueue(const void *machine, bool posted, bool entered);

/* A machine read the wall clock: write the end `wall_clock` of the run going on.
 * Whether a run was going on and its writer took the end. The trap
 * (`sce_c_sim_wall_clock_trap`) calls it, then stops the process. */
bool sce_sim_wall_clock_read(void);

/* The names a schedule writes. */
const char *sce_sim_end_name(sce_sim_end_t end);
const char *sce_sim_bound_name(sce_sim_bound_t bound);
const char *sce_sim_refusal_name(sce_sim_refusal_t why);

#ifdef __cplusplus
}
#endif

#endif /* SCE_SIM_H */

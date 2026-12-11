// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The main event loop of the one C11 engine (sce/engine/loop.h,
// docs/adr/0224) over a machine written by hand: its queues hold event
// numbers, its walk is a script of what each event selects, and each hook
// writes what it was asked into a log. Each case runs a door of the loop and
// holds the log to the order Appendix D's mainEventLoop gives those steps,
// and the numbers the loop keeps in the machine to what it must leave there.

#include <sce/engine/loop.h>

#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

static int failures = 0;

#define CHECK(condition, ...)                                                                                          \
    do {                                                                                                               \
        if (!(condition)) {                                                                                            \
            (void)fprintf(stderr, "FAIL %s:%d: ", __FILE__, __LINE__);                                                 \
            (void)fprintf(stderr, __VA_ARGS__);                                                                        \
            (void)fputc('\n', stderr);                                                                                 \
            ++failures;                                                                                                \
        }                                                                                                              \
    } while (0)

/* What a hook was asked, written in the log as the code plus the event; a
   taken event's code adds SELECTED when a microstep took it. */
enum {
    INTERNAL_REFUSED = 1,
    DRAINED = 2,
    COMPLETE = 3,
    BETWEEN = 4,
    CLOSE = 5,
    EXIT = 6,
    CHAIN_CUT = 7,
    RESUME = 8,
    ENTER = 9,
    BEGIN = 10,
    END = 11,
    STEP_REFUSED = 12,
    TICK_CUT = 13,
    RELEASE = 14,
    SELECTED = 50,
    STEP = 100,
    TAKE_INTERNAL = 200,
    INTERNAL_TAKEN = 300,
    TAKE_EXTERNAL = 400,
    EXTERNAL_TAKEN = 500,
    DELIVER = 600
};

/* The events of the machine. */
enum {
    GO = 1,      /* selects a transition */
    IGNORED = 2, /* selects nothing */
    AGAIN = 3,   /* selects a transition that raises AGAIN */
    FINISH = 4,  /* selects a transition into a top-level final */
    RESCUE = 5,  /* selects a transition out of the eventless chain */
    STALE = 6,   /* a late reply, dropped where it is taken */
    MOVE = 7     /* selects a transition that changes the configuration */
};

#define QUEUE 16u

typedef struct queue {
    uint32_t events[QUEUE];
    uint16_t head;
    uint16_t count;
} queue_t;

typedef struct entry {
    uint64_t fire_time;
    uint32_t event;
} entry_t;

/* The machine: the numbers the loop reads and writes, its queues, its script
   and its log. */
typedef struct machine {
    bool is_running;
    bool has_terminal_state;
    bool macrostep_truncated;
    uint32_t macrostep_microsteps_taken;
    queue_t internal_queue;
    queue_t external_queue;
    uint32_t max_external_events_per_call;
    sce_state_word_t active;
    sce_loop_completion_fn completion_callback;
    void *completion_callback_user_data;
    /* Eventless transitions still enabled; UINT32_MAX for a chain that never ends. */
    uint32_t eventless;
    unsigned completions;
    bool in_turn;
    /* The scheduler: entries in order of their fire time, and the reading. */
    entry_t entries[QUEUE];
    uint16_t entry_count;
    entry_t ready;
    uint64_t now;
    int log[128];
    unsigned count;
} machine_t;

static void note(machine_t *m, int entry) {
    if (m->count < sizeof(m->log) / sizeof(m->log[0])) {
        m->log[m->count] = entry;
    }
    ++m->count;
}

static void push(queue_t *q, uint32_t event) {
    if (q->count < QUEUE) {
        q->events[(q->head + q->count) % QUEUE] = event;
        q->count = (uint16_t)(q->count + 1u);
    }
}

static uint32_t pop(queue_t *q) {
    const uint32_t event = q->events[q->head];
    q->head = (uint16_t)((q->head + 1u) % QUEUE);
    q->count = (uint16_t)(q->count - 1u);
    return event;
}

static sce_loop_step_t step(void *machine, uint32_t event, bool may_take) {
    machine_t *const m = (machine_t *)machine;
    note(m, STEP + (int)event);
    const bool enabled = event == SCE_LOOP_NO_EVENT ? m->eventless != 0u : event != IGNORED;
    if (!enabled) {
        return SCE_LOOP_STEP_NONE;
    }
    if (!may_take) {
        note(m, STEP_REFUSED);
        m->macrostep_truncated = true;
        return SCE_LOOP_STEP_REFUSED;
    }
    if (event == SCE_LOOP_NO_EVENT) {
        if (m->eventless != UINT32_MAX) {
            --m->eventless;
        }
    } else if (event == AGAIN) {
        push(&m->internal_queue, AGAIN);
    } else if (event == FINISH) {
        m->has_terminal_state = true;
    } else if (event == RESCUE) {
        m->eventless = 0u;
    } else if (event == MOVE) {
        m->active ^= 2u;
    }
    return SCE_LOOP_STEP_TAKEN;
}

static sce_loop_take_t take_internal(void *machine, uint32_t *event) {
    machine_t *const m = (machine_t *)machine;
    if (m->internal_queue.count == 0u) {
        return SCE_LOOP_TAKE_EMPTY;
    }
    *event = pop(&m->internal_queue);
    note(m, TAKE_INTERNAL + (int)*event);
    return m->has_terminal_state ? SCE_LOOP_TAKE_ENDED : SCE_LOOP_TAKE_EVENT;
}

static void internal_taken(void *machine, uint32_t event, bool selected) {
    note((machine_t *)machine, INTERNAL_TAKEN + (int)event + (selected ? SELECTED : 0));
}

static void internal_refused(void *machine) {
    machine_t *const m = (machine_t *)machine;
    note(m, INTERNAL_REFUSED);
    m->macrostep_truncated = true;
}

static void internal_drained(void *machine) {
    note((machine_t *)machine, DRAINED);
}

static sce_loop_take_t take_external(void *machine, uint32_t *event) {
    machine_t *const m = (machine_t *)machine;
    if (m->external_queue.count == 0u) {
        return SCE_LOOP_TAKE_EMPTY;
    }
    *event = pop(&m->external_queue);
    note(m, TAKE_EXTERNAL + (int)*event);
    if (*event == STALE) {
        return SCE_LOOP_TAKE_DROPPED;
    }
    return m->has_terminal_state ? SCE_LOOP_TAKE_ENDED : SCE_LOOP_TAKE_EVENT;
}

static void external_taken(void *machine, uint32_t event, bool selected) {
    note((machine_t *)machine, EXTERNAL_TAKEN + (int)event + (selected ? SELECTED : 0));
}

static void macrostep_complete(void *machine) {
    note((machine_t *)machine, COMPLETE);
}

static void between_macrosteps(void *machine) {
    note((machine_t *)machine, BETWEEN);
}

static void close_run(void *machine) {
    note((machine_t *)machine, CLOSE);
}

static void exit_run(void *machine) {
    machine_t *const m = (machine_t *)machine;
    note(m, EXIT);
    m->active = 0u;
    m->is_running = false;
}

static void event_chain_cut(void *machine) {
    note((machine_t *)machine, CHAIN_CUT);
}

static void resume(void *machine) {
    note((machine_t *)machine, RESUME);
}

static void enter_initial(void *machine) {
    machine_t *const m = (machine_t *)machine;
    note(m, ENTER);
    m->active = 1u;
}

static bool begin_turn(void *machine) {
    machine_t *const m = (machine_t *)machine;
    note(m, BEGIN);
    if (m->in_turn) {
        return false;
    }
    m->in_turn = true;
    return true;
}

static void end_turn(void *machine, bool opened) {
    machine_t *const m = (machine_t *)machine;
    note(m, END);
    if (opened) {
        m->in_turn = false;
    }
}

static void completed(void *user_data) {
    ++((machine_t *)user_data)->completions;
}

static const sce_loop_layout_t LAYOUT = {
    .running = (uint32_t)offsetof(machine_t, is_running),
    .ended = (uint32_t)offsetof(machine_t, has_terminal_state),
    .macrostep_truncated = (uint32_t)offsetof(machine_t, macrostep_truncated),
    .microsteps_taken = (uint32_t)offsetof(machine_t, macrostep_microsteps_taken),
    .internal_pending = (uint32_t)offsetof(machine_t, internal_queue.count),
    .external_pending = (uint32_t)offsetof(machine_t, external_queue.count),
    .external_budget = (uint32_t)offsetof(machine_t, max_external_events_per_call),
    .configuration = (uint32_t)offsetof(machine_t, active),
    .completion = (uint32_t)offsetof(machine_t, completion_callback),
    .completion_context = (uint32_t)offsetof(machine_t, completion_callback_user_data),
    .microstep_budget = 3u,
    .default_external_budget = 4u,
};

/* Every hook, the ones that may be NULL included. */
static const sce_loop_ops_t OPS = {
    .step = step,
    .take_internal = take_internal,
    .internal_taken = internal_taken,
    .internal_refused = internal_refused,
    .internal_drained = internal_drained,
    .take_external = take_external,
    .external_taken = external_taken,
    .macrostep_complete = macrostep_complete,
    .between_macrosteps = between_macrosteps,
    .close_run = close_run,
    .exit_run = exit_run,
    .event_chain_cut = event_chain_cut,
    .resume = NULL,
    .enter_initial = enter_initial,
    .begin_turn = begin_turn,
    .end_turn = end_turn,
};

static const sce_loop_t LOOP = {&OPS, &LAYOUT};

/* The same machine with every hook that may be NULL left out but the turns,
   and a restored run's resume. */
static const sce_loop_ops_t RESUMING_OPS = {
    .step = step,
    .take_internal = take_internal,
    .internal_taken = NULL,
    .internal_refused = internal_refused,
    .internal_drained = NULL,
    .take_external = take_external,
    .external_taken = external_taken,
    .macrostep_complete = NULL,
    .between_macrosteps = between_macrosteps,
    .close_run = close_run,
    .exit_run = exit_run,
    .event_chain_cut = event_chain_cut,
    .resume = resume,
    .enter_initial = enter_initial,
    .begin_turn = NULL,
    .end_turn = NULL,
};

static const sce_loop_t RESUMING = {&RESUMING_OPS, &LAYOUT};

/* A running machine in its first state with nothing queued. */
static void start(machine_t *m) {
    memset(m, 0, sizeof(*m));
    m->is_running = true;
    m->active = 1u;
    m->completion_callback = completed;
    m->completion_callback_user_data = m;
}

static void expect_log(machine_t *m, const int *expected, unsigned count, const char *what) {
    CHECK(m->count == count, "%s: %u hook calls, %u expected", what, m->count, count);
    for (unsigned i = 0u; i < count && i < m->count; ++i) {
        CHECK(m->log[i] == expected[i], "%s: call %u is %d, %d expected", what, i, m->log[i], expected[i]);
    }
    m->count = 0u;
}

/* The macrostep is completed on eventless transitions and the internal queue
   before an external event is taken, eventless transitions are selected again
   after every event, and the external queue is taken one event a macrostep. */
static void the_loop_completes_the_macrostep_before_it_takes_an_external_event(void) {
    machine_t m;
    start(&m);
    m.eventless = 1u;
    push(&m.internal_queue, GO);
    push(&m.external_queue, GO);
    sce_engine_run_main_event_loop(&LOOP, &m);
    const int expected[] = {
        STEP,     STEP,    TAKE_INTERNAL + GO, STEP + GO, INTERNAL_TAKEN + GO + SELECTED, STEP, DRAINED, STEP,
        COMPLETE, BETWEEN, TAKE_EXTERNAL + GO, STEP + GO, EXTERNAL_TAKEN + GO + SELECTED, STEP, STEP,    COMPLETE,
        BETWEEN,
    };
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "one internal and one external event");
    CHECK(m.macrostep_microsteps_taken == 0u, "the external event began a macrostep, and %u microsteps were counted",
          (unsigned)m.macrostep_microsteps_taken);
}

/* An event no transition takes is processed, and told as not selected. */
static void an_event_that_selects_nothing_is_told_so(void) {
    machine_t m;
    start(&m);
    push(&m.internal_queue, IGNORED);
    push(&m.external_queue, IGNORED);
    sce_engine_run_main_event_loop(&LOOP, &m);
    const int expected[] = {
        STEP,    TAKE_INTERNAL + IGNORED, STEP + IGNORED, INTERNAL_TAKEN + IGNORED, STEP, DRAINED, STEP,     COMPLETE,
        BETWEEN, TAKE_EXTERNAL + IGNORED, STEP + IGNORED, EXTERNAL_TAKEN + IGNORED, STEP, STEP,    COMPLETE, BETWEEN,
    };
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "two events that select nothing");
    CHECK(m.macrostep_microsteps_taken == 0u, "a turn that took no microstep spent %u of the budget",
          (unsigned)m.macrostep_microsteps_taken);
}

/* An eventless chain that never ends is refused one microstep past the
   budget, the macrostep stays cut while it is drained again, and the external
   event that rescues the machine is still taken, with a budget of its own. */
static void an_eventless_chain_is_cut_and_the_external_event_still_reaches_it(void) {
    machine_t m;
    start(&m);
    m.eventless = UINT32_MAX;
    push(&m.external_queue, RESCUE);
    sce_engine_run_main_event_loop(&LOOP, &m);
    const int expected[] = {
        STEP,          STEP,
        STEP,          STEP,
        STEP_REFUSED,  COMPLETE,
        BETWEEN,       TAKE_EXTERNAL + RESCUE,
        STEP + RESCUE, EXTERNAL_TAKEN + RESCUE + SELECTED,
        STEP,          STEP,
        COMPLETE,      BETWEEN,
    };
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "an endless eventless chain");
    CHECK(!m.macrostep_truncated, "the macrostep the rescue began is still marked cut");
}

/* A chain of raised events is refused at the budget before the next event is
   taken off the internal queue, which keeps it. */
static void an_internal_chain_is_cut_at_the_budget(void) {
    machine_t m;
    start(&m);
    push(&m.internal_queue, AGAIN);
    sce_engine_run_main_event_loop(&LOOP, &m);
    const int expected[] = {
        STEP, TAKE_INTERNAL + AGAIN, STEP + AGAIN, INTERNAL_TAKEN + AGAIN + SELECTED,
        STEP, TAKE_INTERNAL + AGAIN, STEP + AGAIN, INTERNAL_TAKEN + AGAIN + SELECTED,
        STEP, TAKE_INTERNAL + AGAIN, STEP + AGAIN, INTERNAL_TAKEN + AGAIN + SELECTED,
        STEP, INTERNAL_REFUSED,      COMPLETE,     BETWEEN,
    };
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "an endless internal chain");
    CHECK(m.internal_queue.count == 1u, "the refused event was not kept: %u queued", (unsigned)m.internal_queue.count);
    CHECK(m.macrostep_truncated, "the cut macrostep is not marked cut");
}

/* A call takes at most its budget of external events: the host's choice, or
   the default while it has made none, and the rest stay queued. */
static void the_external_budget_cuts_a_call_and_leaves_the_queue(void) {
    machine_t m;
    start(&m);
    for (unsigned i = 0u; i < 6u; ++i) {
        push(&m.external_queue, IGNORED);
    }
    sce_engine_run_main_event_loop(&LOOP, &m);
    CHECK(m.external_queue.count == 2u, "the default budget of 4 left %u events", (unsigned)m.external_queue.count);
    CHECK(m.count > 0u && m.log[m.count - 1u] == CHAIN_CUT, "the cut was not recorded last");
    CHECK(sce_engine_external_budget(&LAYOUT, &m) == 4u, "the default budget reads %u",
          (unsigned)sce_engine_external_budget(&LAYOUT, &m));

    m.count = 0u;
    m.max_external_events_per_call = 1u;
    sce_engine_run_main_event_loop(&LOOP, &m);
    CHECK(m.external_queue.count == 1u, "the chosen budget of 1 left %u events", (unsigned)m.external_queue.count);
    CHECK(sce_engine_external_budget(&LAYOUT, &m) == 1u, "the chosen budget reads %u",
          (unsigned)sce_engine_external_budget(&LAYOUT, &m));
}

/* A run that ends is closed, then exited, once, and the host is told after the
   loop, inside the turn. */
static void a_run_that_ended_is_closed_then_exited_and_told(void) {
    machine_t m;
    start(&m);
    push(&m.external_queue, FINISH);
    push(&m.external_queue, GO);
    sce_engine_step(&LOOP, &m);
    const int expected[] = {
        BEGIN,    STEP,  COMPLETE, BETWEEN, TAKE_EXTERNAL + FINISH, STEP + FINISH, EXTERNAL_TAKEN + FINISH + SELECTED,
        COMPLETE, CLOSE, EXIT,     END,
    };
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "a run that ends");
    CHECK(m.completions == 1u, "the host was told %u times", m.completions);
    CHECK(!m.in_turn, "the turn the drive opened is still open");
    CHECK(m.external_queue.count == 1u, "the loop took an event after the run ended");
}

/* An event dropped before any macrostep began with it leaves the cut
   macrostep's budget as it was. */
static void a_dropped_event_begins_no_macrostep(void) {
    machine_t m;
    start(&m);
    m.macrostep_truncated = true;
    m.macrostep_microsteps_taken = 3u;
    push(&m.external_queue, STALE);
    sce_engine_run_main_event_loop(&LOOP, &m);
    const int expected[] = {COMPLETE, BETWEEN, TAKE_EXTERNAL + STALE, COMPLETE, BETWEEN};
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "a dropped event");
    CHECK(m.macrostep_truncated && m.macrostep_microsteps_taken == 3u, "a dropped event reset the budget");
}

/* A start enters the initial configuration and completes its macrostep in
   one turn; a restored run resumes before its first macrostep, and a machine
   without the hooks that may be NULL runs without them. */
static void a_start_enters_then_completes_the_macrostep(void) {
    machine_t m;
    start(&m);
    m.active = 0u;
    sce_engine_start(&LOOP, &m);
    const int started[] = {BEGIN, ENTER, STEP, COMPLETE, BETWEEN, END};
    expect_log(&m, started, (unsigned)(sizeof(started) / sizeof(started[0])), "a start");
    CHECK(m.completions == 0u, "a start told the host of a completion");

    start(&m);
    push(&m.internal_queue, GO);
    sce_engine_start(&RESUMING, &m);
    const int resumed[] = {ENTER, RESUME, STEP, TAKE_INTERNAL + GO, STEP + GO, STEP, STEP, BETWEEN};
    expect_log(&m, resumed, (unsigned)(sizeof(resumed) / sizeof(resumed[0])), "a start of a restored run");
}

/* A stop exits a running run once, and a run that ended or was stopped is not
   exited again. */
static void a_stop_exits_a_running_run_once(void) {
    machine_t m;
    start(&m);
    sce_engine_stop(&LOOP, &m);
    const int stopped[] = {EXIT};
    expect_log(&m, stopped, 1u, "a stop");
    CHECK(!m.is_running, "a stopped run still runs");
    sce_engine_stop(&LOOP, &m);
    expect_log(&m, NULL, 0u, "a second stop");
}

/* A run is driven until a drive changes nothing and leaves both queues empty. */
static void a_run_drives_until_nothing_changes(void) {
    machine_t m;
    start(&m);
    push(&m.external_queue, MOVE);
    sce_engine_run(&LOOP, &m);
    unsigned drives = 0u;
    for (unsigned i = 0u; i < m.count; ++i) {
        drives += m.log[i] == BEGIN ? 1u : 0u;
    }
    CHECK(drives == 2u, "the run was driven %u times, not twice", drives);
    CHECK(m.active == 3u, "the configuration is %u", (unsigned)m.active);
}

/* The scheduler of the machine, over its entries. */

static uint64_t tick_now(void *machine) {
    return ((machine_t *)machine)->now;
}

static bool tick_due_at(void *machine, uint64_t now) {
    const machine_t *const m = (const machine_t *)machine;
    return m->entry_count != 0u && m->entries[0].fire_time == now;
}

static void tick_cut(void *machine) {
    note((machine_t *)machine, TICK_CUT);
}

static bool tick_pop(void *machine, uint64_t now) {
    machine_t *const m = (machine_t *)machine;
    if (m->entry_count == 0u || m->entries[0].fire_time > now) {
        return false;
    }
    m->ready = m->entries[0];
    memmove(&m->entries[0], &m->entries[1], (size_t)(m->entry_count - 1u) * sizeof(m->entries[0]));
    m->entry_count = (uint16_t)(m->entry_count - 1u);
    return true;
}

static bool tick_deliver(void *machine) {
    machine_t *const m = (machine_t *)machine;
    note(m, DELIVER + (int)m->ready.event);
    if (m->ready.event == IGNORED) {
        /* Delivered elsewhere: no macrostep of this machine runs on it. */
        return false;
    }
    push(&m->external_queue, m->ready.event);
    return true;
}

static void tick_release(void *machine) {
    note((machine_t *)machine, RELEASE);
}

static const sce_tick_ops_t TICK = {tick_now, tick_due_at, tick_cut, tick_pop, tick_deliver, tick_release};

/* A tick delivers each entry due by its reading a macrostep apart, holds the
   entries due at the reading itself to the call's budget, and drives the
   machine once more inside the same turn. */
static void a_tick_delivers_its_entries_a_macrostep_apart(void) {
    machine_t m;
    start(&m);
    m.max_external_events_per_call = 1u;
    m.now = 10u;
    m.entries[0] = (entry_t){5u, GO};
    m.entries[1] = (entry_t){7u, IGNORED};
    m.entries[2] = (entry_t){10u, GO};
    m.entries[3] = (entry_t){10u, GO};
    m.entry_count = 4u;
    sce_engine_tick(&LOOP, &TICK, &m);
    const int expected[] = {
        BEGIN,
        DELIVER + GO,
        STEP,
        COMPLETE,
        BETWEEN,
        TAKE_EXTERNAL + GO,
        STEP + GO,
        EXTERNAL_TAKEN + GO + SELECTED,
        STEP,
        STEP,
        COMPLETE,
        BETWEEN,
        DELIVER + IGNORED,
        DELIVER + GO,
        STEP,
        COMPLETE,
        BETWEEN,
        TAKE_EXTERNAL + GO,
        STEP + GO,
        EXTERNAL_TAKEN + GO + SELECTED,
        STEP,
        STEP,
        COMPLETE,
        BETWEEN,
        TICK_CUT,
        RELEASE,
        BEGIN,
        STEP,
        COMPLETE,
        BETWEEN,
        END,
        END,
    };
    expect_log(&m, expected, (unsigned)(sizeof(expected) / sizeof(expected[0])), "a tick");
    CHECK(m.entry_count == 1u, "the entry past the budget was not kept: %u wait", (unsigned)m.entry_count);
    CHECK(!m.in_turn, "the turn the tick opened is still open");

    /* A tick of a run that ended tells the host and delivers nothing. */
    m.has_terminal_state = true;
    sce_engine_tick(&LOOP, &TICK, &m);
    expect_log(&m, NULL, 0u, "a tick of a run that ended");
    CHECK(m.completions == 1u, "the host was told %u times", m.completions);
}

/* The warning a machine gives a host that moves a clock it does not own is
   the polling unit's, written once, and names the two ways the host may take. */
static void the_unowned_clock_warning_names_both_ways_to_drive_time(void) {
    CHECK(strncmp(sce_engine_unowned_clock_warning, "this machine's clock is not sce_clock_manual", 44u) == 0,
          "the warning reads %s", sce_engine_unowned_clock_warning);
    CHECK(strstr(sce_engine_unowned_clock_warning, "_init_with_clock(sm, sce_clock_manual(0))") != NULL,
          "the warning names no manual clock: %s", sce_engine_unowned_clock_warning);
    CHECK(strstr(sce_engine_unowned_clock_warning, "_tick and _time_until_next_scheduled_ms") != NULL,
          "the warning names no polling: %s", sce_engine_unowned_clock_warning);
}

int main(void) {
    the_loop_completes_the_macrostep_before_it_takes_an_external_event();
    an_event_that_selects_nothing_is_told_so();
    an_eventless_chain_is_cut_and_the_external_event_still_reaches_it();
    an_internal_chain_is_cut_at_the_budget();
    the_external_budget_cuts_a_call_and_leaves_the_queue();
    a_run_that_ended_is_closed_then_exited_and_told();
    a_dropped_event_begins_no_macrostep();
    a_start_enters_then_completes_the_macrostep();
    a_stop_exits_a_running_run_once();
    a_run_drives_until_nothing_changes();
    a_tick_delivers_its_entries_a_macrostep_apart();
    the_unowned_clock_warning_names_both_ways_to_drive_time();
    if (failures != 0) {
        (void)fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    (void)printf("engine loop: all cases pass\n");
    return 0;
}

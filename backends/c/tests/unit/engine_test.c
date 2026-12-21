// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The one C11 engine (sce/engine/engine.h, docs/adr/0224) over tables written
// by hand, as the generator writes them for two documents: one the general
// walk serves, with a <parallel>, a shallow <history>, <final> regions and
// selection rows, and one the row walk serves, with entry rows and candidate
// rows. Each case runs the engine's procedures and holds the hooks they
// called, in the order they called them, to what Appendix D does there.
//
// Nothing here allocates; the workspace is a local of each call, as a
// generated machine declares it.

/* Compiled as C, the cases run the library's procedures; compiled as C++, the
   same cases run the C++ reading of the same body (docs/adr/0242, the
   amendment of 2026-12-21), which a C++ unit reads in `SCE::Engine`. */
#ifdef __cplusplus
#include <sce/engine/procedures.h>
using namespace SCE::Engine;
#else
#include <sce/engine/engine.h>
#endif
#include <sce/engine/texts.h>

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

/* What a hook was called for, written in the log as the code plus the id. Each
   an int, not an enumerator, so the sum is the same arithmetic in C and C++,
   where the ids are enumerators of another enumeration. */
static const int ENTER = 100;
static const int ENTER_BY_DEFAULT = 200;
static const int EXIT = 300;
static const int CONTENT = 400;
static const int HISTORY_DEFAULT = 500;
static const int GUARD = 600;
static const int TAKE = 700;

/* A machine of the tests: its run store and the log of its hooks. */
typedef struct recorder {
    sce_state_word_t configuration[1];
    sce_state_word_t records[1];
    bool recorded[1];
    int log[64];
    unsigned count;
    /* A transition whose guard does not hold; SCE_ENGINE_ABSENT for none. */
    sce_transition_id_t refused;
} recorder_t;

static void note(recorder_t *recorder, int entry) {
    if (recorder->count < sizeof(recorder->log) / sizeof(recorder->log[0])) {
        recorder->log[recorder->count] = entry;
    }
    ++recorder->count;
}

static bool guard_holds(void *machine, sce_transition_id_t transition) {
    recorder_t *const recorder = (recorder_t *)machine;
    note(recorder, GUARD + (int)transition);
    return transition != recorder->refused;
}

static void exit_state(void *machine, sce_state_id_t state) {
    note((recorder_t *)machine, EXIT + (int)state);
}

static void execute_transition_content(void *machine, sce_transition_id_t transition) {
    note((recorder_t *)machine, CONTENT + (int)transition);
}

static void enter_state(void *machine, sce_state_id_t state, bool is_default_entry) {
    note((recorder_t *)machine, (is_default_entry ? ENTER_BY_DEFAULT : ENTER) + (int)state);
}

static void execute_history_default_content(void *machine, sce_history_id_t history) {
    note((recorder_t *)machine, HISTORY_DEFAULT + (int)history);
}

static void take_transition(void *machine, sce_transition_id_t transition) {
    note((recorder_t *)machine, TAKE + (int)transition);
}

static const sce_behaviour_ops_t OPS = {
    NULL, guard_holds, NULL, exit_state, execute_transition_content, enter_state, execute_history_default_content};

/* The hooks of a test component, which takes a branch before its exits. */
static const sce_behaviour_ops_t TAKING_OPS = {NULL,
                                               guard_holds,
                                               take_transition,
                                               exit_state,
                                               execute_transition_content,
                                               enter_state,
                                               execute_history_default_content};

static sce_behaviour_t behaviour_of(recorder_t *recorder) {
    memset(recorder, 0, sizeof(*recorder));
    recorder->refused = SCE_ENGINE_ABSENT;
    sce_behaviour_t behaviour;
    behaviour.ops = &OPS;
    behaviour.machine = recorder;
    behaviour.store.configuration = recorder->configuration;
    behaviour.store.records = recorder->records;
    behaviour.store.recorded = recorder->recorded;
    behaviour.store.words = 1u;
    return behaviour;
}

static void expect_log(recorder_t *recorder, const int *expected, unsigned count, const char *what) {
    CHECK(recorder->count == count, "%s: %u hooks were called, not %u", what, recorder->count, count);
    for (unsigned i = 0u; i < count && i < recorder->count; ++i) {
        CHECK(recorder->log[i] == expected[i], "%s: hook %u was %d, not %d", what, i, recorder->log[i], expected[i]);
    }
    recorder->count = 0u;
}

/* The workspace one call works in, as a generated machine declares it. */
#define WORKSPACE(name)                                                                                                \
    sce_state_word_t name##_sets[SCE_ENGINE_STATE_SETS];                                                               \
    sce_walk_step_t name##_walk[32];                                                                                   \
    sce_history_default_t name##_defaults[4];                                                                          \
    const sce_workspace_t name = {name##_sets, name##_walk, name##_defaults, 32u, 4u}

static sce_entered_t step(const sce_document_tables_t *tables, sce_behaviour_t *behaviour, sce_event_id_t event,
                          sce_transition_id_t *selected, uint16_t *count) {
    WORKSPACE(workspace);
    sce_transition_list_t enabled = {selected, 0u, 4u};
    sce_engine_select_transitions(tables, behaviour, event, &enabled, &workspace);
    *count = enabled.count;
    return sce_engine_microstep(tables, behaviour, selected, enabled.count, &workspace);
}

/* ── The general walk's document ──────────────────────────────────────
 *
 *   <scxml initial="p">
 *     <parallel id="p">                                         0
 *       <state id="r1" initial="a">                             1
 *         <transition event="f" target="x"/>                    t0
 *         <state id="a">                                        2
 *           <transition event="e" target="b"><log/></transition> t1
 *         </state>
 *         <final id="b"/>                                       3
 *       </state>
 *       <state id="r2" initial="c">                             4
 *         <history id="h" type="shallow">                       history 0
 *           <transition target="c"><log/></transition>          t8
 *         </history>
 *         <transition event="f" target="c"/>                    t2
 *         <state id="c">                                        5
 *           <transition event="e" target="d"/>                  t3
 *         </state>
 *         <final id="d"/>                                       6
 *       </state>
 *     </parallel>
 *     <state id="x">                                            7
 *       <transition event="g" target="h"/>                      t4
 *       <transition event="e" target="end"/>                    t5
 *     </state>
 *     <final id="end"/>                                         8
 *   </scxml>
 *
 * Initial transitions: r1's t6, r2's t7; the document's t9. Events: the null
 * event 0, e 1, f 2, g 3.
 */
enum { P, R1, A, B, R2, C, D, X, END };

enum { NULL_EVENT, EVENT_E, EVENT_F, EVENT_G };

static const sce_state_row_t GENERAL_STATES[] = {
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_PARALLEL, 6, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(P, SCE_STATE_KIND_COMPOUND, 3, 6),
    SCE_STATE_ROW(R1, SCE_STATE_KIND_ATOMIC, 2, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(R1, SCE_STATE_KIND_FINAL, 3, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(P, SCE_STATE_KIND_COMPOUND, 6, 7),
    SCE_STATE_ROW(R2, SCE_STATE_KIND_ATOMIC, 5, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(R2, SCE_STATE_KIND_FINAL, 6, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, 7, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_FINAL, 8, SCE_ENGINE_ABSENT),
};

static const sce_history_row_t GENERAL_HISTORIES[] = {
    SCE_HISTORY_ROW(R2, 8, 0),
};

static const sce_transition_row_t GENERAL_TRANSITIONS[] = {
    SCE_TRANSITION_ROW(R1, SCE_TARGET_STATE(X), 0, 0),
    SCE_TRANSITION_ROW(A, SCE_TARGET_STATE(B), 0, 1),
    SCE_TRANSITION_ROW(R2, SCE_TARGET_STATE(C), 0, 0),
    SCE_TRANSITION_ROW(C, SCE_TARGET_STATE(D), 0, 0),
    SCE_TRANSITION_ROW(X, SCE_TARGET_HISTORY(0), 0, 0),
    SCE_TRANSITION_ROW(X, SCE_TARGET_STATE(END), 0, 0),
    SCE_TRANSITION_ROW(R1, SCE_TARGET_STATE(A), 0, 0),
    SCE_TRANSITION_ROW(R2, SCE_TARGET_STATE(C), 0, 0),
    SCE_TRANSITION_ROW(R2, SCE_TARGET_STATE(C), 0, 1),
    SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, SCE_TARGET_STATE(P), 0, 0),
};

static const uint16_t GENERAL_FIRST_WRITTEN[] = {0, 0, 1, 2, 2, 3, 4, 4, 6, 6};
static const uint16_t GENERAL_TRIGGERS[] = {
    2, 0, 2, 0, 4, 0, SCE_ENGINE_ABSENT, SCE_ENGINE_ABSENT, SCE_ENGINE_ABSENT, SCE_ENGINE_ABSENT,
};
static const uint16_t GENERAL_TRIGGER_EVENTS[] = {1, EVENT_E, 1, EVENT_F, 1, EVENT_G};
static const sce_selection_rows_t GENERAL_SELECTION = {GENERAL_FIRST_WRITTEN, GENERAL_TRIGGERS, GENERAL_TRIGGER_EVENTS};

static const sce_document_tables_t GENERAL = {
    .states = GENERAL_STATES,
    .histories = GENERAL_HISTORIES,
    .transitions = GENERAL_TRANSITIONS,
    .targets = NULL,
    .state_count = 9u,
    .history_count = 1u,
    .transition_count = 10u,
    .initial = 9u,
    .null_event = NULL_EVENT,
    .walk = &sce_engine_general_walk,
    .entry_rows = NULL,
    .entry_paths = NULL,
    .history = &sce_engine_history,
    .parallel = &sce_engine_parallel,
    .selection = &GENERAL_SELECTION,
    .candidates = NULL,
};

static sce_state_word_t bits(unsigned count, const int *states) {
    sce_state_word_t word = 0u;
    for (unsigned i = 0u; i < count; ++i) {
        word |= (sce_state_word_t)1u << (unsigned)states[i];
    }
    return word;
}

/* The initial configuration is the document's initial transition's entry
   set, in document order: each region by default, each history-less
   initial state. */
static void general_walk_enters_the_initial_configuration_in_document_order(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    WORKSPACE(workspace);
    const sce_entered_t entered = sce_engine_enter_initial_configuration(&GENERAL, &behaviour, &workspace);
    const int log[] = {ENTER + P, ENTER_BY_DEFAULT + R1, ENTER + A, ENTER_BY_DEFAULT + R2, ENTER + C};
    expect_log(&recorder, log, 5u, "the initial entry");
    const int configuration[] = {P, R1, A, R2, C};
    CHECK(recorder.configuration[0] == bits(5u, configuration), "the configuration is 0x%x",
          (unsigned)recorder.configuration[0]);
    CHECK(entered.states == 5u, "%u states were entered", (unsigned)entered.states);
    CHECK(entered.current == A, "the current state is %u, not a", (unsigned)entered.current);
    CHECK(entered.ended_in == SCE_ENGINE_ABSENT, "the run ended in %u", (unsigned)entered.ended_in);
    CHECK(!sce_engine_is_in_final_state(&GENERAL, P, recorder.configuration), "p is in a final state");
}

/* Each region's atomic state takes its own transition in one microstep:
   the guards asked only of the transitions the event enables, in selection
   order; both exits, last first; the content; both entries. */
static void general_walk_takes_a_transition_in_each_region(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    const int configuration[] = {P, R1, A, R2, C};
    recorder.configuration[0] = bits(5u, configuration);
    sce_transition_id_t selected[4];
    uint16_t count;
    const sce_entered_t entered = step(&GENERAL, &behaviour, EVENT_E, selected, &count);
    CHECK(count == 2u && selected[0] == 1u && selected[1] == 3u, "the selection is %u transitions", (unsigned)count);
    const int log[] = {GUARD + 1, GUARD + 3, EXIT + C, EXIT + A, CONTENT + 1, ENTER + B, ENTER + D};
    expect_log(&recorder, log, 7u, "the microstep on e");
    CHECK(entered.current == D, "the current state is %u, not d", (unsigned)entered.current);
    CHECK(sce_engine_is_in_final_state(&GENERAL, R1, recorder.configuration), "r1 is not in a final state");
    CHECK(sce_engine_is_in_final_state(&GENERAL, P, recorder.configuration), "p is not in a final state");
}

/* A test component's take (docs/SCE_TEST_PROFILE.md, section 4.4) runs for
   every selected transition, in selection order, before the first exit; the
   exits, the content and the entries follow as for a statechart. */
static void a_microstep_takes_every_transition_before_its_first_exit(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    behaviour.ops = &TAKING_OPS;
    const int configuration[] = {P, R1, A, R2, C};
    recorder.configuration[0] = bits(5u, configuration);
    sce_transition_id_t selected[4];
    uint16_t count;
    (void)step(&GENERAL, &behaviour, EVENT_E, selected, &count);
    CHECK(count == 2u, "the selection is %u transitions", (unsigned)count);
    const int log[] = {GUARD + 1, GUARD + 3, TAKE + 1, TAKE + 3, EXIT + C, EXIT + A, CONTENT + 1, ENTER + B, ENTER + D};
    expect_log(&recorder, log, 9u, "the microstep of a test component on e");
}

/* Two transitions whose exit sets meet: the later one, whose source does not
   lie below the kept one's, is preempted (§scxml-D-removeConflictingTransitions).
   The transition that exits every state records the shallow history of r2
   before the first exit. */
static void general_walk_preempts_the_later_conflicting_transition(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    const int configuration[] = {P, R1, B, R2, D};
    recorder.configuration[0] = bits(5u, configuration);
    sce_transition_id_t selected[4];
    uint16_t count;
    const sce_entered_t entered = step(&GENERAL, &behaviour, EVENT_F, selected, &count);
    CHECK(count == 1u && selected[0] == 0u, "the selection is %u transitions, the first %u", (unsigned)count,
          (unsigned)selected[0]);
    const int log[] = {GUARD + 0, GUARD + 2, EXIT + D, EXIT + R2, EXIT + B, EXIT + R1, EXIT + P, ENTER + X};
    expect_log(&recorder, log, 8u, "the microstep on f");
    CHECK(recorder.recorded[0], "the history did not record");
    CHECK(recorder.records[0] == ((sce_state_word_t)1u << D), "the history recorded 0x%x",
          (unsigned)recorder.records[0]);
    CHECK(entered.current == X, "the current state is %u, not x", (unsigned)entered.current);
}

/* A history that recorded enters what it recorded, the ancestors up to the
   <scxml> element and the default of every other region; no default content
   runs. */
static void general_walk_restores_what_a_history_recorded(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    recorder.configuration[0] = (sce_state_word_t)1u << X;
    recorder.recorded[0] = true;
    recorder.records[0] = (sce_state_word_t)1u << D;
    sce_transition_id_t selected[4];
    uint16_t count;
    const sce_entered_t entered = step(&GENERAL, &behaviour, EVENT_G, selected, &count);
    CHECK(count == 1u && selected[0] == 4u, "the selection is %u transitions", (unsigned)count);
    const int log[] = {GUARD + 4, EXIT + X, ENTER + P, ENTER_BY_DEFAULT + R1, ENTER + A, ENTER + R2, ENTER + D};
    expect_log(&recorder, log, 7u, "the restore");
    CHECK(entered.current == D, "the current state is %u, not d", (unsigned)entered.current);
    CHECK(entered.states == 5u, "%u states were entered", (unsigned)entered.states);
}

/* A history that never recorded enters its default and owes its default
   content to its parent, run right after the parent's entry. */
static void general_walk_runs_a_history_default_after_its_parent(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    recorder.configuration[0] = (sce_state_word_t)1u << X;
    sce_transition_id_t selected[4];
    uint16_t count;
    const sce_entered_t entered = step(&GENERAL, &behaviour, EVENT_G, selected, &count);
    const int log[] = {GUARD + 4, EXIT + X,   ENTER + P,           ENTER_BY_DEFAULT + R1,
                       ENTER + A, ENTER + R2, HISTORY_DEFAULT + 0, ENTER + C};
    expect_log(&recorder, log, 8u, "the history's default");
    CHECK(entered.current == C, "the current state is %u, not c", (unsigned)entered.current);
}

/* A guard that does not hold leaves its transition out, and the selection
   goes on to the next state's. */
static void general_walk_leaves_out_a_transition_whose_guard_fails(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    recorder.refused = 1u;
    const int configuration[] = {P, R1, A, R2, C};
    recorder.configuration[0] = bits(5u, configuration);
    sce_transition_id_t selected[4];
    uint16_t count;
    (void)step(&GENERAL, &behaviour, EVENT_E, selected, &count);
    CHECK(count == 1u && selected[0] == 3u, "the selection is %u transitions", (unsigned)count);
    const int log[] = {GUARD + 1, GUARD + 3, EXIT + C, ENTER + D};
    expect_log(&recorder, log, 4u, "the microstep without t1");
}

/* Entering a <final> child of the <scxml> element ends the run, which the
   tables say; exitInterpreter then exits every state left, last first. */
static void general_walk_ends_in_a_top_level_final(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    recorder.configuration[0] = (sce_state_word_t)1u << X;
    sce_transition_id_t selected[4];
    uint16_t count;
    const sce_entered_t entered = step(&GENERAL, &behaviour, EVENT_E, selected, &count);
    CHECK(entered.ended_in == END, "the run ended in %u, not end", (unsigned)entered.ended_in);
    const int log[] = {GUARD + 5, EXIT + X, ENTER + END};
    expect_log(&recorder, log, 3u, "the step into end");
    sce_engine_exit_interpreter(&behaviour);
    const int stop[] = {EXIT + END};
    expect_log(&recorder, stop, 1u, "exitInterpreter");
    CHECK(recorder.configuration[0] == 0u, "exitInterpreter left 0x%x", (unsigned)recorder.configuration[0]);
}

/* ── The row walk's document ──────────────────────────────────────────
 *
 *   <scxml initial="s">
 *     <state id="s" initial="s1">                                 0
 *       <state id="s1">                                           1
 *         <transition event="e" target="s2"><log/></transition>   t0
 *         <transition event="f" target="done"/>                   t1
 *       </state>
 *       <state id="s2">                                           2
 *         <transition event="e" cond="..." target="s1"/>          t2
 *         <transition event="e" target="done"/>                   t3
 *       </state>
 *     </state>
 *     <final id="done"/>                                          3
 *   </scxml>
 *
 * s's initial transition t4, the document's t5.
 */
enum { S, S1, S2, DONE };

static const sce_state_row_t ROW_STATES[] = {
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_COMPOUND, 2, 4),
    SCE_STATE_ROW(S, SCE_STATE_KIND_ATOMIC, 1, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(S, SCE_STATE_KIND_ATOMIC, 2, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_FINAL, 3, SCE_ENGINE_ABSENT),
};

static const sce_transition_row_t ROW_TRANSITIONS[] = {
    SCE_TRANSITION_ROW(S1, SCE_TARGET_STATE(S2), 0, 1),
    SCE_TRANSITION_ROW(S1, SCE_TARGET_STATE(DONE), 0, 0),
    SCE_TRANSITION_ROW(S2, SCE_TARGET_STATE(S1), 0, 0),
    SCE_TRANSITION_ROW(S2, SCE_TARGET_STATE(DONE), 0, 0),
    SCE_TRANSITION_ROW(S, SCE_TARGET_STATE(S1), 0, 0),
    SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, SCE_TARGET_STATE(S), 0, 0),
};

static const uint16_t ROW_ENTRY_ROWS[] = {0, 2, 4, 2, 4, 6};
static const uint16_t ROW_ENTRY_PATHS[] = {
    1,
    SCE_ENTRY_STEP(S2, 0),
    1,
    SCE_ENTRY_STEP(DONE, 0),
    1,
    SCE_ENTRY_STEP(S1, 0),
    2,
    SCE_ENTRY_STEP(S, 1),
    SCE_ENTRY_STEP(S1, 0),
};

static const uint16_t ROW_FIRST_CELL[] = {0, 0, 2, 3, 3};
static const sce_candidate_cell_t ROW_CELLS[] = {{EVENT_E, 0}, {EVENT_F, 2}, {EVENT_E, 4}};
static const uint16_t ROW_CANDIDATES[] = {1, 0, 1, 1, 2, 2, 3};
static const sce_candidate_rows_t ROW_CANDIDATE_ROWS = {ROW_FIRST_CELL, ROW_CELLS, ROW_CANDIDATES};

static const sce_document_tables_t ROW = {
    .states = ROW_STATES,
    .histories = NULL,
    .transitions = ROW_TRANSITIONS,
    .targets = NULL,
    .state_count = 4u,
    .history_count = 0u,
    .transition_count = 6u,
    .initial = 5u,
    .null_event = NULL_EVENT,
    .walk = &sce_engine_row_walk,
    .entry_rows = ROW_ENTRY_ROWS,
    .entry_paths = ROW_ENTRY_PATHS,
    .history = NULL,
    .parallel = NULL,
    .selection = NULL,
    .candidates = &ROW_CANDIDATE_ROWS,
};

/* The row walk enters what the entry rows name, exits every active state
   below the domain, and selects from the candidate rows, asking the guards
   in their order until one holds. */
static void row_walk_reads_its_sets_and_its_selection_from_the_rows(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    WORKSPACE(workspace);
    sce_entered_t entered = sce_engine_enter_initial_configuration(&ROW, &behaviour, &workspace);
    const int start[] = {ENTER_BY_DEFAULT + S, ENTER + S1};
    expect_log(&recorder, start, 2u, "the row walk's initial entry");
    CHECK(entered.current == S1, "the current state is %u, not s1", (unsigned)entered.current);

    sce_transition_id_t selected[4];
    uint16_t count;
    entered = step(&ROW, &behaviour, EVENT_E, selected, &count);
    const int first[] = {GUARD + 0, EXIT + S1, CONTENT + 0, ENTER + S2};
    expect_log(&recorder, first, 4u, "the row walk on e from s1");
    CHECK(entered.current == S2, "the current state is %u, not s2", (unsigned)entered.current);

    (void)step(&ROW, &behaviour, EVENT_F, selected, &count);
    CHECK(count == 0u, "f selected %u transitions from s2", (unsigned)count);
    expect_log(&recorder, NULL, 0u, "the row walk on f from s2");

    recorder.refused = 2u;
    entered = step(&ROW, &behaviour, EVENT_E, selected, &count);
    CHECK(count == 1u && selected[0] == 3u, "the selection is %u transitions", (unsigned)count);
    const int second[] = {GUARD + 2, GUARD + 3, EXIT + S2, EXIT + S, ENTER + DONE};
    expect_log(&recorder, second, 5u, "the row walk on e from s2");
    CHECK(entered.ended_in == DONE, "the run ended in %u, not done", (unsigned)entered.ended_in);
}

/* The empty configuration, before a run and after it, selects nothing. */
static void row_walk_selects_nothing_from_no_configuration(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    sce_transition_id_t selected[4];
    uint16_t count;
    (void)step(&ROW, &behaviour, EVENT_E, selected, &count);
    CHECK(count == 0u, "the empty configuration selected %u transitions", (unsigned)count);
    expect_log(&recorder, NULL, 0u, "the empty configuration");
}

/* A machine's cold texts are read at their number out of one packed array, and
   a name is found back by the same walk; a number past the last reads empty. */
static void a_cold_text_is_read_at_its_number(void) {
    static const char names[] = "idle\0"
                                "busy\0"
                                "done";
    CHECK(strcmp(sce_engine_text_at(names, 3u, 0u), "idle") == 0, "the first name is %s",
          sce_engine_text_at(names, 3u, 0u));
    CHECK(strcmp(sce_engine_text_at(names, 3u, 2u), "done") == 0, "the last name is %s",
          sce_engine_text_at(names, 3u, 2u));
    CHECK(strcmp(sce_engine_text_at(names, 3u, 3u), "") == 0, "a number past the last reads %s",
          sce_engine_text_at(names, 3u, 3u));
    uint32_t index = 7u;
    CHECK(sce_engine_text_index(names, 3u, "busy", &index) && index == 1u, "busy is found at %u", (unsigned)index);
    index = 7u;
    CHECK(!sce_engine_text_index(names, 3u, "bus", &index) && index == 7u, "a prefix of a name is found at %u",
          (unsigned)index);
    CHECK(!sce_engine_text_index(names, 3u, "", &index) && index == 7u, "the empty name is found at %u",
          (unsigned)index);
    CHECK(strcmp(sce_engine_configuration_rejection_text(0u), "accepted") == 0, "rejection 0 reads %s",
          sce_engine_configuration_rejection_text(0u));
    CHECK(strcmp(sce_engine_configuration_rejection_text(9u), "a value outside this document's state enumeration") == 0,
          "rejection 9 reads %s", sce_engine_configuration_rejection_text(9u));
    CHECK(strcmp(sce_engine_configuration_rejection_text(SCE_ENGINE_CONFIGURATION_REJECTIONS), "unknown") == 0,
          "a rejection past the shared ones reads %s",
          sce_engine_configuration_rejection_text(SCE_ENGINE_CONFIGURATION_REJECTIONS));
}

int main(void) {
    general_walk_enters_the_initial_configuration_in_document_order();
    general_walk_takes_a_transition_in_each_region();
    a_microstep_takes_every_transition_before_its_first_exit();
    general_walk_preempts_the_later_conflicting_transition();
    general_walk_restores_what_a_history_recorded();
    general_walk_runs_a_history_default_after_its_parent();
    general_walk_leaves_out_a_transition_whose_guard_fails();
    general_walk_ends_in_a_top_level_final();
    row_walk_reads_its_sets_and_its_selection_from_the_rows();
    row_walk_selects_nothing_from_no_configuration();
    a_cold_text_is_read_at_its_number();
    if (failures != 0) {
        (void)fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    (void)printf("engine: all cases pass\n");
    return 0;
}

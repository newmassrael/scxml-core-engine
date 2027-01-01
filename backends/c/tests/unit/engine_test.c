// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The one C11 engine (sce/engine/engine.h, docs/adr/0224) over tables written
// by hand, as the generator writes them for three documents: one the general
// walk serves, with a <parallel>, a shallow <history>, <final> regions and
// selection rows; one it serves too, wide enough to hold what a set of targets,
// a deep <history> and a nested <parallel> enter; and one the row walk serves,
// with entry rows and candidate rows. Each case runs the engine's procedures and holds the hooks they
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
#include <sce/engine/rows.h>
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
    /* One word and one flag for each history, two in the wide document. */
    sce_state_word_t records[2];
    bool recorded[2];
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

/* ── The entry sets of one document ───────────────────────────────────
 *
 *   <scxml initial="s">
 *     <state id="s" initial="p">                                0
 *       <history id="hs" type="deep"> -> "a2 b2" </history>     history 1
 *       <transition type="internal" event="1" target="q1"/>     t0
 *       <transition event="2" target="q1"/>                     t1
 *       <parallel id="p">                                       1
 *         <state id="r1" initial="a1">                          2
 *           <transition event="3" target="a2"/>                 t2
 *           <transition type="internal" event="4" target="a2"/> t3
 *           <state id="a1">                                     3
 *             <transition event="5" target="hb"/>               t4
 *             <transition event="6" target="hs"/>               t5
 *             <transition event="7" target="a2"/>               t6
 *             <transition event="12"><log/></transition>        t7
 *           </state>
 *           <state id="a2"/>                                    4
 *         </state>
 *         <state id="r2" initial="b1">                          5
 *           <history id="hb"> -> "b2" </history>                history 0
 *           <state id="b1">                                     6
 *             <transition event="7" target="b2"/>               t8
 *           </state>
 *           <state id="b2"/>                                    7
 *         </state>
 *         <state id="r3"> c1 c2 </state>                        8, 9, 10
 *       </parallel>
 *       <state id="q" initial="q1">                             11
 *         <transition type="internal" event="8" target="hs"/>   t9
 *         <state id="q1"/> <final id="qf"/>                     12, 13
 *       </state>
 *       <state id="m" initial="m1a m2b">                        14
 *         <parallel id="mp">                                    15
 *           <state id="m1"> m1a m1b </state>                    16, 17, 18
 *           <state id="m2"> m2a m2b </state>                    19, 20, 21
 *         </parallel>
 *       </state>
 *     </state>
 *     <state id="t">                                            22
 *       <transition event="9" target="a2 b2"/>                  t10
 *       <transition event="10" target="hs"/>                    t11
 *       <transition event="11" target="m"/>                     t12
 *     </state>
 *   </scxml>
 *
 * Then the initial transitions of the compound states, t13 to t20, the
 * histories' defaults, t21 and t22, and the document's own, t23. Each case is
 * one microstep, and what it enters is worked by hand from Appendix D's
 * pseudo-code, as docs/adr/0191 amends it. */
enum {
    W_S,
    W_P,
    W_R1,
    W_A1,
    W_A2,
    W_R2,
    W_B1,
    W_B2,
    W_R3,
    W_C1,
    W_C2,
    W_Q,
    W_Q1,
    W_QF,
    W_M,
    W_MP,
    W_M1,
    W_M1A,
    W_M1B,
    W_M2,
    W_M2A,
    W_M2B,
    W_T,
    W_STATES
};

enum { W_HB, W_HS, W_HISTORIES, W_NO_HISTORY = W_HISTORIES };

static const sce_state_row_t WIDE_STATES[] = {
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_COMPOUND, W_M2B, 13),
    SCE_STATE_ROW(W_S, SCE_STATE_KIND_PARALLEL, W_C2, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_P, SCE_STATE_KIND_COMPOUND, W_A2, 14),
    SCE_STATE_ROW(W_R1, SCE_STATE_KIND_ATOMIC, W_A1, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_R1, SCE_STATE_KIND_ATOMIC, W_A2, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_P, SCE_STATE_KIND_COMPOUND, W_B2, 15),
    SCE_STATE_ROW(W_R2, SCE_STATE_KIND_ATOMIC, W_B1, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_R2, SCE_STATE_KIND_ATOMIC, W_B2, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_P, SCE_STATE_KIND_COMPOUND, W_C2, 16),
    SCE_STATE_ROW(W_R3, SCE_STATE_KIND_ATOMIC, W_C1, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_R3, SCE_STATE_KIND_ATOMIC, W_C2, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_S, SCE_STATE_KIND_COMPOUND, W_QF, 17),
    SCE_STATE_ROW(W_Q, SCE_STATE_KIND_ATOMIC, W_Q1, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_Q, SCE_STATE_KIND_FINAL, W_QF, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_S, SCE_STATE_KIND_COMPOUND, W_M2B, 18),
    SCE_STATE_ROW(W_M, SCE_STATE_KIND_PARALLEL, W_M2B, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_MP, SCE_STATE_KIND_COMPOUND, W_M1B, 19),
    SCE_STATE_ROW(W_M1, SCE_STATE_KIND_ATOMIC, W_M1A, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_M1, SCE_STATE_KIND_ATOMIC, W_M1B, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_MP, SCE_STATE_KIND_COMPOUND, W_M2B, 20),
    SCE_STATE_ROW(W_M2, SCE_STATE_KIND_ATOMIC, W_M2A, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(W_M2, SCE_STATE_KIND_ATOMIC, W_M2B, SCE_ENGINE_ABSENT),
    SCE_STATE_ROW(SCE_ENGINE_ABSENT, SCE_STATE_KIND_ATOMIC, W_T, SCE_ENGINE_ABSENT),
};

static const sce_history_row_t WIDE_HISTORIES[] = {
    SCE_HISTORY_ROW(W_R2, 21, 0),
    SCE_HISTORY_ROW(W_S, 22, 1),
};

static const sce_target_t WIDE_TARGETS[] = {
    SCE_TARGET_COUNT(2), SCE_TARGET_STATE(W_A2),  SCE_TARGET_STATE(W_B2),
    SCE_TARGET_COUNT(2), SCE_TARGET_STATE(W_M1A), SCE_TARGET_STATE(W_M2B),
};

static const sce_transition_row_t WIDE_TRANSITIONS[] = {
    SCE_TRANSITION_ROW(W_S, SCE_TARGET_STATE(W_Q1), 1, 0),
    SCE_TRANSITION_ROW(W_S, SCE_TARGET_STATE(W_Q1), 0, 0),
    SCE_TRANSITION_ROW(W_R1, SCE_TARGET_STATE(W_A2), 0, 0),
    SCE_TRANSITION_ROW(W_R1, SCE_TARGET_STATE(W_A2), 1, 0),
    SCE_TRANSITION_ROW(W_A1, SCE_TARGET_HISTORY(W_HB), 0, 0),
    SCE_TRANSITION_ROW(W_A1, SCE_TARGET_HISTORY(W_HS), 0, 0),
    SCE_TRANSITION_ROW(W_A1, SCE_TARGET_STATE(W_A2), 0, 0),
    SCE_TRANSITION_ROW(W_A1, SCE_TARGET_NONE, 0, 1),
    SCE_TRANSITION_ROW(W_B1, SCE_TARGET_STATE(W_B2), 0, 0),
    SCE_TRANSITION_ROW(W_Q, SCE_TARGET_HISTORY(W_HS), 1, 0),
    SCE_TRANSITION_ROW(W_T, SCE_TARGET_LIST(0), 0, 0),
    SCE_TRANSITION_ROW(W_T, SCE_TARGET_HISTORY(W_HS), 0, 0),
    SCE_TRANSITION_ROW(W_T, SCE_TARGET_STATE(W_M), 0, 0),
    SCE_TRANSITION_ROW(W_S, SCE_TARGET_STATE(W_P), 0, 0),
    SCE_TRANSITION_ROW(W_R1, SCE_TARGET_STATE(W_A1), 0, 0),
    SCE_TRANSITION_ROW(W_R2, SCE_TARGET_STATE(W_B1), 0, 0),
    SCE_TRANSITION_ROW(W_R3, SCE_TARGET_STATE(W_C1), 0, 0),
    SCE_TRANSITION_ROW(W_Q, SCE_TARGET_STATE(W_Q1), 0, 0),
    SCE_TRANSITION_ROW(W_M, SCE_TARGET_LIST(3), 0, 0),
    SCE_TRANSITION_ROW(W_M1, SCE_TARGET_STATE(W_M1A), 0, 0),
    SCE_TRANSITION_ROW(W_M2, SCE_TARGET_STATE(W_M2A), 0, 0),
    SCE_TRANSITION_ROW(W_R2, SCE_TARGET_STATE(W_B2), 0, 0),
    SCE_TRANSITION_ROW(W_S, SCE_TARGET_LIST(0), 0, 0),
    SCE_TRANSITION_ROW(SCE_ENGINE_ABSENT, SCE_TARGET_STATE(W_S), 0, 0),
};

static const uint16_t WIDE_FIRST_WRITTEN[] = {0,  2,  2,  4,  8,  8,  8,  9,  9,  9,  9,  9,
                                              10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 10, 13};
/* Event `e` enables the transitions whose list stands at `2 * (e - 1)`. */
static const uint16_t WIDE_TRIGGERS[] = {
    0,
    2,
    4,
    6,
    8,
    10,
    12,
    22,
    12,
    14,
    16,
    18,
    20,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
    SCE_ENGINE_ABSENT,
};
static const uint16_t WIDE_TRIGGER_EVENTS[] = {1, 1, 1, 2, 1, 3, 1, 4,  1, 5,  1, 6,
                                               1, 7, 1, 8, 1, 9, 1, 10, 1, 11, 1, 12};
static const sce_selection_rows_t WIDE_SELECTION = {WIDE_FIRST_WRITTEN, WIDE_TRIGGERS, WIDE_TRIGGER_EVENTS};

static const sce_document_tables_t WIDE = {
    .states = WIDE_STATES,
    .histories = WIDE_HISTORIES,
    .transitions = WIDE_TRANSITIONS,
    .targets = WIDE_TARGETS,
    .state_count = W_STATES,
    .history_count = W_HISTORIES,
    .transition_count = 24u,
    .initial = 23u,
    .null_event = NULL_EVENT,
    .walk = &sce_engine_general_walk,
    .entry_rows = NULL,
    .entry_paths = NULL,
    .history = &sce_engine_history,
    .parallel = &sce_engine_parallel,
    .selection = &WIDE_SELECTION,
    .candidates = NULL,
};

#define BIT(state) ((sce_state_word_t)1u << (unsigned)(state))

/* The configurations the cases start from: `p` with one child of each region. */
#define IN_P(first, second, third)                                                                                     \
    (BIT(W_S) | BIT(W_P) | BIT(W_R1) | BIT(first) | BIT(W_R2) | BIT(second) | BIT(W_R3) | BIT(third))

/* One microstep on `event` from `configuration`, `history` having recorded
   `record` (`W_NO_HISTORY`: none has), held to the hooks it calls. */
static void wide_step(const char *what, sce_state_word_t configuration, int history, sce_state_word_t record,
                      sce_event_id_t event, const int *log, unsigned count) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    recorder.configuration[0] = configuration;
    if (history != W_NO_HISTORY) {
        recorder.records[history] = record;
        recorder.recorded[history] = true;
    }
    sce_transition_id_t selected[4];
    uint16_t taken;
    (void)step(&WIDE, &behaviour, event, selected, &taken);
    expect_log(&recorder, log, count, what);
}

#define WIDE_STEP(what, configuration, history, record, event, log)                                                    \
    wide_step(what, configuration, history, record, event, log, (unsigned)(sizeof(log) / sizeof((log)[0])))

/* A state entered as a target is entered by default, and so is every region
   of a <parallel>, which itself is not compound and has no initial content. */
static void general_walk_enters_a_target_and_every_region_below_it_by_default(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    WORKSPACE(workspace);
    (void)sce_engine_enter_initial_configuration(&WIDE, &behaviour, &workspace);
    const int log[] = {ENTER_BY_DEFAULT + W_S,  ENTER + W_P,  ENTER_BY_DEFAULT + W_R1, ENTER + W_A1,
                       ENTER_BY_DEFAULT + W_R2, ENTER + W_B1, ENTER_BY_DEFAULT + W_R3, ENTER + W_C1};
    expect_log(&recorder, log, 8u, "the initial entry of the wide document");
}

/* A target set enters every target. The states above them are entered as
   ancestors, so their initial content does not run; the one region no target
   lies in is entered by default. */
static void general_walk_enters_a_target_set_and_the_region_none_of_it_reaches(void) {
    const int log[] = {GUARD + 10,   EXIT + W_T,   ENTER + W_S,
                       ENTER + W_P,  ENTER + W_R1, ENTER + W_A2,
                       ENTER + W_R2, ENTER + W_B2, ENTER_BY_DEFAULT + W_R3,
                       ENTER + W_C1};
    WIDE_STEP("t to a2 b2", BIT(W_T), W_NO_HISTORY, 0u, 9u, log);
}

/* A history of a state the step exits stands for what the exit recorded, and
   the region the source lies in is entered again by default. */
static void general_walk_enters_what_the_same_step_recorded(void) {
    const int log[] = {GUARD + 4,    EXIT + W_C1,
                       EXIT + W_R3,  EXIT + W_B1,
                       EXIT + W_R2,  EXIT + W_A1,
                       EXIT + W_R1,  EXIT + W_P,
                       ENTER + W_P,  ENTER_BY_DEFAULT + W_R1,
                       ENTER + W_A1, ENTER + W_R2,
                       ENTER + W_B1, ENTER_BY_DEFAULT + W_R3,
                       ENTER + W_C1};
    WIDE_STEP("a1 to hb", IN_P(W_A1, W_B1, W_C1), W_NO_HISTORY, 0u, 5u, log);
}

/* A deep history that recorded a state in every region enters all of them,
   and nothing by default: each compound state above them is an ancestor. */
static void general_walk_restores_every_region_a_deep_history_recorded(void) {
    const int log[] = {GUARD + 11,   EXIT + W_T,   ENTER + W_S,  ENTER + W_P,  ENTER + W_R1,
                       ENTER + W_A2, ENTER + W_R2, ENTER + W_B1, ENTER + W_R3, ENTER + W_C2};
    WIDE_STEP("t to hs, recorded", BIT(W_T), W_HS, BIT(W_A2) | BIT(W_B1) | BIT(W_C2), 10u, log);
}

/* A deep history that recorded nothing enters its default target set, and
   its default content runs after its parent's entry. */
static void general_walk_enters_the_whole_default_of_a_deep_history(void) {
    const int log[] = {GUARD + 11,   EXIT + W_T,   ENTER + W_S,  HISTORY_DEFAULT + W_HS,  ENTER + W_P, ENTER + W_R1,
                       ENTER + W_A2, ENTER + W_R2, ENTER + W_B2, ENTER_BY_DEFAULT + W_R3, ENTER + W_C1};
    WIDE_STEP("t to hs, not recorded", BIT(W_T), W_NO_HISTORY, 0u, 10u, log);
}

/* An internal transition to a descendant leaves its source active; an
   external one exits it and enters it again, as an ancestor. */
static void general_walk_enters_the_source_of_an_external_transition_alone(void) {
    const sce_state_word_t in_q = BIT(W_S) | BIT(W_Q) | BIT(W_QF);
    const int internal[] = {GUARD + 0, EXIT + W_QF, EXIT + W_Q, ENTER + W_Q, ENTER + W_Q1};
    WIDE_STEP("s to q1, internal", in_q, W_NO_HISTORY, 0u, 1u, internal);
    const int external[] = {GUARD + 1, EXIT + W_QF, EXIT + W_Q, EXIT + W_S, ENTER + W_S, ENTER + W_Q, ENTER + W_Q1};
    WIDE_STEP("s to q1, external", in_q, W_NO_HISTORY, 0u, 2u, external);
}

/* A <parallel> is no domain, so an external transition of a region exits
   every region, and its siblings are entered again at their defaults; an
   internal one stays in its region. */
static void general_walk_enters_the_sibling_regions_of_an_external_transition(void) {
    const int external[] = {GUARD + 2,    EXIT + W_C2,
                            EXIT + W_R3,  EXIT + W_B2,
                            EXIT + W_R2,  EXIT + W_A1,
                            EXIT + W_R1,  EXIT + W_P,
                            ENTER + W_P,  ENTER + W_R1,
                            ENTER + W_A2, ENTER_BY_DEFAULT + W_R2,
                            ENTER + W_B1, ENTER_BY_DEFAULT + W_R3,
                            ENTER + W_C1};
    WIDE_STEP("r1 to a2, external", IN_P(W_A1, W_B2, W_C2), W_NO_HISTORY, 0u, 3u, external);
    const int internal[] = {GUARD + 3, EXIT + W_A1, ENTER + W_A2};
    WIDE_STEP("r1 to a2, internal", IN_P(W_A1, W_B2, W_C2), W_NO_HISTORY, 0u, 4u, internal);
}

/* The states of two transitions are entered in document order, in whichever
   order the transitions are given. */
static void general_walk_enters_in_document_order_whatever_the_transitions_order(void) {
    recorder_t recorder;
    sce_behaviour_t behaviour = behaviour_of(&recorder);
    recorder.configuration[0] = IN_P(W_A1, W_B1, W_C1);
    WORKSPACE(workspace);
    const sce_transition_id_t later_first[] = {8u, 6u};
    (void)sce_engine_microstep(&WIDE, &behaviour, later_first, 2u, &workspace);
    const int log[] = {EXIT + W_B1, EXIT + W_A1, ENTER + W_A2, ENTER + W_B2};
    expect_log(&recorder, log, 4u, "b1 to b2 and a1 to a2");
}

/* A compound state whose initial transition names two deep states is entered
   by default; the states between it and them, and those above it, are not. */
static void general_walk_defaults_only_the_state_whose_initial_names_the_set(void) {
    const int log[] = {GUARD + 12,   EXIT + W_T,    ENTER + W_S,  ENTER_BY_DEFAULT + W_M, ENTER + W_MP,
                       ENTER + W_M1, ENTER + W_M1A, ENTER + W_M2, ENTER + W_M2B};
    WIDE_STEP("t to m", BIT(W_T), W_NO_HISTORY, 0u, 11u, log);
}

/* A transition without a target runs its content, and exits and enters
   nothing. */
static void general_walk_enters_nothing_for_a_transition_without_a_target(void) {
    const int log[] = {GUARD + 7, CONTENT + 7};
    WIDE_STEP("a1 without a target", IN_P(W_A1, W_B1, W_C1), W_NO_HISTORY, 0u, 12u, log);
}

/* docs/adr/0191: `hs` stands for `a2`, so the step exits `a1` alone. The
   ancestors of `a2` up to the history's parent are active and are entered no
   second time, and neither are the regions of `p` filled again. */
static void general_walk_enters_no_active_ancestor_of_what_a_history_stands_for(void) {
    const int in_the_region[] = {GUARD + 5, EXIT + W_A1, ENTER + W_A2};
    WIDE_STEP("a1 to hs", IN_P(W_A1, W_B2, W_C1), W_HS, BIT(W_A2), 6u, in_the_region);
    /* The domain is asked of the state recorded, which lies in the source. */
    const int in_the_source[] = {GUARD + 9, EXIT + W_QF, ENTER + W_Q1};
    WIDE_STEP("q to hs", BIT(W_S) | BIT(W_Q) | BIT(W_QF), W_HS, BIT(W_Q1), 8u, in_the_source);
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
    general_walk_enters_a_target_and_every_region_below_it_by_default();
    general_walk_enters_a_target_set_and_the_region_none_of_it_reaches();
    general_walk_enters_what_the_same_step_recorded();
    general_walk_restores_every_region_a_deep_history_recorded();
    general_walk_enters_the_whole_default_of_a_deep_history();
    general_walk_enters_the_source_of_an_external_transition_alone();
    general_walk_enters_the_sibling_regions_of_an_external_transition();
    general_walk_enters_in_document_order_whatever_the_transitions_order();
    general_walk_defaults_only_the_state_whose_initial_names_the_set();
    general_walk_enters_nothing_for_a_transition_without_a_target();
    general_walk_enters_no_active_ancestor_of_what_a_history_stands_for();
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

/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/**
 * @file tables.h
 * @brief A document's structure as the rows the one C11 engine reads (docs/adr/0224)
 *
 * The C twin of the Rust runtime's tables (docs/adr/0064, 0067, 0125, 0127,
 * 0135): the same rows in the same bits, written by the generator from the
 * same function (`sce_build::document_tables`), so a document is one set of
 * numbers whichever of the two backends prints it.
 *
 * The engine (`sce/engine/engine.h`) is compiled once for a program, whatever
 * machines it holds, so it names no type of any machine. A document reaches
 * it as numbers:
 *
 * - a state is a `sce_state_id_t`, its position in document order. Document
 *   order is a pre-order walk, so a state's subtree is the range of ids from
 *   the state to its last descendant, its first child is the next id and each
 *   further child the id after the subtree of the one before; entry order is
 *   ascending order and exit order descending order;
 * - a `<history>` is a `sce_history_id_t`, its position among the
 *   document's histories;
 * - a transition is a `sce_transition_id_t`: the written transitions,
 *   grouped by source in state order and within a source in the order they
 *   are written, then one initial transition for each compound state, one
 *   default transition for each `<history>`, and last the document's own
 *   initial transition;
 * - an event is a `sce_event_id_t`, the value of the machine's event
 *   enumerator; the tables' `null_event` is the one that selects eventless
 *   transitions.
 *
 * Every id is 14 bits. The largest 14-bit number, `SCE_ENGINE_ABSENT`, stands
 * for an absent state or transition, and the two bits above an id hold what a
 * row would otherwise spend a byte on. The rows are constants of the
 * machine's translation unit: a program holds one table for each machine and
 * one engine for all of them.
 *
 * Header-only accessors, freestanding and allocation-free (docs/adr/0110).
 */

#ifndef SCE_ENGINE_TABLES_H
#define SCE_ENGINE_TABLES_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

/*
 * The conversions this header writes, in its macros and its procedures: a cast
 * in C, and a `static_cast` in C++, which compiles this header for the
 * machines whose policies hold their rows in it (docs/adr/0236, D1). The bits
 * of a field are combined in `SCE_ENGINE_WIDE`, `unsigned` in C and a type of
 * a fixed width in C++; each field's bits fit in 16, so the two agree.
 */
#ifdef __cplusplus
#define SCE_ENGINE_CAST(type, value) (static_cast<type>(value))
#define SCE_ENGINE_WIDE(value) (static_cast<uint32_t>(value))
#else
#define SCE_ENGINE_CAST(type, value) ((type)(value))
#define SCE_ENGINE_WIDE(value) ((unsigned)(value))
#endif

#ifdef __cplusplus
extern "C" {
#endif

/** A `<state>`, `<parallel>` or `<final>`, by its position in document order. */
typedef uint16_t sce_state_id_t;
/** A `<history>`, by its position among the document's histories. */
typedef uint16_t sce_history_id_t;
/** A transition, by its row. */
typedef uint16_t sce_transition_id_t;
/** An event, by the value of the machine's event enumerator. */
typedef uint16_t sce_event_id_t;

/** The bits of a field that hold an id. */
#define SCE_ENGINE_ID_BITS SCE_ENGINE_CAST(uint16_t, 0x3FFFu)
/** The id a field or an answer holds where a state, a history or a transition is absent. */
#define SCE_ENGINE_ABSENT SCE_ENGINE_CAST(uint16_t, SCE_ENGINE_ABSENT_VALUE)
/**
 * The number `SCE_ENGINE_ABSENT` is, not narrowed: what a row macro is handed
 * and what a wider value is compared with, so an id that is already narrow is
 * never widened again (docs/adr/0256).
 */
#define SCE_ENGINE_ABSENT_VALUE 0x3FFFu
/** The most ids a table holds: every id is below `SCE_ENGINE_ABSENT`. */
#define SCE_ENGINE_MAX_IDS 0x3FFFu

/** What kind of state a row is, in the top two bits of its initial transition. */
typedef enum sce_state_kind {
    SCE_STATE_KIND_ATOMIC = 0,   /**< a <state> with no child states */
    SCE_STATE_KIND_COMPOUND = 1, /**< a <state> with child states */
    SCE_STATE_KIND_PARALLEL = 2, /**< a <parallel> */
    SCE_STATE_KIND_FINAL = 3     /**< a <final> */
} sce_state_kind_t;

/**
 * One state, in 6 bytes: its parent (`SCE_ENGINE_ABSENT` for a child of the
 * `<scxml>` element), the largest id of its subtree, and its kind in the top
 * two bits of its initial transition, which only a compound state has.
 */
typedef struct sce_state_row {
    uint16_t parent;
    uint16_t last_descendant;
    uint16_t kind_initial;
} sce_state_row_t;

/** A state row, as the generator writes one. */
#define SCE_STATE_ROW(parent, kind, last_descendant, initial)                                                          \
    {SCE_ENGINE_CAST(uint16_t, parent), SCE_ENGINE_CAST(uint16_t, last_descendant),                                    \
     SCE_ENGINE_CAST(uint16_t, (SCE_ENGINE_WIDE(kind) << 14u) | SCE_ENGINE_WIDE(initial))}

/** The bit of a history row's parent that says the history is deep. */
#define SCE_ENGINE_DEEP_BIT SCE_ENGINE_CAST(uint16_t, 0x8000u)

/** One `<history>`, in 4 bytes: whether it is deep in the top bit of its parent, and its default transition. */
typedef struct sce_history_row {
    uint16_t deep_parent;
    uint16_t default_transition;
} sce_history_row_t;

/** A history row, as the generator writes one; `deep` is 0 or 1. */
#define SCE_HISTORY_ROW(parent, default_transition, deep)                                                              \
    {SCE_ENGINE_CAST(uint16_t, SCE_ENGINE_WIDE(parent) | (SCE_ENGINE_WIDE(deep) << 15u)),                              \
     SCE_ENGINE_CAST(uint16_t, default_transition)}

/** The bits of a transition row's source that say it is internal and that it has content. */
#define SCE_ENGINE_INTERNAL_BIT SCE_ENGINE_CAST(uint16_t, 0x8000u)
#define SCE_ENGINE_CONTENT_BIT SCE_ENGINE_CAST(uint16_t, 0x4000u)

/**
 * A target as the document wrote it: a state, or a `<history>` when its top
 * bit is set. A transition row holds its targets as one of these: its only
 * target, `SCE_TARGET_NONE`, or `SCE_TARGET_LIST` of a position in the
 * tables' pool, whose entry there is the list's length and the targets follow.
 */
typedef uint16_t sce_target_t;

#define SCE_ENGINE_HISTORY_BIT SCE_ENGINE_CAST(uint16_t, 0x8000u)
#define SCE_ENGINE_LIST_BIT SCE_ENGINE_CAST(uint16_t, 0x4000u)
/** A target that names a state. */
#define SCE_TARGET_STATE(state) SCE_ENGINE_CAST(sce_target_t, state)
/** A target that names a `<history>`. */
#define SCE_TARGET_HISTORY(history) SCE_ENGINE_CAST(sce_target_t, SCE_ENGINE_WIDE(history) | 0x8000u)
/** A row's targets when they are the list at `position` of the pool. */
#define SCE_TARGET_LIST(position) SCE_ENGINE_CAST(sce_target_t, SCE_ENGINE_WIDE(position) | 0x4000u)
/** The first entry of a list in the pool: how many targets follow it. */
#define SCE_TARGET_COUNT(count) SCE_ENGINE_CAST(sce_target_t, count)
/** A row's targets when it has none: a list at the absent position. */
#define SCE_TARGET_NONE SCE_ENGINE_CAST(sce_target_t, 0x7FFFu)

/** One transition, in 4 bytes: internal and has-content in the top bits of its source, and its targets. */
typedef struct sce_transition_row {
    uint16_t flags_source;
    sce_target_t targets;
} sce_transition_row_t;

/** A transition row, as the generator writes one; `internal` and `has_content` are 0 or 1. */
#define SCE_TRANSITION_ROW(source, targets, internal, has_content)                                                     \
    {SCE_ENGINE_CAST(uint16_t, SCE_ENGINE_WIDE(source) | (SCE_ENGINE_WIDE(internal) << 15u) |                          \
                                   (SCE_ENGINE_WIDE(has_content) << 14u)),                                             \
     SCE_ENGINE_CAST(sce_target_t, targets)}

/** The bit of an entry step that says its state is entered by default. */
#define SCE_ENGINE_DEFAULT_ENTRY_BIT SCE_ENGINE_CAST(uint16_t, 0x8000u)
/** One state of an entry path (docs/adr/0125), as the generator writes one; `by_default` is 0 or 1. */
#define SCE_ENTRY_STEP(state, by_default)                                                                              \
    SCE_ENGINE_CAST(uint16_t, SCE_ENGINE_WIDE(state) | (SCE_ENGINE_WIDE(by_default) << 15u))

/**
 * What enables each written transition (docs/adr/0127): for each state, and
 * one entry past the last, the id of its first written transition
 * (`first_written`); for each transition, the position of its list of events
 * in `trigger_events`, or `SCE_ENGINE_ABSENT` for one no event enables
 * (`triggers`); and the lists, each its length followed by its events in
 * ascending order.
 */
typedef struct sce_selection_rows {
    const uint16_t *first_written;
    const uint16_t *triggers;
    const uint16_t *trigger_events;
} sce_selection_rows_t;

/** One cell of the candidate rows (docs/adr/0135): an event an atomic state answers, and the position of its list. */
typedef struct sce_candidate_cell {
    sce_event_id_t event;
    uint16_t list;
} sce_candidate_cell_t;

/**
 * What the row walk selects from (docs/adr/0135), as compressed sparse rows:
 * for each state, and one entry past the last, the position of its first
 * cell (`first_cell`); the cells, each state's in ascending order of the
 * event; and the lists of transitions the cells name, each its length
 * followed by the transitions in the order the selection tries them.
 */
typedef struct sce_candidate_rows {
    const uint16_t *first_cell;
    const sce_candidate_cell_t *cells;
    const uint16_t *candidates;
} sce_candidate_rows_t;

/* The procedures a document's tables carry, each reached through the tables
   alone, so a program none of whose documents carries one links none of it
   (docs/adr/0066). The engine library defines them, and a C table names them
   by the constants below; C++ reads them in the namespace `SCE::Engine`
   (sce/engine/procedures.h), where a C++ table names them. */
typedef struct sce_walk_procedures sce_walk_procedures_t;
typedef struct sce_history_procedures sce_history_procedures_t;
typedef struct sce_parallel_procedures sce_parallel_procedures_t;

#ifndef __cplusplus
/** The general walk: Appendix D's procedures, every set computed from the tree and the configuration. */
extern const sce_walk_procedures_t sce_engine_general_walk;
/** The row walk (docs/adr/0125, 0135): the sets and the selection read from the entry and candidate rows. */
extern const sce_walk_procedures_t sce_engine_row_walk;
/** The procedures only a `<history>` reaches. */
extern const sce_history_procedures_t sce_engine_history;
/** The procedures only a `<parallel>` reaches. */
extern const sce_parallel_procedures_t sce_engine_parallel;
#endif /* !__cplusplus */

/** A document's tables: one constant for each machine, of rows only, which the engine reads for every machine alike. */
typedef struct sce_document_tables {
    /** One row for each state, by id. */
    const sce_state_row_t *states;
    /** One row for each `<history>`, by id; NULL for a document with none. */
    const sce_history_row_t *histories;
    /** One row for each transition, by id. */
    const sce_transition_row_t *transitions;
    /** The lists of the transitions with more than one target; NULL when no transition has more than one. */
    const sce_target_t *targets;
    uint16_t state_count;
    uint16_t history_count;
    uint16_t transition_count;
    /** The document's own initial transition, whose source is the `<scxml>` element. */
    sce_transition_id_t initial;
    /** The event that selects eventless transitions. */
    sce_event_id_t null_event;
    /** How the microsteps form their sets: `&sce_engine_general_walk` or `&sce_engine_row_walk`. */
    const sce_walk_procedures_t *walk;
    /** For each transition, the position of its entry path in `entry_paths`, or `SCE_ENGINE_ABSENT`; the row walk's
     * alone. */
    const uint16_t *entry_rows;
    /** The entry paths, each its length followed by its `SCE_ENTRY_STEP`s in entry order; the row walk's alone. */
    const uint16_t *entry_paths;
    /** `&sce_engine_history` exactly when the document has a `<history>`. */
    const sce_history_procedures_t *history;
    /** `&sce_engine_parallel` exactly when the document has a `<parallel>`. */
    const sce_parallel_procedures_t *parallel;
    /** The general walk's selection rows; NULL in tables whose machine answers the selection itself. */
    const sce_selection_rows_t *selection;
    /** The row walk's candidate rows; NULL in the general walk's tables. */
    const sce_candidate_rows_t *candidates;
} sce_document_tables_t;

/** `state`'s parent; `SCE_ENGINE_ABSENT` when it is the `<scxml>` element. */
static inline sce_state_id_t sce_tables_parent(const sce_document_tables_t *tables, sce_state_id_t state) {
    return tables->states[state].parent;
}

/** The largest id of `state`'s subtree, its own when it has no child states. */
static inline sce_state_id_t sce_tables_last_descendant(const sce_document_tables_t *tables, sce_state_id_t state) {
    return tables->states[state].last_descendant;
}

/** What kind of state `state` is. */
static inline sce_state_kind_t sce_tables_kind(const sce_document_tables_t *tables, sce_state_id_t state) {
    return SCE_ENGINE_CAST(sce_state_kind_t, SCE_ENGINE_WIDE(tables->states[state].kind_initial) >> 14u);
}

/** A compound state's initial transition; `SCE_ENGINE_ABSENT` for every other state. */
static inline sce_transition_id_t sce_tables_initial(const sce_document_tables_t *tables, sce_state_id_t state) {
    return SCE_ENGINE_CAST(sce_transition_id_t, tables->states[state].kind_initial & SCE_ENGINE_ID_BITS);
}

/** Appendix D's isCompoundState: a `<state>` with child states, which a `<parallel>` is not. */
static inline bool sce_tables_is_compound(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_tables_kind(tables, state) == SCE_STATE_KIND_COMPOUND;
}

/** Whether `state` is a `<parallel>`. */
static inline bool sce_tables_is_parallel(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_tables_kind(tables, state) == SCE_STATE_KIND_PARALLEL;
}

/** Whether `state` is a `<final>`. */
static inline bool sce_tables_is_final(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_tables_kind(tables, state) == SCE_STATE_KIND_FINAL;
}

/** Appendix D's isAtomicState: no child states, which a `<final>` never has. */
static inline bool sce_tables_is_atomic(const sce_document_tables_t *tables, sce_state_id_t state) {
    const sce_state_kind_t kind = sce_tables_kind(tables, state);
    return kind == SCE_STATE_KIND_ATOMIC || kind == SCE_STATE_KIND_FINAL;
}

/** Appendix D's isDescendant: whether `state` lies strictly below `ancestor`, two comparisons. */
static inline bool sce_tables_is_descendant(const sce_document_tables_t *tables, sce_state_id_t state,
                                            sce_state_id_t ancestor) {
    return ancestor < state && state <= tables->states[ancestor].last_descendant;
}

/** The state a `<history>` is declared in. */
static inline sce_state_id_t sce_tables_history_parent(const sce_document_tables_t *tables, sce_history_id_t history) {
    return SCE_ENGINE_CAST(sce_state_id_t, tables->histories[history].deep_parent & SCE_ENGINE_ID_BITS);
}

/** Whether a `<history>` is `type="deep"`. */
static inline bool sce_tables_history_deep(const sce_document_tables_t *tables, sce_history_id_t history) {
    return (tables->histories[history].deep_parent & SCE_ENGINE_DEEP_BIT) != 0u;
}

/** A `<history>`'s default transition. */
static inline sce_transition_id_t sce_tables_history_default(const sce_document_tables_t *tables,
                                                             sce_history_id_t history) {
    return tables->histories[history].default_transition;
}

/** A transition's source; `SCE_ENGINE_ABSENT` for the document's initial transition. */
static inline sce_state_id_t sce_tables_source(const sce_document_tables_t *tables, sce_transition_id_t transition) {
    return SCE_ENGINE_CAST(sce_state_id_t, tables->transitions[transition].flags_source & SCE_ENGINE_ID_BITS);
}

/** Whether a transition is `type="internal"`, as the analyser left it. */
static inline bool sce_tables_is_internal(const sce_document_tables_t *tables, sce_transition_id_t transition) {
    return (tables->transitions[transition].flags_source & SCE_ENGINE_INTERNAL_BIT) != 0u;
}

/** Whether a transition has executable content. */
static inline bool sce_tables_has_content(const sce_document_tables_t *tables, sce_transition_id_t transition) {
    return (tables->transitions[transition].flags_source & SCE_ENGINE_CONTENT_BIT) != 0u;
}

/** Whether a target names a `<history>`. */
static inline bool sce_target_is_history(sce_target_t target) {
    return (target & SCE_ENGINE_HISTORY_BIT) != 0u;
}

/** The state or the `<history>` a target names. */
static inline uint16_t sce_target_id(sce_target_t target) {
    return SCE_ENGINE_CAST(uint16_t, target &SCE_ENGINE_ID_BITS);
}

/**
 * A transition's targets as written, with how many there are in `*count`:
 * the row's own target, none, or its list in the pool after the list's length.
 */
static inline const sce_target_t *sce_tables_targets(const sce_document_tables_t *tables,
                                                     sce_transition_id_t transition, uint16_t *count) {
    const sce_target_t *const own = &tables->transitions[transition].targets;
    if ((*own & SCE_ENGINE_LIST_BIT) == 0u) {
        *count = 1u;
        return own;
    }
    const uint16_t position = SCE_ENGINE_CAST(uint16_t, *own &SCE_ENGINE_ID_BITS);
    if (position == SCE_ENGINE_ABSENT) {
        *count = 0u;
        return own;
    }
    *count = tables->targets[position];
    return &tables->targets[position + 1u];
}

/** The state of an entry step. */
static inline sce_state_id_t sce_entry_step_state(uint16_t step) {
    return SCE_ENGINE_CAST(sce_state_id_t, step & SCE_ENGINE_ID_BITS);
}

/** Whether an entry step's state is entered by default. */
static inline bool sce_entry_step_by_default(uint16_t step) {
    return (step & SCE_ENGINE_DEFAULT_ENTRY_BIT) != 0u;
}

/**
 * A transition's entry path (docs/adr/0125), with how many states it enters
 * in `*count`: none for a transition with no target, and for every
 * transition of tables whose walk reads no rows.
 */
static inline const uint16_t *sce_tables_entry_path(const sce_document_tables_t *tables, sce_transition_id_t transition,
                                                    uint16_t *count) {
    *count = 0u;
    if (tables->entry_rows == NULL) {
        return NULL;
    }
    const uint16_t position = tables->entry_rows[transition];
    if (position == SCE_ENGINE_ABSENT) {
        return NULL;
    }
    *count = tables->entry_paths[position];
    return &tables->entry_paths[position + 1u];
}

/**
 * A written transition's position among its source's own transitions, in the
 * order they are written, with its source in `*source`: the transitions of
 * one source are consecutive rows, so the position is the distance from the
 * first of them. The pair a machine's content, its trace port and its
 * transition observer name a transition by. Asked only of a transition a
 * selection returned, which is always a written one.
 */
static inline uint16_t sce_tables_position_in_source(const sce_document_tables_t *tables,
                                                     sce_transition_id_t transition, sce_state_id_t *source) {
    const sce_state_id_t own = sce_tables_source(tables, transition);
    sce_transition_id_t first = transition;
    while (first > 0u && sce_tables_source(tables, SCE_ENGINE_CAST(sce_transition_id_t, first - 1u)) == own) {
        first = SCE_ENGINE_CAST(sce_transition_id_t, first - 1u);
    }
    *source = own;
    return SCE_ENGINE_CAST(uint16_t, transition - first);
}

#ifdef __cplusplus
}
#endif

#endif /* SCE_ENGINE_TABLES_H */

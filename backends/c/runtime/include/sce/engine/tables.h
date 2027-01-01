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

/*
 * This header is read by C11 and by C++, and holds the rule set of
 * docs/adr/0236 (D1) for the C++ that reads it (the amendment of 2027-01-01
 * on headers that are also C11). In C++ every declaration stands in the
 * namespace `SCE::Engine` and none in the global one, the fixed-width types
 * come from `<cstdint>`, and no macro takes arguments: a conversion is a
 * function that names its destination, and a row is built by a `constexpr`
 * function. In C the declarations stand where they are written, the
 * conversions are `static inline` functions, and the row macros, which a
 * static initializer needs, are in `sce/engine/rows.h`, a header no C++
 * file includes.
 */
#ifdef __cplusplus
#include <cstddef>
#include <cstdint>
#else
#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#endif

/*
 * SCE_ENGINE_BEGIN and SCE_ENGINE_END open and close the scope the engine's
 * declarations are in: the unit's in C, `SCE::Engine` in C++.
 * SCE_ENGINE_HELPER marks a function of these headers, inline in both;
 * SCE_ENGINE_CONSTEXPR one that C++ also evaluates in a constant expression.
 * SCE_ENGINE_NULL is the null pointer.
 */
#ifdef __cplusplus
#define SCE_ENGINE_BEGIN                                                                                               \
    namespace SCE {                                                                                                    \
    namespace Engine {
#define SCE_ENGINE_END                                                                                                 \
    }                                                                                                                  \
    }
#define SCE_ENGINE_HELPER inline
#define SCE_ENGINE_CONSTEXPR constexpr
#define SCE_ENGINE_NULL nullptr
#else
#define SCE_ENGINE_BEGIN
#define SCE_ENGINE_END
#define SCE_ENGINE_HELPER static inline
#define SCE_ENGINE_CONSTEXPR static inline
#define SCE_ENGINE_NULL NULL
#endif

SCE_ENGINE_BEGIN

#ifdef __cplusplus
using std::size_t;
using std::uint16_t;
using std::uint32_t;
using std::uint8_t;
#endif

/*
 * The conversions these headers write: to 8, 16 and 32 unsigned bits, each
 * named for its destination. C++ takes the source's own type, so no argument
 * is converted on its way in; C takes `uint32_t`, which holds every value
 * the engine converts.
 */
#ifdef __cplusplus
template <typename From> constexpr uint8_t sce_u8(From value) {
    return static_cast<uint8_t>(value);
}

template <typename From> constexpr uint16_t sce_u16(From value) {
    return static_cast<uint16_t>(value);
}

template <typename From> constexpr uint32_t sce_u32(From value) {
    return static_cast<uint32_t>(value);
}
#else
/* C converts a value of any narrower type to `int64_t` with no warning, a
   signed one included, so one function serves every operand. */
static inline uint8_t sce_u8(int64_t value) {
    return (uint8_t)value;
}

static inline uint16_t sce_u16(int64_t value) {
    return (uint16_t)value;
}

static inline uint32_t sce_u32(int64_t value) {
    return (uint32_t)value;
}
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
#ifdef __cplusplus
#define SCE_ENGINE_ID_BITS (static_cast<std::uint16_t>(0x3FFFu))
#else
#define SCE_ENGINE_ID_BITS ((uint16_t)0x3FFFu)
#endif
/** The id a field or an answer holds where a state, a history or a transition is absent. */
#ifdef __cplusplus
#define SCE_ENGINE_ABSENT (static_cast<std::uint16_t>(SCE_ENGINE_ABSENT_VALUE))
#else
#define SCE_ENGINE_ABSENT ((uint16_t)SCE_ENGINE_ABSENT_VALUE)
#endif
/**
 * The number `SCE_ENGINE_ABSENT` is, not narrowed: what a row builder is handed
 * and what a widened id is compared with, so an id that is already narrow is
 * never widened again (docs/adr/0256).
 */
#define SCE_ENGINE_ABSENT_VALUE 0x3FFFu
/** The most ids a table holds: every id is below `SCE_ENGINE_ABSENT`. */
#define SCE_ENGINE_MAX_IDS 0x3FFFu

/** What kind of state a row is, in the top two bits of its initial transition. */
#ifdef __cplusplus
enum class sce_state_kind_t : uint8_t {
    atomic = 0,     /**< a <state> with no child states */
    compound = 1,   /**< a <state> with child states */
    parallel = 2,   /**< a <parallel> */
    final_state = 3 /**< a <final> */
};
inline constexpr sce_state_kind_t SCE_STATE_KIND_ATOMIC = sce_state_kind_t::atomic;
inline constexpr sce_state_kind_t SCE_STATE_KIND_COMPOUND = sce_state_kind_t::compound;
inline constexpr sce_state_kind_t SCE_STATE_KIND_PARALLEL = sce_state_kind_t::parallel;
inline constexpr sce_state_kind_t SCE_STATE_KIND_FINAL = sce_state_kind_t::final_state;
#else
typedef enum sce_state_kind {
    SCE_STATE_KIND_ATOMIC = 0,   /**< a <state> with no child states */
    SCE_STATE_KIND_COMPOUND = 1, /**< a <state> with child states */
    SCE_STATE_KIND_PARALLEL = 2, /**< a <parallel> */
    SCE_STATE_KIND_FINAL = 3     /**< a <final> */
} sce_state_kind_t;
#endif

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

/** The bit of a history row's parent that says the history is deep. */
#ifdef __cplusplus
#define SCE_ENGINE_DEEP_BIT (static_cast<std::uint16_t>(0x8000u))
#else
#define SCE_ENGINE_DEEP_BIT ((uint16_t)0x8000u)
#endif

/** One `<history>`, in 4 bytes: whether it is deep in the top bit of its parent, and its default transition. */
typedef struct sce_history_row {
    uint16_t deep_parent;
    uint16_t default_transition;
} sce_history_row_t;

/** The bits of a transition row's source that say it is internal and that it has content. */
#ifdef __cplusplus
#define SCE_ENGINE_INTERNAL_BIT (static_cast<std::uint16_t>(0x8000u))
#else
#define SCE_ENGINE_INTERNAL_BIT ((uint16_t)0x8000u)
#endif
#ifdef __cplusplus
#define SCE_ENGINE_CONTENT_BIT (static_cast<std::uint16_t>(0x4000u))
#else
#define SCE_ENGINE_CONTENT_BIT ((uint16_t)0x4000u)
#endif

/**
 * A target as the document wrote it: a state, or a `<history>` when its top
 * bit is set. A transition row holds its targets as one of these: its only
 * target, `SCE_TARGET_NONE`, or `SCE_TARGET_LIST` of a position in the
 * tables' pool, whose entry there is the list's length and the targets follow.
 */
typedef uint16_t sce_target_t;

#ifdef __cplusplus
#define SCE_ENGINE_HISTORY_BIT (static_cast<std::uint16_t>(0x8000u))
#else
#define SCE_ENGINE_HISTORY_BIT ((uint16_t)0x8000u)
#endif
#ifdef __cplusplus
#define SCE_ENGINE_LIST_BIT (static_cast<std::uint16_t>(0x4000u))
#else
#define SCE_ENGINE_LIST_BIT ((uint16_t)0x4000u)
#endif
/** A row's targets when it has none: a list at the absent position. */
#ifdef __cplusplus
#define SCE_TARGET_NONE (static_cast<std::uint16_t>(0x7FFFu))
#else
#define SCE_TARGET_NONE ((uint16_t)0x7FFFu)
#endif

/** A target that names the state `state`, made at run time by a walk. */
SCE_ENGINE_CONSTEXPR sce_target_t sce_target_of_state(uint16_t state) {
    return state;
}

/** A target that names the `<history>` `history`. */
SCE_ENGINE_CONSTEXPR sce_target_t sce_target_of_history(uint16_t history) {
    return sce_u16(sce_u32(history) | 0x8000u);
}

/** One transition, in 4 bytes: internal and has-content in the top bits of its source, and its targets. */
typedef struct sce_transition_row {
    uint16_t flags_source;
    sce_target_t targets;
} sce_transition_row_t;

/** The bit of an entry step that says its state is entered by default. */
#ifdef __cplusplus
#define SCE_ENGINE_DEFAULT_ENTRY_BIT (static_cast<std::uint16_t>(0x8000u))
#else
#define SCE_ENGINE_DEFAULT_ENTRY_BIT ((uint16_t)0x8000u)
#endif
/*
 * The rows as the generator writes one in C++: each a `constexpr` function
 * with the name and the arguments of the macro C has in `sce/engine/rows.h`,
 * so a table reads the same in both prints and its numbers are made one way.
 * An argument keeps its own type and is widened by name.
 */
#ifdef __cplusplus
/** A state row: `parent`, the kind, `last_descendant` and the initial transition. */
template <typename Parent, typename Last, typename Initial>
constexpr sce_state_row_t SCE_STATE_ROW(Parent parent, sce_state_kind_t kind, Last last_descendant, Initial initial) {
    return {sce_u16(parent), sce_u16(last_descendant), sce_u16((sce_u32(kind) << 14U) | sce_u32(initial))};
}

/** A history row; `deep` is 0 or 1. */
template <typename Parent, typename Default, typename Deep>
constexpr sce_history_row_t SCE_HISTORY_ROW(Parent parent, Default default_transition, Deep deep) {
    return {sce_u16(sce_u32(parent) | (sce_u32(deep) << 15U)), sce_u16(default_transition)};
}

/** A transition row; `internal` and `has_content` are 0 or 1. */
template <typename Source, typename Targets, typename Internal, typename Content>
constexpr sce_transition_row_t SCE_TRANSITION_ROW(Source source, Targets targets, Internal internal,
                                                  Content has_content) {
    return {sce_u16(sce_u32(source) | (sce_u32(internal) << 15U) | (sce_u32(has_content) << 14U)), sce_u16(targets)};
}

/** A target that names a state. */
template <typename Id> constexpr sce_target_t SCE_TARGET_STATE(Id state) {
    return sce_u16(state);
}

/** A target that names a `<history>`. */
template <typename Id> constexpr sce_target_t SCE_TARGET_HISTORY(Id history) {
    return sce_u16(sce_u32(history) | 0x8000U);
}

/** A row's targets when they are the list at `position` of the pool. */
template <typename Position> constexpr sce_target_t SCE_TARGET_LIST(Position position) {
    return sce_u16(sce_u32(position) | 0x4000U);
}

/** The first entry of a list in the pool: how many targets follow it. */
template <typename Count> constexpr sce_target_t SCE_TARGET_COUNT(Count count) {
    return sce_u16(count);
}

/** One state of an entry path (docs/adr/0125); `by_default` is 0 or 1. */
template <typename Id, typename Default> constexpr uint16_t SCE_ENTRY_STEP(Id state, Default by_default) {
    return sce_u16(sce_u32(state) | (sce_u32(by_default) << 15U));
}
#endif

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
SCE_ENGINE_HELPER sce_state_id_t sce_tables_parent(const sce_document_tables_t *tables, sce_state_id_t state) {
    return tables->states[state].parent;
}

/** The largest id of `state`'s subtree, its own when it has no child states. */
SCE_ENGINE_HELPER sce_state_id_t sce_tables_last_descendant(const sce_document_tables_t *tables, sce_state_id_t state) {
    return tables->states[state].last_descendant;
}

/** What kind of state `state` is. */
SCE_ENGINE_HELPER sce_state_kind_t sce_tables_kind(const sce_document_tables_t *tables, sce_state_id_t state) {
    const uint32_t bits = sce_u32(tables->states[state].kind_initial) >> 14u;
#ifdef __cplusplus
    return static_cast<sce_state_kind_t>(bits);
#else
    return (sce_state_kind_t)bits;
#endif
}

/** A compound state's initial transition; `SCE_ENGINE_ABSENT` for every other state. */
SCE_ENGINE_HELPER sce_transition_id_t sce_tables_initial(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_u16(sce_u32(tables->states[state].kind_initial) & sce_u32(SCE_ENGINE_ID_BITS));
}

/** Appendix D's isCompoundState: a `<state>` with child states, which a `<parallel>` is not. */
SCE_ENGINE_HELPER bool sce_tables_is_compound(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_tables_kind(tables, state) == SCE_STATE_KIND_COMPOUND;
}

/** Whether `state` is a `<parallel>`. */
SCE_ENGINE_HELPER bool sce_tables_is_parallel(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_tables_kind(tables, state) == SCE_STATE_KIND_PARALLEL;
}

/** Whether `state` is a `<final>`. */
SCE_ENGINE_HELPER bool sce_tables_is_final(const sce_document_tables_t *tables, sce_state_id_t state) {
    return sce_tables_kind(tables, state) == SCE_STATE_KIND_FINAL;
}

/** Appendix D's isAtomicState: no child states, which a `<final>` never has. */
SCE_ENGINE_HELPER bool sce_tables_is_atomic(const sce_document_tables_t *tables, sce_state_id_t state) {
    const sce_state_kind_t kind = sce_tables_kind(tables, state);
    return (kind == SCE_STATE_KIND_ATOMIC) || (kind == SCE_STATE_KIND_FINAL);
}

/** Appendix D's isDescendant: whether `state` lies strictly below `ancestor`, two comparisons. */
SCE_ENGINE_HELPER bool sce_tables_is_descendant(const sce_document_tables_t *tables, sce_state_id_t state,
                                                sce_state_id_t ancestor) {
    return (sce_u32(ancestor) < sce_u32(state)) &&
           (sce_u32(state) <= sce_u32(tables->states[ancestor].last_descendant));
}

/** The state a `<history>` is declared in. */
SCE_ENGINE_HELPER sce_state_id_t sce_tables_history_parent(const sce_document_tables_t *tables,
                                                           sce_history_id_t history) {
    return sce_u16(sce_u32(tables->histories[history].deep_parent) & sce_u32(SCE_ENGINE_ID_BITS));
}

/** Whether a `<history>` is `type="deep"`. */
SCE_ENGINE_HELPER bool sce_tables_history_deep(const sce_document_tables_t *tables, sce_history_id_t history) {
    return (sce_u32(tables->histories[history].deep_parent) & sce_u32(SCE_ENGINE_DEEP_BIT)) != 0u;
}

/** A `<history>`'s default transition. */
SCE_ENGINE_HELPER sce_transition_id_t sce_tables_history_default(const sce_document_tables_t *tables,
                                                                 sce_history_id_t history) {
    return tables->histories[history].default_transition;
}

/** A transition's source; `SCE_ENGINE_ABSENT` for the document's initial transition. */
SCE_ENGINE_HELPER sce_state_id_t sce_tables_source(const sce_document_tables_t *tables,
                                                   sce_transition_id_t transition) {
    return sce_u16(sce_u32(tables->transitions[transition].flags_source) & sce_u32(SCE_ENGINE_ID_BITS));
}

/** Whether a transition is `type="internal"`, as the analyser left it. */
SCE_ENGINE_HELPER bool sce_tables_is_internal(const sce_document_tables_t *tables, sce_transition_id_t transition) {
    return (sce_u32(tables->transitions[transition].flags_source) & sce_u32(SCE_ENGINE_INTERNAL_BIT)) != 0u;
}

/** Whether a transition has executable content. */
SCE_ENGINE_HELPER bool sce_tables_has_content(const sce_document_tables_t *tables, sce_transition_id_t transition) {
    return (sce_u32(tables->transitions[transition].flags_source) & sce_u32(SCE_ENGINE_CONTENT_BIT)) != 0u;
}

/** Whether a target names a `<history>`. */
SCE_ENGINE_HELPER bool sce_target_is_history(sce_target_t target) {
    return (sce_u32(target) & sce_u32(SCE_ENGINE_HISTORY_BIT)) != 0u;
}

/** The state or the `<history>` a target names. */
SCE_ENGINE_HELPER uint16_t sce_target_id(sce_target_t target) {
    return sce_u16(sce_u32(target) & sce_u32(SCE_ENGINE_ID_BITS));
}

/**
 * A transition's targets as written, with how many there are in `*count`:
 * the row's own target, none, or its list in the pool after the list's length.
 */
SCE_ENGINE_HELPER const sce_target_t *sce_tables_targets(const sce_document_tables_t *tables,
                                                         sce_transition_id_t transition, uint16_t *count) {
    const sce_target_t *const own = &tables->transitions[transition].targets;
    if ((sce_u32(*own) & sce_u32(SCE_ENGINE_LIST_BIT)) == 0u) {
        *count = sce_u16(1u);
        return own;
    }
    const uint32_t position = sce_u32(*own) & sce_u32(SCE_ENGINE_ID_BITS);
    if (position == SCE_ENGINE_ABSENT_VALUE) {
        *count = sce_u16(0u);
        return own;
    }
    *count = tables->targets[position];
    return &tables->targets[position + 1u];
}

/** The state of an entry step. */
SCE_ENGINE_HELPER sce_state_id_t sce_entry_step_state(uint16_t step) {
    return sce_u16(sce_u32(step) & sce_u32(SCE_ENGINE_ID_BITS));
}

/** Whether an entry step's state is entered by default. */
SCE_ENGINE_HELPER bool sce_entry_step_by_default(uint16_t step) {
    return (sce_u32(step) & sce_u32(SCE_ENGINE_DEFAULT_ENTRY_BIT)) != 0u;
}

/**
 * A transition's entry path (docs/adr/0125), with how many states it enters
 * in `*count`: none for a transition with no target, and for every
 * transition of tables whose walk reads no rows.
 */
SCE_ENGINE_HELPER const uint16_t *sce_tables_entry_path(const sce_document_tables_t *tables,
                                                        sce_transition_id_t transition, uint16_t *count) {
    *count = sce_u16(0u);
    if (tables->entry_rows == SCE_ENGINE_NULL) {
        return SCE_ENGINE_NULL;
    }
    const uint32_t position = sce_u32(tables->entry_rows[transition]);
    if (position == SCE_ENGINE_ABSENT_VALUE) {
        return SCE_ENGINE_NULL;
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
SCE_ENGINE_HELPER uint16_t sce_tables_position_in_source(const sce_document_tables_t *tables,
                                                         sce_transition_id_t transition, sce_state_id_t *source) {
    const sce_state_id_t own = sce_tables_source(tables, transition);
    uint32_t first = sce_u32(transition);
    while ((first > 0u) && (sce_u32(sce_tables_source(tables, sce_u16(first - 1u))) == sce_u32(own))) {
        first = first - 1u;
    }
    *source = own;
    return sce_u16(sce_u32(transition) - first);
}

SCE_ENGINE_END

#endif /* SCE_ENGINE_TABLES_H */

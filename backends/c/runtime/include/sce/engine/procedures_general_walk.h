/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The general walk (docs/adr/0224, sce/engine/procedures.h; the Rust
 * runtime's `GENERAL_WALK`): Appendix D's selection over every atomic state of
 * the configuration, and its exitStates and enterStates, which compute the
 * sets from the tree, the configuration and the histories' records, for any
 * document. With them the procedures both of its sets ask: the effective
 * targets of a list of targets, a transition's domain and its exit set, and
 * what the `<history>` and `<parallel>` procedures share with it: the sets
 * read upward and the walk stack.
 *
 * A `<history>` or a `<parallel>` is reached only through the tables'
 * `history` and `parallel` procedures, so this part names neither of their
 * parts.
 */

#ifndef SCE_ENGINE_PROCEDURES_GENERAL_WALK_H
#define SCE_ENGINE_PROCEDURES_GENERAL_WALK_H

#include <sce/engine/procedures.h>

SCE_ENGINE_BEGIN

/* ── The sets read upward, and the walk stack ───────────────────────── */

/* What the general walk reads and the procedures it reaches share with it:
   the sets of states read in ascending order, and the walk stack the
   `<history>` and `<parallel>` procedures push onto too. The row walk reads
   a set only downward (sce_set_last_to, the microstep's) and keeps no stack, so
   the image of a machine it serves links none of these. */

/* The lowest set bit of a word that has one. */
SCE_ENGINE_LOCAL uint32_t lowest_bit(sce_state_word_t word) {
#if defined(__GNUC__) || defined(__clang__)
    return SCE_ENGINE_CAST(uint32_t, __builtin_ctz(word));
#else
    uint32_t bit = 0u;
    while ((word & 1u) == 0u) {
        word >>= 1;
        ++bit;
    }
    return bit;
#endif
}

SCE_ENGINE_PROC sce_state_id_t sce_set_first_from(const sce_state_word_t *set, uint16_t words, uint32_t from) {
    uint32_t index = from / 32u;
    if (index >= SCE_ENGINE_CAST(uint32_t, words)) {
        return SCE_ENGINE_ABSENT;
    }
    /* The bits at and above `from` of its word, then each word after it whole. */
    sce_state_word_t word = set[index] & ~((SCE_ENGINE_CAST(sce_state_word_t, 1u) << (from % 32u)) - 1u);
    for (;;) {
        if (word != 0u) {
            return SCE_ENGINE_CAST(sce_state_id_t, index * 32u + lowest_bit(word));
        }
        ++index;
        if (index >= SCE_ENGINE_CAST(uint32_t, words)) {
            return SCE_ENGINE_ABSENT;
        }
        word = set[index];
    }
}

SCE_ENGINE_PROC bool sce_set_meets(const sce_state_word_t *set, uint16_t words, uint32_t first, uint32_t last) {
    if (first > last) {
        return false;
    }
    const sce_state_id_t found = sce_set_first_from(set, words, first);
    return found != SCE_ENGINE_ABSENT && SCE_ENGINE_CAST(uint32_t, found) <= last;
}

SCE_ENGINE_PROC void sce_walk_push(sce_walk_stack_t *stack, sce_walk_step_t step) {
    if (stack->len >= stack->capacity) {
        sce_engine_fault();
    }
    stack->slots[stack->len] = step;
    stack->len = SCE_ENGINE_CAST(uint16_t, stack->len + 1u);
}

/* ── Selection ────────────────────────────────────────────────────── */

/* Whether the selection rows say `event` enables the written `transition`. */
SCE_ENGINE_LOCAL bool enables(const sce_selection_rows_t *selection, sce_transition_id_t transition,
                              sce_event_id_t event) {
    const uint16_t position = selection->triggers[transition];
    if (position == SCE_ENGINE_ABSENT) {
        return false;
    }
    const uint16_t count = selection->trigger_events[position];
    for (uint16_t i = 1u; i <= count; ++i) {
        if (selection->trigger_events[position + i] == event) {
            return true;
        }
    }
    return false;
}

/* The part of selectTransitions one state answers: the first of its written
   transitions, in the order they are written, that `event` enables and
   whose guard holds (docs/adr/0127). A guard runs only for a transition the
   event enables. Tables without selection rows ask the machine. */
SCE_ENGINE_LOCAL sce_transition_id_t first_enabled(const sce_document_tables_t *tables, sce_state_id_t state,
                                                   sce_event_id_t event, sce_behaviour_t *behaviour) {
    const sce_selection_rows_t *const selection = tables->selection;
    if (selection == SCE_ENGINE_NULL) {
        if (behaviour->ops->first_enabled_transition == SCE_ENGINE_NULL) {
            sce_engine_fault();
        }
        return behaviour->ops->first_enabled_transition(behaviour->machine, state, event);
    }
    const uint16_t end = selection->first_written[SCE_ENGINE_CAST(uint32_t, state) + 1u];
    for (uint16_t transition = selection->first_written[state]; transition < end; ++transition) {
        if (enables(selection, transition, event) && sce_engine_guard_holds(behaviour, transition)) {
            return transition;
        }
    }
    return SCE_ENGINE_ABSENT;
}

SCE_ENGINE_LOCAL void select_transitions_on_tree(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                                 sce_event_id_t event, sce_transition_list_t *enabled,
                                                 const sce_workspace_t *workspace) {
    const sce_state_word_t *const configuration = behaviour->store.configuration;
    const uint16_t words = behaviour->store.words;
    enabled->count = 0u;
    /* The atomic states of the configuration in document order, which is the
       order of the ids: each is looked up again after the guards of the one
       before have run. */
    uint32_t from = 0u;
    for (;;) {
        sce_state_id_t atomic = sce_set_first_from(configuration, words, from);
        while (atomic != SCE_ENGINE_ABSENT && !sce_tables_is_atomic(tables, atomic)) {
            atomic = sce_set_first_from(configuration, words, SCE_ENGINE_CAST(uint32_t, atomic) + 1u);
        }
        if (atomic == SCE_ENGINE_ABSENT) {
            break;
        }
        from = SCE_ENGINE_CAST(uint32_t, atomic) + 1u;
        /* Appendix D's selectTransitions: the atomic state first, then its proper
           ancestors, and the first enabled transition in document order ends
           the walk for this atomic state. The set is ordered and a set: two
           atomic states under one ancestor both reach its transition, and it
           is taken once. */
        sce_state_id_t state = atomic;
        while (state != SCE_ENGINE_ABSENT) {
            const sce_transition_id_t found = first_enabled(tables, state, event, behaviour);
            if (found != SCE_ENGINE_ABSENT) {
                sce_engine_add_once(enabled, found);
                break;
            }
            state = sce_tables_parent(tables, state);
        }
    }
    /* Without a <parallel> a configuration has one atomic state, so the walk
       enabled one transition at most and nothing conflicts. */
    if (tables->parallel != SCE_ENGINE_NULL) {
        tables->parallel->remove_conflicting(tables, &behaviour->store, enabled, workspace);
    }
}

/* ── Domains and exit sets ────────────────────────────────────────── */

/* Appendix D's getEffectiveTargetStates over a list of targets, into
   `effective`: the states the list stands for, each history dereferenced to
   what it recorded or to its default. The first of them the list names. */
SCE_ENGINE_LOCAL sce_state_id_t effective_target_states(const sce_document_tables_t *tables,
                                                        const sce_run_store_t *store, const sce_target_t *targets,
                                                        uint16_t count, sce_state_word_t *effective,
                                                        const sce_workspace_t *workspace) {
    sce_set_clear(effective, store->words);
    sce_state_id_t first = SCE_ENGINE_ABSENT;
    for (uint16_t i = 0u; i < count; ++i) {
        sce_state_id_t added;
        if (sce_target_is_history(targets[i])) {
            if (tables->history == SCE_ENGINE_NULL) {
                sce_engine_fault();
            }
            added = tables->history->effective(tables, store, sce_target_id(targets[i]), effective, workspace);
        } else {
            added = sce_target_id(targets[i]);
            (void)sce_set_insert(effective, added);
        }
        if (first == SCE_ENGINE_ABSENT) {
            first = added;
        }
    }
    return first;
}

/* Appendix D's findLCCA over the head and every state from `first` to
   `last`: the first proper ancestor of `head` that is a compound state and
   holds them; `SCE_ENGINE_ABSENT` for the <scxml> element. */
SCE_ENGINE_LOCAL sce_state_id_t find_lcca(const sce_document_tables_t *tables, sce_state_id_t head,
                                          sce_state_id_t first, sce_state_id_t last) {
    sce_state_id_t current = head;
    for (;;) {
        const sce_state_id_t ancestor = sce_tables_parent(tables, current);
        if (ancestor == SCE_ENGINE_ABSENT) {
            return SCE_ENGINE_ABSENT;
        }
        /* Appendix D's findLCCA: a <parallel> is never a domain. */
        if (sce_tables_is_compound(tables, ancestor) && sce_tables_is_descendant(tables, first, ancestor) &&
            sce_tables_is_descendant(tables, last, ancestor)) {
            return ancestor;
        }
        current = ancestor;
    }
}

/* Appendix D's getTransitionDomain, over a transition's effective targets;
   `SCE_ENGINE_ABSENT` for the <scxml> element. */
SCE_ENGINE_LOCAL sce_state_id_t transition_domain(const sce_document_tables_t *tables, sce_state_id_t source,
                                                  const sce_state_word_t *effective, uint16_t words, bool is_internal) {
    if (source == SCE_ENGINE_ABSENT) {
        return SCE_ENGINE_ABSENT;
    }
    const sce_state_id_t first = sce_set_first_from(effective, words, 0u);
    const sce_state_id_t last = sce_set_last_to(effective, words, SCE_SET_END);
    if (first == SCE_ENGINE_ABSENT) {
        return SCE_ENGINE_ABSENT;
    }
    /* Appendix D's getTransitionDomain: an internal transition whose targets all
       lie below a compound source has the source as its domain. */
    if (is_internal && sce_tables_is_compound(tables, source) && sce_tables_is_descendant(tables, first, source) &&
        sce_tables_is_descendant(tables, last, source)) {
        return source;
    }
    return find_lcca(tables, source, first, last);
}

SCE_ENGINE_PROC uint16_t sce_engine_compute_exit_set(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                                     sce_transition_id_t transition, sce_state_word_t *effective,
                                                     const sce_workspace_t *workspace) {
    uint16_t count;
    const sce_target_t *const targets = sce_tables_targets(tables, transition, &count);
    /* Appendix D's computeExitSet: a transition without targets exits nothing,
       and can never be preempted. */
    if (count == 0u) {
        return SCE_EXIT_NOTHING;
    }
    (void)effective_target_states(tables, store, targets, count, effective, workspace);
    const sce_state_id_t domain = transition_domain(tables, sce_tables_source(tables, transition), effective,
                                                    store->words, sce_tables_is_internal(tables, transition));
    if (domain == SCE_ENGINE_ABSENT) {
        return SCE_ENGINE_CAST(uint16_t, SCE_EXIT_ALL);
    }
    return domain;
}

SCE_ENGINE_PROC bool sce_engine_scopes_meet(const sce_document_tables_t *tables, uint16_t one, uint16_t other,
                                            const sce_state_word_t *configuration, uint16_t words) {
    if (one == SCE_EXIT_NOTHING || other == SCE_EXIT_NOTHING) {
        return false;
    }
    if (one == SCE_EXIT_ALL && other == SCE_EXIT_ALL) {
        return sce_set_first_from(configuration, words, 0u) != SCE_ENGINE_ABSENT;
    }
    /* Two subtrees of one tree are nested or apart, so the states both scopes
       exit are those the narrower one exits, or none. */
    sce_state_id_t domain;
    if (one == SCE_EXIT_ALL) {
        domain = other;
    } else if (other == SCE_EXIT_ALL) {
        domain = one;
    } else if (one == other || sce_tables_is_descendant(tables, other, one)) {
        domain = other;
    } else if (sce_tables_is_descendant(tables, one, other)) {
        domain = one;
    } else {
        return false;
    }
    return sce_set_meets(configuration, words, SCE_ENGINE_CAST(uint32_t, domain) + 1u,
                         SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, domain)));
}

/* ── exitStates ───────────────────────────────────────────────────── */

/* Appendix D's computeExitSet over the microstep's transitions, read off the
   configuration into `states_to_exit`. */
SCE_ENGINE_LOCAL void compute_states_to_exit(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                             const sce_transition_id_t *transitions, uint16_t count,
                                             sce_state_word_t *states_to_exit, sce_state_word_t *effective,
                                             const sce_workspace_t *workspace) {
    const uint16_t words = store->words;
    sce_set_clear(states_to_exit, words);
    for (uint16_t i = 0u; i < count; ++i) {
        const uint16_t scope = sce_engine_compute_exit_set(tables, store, transitions[i], effective, workspace);
        if (scope == SCE_EXIT_NOTHING) {
            continue;
        }
        if (scope == SCE_EXIT_ALL) {
            sce_set_copy(states_to_exit, store->configuration, words);
            continue;
        }
        const uint32_t last = SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, scope));
        sce_state_id_t state = sce_set_first_from(store->configuration, words, SCE_ENGINE_CAST(uint32_t, scope) + 1u);
        while (state != SCE_ENGINE_ABSENT && SCE_ENGINE_CAST(uint32_t, state) <= last) {
            (void)sce_set_insert(states_to_exit, state);
            state = sce_set_first_from(store->configuration, words, SCE_ENGINE_CAST(uint32_t, state) + 1u);
        }
    }
}

SCE_ENGINE_LOCAL void exit_states(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                  const sce_transition_id_t *transitions, uint16_t count,
                                  const sce_workspace_t *workspace) {
    const uint16_t words = behaviour->store.words;
    sce_state_word_t *const states_to_exit = workspace->sets;
    compute_states_to_exit(tables, &behaviour->store, transitions, count, states_to_exit, workspace->sets + words,
                           workspace);
    /* Appendix D's exitStates: every history of every state exited is recorded
       from the configuration as it stood before the first exit. */
    if (tables->history != SCE_ENGINE_NULL) {
        tables->history->record(tables, &behaviour->store, states_to_exit);
    }
    /* Appendix D's exitStates exits the set in exit order, which is descending
       order. */
    sce_state_id_t state = sce_set_last_to(states_to_exit, words, SCE_SET_END);
    while (state != SCE_ENGINE_ABSENT) {
        sce_engine_exit_one(behaviour, state);
        if (state == 0u) {
            break;
        }
        state = sce_set_last_to(states_to_exit, words, SCE_ENGINE_CAST(uint32_t, state) - 1u);
    }
}

/* ── The entry set ────────────────────────────────────────────────── */

/* The target of a list at `cursor`, with the cursor of the one after it;
   false once the list has ended. A list of targets is read by position; what
   a <history> recorded is a set, read in document order from the state the
   cursor names. */
SCE_ENGINE_LOCAL bool listed_target(const sce_document_tables_t *tables, const sce_run_store_t *store, uint8_t source,
                                    uint16_t id, uint16_t cursor, sce_target_t *target, uint16_t *next) {
    sce_transition_id_t transition;
    if (source == SCE_LISTED_RECORDED) {
        const sce_state_id_t state = tables->history->recorded_from(store, id, cursor);
        if (state == SCE_ENGINE_ABSENT) {
            return false;
        }
        *target = SCE_TARGET_STATE(state);
        *next = SCE_ENGINE_CAST(uint16_t, state + 1u);
        return true;
    }
    if (source == SCE_LISTED_INITIAL) {
        transition = sce_tables_initial(tables, id);
        if (transition == SCE_ENGINE_ABSENT) {
            return false;
        }
    } else {
        transition = sce_tables_history_default(tables, id);
    }
    uint16_t count;
    const sce_target_t *const targets = sce_tables_targets(tables, transition, &count);
    if (cursor >= count) {
        return false;
    }
    *target = targets[cursor];
    *next = SCE_ENGINE_CAST(uint16_t, cursor + 1u);
    return true;
}

/* The state the ancestors of a list's targets are entered up to, not
   including it: the compound state for its initial targets, the history's
   parent for a history's. */
SCE_ENGINE_LOCAL sce_state_id_t listed_stop(const sce_document_tables_t *tables, uint8_t source, uint16_t id) {
    return source == SCE_LISTED_INITIAL ? id : sce_tables_history_parent(tables, id);
}

/* Appendix D's getProperAncestors, as far as the walk up needs it: the first
   ancestor of `target` below `stop` (`SCE_ENGINE_ABSENT`: the <scxml>
   element), or none when `stop` is not above it. */
SCE_ENGINE_LOCAL sce_state_id_t first_proper_ancestor(const sce_document_tables_t *tables, sce_target_t target,
                                                      sce_state_id_t stop) {
    const sce_state_id_t first = sce_target_is_history(target)
                                     ? sce_tables_history_parent(tables, sce_target_id(target))
                                     : sce_tables_parent(tables, sce_target_id(target));
    if (first == SCE_ENGINE_ABSENT) {
        return SCE_ENGINE_ABSENT;
    }
    if (stop == SCE_ENGINE_ABSENT || sce_tables_is_descendant(tables, first, stop)) {
        return first;
    }
    return SCE_ENGINE_ABSENT;
}

/* The entry-set procedures run from `first` to the end over the walk stack:
   Appendix D's addDescendantStatesToEnter, addAncestorStatesToEnter and the
   region defaults they share, as one recursion walked over a stack. Each call
   it would make is a step put on the stack above the step that resumes after
   it, so the steps run in exactly the order the calls would have. */
SCE_ENGINE_LOCAL void walk_entry(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                 sce_walk_step_t first, sce_entry_set_t *entry, const sce_workspace_t *workspace) {
    sce_walk_stack_t stack = sce_walk_stack(workspace);
    sce_walk_push(&stack, first);
    sce_walk_step_t step;
    while (sce_walk_pop(&stack, &step)) {
        bool resumes = false;
        bool calls = false;
        sce_walk_step_t resume = step;
        sce_walk_step_t call = step;
        switch (step.kind) {
        case SCE_WALK_DESCENDANTS: {
            const sce_target_t target = step.a;
            if (sce_target_is_history(target)) {
                /* Section 3.10: a transition to a history behaves as one to
                   the configuration it stored, or to its default. */
                const uint8_t source = tables->history->descend(tables, store, sce_target_id(target), entry);
                call = sce_walk_step(SCE_WALK_LISTED, sce_target_id(target), 0u, source);
                calls = true;
                break;
            }
            const sce_state_id_t state = sce_target_id(target);
            (void)sce_set_insert(entry->states_to_enter, state);
            switch (sce_tables_kind(tables, state)) {
            case SCE_STATE_KIND_COMPOUND:
                /* Appendix D's addDescendantStatesToEnter: a compound state
                   entered as a target is entered by default, into its default
                   initial state (section 3.3.2), the one condition under which
                   its initial content runs. */
                (void)sce_set_insert(entry->states_for_default_entry, state);
                call = sce_walk_step(SCE_WALK_LISTED, state, 0u, SCE_ENGINE_CAST(uint8_t, SCE_LISTED_INITIAL));
                calls = true;
                break;
            case SCE_STATE_KIND_PARALLEL:
                call = sce_walk_step(SCE_WALK_REGIONS, state, SCE_ENGINE_CAST(uint16_t, state + 1u), 0u);
                calls = true;
                break;
            case SCE_STATE_KIND_ATOMIC:
            case SCE_STATE_KIND_FINAL:
            default:
                break;
            }
            break;
        }
        case SCE_WALK_LISTED: {
            const uint8_t source = SCE_ENGINE_CAST(uint8_t, step.flags &SCE_LISTED_SOURCE_BITS);
            const bool ancestors = (step.flags & SCE_LISTED_ANCESTORS_BIT) != 0u;
            sce_target_t target;
            uint16_t next;
            if (listed_target(tables, store, source, step.a, step.b, &target, &next)) {
                /* The rest of the list resumes once this target is done. */
                resume = sce_walk_step(SCE_WALK_LISTED, step.a, next, step.flags);
                resumes = true;
                call = ancestors ? sce_walk_step(SCE_WALK_ANCESTORS, target, listed_stop(tables, source, step.a), 0u)
                                 : sce_walk_step(SCE_WALK_DESCENDANTS, target, 0u, 0u);
                calls = true;
            } else if (!ancestors) {
                /* Every descendant is in; now the ancestors of each. */
                call = sce_walk_step(SCE_WALK_LISTED, step.a, 0u,
                                     SCE_ENGINE_CAST(uint8_t, step.flags | SCE_LISTED_ANCESTORS_BIT));
                calls = true;
            }
            break;
        }
        case SCE_WALK_ANCESTORS: {
            const sce_state_id_t from = first_proper_ancestor(tables, step.a, step.b);
            if (from != SCE_ENGINE_ABSENT) {
                call = sce_walk_step(SCE_WALK_ANCESTORS_FROM, from, step.b, 0u);
                calls = true;
            }
            break;
        }
        case SCE_WALK_ANCESTORS_FROM: {
            const sce_state_id_t from = step.a;
            /* docs/adr/0191, D2: an active state is no state to enter, nor a
               <parallel> whose regions to fill again, and every ancestor of
               an active state is active, so the walk up ends at the first. */
            if (sce_set_contains(store->configuration, from)) {
                break;
            }
            /* Appendix D's addAncestorStatesToEnter: an ancestor is entered
               without its default initial state; a <parallel> still gives
               its other regions their defaults. */
            (void)sce_set_insert(entry->states_to_enter, from);
            const sce_state_id_t parent = sce_tables_parent(tables, from);
            if (parent != SCE_ENGINE_ABSENT && parent != step.b) {
                resume = sce_walk_step(SCE_WALK_ANCESTORS_FROM, parent, step.b, 0u);
                resumes = true;
            }
            if (sce_tables_is_parallel(tables, from)) {
                /* Above the step that resumes the walk up, so the regions are
                   done before the next ancestor is entered. */
                call = sce_walk_step(SCE_WALK_REGIONS, from, SCE_ENGINE_CAST(uint16_t, from + 1u), 0u);
                calls = true;
            }
            break;
        }
        case SCE_WALK_REGIONS:
            if (tables->parallel == SCE_ENGINE_NULL) {
                sce_engine_fault();
            }
            tables->parallel->regions(tables, step.a, step.b, &stack, entry->states_to_enter);
            break;
        default:
            /* The walk puts down steps of its own kind only. */
            sce_engine_fault();
        }
        if (resumes) {
            sce_walk_push(&stack, resume);
        }
        if (calls) {
            sce_walk_push(&stack, call);
        }
    }
}

/* One transition's part of Appendix D's computeEntrySet. */
SCE_ENGINE_LOCAL void add_transition_to_entry_set(const sce_document_tables_t *tables, const sce_run_store_t *store,
                                                  sce_transition_id_t transition, sce_entry_set_t *entry,
                                                  const sce_workspace_t *workspace) {
    uint16_t count;
    const sce_target_t *const targets = sce_tables_targets(tables, transition, &count);
    /* Appendix D's computeEntrySet: first every target with its default
       descendants, then the ancestors that are not active. */
    for (uint16_t i = 0u; i < count; ++i) {
        walk_entry(tables, store, sce_walk_step(SCE_WALK_DESCENDANTS, targets[i], 0u, 0u), entry, workspace);
    }
    const sce_state_id_t first = effective_target_states(tables, store, targets, count, entry->effective, workspace);
    if (first == SCE_ENGINE_ABSENT) {
        return;
    }
    entry->last_target = first;
    /* docs/adr/0191, D2: the ancestors not active, up to the <scxml>
       element, walked from each effective target in document order. */
    sce_state_id_t state = sce_set_first_from(entry->effective, store->words, 0u);
    while (state != SCE_ENGINE_ABSENT) {
        walk_entry(tables, store, sce_walk_step(SCE_WALK_ANCESTORS, SCE_TARGET_STATE(state), SCE_ENGINE_ABSENT, 0u),
                   entry, workspace);
        state = sce_set_first_from(entry->effective, store->words, SCE_ENGINE_CAST(uint32_t, state) + 1u);
    }
}

/* The history whose default content runs after `state` is entered, if any. */
SCE_ENGINE_LOCAL sce_history_id_t default_history_content_of(const sce_entry_set_t *entry, sce_state_id_t state) {
    for (uint16_t i = 0u; i < entry->default_history_count; ++i) {
        if (entry->default_history_content[i].parent == state) {
            return entry->default_history_content[i].history;
        }
    }
    return SCE_ENGINE_ABSENT;
}

/* The atomic state the last targeted transition brought the machine into:
   `target`, then down through the configuration, the first active child of
   each state in document order. */
SCE_ENGINE_LOCAL sce_state_id_t current_state(const sce_document_tables_t *tables,
                                              const sce_state_word_t *configuration, sce_state_id_t target) {
    sce_state_id_t current = target;
    while (!sce_tables_is_atomic(tables, current)) {
        const uint32_t last = SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, current));
        uint32_t child = SCE_ENGINE_CAST(uint32_t, current) + 1u;
        sce_state_id_t found = SCE_ENGINE_ABSENT;
        while (child <= last) {
            if (sce_set_contains(configuration, SCE_ENGINE_CAST(sce_state_id_t, child))) {
                found = SCE_ENGINE_CAST(sce_state_id_t, child);
                break;
            }
            child =
                SCE_ENGINE_CAST(uint32_t, sce_tables_last_descendant(tables, SCE_ENGINE_CAST(sce_state_id_t, child))) +
                1u;
        }
        if (found == SCE_ENGINE_ABSENT) {
            break;
        }
        current = found;
    }
    return current;
}

SCE_ENGINE_LOCAL sce_entered_t enter_states(const sce_document_tables_t *tables, sce_behaviour_t *behaviour,
                                            const sce_transition_id_t *transitions, uint16_t count,
                                            const sce_workspace_t *workspace) {
    const uint16_t words = behaviour->store.words;
    sce_entry_set_t entry;
    entry.states_to_enter = workspace->sets;
    entry.states_for_default_entry = workspace->sets + words;
    entry.effective = workspace->sets + 2u * SCE_ENGINE_CAST(uint32_t, words);
    entry.default_history_content = workspace->history_defaults;
    entry.default_history_count = 0u;
    entry.default_history_capacity = workspace->history_defaults_capacity;
    entry.last_target = SCE_ENGINE_ABSENT;
    sce_set_clear(entry.states_to_enter, words);
    sce_set_clear(entry.states_for_default_entry, words);
    /* Appendix D's computeEntrySet, as docs/adr/0191 amends it. */
    for (uint16_t i = 0u; i < count; ++i) {
        add_transition_to_entry_set(tables, &behaviour->store, transitions[i], &entry, workspace);
    }
    sce_entered_t entered;
    entered.states = 0u;
    entered.current = SCE_ENGINE_ABSENT;
    entered.ended_in = SCE_ENGINE_ABSENT;
    /* Appendix D's enterStates: the set entered in entry order, which is document
       order, so ascending order; each state's onentry, its initial content
       when it is entered by default, then a history's default content owed to
       it. */
    sce_state_id_t state = sce_set_first_from(entry.states_to_enter, words, 0u);
    while (state != SCE_ENGINE_ABSENT) {
        const bool is_default_entry = sce_set_contains(entry.states_for_default_entry, state);
        const sce_state_id_t end = sce_engine_enter_one(tables, behaviour, state, is_default_entry);
        if (end != SCE_ENGINE_ABSENT) {
            entered.ended_in = end;
        }
        const sce_history_id_t history = default_history_content_of(&entry, state);
        if (history != SCE_ENGINE_ABSENT) {
            behaviour->ops->execute_history_default_content(behaviour->machine, history);
        }
        entered.states = SCE_ENGINE_CAST(uint16_t, entered.states + 1u);
        state = sce_set_first_from(entry.states_to_enter, words, SCE_ENGINE_CAST(uint32_t, state) + 1u);
    }
    if (entered.states != 0u && entry.last_target != SCE_ENGINE_ABSENT) {
        entered.current = current_state(tables, behaviour->store.configuration, entry.last_target);
    }
    return entered;
}

SCE_ENGINE_TABLE sce_walk_procedures_t sce_engine_general_walk = {
    select_transitions_on_tree,
    exit_states,
    enter_states,
};
SCE_ENGINE_END

#endif /* SCE_ENGINE_PROCEDURES_GENERAL_WALK_H */

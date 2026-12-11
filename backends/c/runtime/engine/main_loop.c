/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * Appendix D's mainEventLoop, with the start and the stop of a run, once for
 * every machine of a program (docs/adr/0224, sce/engine/loop.h): the control
 * of the loop, its two budgets and the order of every step of it. What a
 * machine is beyond them is a hook of its `sce_loop_t`.
 *
 * The loop alternates selectEventlessTransitions and the internal queue, so an
 * eventless transition whose guard reads the event being processed (test329's
 * `Var2 == _event`, where `_event` is bound again at every dequeue) is selected
 * before the next event replaces it; the eventless pass after each event runs
 * to its own quiescence, and the events it raises fold back into the drain.
 */

#include "engine_internal.h"

uint32_t sce_engine_external_budget(const sce_loop_layout_t *layout, const void *machine) {
    const uint32_t chosen = *(const uint32_t *)(const void *)((const unsigned char *)machine + layout->external_budget);
    return chosen != 0u ? chosen : layout->default_external_budget;
}

void sce_loop_tell_completion(const sce_loop_t *loop, void *machine) {
    if (!sce_loop_ended(loop, machine)) {
        return;
    }
    const sce_loop_completion_fn callback =
        *(const sce_loop_completion_fn *)sce_loop_member(machine, loop->layout->completion);
    if (callback != NULL) {
        callback(*(void *const *)sce_loop_member(machine, loop->layout->completion_context));
    }
}

/*
 * The eventless branch: take eventless transitions until nothing is enabled by
 * NULL or the run entered a top-level <final>.
 *
 * The specification says the chain ends in a configuration where nothing is
 * enabled by NULL, and its Principles and Constraints say that chain need not
 * exist ("A macrostep may not [terminate] ... This is currently allowed"). The
 * microstep budget is where this engine declines that: it counts microsteps
 * TAKEN, and a refusal is recorded only when a transition was still enabled
 * after them, so a chain that ends exactly at the budget passes untouched. The
 * budget is the macrostep's rather than this call's, and the internal branch
 * spends it too.
 */
static void check_eventless_transitions(const sce_loop_t *loop, void *machine) {
    if (*sce_loop_truncated(loop, machine)) {
        /* This macrostep was already stopped at the ceiling. Re-entering the
           drain would hand the same chain a second budget, which is the
           runaway the ceiling exists to refuse. */
        return;
    }
    for (;;) {
        if (sce_loop_ended(loop, machine)) {
            return;
        }
        uint32_t *const taken = sce_loop_microsteps(loop, machine);
        /* Nothing enabled by NULL is the stable configuration the macrostep
           reaches, however long the chain was; a chain still going one
           microstep past the budget is refused and recorded by the machine,
           since only its count says the configuration left behind is not a
           stable one. */
        if (loop->ops->step(machine, SCE_LOOP_NO_EVENT, *taken != loop->layout->microstep_budget) !=
            SCE_LOOP_STEP_TAKEN) {
            return;
        }
        ++*taken;
    }
}

/*
 * The internal queue, which outranks the external one.
 *
 * Bounded by the budget the eventless branch spends, and for the same reason:
 * a <raise> answered by a transition that raises again is a macrostep that
 * never ends, exactly as a cyclic eventless transition is.
 */
static void process_internal_queue(const sce_loop_t *loop, void *machine) {
    const sce_loop_ops_t *const ops = loop->ops;
    if (*sce_loop_truncated(loop, machine)) {
        /* The eventless branch of this same macrostep already ran out of
           budget. Draining now would hand the chain a second one. */
        return;
    }
    while (sce_loop_internal_pending(loop, machine) != 0u) {
        uint32_t *const taken = sce_loop_microsteps(loop, machine);
        if (*taken == loop->layout->microstep_budget) {
            /* Work is still queued one microstep past the budget. The
               microstep is refused rather than taken: the event stays on the
               queue, where the next macrostep finds it, and the machine's
               count says the configuration a host reads now is not a stable
               one. */
            ops->internal_refused(machine);
            return;
        }
        uint32_t event = SCE_LOOP_NO_EVENT;
        const sce_loop_take_t took = ops->take_internal(machine, &event);
        if (took == SCE_LOOP_TAKE_EMPTY) {
            break;
        }
        if (took == SCE_LOOP_TAKE_ENDED) {
            return;
        }
        if (took != SCE_LOOP_TAKE_EVENT) {
            /* A delivery refused at its door took no microstep and moved
               nothing: the next event is taken. */
            continue;
        }
        /* The turn that selects nothing takes no microstep, so it spends no
           budget: only a turn that answered the event moved the machine. */
        const bool selected = ops->step(machine, event, true) == SCE_LOOP_STEP_TAKEN;
        if (selected) {
            ++*taken;
        }
        if (ops->internal_taken != NULL) {
            ops->internal_taken(machine, event, selected);
        }
        /* Eventless transitions are selected again before the next dequeue,
           while the binding of the event just processed still holds. */
        check_eventless_transitions(loop, machine);
    }
    if (ops->internal_drained != NULL) {
        ops->internal_drained(machine);
    }
}

/*
 * Take exactly one event off the external queue and process it; whether an
 * event was taken.
 *
 * One event, not a drain: the algorithm returns to the top of the outer loop
 * after each external event, so a state entered by this event's transition has
 * its <invoke> elements started before the next event is dequeued. Draining to
 * exhaustion here consumes what that state's <onentry> queued while its invoke
 * is still pending, and an autoforward child never sees it.
 */
static bool process_next_external_event(const sce_loop_t *loop, void *machine) {
    const sce_loop_ops_t *const ops = loop->ops;
    uint32_t event = SCE_LOOP_NO_EVENT;
    const sce_loop_take_t took = ops->take_external(machine, &event);
    if (took == SCE_LOOP_TAKE_EMPTY) {
        return false;
    }
    if (took == SCE_LOOP_TAKE_DROPPED) {
        /* Taken off the queue before any macrostep began with it. */
        return true;
    }
    /* Taking an event off the external queue is where a macrostep begins, so
       it is where the previous one's ceiling stops applying. A machine left
       inside an endless chain gets a full budget for each event it is given,
       and each refusal is counted separately, which is what tells a host that
       spins once from one that spins on everything.

       Here and not at the entry to the loop, which reads like the more
       general boundary and is not one: a machine whose chain was refused
       would spend a whole budget walking it again before it ever looked at the
       event the host sent to get it out. The refused events stay queued either
       way; this is where the budget that drains them comes back. Nothing a
       machine does in taking the event reads the budget, so it begins here,
       once the machine has said a macrostep begins with the event. */
    *sce_loop_truncated(loop, machine) = false;
    *sce_loop_microsteps(loop, machine) = 0u;
    if (took != SCE_LOOP_TAKE_EVENT) {
        /* Settled where it was taken, or taken by a run that ended: removed
           from the queue, so reported taken. */
        return true;
    }
    const bool selected = ops->step(machine, event, true) == SCE_LOOP_STEP_TAKEN;
    ops->external_taken(machine, event, selected);
    check_eventless_transitions(loop, machine);
    return true;
}

/*
 * Appendix D names the external queue exactly once per iteration, after
 * invoke(inv):
 *
 *     while running:
 *         while running and not macrostepDone:      # eventless + internal only
 *             ... selectEventlessTransitions() / internalQueue.dequeue() ...
 *         for state in statesToInvoke.sort(entryOrder):
 *             for inv in state.invoke.sort(documentOrder):
 *                 invoke(inv)
 *         statesToInvoke.clear()
 *         if not internalQueue.isEmpty(): continue
 *         externalEvent = externalQueue.dequeue()
 *
 * Folding the external drain into the macrostep-completion loop instead is a
 * different algorithm, not a shorter one: the invoked children do not exist
 * yet while that drain runs, so everything <onentry> queued for this session on
 * the way in is consumed with no autoforward child to receive it.
 */
void sce_engine_run_main_event_loop(const sce_loop_t *loop, void *machine) {
    const sce_loop_ops_t *const ops = loop->ops;
    if (ops->resume != NULL) {
        ops->resume(machine);
    }
    /* External events this call has taken off the queue, against its budget.
       A local, because the budget is one call's: a cut leaves the queue as it
       is and the next call gets a budget of its own (ARCHITECTURE.md
       "External-Event Budget"). */
    uint32_t taken = 0u;
    for (;;) {
        /* Complete the macrostep on eventless transitions and internal events
           alone. */
        for (;;) {
            check_eventless_transitions(loop, machine);
            if (sce_loop_internal_pending(loop, machine) == 0u) {
                break;
            }
            process_internal_queue(loop, machine);
            if (*sce_loop_truncated(loop, machine)) {
                /* Either branch may have spent the last of the budget.
                   Without this the loop turns forever on a chain that is no
                   longer being drained: the queue stays non-empty precisely
                   because the drain refused it. */
                break;
            }
        }
        if (ops->macrostep_complete != NULL) {
            /* The macrostep of the event this loop took is complete, before
               anything else is applied or taken. */
            ops->macrostep_complete(machine);
        }
        if (!sce_loop_running(loop, machine) || sce_loop_ended(loop, machine)) {
            /* mainEventLoop ends here, and whatever the host put on the
               external queue ends with it: a machine that reached a top-level
               final state has exited the interpreter, and so has one its host
               stopped, which takes no event after. Saying nothing about it is
               not the clause, so the machine counts what it never looked at,
               after applying what other contexts posted before this boundary.
               Then exitInterpreter exits every state still active, before an
               invoking parent raises done.invoke for it (test236: a final's
               <onexit><send target="#_parent"> lands first). */
            ops->close_run(machine);
            ops->exit_run(machine);
            break;
        }
        /* What other contexts posted since the last boundary, then the
           deferred <invoke> elements of the states this macrostep entered. */
        ops->between_macrosteps(machine);
        /* Invoking may have raised internal events; they are handled before
           the external queue is touched. Not when this macrostep was already
           stopped at the ceiling: the queue is non-empty because the drain
           refused it, so looping back is a spin that takes no microstep and
           never ends. Falling through to the external dequeue instead is what
           keeps a machine inside an endless chain reachable at all. */
        if (!*sce_loop_truncated(loop, machine) && sce_loop_internal_pending(loop, machine) != 0u) {
            continue;
        }
        if (sce_loop_external_pending(loop, machine) == 0u) {
            break;
        }
        /* Every macrostep this loop runs ends, so the microstep budget bounds
           none of this: a machine that sends itself an external event on every
           one never empties the queue. Past the budget the queue is left
           exactly as it is and the call hands back, counted. */
        if (taken >= sce_engine_external_budget(loop->layout, machine)) {
            ops->event_chain_cut(machine);
            break;
        }
        ++taken;
        if (!process_next_external_event(loop, machine)) {
            break;
        }
    }
}

void sce_engine_step(const sce_loop_t *loop, void *machine) {
    const sce_loop_ops_t *const ops = loop->ops;
    /* One host call, one reading: the macrostep can enter a state whose
       <onentry> arms several delayed sends, and they are one instant's worth
       of executable content however long the host takes to run them. */
    const bool opened = ops->begin_turn != NULL && ops->begin_turn(machine);
    sce_engine_run_main_event_loop(loop, machine);
    sce_loop_tell_completion(loop, machine);
    if (ops->end_turn != NULL) {
        ops->end_turn(machine, opened);
    }
}

void sce_engine_start(const sce_loop_t *loop, void *machine) {
    const sce_loop_ops_t *const ops = loop->ops;
    /* Entering the initial configuration is one turn, and the <onentry>
       handlers it runs arm their delayed sends against one instant. */
    const bool opened = ops->begin_turn != NULL && ops->begin_turn(machine);
    /* The initial configuration is the entry set of the document's initial
       transition; then the outer loop takes over. It fires eventless
       transitions and internal events to macrostep completion, executes the
       deferred <invoke> elements, and only then dequeues one external event,
       so the first event raised in an <onentry> block cannot race ahead of
       the source state's eventless transition (test503, 505, 506), and an
       autoforward child is live for every event <onentry> queued on the way
       in. */
    ops->enter_initial(machine);
    sce_engine_run_main_event_loop(loop, machine);
    if (ops->end_turn != NULL) {
        ops->end_turn(machine, opened);
    }
}

void sce_engine_run(const sce_loop_t *loop, void *machine) {
    const sce_state_word_t *const configuration =
        (const sce_state_word_t *)sce_loop_member(machine, loop->layout->configuration);
    /* Whether the run runs is the session's, not this loop's: a machine a
       drive leaves quiescent is still running, and a later drive or stop must
       find it so. */
    while (sce_loop_running(loop, machine) && !sce_loop_ended(loop, machine)) {
        const sce_state_word_t before = *configuration;
        sce_engine_step(loop, machine);
        /* Quiescence is the configuration unchanged AND both queues empty: an
           eventless transition can run an <onexit> that raises an event and
           leaves the configuration as it was, and the next drive takes that
           event. The whole configuration is compared, so a step that changes
           several states at once is seen. */
        if (*configuration == before && sce_loop_internal_pending(loop, machine) == 0u &&
            sce_loop_external_pending(loop, machine) == 0u) {
            break;
        }
    }
}

void sce_engine_stop(const sce_loop_t *loop, void *machine) {
    /* A run the host stops is exited as one that ended: every active state's
       <onexit> runs, innermost first, and the configuration ends empty. A run
       that already ended has been exited. */
    if (sce_loop_running(loop, machine)) {
        loop->ops->exit_run(machine);
    }
    *(bool *)sce_loop_member(machine, loop->layout->running) = false;
}

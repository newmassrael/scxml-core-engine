/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The polling of a machine's delayed sends (docs/adr/0224, sce/engine/loop.h):
 * a unit of its own, which only a machine with a scheduler names, so an image
 * whose machines send nothing late links none of it. The C twin of the
 * composition C++'s `StaticExecutionEngine::tick()` makes of
 * `pumpScheduledEvents()` and `step()`; the specification is silent on the
 * cadence of the polling, so the host calls it in its own loop.
 */

#include "engine_internal.h"

const char sce_engine_unowned_clock_warning[] =
    "this machine's clock is not sce_clock_manual, so the host does not own its time. Start it with "
    "_init_with_clock(sm, sce_clock_manual(0)), or drive it with _tick and _time_until_next_scheduled_ms";

void sce_engine_tick(const sce_loop_t *loop, const sce_tick_ops_t *tick, void *machine) {
    const sce_loop_ops_t *const ops = loop->ops;
    if (!sce_loop_running(loop, machine)) {
        return;
    }
    if (sce_loop_ended(loop, machine)) {
        sce_loop_tell_completion(loop, machine);
        return;
    }
    /* One turn, one reading. Everything below judges due against the instant
       this tick began, and everything the macrosteps below arm is measured
       from it, so a tick dispatches what was due when the host called it and
       cannot be extended by how long it takes to run. */
    const bool opened = ops->begin_turn != NULL && ops->begin_turn(machine);
    const uint64_t now = tick->now(machine);
    /* The elapsed entries are dispatched one macrostep apart rather than
       pumped together: a <cancel> drops an entry that has not been dispatched
       yet, and a host that ticked late holds several past their fire times,
       so pumping them all first makes every later one undroppable before the
       earlier one's transitions have run. That is how a settle timer (arm a
       long delayed send, cancel it when the short signal arrives first)
       delivers the event it was told to cancel.

       A scheduler that can deliver an entry due at the instant it is popping
       is a drain that refills itself: an entry a handler re-arms at that same
       reading (a delay of zero) is due now, so this loop pops it in the same
       call, and each pass takes ONE event, so the budget on the external drain
       never trips. The pops of entries due AT the reading are bounded by the
       same budget (ARCHITECTURE.md "External-Event Budget", rule 5); entries
       that came due earlier, which a clock the host moved a long way pops at
       one reading, are bounded by how far it moved and not cut. The count is
       this call's own, so a host that ticks again at the same reading gets a
       budget of its own. */
    uint32_t popped_due_at_reading = 0u;
    for (;;) {
        if (tick->due_at(machine, now)) {
            if (popped_due_at_reading >= sce_engine_external_budget(loop->layout, machine)) {
                tick->cut(machine);
                break;
            }
            ++popped_due_at_reading;
        }
        if (!tick->pop(machine, now)) {
            break;
        }
        /* The macrostep the entry drives may cancel a later one, so the queue
           is consulted again after it rather than before. The reading is not:
           `now` is this turn's instant, so a tick cannot chase the deadlines
           its own slowness created. */
        if (tick->deliver(machine)) {
            sce_engine_run_main_event_loop(loop, machine);
            if (!sce_loop_running(loop, machine) || sce_loop_ended(loop, machine)) {
                break;
            }
        }
    }
    if (tick->release != NULL) {
        tick->release(machine);
    }
    sce_engine_step(loop, machine);
    if (ops->end_turn != NULL) {
        ops->end_turn(machine, opened);
    }
}

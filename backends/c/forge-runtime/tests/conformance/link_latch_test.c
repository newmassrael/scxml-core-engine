/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The refusal latch of an instance of a link (sce/link_latch.h; docs/adr/0111,
 * D2, "A refusal is never lost", as amended 2026-12-08), run on the host's
 * atomics (sce_atomic_host.c): the steps a poster and the machine take through
 * its word, one after the other, as a generated machine takes them
 * (`<machine>_post_refused_<link>`, its drain and its open of an instance).
 *
 * And the tally of an instance beside it ("signal-event"): the word that
 * counts the events of a link's rows the inbox had no room for, as
 * `<machine>_post_<link>` counts them and the machine's drain takes the count.
 *
 * And the listening word of an entry: the listener the instance it was last
 * opened for came in on, as the machine publishes it and a poster reads it.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>

#include <sce/link_latch.h>

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The seam of sce/contract.h, which sce/link_table.h declares and no step of a
   latch reports through. */
static unsigned reports;

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)report;
    (void)index;
    ++reports;
}

static const sce_link_latch_t EMPTY = {0u};

/* A poster holds a refusal the inbox did not take: the latch is its own to
   write, holds the refusal once published, and counts each that comes after
   it, which the machine is answered when it empties the latch. */
static void test_a_refusal_is_held_and_those_after_it_counted(void) {
    sce_link_latch_t latch = EMPTY;
    CHECK(!sce_link_latch_holds(&latch, 0u), "an empty latch holds nothing");
    CHECK(!sce_link_latch_count(&latch, 0u), "and counts nothing");
    CHECK(latch.word == 0u, "nor is it changed by the asking");
    CHECK(!sce_link_latch_take(&latch), "the machine takes nothing out of it");

    CHECK(sce_link_latch_hold(&latch, 0u) == SCE_LINK_LATCH_HOLD_WRITE, "the first refusal is the caller's to write");
    CHECK(sce_link_latch_holds(&latch, 0u), "a latch being written holds its refusal");
    CHECK(!sce_link_latch_take(&latch), "which the machine does not take before it is written");
    CHECK(sce_link_latch_count(&latch, 0u), "a refusal that comes while it is written is counted");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_hold(&latch, 0u) == SCE_LINK_LATCH_HOLD_COUNTED, "one that finds the inbox full is counted");
    CHECK(sce_link_latch_count(&latch, 0u), "and so is one that asks before it posts");

    CHECK(sce_link_latch_take(&latch), "the machine takes the refusal that was written");
    CHECK(!sce_link_latch_take(&latch), "once");
    CHECK(sce_link_latch_holds(&latch, 0u), "the latch holds it until the machine has read it");
    CHECK(sce_link_latch_count(&latch, 0u), "a refusal that comes while the machine reads is counted");
    CHECK(sce_link_latch_taken(&latch) == 4u, "the machine is answered the four counted");
    CHECK(latch.word == 0u, "and the latch is empty");
    CHECK(!sce_link_latch_holds(&latch, 0u) && !sce_link_latch_count(&latch, 0u), "so the next refusal is posted");
    CHECK(sce_link_latch_hold(&latch, 0u) == SCE_LINK_LATCH_HOLD_WRITE, "or held anew");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_take(&latch) && sce_link_latch_taken(&latch) == 0u, "with nothing counted into it");
}

/* The inbox had no room for the refusal the machine took out of the latch: it
   is put back with what was counted into it meanwhile, and taken again. */
static void test_a_refusal_put_back_keeps_what_was_counted(void) {
    sce_link_latch_t latch = EMPTY;
    CHECK(sce_link_latch_open(&latch, 7u), "the machine opens the instance of generation 7");
    CHECK(sce_link_latch_hold(&latch, 7u) == SCE_LINK_LATCH_HOLD_WRITE, "its refusal is held");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_count(&latch, 7u), "one counted");
    CHECK(sce_link_latch_take(&latch), "the machine takes it");
    CHECK(sce_link_latch_count(&latch, 7u), "another counted while the machine holds it");
    sce_link_latch_put_back(&latch);
    CHECK(sce_link_latch_holds(&latch, 7u), "the latch holds it again");
    CHECK(sce_link_latch_take(&latch), "and the machine takes it again");
    CHECK(sce_link_latch_taken(&latch) == 2u, "with both counted");
    CHECK(!sce_link_latch_holds(&latch, 7u), "the latch is empty");
    CHECK(sce_link_latch_hold(&latch, 7u) == SCE_LINK_LATCH_HOLD_WRITE, "and stands for its instance still");
}

/* The count stays at its most. */
static void test_the_count_stays_at_its_most(void) {
    sce_link_latch_t latch = EMPTY;
    CHECK(sce_link_latch_hold(&latch, 0u) == SCE_LINK_LATCH_HOLD_WRITE, "held");
    sce_link_latch_publish(&latch);
    for (uint32_t refusal = 0u; refusal < SCE_LINK_LATCH_COUNT_MOST + 3u; ++refusal) {
        CHECK(sce_link_latch_count(&latch, 0u), "each is counted, or stands for those past the most");
    }
    CHECK(sce_link_latch_holds(&latch, 0u), "the latch holds its refusal, whatever was counted");
    CHECK(sce_link_latch_take(&latch), "the machine takes it");
    CHECK(sce_link_latch_taken(&latch) == SCE_LINK_LATCH_COUNT_MOST, "and is answered the most a latch counts");
    CHECK(latch.word == 0u, "the latch is empty, of the instance it stood for");
}

/* The latch stands for one instance of its entry. A post for another, which
   the machine closed, neither takes it nor counts into it, whether it is
   empty or holds a refusal. */
static void test_a_post_of_another_instance_is_no_part_of_the_latch(void) {
    sce_link_latch_t latch = EMPTY;
    CHECK(sce_link_latch_open(&latch, 5u), "the machine opens the instance of generation 5");
    CHECK(sce_link_latch_hold(&latch, 4u) == SCE_LINK_LATCH_HOLD_ANOTHER, "the instance before it takes no latch");
    CHECK(!sce_link_latch_count(&latch, 4u) && !sce_link_latch_holds(&latch, 4u), "and counts into none");
    CHECK(!sce_link_latch_holds(&latch, 5u), "the latch is as empty as it was");

    CHECK(sce_link_latch_hold(&latch, 5u) == SCE_LINK_LATCH_HOLD_WRITE, "the open instance's refusal is held");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_hold(&latch, 4u) == SCE_LINK_LATCH_HOLD_ANOTHER, "the closed one's is not counted into it");
    CHECK(!sce_link_latch_count(&latch, 4u), "by either of a poster's steps");
    CHECK(!sce_link_latch_holds(&latch, 4u), "and no event of the closed instance waits for it");
    CHECK(sce_link_latch_take(&latch) && sce_link_latch_taken(&latch) == 0u, "the machine is answered none counted");
    CHECK(sce_link_latch_hold(&latch, 5u) == SCE_LINK_LATCH_HOLD_WRITE, "the latch stands for generation 5 still");
}

/* The word names its instance by the low sixteen bits of the generation: it
   tells an instance from the 65535 that follow it in its entry and not from
   the one after those, the limit the header states. */
static void test_the_word_tells_an_instance_from_the_65535_after_it(void) {
    sce_link_latch_t latch = EMPTY;
    CHECK(sce_link_latch_open(&latch, 1u), "the machine opens the instance of generation 1");
    CHECK(sce_link_latch_hold(&latch, 1u + 65535u) == SCE_LINK_LATCH_HOLD_ANOTHER, "65535 later is another");
    CHECK(sce_link_latch_hold(&latch, UINT64_C(0x100000000) + 2u) == SCE_LINK_LATCH_HOLD_ANOTHER,
          "and so is one past the width of the word");
    CHECK(sce_link_latch_hold(&latch, 1u + 65536u) == SCE_LINK_LATCH_HOLD_WRITE,
          "65536 later answers as the instance itself");
}

/* The machine opens an instance in the latch's entry: a refusal the latch
   still held of the instance before, which is closed, is let go with what was
   counted into it, and the latch stands for the new instance, empty. While a
   post of the instance before is writing its record the entry is not free. */
static void test_opening_an_instance_lets_go_of_what_the_one_before_left(void) {
    sce_link_latch_t latch = EMPTY;
    CHECK(sce_link_latch_hold(&latch, 0u) == SCE_LINK_LATCH_HOLD_WRITE, "a refusal of generation 0 is being written");
    CHECK(!sce_link_latch_open(&latch, 1u), "the entry is not free while it is");
    CHECK(sce_link_latch_holds(&latch, 0u), "and nothing of the latch changed");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_count(&latch, 0u), "one more counted into it");

    CHECK(sce_link_latch_open(&latch, 1u), "the machine opens generation 1 in the entry");
    CHECK(!sce_link_latch_take(&latch), "the refusal of generation 0 is let go");
    CHECK(!sce_link_latch_holds(&latch, 1u) && !sce_link_latch_holds(&latch, 0u), "the latch is empty");
    CHECK(sce_link_latch_hold(&latch, 0u) == SCE_LINK_LATCH_HOLD_ANOTHER, "generation 0 takes it no more");
    CHECK(sce_link_latch_hold(&latch, 1u) == SCE_LINK_LATCH_HOLD_WRITE, "and generation 1 does");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_take(&latch) && sce_link_latch_taken(&latch) == 0u,
          "with nothing counted into it of the instance before");

    CHECK(sce_link_latch_hold(&latch, 1u) == SCE_LINK_LATCH_HOLD_WRITE, "held again");
    sce_link_latch_publish(&latch);
    CHECK(sce_link_latch_take(&latch), "the machine is reading it");
    CHECK(!sce_link_latch_open(&latch, 2u), "an entry whose refusal the machine is reading is not opened");
    sce_link_latch_put_back(&latch);
    CHECK(sce_link_latch_open(&latch, 2u), "and is once the refusal is put back");
}

/* A table whose entries each have a latch mints as the table without does,
   passing over an entry whose latch a post is writing, and opens the latch of
   the entry it takes for the instance it names. */
static void test_a_table_with_latches_mints_past_a_latch_being_written(void) {
    sce_link_entry_t entries[2] = {{0u, false}, {0u, false}};
    sce_link_latch_t latches[2] = {{0u}, {0u}};
    sce_slot_index_t first = sce_slot_index_none();
    sce_slot_index_t second = sce_slot_index_none();
    sce_slot_index_t third = sce_slot_index_none();

    CHECK(sce_link_mint_latched(entries, latches, 2u, &first) && first.slot == 0u && first.generation == 0u,
          "the first entry is taken");
    CHECK(sce_link_latch_hold(&latches[0], first.generation) == SCE_LINK_LATCH_HOLD_WRITE,
          "a post of the instance is writing its refusal");
    CHECK(sce_link_close(entries, 2u, first), "the machine closes the instance meanwhile");

    CHECK(sce_link_mint_latched(entries, latches, 2u, &second) && second.slot == 1u,
          "the entry being written is passed");
    CHECK(!sce_link_mint_latched(entries, latches, 2u, &third), "and the table holds no other");
    sce_link_latch_publish(&latches[0]);
    CHECK(sce_link_mint_latched(entries, latches, 2u, &third) && third.slot == 0u && third.generation == 1u,
          "the entry is taken once the refusal is written");
    CHECK(sce_link_holds(entries, 2u, third) && !sce_link_holds(entries, 2u, first), "at its next generation");
    CHECK(!sce_link_latch_take(&latches[0]), "the refusal of the closed instance is let go");
    CHECK(sce_link_latch_hold(&latches[0], first.generation) == SCE_LINK_LATCH_HOLD_ANOTHER,
          "and the closed instance takes the latch no more");
    CHECK(sce_link_latch_hold(&latches[0], third.generation) == SCE_LINK_LATCH_HOLD_WRITE, "the new one does");

    entries[1].open = false;
    entries[1].generation = SCE_SLOT_GENERATION_RETIRED;
    CHECK(!sce_link_mint_latched(entries, latches, 2u, &second), "a retired entry is never taken");
    CHECK(reports == 0u, "no step of a latch reports a violation");
}

static const sce_link_tally_t NONE_LOST = {0u};

/* An event the inbox did not take is counted, the first of a run answered as
   such, and while the tally counts anything each event that asks first is
   counted too. The machine takes the count, and the next event is posted. */
static void test_a_tally_counts_a_run_of_events_and_is_taken_whole(void) {
    sce_link_tally_t tally = NONE_LOST;
    CHECK(!sce_link_tally_pending(&tally, 0u), "a tally that counted nothing owes the machine nothing");
    CHECK(!sce_link_tally_follow(&tally, 0u), "and an event that asks first is not counted");
    CHECK(tally.word == 0u, "nor is the tally changed by the asking");
    CHECK(sce_link_tally_take(&tally) == 0u, "the machine takes none out of it");

    CHECK(sce_link_tally_count(&tally, 0u) == SCE_LINK_TALLY_FIRST, "the first event lost begins a run");
    CHECK(sce_link_tally_pending(&tally, 0u), "which the machine has not been told of");
    CHECK(sce_link_tally_follow(&tally, 0u), "an event that asks while it has not is counted into the run");
    CHECK(sce_link_tally_count(&tally, 0u) == SCE_LINK_TALLY_MORE, "and so is one that found the inbox full");
    CHECK(sce_link_tally_take(&tally) == 3u, "the machine takes the three");
    CHECK(tally.word == 0u, "and the tally counts nothing");
    CHECK(!sce_link_tally_pending(&tally, 0u) && !sce_link_tally_follow(&tally, 0u), "so the next event is posted");
    CHECK(sce_link_tally_count(&tally, 0u) == SCE_LINK_TALLY_FIRST, "or begins the next run");
    CHECK(sce_link_tally_take(&tally) == 1u, "of one");
}

/* The count stays at its most. */
static void test_a_tally_stays_at_its_most(void) {
    sce_link_tally_t tally = NONE_LOST;
    CHECK(sce_link_tally_count(&tally, 9u) == SCE_LINK_TALLY_ANOTHER, "an entry never opened stands for generation 0");
    sce_link_tally_open(&tally, 9u);
    CHECK(sce_link_tally_count(&tally, 9u) == SCE_LINK_TALLY_FIRST, "the first");
    for (uint32_t event = 0u; event < SCE_LINK_TALLY_COUNT_MOST + 3u; ++event) {
        CHECK(sce_link_tally_follow(&tally, 9u), "each is counted, or stands for those past the most");
    }
    CHECK(sce_link_tally_count(&tally, 9u) == SCE_LINK_TALLY_MORE, "one that found the inbox full among them");
    CHECK(sce_link_tally_pending(&tally, 9u), "the tally stands for its instance still");
    CHECK(sce_link_tally_take(&tally) == SCE_LINK_TALLY_COUNT_MOST, "and the machine is answered the most");
    CHECK(sce_link_tally_count(&tally, 9u) == SCE_LINK_TALLY_FIRST, "after which a run begins anew");
}

/* The tally stands for one instance of its entry, named as a latch names it.
   An event of another, which the machine closed, is counted by neither of a
   poster's steps; and opening an instance in the entry lets go of what was
   counted of the one before. */
static void test_a_tally_stands_for_the_instance_its_entry_holds(void) {
    sce_link_tally_t tally = NONE_LOST;
    sce_link_tally_open(&tally, 5u);
    CHECK(sce_link_tally_count(&tally, 4u) == SCE_LINK_TALLY_ANOTHER, "the instance before it is counted nowhere");
    CHECK(!sce_link_tally_pending(&tally, 5u) && !sce_link_tally_pending(&tally, 4u), "the tally counted nothing");

    CHECK(sce_link_tally_count(&tally, 5u) == SCE_LINK_TALLY_FIRST, "the open instance's loss is counted");
    CHECK(!sce_link_tally_follow(&tally, 4u), "the closed one's is not counted into it");
    CHECK(sce_link_tally_count(&tally, 4u) == SCE_LINK_TALLY_ANOTHER, "by either step");
    CHECK(!sce_link_tally_pending(&tally, 4u), "and no event of the closed instance waits for the signal");
    CHECK(sce_link_tally_count(&tally, 5u + 65535u) == SCE_LINK_TALLY_ANOTHER, "65535 later is another");
    CHECK(sce_link_tally_follow(&tally, 5u + 65536u), "65536 later answers as the instance itself");

    sce_link_tally_open(&tally, 6u);
    CHECK(!sce_link_tally_pending(&tally, 6u) && !sce_link_tally_pending(&tally, 5u),
          "opened for the next instance, the tally counts nothing");
    CHECK(sce_link_tally_take(&tally) == 0u, "what it counted of the instance before is let go");
    CHECK(sce_link_tally_count(&tally, 5u) == SCE_LINK_TALLY_ANOTHER, "generation 5 is counted no more");
    CHECK(sce_link_tally_count(&tally, 6u) == SCE_LINK_TALLY_FIRST, "and generation 6 is");
    CHECK(sce_link_tally_take(&tally) == 1u, "the machine takes its one");
    CHECK(sce_link_tally_count(&tally, 6u) == SCE_LINK_TALLY_FIRST, "and the tally stands for generation 6 still");
}

/* The listening word names the listener of the instance its entry was last
   opened for, zero for one the machine dialed, and answers nothing of
   another instance of the entry: of the one before, of one 65535 later, or of
   any where the entry was never opened, past generation 0. */
static void test_the_listening_word_names_the_listener_of_its_instance(void) {
    sce_link_listening_t listening = {0u};
    uint32_t listener = 99u;
    CHECK(sce_link_listening_read(&listening, 0u, &listener) && listener == 0u,
          "an entry never opened stands for generation 0, on no listener");
    listener = 99u;
    CHECK(!sce_link_listening_read(&listening, 3u, &listener) && listener == 99u,
          "and for no other generation, writing nothing");

    sce_link_listening_open(&listening, 3u, 2u);
    CHECK(sce_link_listening_read(&listening, 3u, &listener) && listener == 2u,
          "the instance opened on the second listener");
    CHECK(!sce_link_listening_read(&listening, 2u, &listener), "the instance before it is named no more");
    CHECK(!sce_link_listening_read(&listening, 3u + 65535u, &listener), "65535 later is another");
    CHECK(sce_link_listening_read(&listening, 3u + 65536u, &listener), "65536 later answers as the instance itself");

    sce_link_listening_open(&listening, 4u, 0u);
    CHECK(sce_link_listening_read(&listening, 4u, &listener) && listener == 0u, "a dialed instance, on none");
    CHECK(!sce_link_listening_read(&listening, 3u, &listener), "the closed one is named no more");
}

int main(void) {
    test_the_listening_word_names_the_listener_of_its_instance();
    test_a_tally_counts_a_run_of_events_and_is_taken_whole();
    test_a_tally_stays_at_its_most();
    test_a_tally_stands_for_the_instance_its_entry_holds();
    test_a_refusal_is_held_and_those_after_it_counted();
    test_a_refusal_put_back_keeps_what_was_counted();
    test_the_count_stays_at_its_most();
    test_a_post_of_another_instance_is_no_part_of_the_latch();
    test_the_word_tells_an_instance_from_the_65535_after_it();
    test_opening_an_instance_lets_go_of_what_the_one_before_left();
    test_a_table_with_latches_mints_past_a_latch_being_written();
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    puts("link_latch_c: all passed");
    return 0;
}

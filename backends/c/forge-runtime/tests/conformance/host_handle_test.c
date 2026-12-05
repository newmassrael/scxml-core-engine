/* SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial */
/* SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael */

/*
 * The door's table of host handles (sce/host_handle.h; docs/adr/0111, D3, as
 * amended 2026-12-05), run on the host's atomics (sce_atomic_host.c): the ends
 * the host says, the machine's end, a scope that ends at once, ends held while
 * the inbox is full, the latch of a run, a retired entry and the run's end, as
 * the Rust module's tests drive them. C11 has no destructor, so every end here
 * is an explicit call.
 */

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <string.h>

#include <sce/host_handle.h>

static int failures = 0;

#define CHECK(cond, what)                                                                                              \
    do {                                                                                                               \
        if (!(cond)) {                                                                                                 \
            ++failures;                                                                                                \
            fprintf(stderr, "FAIL %s:%d %s\n", __FILE__, __LINE__, what);                                              \
        }                                                                                                              \
    } while (0)

/* The seam of sce/contract.h: the reports of each kind, counted. */
static unsigned reports[4];

void _sce_contract_violation(sce_contract_report_t report, size_t index) {
    (void)index;
    ++reports[report];
}

/* The machine's inbox: room for `room` ends at once, each with its kind. */
#define INBOX_ENDS 8

typedef struct {
    int kind;
    sce_host_handle_end_t end;
} told_t;

typedef struct {
    size_t room;
    size_t count;
    told_t ends[INBOX_ENDS];
} inbox_t;

/* The door of one kind: its ends into the inbox, with the kind. */
typedef struct {
    inbox_t *inbox;
    int kind;
} door_t;

enum { SESSION = 0, SUBSCRIBER = 1, QUERY = 2 };

static inbox_t inbox_with_room(size_t room) {
    inbox_t inbox;
    memset(&inbox, 0, sizeof inbox);
    inbox.room = room;
    return inbox;
}

static bool door_post(void *context, const sce_host_handle_end_t *end) {
    door_t *door = (door_t *)context;
    if (door->inbox->count >= door->inbox->room || door->inbox->count >= INBOX_ENDS) {
        return false;
    }
    door->inbox->ends[door->inbox->count].kind = door->kind;
    door->inbox->ends[door->inbox->count].end = *end;
    ++door->inbox->count;
    return true;
}

static told_t told_none(void) {
    told_t told;
    memset(&told, 0, sizeof told);
    return told;
}

static bool inbox_take_first(inbox_t *inbox, told_t *out) {
    if (inbox->count == 0u) {
        return false;
    }
    *out = inbox->ends[0];
    for (size_t at = 1u; at < inbox->count; ++at) {
        inbox->ends[at - 1u] = inbox->ends[at];
    }
    --inbox->count;
    return true;
}

static bool told_is(const told_t *told, int kind, sce_host_handle_event_t event, sce_slot_index_t handle,
                    uint32_t scoped) {
    return told->kind == kind && told->end.event == event && sce_slot_index_equal(told->end.handle, handle) &&
           told->end.how == SCE_HOST_HANDLE_EXPLICIT && told->end.scoped == scoped;
}

static const sce_host_handle_shape_t PLAIN = {false, false};
static const sce_host_handle_shape_t DELIVERING = {true, false};
static const sce_host_handle_shape_t IN_SCOPE = {true, true};

static bool is_free(const sce_host_handle_entry_t *entry) {
    return entry->word == 0u;
}

/* The host's release is posted; the machine holds the entry until it takes the
 * release, and the entry is then free at the next generation. */
static void test_release_is_posted_and_freed_once_taken(void) {
    inbox_t inbox = inbox_with_room(4u);
    door_t door = {&inbox, SESSION};
    sce_host_handle_entry_t entries[2] = {SCE_HOST_HANDLE_ENTRY_EMPTY, SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t table;
    CHECK(sce_host_handle_table_init(&table, entries, 2u, 2u, PLAIN, door_post, &door, NULL, 0u), "the table is made");
    sce_slot_index_t session = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &session) == SCE_HOST_HANDLE_TAKEN, "a session is taken");
    CHECK(sce_host_handle_holds(&table, session), "the machine holds it");
    CHECK(sce_host_handle_release(&table, session) == SCE_HOST_HANDLE_POSTED, "its release is posted");
    CHECK(inbox.count == 1u && told_is(&inbox.ends[0], SESSION, SCE_HOST_HANDLE_RELEASED, session, 0u),
          "the released names it");
    CHECK(sce_host_handle_holds(&table, session), "the machine holds it until it takes the end");
    told_t told = told_none();
    CHECK(inbox_take_first(&inbox, &told), "the machine takes the end");
    sce_host_handle_taken(&table, &told.end);
    CHECK(!sce_host_handle_holds(&table, session), "the machine let go of it");
    CHECK(is_free(&entries[session.slot]), "the entry is free");
    sce_slot_index_t again = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &again) == SCE_HOST_HANDLE_TAKEN, "the entry is taken again");
    CHECK(again.slot == session.slot && again.generation == sce_slot_generation_next(session.generation),
          "at the next generation");
    CHECK(!sce_host_handle_holds(&table, session), "the earlier index is stale");
    CHECK(sce_host_handle_release(&table, session) == SCE_HOST_HANDLE_ENDED, "a stale index ends nothing");
    CHECK(sce_host_handle_release(&table, again) == SCE_HOST_HANDLE_POSTED, "the new handle is released");
}

/* <sce:handle-end>: the host's index answers ended from then on. */
static void test_machine_end_makes_the_release_answer_ended(void) {
    inbox_t inbox = inbox_with_room(4u);
    door_t door = {&inbox, SUBSCRIBER};
    sce_host_handle_entry_t entries[1] = {SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t table;
    CHECK(sce_host_handle_table_init(&table, entries, 1u, 1u, DELIVERING, door_post, &door, NULL, 0u), "made");
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &handle) == SCE_HOST_HANDLE_TAKEN, "taken");
    uint32_t scoped = 7u;
    CHECK(sce_host_handle_machine_end(&table, handle, &scoped) && scoped == 0u, "the machine ends it");
    CHECK(!sce_host_handle_holds(&table, handle), "the machine let go of it");
    CHECK(!sce_host_handle_machine_end(&table, handle, &scoped), "a second end finds it stale");
    unsigned before = reports[SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END];
    CHECK(sce_host_handle_start_run(&table, handle) == SCE_HOST_HANDLE_RUN_DELIVERY_ENDED, "no run starts");
    CHECK(reports[SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END] == before + 1u, "the refused run is reported");
    CHECK(sce_host_handle_end_delivery(&table, handle) == SCE_HOST_HANDLE_ENDED, "its delivery had ended");
    CHECK(sce_host_handle_release(&table, handle) == SCE_HOST_HANDLE_ENDED, "the release answers ended");
    CHECK(inbox.count == 0u, "nothing was posted");
    CHECK(is_free(&entries[0]), "the entry is free");
}

/* delivery-ended is posted once; a run asked for after the delivery closed is
 * refused and reported; the release then posts released alone. */
static void test_delivery_ended_is_posted_once(void) {
    inbox_t inbox = inbox_with_room(4u);
    door_t door = {&inbox, SUBSCRIBER};
    sce_host_handle_entry_t entries[1] = {SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t table;
    CHECK(sce_host_handle_table_init(&table, entries, 1u, 1u, DELIVERING, door_post, &door, NULL, 0u), "made");
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &handle) == SCE_HOST_HANDLE_TAKEN, "taken");
    CHECK(sce_host_handle_start_run(&table, handle) == SCE_HOST_HANDLE_RUN_STARTED, "a run starts");
    CHECK(sce_host_handle_runs(&table, handle) == 1u, "one run in progress");
    CHECK(sce_host_handle_close_delivery(&table, handle), "the delivery closes");
    CHECK(!sce_host_handle_close_delivery(&table, handle), "once");
    unsigned before = reports[SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END];
    CHECK(sce_host_handle_start_run(&table, handle) == SCE_HOST_HANDLE_RUN_DELIVERY_ENDED, "no run starts after it");
    CHECK(reports[SCE_CONTRACT_HANDLE_AFTER_DELIVERY_END] == before + 1u, "and it is reported");
    CHECK(inbox.count == 0u, "closing it tells the machine nothing");
    sce_host_handle_finish_run(&table, handle);
    CHECK(sce_host_handle_runs(&table, handle) == 0u, "the run in progress finished");
    CHECK(sce_host_handle_end_delivery(&table, handle) == SCE_HOST_HANDLE_POSTED, "the end is posted");
    CHECK(sce_host_handle_end_delivery(&table, handle) == SCE_HOST_HANDLE_ENDED, "once");
    CHECK(sce_host_handle_release(&table, handle) == SCE_HOST_HANDLE_POSTED, "the release is posted");
    CHECK(inbox.count == 2u && told_is(&inbox.ends[0], SUBSCRIBER, SCE_HOST_HANDLE_DELIVERY_ENDED, handle, 0u) &&
              told_is(&inbox.ends[1], SUBSCRIBER, SCE_HOST_HANDLE_RELEASED, handle, 0u),
          "delivery-ended, then released alone");
}

/* Ends that find the inbox full are held and posted, in order, once there is
 * room. */
static void test_held_ends_are_posted_in_order(void) {
    inbox_t inbox = inbox_with_room(0u);
    door_t door = {&inbox, SUBSCRIBER};
    sce_host_handle_entry_t entries[1] = {SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t table;
    CHECK(sce_host_handle_table_init(&table, entries, 1u, 1u, DELIVERING, door_post, &door, NULL, 0u), "made");
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &handle) == SCE_HOST_HANDLE_TAKEN, "taken");
    CHECK(sce_host_handle_end_delivery(&table, handle) == SCE_HOST_HANDLE_HELD, "the end is held");
    CHECK(sce_host_handle_release(&table, handle) == SCE_HOST_HANDLE_HELD, "the release is held behind it");
    CHECK(!sce_host_handle_flush(&table), "nothing goes while there is no room");
    inbox.room = 1u;
    CHECK(!sce_host_handle_flush(&table), "one goes");
    CHECK(inbox.count == 1u && told_is(&inbox.ends[0], SUBSCRIBER, SCE_HOST_HANDLE_DELIVERY_ENDED, handle, 0u),
          "the first made goes first");
    inbox.room = 2u;
    CHECK(sce_host_handle_flush(&table), "the rest goes");
    CHECK(inbox.count == 2u && told_is(&inbox.ends[1], SUBSCRIBER, SCE_HOST_HANDLE_RELEASED, handle, 0u),
          "then the released");
    told_t told = told_none();
    while (inbox_take_first(&inbox, &told)) {
        sce_host_handle_taken(&table, &told.end);
    }
    CHECK(is_free(&entries[0]), "the entry is free once the machine took both");
}

/* Ending a session ends every subscriber taken in it in the same step, told by
 * the session's one released, which counts them at every depth. */
static void test_a_scope_ends_at_once_at_every_depth(void) {
    inbox_t inbox = inbox_with_room(8u);
    door_t session_door = {&inbox, SESSION};
    door_t subscriber_door = {&inbox, SUBSCRIBER};
    door_t query_door = {&inbox, QUERY};
    sce_host_handle_entry_t query_entries[2] = {SCE_HOST_HANDLE_ENTRY_EMPTY, SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_entry_t subscriber_entries[2] = {SCE_HOST_HANDLE_ENTRY_EMPTY, SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_entry_t session_entries[2] = {SCE_HOST_HANDLE_ENTRY_EMPTY, SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t queries;
    sce_host_handle_table_t subscribers;
    sce_host_handle_table_t sessions;
    sce_host_handle_table_t *const in_subscriber[1] = {&queries};
    sce_host_handle_table_t *const in_session[1] = {&subscribers};
    CHECK(sce_host_handle_table_init(&queries, query_entries, 2u, 2u, IN_SCOPE, door_post, &query_door, NULL, 0u),
          "queries");
    CHECK(sce_host_handle_table_init(&subscribers, subscriber_entries, 2u, 2u, IN_SCOPE, door_post, &subscriber_door,
                                     in_subscriber, 1u),
          "subscribers");
    CHECK(
        sce_host_handle_table_init(&sessions, session_entries, 2u, 2u, PLAIN, door_post, &session_door, in_session, 1u),
        "sessions");
    sce_slot_index_t session = sce_slot_index_none();
    sce_slot_index_t other = sce_slot_index_none();
    sce_slot_index_t subscriber = sce_slot_index_none();
    sce_slot_index_t elsewhere = sce_slot_index_none();
    sce_slot_index_t first = sce_slot_index_none();
    sce_slot_index_t second = sce_slot_index_none();
    CHECK(sce_host_handle_take(&sessions, &session) == SCE_HOST_HANDLE_TAKEN, "a session");
    CHECK(sce_host_handle_take(&sessions, &other) == SCE_HOST_HANDLE_TAKEN, "another");
    CHECK(sce_host_handle_take(&subscribers, &subscriber) == SCE_HOST_HANDLE_SCOPED, "a subscriber needs its session");
    CHECK(sce_host_handle_take_in(&sessions, &sessions, session, &first) == SCE_HOST_HANDLE_NOT_SCOPED,
          "a session has no scope");
    CHECK(sce_host_handle_take_in(&subscribers, &sessions, session, &subscriber) == SCE_HOST_HANDLE_TAKEN,
          "a subscriber in the session");
    CHECK(sce_host_handle_take_in(&subscribers, &sessions, other, &elsewhere) == SCE_HOST_HANDLE_TAKEN,
          "a subscriber in the other");
    CHECK(sce_host_handle_take_in(&queries, &subscribers, subscriber, &first) == SCE_HOST_HANDLE_TAKEN, "a query");
    CHECK(sce_host_handle_take_in(&queries, &subscribers, subscriber, &second) == SCE_HOST_HANDLE_TAKEN,
          "another query");
    CHECK(sce_host_handle_release(&sessions, session) == SCE_HOST_HANDLE_POSTED, "the session is released");
    CHECK(inbox.count == 1u && told_is(&inbox.ends[0], SESSION, SCE_HOST_HANDLE_RELEASED, session, 3u),
          "one released, counting the subscriber and its two queries");
    CHECK(sce_host_handle_start_run(&subscribers, subscriber) == SCE_HOST_HANDLE_RUN_DELIVERY_ENDED,
          "no run of the subscriber starts");
    CHECK(sce_host_handle_release(&queries, first) == SCE_HOST_HANDLE_ENDED, "a query answers ended");
    CHECK(sce_host_handle_holds(&queries, second), "the machine holds the other until it takes the released");
    told_t told = told_none();
    CHECK(inbox_take_first(&inbox, &told), "the machine takes the session's released");
    sce_host_handle_taken(&sessions, &told.end);
    CHECK(!sce_host_handle_holds(&queries, second), "and lets go of every handle that ended with it");
    CHECK(is_free(&query_entries[first.slot]), "a query both let go of is free");
    CHECK(sce_host_handle_release(&queries, second) == SCE_HOST_HANDLE_ENDED, "the other answers ended");
    CHECK(sce_host_handle_release(&subscribers, subscriber) == SCE_HOST_HANDLE_ENDED, "so does the subscriber");
    CHECK(inbox.count == 0u, "nothing more was posted");
    CHECK(is_free(&session_entries[session.slot]) && is_free(&subscriber_entries[subscriber.slot]) &&
              is_free(&query_entries[second.slot]),
          "every entry of the session is free");
    CHECK(sce_host_handle_start_run(&subscribers, elsewhere) == SCE_HOST_HANDLE_RUN_STARTED,
          "the other session's subscriber runs on");
    sce_host_handle_finish_run(&subscribers, elsewhere);
    CHECK(sce_host_handle_release(&subscribers, elsewhere) == SCE_HOST_HANDLE_POSTED, "and is released");
    CHECK(sce_host_handle_release(&sessions, other) == SCE_HOST_HANDLE_POSTED, "the other session is released");
    CHECK(inbox.count == 2u && told_is(&inbox.ends[1], SESSION, SCE_HOST_HANDLE_RELEASED, other, 0u),
          "counting none, its subscriber having ended before it");
}

/* A take in a scope the machine ended is refused, and gives its entry back. */
static void test_a_take_in_an_ended_scope_is_refused(void) {
    inbox_t inbox = inbox_with_room(8u);
    door_t session_door = {&inbox, SESSION};
    door_t subscriber_door = {&inbox, SUBSCRIBER};
    sce_host_handle_entry_t subscriber_entries[2] = {SCE_HOST_HANDLE_ENTRY_EMPTY, SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_entry_t session_entries[1] = {SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t subscribers;
    sce_host_handle_table_t sessions;
    sce_host_handle_table_t *const in_session[1] = {&subscribers};
    CHECK(sce_host_handle_table_init(&subscribers, subscriber_entries, 2u, 2u, IN_SCOPE, door_post, &subscriber_door,
                                     NULL, 0u),
          "subscribers");
    CHECK(
        sce_host_handle_table_init(&sessions, session_entries, 1u, 1u, PLAIN, door_post, &session_door, in_session, 1u),
        "sessions");
    sce_slot_index_t session = sce_slot_index_none();
    sce_slot_index_t first = sce_slot_index_none();
    sce_slot_index_t late = sce_slot_index_none();
    CHECK(sce_host_handle_take(&sessions, &session) == SCE_HOST_HANDLE_TAKEN, "a session");
    CHECK(sce_host_handle_take(&sessions, &late) == SCE_HOST_HANDLE_FULL, "the table of one is full");
    CHECK(sce_host_handle_take_in(&subscribers, &sessions, session, &first) == SCE_HOST_HANDLE_TAKEN, "a subscriber");
    uint32_t scoped = 0u;
    CHECK(sce_host_handle_machine_end(&sessions, session, &scoped) && scoped == 1u, "the machine ends the session");
    CHECK(sce_host_handle_take_in(&subscribers, &sessions, session, &late) == SCE_HOST_HANDLE_SCOPE_ENDED,
          "no subscriber is taken in it");
    CHECK(is_free(&subscriber_entries[1]), "and the entry it reserved is free");
    CHECK(sce_host_handle_release(&subscribers, first) == SCE_HOST_HANDLE_ENDED, "the subscriber answers ended");
    CHECK(sce_host_handle_release(&sessions, session) == SCE_HOST_HANDLE_ENDED, "so does the session");
    CHECK(inbox.count == 0u, "nothing was posted");
    CHECK(is_free(&subscriber_entries[0]) && is_free(&session_entries[0]), "both entries are free");
}

/* An entry whose generation reaches the retired one is never taken again. */
static void test_a_retired_entry_is_never_taken_again(void) {
    inbox_t inbox = inbox_with_room(4u);
    door_t door = {&inbox, SESSION};
    sce_host_handle_entry_t entries[1] = {SCE_HOST_HANDLE_ENTRY_EMPTY};
    entries[0].generation = SCE_SLOT_GENERATION_RETIRED - 1u;
    sce_host_handle_table_t table;
    CHECK(sce_host_handle_table_init(&table, entries, 1u, 1u, PLAIN, door_post, &door, NULL, 0u), "made");
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &handle) == SCE_HOST_HANDLE_TAKEN, "taken at the last generation");
    uint32_t scoped = 0u;
    CHECK(sce_host_handle_machine_end(&table, handle, &scoped), "the machine ends it");
    CHECK(sce_host_handle_release(&table, handle) == SCE_HOST_HANDLE_ENDED, "the host lets go");
    CHECK(entries[0].word == SCE_HOST_HANDLE_WORD_RETIRED, "the entry is retired");
    CHECK(sce_host_handle_take(&table, &handle) == SCE_HOST_HANDLE_FULL, "and never taken again");
}

/* The run's end ends every handle still held and posts nothing. */
static void test_the_run_s_end_posts_nothing(void) {
    inbox_t inbox = inbox_with_room(4u);
    door_t door = {&inbox, SUBSCRIBER};
    sce_host_handle_entry_t entries[1] = {SCE_HOST_HANDLE_ENTRY_EMPTY};
    sce_host_handle_table_t table;
    CHECK(!sce_host_handle_table_init(&table, entries, 1u, 0u, DELIVERING, door_post, &door, NULL, 0u),
          "a table of no entry is refused");
    CHECK(!sce_host_handle_table_init(&table, entries, 1u, 2u, DELIVERING, door_post, &door, NULL, 0u),
          "a table longer than its span is refused");
    CHECK(sce_host_handle_table_init(&table, entries, 1u, 1u, DELIVERING, door_post, &door, NULL, 0u), "made");
    sce_slot_index_t handle = sce_slot_index_none();
    CHECK(sce_host_handle_take(&table, &handle) == SCE_HOST_HANDLE_TAKEN, "taken");
    sce_host_handle_end_run(&table);
    CHECK(!sce_host_handle_holds(&table, handle), "the machine holds it no more");
    CHECK(sce_host_handle_release(&table, handle) == SCE_HOST_HANDLE_ENDED, "the release answers ended");
    CHECK(inbox.count == 0u, "nothing was posted");
    CHECK(is_free(&entries[0]), "the entry is free");
}

int main(void) {
    test_release_is_posted_and_freed_once_taken();
    test_machine_end_makes_the_release_answer_ended();
    test_delivery_ended_is_posted_once();
    test_held_ends_are_posted_in_order();
    test_a_scope_ends_at_once_at_every_depth();
    test_a_take_in_an_ended_scope_is_refused();
    test_a_retired_entry_is_never_taken_again();
    test_the_run_s_end_posts_nothing();
    if (failures != 0) {
        fprintf(stderr, "%d failure(s)\n", failures);
        return 1;
    }
    puts("host_handle_c: all passed");
    return 0;
}

// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// SCE Accepted Subset §2.15, "Format 2: a tree of sessions" (docs/adr/0045, section 8) — the C11
// half of the Rust suite's `a_saved_tree_holds_every_session_where_it_stood.rs`: the tree fixture
// saved byte for byte, restored from that text, and refused for a grandchild of another shape and
// a child of a later revision.
//
// Fixture: sce-build/tests/fixtures/static_datamodel/static_invoke_tree.scxml. The shared text,
// sce-build/tests/fixtures/static_datamodel/saved/static_invoke_tree_working.json, is the tree
// `working` leaves:
//
//   - `worker` was started twice (`rest`, `back`), and has taken `go`: it counted a step, holds a
//     delayed `report` to its parent, asks its host for the time (a host-run invocation that has
//     not answered), and runs a grandchild under the hybrid candidate `static_hybrid_watcher`,
//     whose `pick` was changed to the other candidate after it started (`swap`); it keeps the id
//     the grandchild was started under in `helper_id` (`idlocation`).
//   - The parent holds a delayed `nudge` to the child (`arm`) and the child's `answer` in its
//     queue; the child holds the parent's `swap` in its own.
//
// The root is started under the id the shared text names it by, `fixture-root`, and the
// incarnation it names (docs/adr/0150, D6), both of which its host gives it, and both carry on
// through a restore. So the text a run saves is held to the shared one as it is: the root's id and
// every child's, which are the root's with a suffix, and the incarnation, which the root holds for
// the whole tree.

// `strstr` and `snprintf` are C99; the build asks for strict C11.
#define _POSIX_C_SOURCE 200809L

#include "static_invoke_tree_saved.h"
#include "static_invoke_tree_sm.h"

#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "../shared_fixture_identity.h"

#ifndef SCE_SAVED_FIXTURES_DIR
#error "SCE_SAVED_FIXTURES_DIR names sce-build/tests/fixtures/static_datamodel/saved; the build defines it"
#endif

#define TREE static_invoke_tree
#define CLOCK_TYPE "sce-host-clock-now"
#define SHARED_ROOT SCE_FIXTURE_ROOT_ID

// 2023-11-14T22:13:20Z, the wall-clock moment the shared instance was saved at.
#define SAVED_AT_MS INT64_C(1700000000000)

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

enum { TEXT_CAP = 32768 };

typedef static_invoke_tree_t tree_t;

// What the host that serves the clock was asked: it never answers, so the invocation is running
// when the tree is saved. `session`, `token` and the incarnation are those of the latest start.
typedef struct {
    int starts;
    char session[96];
    uint64_t token;
    bool has_incarnation;
    sce_incarnation_t incarnation;
} clock_host_t;

static void clock_invoker(void *user_data, const sce_host_invoke_event_t *event, sce_host_invoke_response_t *out) {
    clock_host_t *host = (clock_host_t *)user_data;
    (void)out;
    if (event->phase == SCE_HOST_INVOKE_START) {
        host->starts++;
        (void)snprintf(host->session, sizeof(host->session), "%s", event->session_id);
        host->token = event->token;
        host->has_incarnation = event->incarnation != NULL;
        if (event->incarnation != NULL) {
            host->incarnation = *event->incarnation;
        }
    }
}

static bool read_trimmed(const char *path, char *out, size_t cap, size_t *len) {
    FILE *file = fopen(path, "rb");
    size_t n;
    if (file == NULL) {
        return false;
    }
    n = fread(out, 1u, cap - 1u, file);
    (void)fclose(file);
    while (n > 0u && (out[n - 1u] == '\n' || out[n - 1u] == '\r')) {
        --n;
    }
    out[n] = '\0';
    *len = n;
    return true;
}

static void shared_text(char *out, size_t cap, size_t *len) {
    char path[1024];
    (void)snprintf(path, sizeof(path), "%s/static_invoke_tree_working.json", SCE_SAVED_FIXTURES_DIR);
    CHECK(read_trimmed(path, out, cap, len), "cannot read %s", path);
}

// `text` with every `from` made `to`: the text of a run, named by the id it drew, as the shared
// text names it.
static void replace_all(const char *text, const char *from, const char *to, char *out, size_t cap) {
    const size_t from_len = strlen(from);
    size_t at = 0u;
    while (*text != '\0' && at + 1u < cap) {
        if (strncmp(text, from, from_len) == 0) {
            const size_t to_len = strlen(to);
            if (at + to_len + 1u >= cap) {
                break;
            }
            memcpy(out + at, to, to_len);
            at += to_len;
            text += from_len;
        } else {
            out[at++] = *text++;
        }
    }
    out[at] = '\0';
}

static void raise_named(tree_t *sm, const char *name) {
    static_invoke_tree_event_with_meta_t meta;
    memset(&meta, 0, sizeof(meta));
    CHECK(static_invoke_tree_resolve_event_by_name(name, &meta.event), "the document names %s", name);
    static_invoke_tree_raise_external(sm, &meta);
}

static void tick(tree_t *sm) {
    static_invoke_tree_tick(sm);
}

// The tree, started under the id and the incarnation the shared text names its root by, which its
// host gives it (docs/adr/0045, "Questions the owner answered" 2; docs/adr/0150, D6): the host
// serves the clock and never answers.
static void started(tree_t *sm, clock_host_t *host) {
    sce_host_invoker_registry_t wiring;
    const sce_incarnation_t incarnation = sce_fixture_incarnation();
    memset(&wiring, 0, sizeof(wiring));
    CHECK(sce_host_invoker_register(&wiring, CLOCK_TYPE, clock_invoker, host), "the invoker registers");
    const sce_start_refusal_t refused =
        static_invoke_tree_init_with_session_identity(sm, SHARED_ROOT, &incarnation, sce_clock_manual(0u), &wiring);
    CHECK(refused == SCE_START_REFUSAL_NONE, "the tree takes the id `" SHARED_ROOT "`: %s",
          sce_start_refusal_text(refused));
}

// The run the shared text is the save of.
static void tree_working(tree_t *sm, clock_host_t *host) {
    static const char *const moves[] = {"rest", "back"};
    started(sm, host);
    // Started twice: left and entered again.
    for (size_t i = 0u; i < sizeof(moves) / sizeof(moves[0]); ++i) {
        raise_named(sm, moves[i]);
        tick(sm);
    }
    // `go`, forwarded in one tick and taken by the child in the next.
    raise_named(sm, "go");
    tick(sm);
    tick(sm);
    CHECK(host->starts == 1, "the child asked its host once: %d starts", host->starts);
    // `swap`, forwarded and taken: `pick` names the other candidate now.
    raise_named(sm, "swap");
    tick(sm);
    tick(sm);
    // A delayed send to the child.
    raise_named(sm, "arm");
    tick(sm);
    // `ask`, then `swap`, taken two to a call: the child answers `question` at once, behind the
    // host's `swap`, and the call ends after the parent takes `swap`, which it forwards to the
    // child, so the child's answer waits in the parent's queue and the parent's `swap` in the
    // child's.
    CHECK(static_invoke_tree_set_max_external_events_per_call(sm, 2u), "the budget is set");
    raise_named(sm, "ask");
    raise_named(sm, "swap");
    tick(sm);
}

// The tree saved, under the id its host gave its root, which is the shared one.
static bool saved_as_shared(const tree_t *sm, char *out, size_t cap) {
    size_t len = 0u;
    sce_saved_error_t err;
    if (!static_invoke_tree_save(sm, SAVED_AT_MS, out, cap, &len, &err)) {
        CHECK(false, "the tree saves: %s", err.message);
        return false;
    }
    return true;
}

static bool restored_from(tree_t *sm, const char *text, sce_saved_error_t *err) {
    static_invoke_tree_restore_args_t args;
    memset(&args, 0, sizeof(args));
    args.clock = sce_clock_manual(0u);
    return static_invoke_tree_restore(sm, text, strlen(text), SAVED_AT_MS, &args, err);
}

// ── What the tree holds ─────────────────────────────────────────────────────

static void the_tree_holds_every_session_where_it_stood(void) {
    static tree_t sm;
    static char text[TEXT_CAP];
    clock_host_t host;
    sce_saved_session_t root;
    sce_saved_error_t err;
    sce_jiter_t it;
    sce_jv_t item;
    sce_saved_child_t worker;
    sce_saved_session_t child;
    memset(&host, 0, sizeof(host));
    tree_working(&sm, &host);
    if (!saved_as_shared(&sm, text, sizeof(text))) {
        return;
    }
    CHECK(sce_saved_read(text, strlen(text), &root, &err), "%s", err.message);
    CHECK(sce_jv_string_is(root.session_id, SHARED_ROOT) && sce_jv_string_is(root.current, "working"),
          "the root stands in `working`");
    CHECK(sce_saved_invoke_start(&root, "worker") == 2, "the worker was started twice");
    CHECK(sce_jv_count(root.external) == 1u, "the child's answer waits in the parent's queue");
    CHECK(sce_jv_count(root.invokes) == 1u, "one running child");
    CHECK(sce_jv_iter(root.invokes, &it) && sce_jiter_element(&it, &item), "the child is there");
    CHECK(root.format == SCE_SAVED_FORMAT_5, "the tree is saved as format 5: %d", root.format);
    // docs/adr/0150, D6: the root holds the incarnation of the tree, which the text holds once.
    {
        sce_incarnation_t held;
        const sce_incarnation_t given = sce_fixture_incarnation();
        CHECK(sce_saved_incarnation(&root, &held) && memcmp(held.bytes, given.bytes, SCE_INCARNATION_LEN) == 0,
              "the root holds the incarnation its host gave it");
    }
    CHECK(sce_saved_child_read(item, 0u, root.format, &worker, &err), "%s", err.message);
    CHECK(sce_jv_string_is(worker.id, "worker") && worker.start == 2 &&
              sce_jv_string_is(worker.invoke_id, "working.2.worker"),
          "the worker is start 2 under `working.2.worker`");
    CHECK(sce_saved_session_read(worker.session, worker.format, &child, &err), "%s", err.message);
    CHECK(sce_jv_string_is(child.session_id, SHARED_ROOT ".working.2.worker"), "the child's session id");
    CHECK(!child.has_incarnation, "a child holds its root's incarnation, which the text holds at the root alone");
    CHECK(sce_jv_string_is(child.current, "second"), "the child took `go`");
    CHECK(sce_jv_count(child.invokes) == 1u, "one grandchild");
    CHECK(sce_jv_count(child.host_invokes) == 1u, "the child's host-run invocation runs");
    CHECK(strstr(host.session, ".working.2.worker") != NULL, "the request names the child's session: %s", host.session);
    // docs/adr/0150, D6: and carries the incarnation of the child's root, which every session of
    // the tree holds.
    {
        const sce_incarnation_t given = sce_fixture_incarnation();
        CHECK(host.has_incarnation && memcmp(host.incarnation.bytes, given.bytes, SCE_INCARNATION_LEN) == 0,
              "the child's request carries its root's incarnation");
    }
}

static void the_shared_text_restores_and_saves_again_as_it_was(void) {
    static tree_t sm;
    static char want[TEXT_CAP];
    static char again[TEXT_CAP];
    size_t len = 0u;
    sce_saved_error_t err;
    shared_text(want, sizeof(want), &len);
    CHECK(restored_from(&sm, want, &err), "restores: %s", err.message);
    // docs/adr/0150, D6: the restored root carries on under the incarnation it was saved with.
    {
        const sce_incarnation_t given = sce_fixture_incarnation();
        const sce_incarnation_t *held = static_invoke_tree_incarnation(&sm);
        CHECK(held != NULL && memcmp(held->bytes, given.bytes, SCE_INCARNATION_LEN) == 0,
              "the restored root holds the incarnation of the text");
    }
    {
        size_t written = 0u;
        CHECK(static_invoke_tree_save(&sm, SAVED_AT_MS, again, sizeof(again), &written, &err), "%s", err.message);
        CHECK(strcmp(again, want) == 0, "a restored tree stands where the saved one stood:\n%s\nwant\n%s", again, want);
    }
}

// docs/adr/0150, D6: the tree as a backend saved it in format 4, which held no incarnation, is
// restored with the identity it had, none, and saved again as the format-5 text it is read as, which
// holds none either; the child's invocation is started again under that identity.
static void a_format_four_tree_is_restored_and_saved_as_the_format_five_text_it_is_read_as(void) {
    static tree_t sm;
    static char text[TEXT_CAP];
    static char want[TEXT_CAP];
    static char again[TEXT_CAP];
    char path[1024];
    size_t len = 0u;
    size_t written = 0u;
    clock_host_t host;
    sce_host_invoker_registry_t wiring;
    static_invoke_tree_restore_args_t args;
    sce_saved_error_t err;
    memset(&host, 0, sizeof(host));
    memset(&wiring, 0, sizeof(wiring));
    memset(&args, 0, sizeof(args));
    (void)snprintf(path, sizeof(path), "%s/format4/static_invoke_tree_working.json", SCE_SAVED_FIXTURES_DIR);
    CHECK(read_trimmed(path, text, sizeof(text), &len), "cannot read %s", path);
    (void)snprintf(path, sizeof(path), "%s/format4/read_as/static_invoke_tree_working.json", SCE_SAVED_FIXTURES_DIR);
    CHECK(read_trimmed(path, want, sizeof(want), &len), "cannot read %s", path);
    CHECK(sce_host_invoker_register(&wiring, CLOCK_TYPE, clock_invoker, &host), "the invoker registers");
    args.clock = sce_clock_manual(0u);
    args.host_invokers = &wiring;
    if (!static_invoke_tree_restore(&sm, text, strlen(text), SAVED_AT_MS, &args, &err)) {
        CHECK(false, "restores: %s", err.message);
        return;
    }
    CHECK(static_invoke_tree_incarnation(&sm) == NULL, "the restored root holds no incarnation");
    CHECK(static_invoke_tree_save(&sm, SAVED_AT_MS, again, sizeof(again), &written, &err), "%s", err.message);
    CHECK(strcmp(again, want) == 0, "saved again as\n%s\nthe text it is read as is\n%s", again, want);
    tick(&sm);
    CHECK(host.starts == 1 && !host.has_incarnation, "the child's invocation is started again with no incarnation");
}

// ── A tree that is not the document's ───────────────────────────────────────

static void a_grandchild_of_another_shape_refuses_the_tree_by_its_path(void) {
    static tree_t sm;
    static char shared[TEXT_CAP];
    static char changed[TEXT_CAP];
    size_t len = 0u;
    sce_saved_error_t err;
    const char *shape = "a85ea43d8de628b004074e59c0ca90c198a4f7736073bd953750bca35c174c7a";
    shared_text(shared, sizeof(shared), &len);
    replace_all(shared, shape, "0000000000000000000000000000000000000000000000000000000000000000", changed,
                sizeof(changed));
    CHECK(strcmp(shared, changed) != 0, "the change applied");
    CHECK(!restored_from(&sm, changed, &err), "restored");
    CHECK(strstr(err.message, "invokes[0].session.invokes[0].session") != NULL && strstr(err.message, "shape") != NULL,
          "the refusal names the grandchild's path: %s", err.message);
}

static void a_child_of_a_later_revision_refuses_the_tree_by_its_path(void) {
    // The child holds a record of `schema_revised.scxml`, saved at its third revision; a fourth this
    // build does not know is refused, naming the child.
    static tree_t sm;
    static char shared[TEXT_CAP];
    static char changed[TEXT_CAP];
    size_t len = 0u;
    sce_saved_error_t err;
    shared_text(shared, sizeof(shared), &len);
    CHECK(strstr(shared, "\"revision\":3") != NULL, "the child names the revision of its record");
    replace_all(shared, "\"revision\":3", "\"revision\":4", changed, sizeof(changed));
    CHECK(!restored_from(&sm, changed, &err), "restored");
    CHECK(strstr(err.message, "invokes[0].session") != NULL && strstr(err.message, "later than") != NULL,
          "the refusal names the child's path: %s", err.message);
}

// ── Every boundary a host calls at ──────────────────────────────────────────

static void a_save_after_any_host_call_finds_nothing_in_transit(void) {
    // After each call of a run that drives the child every way there is (a send made at once, a
    // delayed one armed, a forwarded event, a tick, a start again), the tree saves, the text it saves
    // restores, and the restored tree saves that text again.
    static const char *const events[] = {"ask", "go",   "ask",  "swap", "ask", "arm",
                                         "ask", "rest", "back", "ask",  "go",  "ask"};
    static tree_t sm;
    static tree_t copied;
    static char text[TEXT_CAP];
    static char again[TEXT_CAP];
    clock_host_t host;
    memset(&host, 0, sizeof(host));
    started(&sm, &host);
    for (size_t i = 0u; i < sizeof(events) / sizeof(events[0]); ++i) {
        for (int after = 0; after < 2; ++after) {
            size_t len = 0u;
            size_t written = 0u;
            sce_saved_error_t err;
            if (after == 0) {
                raise_named(&sm, events[i]);
            } else {
                tick(&sm);
            }
            if (!static_invoke_tree_save(&sm, SAVED_AT_MS, text, sizeof(text), &len, &err)) {
                CHECK(false, "the tree saves at every boundary, but after %s %s: %s",
                      after == 0 ? "raising" : "ticking", events[i], err.message);
                return;
            }
            if (!restored_from(&copied, text, &err)) {
                CHECK(false, "the text saved after %s restores: %s", events[i], err.message);
                return;
            }
            if (!static_invoke_tree_save(&copied, SAVED_AT_MS, again, sizeof(again), &written, &err)) {
                CHECK(false, "the restored tree saves after %s: %s", events[i], err.message);
                return;
            }
            CHECK(strcmp(again, text) == 0, "the tree restored after %s stands where it was saved:\n%s\nwant\n%s",
                  events[i], again, text);
        }
    }
}

// ── A child's invocation is served by the tree's host ───────────────────────

static void a_child_sessions_host_invocation_is_completed_by_the_session_that_started_it(void) {
    static tree_t sm;
    clock_host_t host;
    memset(&host, 0, sizeof(host));
    tree_working(&sm, &host);
    CHECK(host.starts == 1, "the child's invoker is the tree's: %d starts", host.starts);
    // The request names the child's session, and the completion reaches it wherever it stands.
    CHECK(!static_invoke_tree_complete_host_invoke_in(&sm, static_invoke_tree_session_id(&sm), CLOCK_TYPE, "clock", 0u,
                                                      "{}"),
          "the root has no such invocation");
    CHECK(static_invoke_tree_complete_host_invoke_in(&sm, host.session, CLOCK_TYPE, "clock", 0u, "{}"),
          "the child's session takes the completion of the invocation it started: %s", host.session);
}

static void a_child_sessions_host_invocation_is_failed_by_the_session_that_started_it(void) {
    static tree_t sm;
    clock_host_t host;
    memset(&host, 0, sizeof(host));
    tree_working(&sm, &host);
    CHECK(!static_invoke_tree_fail_host_invoke_in(&sm, static_invoke_tree_session_id(&sm), CLOCK_TYPE, "clock", 0u,
                                                  "{}", NULL),
          "the root has no such invocation");
    CHECK(!static_invoke_tree_fail_host_invoke_in(&sm, "no.such.session", CLOCK_TYPE, "clock", 0u, "{}", NULL),
          "the tree holds no such session");
    CHECK(static_invoke_tree_fail_host_invoke_in(&sm, host.session, CLOCK_TYPE, "clock", 0u, "{}", NULL),
          "the child's session takes the failure of the invocation it started: %s", host.session);
    // A run ends once, by success or failure, whichever comes first.
    CHECK(!static_invoke_tree_fail_host_invoke_in(&sm, host.session, CLOCK_TYPE, "clock", 0u, "{}", NULL),
          "a failure is accepted once");
    CHECK(!static_invoke_tree_complete_host_invoke_in(&sm, host.session, CLOCK_TYPE, "clock", 0u, "{}"),
          "a run that failed is not completed after");
}

static void a_resumed_childs_invocation_is_started_again_under_its_roots_incarnation(void) {
    // docs/adr/0150, D6: a resumed child holds its root's incarnation, which the text holds at the
    // root alone, so the invocation a restore starts again reaches the host under the identity it
    // had.
    static tree_t sm;
    static char want[TEXT_CAP];
    size_t len = 0u;
    clock_host_t host;
    sce_host_invoker_registry_t wiring;
    static_invoke_tree_restore_args_t args;
    sce_saved_error_t err;
    const sce_incarnation_t given = sce_fixture_incarnation();
    memset(&host, 0, sizeof(host));
    memset(&wiring, 0, sizeof(wiring));
    memset(&args, 0, sizeof(args));
    CHECK(sce_host_invoker_register(&wiring, CLOCK_TYPE, clock_invoker, &host), "the invoker registers");
    args.clock = sce_clock_manual(0u);
    args.host_invokers = &wiring;
    shared_text(want, sizeof(want), &len);
    CHECK(static_invoke_tree_restore(&sm, want, len, SAVED_AT_MS, &args, &err), "restores: %s", err.message);
    tick(&sm);
    CHECK(host.starts == 1, "the child's invocation is started again once: %d starts", host.starts);
    CHECK(strstr(host.session, ".working.2.worker") != NULL, "by the child's session: %s", host.session);
    CHECK(host.has_incarnation && memcmp(host.incarnation.bytes, given.bytes, SCE_INCARNATION_LEN) == 0,
          "under the incarnation of the child's root");
}

static void a_restarted_childs_invocation_is_given_a_token_its_slot_never_gave(void) {
    // docs/adr/0084, D2: a child started again stands in the slot the run before it stood in,
    // whose inbox may still hold an ending of that run's start. The ending is refused by the
    // token check, so the restarted run's start is given a token the slot never gave.
    static tree_t sm;
    clock_host_t host;
    char first_session[sizeof(host.session)];
    uint64_t first_token;
    memset(&host, 0, sizeof(host));
    started(&sm, &host);
    // `go`, forwarded in one tick and taken by the child in the next: the first run asks.
    raise_named(&sm, "go");
    tick(&sm);
    tick(&sm);
    CHECK(host.starts == 1, "the first run asked its host once: %d starts", host.starts);
    first_token = host.token;
    (void)snprintf(first_session, sizeof(first_session), "%s", host.session);
    // Left and entered again: the worker is started again in its slot, and asks again.
    raise_named(&sm, "rest");
    tick(&sm);
    raise_named(&sm, "back");
    tick(&sm);
    raise_named(&sm, "go");
    tick(&sm);
    tick(&sm);
    CHECK(host.starts == 2, "the restarted run asked its host: %d starts", host.starts);
    CHECK(strcmp(host.session, first_session) != 0, "each run is a session of its own: %s", host.session);
    CHECK(host.token != first_token, "the restarted run's start was given the first run's token %llu",
          (unsigned long long)first_token);
    CHECK(!static_invoke_tree_complete_host_invoke_in(&sm, host.session, CLOCK_TYPE, "clock", first_token, "{}"),
          "the restarted run took an ending of the first run's token");
    CHECK(!static_invoke_tree_complete_host_invoke_in(&sm, first_session, CLOCK_TYPE, "clock", first_token, "{}"),
          "an ending of the first run's session reached a session: %s", first_session);
    CHECK(static_invoke_tree_complete_host_invoke_in(&sm, host.session, CLOCK_TYPE, "clock", host.token, "{}"),
          "the restarted run takes the ending of its own start: %s", host.session);
}

int main(void) {
    the_tree_holds_every_session_where_it_stood();
    the_shared_text_restores_and_saves_again_as_it_was();
    a_format_four_tree_is_restored_and_saved_as_the_format_five_text_it_is_read_as();
    a_grandchild_of_another_shape_refuses_the_tree_by_its_path();
    a_child_of_a_later_revision_refuses_the_tree_by_its_path();
    a_save_after_any_host_call_finds_nothing_in_transit();
    a_child_sessions_host_invocation_is_completed_by_the_session_that_started_it();
    a_child_sessions_host_invocation_is_failed_by_the_session_that_started_it();
    a_resumed_childs_invocation_is_started_again_under_its_roots_incarnation();
    a_restarted_childs_invocation_is_given_a_token_its_slot_never_gave();
    if (failures != 0) {
        (void)fprintf(stderr, "%d check(s) failed\n", failures);
        return 1;
    }
    (void)puts("a saved tree: ok");
    return 0;
}

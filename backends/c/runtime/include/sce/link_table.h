// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The table a machine keeps of the instances of the links it imports, and the
// dials it asks for (docs/adr/0111, D1, as amended 2026-11-28 and 2026-12-06),
// the C11 runtime's spelling of sce-rust-runtime's `link_table` module: the
// behaviour docs/formal/LinkChannel.tla states.
//
// A statechart that imports a link (`<sce:import kind="link" as="alias"/>`)
// keeps a table of that link's instances, as many entries as the link's
// `<sce:instances capacity>` declares, each named by SCE's one generational
// index, `sce_slot_index_t` (sce/slot_index.h): the handle the document holds
// in a variable of the type `link:alias`. An instance enters the table in one
// of two ways, and both mint its handle in the machine:
//
// - The machine asks for a dial, `<invoke type="sce:link-dial">`, a host-run
//   invocation of the reserved type SCE_LINK_DIAL_TYPE, which the machine
//   serves itself by the dialer the host registered for the dial's link. The
//   host completes the dial with the facts of the instance it opened
//   (`<machine>_complete_link_dial_<alias>`); the instance enters the table,
//   its handle is minted, and `done.invoke.<id>` is queued with the record
//   sce:std/link/opened.scxml. A completion the dial's token no longer names
//   mints nothing (SCE_LINK_STALE), and one that finds no free entry fails the
//   dial with the cause `resources` (SCE_LINK_FULL); either way the host
//   closes what it opened with its driver. A failure is the record
//   sce:std/link/dial_failed.scxml, and so is the dial's deadline.
// - The host opens it on its own (`<machine>_open_link_<alias>`), and the
//   link's `<sce:opened event>` is queued with the same record. The open of a
//   link that names its listeners (`<sce:listeners>`, as amended 2026-12-08)
//   names the one the instance came in on, and its event carries that listener
//   after the record's fields.
//
// The handle event is the instance's first event. If the macrostep that takes
// it selects no transition, the only copy of the handle is discarded with it:
// the machine closes the instance (`unclaimed`), tells the dialer to close
// what it opened, queues the link's `closed`, and reports `link/unclaimed`
// through the seam of sce/contract.h.
//
// The machine asks an instance closed by `<sce:link-close>` (D3, as amended
// 2026-12-14): an instance it may use (open, its handle event taken, and asked
// nothing before) is marked asked, from then on a send over it is refused as
// one over a closed instance, and the dialer of its link is told
// SCE_LINK_DIALER_ASK; the host completes the ask by its close, whose `closed`
// carries the machine's reason.
//
// A saved state holds each entry's generation and whether it was open, never an
// instance: a restore closes every entry that was open, its generation advanced
// so each saved handle that named it is stale, and queues `closed`
// (`restored`); a dial running at the save starts again, restarted.
//
// Everything here is the part every machine shares: the entries, the records'
// JSON, which every lane writes alike, and what the machine tells a dialer. The
// table itself is the machine's own storage, one array of entries per link,
// which the generated machine declares.

#ifndef SCE_LINK_TABLE_H
#define SCE_LINK_TABLE_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>

#include "sce/contract.h"
#include "sce/slot_index.h"
#include "sce/text.h"

#ifdef __cplusplus
extern "C" {
#endif

// The reserved type of a dial: SCE's, served by the machine through the dialer
// a host registers per link.
#define SCE_LINK_DIAL_TYPE "sce:link-dial"

// The `<param>` that hands a dial the one locator it reaches.
#define SCE_LINK_LOCATOR_PARAM "locator"

// The record sce:std/link/dial_failed.scxml of a dial whose deadline passed, as
// the `_event.data` of its `error.invoke`.
#define SCE_LINK_DIAL_DEADLINE_JSON "{\"cause\":\"deadline\",\"retriable\":true}"

// The most bytes, its NUL counted, the JSON of a record of a link's table holds:
// `opened` with every number at its widest is the longest of the three.
#define SCE_LINK_RECORD_CAP 192u

// One entry of a link's table: the generation of the handle it was last taken
// at, or of the next one, and whether an instance holds it now. An empty entry
// is all zero.
typedef struct {
    uint64_t generation;
    bool open;
} sce_link_entry_t;

// The facts of an instance the host opened, as the record
// sce:std/link/opened.scxml carries them beside its handle: its limits at run
// time, and what the transport it was opened over is.
typedef struct {
    // The length of a slot its pool lends it.
    uint32_t slot_length;
    // The longest frame it sends.
    uint32_t frame_limit;
    // The transport is a byte stream, so the link writes its length prefix.
    bool streamed;
    // The transport delivers what it accepts, in order and without loss, or
    // reports the link lost.
    bool reliable;
} sce_link_opened_t;

// Why a dial failed: sce:std/link/dial_cause.scxml, value for value with the
// Rust module's `DialCause`.
typedef enum {
    SCE_LINK_DIAL_UNRESOLVED = 0,       // the locator's name did not resolve
    SCE_LINK_DIAL_UNREACHABLE = 1,      // no route to the peer, or no answer from it
    SCE_LINK_DIAL_REFUSED = 2,          // the peer refused the connection
    SCE_LINK_DIAL_UNSUPPORTED = 3,      // the host does not carry the locator's scheme or an option of it
    SCE_LINK_DIAL_INVALID_LOCATOR = 4,  // the locator cannot be read
    SCE_LINK_DIAL_RESOURCES = 5,        // the host lacked what a dial needs, the table's free entry among them
    SCE_LINK_DIAL_DEADLINE = 6,         // the dial's deadline passed: the machine's
    SCE_LINK_DIAL_OTHER = 7             // none of these
} sce_link_dial_cause_t;

// The cause's name in sce:std/link/dial_cause.scxml.
static inline const char *sce_link_dial_cause_name(sce_link_dial_cause_t cause) {
    switch (cause) {
    case SCE_LINK_DIAL_UNRESOLVED:
        return "unresolved";
    case SCE_LINK_DIAL_UNREACHABLE:
        return "unreachable";
    case SCE_LINK_DIAL_REFUSED:
        return "refused";
    case SCE_LINK_DIAL_UNSUPPORTED:
        return "unsupported";
    case SCE_LINK_DIAL_INVALID_LOCATOR:
        return "invalidLocator";
    case SCE_LINK_DIAL_RESOURCES:
        return "resources";
    case SCE_LINK_DIAL_DEADLINE:
        return "deadline";
    default:
        return "other";
    }
}

// The record a dial fails with (sce:std/link/dial_failed.scxml): why, and
// whether the same locator may succeed if it is tried again. Made by
// `sce_link_dial_failed`, which fixes `retriable` where the cause does.
typedef struct {
    sce_link_dial_cause_t cause;
    bool retriable;
} sce_link_dial_failed_t;

// A failure of `cause`, which the same locator may recover from where
// `retriable` says so. Whether it may is fixed for three causes: never for
// SCE_LINK_DIAL_INVALID_LOCATOR and SCE_LINK_DIAL_UNSUPPORTED, which no second
// try changes, and always for SCE_LINK_DIAL_DEADLINE; `retriable` is the
// host's judgement for the rest.
static inline sce_link_dial_failed_t sce_link_dial_failed(sce_link_dial_cause_t cause, bool retriable) {
    sce_link_dial_failed_t failed;
    failed.cause = cause;
    if (cause == SCE_LINK_DIAL_INVALID_LOCATOR || cause == SCE_LINK_DIAL_UNSUPPORTED) {
        failed.retriable = false;
    } else if (cause == SCE_LINK_DIAL_DEADLINE) {
        failed.retriable = true;
    } else {
        failed.retriable = retriable;
    }
    return failed;
}

// Why an instance closed: sce:std/link/close_reason.scxml, value for value with
// the Rust module's `CloseReason`.
typedef enum {
    SCE_LINK_CLOSE_ASKED = 0,      // the machine's `<sce:link-close>`
    SCE_LINK_CLOSE_DISCARDED = 1,  // the machine's `<sce:link-close armed="discard">`
    SCE_LINK_CLOSE_PEER = 2,       // the host's: its driver saw the peer close or lost the transport
    SCE_LINK_CLOSE_HOST = 3,       // the host's, by its own decision
    SCE_LINK_CLOSE_UNCLAIMED = 4,  // the machine's: the handle of the instance no transition took
    SCE_LINK_CLOSE_RESTORED = 5,   // the machine's: an instance a saved state held open
    SCE_LINK_CLOSE_DROPPED = 6     // the host's value of the instance ended without its close
} sce_link_close_reason_t;

// The reason's name in sce:std/link/close_reason.scxml.
static inline const char *sce_link_close_reason_name(sce_link_close_reason_t reason) {
    switch (reason) {
    case SCE_LINK_CLOSE_ASKED:
        return "asked";
    case SCE_LINK_CLOSE_DISCARDED:
        return "discarded";
    case SCE_LINK_CLOSE_PEER:
        return "peer";
    case SCE_LINK_CLOSE_HOST:
        return "host";
    case SCE_LINK_CLOSE_UNCLAIMED:
        return "unclaimed";
    case SCE_LINK_CLOSE_RESTORED:
        return "restored";
    default:
        return "dropped";
    }
}

// Whether the machine asked the instance of an entry closed, and how
// (`<sce:link-close>`, docs/adr/0111, D3, as amended 2026-12-14): the `asked`
// of docs/formal/LinkChannel.tla. The machine's alone: a saved state holds no
// ask, and a restore closes every instance one could name. Named apart from
// what a stream's reader asks its stream for (`sce_link_ask_t`,
// sce/c/forge/link_stream.h), which a machine of a stream link includes beside
// this header, as the Rust runtimes name `contract::CloseAsk` apart from
// `stream::Ask`.
typedef enum {
    SCE_LINK_UNASKED = 0,   // the machine has not asked it closed
    SCE_LINK_ASKED = 1,     // closed once what it armed is taken: the reason `asked`
    SCE_LINK_DISCARDED = 2  // closed at once, what it armed returned unsent: the reason `discarded`
} sce_link_close_ask_t;

// The reason the close of an instance the machine asked closed `ask` carries.
static inline sce_link_close_reason_t sce_link_close_ask_reason(sce_link_close_ask_t ask) {
    return ask == SCE_LINK_DISCARDED ? SCE_LINK_CLOSE_DISCARDED : SCE_LINK_CLOSE_ASKED;
}

// Why the host closed an instance on its own.
typedef enum {
    SCE_LINK_HOST_PEER = 0,  // its driver saw the peer close, or lost the transport
    SCE_LINK_HOST_HOST = 1   // the host's own decision, its shutdown among them
} sce_link_host_cause_t;

// What a completion of a dial or a host's own open did.
typedef enum {
    // The instance entered the table, and its handle was minted.
    SCE_LINK_OPENED = 0,
    // No dial of the link runs under the token: it was cancelled, its deadline
    // passed, it was started again, or it already ended. Nothing was minted.
    SCE_LINK_STALE = 1,
    // The table holds no free entry. Nothing was minted, and a dial completed
    // this way failed with the cause `resources`.
    SCE_LINK_FULL = 2
} sce_link_answer_t;

// What a post of the event a row of a link raised, or of a refusal of the
// link, did (`<machine>_post_<alias>`, `<machine>_post_refused_<alias>`,
// docs/adr/0111, D2): the machine's inbox holds it from another context until
// the machine takes it.
typedef enum {
    // The inbox took the event with its record.
    SCE_LINK_POST_TAKEN = 0,
    // The inbox holds no free slot, or the latch of the instance holds a
    // refusal no later event of the instance may pass (sce/link_latch.h), and
    // the inbox counted the refusal. The poster still holds the frame, and the
    // same post may be taken once the machine has drained its inbox.
    SCE_LINK_POST_FULL = 1,
    // The value fits no record of the machine: a text past its bound or
    // holding a NUL, a byte string or a list past its bound, or an event the
    // link does not declare. Nothing was posted, and the same post is never
    // taken.
    SCE_LINK_POST_UNFIT = 2,
    // A refusal alone: the inbox holds no free slot, and the latch of the
    // instance holds the refusal, or counted it into the one it held. The
    // machine is told it once its inbox has room, and the poster posts it no
    // more.
    SCE_LINK_POST_HELD = 3,
    // The entry the handle names was opened for another instance since, on a
    // link whose records hold the listener an instance came in on
    // (sce/link_latch.h, the listening word): the poster's instance was
    // closed. Nothing was posted, and the same post is never taken; the
    // machine would have discarded it where it took it.
    SCE_LINK_POST_STALE = 4
} sce_link_post_t;

// What the machine tells the dialer of one link.
typedef enum {
    // Make one attempt at `locator`, and complete or fail the dial with
    // `token`.
    SCE_LINK_DIALER_DIAL = 0,
    // Stop the attempt the dial with `token` is making: the machine left the
    // state that asked for it, or its deadline passed.
    SCE_LINK_DIALER_CANCEL = 1,
    // Close the instance `handle` names, which the machine closed in its table
    // for `reason`.
    SCE_LINK_DIALER_CLOSE = 2,
    // Close the instance `handle` names, which the machine asked closed
    // (`<sce:link-close>`): once what it armed is taken where `reason` is
    // SCE_LINK_CLOSE_ASKED, at once where it is SCE_LINK_CLOSE_DISCARDED. The
    // table holds the instance until the host closes it
    // (`<machine>_close_link_<alias>`), whose `closed` carries `reason`.
    SCE_LINK_DIALER_ASK = 3
} sce_link_dialer_kind_t;

// One thing the machine tells a dialer. Every text points into the machine's
// frame and is valid for the call it is handed to; a dialer that needs one
// afterwards copies it. A field the kind does not name is zero.
typedef struct {
    sce_link_dialer_kind_t kind;
    // The dial's id: a dial and a cancel.
    const char *invoke_id;
    // Which start of the dial this is, handed back to complete or fail it: a
    // dial and a cancel.
    uint64_t token;
    // The locator to reach: a dial.
    const char *locator;
    // Whether this start resumes a dial a saved machine was running: a dial.
    bool restarted;
    // The session that asked for it: a dial.
    const char *session_id;
    // The instance closed: a close and an ask.
    sce_slot_index_t handle;
    // Why: a close and an ask.
    sce_link_close_reason_t reason;
} sce_link_dialer_event_t;

// The dialer a host registers for one link. `user_data` is handed back
// unchanged.
typedef void (*sce_link_dialer_fn)(void *user_data, const sce_link_dialer_event_t *event);

// Take the first entry of `entries`, which holds `count`, that no instance
// holds and that is not retired, and name it into `*handle`; false when every
// entry is held or retired.
static inline bool sce_link_mint(sce_link_entry_t *entries, uint32_t count, sce_slot_index_t *handle) {
    for (uint32_t slot = 0u; slot < count; ++slot) {
        sce_link_entry_t *entry = &entries[slot];
        if (!entry->open && !sce_slot_generation_retired(entry->generation)) {
            entry->open = true;
            *handle = sce_slot_index(slot, entry->generation);
            return true;
        }
    }
    return false;
}

// Whether `handle` names an instance the table `entries` of `count` holds.
static inline bool sce_link_holds(const sce_link_entry_t *entries, uint32_t count, sce_slot_index_t handle) {
    return handle.slot < count && entries[handle.slot].open && entries[handle.slot].generation == handle.generation;
}

// Let go of the instance `handle` names, its entry's generation advanced so the
// handle is stale: whether the table held one.
static inline bool sce_link_close(sce_link_entry_t *entries, uint32_t count, sce_slot_index_t handle) {
    if (!sce_link_holds(entries, count, handle)) {
        return false;
    }
    entries[handle.slot].open = false;
    entries[handle.slot].generation = sce_slot_generation_next(entries[handle.slot].generation);
    return true;
}

// The fields of the record sce:std/link/opened.scxml of the instance at
// `handle` with the facts `opened`, in its order and past its opening brace,
// into `w`: the handle as the record sce:std/collection/slot_index.scxml, its
// 64-bit generation as the text of its digits.
static inline void sce_link_put_opened(sce_text_writer_t *w, sce_slot_index_t handle, const sce_link_opened_t *opened) {
    SCE_TEXT_PUT_LITERAL(w, "{\"link\":{\"slot\":");
    sce_text_put_u64(w, handle.slot);
    SCE_TEXT_PUT_LITERAL(w, ",\"generation\":\"");
    sce_text_put_u64(w, handle.generation);
    SCE_TEXT_PUT_LITERAL(w, "\"},\"slot_length\":");
    sce_text_put_u64(w, opened->slot_length);
    SCE_TEXT_PUT_LITERAL(w, ",\"frame_limit\":");
    sce_text_put_u64(w, opened->frame_limit);
    SCE_TEXT_PUT_LITERAL(w, ",\"streamed\":");
    sce_text_put_text(w, opened->streamed ? "true" : "false");
    SCE_TEXT_PUT_LITERAL(w, ",\"reliable\":");
    sce_text_put_text(w, opened->reliable ? "true" : "false");
}

// The record sce:std/link/opened.scxml of the instance at `handle` with the
// facts `opened`, as the `_event.data` of its handle event, into `buf` of
// `cap` bytes. False when it does not fit.
static inline bool sce_link_opened_json(sce_slot_index_t handle, const sce_link_opened_t *opened, char *buf,
                                        size_t cap) {
    sce_text_writer_t w = sce_text_writer(buf, cap);
    sce_link_put_opened(&w, handle, opened);
    sce_text_put_char(&w, '}');
    return !w.cut;
}

// The bytes the record of an open grows by where it carries the listener the
// instance came in on, beside the listener's name: the member's name and its
// punctuation.
#define SCE_LINK_LISTENER_ROOM (sizeof(",\"listener\":\"\"") - 1u)

// The record a link that names its listeners posts for the instance at
// `handle` its host accepted on the listener the link names `listener`
// (docs/adr/0111, D1, as amended 2026-12-08), into `buf` of `cap` bytes: the
// fields of sce_link_opened_json and, after them, the listener by the name the
// link declares, as a value of an enum is written. A buffer of
// SCE_LINK_RECORD_CAP + SCE_LINK_LISTENER_ROOM bytes and the name's holds it.
// False when it does not fit.
static inline bool sce_link_accepted_json(sce_slot_index_t handle, const sce_link_opened_t *opened,
                                          const char *listener, char *buf, size_t cap) {
    sce_text_writer_t w = sce_text_writer(buf, cap);
    sce_link_put_opened(&w, handle, opened);
    SCE_TEXT_PUT_LITERAL(&w, ",\"listener\":\"");
    sce_text_put_text(&w, listener);
    SCE_TEXT_PUT_LITERAL(&w, "\"}");
    return !w.cut;
}

// The record sce:std/link/dial_failed.scxml of `failed`, as the `_event.data`
// of the dial's `error.invoke`, into `buf` of `cap` bytes. False when it does
// not fit.
static inline bool sce_link_dial_failed_json(sce_link_dial_failed_t failed, char *buf, size_t cap) {
    sce_text_writer_t w = sce_text_writer(buf, cap);
    SCE_TEXT_PUT_LITERAL(&w, "{\"cause\":\"");
    sce_text_put_text(&w, sce_link_dial_cause_name(failed.cause));
    SCE_TEXT_PUT_LITERAL(&w, "\",\"retriable\":");
    sce_text_put_text(&w, failed.retriable ? "true" : "false");
    sce_text_put_char(&w, '}');
    return !w.cut;
}

// The record sce:std/link/closed.scxml of a close for `reason`, as the
// `_event.data` of the link's `closed`, into `buf` of `cap` bytes: the table
// returns no armed slot, so `unsent` is none. False when it does not fit.
static inline bool sce_link_closed_json(sce_link_close_reason_t reason, char *buf, size_t cap) {
    sce_text_writer_t w = sce_text_writer(buf, cap);
    SCE_TEXT_PUT_LITERAL(&w, "{\"reason\":\"");
    sce_text_put_text(&w, sce_link_close_reason_name(reason));
    SCE_TEXT_PUT_LITERAL(&w, "\",\"unsent\":0}");
    return !w.cut;
}

#ifdef __cplusplus
}  // extern "C"
#endif

#endif  // SCE_LINK_TABLE_H

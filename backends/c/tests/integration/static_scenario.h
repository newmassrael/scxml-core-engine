// SPDX-License-Identifier: AGPL-3.0-only WITH AdditionRef-SCE-Linking-Exception OR LicenseRef-SCE-Commercial
// SPDX-FileCopyrightText: Copyright (c) 2026 newmassrael
//
// The scenarios of datamodel="sce-static" (docs/SCE_ACCEPTED_SUBSET.md §2.15),
// replayed against a generated C machine.
//
// `sce-build/tests/fixtures/static_datamodel/scenarios/<machine>.json` is the
// one answer every engine is held to — Kotlin, Rust, Go, Python, C++ and the
// Interpreter read the same file — and its expected values are derived from the
// document, not observed from a backend. A scenario a C test wrote out again by
// hand would be a second answer, free to drift from it, so this reads the file.
//
// The reader below is a tokenizer for the one shape those files have, small
// enough to own: a C test has no JSON library to borrow, and the other C tests
// that read a shared table scan it for its keys, which would take a step's
// `expect` for any other object that spelled `state`. It reads what a step
// carries — `event`, an event's `data` as the compact JSON text every producer
// fills it with, whether the step `dropped` it, `expect.state`, `expect.ended`,
// `expect.variables`, `expect.host_calls`, `expect.child_hosts`, `expect.sent`, the `inputs` the host
// holds, the `deployment` the machine is built from — and stops, naming it,
// at what it does not, rather than passing a scenario it did not replay.
//
// A number spelled with a fraction or an exponent (`0.0`, `0.5`, `1e21`) is a
// real, and one without is an integer, so `0` and `0.0` are two different
// expectations here as they are for every engine that reads the file. A real is
// compared as the 64 bits it is: the expected value is derived from the
// document, and `0.1 + 0.2` is not `0.3`.

#ifndef SCE_C_TESTS_STATIC_SCENARIO_H
#define SCE_C_TESTS_STATIC_SCENARIO_H

#include <stdbool.h>
#include <stddef.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

#include "scenario_bytes.h"

// One value of a flat JSON object: a bool or an integer, a string, or `null`.
typedef struct {
    bool is_text;
    bool is_null;
    int64_t number;
    char text[128];
} sce_scenario_value_t;

// One generated machine as a scenario sees it: events and states by their
// document name, and the published variables by theirs.
typedef struct {
    const char *machine;
    void *sm;
    // The event goes in, and the macrostep it starts runs to its end. `data` is
    // the event's payload as the JSON text every producer fills `data` with, or
    // NULL when the step carries none. False, with nothing raised, for a name no
    // event of the machine matches (§scxml-3.12.1) — the name the machine's own
    // `<m>_resolve_event_by_name` refuses, which the machine drops.
    bool (*raise)(void *sm, const char *event, const char *data);
    // 1 when the state is active, 0 when it is not, -1 for a name the machine
    // has no state of.
    int (*in_state)(void *sm, const char *state);
    bool (*ended)(void *sm);
    // False for a name the machine publishes no variable of. A bool reads as 0
    // or 1.
    bool (*variable)(void *sm, const char *name, int64_t *out);
    // The name a variable of an enum holds, as its document declares it; NULL
    // for a variable that is not one. A scenario states such a value as a
    // string, and a driver with no enum may leave this unset. A string variable
    // answers its text here, and a 64-bit integer a scenario states as the text
    // of its digits answers those digits.
    const char *(*text)(void *sm, const char *name);
    // The elements of a list variable as numbers — at most `cap` of them written
    // to `out` — and how many it holds in `*len`. False for a name the machine
    // publishes no list of. A scenario states such a value as an array, and a
    // driver with no list may leave this unset.
    bool (*list)(void *sm, const char *name, int64_t *out, size_t cap, size_t *len);
    // The number a record's `field` holds: in the record variable `name`, when
    // `index` is SCE_SCENARIO_WHOLE, or in element `index` of the list of records
    // `name`. False for a name or a field the machine publishes none of, and for
    // an element the list does not hold. A scenario states a record as an object
    // and a list of records as an array of them, and a driver with no record may
    // leave this unset.
    bool (*record_field)(void *sm, const char *name, size_t index, const char *field, int64_t *out);
    // The name an enum field of a record holds, as its document declares it —
    // addressed as `record_field` is; NULL for a field that is not an enum's. A
    // scenario states such a value as a string, and a driver with no enum field
    // may leave this unset.
    const char *(*record_text)(void *sm, const char *name, size_t index, const char *field);
    // How many elements the list of records `name` holds. False for a name the
    // machine publishes no list of records of.
    bool (*record_count)(void *sm, const char *name, size_t *len);
    // The data the done event of the final the run ended at carries — the JSON
    // object of its `<donedata>` pairs, or the JSON string an inline `<content>`
    // spells. A scenario states it as the one or the other, and a driver whose
    // machine has no `<donedata>` may leave this unset.
    const char *(*done_data)(void *sm);
    // The value of a real variable, as the double it is. False for a name the
    // machine publishes no real of. A scenario states such a value with a
    // fraction or an exponent, which is what tells it from an integer, and a
    // driver with no real may leave this unset.
    bool (*real)(void *sm, const char *name, double *out);
    // The elements of a list of reals — at most `cap` of them written to `out` —
    // and how many it holds in `*len`. False for a name the machine publishes no
    // list of reals of. A driver with no list of reals may leave this unset.
    bool (*real_list)(void *sm, const char *name, double *out, size_t cap, size_t *len);
    // The real a record's `field` holds, addressed as `record_field` is. False for
    // a name or a field the machine publishes no real of. A scenario states such a
    // field with a fraction or an exponent, and a driver with no record that holds
    // a real may leave this unset.
    bool (*record_real)(void *sm, const char *name, size_t index, const char *field, double *out);
    // Move the clock the machine measures its delayed sends from forward by `us`
    // microseconds, and run whatever that made due. A scenario states it as an
    // `advance_ms` or an `advance_us` step, and the replay hands on the wait of
    // either as its microseconds (docs/adr/0134). A driver whose machine waits on
    // no clock may leave this unset: a step that asks for it then fails.
    bool (*advance)(void *sm, int64_t us);
    // How many states are active, a compound or a parallel one counted with the
    // atomic ones below it. A scenario states the set of them as `configuration`,
    // each named state active and no other, and a driver whose machine does not
    // count them may leave this unset: a step that asks for it then fails.
    size_t (*active_count)(void *sm);
    // What the machine asked of its host since this was last called, as the compact
    // JSON array a scenario's `host_calls` is: each call `{"action":"<name>",
    // "args":[…]}` — the name the document gives the action, and its arguments in
    // the order the document gives them — oldest first, and `[]` for none. Called
    // once per step, so a step is judged on the calls of that step alone. A
    // scenario states its calls with the members in that order, which is what lets
    // the two be compared as text. NULL for a machine whose host is not one that
    // records: a step that states `host_calls` then fails.
    const char *(*host_calls)(void *sm);
    // What the machine sent its Mesh peers (a `<send target="#name">`) since this
    // was last called, as the compact JSON array a scenario's `sent` is: each send
    // `{"target":"#name","event":"<name>","data":{…}}` — the target as the
    // document writes it, the event's name, and the event's data where it has any —
    // oldest first, and `[]` for none. Called once per step, so a step is judged on
    // the sends of that step alone. The two are compared as JSON values, so the
    // order the driver spells an object's members in is its own. NULL from the
    // call is a driver whose record could not hold the step's sends, which fails
    // the step whatever it states. Unset for a machine whose driver records none: a
    // step that states `sent` then fails.
    const char *(*sent)(void *sm);
    // The child hosts the machine's host was asked for since this was last called,
    // and what each child asked of its host, as the compact JSON array a scenario's
    // `child_hosts` is: each `{"invoke":"<id>","start":<n>,"candidate":"<stem>",
    // "host_calls":[…]}` — the invoke that started the child, how many children that
    // invoke had started, the stem of the document it started where the invoke names
    // one of several, and the calls the child made of that host in this step, as
    // `host_calls` writes them — oldest asked first, and `[]` for none. Called once
    // per step, so a step is judged on that step alone. The two are compared as JSON
    // values. NULL from the call is a driver whose record could not hold the step's
    // hosts, which fails the step whatever it states. Unset for a machine whose
    // children are not given hosts that record: a step that states `child_hosts` then
    // fails.
    const char *(*child_hosts)(void *sm);
    // Hand `event`, with `data` as its `_event.data` (NULL for none), to the
    // running child session of `path` — a path of invoke ids joined by `/` — through
    // the Mesh router the driver gave it (SCE_MESH.md, Child Sessions in Mesh), and
    // run the rounds that let its parent apply it. False when no child of that path
    // is running. A scenario states it as a step's `invoke`; unset for a driver that
    // gives children no routers, and a step that states `invoke` then fails. A
    // child's sends reach `sent` with the path and the start of the child.
    bool (*deliver)(void *sm, const char *path, const char *event, const char *data);
    // Whether a value that may be absent (docs/adr/0055) is present: the variable
    // `name` when `field` is NULL, and otherwise the field `field` of a record,
    // addressed as `record_field` is. 1 when it is present, 0 when it is absent, and
    // -1 for a place that holds no optional value. A scenario states an absent value
    // as `null`, and a present one as the value its type is read as, through the
    // reader of that type. A driver whose machine holds no optional value may leave
    // this unset: a step that states `null` then fails.
    int (*presence)(void *sm, const char *name, size_t index, const char *field);
    // Save the machine, discard it and restore it from the text, in the storage it stood in
    // (docs/adr/0045, section 8): the restored machine carries on where the saved one stood. A
    // scenario states it as a step's `restore`, which takes place before the step's event or
    // time. False when the machine could not be saved or the text was refused. Unset for a driver
    // that does not restore, and a step that states `restore` then fails.
    bool (*restore)(void *sm);
    // The machine's saved state (docs/adr/0045), as the text every backend saves: each
    // variable a step states is then read as the value that text's `variables` holds
    // it as, any JSON value, compared as the value it is, and not through the readers
    // above. What a machine holds a composed value in (a record that holds a list of
    // records, docs/adr/0087, "Landing order" item 8) is its own, which no reader here
    // walks, and its saved form is the one spelling of it every lane shares. NULL from
    // the call is a machine that could not be saved, which fails the step. Unset for a
    // driver that reads its variables through the readers above.
    const char *(*saved)(void *sm);
    // Write what the host holds for the input `name` (`<data sce:direction="in">`,
    // docs/adr/0172) from the next turn on, with no call into the machine, as a host
    // writes its own row: a bool or an integer as `number`, an enum's value by its
    // declared name as `text`. False for a name the machine declares no input of, or a
    // value its host cannot hold. A scenario states it as `inputs`: at its top, what the
    // host holds before the machine starts, and in a step, what it holds from that step
    // on, before the step's event or time. Unset for a driver whose machine declares no
    // input, and a scenario that gives one then fails.
    bool (*input)(void *sm, const char *name, const sce_scenario_value_t *value);
    // Start the machine: enter its initial configuration, the first turn, which samples
    // the inputs the scenario's top `inputs` gave its host (docs/adr/0172, D2). Set by a
    // driver whose machine the replay starts, once those are given; unset for one the
    // driver started before the replay, and a scenario that gives inputs at its top then
    // fails.
    bool (*start)(void *sm);
    // Read the scenario's `deployment` (docs/adr/0109, D12), the configuration a host reads from
    // a file, handed as the JSON text it is, with the machine's own reader, and keep the values
    // it gives for the start and for every restore, since a saved state holds none of them.
    // False when the reader refused it. Set by a driver whose machine is built from a deployment,
    // which the replay starts (`start`) once the scenario's `deployment` is read; a scenario that
    // gives such a driver no `deployment` then fails, and so does one that gives a `deployment`
    // to a driver that leaves this unset.
    bool (*deploy)(void *sm, const char *configuration);
} sce_scenario_driver_t;

// `index` of a record that is a variable of its own, not an element of a list.
#define SCE_SCENARIO_WHOLE ((size_t)-1)

typedef struct {
    const char *at;
} sce_scenario_cursor_t;

static void sce_scenario_space(sce_scenario_cursor_t *c) {
    while (*c->at == ' ' || *c->at == '\n' || *c->at == '\r' || *c->at == '\t') {
        c->at++;
    }
}

static bool sce_scenario_take(sce_scenario_cursor_t *c, char want) {
    sce_scenario_space(c);
    if (*c->at != want) {
        return false;
    }
    c->at++;
    return true;
}

// The four hex digits at `p` as the number they spell, false at the first that is not one.
static bool sce_scenario_hex4(const char *p, unsigned long *code) {
    *code = 0;
    for (int i = 0; i < 4; ++i) {
        const char d = p[i];
        unsigned digit;
        if (d >= '0' && d <= '9') {
            digit = (unsigned)(d - '0');
        } else if (d >= 'a' && d <= 'f') {
            digit = (unsigned)(d - 'a') + 10u;
        } else if (d >= 'A' && d <= 'F') {
            digit = (unsigned)(d - 'A') + 10u;
        } else {
            return false;
        }
        *code = (*code << 4) | digit;
    }
    return true;
}

// The UTF-8 of the character at `code`, written to `out`: how many bytes it is.
static size_t sce_scenario_utf8(unsigned long code, char out[4]) {
    if (code < 0x80ul) {
        out[0] = (char)code;
        return 1u;
    }
    if (code < 0x800ul) {
        out[0] = (char)(0xC0ul | (code >> 6));
        out[1] = (char)(0x80ul | (code & 0x3Ful));
        return 2u;
    }
    if (code < 0x10000ul) {
        out[0] = (char)(0xE0ul | (code >> 12));
        out[1] = (char)(0x80ul | ((code >> 6) & 0x3Ful));
        out[2] = (char)(0x80ul | (code & 0x3Ful));
        return 3u;
    }
    out[0] = (char)(0xF0ul | (code >> 18));
    out[1] = (char)(0x80ul | ((code >> 12) & 0x3Ful));
    out[2] = (char)(0x80ul | ((code >> 6) & 0x3Ful));
    out[3] = (char)(0x80ul | (code & 0x3Ful));
    return 4u;
}

// A string, into `out` when there is one (`cap` bytes, terminator included).
// Every escape RFC 8259 section 7 defines is read, and no other: a scenario
// states a text with a carriage return, a backspace or a form feed as JSON spells
// them, and a reader that refused one would call the whole step ill-formed.
// A `\uXXXX` escape is the UTF-8 of the character it names, a surrogate pair
// the one character the two name together: a value a scenario states is spelled
// with them, a byte above 0x7F as its character.
static bool sce_scenario_string(sce_scenario_cursor_t *c, char *out, size_t cap) {
    sce_scenario_space(c);
    if (*c->at != '"') {
        return false;
    }
    c->at++;
    size_t n = 0;
    while (*c->at != '\0' && *c->at != '"') {
        char piece[4];
        size_t pieces = 1u;
        piece[0] = *c->at++;
        if (piece[0] == '\\') {
            const char escape = *c->at++;
            switch (escape) {
            case 'b':
                piece[0] = '\b';
                break;
            case 'f':
                piece[0] = '\f';
                break;
            case 'n':
                piece[0] = '\n';
                break;
            case 'r':
                piece[0] = '\r';
                break;
            case 't':
                piece[0] = '\t';
                break;
            case 'u': {
                unsigned long code = 0;
                if (!sce_scenario_hex4(c->at, &code)) {
                    return false;
                }
                c->at += 4;
                if (code >= 0xD800ul && code <= 0xDBFFul) {
                    unsigned long low = 0;
                    if (c->at[0] != '\\' || c->at[1] != 'u' || !sce_scenario_hex4(c->at + 2, &low) || low < 0xDC00ul ||
                        low > 0xDFFFul) {
                        return false;
                    }
                    c->at += 6;
                    code = 0x10000ul + ((code - 0xD800ul) << 10) + (low - 0xDC00ul);
                } else if (code >= 0xDC00ul && code <= 0xDFFFul) {
                    return false;
                }
                pieces = sce_scenario_utf8(code, piece);
                break;
            }
            case '"':
            case '\\':
            case '/':
                piece[0] = escape;
                break;
            default:
                return false;
            }
        }
        for (size_t i = 0; i < pieces; ++i) {
            if (out != NULL) {
                if (n + 1 >= cap) {
                    return false;
                }
                out[n] = piece[i];
            }
            n++;
        }
    }
    if (*c->at != '"') {
        return false;
    }
    c->at++;
    if (out != NULL) {
        out[n] = '\0';
    }
    return true;
}

static bool sce_scenario_skip_value(sce_scenario_cursor_t *c);

static bool sce_scenario_skip_members(sce_scenario_cursor_t *c, char close, bool keyed) {
    if (sce_scenario_take(c, close)) {
        return true;
    }
    for (;;) {
        if (keyed && (!sce_scenario_string(c, NULL, 0) || !sce_scenario_take(c, ':'))) {
            return false;
        }
        if (!sce_scenario_skip_value(c)) {
            return false;
        }
        if (sce_scenario_take(c, close)) {
            return true;
        }
        if (!sce_scenario_take(c, ',')) {
            return false;
        }
    }
}

static bool sce_scenario_skip_value(sce_scenario_cursor_t *c) {
    sce_scenario_space(c);
    switch (*c->at) {
    case '"':
        return sce_scenario_string(c, NULL, 0);
    case '{':
        c->at++;
        return sce_scenario_skip_members(c, '}', true);
    case '[':
        c->at++;
        return sce_scenario_skip_members(c, ']', false);
    case '\0':
        return false;
    default:
        // A number, true, false or null: up to whatever ends it.
        while (*c->at != '\0' && *c->at != ',' && *c->at != '}' && *c->at != ']' && *c->at != ' ' && *c->at != '\n' &&
               *c->at != '\r' && *c->at != '\t') {
            c->at++;
        }
        return true;
    }
}

// Whether the number at the cursor is spelled as a real: with a fraction or an
// exponent after its digits.
static bool sce_scenario_is_real(sce_scenario_cursor_t *c) {
    sce_scenario_space(c);
    const char *p = c->at;
    if (*p == '-' || *p == '+') {
        ++p;
    }
    while (*p >= '0' && *p <= '9') {
        ++p;
    }
    return *p == '.' || *p == 'e' || *p == 'E';
}

// A real, as the double its text is the nearest to. `strtod` reads the "C"
// locale's decimal point, which this program never leaves.
static bool sce_scenario_real(sce_scenario_cursor_t *c, double *out) {
    sce_scenario_space(c);
    char *end = NULL;
    const double value = strtod(c->at, &end);
    if (end == c->at) {
        return false;
    }
    c->at = end;
    *out = value;
    return true;
}

// Whether two reals are the same 64 bits: `==` would call -0.0 and 0.0 one value
// and NaN none.
static bool sce_scenario_same_real(double got, double want) {
    _Static_assert(sizeof(double) == sizeof(uint64_t), "a double is 64 bits");
    uint64_t got_bits = 0;
    uint64_t want_bits = 0;
    memcpy(&got_bits, &got, sizeof(got_bits));
    memcpy(&want_bits, &want, sizeof(want_bits));
    return got_bits == want_bits;
}

// An integer, or true / false as 1 / 0. A real number is refused, not rounded.
static bool sce_scenario_number(sce_scenario_cursor_t *c, int64_t *out) {
    sce_scenario_space(c);
    if (strncmp(c->at, "true", 4) == 0) {
        c->at += 4;
        *out = 1;
        return true;
    }
    if (strncmp(c->at, "false", 5) == 0) {
        c->at += 5;
        *out = 0;
        return true;
    }
    char *end = NULL;
    long long value = strtoll(c->at, &end, 10);
    if (end == c->at || *end == '.' || *end == 'e' || *end == 'E') {
        return false;
    }
    c->at = end;
    *out = (int64_t)value;
    return true;
}

// `from` up to `to`, without the whitespace between its tokens: the compact
// text an event's `data` is written in, which is what every producer hands a
// machine. Whitespace inside a string stays. False when it does not fit `cap`.
static bool sce_scenario_compact(const char *from, const char *to, char *out, size_t cap) {
    size_t n = 0;
    bool in_string = false;
    for (const char *p = from; p < to; ++p) {
        const char ch = *p;
        if (in_string) {
            if (ch == '\\' && p + 1 < to) {
                if (n + 2 >= cap) {
                    return false;
                }
                out[n++] = ch;
                out[n++] = *++p;
                continue;
            }
            in_string = ch != '"';
        } else if (ch == ' ' || ch == '\n' || ch == '\r' || ch == '\t') {
            continue;
        } else if (ch == '"') {
            in_string = true;
        }
        if (n + 1 >= cap) {
            return false;
        }
        out[n++] = ch;
    }
    out[n] = '\0';
    return true;
}

static bool sce_scenario_same_json(sce_scenario_cursor_t *a, sce_scenario_cursor_t *b);

// The value of member `key` in the object `object` is at (its `{`), with `value`
// left at it. False when the object has no such member, or is not well formed.
static bool sce_scenario_member(const char *object, const char *key, sce_scenario_cursor_t *value) {
    sce_scenario_cursor_t c = {object};
    char name[64];
    if (!sce_scenario_take(&c, '{') || sce_scenario_take(&c, '}')) {
        return false;
    }
    for (;;) {
        if (!sce_scenario_string(&c, name, sizeof(name)) || !sce_scenario_take(&c, ':')) {
            return false;
        }
        if (strcmp(name, key) == 0) {
            sce_scenario_space(&c);
            *value = c;
            return true;
        }
        if (!sce_scenario_skip_value(&c) || !sce_scenario_take(&c, ',')) {
            return false;
        }
    }
}

// Whether every member of the object at `a` is a member of the object `b` is at:
// by its name alone when `values` is false, and holding the same value when it is
// true. `a` is left after its object. False for an object that is not well formed.
static bool sce_scenario_members_within(sce_scenario_cursor_t *a, const char *b, bool values) {
    char name[64];
    if (!sce_scenario_take(a, '{')) {
        return false;
    }
    if (sce_scenario_take(a, '}')) {
        return true;
    }
    for (;;) {
        sce_scenario_cursor_t other = {NULL};
        if (!sce_scenario_string(a, name, sizeof(name)) || !sce_scenario_take(a, ':') ||
            !sce_scenario_member(b, name, &other)) {
            return false;
        }
        if (values ? !sce_scenario_same_json(a, &other) : !sce_scenario_skip_value(a)) {
            return false;
        }
        if (sce_scenario_take(a, '}')) {
            return true;
        }
        if (!sce_scenario_take(a, ',')) {
            return false;
        }
    }
}

// Whether the JSON value at `a` and the one at `b` are the same value, each cursor
// left after its own when they are. An object is the same whatever order spells
// its members, an array only in the order of its elements, and a string by the
// text it spells, whatever escapes spell it. A number is compared as a step's
// other numbers are: a real with a real, by its 64 bits, and an integer with an
// integer, by its digits. A name or a string longer than the reader keeps is the
// same as nothing, so a value it could not read is a mismatch and never a pass.
static bool sce_scenario_same_json(sce_scenario_cursor_t *a, sce_scenario_cursor_t *b) {
    sce_scenario_space(a);
    sce_scenario_space(b);
    if (*a->at == '{' || *b->at == '{') {
        if (*a->at != *b->at) {
            return false;
        }
        // Each member of the one is a member of the other with the same value, and
        // the other names no member besides.
        const char *a_object = a->at;
        const char *b_object = b->at;
        return sce_scenario_members_within(a, b_object, true) && sce_scenario_members_within(b, a_object, false);
    }
    if (*a->at == '[' || *b->at == '[') {
        if (!sce_scenario_take(a, '[') || !sce_scenario_take(b, '[')) {
            return false;
        }
        const bool a_empty = sce_scenario_take(a, ']');
        const bool b_empty = sce_scenario_take(b, ']');
        if (a_empty || b_empty) {
            return a_empty && b_empty;
        }
        for (;;) {
            if (!sce_scenario_same_json(a, b)) {
                return false;
            }
            const bool a_ended = sce_scenario_take(a, ']');
            const bool b_ended = sce_scenario_take(b, ']');
            if (a_ended || b_ended) {
                return a_ended && b_ended;
            }
            if (!sce_scenario_take(a, ',') || !sce_scenario_take(b, ',')) {
                return false;
            }
        }
    }
    if (*a->at == '"' || *b->at == '"') {
        char a_text[256];
        char b_text[256];
        return sce_scenario_string(a, a_text, sizeof(a_text)) && sce_scenario_string(b, b_text, sizeof(b_text)) &&
               strcmp(a_text, b_text) == 0;
    }
    const bool a_real = sce_scenario_is_real(a);
    const bool b_real = sce_scenario_is_real(b);
    if (a_real != b_real) {
        return false;
    }
    if (a_real) {
        double a_value = 0;
        double b_value = 0;
        return sce_scenario_real(a, &a_value) && sce_scenario_real(b, &b_value) &&
               sce_scenario_same_real(a_value, b_value);
    }
    // An integer, true, false or null: one spelling each.
    const char *a_from = a->at;
    const char *b_from = b->at;
    if (!sce_scenario_skip_value(a) || !sce_scenario_skip_value(b)) {
        return false;
    }
    const size_t size = (size_t)(a->at - a_from);
    return size > 0u && size == (size_t)(b->at - b_from) && memcmp(a_from, b_from, size) == 0;
}

static int sce_scenario_fail(const sce_scenario_driver_t *d, int step, const char *what) {
    (void)fprintf(stderr, "%s: FAIL [step %d] - %s\n", d->machine, step, what);
    return 1;
}

// Whether the cursor is at the keyword `null`, the one spelling of an absent value
// (docs/adr/0055), and not at a longer word that starts with it.
static bool sce_scenario_at_null(sce_scenario_cursor_t *c) {
    sce_scenario_space(c);
    if (strncmp(c->at, "null", 4) != 0) {
        return false;
    }
    const char after = c->at[4];
    return after == '\0' || after == ',' || after == '}' || after == ']' || after == ' ' || after == '\n' ||
           after == '\r' || after == '\t';
}

static bool sce_scenario_read_value(sce_scenario_cursor_t *c, sce_scenario_value_t *value) {
    sce_scenario_space(c);
    value->is_null = false;
    if (sce_scenario_at_null(c)) {
        c->at += 4;
        value->is_text = false;
        value->is_null = true;
        value->number = 0;
        return true;
    }
    if (*c->at == '"') {
        value->is_text = true;
        return sce_scenario_string(c, value->text, sizeof(value->text));
    }
    value->is_text = false;
    return sce_scenario_number(c, &value->number);
}

// Whether two values of a flat object are the same: `null` only with `null`, a
// string only with the same text, and a bool or an integer only with the same one.
static bool sce_scenario_same_value(const sce_scenario_value_t *have, const sce_scenario_value_t *want) {
    if (have->is_null || want->is_null) {
        return have->is_null && want->is_null;
    }
    if (have->is_text != want->is_text) {
        return false;
    }
    return want->is_text ? strcmp(have->text, want->text) == 0 : have->number == want->number;
}

// The object at `c`, a scenario's `inputs`, given to the machine's host, each input
// through the driver's `input` (docs/adr/0172, D4): what the host holds for it from
// the next turn on. Fails the step at the first value no input of the machine takes.
static int sce_scenario_give_inputs(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step) {
    char name[64];
    if (!sce_scenario_take(c, '{')) {
        return sce_scenario_fail(d, step, "`inputs` is not an object");
    }
    if (sce_scenario_take(c, '}')) {
        return 0;
    }
    if (d->input == NULL) {
        return sce_scenario_fail(d, step,
                                 "this driver gives its machine's host no inputs, so it cannot replay `inputs`");
    }
    for (;;) {
        sce_scenario_value_t value;
        if (!sce_scenario_string(c, name, sizeof(name)) || !sce_scenario_take(c, ':')) {
            return sce_scenario_fail(d, step, "`inputs` has a member with no name");
        }
        if (!sce_scenario_read_value(c, &value) || value.is_null) {
            return sce_scenario_fail(d, step, "an input is a bool, an integer or an enum's name");
        }
        if (!d->input(d->sm, name, &value)) {
            char message[128];
            (void)snprintf(message, sizeof(message), "the host holds no input `%s` of that value", name);
            return sce_scenario_fail(d, step, message);
        }
        if (sce_scenario_take(c, '}')) {
            return 0;
        }
        if (!sce_scenario_take(c, ',')) {
            return sce_scenario_fail(d, step, "`inputs` is not well formed");
        }
    }
}

// What a step states of a place that may hold an optional value (docs/adr/0055):
// `null`, which the place must be absent for, and any other value, which it must be
// present for and is then read as the value its type is. `where` names the place in
// a failure; `name`, `index` and `field` address it as `presence` does. `*judged`
// is set when the value at `c` was read here, a `null` or the value of a place that
// is absent; otherwise the caller reads it as the value of its type.
static int sce_scenario_expect_presence(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step,
                                        const char *where, const char *name, size_t index, const char *field,
                                        bool *judged) {
    char message[256];
    const int presence = d->presence == NULL ? -1 : d->presence(d->sm, name, index, field);
    *judged = false;
    if (sce_scenario_at_null(c)) {
        c->at += 4;
        *judged = true;
        if (presence == 0) {
            return 0;
        }
        (void)snprintf(message, sizeof(message), "%s is %s, want null", where,
                       presence < 0 ? "no optional value the machine publishes" : "present");
        return sce_scenario_fail(d, step, message);
    }
    if (presence != 0) {
        return 0;
    }
    *judged = true;
    if (!sce_scenario_skip_value(c)) {
        return sce_scenario_fail(d, step, "a value is not well formed");
    }
    (void)snprintf(message, sizeof(message), "%s is absent, want a value", where);
    return sce_scenario_fail(d, step, message);
}

// The member `key` of the flat object `json` — one of bools, integers and strings,
// as a machine's `<donedata>` writes it — and how many members it has. False when
// the text is not such an object, or has no `key`.
static bool sce_scenario_find_member(const char *json, const char *key, sce_scenario_value_t *out, size_t *count) {
    sce_scenario_cursor_t c = {json};
    char name[64];
    bool found = false;
    *count = 0;
    if (!sce_scenario_take(&c, '{')) {
        return false;
    }
    if (sce_scenario_take(&c, '}')) {
        return false;
    }
    for (;;) {
        sce_scenario_value_t value;
        if (!sce_scenario_string(&c, name, sizeof(name)) || !sce_scenario_take(&c, ':') ||
            !sce_scenario_read_value(&c, &value)) {
            return false;
        }
        ++*count;
        if (strcmp(name, key) == 0) {
            *out = value;
            found = true;
        }
        if (sce_scenario_take(&c, '}')) {
            return found;
        }
        if (!sce_scenario_take(&c, ',')) {
            return false;
        }
    }
}

// What a step states of the done event's data, against what the machine's final
// wrote: one value — the string an inline `<content>` spells, or the bool, integer
// or string a `<content expr>` names — or the pairs of a `<donedata>`, each stated
// pair there and equal and nothing else. An absent value is `null`, a pair the
// final writes with its key (docs/adr/0055).
static int sce_scenario_expect_done_data(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step) {
    int bad = 0;
    char key[64];
    char message[256];
    size_t stated = 0;
    const char *got = d->done_data == NULL ? NULL : d->done_data(d->sm);
    sce_scenario_space(c);
    if (*c->at != '{') {
        sce_scenario_value_t want;
        sce_scenario_value_t have;
        sce_scenario_cursor_t written = {got == NULL ? "" : got};
        if (!sce_scenario_read_value(c, &want)) {
            return sce_scenario_fail(d, step, "`donedata` is not a well formed value");
        }
        if (got == NULL) {
            return sce_scenario_fail(d, step, "the machine publishes no done data");
        }
        if (!sce_scenario_read_value(&written, &have) || !sce_scenario_same_value(&have, &want)) {
            (void)snprintf(message, sizeof(message), "the done data `%s` is not the value the step states", got);
            bad |= sce_scenario_fail(d, step, message);
        }
        return bad;
    }
    if (!sce_scenario_take(c, '{')) {
        return sce_scenario_fail(d, step, "`donedata` is not an object");
    }
    if (got == NULL) {
        bad |= sce_scenario_fail(d, step, "the machine publishes no done data");
    }
    if (!sce_scenario_take(c, '}')) {
        for (;;) {
            sce_scenario_value_t want;
            sce_scenario_value_t have;
            size_t members = 0;
            if (!sce_scenario_string(c, key, sizeof(key)) || !sce_scenario_take(c, ':') ||
                !sce_scenario_read_value(c, &want)) {
                return sce_scenario_fail(d, step, "a done-data pair is not a bool, an integer, a string or null");
            }
            ++stated;
            if (got != NULL) {
                if (!sce_scenario_find_member(got, key, &have, &members)) {
                    (void)snprintf(message, sizeof(message), "the done data `%s` has no `%s`", got, key);
                    bad |= sce_scenario_fail(d, step, message);
                } else if (!sce_scenario_same_value(&have, &want)) {
                    (void)snprintf(message, sizeof(message), "the done data `%s` holds a different `%s`", got, key);
                    bad |= sce_scenario_fail(d, step, message);
                }
            }
            if (sce_scenario_take(c, '}')) {
                break;
            }
            if (!sce_scenario_take(c, ',')) {
                return sce_scenario_fail(d, step, "`donedata` is not well formed");
            }
        }
    }
    if (got != NULL) {
        sce_scenario_value_t ignored;
        size_t members = 0;
        (void)sce_scenario_find_member(got, "", &ignored, &members);
        if (members != stated) {
            (void)snprintf(message, sizeof(message), "the done data `%s` holds %zu pair(s), want %zu", got, members,
                           stated);
            bad |= sce_scenario_fail(d, step, message);
        }
    }
    return bad;
}

// A record stated as an object of numbers, bools and enum names, against the record variable `name`
// or element `index` of the list of records `name`. A well-formed object sets
// `*well_formed`, whatever the machine holds; the rest of the file is read only
// when it is.
static int sce_scenario_expect_record(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step,
                                      const char *name, size_t index, bool *well_formed) {
    // A message names the field (`where`), then what the machine holds and what the
    // scenario states. The longest stated value is a list's compact text, and the
    // machine's text is written to that same length, so the message is sized from its
    // parts and holds both with the words around them.
    enum {
        SCE_RECORD_WHERE_LEN = 160,
        SCE_RECORD_STATED_LEN = 128,
        SCE_RECORD_MESSAGE_LEN = SCE_RECORD_WHERE_LEN + 2 * SCE_RECORD_STATED_LEN + 32,
    };

    int bad = 0;
    char field[64];
    char message[SCE_RECORD_MESSAGE_LEN];
    *well_formed = false;
    if (!sce_scenario_take(c, '{')) {
        return sce_scenario_fail(d, step, "a record is not an object");
    }
    if (sce_scenario_take(c, '}')) {
        *well_formed = true;
        return 0;
    }
    for (;;) {
        char where[SCE_RECORD_WHERE_LEN];
        char want_text[64];
        int64_t want = 0;
        if (!sce_scenario_string(c, field, sizeof(field)) || !sce_scenario_take(c, ':')) {
            return sce_scenario_fail(d, step, "a record has a field with no name");
        }
        if (index == SCE_SCENARIO_WHOLE) {
            (void)snprintf(where, sizeof(where), "`%s.%s`", name, field);
        } else {
            (void)snprintf(where, sizeof(where), "`%s`[%zu].%s", name, index, field);
        }
        sce_scenario_space(c);
        // An optional field stated `null` is absent, and one stated as a value is
        // present before it is read as that value.
        bool judged = false;
        bad |= sce_scenario_expect_presence(c, d, step, where, name, index, field, &judged);
        if (judged) {
            // Read above: a `null`, or the value of a field that is absent.
        } else if (*c->at == '[') {
            // A list a record's field holds (a case of a union holds one, docs/adr/0092)
            // is stated as its elements, compared as the compact text the record's text
            // reader answers for it.
            char want_list[SCE_RECORD_STATED_LEN];
            const char *from = c->at;
            if (!sce_scenario_skip_value(c) || !sce_scenario_compact(from, c->at, want_list, sizeof(want_list))) {
                return sce_scenario_fail(d, step, "a record field's list is not well formed");
            }
            const char *got_text = d->record_text == NULL ? NULL : d->record_text(d->sm, name, index, field);
            if (got_text == NULL) {
                (void)snprintf(message, sizeof(message), "the machine publishes no list field %s", where);
                bad |= sce_scenario_fail(d, step, message);
            } else if (strcmp(got_text, want_list) != 0) {
                (void)snprintf(message, sizeof(message), "%s is %.*s, want %s", where, (int)SCE_RECORD_STATED_LEN,
                               got_text, want_list);
                bad |= sce_scenario_fail(d, step, message);
            }
        } else if (*c->at == '"') {
            // An enum field is stated as the name its document declares.
            if (!sce_scenario_string(c, want_text, sizeof(want_text))) {
                return sce_scenario_fail(d, step, "a record field's name is not a string");
            }
            const char *got_text = d->record_text == NULL ? NULL : d->record_text(d->sm, name, index, field);
            if (got_text == NULL) {
                (void)snprintf(message, sizeof(message), "the machine publishes no enum field %s", where);
                bad |= sce_scenario_fail(d, step, message);
            } else if (strcmp(got_text, want_text) != 0) {
                (void)snprintf(message, sizeof(message), "%s is `%s`, want `%s`", where, got_text, want_text);
                bad |= sce_scenario_fail(d, step, message);
            }
        } else if (sce_scenario_is_real(c)) {
            // A real field, compared as the 64 bits it is.
            double want_real = 0;
            double got_real = 0;
            if (!sce_scenario_real(c, &want_real)) {
                return sce_scenario_fail(d, step, "a record field's real is not a number");
            }
            if (d->record_real == NULL || !d->record_real(d->sm, name, index, field, &got_real)) {
                (void)snprintf(message, sizeof(message), "the machine publishes no real field %s", where);
                bad |= sce_scenario_fail(d, step, message);
            } else if (!sce_scenario_same_real(got_real, want_real)) {
                (void)snprintf(message, sizeof(message), "%s is %.17g, want %.17g", where, got_real, want_real);
                bad |= sce_scenario_fail(d, step, message);
            }
        } else {
            if (!sce_scenario_number(c, &want)) {
                return sce_scenario_fail(d, step, "a record field is not an integer, a bool or an enum name");
            }
            int64_t got = 0;
            if (d->record_field == NULL || !d->record_field(d->sm, name, index, field, &got)) {
                (void)snprintf(message, sizeof(message), "the machine publishes no field %s", where);
                bad |= sce_scenario_fail(d, step, message);
            } else if (got != want) {
                (void)snprintf(message, sizeof(message), "%s is %lld, want %lld", where, (long long)got,
                               (long long)want);
                bad |= sce_scenario_fail(d, step, message);
            }
        }
        if (sce_scenario_take(c, '}')) {
            *well_formed = true;
            return bad;
        }
        if (!sce_scenario_take(c, ',')) {
            return sce_scenario_fail(d, step, "a record is not well formed");
        }
    }
}

// A member of `expect` that states an array of JSON values the driver recorded
// as `got` — the sends to Mesh peers, the child hosts — compared as the values they
// are, so that the order a value spells its members in is the driver's own, and
// neither is copied to be. `got` is NULL for a driver that records none, which
// fails the step that states the member; `none` names what it records none of and
// `what` says what `got` is, each in the words of a failure.
static int sce_scenario_expect_recorded(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step,
                                        const char *member, const char *got, const char *none, const char *what) {
    char message[160];
    sce_scenario_space(c);
    const char *from = c->at;
    if (!sce_scenario_skip_value(c)) {
        (void)snprintf(message, sizeof(message), "`%s` is not well formed", member);
        return sce_scenario_fail(d, step, message);
    }
    if (got == NULL) {
        (void)snprintf(message, sizeof(message), "this driver records no %s, so it cannot hold a step to them", none);
        return sce_scenario_fail(d, step, message);
    }
    sce_scenario_cursor_t want = {from};
    sce_scenario_cursor_t seen = {got};
    bool same = sce_scenario_same_json(&seen, &want);
    // Nothing may follow the array the driver wrote.
    sce_scenario_space(&seen);
    same = same && *seen.at == '\0';
    if (same) {
        return 0;
    }
    // Written whole, not through the bounded message: a record is longer than that
    // holds, and the part cut off is the part that differs as often as not.
    (void)fprintf(stderr, "%s: FAIL [step %d] - %s %s, not %.*s\n", d->machine, step, what, got, (int)(c->at - from),
                  from);
    return 1;
}

// A variable `name` stated as any JSON value at `c`, against the value the machine's
// saved state writes it as (the driver's `saved`): the member `name` of the saved
// text's `variables`, the two compared as the values they are. `*well_formed` is set
// once the stated value was read, whatever the machine holds; the rest of the file is
// read only when it is.
static int sce_scenario_expect_saved(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step,
                                     const char *name, bool *well_formed) {
    char message[160];
    sce_scenario_space(c);
    const char *from = c->at;
    if (!sce_scenario_skip_value(c)) {
        (void)snprintf(message, sizeof(message), "variable `%s` is not well formed", name);
        return sce_scenario_fail(d, step, message);
    }
    *well_formed = true;
    const char *text = d->saved(d->sm);
    if (text == NULL) {
        return sce_scenario_fail(d, step, "the machine could not be saved, so no variable of it can be read");
    }
    sce_scenario_cursor_t variables = {NULL};
    sce_scenario_cursor_t got = {NULL};
    if (!sce_scenario_member(text, "variables", &variables) || !sce_scenario_member(variables.at, name, &got)) {
        (void)snprintf(message, sizeof(message), "the saved state holds no variable `%s`", name);
        return sce_scenario_fail(d, step, message);
    }
    const char *got_from = got.at;
    sce_scenario_cursor_t want = {from};
    if (sce_scenario_same_json(&got, &want)) {
        return 0;
    }
    // Written whole, not through the bounded message: a record is longer than that
    // holds, and the part cut off is the part that differs as often as not.
    sce_scenario_cursor_t got_end = {got_from};
    if (!sce_scenario_skip_value(&got_end)) {
        got_end.at = got_from;
    }
    (void)fprintf(stderr, "%s: FAIL [step %d] - variable `%s` is %.*s, not %.*s\n", d->machine, step, name,
                  (int)(got_end.at - got_from), got_from, (int)(c->at - from), from);
    return 1;
}

// What a step expects, read from its `expect` object — the object `c` is at.
// `asked` is what the machine told its host in this step, or NULL for a driver
// that records none, `children` what the child hosts its host answered were asked
// and `sent` what it sent its Mesh peers, each NULL likewise.
static int sce_scenario_expect(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step, const char *asked,
                               const char *children, const char *sent) {
    int bad = 0;
    char key[64];
    char message[256];
    if (!sce_scenario_take(c, '{')) {
        return sce_scenario_fail(d, step, "`expect` is not an object");
    }
    if (sce_scenario_take(c, '}')) {
        return 0;
    }
    for (;;) {
        if (!sce_scenario_string(c, key, sizeof(key)) || !sce_scenario_take(c, ':')) {
            return sce_scenario_fail(d, step, "`expect` has a member with no name");
        }
        if (strcmp(key, "state") == 0) {
            char state[64];
            if (!sce_scenario_string(c, state, sizeof(state))) {
                return sce_scenario_fail(d, step, "`state` is not a string");
            }
            const int active = d->in_state(d->sm, state);
            if (active != 1) {
                (void)snprintf(message, sizeof(message), "state `%s` is %s", state,
                               active < 0 ? "not one of this machine's states" : "not active");
                bad |= sce_scenario_fail(d, step, message);
            }
        } else if (strcmp(key, "configuration") == 0) {
            // Every active state, a compound or a parallel one with the atomic
            // ones below it, as a set: each named state is active and no other is.
            // The order the scenario lists them in is not part of the answer.
            size_t listed = 0;
            if (!sce_scenario_take(c, '[')) {
                return sce_scenario_fail(d, step, "`configuration` is not an array");
            }
            if (!sce_scenario_take(c, ']')) {
                for (;;) {
                    char state[64];
                    if (!sce_scenario_string(c, state, sizeof(state))) {
                        return sce_scenario_fail(d, step, "`configuration` holds something that is no state id");
                    }
                    ++listed;
                    const int active = d->in_state(d->sm, state);
                    if (active != 1) {
                        (void)snprintf(message, sizeof(message), "state `%s` is %s", state,
                                       active < 0 ? "not one of this machine's states" : "not active");
                        bad |= sce_scenario_fail(d, step, message);
                    }
                    if (sce_scenario_take(c, ']')) {
                        break;
                    }
                    if (!sce_scenario_take(c, ',')) {
                        return sce_scenario_fail(d, step, "`configuration` is not well formed");
                    }
                }
            }
            if (d->active_count == NULL) {
                bad |= sce_scenario_fail(d, step, "this driver counts no active states, so it cannot hold a set");
            } else if (d->active_count(d->sm) != listed) {
                (void)snprintf(message, sizeof(message), "%zu state(s) are active, `configuration` names %zu",
                               d->active_count(d->sm), listed);
                bad |= sce_scenario_fail(d, step, message);
            }
        } else if (strcmp(key, "host_calls") == 0) {
            // The calls the machine made of its host in this step, as the compact
            // text the driver writes them in.
            char want[1024];
            sce_scenario_space(c);
            const char *from = c->at;
            if (!sce_scenario_skip_value(c) || !sce_scenario_compact(from, c->at, want, sizeof(want))) {
                return sce_scenario_fail(d, step, "`host_calls` is not well formed, or is longer than the buffer");
            }
            if (asked == NULL) {
                bad |=
                    sce_scenario_fail(d, step, "this driver records no host calls, so it cannot hold a step to them");
            } else if (strcmp(asked, want) != 0) {
                (void)snprintf(message, sizeof(message), "the machine asked its host %.100s, not %.100s", asked, want);
                bad |= sce_scenario_fail(d, step, message);
            }
        } else if (strcmp(key, "sent") == 0) {
            // The sends the machine made to its Mesh peers in this step, oldest
            // first. The order of the sends is part of the answer; the order a
            // send's data spells its members in is not, so the two are compared as
            // the values they are and neither is copied to be.
            bad |=
                sce_scenario_expect_recorded(c, d, step, "sent", sent, "sends to peers", "the machine sent its peers");
        } else if (strcmp(key, "child_hosts") == 0) {
            // The child hosts the machine's host was asked for in this step, and
            // what each child asked of its host, oldest asked first.
            bad |= sce_scenario_expect_recorded(c, d, step, "child_hosts", children, "child hosts",
                                                "the child hosts were");
        } else if (strcmp(key, "donedata") == 0) {
            const int mismatch = sce_scenario_expect_done_data(c, d, step);
            if (mismatch != 0) {
                bad |= mismatch;
            }
        } else if (strcmp(key, "ended") == 0) {
            int64_t want = 0;
            if (!sce_scenario_number(c, &want)) {
                return sce_scenario_fail(d, step, "`ended` is not a bool");
            }
            if (d->ended(d->sm) != (want != 0)) {
                (void)snprintf(message, sizeof(message), "ended is %s, want %s", want != 0 ? "false" : "true",
                               want != 0 ? "true" : "false");
                bad |= sce_scenario_fail(d, step, message);
            }
        } else if (strcmp(key, "variables") == 0) {
            if (!sce_scenario_take(c, '{')) {
                return sce_scenario_fail(d, step, "`variables` is not an object");
            }
            if (!sce_scenario_take(c, '}')) {
                for (;;) {
                    char name[64];
                    // A text variable is stated whole: static_lift's holds a record's text.
                    char want_text[128];
                    int64_t want = 0;
                    if (!sce_scenario_string(c, name, sizeof(name)) || !sce_scenario_take(c, ':')) {
                        return sce_scenario_fail(d, step, "a variable has no name");
                    }
                    sce_scenario_space(c);
                    if (d->saved != NULL) {
                        // Every variable read as the machine's saved state writes it.
                        bool well_formed = false;
                        const int mismatch = sce_scenario_expect_saved(c, d, step, name, &well_formed);
                        if (!well_formed) {
                            return mismatch;
                        }
                        bad |= mismatch;
                        if (sce_scenario_take(c, '}')) {
                            break;
                        }
                        if (!sce_scenario_take(c, ',')) {
                            return sce_scenario_fail(d, step, "`variables` is not well formed");
                        }
                        continue;
                    }
                    if (*c->at == '{') {
                        // A record is stated as an object of its fields.
                        bool well_formed = false;
                        const int mismatch =
                            sce_scenario_expect_record(c, d, step, name, SCE_SCENARIO_WHOLE, &well_formed);
                        if (!well_formed) {
                            return mismatch;
                        }
                        bad |= mismatch;
                        if (sce_scenario_take(c, '}')) {
                            break;
                        }
                        if (!sce_scenario_take(c, ',')) {
                            return sce_scenario_fail(d, step, "`variables` is not well formed");
                        }
                        continue;
                    }
                    if (*c->at == '[') {
                        // A list is stated as its elements, in order.
                        enum { MAX_LIST = 16 };

                        int64_t want_list[MAX_LIST];
                        size_t want_len = 0;
                        (void)sce_scenario_take(c, '[');
                        sce_scenario_space(c);
                        if (*c->at == '{') {
                            // Records: each element an object, the count the list's own.
                            size_t count = 0;
                            for (;;) {
                                bool well_formed = false;
                                const int mismatch = sce_scenario_expect_record(c, d, step, name, count, &well_formed);
                                if (!well_formed) {
                                    return mismatch;
                                }
                                bad |= mismatch;
                                ++count;
                                if (sce_scenario_take(c, ']')) {
                                    break;
                                }
                                if (!sce_scenario_take(c, ',')) {
                                    return sce_scenario_fail(d, step, "a list is not well formed");
                                }
                            }
                            size_t held = 0;
                            if (d->record_count == NULL || !d->record_count(d->sm, name, &held)) {
                                (void)snprintf(message, sizeof(message),
                                               "the machine publishes no list of records `%s`", name);
                                bad |= sce_scenario_fail(d, step, message);
                            } else if (held != count) {
                                (void)snprintf(message, sizeof(message), "`%s` holds %zu element(s), want %zu", name,
                                               held, count);
                                bad |= sce_scenario_fail(d, step, message);
                            }
                            if (sce_scenario_take(c, '}')) {
                                break;
                            }
                            if (!sce_scenario_take(c, ',')) {
                                return sce_scenario_fail(d, step, "`variables` is not well formed");
                            }
                            continue;
                        }
                        if (sce_scenario_is_real(c)) {
                            // A list of reals: each element spelled with a fraction or an
                            // exponent, compared as the 64 bits it is.
                            double want_reals[MAX_LIST];
                            size_t want_real_len = 0;
                            for (;;) {
                                if (want_real_len == MAX_LIST || !sce_scenario_real(c, &want_reals[want_real_len])) {
                                    return sce_scenario_fail(d, step,
                                                             "a list of reals holds more than the reader keeps, or "
                                                             "an element that is not a real");
                                }
                                ++want_real_len;
                                if (sce_scenario_take(c, ']')) {
                                    break;
                                }
                                if (!sce_scenario_take(c, ',')) {
                                    return sce_scenario_fail(d, step, "a list is not well formed");
                                }
                            }
                            double got_reals[MAX_LIST];
                            size_t got_real_len = 0;
                            if (d->real_list == NULL ||
                                !d->real_list(d->sm, name, got_reals, MAX_LIST, &got_real_len)) {
                                (void)snprintf(message, sizeof(message), "the machine publishes no list of reals `%s`",
                                               name);
                                bad |= sce_scenario_fail(d, step, message);
                            } else if (got_real_len != want_real_len) {
                                (void)snprintf(message, sizeof(message), "`%s` holds %zu element(s), want %zu", name,
                                               got_real_len, want_real_len);
                                bad |= sce_scenario_fail(d, step, message);
                            } else {
                                for (size_t i = 0; i < want_real_len; ++i) {
                                    if (!sce_scenario_same_real(got_reals[i], want_reals[i])) {
                                        (void)snprintf(message, sizeof(message), "`%s`[%zu] is %.17g, want %.17g", name,
                                                       i, got_reals[i], want_reals[i]);
                                        bad |= sce_scenario_fail(d, step, message);
                                        break;
                                    }
                                }
                            }
                            if (sce_scenario_take(c, '}')) {
                                break;
                            }
                            if (!sce_scenario_take(c, ',')) {
                                return sce_scenario_fail(d, step, "`variables` is not well formed");
                            }
                            continue;
                        }
                        if (!sce_scenario_take(c, ']')) {
                            for (;;) {
                                if (want_len == MAX_LIST || !sce_scenario_number(c, &want_list[want_len])) {
                                    return sce_scenario_fail(d, step,
                                                             "a list holds more than the reader keeps, or "
                                                             "an element that is not an integer or a bool");
                                }
                                ++want_len;
                                if (sce_scenario_take(c, ']')) {
                                    break;
                                }
                                if (!sce_scenario_take(c, ',')) {
                                    return sce_scenario_fail(d, step, "a list is not well formed");
                                }
                            }
                        }
                        int64_t got_list[MAX_LIST];
                        size_t got_len = 0;
                        // An empty array is a list of either kind: a machine whose
                        // list holds records answers by its count.
                        bool found = d->list != NULL && d->list(d->sm, name, got_list, MAX_LIST, &got_len);
                        if (!found && want_len == 0 && d->record_count != NULL) {
                            found = d->record_count(d->sm, name, &got_len);
                        }
                        if (!found && want_len == 0 && d->real_list != NULL) {
                            double none[MAX_LIST];
                            found = d->real_list(d->sm, name, none, MAX_LIST, &got_len);
                        }
                        if (!found) {
                            (void)snprintf(message, sizeof(message), "the machine publishes no list `%s`", name);
                            bad |= sce_scenario_fail(d, step, message);
                        } else if (got_len != want_len) {
                            (void)snprintf(message, sizeof(message), "`%s` holds %zu element(s), want %zu", name,
                                           got_len, want_len);
                            bad |= sce_scenario_fail(d, step, message);
                        } else {
                            for (size_t i = 0; i < want_len; ++i) {
                                if (got_list[i] != want_list[i]) {
                                    (void)snprintf(message, sizeof(message), "`%s`[%zu] is %lld, want %lld", name, i,
                                                   (long long)got_list[i], (long long)want_list[i]);
                                    bad |= sce_scenario_fail(d, step, message);
                                    break;
                                }
                            }
                        }
                        if (sce_scenario_take(c, '}')) {
                            break;
                        }
                        if (!sce_scenario_take(c, ',')) {
                            return sce_scenario_fail(d, step, "`variables` is not well formed");
                        }
                        continue;
                    }
                    // An optional variable stated `null` is absent, and one stated as a
                    // value is present before it is read as that value.
                    char where[96];
                    bool judged = false;
                    (void)snprintf(where, sizeof(where), "`%s`", name);
                    bad |= sce_scenario_expect_presence(c, d, step, where, name, SCE_SCENARIO_WHOLE, NULL, &judged);
                    if (judged) {
                        if (sce_scenario_take(c, '}')) {
                            break;
                        }
                        if (!sce_scenario_take(c, ',')) {
                            return sce_scenario_fail(d, step, "`variables` is not well formed");
                        }
                        continue;
                    }
                    if (*c->at == '"') {
                        // An enum is stated as the name its document declares.
                        if (!sce_scenario_string(c, want_text, sizeof(want_text))) {
                            return sce_scenario_fail(d, step, "a variable's name is not a string");
                        }
                        const char *got_text = d->text == NULL ? NULL : d->text(d->sm, name);
                        if (got_text == NULL) {
                            (void)snprintf(message, sizeof(message), "the machine publishes no enum variable `%s`",
                                           name);
                            bad |= sce_scenario_fail(d, step, message);
                        } else if (strcmp(got_text, want_text) != 0) {
                            (void)snprintf(message, sizeof(message), "`%s` is `%s`, want `%s`", name, got_text,
                                           want_text);
                            bad |= sce_scenario_fail(d, step, message);
                        }
                        if (sce_scenario_take(c, '}')) {
                            break;
                        }
                        if (!sce_scenario_take(c, ',')) {
                            return sce_scenario_fail(d, step, "`variables` is not well formed");
                        }
                        continue;
                    }
                    if (sce_scenario_is_real(c)) {
                        double want_real = 0;
                        double got_real = 0;
                        if (!sce_scenario_real(c, &want_real)) {
                            return sce_scenario_fail(d, step, "a real variable's value is not a number");
                        }
                        if (d->real == NULL || !d->real(d->sm, name, &got_real)) {
                            (void)snprintf(message, sizeof(message), "the machine publishes no real variable `%s`",
                                           name);
                            bad |= sce_scenario_fail(d, step, message);
                        } else if (!sce_scenario_same_real(got_real, want_real)) {
                            (void)snprintf(message, sizeof(message), "`%s` is %.17g, want %.17g", name, got_real,
                                           want_real);
                            bad |= sce_scenario_fail(d, step, message);
                        }
                        if (sce_scenario_take(c, '}')) {
                            break;
                        }
                        if (!sce_scenario_take(c, ',')) {
                            return sce_scenario_fail(d, step, "`variables` is not well formed");
                        }
                        continue;
                    }
                    if (!sce_scenario_number(c, &want)) {
                        return sce_scenario_fail(d, step, "a variable is not an integer, a bool or an enum name");
                    }
                    int64_t got = 0;
                    if (!d->variable(d->sm, name, &got)) {
                        (void)snprintf(message, sizeof(message), "the machine publishes no variable `%s`", name);
                        bad |= sce_scenario_fail(d, step, message);
                    } else if (got != want) {
                        (void)snprintf(message, sizeof(message), "`%s` is %lld, want %lld", name, (long long)got,
                                       (long long)want);
                        bad |= sce_scenario_fail(d, step, message);
                    }
                    if (sce_scenario_take(c, '}')) {
                        break;
                    }
                    if (!sce_scenario_take(c, ',')) {
                        return sce_scenario_fail(d, step, "`variables` is not well formed");
                    }
                }
            }
        } else {
            (void)snprintf(message, sizeof(message), "`expect` carries `%s`, which this reader does not replay", key);
            return sce_scenario_fail(d, step, message);
        }
        if (sce_scenario_take(c, '}')) {
            return bad;
        }
        if (!sce_scenario_take(c, ',')) {
            return sce_scenario_fail(d, step, "`expect` is not well formed");
        }
    }
}

// One step: the event it sends, if any, and then what it expects of the
// machine. The members come in the file's order, so `expect` is remembered and
// read once the event has been sent. The event's data is held in `*data`, which
// the caller frees once the step is done.
static int sce_scenario_step_holding(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step, char **data) {
    char key[64];
    char event[64] = "";
    bool has_event = false;
    bool has_data = false;
    // The time the step moves the machine's clock on by, once its event is sent,
    // in microseconds, whichever member states it.
    int64_t advance_us = 0;
    bool has_advance = false;
    // The step expects the machine to drop its event, so that no event of the
    // machine matches the name. Without it, a name nothing matches is a misspelt
    // step.
    bool dropped = false;
    // The child session the step's event is for, by the path of invoke ids that
    // started it; the event then goes to it through its Mesh router.
    char invoke[128] = "";
    bool has_invoke = false;
    // The step saves the machine and restores it from the text before anything else it states.
    bool restore = false;
    // What the host holds from this step on (docs/adr/0172), given after a restore and
    // before the step's event or time, so the first turn either opens samples it.
    sce_scenario_cursor_t inputs = {NULL};
    sce_scenario_cursor_t expect = {NULL};
    if (!sce_scenario_take(c, '{')) {
        return sce_scenario_fail(d, step, "a step is not an object");
    }
    if (!sce_scenario_take(c, '}')) {
        for (;;) {
            if (!sce_scenario_string(c, key, sizeof(key)) || !sce_scenario_take(c, ':')) {
                return sce_scenario_fail(d, step, "a step has a member with no name");
            }
            if (strcmp(key, "event") == 0) {
                if (!sce_scenario_string(c, event, sizeof(event))) {
                    return sce_scenario_fail(d, step, "`event` is not a string");
                }
                has_event = true;
            } else if (strcmp(key, "invoke") == 0) {
                if (!sce_scenario_string(c, invoke, sizeof(invoke))) {
                    return sce_scenario_fail(d, step, "`invoke` is not a path of invoke ids");
                }
                has_invoke = true;
            } else if (strcmp(key, "restore") == 0) {
                int64_t want = 0;
                if (!sce_scenario_number(c, &want)) {
                    return sce_scenario_fail(d, step, "`restore` is not a bool");
                }
                restore = want != 0;
            } else if (strcmp(key, "dropped") == 0) {
                int64_t want = 0;
                if (!sce_scenario_number(c, &want)) {
                    return sce_scenario_fail(d, step, "`dropped` is not a bool");
                }
                dropped = want != 0;
            } else if (strcmp(key, "advance_ms") == 0 || strcmp(key, "advance_us") == 0) {
                // One wait, in the unit its member names, and stated once.
                const bool in_ms = strcmp(key, "advance_ms") == 0;
                int64_t wait = 0;
                if (has_advance) {
                    return sce_scenario_fail(d, step,
                                             "the step states its wait twice, as `advance_ms` and as `advance_us`");
                }
                if (!sce_scenario_number(c, &wait) || wait < 0) {
                    return sce_scenario_fail(d, step,
                                             in_ms ? "`advance_ms` is not a time" : "`advance_us` is not a time");
                }
                // A thousand microseconds a millisecond, held at the largest count.
                if (in_ms) {
                    advance_us = wait > INT64_MAX / 1000 ? INT64_MAX : wait * 1000;
                } else {
                    advance_us = wait;
                }
                has_advance = true;
            } else if (strcmp(key, "data") == 0) {
                sce_scenario_space(c);
                const char *from = c->at;
                if (!sce_scenario_skip_value(c)) {
                    return sce_scenario_fail(d, step, "`data` is not well formed");
                }
                // The data is held at the size the scenario wrote it at, which its
                // compact text never passes, so no data is refused for its length:
                // how long a machine's data may be is the machine's to say, when
                // the step raises it.
                const size_t cap = (size_t)(c->at - from) + 1u;
                free(*data);
                *data = (char *)malloc(cap);
                if (*data == NULL || !sce_scenario_compact(from, c->at, *data, cap)) {
                    return sce_scenario_fail(d, step, "`data` could not be held");
                }
                has_data = true;
            } else if (strcmp(key, "inputs") == 0) {
                sce_scenario_space(c);
                inputs = *c;
                if (!sce_scenario_skip_value(c)) {
                    return sce_scenario_fail(d, step, "`inputs` is not well formed");
                }
            } else if (strcmp(key, "expect") == 0) {
                sce_scenario_space(c);
                expect = *c;
                if (!sce_scenario_skip_value(c)) {
                    return sce_scenario_fail(d, step, "`expect` is not well formed");
                }
            } else if (strcmp(key, "note") == 0) {
                if (!sce_scenario_skip_value(c)) {
                    return sce_scenario_fail(d, step, "`note` is not well formed");
                }
            } else {
                char message[128];
                (void)snprintf(message, sizeof(message), "a step carries `%s`, which this reader does not replay", key);
                return sce_scenario_fail(d, step, message);
            }
            if (sce_scenario_take(c, '}')) {
                break;
            }
            if (!sce_scenario_take(c, ',')) {
                return sce_scenario_fail(d, step, "a step is not well formed");
            }
        }
    }
    if (restore) {
        if (d->restore == NULL) {
            return sce_scenario_fail(d, step, "this driver does not restore, so it cannot run a step that does");
        }
        if (!d->restore(d->sm)) {
            return sce_scenario_fail(d, step, "the machine could not be saved and restored");
        }
    }
    if (inputs.at != NULL) {
        const int refused = sce_scenario_give_inputs(&inputs, d, step);
        if (refused != 0) {
            return refused;
        }
    }
    if (has_invoke) {
        // A peer's event for the running child of that invoke, through the router
        // the child was given. The child's events are not the machine's, so the
        // machine is not asked whether it matches.
        if (!has_event) {
            return sce_scenario_fail(d, step, "`invoke` belongs to a step that sends an event");
        }
        if (d->deliver == NULL) {
            return sce_scenario_fail(d, step, "this driver gives children no routers, so it cannot send to one");
        }
        if (!d->deliver(d->sm, invoke, event, has_data ? *data : NULL)) {
            char message[256];
            (void)snprintf(message, sizeof(message), "no child of `%s` is running to be sent `%s`", invoke, event);
            return sce_scenario_fail(d, step, message);
        }
    } else if (has_event && d->raise(d->sm, event, has_data ? *data : NULL) == dropped) {
        char message[128];
        (void)snprintf(message, sizeof(message), "the machine's events %s `%s`", dropped ? "match" : "do not match",
                       event);
        return sce_scenario_fail(d, step, message);
    }
    if (has_advance) {
        if (d->advance == NULL) {
            return sce_scenario_fail(d, step, "the machine waits on no clock a step could move");
        }
        if (!d->advance(d->sm, advance_us)) {
            return sce_scenario_fail(d, step, "the machine's clock could not be moved");
        }
    }
    // What the machine asked of its host in this step. Read on every step, so that
    // a step which states nothing does not hand its calls to the next.
    const char *asked = d->host_calls == NULL ? NULL : d->host_calls(d->sm);
    // The child hosts its host was asked for, and what each child asked of its
    // host, read on every step for the same reason and failing the step the same
    // way when the driver's record could not hold them.
    const char *children = NULL;
    if (d->child_hosts != NULL) {
        children = d->child_hosts(d->sm);
        if (children == NULL) {
            return sce_scenario_fail(d, step, "the child hosts of this step did not fit the driver's record of them");
        }
    }
    // What it sent its Mesh peers, read on every step for the same reason. A
    // driver that records them and could not keep this step's has nothing true to
    // compare, which is a failure of the step whether or not it states `sent`.
    const char *sent = NULL;
    if (d->sent != NULL) {
        sent = d->sent(d->sm);
        if (sent == NULL) {
            return sce_scenario_fail(d, step, "the sends of this step did not fit the driver's record of them");
        }
    }
    return expect.at == NULL ? 0 : sce_scenario_expect(&expect, d, step, asked, children, sent);
}

// One step (`sce_scenario_step_holding`), and the data it held freed, whichever
// way the step ended.
static int sce_scenario_step(sce_scenario_cursor_t *c, const sce_scenario_driver_t *d, int step) {
    char *data = NULL;
    const int bad = sce_scenario_step_holding(c, d, step, &data);
    free(data);
    return bad;
}

// The value of the member `name` of the top object of the scenario's text `text`, as the file
// writes it: `*from` at its first character and `*to` past its last. False when the top object
// has no such member or is not well formed.
static bool sce_scenario_top_member(const char *text, const char *name, const char **from, const char **to) {
    sce_scenario_cursor_t c = {text};
    char key[64];
    if (!sce_scenario_take(&c, '{')) {
        return false;
    }
    for (;;) {
        if (!sce_scenario_string(&c, key, sizeof(key)) || !sce_scenario_take(&c, ':')) {
            return false;
        }
        sce_scenario_space(&c);
        const char *at = c.at;
        if (!sce_scenario_skip_value(&c)) {
            return false;
        }
        if (strcmp(key, name) == 0) {
            *from = at;
            *to = c.at;
            return true;
        }
        if (!sce_scenario_take(&c, ',')) {
            return false;
        }
    }
}

// Replay the scenario at `path` against `d`: the number of steps that failed,
// and the count of steps it replayed in `*replayed`, so a scenario that lost its
// steps cannot pass by having none.
static int sce_scenario_replay(const char *path, const sce_scenario_driver_t *d, int *replayed) {
    // The longest scenario is a run a machine took part in, a step a line with all
    // it held after it: some 3.3 MB, the to-do list's, whose values and whose digest of
    // the changes it holds, thirty levels deep, are written out at every step of an
    // afternoon that schedules events as well. A file past the buffer is refused, since
    // the part of it that was read would replay as a shorter scenario that passes.
    // What is replayed is the file's text with each byte string written as the
    // machine's wire writes one (scenario_bytes.h), into a buffer of its own.
    static char written[8388608];
    static char text[8388608];
    FILE *file = fopen(path, "rb");
    if (file == NULL) {
        (void)fprintf(stderr, "%s: FAIL - cannot read %s\n", d->machine, path);
        return 1;
    }
    const size_t len = fread(written, 1, sizeof(written) - 1, file);
    const bool whole = len < sizeof(written) - 1 || fgetc(file) == EOF;
    (void)fclose(file);
    written[len] = '\0';
    if (!whole) {
        (void)fprintf(stderr, "%s: FAIL - %s is longer than the %zu bytes the reader keeps of a scenario\n", d->machine,
                      path, sizeof(written) - 1);
        return 1;
    }
    const char *unread = sce_scenario_bytes_as_wire(written, text, sizeof(text));
    if (unread != NULL) {
        return sce_scenario_fail(d, 0, unread);
    }

    sce_scenario_cursor_t c = {text};
    char key[64];
    int bad = 0;
    // A driver the replay starts the machine of starts it at `steps`, once the host
    // holds what the scenario's top `inputs` gives it, which the first turn samples.
    bool started = d->start == NULL;
    // A driver whose machine is built from a deployment starts it once the scenario's
    // `deployment` is read, which its start takes.
    bool deployed = d->deploy == NULL;
    *replayed = 0;
    if (!sce_scenario_take(&c, '{')) {
        return sce_scenario_fail(d, 0, "the scenario is not an object");
    }
    for (;;) {
        if (!sce_scenario_string(&c, key, sizeof(key)) || !sce_scenario_take(&c, ':')) {
            return sce_scenario_fail(d, 0, "the scenario has a member with no name");
        }
        if (strcmp(key, "machine") == 0) {
            /* A fixture is named by its stem, and a statechart of the standard library by
               its library name (`sce:std/shared/record_list`), whose last segment is the
               stem it is generated under. */
            char machine[64];
            if (!sce_scenario_string(&c, machine, sizeof(machine))) {
                return sce_scenario_fail(d, 0, "the scenario names no machine");
            }
            const char *stem = machine;
            if (strncmp(machine, "sce:std/", strlen("sce:std/")) == 0 && strrchr(machine, '/') != NULL) {
                stem = strrchr(machine, '/') + 1;
            }
            if (strcmp(stem, d->machine) != 0) {
                return sce_scenario_fail(d, 0, "the scenario is of another machine");
            }
        } else if (strcmp(key, "router") == 0) {
            /* `false` is the scenario of a machine whose host attached no link
               (docs/adr/0046, section 4): replayed by a driver that installed no
               router, which records no send. One that records sends installed a
               router, and would replay another machine. */
            int64_t routed = 1;
            if (!sce_scenario_number(&c, &routed)) {
                return sce_scenario_fail(d, 0, "`router` is not a bool");
            }
            if (routed == 0 && d->sent != NULL) {
                return sce_scenario_fail(d, 0,
                                         "the scenario gives the machine no Mesh router, and this driver gave it one");
            }
        } else if (strcmp(key, "inputs") == 0) {
            if (started) {
                return sce_scenario_fail(d, 0,
                                         "the machine started before the scenario's `inputs`, which its start samples");
            }
            const int refused = sce_scenario_give_inputs(&c, d, 0);
            if (refused != 0) {
                return refused;
            }
        } else if (strcmp(key, "deployment") == 0) {
            if (d->deploy == NULL) {
                return sce_scenario_fail(
                    d, 0, "the scenario gives a `deployment`, which this driver's machine is not built from");
            }
            if (started) {
                return sce_scenario_fail(
                    d, 0, "the machine started before the scenario's `deployment`, which its start takes");
            }
            // The configuration is handed to the machine's reader as the file writes it, the
            // text of a configuration file, and not in the spelling a byte string of every other
            // value is read in (scenario_bytes.h), as every other engine hands it.
            static char configuration[4096];
            const char *from = NULL;
            const char *to = NULL;
            if (!sce_scenario_skip_value(&c) || !sce_scenario_top_member(written, "deployment", &from, &to)) {
                return sce_scenario_fail(d, 0, "the scenario's `deployment` is not well formed");
            }
            const size_t len = (size_t)(to - from);
            if (len >= sizeof(configuration)) {
                return sce_scenario_fail(d, 0, "the scenario's `deployment` is longer than the reader keeps of one");
            }
            memcpy(configuration, from, len);
            configuration[len] = '\0';
            if (!d->deploy(d->sm, configuration)) {
                return sce_scenario_fail(d, 0, "the machine's reader refused the scenario's `deployment`");
            }
            deployed = true;
        } else if (strcmp(key, "steps") == 0) {
            if (!deployed) {
                return sce_scenario_fail(d, 0, "the scenario gives no `deployment`, which the machine's start takes");
            }
            if (!started) {
                if (!d->start(d->sm)) {
                    return sce_scenario_fail(d, 0, "the machine did not start");
                }
                started = true;
            }
            if (!sce_scenario_take(&c, '[')) {
                return sce_scenario_fail(d, 0, "`steps` is not an array");
            }
            for (int step = 1;; ++step) {
                bad |= sce_scenario_step(&c, d, step);
                (*replayed)++;
                if (sce_scenario_take(&c, ']')) {
                    break;
                }
                if (!sce_scenario_take(&c, ',')) {
                    return sce_scenario_fail(d, step, "`steps` is not well formed");
                }
            }
        } else if (!sce_scenario_skip_value(&c)) {
            return sce_scenario_fail(d, 0, "the scenario is not well formed");
        }
        if (sce_scenario_take(&c, '}')) {
            return bad;
        }
        if (!sce_scenario_take(&c, ',')) {
            return sce_scenario_fail(d, 0, "the scenario is not well formed");
        }
    }
}

#endif

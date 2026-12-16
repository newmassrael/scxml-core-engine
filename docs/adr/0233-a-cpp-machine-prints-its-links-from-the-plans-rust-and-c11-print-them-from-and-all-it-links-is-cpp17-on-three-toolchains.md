# ADR 0233 — A C++ machine prints its links from the plans Rust and C11 print them from, and all it links is C++17 on three toolchains

- Status: Proposed (2026-12-16), under the owner's standing rule: the most long-term correct, textbook structure, cost
  ignored; decided, not asked. The acceptance below was fixed before anything was measured.
- Requested by: a downstream consumer, 2026-12-16: its devices run C++ (an RTOS whose toolchain is GCC 8.3 at
  C++17, and hosts on GCC 9 and on clang with libc++). A machine that imports a link is refused on the C++ lane
  today ("keeps no such table"), so a C++ node receives and sends its frames by hand.
- Amends: ADR 0059 (decision 1 names what a consumer compiles; D1 and D2 below enumerate it for a generated
  `sce-static` machine and add the toolchains it is held on), ADR 0111 (D1 to D3 name Rust and C11 as the lanes that
  couple a link; the C++ lane joins them, D4 to D7), ADR 0124 (`_event.data` of a row read in C++, D8).
- Related: ADR 0110 (the C11 machine core), ADR 0115 (the run trace every lane tells), ADR 0102 (a row's codec).

## Context

A link (ADR 0111) is printed by two lanes. Each reads the same plans of `sce-build`: the table of each kind, its
handles and their generation check, the open and the close of an instance the host opened, the listener it came in on,
the link-close a machine asks for one instance or for every one, the send of an outbound row, the framer and the rows
of a frame, and the duty a row's transition hands its host (`link_dial::table_context`, `link_send`, `link_close`,
`link_coupling`, `forge::generator::link_events::resolve`). The C++ lane refuses each of them by name: the codegen
matrix serves a link only to Rust and C11, and `serves_links` refuses a machine that imports one.

A C++ consumer has to know what it compiles before it can promise a toolchain. ADR 0059 holds every header and every
generated file to C++17 and C++20 with one compiler; it does not say what a generated machine reaches, and the
consumer's oldest toolchain, GCC 8.3, is older than any SCE has compiled with.

## The textbook structure

A code generator with several targets keeps one intermediate representation and one printer per target: what a
construct means is decided once, before any printer runs, and a target that prints it adds spelling and nothing else.
A target that cannot spell a construct yet refuses it by name where the others accept it, so no target accepts a
document whose meaning it would change. And a library that promises a language standard to its consumers states the
promise as a closed set (the headers it reaches) and holds it on the toolchains it names, since a standard is a
contract a toolchain implements in part (GCC 8 has no floating-point `to_chars`).

## Decision

### D1. What a generated machine links is enumerated, and is headers

A generated `sce-static` machine that runs no script engine and invokes no remote session reaches:

- the SCE headers under `sce/include/` and `backends/cpp/forge-runtime/include/` its template includes, each
  header-only;
- for a machine that imports a link, the C runtime's header-only link family: `sce/link_table.h` and what it
  includes (`sce/contract.h`, `sce/slot_index.h`, `sce/text.h`) under `backends/c/runtime/include/`, and the
  driver and the stream deframer, `sce/c/forge/link.h` and `sce/c/forge/link_stream.h` under
  `backends/c/forge-runtime/include/`, each written to compile as C++ (`backends/c/runtime/include/sce/portability.h`);
- the C++17 standard library;
- one function the deployment defines, the seam `_sce_contract_violation` of `sce/contract.h`, as a C11 deployment
  does (ADR 0111, D3).

No third-party header and no compiled SCE source is reached. A machine with a script engine links the interpreter,
and one that invokes a remote session reaches the mesh's JSON headers; neither is part of this enumeration, and
ADR 0059 decision 2 stands for both.

### D2. All of it is C++17 with the standard library alone

Every header D1 names compiles at `-std=c++17` with only the standard library. A library feature an older toolchain
lacks is reached under the guard ADR 0059 decision 3 allows, the feature-test macro of a C++17 feature, with a C++17
path beside it (`common/JsonText.h` already guards the floating-point `to_chars` GCC 8 lacks this way). The test
`a_cpp_machine_runs_its_links_as_the_c11_machine_does` generates the link fixtures in C++, walks the include closure
of every file it wrote, and holds every header outside SCE's include directories to the C++17 standard library's.

### D3. Three toolchains hold it

Three container gates compile the generated link machines and their drivers, and run them:

- GCC 8.3 with `-std=c++17 -Wall -Wextra -Wpedantic -Werror`;
- GCC 9 with the same flags;
- clang with `-std=c++17 -stdlib=libc++`.

Each runs the same test D2 names, which reads the compiler and its flags from `SCE_CXX` and `SCE_CXXFLAGS`. A
consumer's own RTOS compile is the consumer's.

### D4. One plan, a printer per lane

The C++ lane reads the plans the other two read and decides nothing of its own: the table, its kinds, capacities and
listener enum (`link_dial::table_context`), the outbound rows (`link_send::rows_sent_over`), the kinds a machine
closes (`link_close::kinds_closed`), each row's value and the record it is raised with (`link_rows`,
`link_coupling`), and the link document's framer, rows and sends (`link_events::resolve`). A reason a C++ machine
raises with is the C11 registry's row (`forge::c11_reasons`), filled with the same holes. The codegen matrix serves a
link to C++, and `template_ships(Link, Cpp)` is true.

### D5. The C++ link runtime is the C runtime's link family

A C++ machine includes the C link headers D1 names and calls them as C: the table entry and its generation check
(`sce_link_mint`, `sce_link_holds`, `sce_link_close`), the record of an open, an accept and a close
(`sce_link_opened_json`, `sce_link_accepted_json`, `sce_link_closed_json`), the ask and its reason, the driver of
a link and its stream deframer. There is one implementation of each, and the C++ machine is held to it by the C11
lane's tests as well as its own. A C++ link document wraps the C driver (`sce_forge_link_t`) in a class of its
namespace, and decodes and encodes with the C++ codecs of its rows.

The listener of an instance is kept by the machine's table. A row's record is bound to the policy on the thread that
owns the machine, after the table has judged the instance held (D6), so the listener is read from the table where it
is bound; the listening word a C11 poster reads (`sce/link_latch.h`) exists because a C11 record is made by its
poster, and a C++ machine needs none.

### D6. The engine admits a row's event by the table, and settles a handle's claim

`StaticExecutionEngine` detects a policy that keeps a link table and asks it, as an external event is admitted, whether
the instance the event came from is still held: an event of a closed instance is discarded and counted as every
discarded external event is (ADR 0111, D2). The event a host's open raised is claimed by the transition that takes
it; one no transition took is closed, its close told to the machine, and reported through the seam as
`link/unclaimed` (ADR 0111, D1), as in the other lanes.

### D7. What the C++ lane refuses by name, until it prints it

A dial (`<invoke type="sce:link-dial">`), a link's transmit or receive pool, the `block` backpressure policy, a
link that stages or batches its frames, the established-session sibling of a listener, a row's refusal event and its
backpressure signal are refused on the C++ lane at generation, each by name, until a later step of this decision
prints it. Lent slots (ADR 0111, D7; ADR 0124) follow D9.

### D8. A row's data is read in C++ where the other lanes read it

`_event.data` of a row's event is read in a transition's `cond`, an `<assign>` and a duty's argument through the
typed payload every C++ event schema already has (ADR 0124, D1), with the record `link_rows` types the event by.

### D9. Order of work

1. This decision, D1 and D2's test, and the table, handles, opened and closed, the listener, the link-close, a keepalive
   timer's send, the framer and the duty, with the C++ tests of `link_events_keepalive`, `link_events_sessions`
   and `stream_peer_server`.
2. Lent slots without a copy, for bodies of about 256 KiB, and the talker conversation recorded by the C++ lane.
3. `_event.data` of a row read in every place D8 names.
4. A deployment of several C++ machines joined by `<send>`.
5. The three gates of D3.

## Consequences

- A C++ machine imports a link as a Rust and a C11 machine do, from the same document, and raises the same events.
- The C++ lane depends on the C runtime's link headers: a change to one is held by three lanes' tests.
- A C++ consumer reads, in D1, every file it compiles, and in D3 the toolchains SCE holds them on.
- Until each step of D9 lands, the C++ lane refuses what it does not print yet, by name.

## Acceptance

Fixed before measurement:

1. `link_events_keepalive`, `link_events_sessions` and `stream_peer_server` generate in C++, and a C++ driver
   holds each to what the C11 lane's test of the same document holds: the counters each transition writes, the
   frames each send writes, the events a closed instance's rows no longer raise, and the duty each row hands its host.
2. The include closure of every generated file of (1) reaches no header outside SCE's and the C++17 standard
   library's (D2).
3. The talker conversation recorded by the C++ lane is one run with the Rust lane's and the C11 lane's
   (`sce_build::formal::replay::parting` finds no step where they part).
4. A body of 256 KiB lent by a link's slot reaches the duty that forwards it at the address the slot holds it at.
5. Each of the three toolchains of D3 compiles every file of (1) to (4) without a diagnostic and runs the tests to
   the same result.

## Alternatives considered

- **A C++ link runtime of its own.** A second implementation of the table, the records and the deframer, which a
  change to one leaves the other behind; the C family compiles as C++ already (D5).
- **Print a link in C++ by calling the C11 generated machine.** The C++ machine's datamodel, events and trace are its
  own engine's; a machine split over two engines has two queues and no one run to trace.
- **Hold C++17 by compiling with one toolchain.** ADR 0059 does; it did not find what GCC 8.3 lacks, which a consumer
  meets first (D3).
- **Publish a listening word in C++ as C11 does.** It answers a poster that makes the record itself; a C++ record is
  bound where the table is (D5).

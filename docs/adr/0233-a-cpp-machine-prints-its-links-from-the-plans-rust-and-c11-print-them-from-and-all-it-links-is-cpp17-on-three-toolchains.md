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

No third-party header is reached. A consumer's target finds the C link family on the include directories of the C
runtime's targets (`sce_c_runtime`, `sce_forge_runtime_c`), read without linking them, since they link the compiled
C engine, which a C++ machine never calls. The engine's compiled base (`sce/sce_base_sources.cmake`), which the
machine links through `sce_runtime`, is C++17 as the headers are, and the gates of D3 build it with the machine. A
machine with a script engine links the interpreter, and one that invokes a remote session reaches the mesh's JSON
headers; neither is part of this enumeration, and ADR 0059 decision 2 stands for both.

### D2. All of it is C++17 with the standard library alone

Every header D1 names compiles at `-std=c++17` with only the standard library. A library feature an older toolchain
lacks is reached under the guard ADR 0059 decision 3 allows, the feature-test macro of a C++17 feature, with a C++17
path beside it (`common/JsonText.h` already guards the floating-point `to_chars` GCC 8 lacks this way). The test
`a_cpp_machine_runs_its_links_as_the_c11_machine_does` generates the link fixtures in C++, reads the include closure
of every header it wrote from the compiler (`-M`) with SCE's include directories alone on the search path, and holds
every header of it outside them to the compiler's own search directories, where its standard library is. It compiles
each C++ driver of D9 against the generation too.

### D3. Three toolchains hold it

Three container gates compile the generated link machines and their drivers, and run them:

- GCC 8.3 with `-std=c++17 -Wall -Wextra -Wpedantic -Werror`;
- GCC 9 with the same flags;
- clang with `-std=c++17 -stdlib=libc++`.

Each runs the same test D2 names, which finds its compiler as every compiled check of `sce-build` finds one
(`toolchain::locate("g++")`, whose override is `SCE_TOOL_GXX`) and reads its flags from `SCE_CXXFLAGS`; with no flags
given it compiles at `-std=c++17 -Wall -Wextra -Wpedantic -Werror`. Each gate also builds and runs the ctests that
link the drivers, `link_cpp_keepalive` and `link_cpp_stream`. A consumer's own RTOS compile is the consumer's.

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

The listener of an instance is kept by the machine's table, and a row's record is made where the pump hands the row
on: under the drive by `receive<Link>`, and from another thread by `post<Link>`, which posts the record, owning its
data, into the engine's inbox with its JSON (ADR 0084). A poster cannot ask the table, which is the owner's, so the
machine publishes the listener of each instance it opens in the listening word of its entry, with the layout
`sce/link_latch.h` gives the C11 word, and a poster reads it; a word that stands for another instance answers the post
`SCE_LINK_POST_STALE`, as the C11 lane answers it. The word is a `std::atomic`, since the C11 header reaches its atomics
through a compiled C source, which D1 leaves out.

### D6. The engine admits a row's event by the table, and settles a handle's claim

`StaticExecutionEngine` detects a policy that keeps a link table and asks it, as an external event is admitted, whether
the instance the event came from is still held: an event of a closed instance is discarded and counted as every
discarded external event is (ADR 0111, D2). The event a host's open raised is stamped with a token from the count a
host-run start's completion takes its token from (`issueEventToken`), by which the engine tells the policy the event it
takes; the event is claimed by the transition that takes it, and one no transition took, refused at its door or answered
by the `error.execution` taken in its place included, is closed, its close told to the machine, and reported through
the seam as `link/unclaimed` (ADR 0111, D1), as in the other lanes. A row's event under the drive is processed through
the engine's `processCarriedEvent`, which carries its record as the typed payload the overloads of `processEvent` do not
carry.

### D7. What the C++ lane refuses by name, until it prints it

A dial (`<invoke type="sce:link-dial">`), a link's transmit or receive pool, the `block` backpressure policy, a
link that stages or batches its frames, the established-session sibling of a listener, a row's refusal event and its
backpressure signal are refused on the C++ lane at generation, each by name, until a later step of this decision
prints it. A C++ machine that imports a link under a data model other than `sce-static` is refused by name (D1). Lent slots (ADR 0111, D7; ADR 0124) follow D9.

### D8. A row's data is read in C++ where the other lanes read it

`_event.data` of a row's event is read in a transition's `cond`, an `<assign>` and a duty's argument through the
typed payload every C++ event schema already has (ADR 0124, D1), with the record `link_rows` types the event by.

### D9. Order of work

1. This decision, D1 and D2's test, and the table, handles, opened and closed, the listener, the link-close, a keepalive
   timer's send, the framer and the duty that hands a row's event to the machine, with the C++ drivers of
   `link_events_keepalive` and `link_events_reader` (`tests/link_cpp`), each held to what the C11 lane's test of
   the same document holds.
2. Lent slots without a copy, for bodies of about 256 KiB, the talker conversation recorded by the C++ lane, and the
   C++ driver of `link_events_sessions`, whose rows carry texts and lists.
3. `_event.data` of a row read in every place D8 names, a host action's argument among them, with the C++ driver of
   `stream_peer_server`, whose rows hand their fields to its host's duties.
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
- **Bind the listener where the owner takes a posted row, and publish no listening word.** The record a post queues,
  and the JSON beside it, would be written without the listener the record names, and a post of an instance closed
  since would be taken and discarded later instead of answered stale as the C11 lane answers it (D5).

## Amendment, 2026-12-17: a slot lent on in C++ (D9 step 2)

A C++ machine is lent a slot and lends it on as the Rust and the C11 machines are (ADR 0111, D7), by the same view
of the slot, `sce/lent_bytes.h`, whose C header now declares the C++ class `SCE::LentBytes` beside it: a view
that holds its slot by a hold of its own for as long as it lives. A copy takes one more hold, a move hands the hold
on, and each end releases one, so the C++ value semantics of an event's data are the holds the C11 lane takes and
releases by hand.

- **The codec lends its byte string.** A C++ codec laid out by position whose last field is a byte string (the
  codecs `CodecModel::c11_lent_bytes` names, the same rule the C11 decode that borrows follows) declares beside
  its value `<Codec>Borrowed`: the same elements and accessors, but the byte string is held as the view of the
  frame where the cursor read it. Its decode is the codec's own but for the statement that reads the byte string
  and the type of the value made, so the two refuse the same frames with the same error.
- **The link hands on the value that borrows.** A link pumped over its receive pool decodes such a row by the
  value that borrows, so the record it hands on views the slot its frame lies in, with the index of that slot.
- **The machine holds the slot.** A row's byte string an argument lends on is held in the record as
  `SCE::LentBytes`, made of the slot's index by the pool's lender, which the host registers with the pool
  (`registerLinkFrames<Link>`); `receive<Link>` and `post<Link>` take the index the pump hands on. An event
  schema's field `sce:lent="true"` is held the same way, and its raise seam holds the view to the field's bound,
  then takes the event's own hold, and answers the refusal where either fails, raising nothing. The engine lets
  go of the byte strings the bound data holds where the event ends (`settleLinkEvent`), as the C11 machine does.
- **A host's duty is lent the view.** A duty's argument lent on is `const sce_lent_bytes_t &`, the view the
  event's data holds, lent for the call; a host that keeps it takes a hold of its own.
- **A host action reads the record a row carries.** The duty that forwards a body reads it off the record of the
  link's row, so the C++ row of `ComposedLowering` now holds `host_arguments` as the Rust and the C11 rows do
  (ADR 0124, amendment of 2026-12-08): the call reads each field off the record the typed channel binds for the
  event, a number as itself, a text and a byte string as a `const` reference to the list the record holds, and
  the handle as its slot and its generation. Kotlin, Go, Python and Swift still refuse such an argument by name.

Acceptance 4 is held by `tests/link_cpp/a_slot_lent_on_reaches_a_second_machine.cpp`, which holds
`link_events_lender` and `link_events_gate` to the C11 lane's test of them and drives
`link_events_wide_lender`, whose link `link_events_wide_carried` gathers into
`link_events_wide_rx_pool`, slots of a frame of 262140 bytes of user data: the body reaches the duty that
forwards it at the address the slot holds it at, and the gate, whose request is bounded at 4096 bytes, refuses a
request of it by that bound and takes no hold.

## Amendment, 2026-12-17: a row's data read in every place, in C++ (D9 step 3)

`_event.data` of a row's event is read in C++ in every place D8 names: a transition's `cond`
(`link_events_keepalive`, `link_events_sessions`, `link_events_lender`), an `<assign>` (`link_events_reader`,
`link_events_sessions`, `link_events_talker`), a `<param>` of a `<send>` (`link_events_talker`) and a duty's
argument (`link_events_lender` and, by the amendment of step 2, every host action's), each driven by a C++
driver held to the C11 lane's test of the same document.

- **A machine that holds no variable declares its types.** The C++ machine's header declared the types the
  static lowering writes (the records a variable or a typed payload names) and the includes they need only where
  the machine held a variable, a deployment's value or a test component's. A machine that imports a link and
  holds no variable, `stream_peer_server` among them, names the records of its rows' events in its payload
  channel all the same (the handle and the framer's view), so its header named types it never declared. The
  header now declares them, and includes what they need, wherever the lowering wrote one.

Acceptance 1 for `stream_peer_server` is held by `tests/link_cpp/a_machine_hands_its_host_the_fields_of_each_row.cpp`,
which holds it to the case of it in the C11 lane's `test_one_event_stays_within_its_stack_bound.c`: each of a
keepalive, a short row, a bulk row of the longest frame and a frame of another type raises its event, under the
drive, posted and framed from one stream handed on in pieces; the duty `segment` is handed the short row's id and
segment, and the duty `request` the bulk row's body of 262140 bytes whole; the keepalive and the other frame reach
no transition; and a row of an instance the host closed reaches no duty. The stack bound the C11 case measures
is not measured on the C++ lane.

## Amendment, 2026-12-17: a deployment of several C++ machines joined by `<send>` (D9 step 4)

A deployment is several machines a program runs, each a node of its own: its machine, the table of instances its
host opens, the sender its host registers and the receive pool its instances receive into. Nothing joins two nodes
but the wire between them: a frame one machine sends with `<send type="sce:link">` is handed by that node's sender
to the link's own send and onto the wire, and the other node's pump reads it there as a row of the link it imports.
The C++ lane prints nothing new for it; each machine is the one D4 to D8 print, and two of them in one program
share the classes their generation writes once (the link, its codecs, the pool's lending type) and nothing else.

`tests/link_cpp/the_machines_of_a_deployment_talk_over_their_links.cpp` holds it with two machines of
`link_events_talker`, each with a mouth on the wire to the other and an ear on the wire from it. The first begins
with a turn of three left; the turns alternate between the nodes, each answered with one fewer, until the turn with
none left quiets the first. Off the drive each pump posts and the node answers at its next step; under the drive
the answer is on the wire to the other node before the pump returns. Each way, each wire carries its node's two
turns in order, each machine counts its half of the conversation, each pool is whole, and no event is discarded.

## Amendment, 2026-12-17: the three toolchains of D3, in one gate (D9 step 5)

D3 is held by one gate, `cpp-link-toolchains` (`scripts/gates/cpp-link-toolchains.sh`, run by the lane
`cpp-link-toolchains.yml`), not three: the three toolchains are in one image, the host image, so one build of the
test D2 names runs on each in turn, and the gate names every toolchain on which it fails.

- **The toolchains.** GCC 8.3 is the official `gcc:8.3.0`, named by digest, its prefix copied whole to
  `/opt/gcc-8.3.0` (`GCC_8_ROOT`), since no package of the image's archive carries it. GCC 9 is the archive's
  `g++-9`, and clang is `clang-19` with the archive's `libc++-19-dev` and `libc++abi-19-dev`. The image
  builds and runs a C++17 program with each as it is built.
- **The test links and runs each driver.** `a_cpp_machine_runs_its_links_as_the_c11_machine_does` compiled each
  driver of D9 alone; it now builds the engine's compiled base (every source of `SCE_BASE_SOURCES` and the XML
  reader `sce_base` compiles in) with the compiler and the flags under test, as D1 says the gates of D3 build it,
  links each driver with it and the hosted atomics, and runs it. A driver ends 0 only when every check it makes
  holds, so the same result of Acceptance 5 is each driver's 0 on each toolchain. The gate runs this test, not the
  ctests D3 names: a driver's ctest links `sce_runtime`, which the main tree builds at C++20, a standard GCC 8.3
  does not hold. The ctests stay the main tree's run of the same drivers.
- **No diagnostic on any of the three.** GCC 8.3 and GCC 9 compile at the test's own flags, `-std=c++17 -Wall
  -Wextra -Wpedantic -Werror`; clang compiles at `-std=c++17 -stdlib=libc++` with the same warnings. GCC's
  `-fkeep-inline-functions`, which the test of the link headers adds so that the optimizer judges every inline
  function, is given to GCC alone: clang has no such flag and warns that it ignores it.
